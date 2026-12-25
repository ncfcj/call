//! Medidor da transmissão de tela pelo Nexus, fora do app: roda o código real do `screen.rs` (a
//! captura, a conversão na GPU, o codificador e a prévia) e do `nexus_screen.rs` (o decodificador
//! de quem assiste) contra um Nexus, com quem transmite e quem assiste no mesmo processo. Mostra a
//! memória do processo e os quadros por segundo a cada 2 s e, no fim, o resumo: o pico e quanto a
//! memória cresceu por hora depois do primeiro minuto (um vazamento aparece aí).
//!
//! Precisa de um Nexus rodando e do segredo dele (para assinar os tokens, sem o servidor do Call):
//!
//! ```powershell
//! # Num terminal, no repositório do Nexus:
//! $env:NEXUS_SEGREDO = "um-segredo-qualquer-com-mais-de-32-caracteres"
//! cargo run --release -p nexus-sfu
//! # Em outro, no do Call (1 hora, 1080p60, salvando no arquivo):
//! $env:NEXUS_SEGREDO = "um-segredo-qualquer-com-mais-de-32-caracteres"
//! cargo run --release -p call-desktop --example medir_tela -- 3600 --qualidade 1080x60 | Tee-Object medir.txt
//! ```
//!
//! Opções: `<segundos>` (60), `--qualidade <altura>x<fps>` (1080x30), `--fonte <trecho do
//! título>` (a Tela 1 por padrão; uma janela pelo título), `--som` (com o som da janela),
//! `--sem-assistir` (ninguém recebe, e por isso nada é codificado), `--sem-previa`, `--janela`
//! (desenha a tela assistida e a prévia numa janela do iced, pelo mesmo caminho do app), `--url`
//! (`ws://127.0.0.1:7880/rtc`) e
//! `--segredo` (ou a variável `NEXUS_SEGREDO`).
#![allow(
    clippy::print_stdout,
    dead_code,
    unused_imports,
    reason = "ferramenta de medição: escreve no console e usa só parte dos módulos do app"
)]

#[path = "../src/capture.rs"]
mod capture;
#[path = "../src/i420.rs"]
mod i420;
#[path = "../src/latency.rs"]
mod latency;
#[path = "../src/loopback.rs"]
mod loopback;
#[path = "../src/memory.rs"]
mod memory;
#[path = "../src/nexus_screen.rs"]
mod nexus_screen;
#[path = "../src/pace.rs"]
mod pace;
#[path = "../src/remote.rs"]
mod remote;
#[path = "../src/screen.rs"]
mod screen;
#[path = "../src/turn.rs"]
mod turn;
#[path = "../src/video.rs"]
mod video;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use iced::futures::StreamExt;
use nexus_cliente::{Aviso, Cliente, Opcoes, ParticipanteId, TipoDePublicacao};
use nexus_proto::token::{self, Permissao};

static WATCHED: AtomicU64 = AtomicU64::new(0);
static PREVIEW: AtomicU64 = AtomicU64::new(0);
static SHOWN: AtomicU64 = AtomicU64::new(0);
/// O atraso da tela assistida, em ms (só com `--janela`: conta até o desenho).
static LATENCY: AtomicU64 = AtomicU64::new(0);

const SALA: &str = "medir-tela";

struct Options {
    seconds: u64,
    quality: screen::Quality,
    source: Option<String>,
    audio: bool,
    watch: bool,
    preview: bool,
    window: bool,
    url: String,
    secret: String,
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
        url: "ws://127.0.0.1:7880/rtc".into(),
        secret: std::env::var("NEXUS_SEGREDO").unwrap_or_default(),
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
            "--segredo" => o.secret = args.next().unwrap_or_default(),
            n => o.seconds = n.parse().expect("segundos"),
        }
    }
    assert!(!o.secret.is_empty(), "falta o segredo do Nexus: --segredo ou NEXUS_SEGREDO");
    o
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Um token do Nexus assinado aqui mesmo, como o servidor do Call faz.
fn token(o: &Options, identity: &str) -> String {
    let permissao = Permissao {
        identidade: identity.into(),
        nome: identity.into(),
        sala: SALA.into(),
        publicar: true,
        expira: now_secs() + o.seconds + 3600,
    };
    token::assinar(&permissao, o.secret.as_bytes())
}

fn entrar(o: &Options, identity: &str, recebe_tela: bool) -> Opcoes {
    Opcoes {
        url: o.url.clone(),
        token: token(o, identity),
        publicar: true,
        recebe_tela,
        recebe_camera: false,
        escolhe_telas: true,
        escolhe_cameras: false,
        controle: false,
    }
}

