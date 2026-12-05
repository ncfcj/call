//! Compartilhamento de tela (`.scratch/compartilhamento-de-tela`, issue 01). A captura é a do
//! próprio SDK do LiveKit (`DesktopCapturer`, Windows Graphics Capture), numa thread que entrega
//! os quadros ao `NativeVideoSource` da faixa `Screenshare`. Quem assiste converte cada quadro
//! recebido em RGBA para uma imagem do iced.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use iced::{
    futures::{Stream, StreamExt},
    widget::image,
};
use livekit::{
    options::{TrackPublishOptions, VideoEncoding},
    prelude::{LocalTrack, LocalVideoTrack, RemoteVideoTrack, Room, TrackSource},
    webrtc::{
        desktop_capturer::{
            CaptureError, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions,
            DesktopFrame,
        },
        native::yuv_helper,
        video_frame::{I420Buffer, VideoBuffer, VideoFrame, VideoRotation},
        video_source::{RtcVideoSource, VideoResolution, native::NativeVideoSource},
        video_stream::native::NativeVideoStream,
    },
};

/// Um perfil só por enquanto (os dois perfis são a issue 03): texto legível, poucos quadros.
const MAX_W: u32 = 1920;
const MAX_H: u32 = 1080;
const FPS: u64 = 15;
const BITRATE: u64 = 3_000_000;

/// Uma tela ou uma janela que dá para compartilhar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: u64,
    pub title: String,
    pub window: bool,
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.title)
    }
}

/// As telas (numeradas) e as janelas abertas com título.
pub fn sources() -> Vec<Source> {
    let list = |kind, window| {
        DesktopCapturer::new(DesktopCapturerOptions::new(kind))
            .map(|c| c.get_source_list())
            .unwrap_or_default()
            .into_iter()
            .map(move |s| Source { id: s.id(), title: s.title(), window })
    };
    let screens = list(DesktopCaptureSourceType::Screen, false)
        .enumerate()
        .map(|(i, s)| Source { title: format!("Tela {}", i + 1), ..s });
    let windows = list(DesktopCaptureSourceType::Window, true).filter(|s| !s.title.is_empty());
    screens.chain(windows).collect()
}

/// O compartilhamento no ar. `stop` avisa a thread, que despublica a faixa.
#[derive(Debug, Clone)]
pub struct Share {
    stop: Arc<AtomicBool>,
}

impl Share {
    /// Ainda no ar: a janela compartilhada fechar também para.
    pub fn live(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Começa a capturar `source` e publica a faixa na sala.
pub async fn start(room: Arc<Room>, source: Source) -> Result<Share, String> {
    let video = NativeVideoSource::new(VideoResolution { width: MAX_W, height: MAX_H }, true);
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel();
    let rt = tokio::runtime::Handle::current();
    {
        let (video, stop, room) = (video.clone(), stop.clone(), room.clone());
        std::thread::spawn(move || capture(&source, &video, &stop, &ready_tx, &rt, &room));
    }
    tokio::task::spawn_blocking(move || ready_rx.recv())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|_| "a captura não começou".to_owned())??;
    let track = LocalVideoTrack::create_video_track("screen", RtcVideoSource::Native(video));
    let options = TrackPublishOptions {
        source: TrackSource::Screenshare,
        video_encoding: Some(VideoEncoding { max_bitrate: BITRATE, max_framerate: FPS as f64 }),
        // Grupos pequenos: uma camada só basta.
        simulcast: false,
        ..Default::default()
    };
    let share = Share { stop };
    let published = room.local_participant().publish_track(LocalTrack::Video(track), options).await;
    if let Err(err) = published {
        share.stop();
        return Err(err.to_string());
    }
    // A janela fechou enquanto publicava: a thread já saiu sem ver a faixa.
    if !share.live() {
        unpublish(&room).await;
        return Err("a janela fechou".into());
    }
    log::info!("tela: compartilhando");
    Ok(share)
}

/// Tira da sala a sua faixa de tela, se houver.
async fn unpublish(room: &Room) {
    let local = room.local_participant();
    let screens: Vec<_> = local
        .track_publications()
        .into_values()
        .filter(|p| p.source() == TrackSource::Screenshare)
        .map(|p| p.sid())
        .collect();
    for sid in screens {
        let _ = local.unpublish_track(&sid).await;
    }
}

/// A thread da captura: pede um quadro a cada 1/FPS s até mandarem parar ou a fonte sumir
/// (janela fechada), e aí tira a faixa da sala.
fn capture(
    source: &Source,
    video: &NativeVideoSource,
    stop: &Arc<AtomicBool>,
    ready: &mpsc::Sender<Result<(), String>>,
    rt: &tokio::runtime::Handle,
    room: &Room,
) {
    let kind = if source.window {
        DesktopCaptureSourceType::Window
    } else {
        DesktopCaptureSourceType::Screen
    };
    let mut options = DesktopCapturerOptions::new(kind);
    options.set_include_cursor(true);
    let Some(mut capturer) = DesktopCapturer::new(options) else {
        let _ = ready.send(Err("o Windows não deixou capturar a tela".into()));
        return;
    };
    let Some(found) = capturer.get_source_list().into_iter().find(|s| s.id() == source.id) else {
        let _ = ready.send(Err("a janela não está mais aberta".into()));
        return;
    };
    let (video, ended) = (video.clone(), stop.clone());
    capturer.start_capture(Some(found), move |res| match res {
        Ok(frame) => push(&video, &frame),
        Err(CaptureError::Permanent) => ended.store(true, Ordering::Relaxed),
        Err(CaptureError::Temporary) => {}
    });
    let _ = ready.send(Ok(()));
    while !stop.load(Ordering::Relaxed) {
        capturer.capture_frame();
        std::thread::sleep(Duration::from_millis(1000 / FPS));
    }
    drop(capturer);
    rt.block_on(unpublish(room));
    log::info!("tela: parou");
}

/// O quadro da captura (BGRA, o "ARGB" do libyuv) em I420, reduzido para caber no perfil.
fn push(video: &NativeVideoSource, frame: &DesktopFrame) {
    let (w, h) = (frame.width(), frame.height());
    if w <= 0 || h <= 0 {
        return;
    }
    let mut i420 = I420Buffer::new(w.unsigned_abs(), h.unsigned_abs());
    let (sy, su, sv) = i420.strides();
    let (dy, du, dv) = i420.data_mut();
    yuv_helper::argb_to_i420(frame.data(), frame.stride(), dy, sy, du, su, dv, sv, w, h);
    let (sw, sh) = fit(w.unsigned_abs(), h.unsigned_abs());
    let buffer = if (sw, sh) == (w.unsigned_abs(), h.unsigned_abs()) {
        i420
    } else {
        i420.scale(sw.cast_signed(), sh.cast_signed())
    };
    video.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, buffer));
}

