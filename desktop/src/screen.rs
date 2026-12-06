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

/// O maior quadro que quem assiste desenha (o da melhor qualidade).
pub const MAX: (u32, u32) = (3840, 2160);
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

/// A qualidade da transmissão: a altura (a largura segue o 16:9) e os quadros por segundo.
/// Nunca aumenta a fonte: uma tela 1080p em "2160p" sai em 1080p.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quality {
    pub height: u32,
    pub fps: u32,
}

/// As qualidades do diálogo, da melhor (a padrão) para a mais leve.
pub const QUALITIES: [Quality; 9] = [
    Quality { height: 2160, fps: 60 },
    Quality { height: 2160, fps: 30 },
    Quality { height: 1440, fps: 60 },
    Quality { height: 1440, fps: 30 },
    Quality { height: 1080, fps: 60 },
    Quality { height: 1080, fps: 30 },
    Quality { height: 720, fps: 60 },
    Quality { height: 720, fps: 30 },
    Quality { height: 480, fps: 30 },
];

impl Default for Quality {
    fn default() -> Self {
        QUALITIES[0]
    }
}

impl fmt::Display for Quality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.height {
            2160 => write!(f, "4K {}fps", self.fps),
            1440 => write!(f, "2K {}fps", self.fps),
            h => write!(f, "{h}p {}fps", self.fps),
        }
    }
}

impl Quality {
    fn max(self) -> (u32, u32) {
        (self.height * 16 / 9, self.height)
    }