fn main() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let o = options();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let start = memory::private_bytes().map_or(0, memory::mb);
    println!("memória no começo: {start} MB");
    let (share, watched) = rt.block_on(setup(&o));
    let preview = o.preview.then(|| share.preview.0.clone());
    let _guard = rt.enter();
    let stop = Arc::new(AtomicBool::new(false));
    let report = rt.spawn(report(o.seconds, stop.clone()));
    if o.window {
        window::run(watched, preview, stop);
    } else {
        if let Some(tap) = watched {
            rt.spawn(drain(tap, &WATCHED));
        }
        if let Some(tap) = preview {
            rt.spawn(drain(tap, &PREVIEW));
        }
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    share.stop();
    let _ = rt.block_on(report);
}

/// Entra quem transmite (e quem assiste), começa a tela e liga o decodificador de quem assiste.
async fn setup(o: &Options) -> (screen::Share, Option<video::Tap>) {
    let (host, mut host_events) =
        Cliente::entrar(entrar(o, "transmite", false)).await.expect("o Nexus não respondeu");
    // O Nexus pede o quadro-chave por aqui: a captura manda o próximo como chave.
    let keyframe = Arc::new(AtomicBool::new(true));
    {
        let keyframe = keyframe.clone();
        tokio::spawn(async move {
            while let Some(aviso) = host_events.recv().await {
                match aviso {
                    Aviso::PodeMostrarTela | Aviso::PedidoDeQuadroChave => {
                        keyframe.store(true, Ordering::Relaxed);
                    }
                    Aviso::Caiu(motivo) | Aviso::Removido(motivo) => {
                        println!("quem transmite caiu: {motivo}");
                        break;
                    }
                    _ => {}
                }
            }
        });
    }
    let sources = screen::sources();
    let source = match &o.source {
        Some(part) => sources.iter().find(|s| s.title.contains(part.as_str())),
        None => sources.first(),
    }
    .expect("nenhuma tela ou janela com esse título")
    .clone();
    println!("fonte: {} ({})", source.title, o.quality);
    let host = Arc::new(host);
    let link = screen::NexusLink {
        publish: Box::new({
            let (host, audio) = (host.clone(), o.audio && source.window);
            move || {
                let ended = host.clone();
                let end = move || ended.parar_tela();
                Some(turn::Turn::take(&Arc::default(), end, || host.publicar_tela(audio)))
            }
        }),
        clock: host.relogio(),
        budget: host.banda(),
        keyframe,
    };
    let share = screen::start_nexus(link, source, o.audio, o.quality).await.expect("tela");
    // Quem transmite fica na sala até o fim do processo.
    std::mem::forget(host);
    if !o.watch {
        return (share, None);
    }
    let (viewer, mut events) = Cliente::entrar(entrar(o, "assiste", true)).await.unwrap();
    // O número de quem transmite: na lista de boas-vindas ou quando entrar.
    let mut host_id: Option<ParticipanteId> = None;
    while host_id.is_none() {
        match events.recv().await.expect("a sala de quem assiste fechou") {
            Aviso::BemVindo { participantes, .. } => {
                host_id = participantes.iter().find(|p| p.identidade == "transmite").map(|p| p.id);
            }
            Aviso::Entrou(p) if p.identidade == "transmite" => host_id = Some(p.id),
            _ => {}
        }
    }
    let host_id = host_id.unwrap_or_else(|| unreachable!());
    viewer.assistir_tela(host_id, true);
    let watcher = nexus_screen::Watcher::start(host_id, viewer.espectador(), viewer.relogio());
    let tap = watcher.tap();
    tokio::spawn(async move {
        let _viewer = viewer;
        while let Some(aviso) = events.recv().await {
            match aviso {
                Aviso::Tela { de, dados, chegou, .. } if de == host_id => {
                    watcher.push(dados, chegou);
                    let ms = watcher.latency_ms().map_or(0, u64::from);
                    LATENCY.store(ms, Ordering::Relaxed);
                }
                Aviso::Caiu(motivo) | Aviso::Removido(motivo) => {
                    println!("quem assiste caiu: {motivo}");
                    break;
                }
                _ => {}
            }
        }
    });
    (share, Some(tap))
}

/// Sem janela: recebe os quadros como o app, mas sem a GPU (cada um é dado por mostrado).
async fn drain(tap: video::Tap, count: &'static AtomicU64) {
    let slot = video::Slot::new();
    let mut frames = std::pin::pin!(tap.attach(slot));
    while frames.next().await.is_some() {
        count.fetch_add(1, Ordering::Relaxed);
    }
}