/// O tamanho de envio: o original, ou reduzido sem distorcer até caber em `MAX_W` x `MAX_H`,
/// sempre par (o I420 divide a cor em blocos de 2x2).
// Os valores ficam entre 2 e MAX_W: não há o que truncar nem sinal a perder.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn fit(w: u32, h: u32) -> (u32, u32) {
    let scale =
        f64::min(1.0, f64::min(f64::from(MAX_W) / f64::from(w), f64::from(MAX_H) / f64::from(h)));
    let even = |v: f64| ((v as u32) & !1).max(2);
    (even(f64::from(w) * scale), even(f64::from(h) * scale))
}

/// Os quadros da tela de alguém, já como imagem para o iced. A fila do SDK guarda só o último:
/// se a tela atrasa, pula quadros em vez de acumular.
pub fn frames(track: &RemoteVideoTrack) -> impl Stream<Item = image::Handle> + use<> {
    NativeVideoStream::new(track.rtc_track()).map(|frame| {
        let i420 = frame.buffer.to_i420();
        let (w, h) = (i420.width(), i420.height());
        let (sy, su, sv) = i420.strides();
        let (y, u, v) = i420.data();
        let mut rgba = vec![0; (w * h * 4) as usize];
        // O "ABGR" do libyuv é R, G, B, A na memória.
        yuv_helper::i420_to_abgr(
            y,
            sy,
            u,
            su,
            v,
            sv,
            &mut rgba,
            w * 4,
            w.cast_signed(),
            h.cast_signed(),
        );
        image::Handle::from_rgba(w, h, rgba)
    })
}

/// Os quadros da faixa `sid` enquanto ela for a assistida.
pub fn subscription(sid: String, track: RemoteVideoTrack) -> iced::Subscription<image::Handle> {
    iced::Subscription::run_with(Watched { sid, track }, |w| frames(&w.track))
}

/// Uma subscription por faixa: trocar de tela assistida troca a subscription.
struct Watched {
    sid: String,
    track: RemoteVideoTrack,
}

impl std::hash::Hash for Watched {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.sid.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn fit_keeps_small_sizes_and_shrinks_big_ones_without_distortion() {
        assert_eq!(fit(1280, 720), (1280, 720));
        assert_eq!(fit(1920, 1080), (1920, 1080));
        assert_eq!(fit(3840, 2160), (1920, 1080));
        // Ultrawide: a largura manda.
        assert_eq!(fit(3440, 1440), (1920, 802));
        // Janela ímpar fica par.
        assert_eq!(fit(801, 601), (800, 600));
        // Janela alta e fina: a altura manda.
        assert_eq!(fit(500, 2000), (270, 1080));
    }
}
