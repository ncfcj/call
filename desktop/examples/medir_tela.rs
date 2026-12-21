//! Medidor de memória do compartilhamento de tela, fora do app. Roda o código real do
//! `screen.rs` (a captura, a fonte de vídeo, a publicação e a conversão dos quadros de quem
//! assiste) contra um LiveKit local, e mostra a memória do processo a cada 2 segundos. Serve para
//! achar o que cresce sem precisar de duas contas nem do servidor do Call.
//!
//! ```powershell
//! docker compose up -d livekit
//! cargo run --release -p call-desktop --example medir_tela -- 120
//! cargo run --release -p call-desktop --example medir_tela -- 120 --janela --qualidade 1080x30
//! ```
//!
//! Opções: `<segundos>` (60), `--qualidade <altura>x<fps>` (1080x30), `--fonte <trecho do
//! título>` (a Tela 1 por padrão; uma janela pelo título), `--som` (com o som da janela),
//! `--sem-assistir` (ninguém recebe), `--sem-previa`, `--janela` (desenha a tela assistida e a
//! prévia numa janela do iced, pelo mesmo caminho do app) e `--url` (`ws://127.0.0.1:7880`, com as
//! chaves de dev `devkey`/`secret`).
#![allow(
    clippy::print_stdout,
    dead_code,
    unused_imports,
    reason = "ferramenta de medição: escreve no console e usa só parte dos módulos do app"
)]

#[path = "../src/loopback.rs"]
mod loopback;
#[path = "../src/memory.rs"]
mod memory;
#[path = "../src/nexus_screen.rs"]
mod nexus_screen;
#[path = "../src/screen.rs"]
mod screen;
#[path = "../src/video.rs"]
mod video;

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use iced::futures::StreamExt;
use livekit::{
    prelude::{RemoteTrack, RemoteVideoTrack, Room, RoomEvent, RoomOptions},
    webrtc::{prelude::RtcVideoTrack, stats::RtcStats},
};

static WATCHED: AtomicU64 = AtomicU64::new(0);
static PREVIEW: AtomicU64 = AtomicU64::new(0);
static SHOWN: AtomicU64 = AtomicU64::new(0);

struct Options {
    seconds: u64,
    quality: screen::Quality,
    source: Option<String>,
    audio: bool,
    watch: bool,
    preview: bool,
    window: bool,
    url: String,
}

fn options() -> Options {
    let mut o = Options {
        seconds: 60,
        quality: screen::Quality { height: 1080, fps: 30 },
        source: None,
        audio: false,
        watch: true,
        preview: true,
        window: false,
        url: "ws://127.0.0.1:7880".into(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--qualidade" => {
                let v = args.next().unwrap_or_default();
                let (h, f) = v.split_once('x').expect("--qualidade 1080x30");
                o.quality = screen::Quality { height: h.parse().unwrap(), fps: f.parse().unwrap() };
            }
            "--fonte" => o.source = args.next(),
            "--som" => o.audio = true,
            "--sem-assistir" => o.watch = false,
            "--sem-previa" => o.preview = false,
            "--janela" => o.window = true,
            "--url" => o.url = args.next().unwrap_or(o.url),
            n => o.seconds = n.parse().expect("segundos"),
        }
    }
    o
}

fn token(identity: &str) -> String {
    use livekit_api::access_token::{AccessToken, VideoGrants};
    AccessToken::with_api_key("devkey", "secret")
        .with_identity(identity)
        .with_grants(VideoGrants {
            room_join: true,
            room: "medir-tela".into(),
            ..Default::default()
        })
        .to_jwt()
        .expect("token")
}

fn main() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let o = options();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let start = memory::private_bytes().map_or(0, memory::mb);
    println!("memória no começo: {start} MB");
    let (share, watched, host) = rt.block_on(setup(&o));
    let screen::Preview::LiveKit(track) = share.preview.clone() else {
        unreachable!("o medidor compartilha pelo LiveKit")
    };
    let preview = o.preview.then(|| track.rtc_track());
    let _guard = rt.enter();
    rt.spawn(report(o.seconds, share.clone(), watched.clone(), host));
    let watched = watched.map(|t| t.rtc_track());
    if o.window {
        window::run(watched, preview);
    } else {
        if let Some(track) = watched {
            rt.spawn(drain(track, (1600, 900), Duration::ZERO, &WATCHED));
        }
        if let Some(track) = preview {
            rt.spawn(drain(track, screen::PREVIEW, screen::PREVIEW_GAP, &PREVIEW));
        }
        std::thread::sleep(Duration::from_secs(o.seconds + 1));
    }
    share.stop();
    std::thread::sleep(Duration::from_secs(1));
    println!("fim: {} MB", memory::private_bytes().map_or(0, memory::mb));
}