    /// Uns 0,05 bit por pixel por quadro: 1080p 60 fps dá uns 6 Mbps.
    fn bitrate(self) -> u64 {
        let (w, h) = self.max();
        u64::from(w) * u64::from(h) * u64::from(self.fps) / 20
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

/// O compartilhamento no ar. `stop` avisa as threads, que despublicam as faixas dele (`sids`):
/// as de outro compartilhamento, que o substitui, ficam.
#[derive(Clone)]
pub struct Share {
    stop: Arc<AtomicBool>,
    sids: Arc<Mutex<Vec<String>>>,
    /// A sua faixa de tela, para a prévia.
    pub preview: LocalVideoTrack,
    /// Muda a cada compartilhamento: a prévia troca junto.
    pub sid: String,
    /// Com o som da janela.
    pub audio: bool,
    /// O que está no ar e como: trocar a qualidade recomeça com a mesma fonte.
    pub source: Source,
    pub quality: Quality,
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

/// Começa a capturar `source` em `quality` e publica a faixa na sala; com `audio` e uma janela,
/// também o som dela. Sem o som (Windows antigo, processo protegido), a imagem segue sozinha.
pub async fn start(
    room: Arc<Room>,
    source: Source,
    audio: bool,
    quality: Quality,
) -> Result<Share, String> {
    let (width, height) = quality.max();
    let video = NativeVideoSource::new(VideoResolution { width, height }, true);
    let stop = Arc::new(AtomicBool::new(false));
    let sids = Arc::new(Mutex::new(Vec::new()));
    let (ready_tx, ready_rx) = mpsc::channel();
    let rt = tokio::runtime::Handle::current();
    {
        let (video, stop, sids, room, source, rt) =
            (video.clone(), stop.clone(), sids.clone(), room.clone(), source.clone(), rt.clone());
        std::thread::spawn(move || {
            capture(&source, quality, &video, &stop, &ready_tx, &rt, &room, &sids);
        });
    }
    tokio::task::spawn_blocking(move || ready_rx.recv())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|_| "a captura não começou".to_owned())??;
    let track = LocalVideoTrack::create_video_track("screen", RtcVideoSource::Native(video));
    let options = TrackPublishOptions {
        source: TrackSource::Screenshare,
        video_encoding: Some(VideoEncoding {
            max_bitrate: quality.bitrate(),
            max_framerate: f64::from(quality.fps),
        }),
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
    sids.lock().unwrap().push(sid.clone());
    let mut share = Share { stop, sids, preview: track, sid, audio: false, source, quality };
    // A janela fechou enquanto publicava: a thread já saiu sem ver a faixa.
    if !share.live() {
        unpublish(&room, &share.sids).await;
        return Err("a janela fechou".into());
    }
    if audio && share.source.window {
        match start_audio(&room, &share.source, &share.stop, &share.sids, &rt).await {
            Ok(()) => share.audio = true,
            Err(err) => log::warn!("tela: sem o som da janela ({err})"),
        }
    }
    log::info!("tela: compartilhando em {quality}");
    Ok(share)
}

/// Publica o som do processo da janela `source` e o captura numa thread até `stop`.
async fn start_audio(
    room: &Arc<Room>,
    source: &Source,
    stop: &Arc<AtomicBool>,
    sids: &Arc<Mutex<Vec<String>>>,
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
    let published = room
        .local_participant()
        .publish_track(LocalTrack::Audio(track), options)
        .await
        .map_err(|err| err.to_string())?;
    sids.lock().unwrap().push(published.sid().to_string());
    // Parou enquanto publicava: a thread da imagem já despublicou o que via.
    if stop.load(Ordering::Relaxed) {
        unpublish(room, sids).await;
        return Ok(());
    }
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

/// Tira da sala as faixas deste compartilhamento (a tela e o som dela, se houver).
async fn unpublish(room: &Room, sids: &Mutex<Vec<String>>) {
    let local = room.local_participant();
    let mine: Vec<String> = std::mem::take(&mut *sids.lock().unwrap());
    let found: Vec<_> = local
        .track_publications()
        .into_values()
        .filter(|p| mine.iter().any(|sid| sid.as_str() == p.sid().as_str()))
        .map(|p| p.sid())
        .collect();
    for sid in found {
        let _ = local.unpublish_track(&sid).await;
    }
}

/// A thread da captura: pede um quadro a cada 1/fps s até mandarem parar ou a fonte sumir
/// (janela fechada), e aí tira as faixas da sala.
#[allow(clippy::too_many_arguments)]
fn capture(
    source: &Source,
    quality: Quality,
    video: &NativeVideoSource,
    stop: &Arc<AtomicBool>,
    ready: &mpsc::Sender<Result<(), String>>,
    rt: &tokio::runtime::Handle,
    room: &Room,
    sids: &Mutex<Vec<String>>,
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
        Ok(frame) => push(&video, &frame, quality.max()),
        Err(CaptureError::Permanent) => ended.store(true, Ordering::Relaxed),
        Err(CaptureError::Temporary) => {}
    });
    let _ = ready.send(Ok(()));
    let step = Duration::from_secs(1) / quality.fps;
    let mut next = std::time::Instant::now();
    let mut tick = 0;
    while !stop.load(Ordering::Relaxed) {
        capturer.capture_frame();
        // No ritmo do fps, descontando o tempo da captura (a 60 fps ele pesa).
        next += step;
        let now = std::time::Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
        // A captura de janela não avisa quando ela fecha: confere uma vez por segundo.
        tick += 1;
        if source.window && tick % quality.fps == 0 && !loopback::window_alive(source.id) {
            log::info!("tela: a janela fechou");
            stop.store(true, Ordering::Relaxed);
        }
    }
    drop(capturer);
    rt.block_on(unpublish(room, sids));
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

fn push(video: &NativeVideoSource, frame: &DesktopFrame, max: (u32, u32)) {
    if let Some(buffer) = i420_of(frame, max) {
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
    use super::{PREVIEW, QUALITIES, Quality, fit};

    #[test]
    fn fit_keeps_small_sizes_and_shrinks_big_ones_without_distortion() {
        let full_hd = Quality { height: 1080, fps: 60 }.max();
        assert_eq!(full_hd, (1920, 1080));
        assert_eq!(fit(1280, 720, full_hd), (1280, 720));
        assert_eq!(fit(1920, 1080, full_hd), (1920, 1080));
        assert_eq!(fit(3840, 2160, full_hd), (1920, 1080));
        // Ultrawide: a largura manda.
        assert_eq!(fit(3440, 1440, full_hd), (1920, 802));
        // Janela ímpar fica par.
        assert_eq!(fit(801, 601, full_hd), (800, 600));
        // Janela alta e fina: a altura manda.
        assert_eq!(fit(500, 2000, full_hd), (270, 1080));
        // A prévia de uma tela 1080p.
        assert_eq!(fit(1920, 1080, PREVIEW), (640, 360));
    }

    #[test]
    fn qualities_go_from_the_best_down_and_the_best_is_the_default() {
        assert_eq!(Quality::default(), QUALITIES[0]);
        assert_eq!(QUALITIES[0].max(), (3840, 2160));
        assert_eq!(QUALITIES[0].to_string(), "4K 60fps");
        assert_eq!(QUALITIES[3].to_string(), "2K 30fps");
        assert_eq!(QUALITIES[4].to_string(), "1080p 60fps");
        assert!(QUALITIES.windows(2).all(|w| w[0].height >= w[1].height));
        let full_hd = Quality { height: 1080, fps: 60 }.bitrate();
        assert!((5_000_000..8_000_000).contains(&full_hd), "{full_hd}");
    }
}