/// A memória e os quadros por segundo a cada 2 s; no fim, o resumo.
async fn report(seconds: u64, stop: Arc<AtomicBool>) {
    let begin = Instant::now();
    let mut last = (0, 0, 0);
    let mut peak = 0;
    // A memória depois do primeiro minuto (o app já aqueceu): a base do crescimento.
    let mut warm: Option<(u64, u64)> = None;
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    tick.tick().await;
    while begin.elapsed().as_secs() < seconds && !stop.load(Ordering::Relaxed) {
        tick.tick().await;
        let t = begin.elapsed().as_secs();
        let mb = memory::private_bytes().map_or(0, memory::mb);
        peak = peak.max(mb);
        if t >= 60 && warm.is_none() {
            warm = Some((t, mb));
        }
        let now = (
            WATCHED.load(Ordering::Relaxed),
            PREVIEW.load(Ordering::Relaxed),
            SHOWN.load(Ordering::Relaxed),
        );
        println!(
            "t={t:5}s memória={mb:6} MB  assistida={:3}/s  prévia={:3}/s  na janela={:3}/s  atraso={:3} ms",
            (now.0 - last.0) / 2,
            (now.1 - last.1) / 2,
            (now.2 - last.2) / 2,
            LATENCY.load(Ordering::Relaxed),
        );
        last = now;
    }
    let end = memory::private_bytes().map_or(0, memory::mb);
    let t = begin.elapsed().as_secs();
    println!("--- resumo ({t} s) ---");
    println!("memória: fim {end} MB, pico {peak} MB");
    if let Some((t0, mb0)) = warm.filter(|(t0, _)| t > *t0 + 60) {
        // MB por hora entre o primeiro minuto e o fim.
        #[allow(clippy::cast_precision_loss, reason = "MB e segundos pequenos")]
        let per_hour = (end as f64 - mb0 as f64) * 3600.0 / (t - t0) as f64;
        println!("depois do 1º minuto: {mb0} MB → {end} MB ({per_hour:+.0} MB por hora)");
    }
    let watched = WATCHED.load(Ordering::Relaxed);
    #[allow(clippy::cast_precision_loss, reason = "contagens pequenas")]
    let fps = watched as f64 / t.max(1) as f64;
    println!("quadros assistidos: {watched} ({fps:.1} por segundo em média)");
    stop.store(true, Ordering::Relaxed);
}

/// A janela do iced com a tela assistida e a prévia, pelo mesmo caminho do app: cada quadro vai
/// para a `Slot`, a mensagem faz redesenhar e o `video::Screen` o sobe para a GPU.
mod window {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    };

    use iced::{
        Element, Length, Subscription, Task,
        widget::{column, row, shader, text},
    };

    use super::{PREVIEW, SHOWN, WATCHED, video};

    #[derive(Debug, Clone, Copy)]
    enum Msg {
        Ready(usize),
        Tick,
    }

    struct App {
        slots: [Option<Arc<video::Slot>>; 2],
        shown: [bool; 2],
        stop: Arc<AtomicBool>,
        _feeds: Vec<iced::task::Handle>,
    }

    fn feed(index: usize, tap: &video::Tap) -> (Task<Msg>, iced::task::Handle, Arc<video::Slot>) {
        let count = if index == 0 { &WATCHED } else { &PREVIEW };
        let slot = video::Slot::new();
        let (task, handle) = Task::run(tap.attach(slot.clone()), move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            Msg::Ready(index)
        })
        .abortable();
        (task, handle.abort_on_drop(), slot)
    }

    fn update(app: &mut App, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Ready(i) => {
                app.shown[i] = true;
                SHOWN.fetch_add(1, Ordering::Relaxed);
                Task::none()
            }
            // O tempo acabou: fecha a janela.
            Msg::Tick if app.stop.load(Ordering::Relaxed) => iced::exit(),
            Msg::Tick => Task::none(),
        }
    }

    fn view(app: &App) -> Element<'_, Msg> {
        let pic = |i: usize| -> Element<'_, Msg> {
            match app.slots[i].as_ref().filter(|_| app.shown[i]) {
                Some(slot) => shader(video::Screen { slot: slot.clone(), control: None })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
                None => text("esperando...").into(),
            }
        };
        column![text("medir_tela"), row![pic(0), pic(1)]].into()
    }

    pub fn run(watched: Option<video::Tap>, preview: Option<video::Tap>, stop: Arc<AtomicBool>) {
        let closed = stop.clone();
        let taps = std::sync::Mutex::new(Some((watched, preview, stop)));
        iced::application(
            move || {
                let (watched, preview, stop) = taps.lock().unwrap().take().expect("uma vez");
                let mut tasks = Vec::new();
                let mut handles = Vec::new();
                let mut slots = [None, None];
                for (i, tap) in [watched, preview].into_iter().enumerate() {
                    if let Some(tap) = tap {
                        let (task, h, slot) = feed(i, &tap);
                        tasks.push(task);
                        handles.push(h);
                        slots[i] = Some(slot);
                    }
                }
                let app = App { slots, shown: [false, false], stop, _feeds: handles };
                (app, Task::batch(tasks))
            },
            update,
            view,
        )
        .subscription(|_| iced::time::every(Duration::from_millis(500)).map(|_| Msg::Tick))
        .run()
        .expect("janela");
        // Fechar a janela antes do tempo também encerra a medição.
        closed.store(true, Ordering::Relaxed);
    }
}
