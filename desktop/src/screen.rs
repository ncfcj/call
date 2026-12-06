//! Compartilhamento de tela (`.scratch/compartilhamento-de-tela`). A captura é a do próprio SDK do
//! LiveKit (`DesktopCapturer`, Windows Graphics Capture), numa thread que entrega os quadros ao
//! `NativeVideoSource` da faixa `Screenshare`; o som de uma janela vem do `loopback`. Quem assiste
//! converte cada quadro recebido em RGBA para uma imagem do iced.

use std::{
    fmt,
    sync::{
        Arc, Mutex,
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
    prelude::{LocalAudioTrack, LocalTrack, LocalVideoTrack, Room, TrackSource},
    webrtc::{
        audio_frame::AudioFrame,
        audio_source::{AudioSourceOptions, RtcAudioSource, native::NativeAudioSource},
        desktop_capturer::{
            CaptureError, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions,
            DesktopFrame,
        },
        native::yuv_helper,
        prelude::RtcVideoTrack,
        video_frame::{I420Buffer, VideoBuffer, VideoFrame, VideoRotation},
        video_source::{RtcVideoSource, VideoResolution, native::NativeVideoSource},
        video_stream::native::NativeVideoStream,
    },
};

use crate::loopback;

/// Um perfil só por enquanto (os dois perfis são a issue 03): texto legível, poucos quadros.
pub const MAX: (u32, u32) = (1920, 1080);
const FPS: u64 = 15;
const BITRATE: u64 = 3_000_000;
/// A prévia da sua própria tela, num bloco da chamada.
pub const PREVIEW: (u32, u32) = (640, 360);
/// As miniaturas do diálogo de compartilhar.
const THUMB: (u32, u32) = (320, 180);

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

fn kind(window: bool) -> DesktopCaptureSourceType {
    if window { DesktopCaptureSourceType::Window } else { DesktopCaptureSourceType::Screen }
}

/// As telas (numeradas) e as janelas abertas com título.
pub fn sources() -> Vec<Source> {
    // Antes da primeira captura: sem ela, o Windows desenha a borda amarela.
    static ASKED: std::sync::Once = std::sync::Once::new();
    ASKED.call_once(loopback::borderless);
    let list = |window| {
        DesktopCapturer::new(DesktopCapturerOptions::new(kind(window)))
            .map(|c| c.get_source_list())
            .unwrap_or_default()
            .into_iter()
            .map(move |s| Source { id: s.id(), title: s.title(), window })
    };
    let screens =
        list(false).enumerate().map(|(i, s)| Source { title: format!("Tela {}", i + 1), ..s });
    let windows = list(true).filter(|s| !s.title.is_empty());
    screens.chain(windows).collect()
}

/// As miniaturas de `list`, uma a uma, conforme ficam prontas. A que não captura (janela
/// minimizada) fica sem.
pub fn thumbnails(list: Vec<Source>) -> impl Stream<Item = (u64, image::Handle)> {
    let (tx, rx) = iced::futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        for source in list {
            if let Some(thumb) = snapshot(&source)
                && tx.unbounded_send((source.id, thumb)).is_err()
            {
                return;
            }
        }
    });
    rx
}