/// Conecta quem transmite (e quem assiste), começa a tela e espera a faixa chegar em quem assiste.
async fn setup(o: &Options) -> (screen::Share, Option<RemoteVideoTrack>, Arc<Room>) {
    let (host, _host_events) =
        Room::connect(&o.url, &token("host"), RoomOptions::default()).await.expect("LiveKit");
    let host = Arc::new(host);
    let viewer = if o.watch {
        let (room, events) =
            Room::connect(&o.url, &token("viewer"), RoomOptions::default()).await.unwrap();
        Some((room, events))
    } else {
        None
    };
    let sources = screen::sources();
    let source = match &o.source {
        Some(part) => sources.iter().find(|s| s.title.contains(part.as_str())),
        None => sources.first(),
    }
    .expect("nenhuma tela ou janela com esse título")
    .clone();
    println!("fonte: {} ({})", source.title, o.quality);
    let share = screen::start(host.clone(), source, o.audio, o.quality).await.expect("tela");
    let Some((room, mut events)) = viewer else { return (share, None, host) };
    // A sala de quem assiste fica viva até o fim do processo.
    let room = Box::leak(Box::new(room));
    let _ = room;
    let track = loop {
        match events.recv().await {
            Some(RoomEvent::TrackSubscribed { track: RemoteTrack::Video(t), .. }) => {
                break t;
            }
            Some(_) => {}
            None => panic!("a sala de quem assiste fechou"),
        }
    };
    tokio::spawn(async move { while events.recv().await.is_some() {} });
    (share, Some(track), host)
}

/// Sem janela: recebe os quadros como o app, mas sem a GPU (cada um é dado por mostrado).
async fn drain(
    track: livekit::webrtc::prelude::RtcVideoTrack,
    limit: (u32, u32),
    gap: Duration,
    count: &'static AtomicU64,
) {
    let slot = video::Slot::new();
    let frames = screen::frames(track, screen::Limit::new(limit), slot.clone(), gap, false);
    let mut frames = std::pin::pin!(frames);
    while frames.next().await.is_some() {
        slot.mark_shown();
        count.fetch_add(1, Ordering::Relaxed);
    }
}

/// A memória e os quadros por segundo a cada 2 s; a cada 10 s, as camadas que saem.
async fn report(
    seconds: u64,
    share: screen::Share,
    watched: Option<RemoteVideoTrack>,
    _host: Arc<Room>,
) {
    let begin = Instant::now();
    let mut last = (0, 0, 0);
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    tick.tick().await;
    while begin.elapsed().as_secs() < seconds {
        tick.tick().await;
        let now = (
            WATCHED.load(Ordering::Relaxed),
            PREVIEW.load(Ordering::Relaxed),
            SHOWN.load(Ordering::Relaxed),
        );
        println!(
            "t={:4}s memória={:6} MB  assistida={:3}/s  prévia={:3}/s  na janela={:3}/s",
            begin.elapsed().as_secs(),
            memory::private_bytes().map_or(0, memory::mb),
            (now.0 - last.0) / 2,
            (now.1 - last.1) / 2,
            (now.2 - last.2) / 2,
        );
        last = now;
        if begin.elapsed().as_secs() % 10 < 2 {
            let screen::Preview::LiveKit(track) = &share.preview else { continue };
            for stat in track.get_stats().await.unwrap_or_default() {
                if let RtcStats::OutboundRtp(o) = stat {
                    println!(
                        "   camada {} {}x{} {} fps, alvo {} kbps, limitada por {:?}",
                        o.outbound.rid,
                        o.outbound.frame_width,
                        o.outbound.frame_height,
                        o.outbound.frames_per_second,
                        o.outbound.target_bitrate / 1000.0,
                        o.outbound.quality_limitation_reason,
                    );
                }
            }
            let Some(track) = &watched else { continue };
            for stat in track.get_stats().await.unwrap_or_default() {
                if let RtcStats::InboundRtp(i) = stat {
                    println!(
                        "   recebendo {}x{} {} fps: decodificados {}, descartados {}, perdidos {} de {} pacotes, \
                         NACK {}, PLI {}, congelou {} vezes ({:.1} s), atraso do buffer {:.0} ms, decodificador {}",
                        i.inbound.frame_width,
                        i.inbound.frame_height,
                        i.inbound.frames_per_second,
                        i.inbound.frames_decoded,
                        i.inbound.frames_dropped,
                        i.received.packets_lost,
                        i.received.packets_received,
                        i.inbound.nack_count,
                        i.inbound.pli_count,
                        i.inbound.freeze_count,
                        i.inbound.total_freeze_duration,
                        1000.0 * i.inbound.jitter_buffer_delay
                            / (i.inbound.jitter_buffer_emitted_count.max(1) as f64),
                        i.inbound.decoder_implementation,
                    );
                }
            }
        }
    }
    std::process::exit(0);
}

