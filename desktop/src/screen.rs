//! Compartilhamento de tela (`.scratch/compartilhamento-de-tela`). A captura é a do próprio SDK do
//! LiveKit (`DesktopCapturer`, Windows Graphics Capture), numa thread que entrega os quadros ao
//! `NativeVideoSource` da faixa `Screenshare`; o som de uma janela vem do `loopback`. Quem assiste
//! converte cada quadro recebido em RGBA para uma imagem do iced.

use std::{
    fmt,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

use iced::{
    futures::{Stream, StreamExt},
    widget::image,
};
use livekit::{
    options::{TrackPublishOptions, VideoEncoding, VideoPreset},
    prelude::{LocalAudioTrack, LocalTrack, LocalVideoTrack, Room, TrackSource},
    track::VideoQuality,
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

    /// O tamanho publicado de uma fonte `source` nesta qualidade: nunca maior que a fonte.
    fn size(self, source: (u32, u32)) -> (u32, u32) {
        fit(source.0, source.1, self.max())
    }

    /// A qualidade mais baixa, no mesmo fps, que publica `source` do mesmo tamanho que esta:
    /// "4K 60fps" numa tela 2560x1440 é "2K 60fps".
    pub fn capped(self, source: (u32, u32)) -> Self {
        let size = self.size(source);
        QUALITIES
            .into_iter()
            .filter(|q| q.fps == self.fps && q.height <= self.height && q.size(source) == size)
            .min_by_key(|q| q.height)
            .unwrap_or(self)
    }
}

/// Uns 0,05 bit por pixel por quadro: 1080p 60 fps dá uns 6 Mbps.
pub(crate) fn bitrate((w, h): (u32, u32), fps: u32) -> u64 {
    u64::from(w) * u64::from(h) * u64::from(fps) / 20
}

/// As camadas do simulcast de uma transmissão publicada em `size`, da menor para a maior, como
/// o SDK as monta: com o lado maior a partir de 960 px, três (um quarto, metade e a inteira); de
/// 480 a 959, duas; abaixo, só a inteira.
pub fn layers(size: (u32, u32)) -> Vec<(u32, u32)> {
    let (w, h) = size;
    let part = |d: u32| fit(w, h, (w / d, h / d));
    match w.max(h) {
        960.. => vec![part(4), part(2), size],
        480.. => vec![part(2), size],
        _ => vec![size],
    }
}

/// As camadas menores (sem a inteira), no fps da principal até 30 e o bitrate pela mesma regra.
pub(crate) fn simulcast_presets(size: (u32, u32), fps: u32) -> Vec<VideoPreset> {
    let fps = fps.min(30);
    let mut all = layers(size);
    all.pop();
    all.into_iter()
        .map(|(w, h)| VideoPreset::new(w, h, bitrate((w, h), fps), f64::from(fps)))
        .collect()
}

/// A qualidade do LiveKit da camada `index` de `layers`: a de baixo é a `Low`, e assim por diante.
pub fn layer_quality(index: usize) -> VideoQuality {
    [VideoQuality::Low, VideoQuality::Medium, VideoQuality::High][index.min(2)]
}

/// O texto de quem assiste: a resolução que chega e a do host.
pub fn watching_label(received: Option<(u32, u32)>, host: (u32, u32)) -> String {
    match received {
        Some((_, h)) => format!("Vendo em {h}p · host em {}p", host.1),
        None => format!("Host em {}p", host.1),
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
    /// O tamanho da fonte, medido no primeiro quadro (`None`: não veio a tempo).
    pub source_size: Option<(u32, u32)>,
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
    let stop = Arc::new(AtomicBool::new(false));
    let sids = Arc::new(Mutex::new(Vec::new()));
    let (ready_tx, ready_rx) = mpsc::channel();
    let rt = tokio::runtime::Handle::current();
    {
        let (stop, sids, room, source, rt) =
            (stop.clone(), sids.clone(), room.clone(), source.clone(), rt.clone());
        std::thread::spawn(move || {
            capture(&source, quality, &stop, &ready_tx, &rt, &room, &sids);
        });
    }
    let (video, source_size) = tokio::task::spawn_blocking(move || ready_rx.recv())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|_| "a captura não começou".to_owned())??;
    let size = source_size.map_or(quality.max(), |s| quality.size(s));
    let quality = source_size.map_or(quality, |s| quality.capped(s));
    let track = LocalVideoTrack::create_video_track("screen", RtcVideoSource::Native(video));
    let options = TrackPublishOptions {
        source: TrackSource::Screenshare,
        video_encoding: Some(VideoEncoding {
            max_bitrate: bitrate(size, quality.fps),
            max_framerate: f64::from(quality.fps),
        }),
        // Quem assiste escolhe entre as camadas; sem declarar, a menor da tela sai a 3 fps.
        simulcast: true,
        simulcast_layers: Some(simulcast_presets(size, quality.fps)),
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
    let mut share =
        Share { stop, sids, preview: track, sid, audio: false, source, quality, source_size };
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
    let from = source_size.map_or("desconhecida".to_owned(), |(w, h)| format!("{w}x{h}"));
    log::info!("tela: fonte {from}, compartilhando em {}x{} ({quality})", size.0, size.1);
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
pub(crate) async fn unpublish(room: &Room, sids: &Mutex<Vec<String>>) {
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

/// O que a thread da captura entrega ao começar: a fonte de vídeo, já do tamanho publicado, e o
/// tamanho medido da tela ou janela.
type Ready = Result<(NativeVideoSource, Option<(u32, u32)>), String>;

/// A thread da captura: mede a fonte no primeiro quadro, cria a fonte de vídeo do tamanho que
/// cabe nela e pede um quadro a cada 1/fps s até mandarem parar ou a fonte sumir (janela
/// fechada), e aí tira as faixas da sala.
#[allow(clippy::too_many_arguments)]
fn capture(
    source: &Source,
    quality: Quality,
    stop: &Arc<AtomicBool>,
    ready: &mpsc::Sender<Ready>,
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
    // Até a fonte de vídeo existir, os quadros só dizem o tamanho da tela ou janela.
    let target: Arc<OnceLock<(NativeVideoSource, (u32, u32))>> = Arc::default();
    let seen = Arc::new(Mutex::new(None));
    let (slot, measured, ended) = (target.clone(), seen.clone(), stop.clone());
    capturer.start_capture(Some(found), move |res| match res {
        Ok(frame) => match slot.get() {
            Some((video, max)) => push(video, &frame, *max),
            None if frame.width() > 0 && frame.height() > 0 => {
                *measured.lock().unwrap() =
                    Some((frame.width().unsigned_abs(), frame.height().unsigned_abs()));
            }
            None => {}
        },
        Err(CaptureError::Permanent) => ended.store(true, Ordering::Relaxed),
        Err(CaptureError::Temporary) => {}
    });
    // A primeira volta da captura de janela costuma vir vazia; sem quadro em meio segundo
    // (janela minimizada), fica o tamanho da qualidade.
    for _ in 0..20 {
        capturer.capture_frame();
        if seen.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let source_size = *seen.lock().unwrap();
    let max = source_size.map_or(quality.max(), |s| quality.size(s));
    // A fonte de vídeo do SDK cria uma tarefa do tokio: fora do runtime, entra em pânico.
    let video = {
        let _runtime = rt.enter();
        NativeVideoSource::new(VideoResolution { width: max.0, height: max.1 }, true)
    };
    let _ = target.set((video.clone(), max));
    let _ = ready.send(Ok((video, source_size)));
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

/// O maior tamanho em que os quadros de uma faixa viram imagem. Pode mudar com a faixa no ar: o
/// bloco da tela assistida cresce e diminui com a janela, e converter maior que ele é CPU jogada
/// fora (um quadro 4K em RGBA tem 33 MB).
#[derive(Debug, Clone)]
pub struct Limit(Arc<AtomicU64>);

impl Limit {
    pub fn new(max: (u32, u32)) -> Self {
        Self(Arc::new(AtomicU64::new(pack(max))))
    }

    pub fn set(&self, max: (u32, u32)) {
        self.0.store(pack(max), Ordering::Relaxed);
    }

    pub fn get(&self) -> (u32, u32) {
        let v = self.0.load(Ordering::Relaxed);
        // As duas metades de 32 bits do `pack`.
        #[allow(clippy::cast_possible_truncation)]
        ((v >> 32) as u32, v as u32)
    }
}

fn pack((w, h): (u32, u32)) -> u64 {
    (u64::from(w) << 32) | u64::from(h)
}

/// Os quadros de uma faixa de tela, já como imagem para o iced, reduzidos até `limit`, com o
/// tamanho em que chegaram. A fila do SDK guarda só o último: se a tela atrasa, pula quadros em
/// vez de acumular.
pub fn frames(
    track: RtcVideoTrack,
    limit: Limit,
) -> impl Stream<Item = (image::Handle, (u32, u32))> + Send + 'static {
    NativeVideoStream::new(track).map(move |frame| {
        let i420 = frame.buffer.to_i420();
        let received = (i420.width(), i420.height());
        (rgba(&shrink(i420, limit.get())), received)
    })
}

/// A camada que a "Automática" pede: a menor de `layers` (da menor para a maior, a última é a do
/// host) que ainda enche `area`, o bloco na tela em pixels, sem esticar. Sem nenhuma que encha,
/// a maior.
pub fn auto_layer(layers: &[(u32, u32)], area: (u32, u32)) -> usize {
    let Some(&(w, h)) = layers.last() else { return 0 };
    let shown = fit(w, h, area);
    // O `fit` arredonda para par: 2 px de folga.
    layers
        .iter()
        .position(|&(lw, lh)| lw + 2 >= shown.0 && lh + 2 >= shown.1)
        .unwrap_or(layers.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::{
        Limit, PREVIEW, QUALITIES, Quality, VideoQuality, auto_layer, bitrate, fit, layer_quality,
        layers, simulcast_presets, watching_label,
    };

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
        let full_hd = bitrate((1920, 1080), 60);
        assert!((5_000_000..8_000_000).contains(&full_hd), "{full_hd}");
    }

    #[test]
    fn the_source_caps_the_published_size_and_the_quality() {
        let q = |height, fps| Quality { height, fps };
        // (fonte, qualidade pedida, tamanho publicado, qualidade guardada)
        let cases = [
            ((3840, 2160), q(2160, 60), (3840, 2160), q(2160, 60)),
            ((3840, 2160), q(1080, 30), (1920, 1080), q(1080, 30)),
            ((2560, 1440), q(2160, 60), (2560, 1440), q(1440, 60)),
            ((2560, 1440), q(1080, 60), (1920, 1080), q(1080, 60)),
            ((1920, 1080), q(2160, 30), (1920, 1080), q(1080, 30)),
            // Ultrawide: o 4K publica a largura toda; o 2K já reduz.
            ((3440, 1440), q(2160, 60), (3440, 1440), q(2160, 60)),
            ((3440, 1440), q(1440, 60), (2560, 1070), q(1440, 60)),
            ((800, 600), q(2160, 60), (800, 600), q(720, 60)),
            ((800, 600), q(480, 30), (640, 480), q(480, 30)),
        ];
        for (source, asked, size, kept) in cases {
            assert_eq!(asked.size(source), size, "{source:?} em {asked}");
            assert_eq!(asked.capped(source), kept, "{source:?} em {asked}");
            assert_eq!(kept.size(source), size);
        }
        // O bitrate segue o publicado: 4K numa tela 1440p gasta o de 1440p.
        let asked = q(2160, 60);
        assert_eq!(bitrate(asked.size((2560, 1440)), 60), bitrate(q(1440, 60).max(), 60));
    }

    #[test]
    fn layers_follow_the_published_size_like_the_sdk() {
        assert_eq!(layers((3840, 2160)), [(960, 540), (1920, 1080), (3840, 2160)]);
        assert_eq!(layers((2560, 1440)), [(640, 360), (1280, 720), (2560, 1440)]);
        assert_eq!(layers((3440, 1440)), [(860, 360), (1720, 720), (3440, 1440)]);
        assert_eq!(layers((800, 600)), [(400, 300), (800, 600)]);
        assert_eq!(layers((400, 300)), [(400, 300)]);
        // Nunca acima do host: a maior é a publicada.
        for size in [(3840, 2160), (1920, 1080), (800, 600), (400, 300)] {
            assert_eq!(layers(size).last(), Some(&size));
            assert!(layers(size).windows(2).all(|w| w[0].1 < w[1].1));
        }
        // As menores vão ao SDK sem a inteira, a no máximo 30 fps.
        let presets = simulcast_presets((3840, 2160), 60);
        let sizes: Vec<_> = presets.iter().map(|p| (p.width, p.height)).collect();
        assert_eq!(sizes, [(960, 540), (1920, 1080)]);
        assert!(presets.iter().all(|p| p.encoding.max_framerate == 30.0));
        assert_eq!(presets[1].encoding.max_bitrate, bitrate((1920, 1080), 30));
        assert!(simulcast_presets((400, 300), 30).is_empty());
        assert_eq!(layer_quality(0), VideoQuality::Low);
        assert_eq!(layer_quality(2), VideoQuality::High);
    }

    #[test]
    fn watching_label_says_what_arrives_and_what_the_host_sends() {
        assert_eq!(
            watching_label(Some((1280, 720)), (2560, 1440)),
            "Vendo em 720p · host em 1440p"
        );
        assert_eq!(watching_label(None, (2560, 1440)), "Host em 1440p");
    }

    #[test]
    fn auto_layer_picks_the_smallest_that_fills_the_block() {
        let host = layers((1920, 1080));
        assert_eq!(host, [(480, 270), (960, 540), (1920, 1080)]);
        // Um bloco pequeno não precisa da 1080p.
        assert_eq!(auto_layer(&host, (400, 225)), 0);
        assert_eq!(auto_layer(&host, (800, 450)), 1);
        assert_eq!(auto_layer(&host, (960, 540)), 1);
        assert_eq!(auto_layer(&host, (1200, 675)), 2);
        // Maior que o host (tela cheia em 4K): a maior, sem esticar.
        assert_eq!(auto_layer(&host, (3840, 2160)), 2);
        // Um bloco alto e estreito: quem manda é a largura.
        assert_eq!(auto_layer(&host, (900, 2000)), 1);
        assert_eq!(auto_layer(&[(1280, 720)], (300, 200)), 0);
    }

    #[test]
    fn limit_keeps_both_sides() {
        let limit = Limit::new((3840, 2160));
        assert_eq!(limit.get(), (3840, 2160));
        // Quem converte guarda um clone: a mudança chega nele.
        let feed = limit.clone();
        limit.set((1366, 700));
        assert_eq!(feed.get(), (1366, 700));
    }
}