/// Um quadro só de `source`, já reduzido para miniatura.
fn snapshot(source: &Source) -> Option<image::Handle> {
    let mut capturer = DesktopCapturer::new(DesktopCapturerOptions::new(kind(source.window)))?;
    let found = capturer.get_source_list().into_iter().find(|s| s.id() == source.id)?;
    let got = Arc::new(Mutex::new(None));
    let slot = got.clone();
    capturer.start_capture(Some(found), move |res| {
        if let Ok(frame) = res
            && let Some(i420) = i420_of(&frame, THUMB)
        {
            *slot.lock().unwrap() = Some(rgba(&i420));
        }
    });
    // A primeira volta da captura de janela costuma vir vazia.
    for _ in 0..20 {
        capturer.capture_frame();
        if got.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    got.lock().unwrap().take()
}

/// O compartilhamento no ar. `stop` avisa as threads, que despublicam as faixas.
#[derive(Clone)]
pub struct Share {
    stop: Arc<AtomicBool>,
    /// A sua faixa de tela, para a prévia.
    pub preview: LocalVideoTrack,
    /// Muda a cada compartilhamento: a prévia troca junto.
    pub sid: String,
    /// Com o som da janela.
    pub audio: bool,
}

impl fmt::Debug for Share {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Share").field("sid", &self.sid).finish_non_exhaustive()
    }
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

/// Começa a capturar `source` e publica a faixa na sala; com `audio` e uma janela, também o som
/// dela. Sem o som (Windows antigo, processo protegido), a imagem segue sozinha.
pub async fn start(room: Arc<Room>, source: Source, audio: bool) -> Result<Share, String> {
    let video = NativeVideoSource::new(VideoResolution { width: MAX.0, height: MAX.1 }, true);
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel();
    let rt = tokio::runtime::Handle::current();
    {
        let (video, stop, room, source, rt) =
            (video.clone(), stop.clone(), room.clone(), source.clone(), rt.clone());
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
    let published =
        room.local_participant().publish_track(LocalTrack::Video(track.clone()), options).await;
    let sid = match published {
        Ok(publication) => publication.sid().to_string(),
        Err(err) => {
            stop.store(true, Ordering::Relaxed);
            return Err(err.to_string());
        }
    };
    let mut share = Share { stop, preview: track, sid, audio: false };
    // A janela fechou enquanto publicava: a thread já saiu sem ver a faixa.
    if !share.live() {
        unpublish(&room).await;
        return Err("a janela fechou".into());
    }
    if audio && source.window {
        match start_audio(&room, &source, &share.stop, &rt).await {
            Ok(()) => share.audio = true,
            Err(err) => log::warn!("tela: sem o som da janela ({err})"),
        }
    }
    log::info!("tela: compartilhando");
    Ok(share)
}

/// Publica o som do processo da janela `source` e o captura numa thread até `stop`.
async fn start_audio(
    room: &Arc<Room>,
    source: &Source,
    stop: &Arc<AtomicBool>,
    rt: &tokio::runtime::Handle,
) -> Result<(), String> {
    let pid = loopback::process_of(source.id).ok_or("a janela não tem processo")?;
    // Som do sistema: nada de cancelar eco, ruído ou ganho, que estragam música e vídeo.
    let audio = NativeAudioSource::new(
        AudioSourceOptions::default(),
        loopback::RATE,
        loopback::CHANNELS,
        100,
    );
    let track =
        LocalAudioTrack::create_audio_track("screen-audio", RtcAudioSource::Native(audio.clone()));
    let options =
        TrackPublishOptions { source: TrackSource::ScreenshareAudio, ..Default::default() };
    room.local_participant()
        .publish_track(LocalTrack::Audio(track), options)
        .await
        .map_err(|err| err.to_string())?;
    let (stop, rt) = (stop.clone(), rt.clone());
    std::thread::spawn(move || {
        // O WebRTC quer pedaços de 10 ms.
        const STEP: usize = (loopback::RATE / 100 * loopback::CHANNELS) as usize;
        let mut pending: Vec<i16> = Vec::with_capacity(STEP * 4);
        let result = loopback::capture(pid, &stop, |pcm| {
            pending.extend_from_slice(pcm);
            while pending.len() >= STEP {
                let frame = AudioFrame {
                    data: pending[..STEP].into(),
                    sample_rate: loopback::RATE,
                    num_channels: loopback::CHANNELS,
                    samples_per_channel: loopback::RATE / 100,
                };
                let _ = rt.block_on(audio.capture_frame(&frame));
                pending.drain(..STEP);
            }
        });
        if let Err(err) = result {
            log::warn!("tela: o som da janela parou ({err})");
        }
    });
    Ok(())
}

/// Tira da sala a sua faixa de tela e o som dela, se houver.
async fn unpublish(room: &Room) {
    let local = room.local_participant();
    let screens: Vec<_> = local
        .track_publications()
        .into_values()
        .filter(|p| matches!(p.source(), TrackSource::Screenshare | TrackSource::ScreenshareAudio))
        .map(|p| p.sid())
        .collect();
    for sid in screens {
        let _ = local.unpublish_track(&sid).await;
    }
}

/// A thread da captura: pede um quadro a cada 1/FPS s até mandarem parar ou a fonte sumir
/// (janela fechada), e aí tira as faixas da sala.
fn capture(
    source: &Source,
    video: &NativeVideoSource,
    stop: &Arc<AtomicBool>,
    ready: &mpsc::Sender<Result<(), String>>,
    rt: &tokio::runtime::Handle,
    room: &Room,
) {
    let mut options = DesktopCapturerOptions::new(kind(source.window));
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
    let mut tick = 0;
    while !stop.load(Ordering::Relaxed) {
        capturer.capture_frame();
        std::thread::sleep(Duration::from_millis(1000 / FPS));
        // A captura de janela não avisa quando ela fecha: confere uma vez por segundo.
        tick += 1;
        if source.window && tick % FPS == 0 && !loopback::window_alive(source.id) {
            log::info!("tela: a janela fechou");
            stop.store(true, Ordering::Relaxed);
        }
    }
    drop(capturer);
    rt.block_on(unpublish(room));
    log::info!("tela: parou");
}

/// O quadro da captura (BGRA, o "ARGB" do libyuv) em I420, reduzido para caber em `max`.
fn i420_of(frame: &DesktopFrame, max: (u32, u32)) -> Option<I420Buffer> {
    let (w, h) = (frame.width(), frame.height());
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut i420 = I420Buffer::new(w.unsigned_abs(), h.unsigned_abs());
    let (sy, su, sv) = i420.strides();
    let (dy, du, dv) = i420.data_mut();
    yuv_helper::argb_to_i420(frame.data(), frame.stride(), dy, sy, du, su, dv, sv, w, h);
    Some(shrink(i420, max))
}

/// `i420` reduzido para caber em `max`, ou ele mesmo se já cabe.
fn shrink(mut i420: I420Buffer, max: (u32, u32)) -> I420Buffer {
    let (w, h) = (i420.width(), i420.height());
    let (sw, sh) = fit(w, h, max);
    if (sw, sh) == (w, h) { i420 } else { i420.scale(sw.cast_signed(), sh.cast_signed()) }
}

fn push(video: &NativeVideoSource, frame: &DesktopFrame) {
    if let Some(buffer) = i420_of(frame, MAX) {
        video.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, buffer));
    }
}