/// A janela do iced com a tela assistida e a prévia, pelo mesmo caminho do app: cada quadro vai
/// para a `Slot`, a mensagem faz redesenhar e o `video::Screen` o sobe para a GPU.
mod window {
    use std::{
        sync::{Arc, atomic::Ordering},
        time::Duration,
    };

    use iced::{
        Element, Length, Task,
        widget::{column, row, shader, text},
    };
    use livekit::webrtc::prelude::RtcVideoTrack;

    use super::{PREVIEW, SHOWN, WATCHED, screen, video};

    #[derive(Debug, Clone)]
    enum Msg {
        Ready(usize),
    }

    struct App {
        slots: [Option<Arc<video::Slot>>; 2],
        shown: [bool; 2],
        _feeds: Vec<iced::task::Handle>,
    }

    fn feed(
        index: usize,
        track: RtcVideoTrack,
        limit: (u32, u32),
        gap: Duration,
    ) -> (Task<Msg>, iced::task::Handle, Arc<video::Slot>) {
        let count = if index == 0 { &WATCHED } else { &PREVIEW };
        let slot = video::Slot::new();
        let frames = screen::frames(track, screen::Limit::new(limit), slot.clone(), gap, false);
        let (task, handle) = Task::run(frames, move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            Msg::Ready(index)
        })
        .abortable();
        (task, handle.abort_on_drop(), slot)
    }

    fn update(app: &mut App, Msg::Ready(i): Msg) {
        app.shown[i] = true;
        SHOWN.fetch_add(1, Ordering::Relaxed);
    }

    fn view(app: &App) -> Element<'_, Msg> {
        let pic = |i: usize| -> Element<'_, Msg> {
            match app.slots[i].as_ref().filter(|_| app.shown[i]) {
                Some(slot) => shader(video::Screen(slot.clone()))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
                None => text("esperando...").into(),
            }
        };
        column![text("medir_tela"), row![pic(0), pic(1)]].into()
    }

    pub fn run(watched: Option<RtcVideoTrack>, preview: Option<RtcVideoTrack>) {
        let tracks = std::sync::Mutex::new(Some((watched, preview)));
        iced::application(
            move || {
                let (watched, preview) = tracks.lock().unwrap().take().unwrap_or_default();
                let mut tasks = Vec::new();
                let mut handles = Vec::new();
                let mut slots = [None, None];
                if let Some(t) = watched {
                    let (task, h, slot) = feed(0, t, (1600, 900), Duration::ZERO);
                    tasks.push(task);
                    handles.push(h);
                    slots[0] = Some(slot);
                }
                if let Some(t) = preview {
                    let (task, h, slot) = feed(1, t, screen::PREVIEW, screen::PREVIEW_GAP);
                    tasks.push(task);
                    handles.push(h);
                    slots[1] = Some(slot);
                }
                (App { slots, shown: [false, false], _feeds: handles }, Task::batch(tasks))
            },
            update,
            view,
        )
        .run()
        .expect("janela");
    }
}