/// A imagem do iced de um quadro I420.
fn rgba(i420: &I420Buffer) -> image::Handle {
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
}

/// O tamanho de envio: o original, ou reduzido sem distorcer até caber em `max`, sempre par (o
/// I420 divide a cor em blocos de 2x2).
// Os valores ficam entre 2 e o máximo: não há o que truncar nem sinal a perder.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn fit(w: u32, h: u32, max: (u32, u32)) -> (u32, u32) {
    let scale =
        f64::min(1.0, f64::min(f64::from(max.0) / f64::from(w), f64::from(max.1) / f64::from(h)));
    let even = |v: f64| ((v as u32) & !1).max(2);
    (even(f64::from(w) * scale), even(f64::from(h) * scale))
}

/// Os quadros de uma faixa de tela, já como imagem para o iced, reduzidos até `max`. A fila do
/// SDK guarda só o último: se a tela atrasa, pula quadros em vez de acumular.
fn frames(track: RtcVideoTrack, max: (u32, u32)) -> impl Stream<Item = image::Handle> {
    NativeVideoStream::new(track).map(move |frame| rgba(&shrink(frame.buffer.to_i420(), max)))
}

/// Os quadros da faixa `key` (o sid: trocar de faixa troca a subscription), até `max`.
pub fn subscription(
    key: String,
    track: RtcVideoTrack,
    max: (u32, u32),
) -> iced::Subscription<image::Handle> {
    iced::Subscription::run_with(Feed { key, track, max }, |f| frames(f.track.clone(), f.max))
}

struct Feed {
    key: String,
    track: RtcVideoTrack,
    max: (u32, u32),
}

impl std::hash::Hash for Feed {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX, PREVIEW, fit};

    #[test]
    fn fit_keeps_small_sizes_and_shrinks_big_ones_without_distortion() {
        assert_eq!(fit(1280, 720, MAX), (1280, 720));
        assert_eq!(fit(1920, 1080, MAX), (1920, 1080));
        assert_eq!(fit(3840, 2160, MAX), (1920, 1080));
        // Ultrawide: a largura manda.
        assert_eq!(fit(3440, 1440, MAX), (1920, 802));
        // Janela ímpar fica par.
        assert_eq!(fit(801, 601, MAX), (800, 600));
        // Janela alta e fina: a altura manda.
        assert_eq!(fit(500, 2000, MAX), (270, 1080));
        // A prévia de uma tela 1080p.
        assert_eq!(fit(1920, 1080, PREVIEW), (640, 360));
    }
}
