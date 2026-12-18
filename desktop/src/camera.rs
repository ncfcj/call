//! Câmera na chamada (`.scratch/chamada-de-video`). O SDK do LiveKit não abre câmera: a captura é
//! a do Media Foundation do Windows (`mf`), numa thread que entrega os quadros, em I420, a um
//! destino (`Sink`): no LiveKit, o `NativeVideoSource` da faixa `Camera`; no Nexus, o codificador
//! H.264 do [`crate::nexus_screen`], que manda pela [`Filmadora`]. Numa camada só (sem simulcast),
//! com o bitrate da regra da tela (`screen`).
// Fora do Windows não há câmera: a captura e a escolha do formato só servem aos testes.
#![cfg_attr(not(windows), allow(dead_code, reason = "a câmera só existe no Windows"))]

use std::{
    cmp::Reverse,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::Instant,
};

use livekit::{
    options::{TrackPublishOptions, VideoEncoding},
    prelude::{LocalTrack, LocalVideoTrack, Room, TrackSource},
    webrtc::{
        native::yuv_helper,
        video_frame::{I420Buffer, VideoBuffer},
        video_source::{RtcVideoSource, VideoResolution, native::NativeVideoSource},
    },
};

use nexus_cliente::Filmadora;

use crate::{
    nexus_screen,
    screen::{self, Preview},
    video::{Frame, Tap},
};

#[cfg(windows)]
#[allow(unsafe_code, reason = "a câmera só existe como COM do Media Foundation")]
mod mf;

/// A maior câmera publicada: acima disso, codificar pesa muito no host e a webcam 4K é rara.
pub const MAX: (u32, u32) = (1920, 1080);
/// O maior fps publicado.
pub const MAX_FPS: u32 = 30;
/// Abaixo disso, um formato só é escolhido se não houver outro (as webcams anunciam 1080p a
/// 5 fps sem compressão).
const MIN_FPS: u32 = 15;

/// Como a câmera manda os quadros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pixel {
    #[default]
    Nv12,
    Yuy2,
    Mjpeg,
    Other,
}

impl Pixel {
    /// No mesmo tamanho e fps, o que menos custa converter.
    fn rank(self) -> u8 {
        match self {
            Self::Nv12 => 3,
            Self::Yuy2 => 2,
            Self::Mjpeg => 1,
            Self::Other => 0,
        }
    }
}

/// Um formato que a câmera anuncia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Format {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub pixel: Pixel,
}

impl Format {
    fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    fn fits(self) -> bool {
        self.width > 0 && self.height > 0 && self.width <= MAX.0 && self.height <= MAX.1
    }
}

/// O formato padrão entre os que a câmera anuncia: o maior até 1080p, no maior fps até 30
/// (decisão da tela, estendida à câmera: a qualidade máxima do host). Um fps baixo demais só
/// ganha se não houver outro; no mesmo tamanho e fps, o que menos custa converter. Sem nenhum
/// até 1080p, o menor.
pub fn best(formats: &[Format]) -> Option<usize> {
    let key = |f: Format| {
        (f.fps >= MIN_FPS, f.pixels(), f.fps.min(MAX_FPS), Reverse(f.fps), f.pixel.rank())
    };
    let fitting = formats.iter().enumerate().filter(|(_, f)| f.fits());
    fitting.max_by_key(|(_, f)| key(**f)).map(|(i, _)| i).or_else(|| {
        formats
            .iter()
            .enumerate()
            .filter(|(_, f)| f.pixels() > 0)
            .min_by_key(|(_, f)| (f.pixels(), Reverse(key(**f))))
            .map(|(i, _)| i)
    })
}

/// Um quadro NV12 (o Y inteiro e depois o UV intercalado, com `stride` bytes por linha) em I420.
/// `None` se faltar byte.
pub fn i420_of_nv12(data: &[u8], stride: u32, (w, h): (u32, u32)) -> Option<I420Buffer> {
    let luma = stride as usize * h as usize;
    let chroma = stride as usize * h.div_ceil(2) as usize;
    if w == 0 || h == 0 || stride < w || data.len() < luma + chroma {
        return None;
    }
    let mut i420 = I420Buffer::new(w, h);
    let (sy, su, sv) = i420.strides();
    let (dy, du, dv) = i420.data_mut();
    yuv_helper::nv12_to_i420(
        &data[..luma],
        stride,
        &data[luma..luma + chroma],
        stride,
        dy,
        sy,
        du,
        su,
        dv,
        sv,
        w.cast_signed(),
        h.cast_signed(),
    );
    Some(i420)
}

/// A câmera no ar. `stop` avisa a thread, que solta a câmera e tira a faixa da sala.
#[derive(Clone)]
pub struct Camera {
    stop: Arc<AtomicBool>,
    /// Muda a cada vez que liga: a prévia troca junto.
    pub sid: String,
    /// A prévia no seu bloco: a faixa do LiveKit (espelhada por quem desenha) ou, no Nexus, a
    /// captura entregando direto (já espelhada).
    pub preview: Preview,
}

/// A câmera publicada no Nexus, do jeito que a captura precisa: por onde mandar, quando o próximo
/// quadro deve ser chave e o que fazer ao parar (tirar a câmera da sala). A sala é do
/// `nexus_voice`; aqui não se sabe dela.
pub struct NexusLink {
    pub filmadora: Filmadora,
    pub keyframe: Arc<AtomicBool>,
    pub on_end: Box<dyn FnOnce() + Send>,
}

/// Para onde vão os quadros da câmera.
enum Sink {
    LiveKit(NativeVideoSource),
    /// Codifica na própria thread da captura; a prévia (espelhada) vai direto à `Slot`.
    Nexus {
        sender: Box<nexus_screen::Sender>,
        preview: Tap,
        last_preview: Option<Instant>,
    },
}

impl Sink {
    fn push(&mut self, i420: I420Buffer) {
        match self {
            Self::LiveKit(video) => {
                use livekit::webrtc::video_frame::{VideoFrame, VideoRotation};
                video.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, i420));
            }
            Self::Nexus { sender, preview, last_preview } => {
                let (sy, su, _) = i420.strides();
                let (y, u, v) = i420.data();
                match nexus_video::Quadro::i420(
                    i420.width(),
                    i420.height(),
                    (y, u, v),
                    (sy as usize, su as usize),
                ) {
                    Ok(quadro) => sender.send(&quadro),
                    Err(err) => log::debug!("câmera: quadro recusado ({err})"),
                }
                let now = Instant::now();
                if preview.wanted()
                    && last_preview.is_none_or(|t| now.duration_since(t) >= screen::PREVIEW_GAP)
                {
                    *last_preview = Some(now);
                    let _ = preview.put(Frame::LiveKit(screen::mirror(&i420)));
                }
            }
        }
    }
}

impl std::fmt::Debug for Camera {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Camera").field("sid", &self.sid).finish_non_exhaustive()
    }
}

impl Camera {
    /// Ainda no ar: a câmera tirada do USB ou bloqueada no Windows também para.
    pub fn live(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// O que a thread da captura entrega ao começar: a fonte de vídeo do LiveKit (no Nexus, nada) e o
/// formato da câmera.
type Ready = Result<(Option<NativeVideoSource>, Format), String>;

/// Espera a thread da captura começar.
async fn ready(rx: mpsc::Receiver<Ready>) -> Ready {
    tokio::task::spawn_blocking(move || rx.recv())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|_| "a câmera não começou".to_owned())?
}

/// Liga a câmera `device` (ou a primeira, se ela sumiu) e publica a faixa na sala do LiveKit.
pub async fn start(room: Arc<Room>, device: Option<String>) -> Result<Camera, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let sids = Arc::new(Mutex::new(Vec::new()));
    let (ready_tx, ready_rx) = mpsc::channel();
    let rt = tokio::runtime::Handle::current();
    {
        let (stop, sids, room) = (stop.clone(), sids.clone(), room.clone());
        std::thread::spawn(move || {
            // A fonte de vídeo do SDK cria uma tarefa do tokio: fora do runtime, entra em pânico.
            let sink = |format: Format| {
                let _runtime = rt.enter();
                Ok(Sink::LiveKit(NativeVideoSource::new(
                    VideoResolution { width: format.width, height: format.height },
                    false,
                )))
            };
            capture(device, &stop, &ready_tx, sink);
            rt.block_on(screen::unpublish(&room, &sids));
            log::info!("câmera: desligada");
        });
    }
    let (video, format) = ready(ready_rx).await?;
    let video = video.ok_or("a câmera não começou")?;
    let size = (format.width, format.height);
    let fps = format.fps.clamp(1, MAX_FPS);
    let track = LocalVideoTrack::create_video_track("camera", RtcVideoSource::Native(video));
    let options = TrackPublishOptions {
        source: TrackSource::Camera,
        video_encoding: Some(VideoEncoding {
            max_bitrate: screen::bitrate(size, fps),
            max_framerate: f64::from(fps),
        }),
        // Uma camada só, como a tela (PR #118): o host não codifica camadas a mais.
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
    let camera = Camera { stop, sid, preview: Preview::LiveKit(track) };
    // Parou enquanto publicava: a thread já saiu sem ver a faixa.
    if !camera.live() {
        screen::unpublish(&room, &sids).await;
        return Err("a câmera parou".into());
    }
    log_started(format);
    Ok(camera)
}

fn log_started(format: Format) {
    log::info!(
        "câmera: ligada em {}x{} a {} fps ({:?})",
        format.width,
        format.height,
        format.fps,
        format.pixel
    );
}

/// Liga a câmera `device` (ou a primeira, se ela sumiu) e manda pelo Nexus (`link`).
pub async fn start_nexus(link: NexusLink, device: Option<String>) -> Result<Camera, String> {
    let NexusLink { filmadora, keyframe, on_end } = link;
    let stop = Arc::new(AtomicBool::new(false));
    let preview = Tap::default();
    let (ready_tx, ready_rx) = mpsc::channel();
    {
        let (stop, preview) = (stop.clone(), preview.clone());
        std::thread::spawn(move || {
            let sink = |format: Format| {
                let fps = format.fps.clamp(1, MAX_FPS);
                let sender = nexus_screen::Sender::new(
                    nexus_screen::Out::Camera(filmadora),
                    keyframe,
                    screen::bitrate((format.width, format.height), fps),
                    fps,
                )?;
                Ok(Sink::Nexus { sender: Box::new(sender), preview, last_preview: None })
            };
            capture(device, &stop, &ready_tx, sink);
            on_end();
            log::info!("câmera: desligada");
        });
    }
    let (_, format) = ready(ready_rx).await?;
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let sid = format!("nexus-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    log_started(format);
    Ok(Camera { stop, sid, preview: Preview::Nexus(preview) })
}

/// A thread da captura: abre a câmera, cria o destino (`sink`) do tamanho dela e entrega cada
/// quadro até mandarem parar ou a câmera sumir. Quem chamou solta a câmera da sala depois.
#[cfg(windows)]
fn capture(
    device: Option<String>,
    stop: &AtomicBool,
    ready: &mpsc::Sender<Ready>,
    sink: impl FnOnce(Format) -> Result<Sink, String>,
) {
    use std::time::Duration;

    let mut reader = match mf::Reader::open(device.as_deref(), best) {
        Ok(reader) => reader,
        Err(err) => {
            stop.store(true, Ordering::Relaxed);
            let _ = ready.send(Err(err));
            return;
        }
    };
    let format = reader.format;
    log::info!("câmera: {}", reader.device.name);
    let size = (format.width, format.height);
    let mut sink = match sink(format) {
        Ok(sink) => sink,
        Err(err) => {
            stop.store(true, Ordering::Relaxed);
            let _ = ready.send(Err(err));
            return;
        }
    };
    let video = match &sink {
        Sink::LiveKit(video) => Some(video.clone()),
        Sink::Nexus { .. } => None,
    };
    let _ = ready.send(Ok((video, format)));
    let gap = Duration::from_secs(1) / (MAX_FPS + MAX_FPS / 5);
    let mut last: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        let got = reader.next(|data, stride| {
            if last.is_some_and(|t| t.elapsed() < gap) {
                return;
            }
            last = Some(Instant::now());
            if let Some(i420) = i420_of_nv12(data, stride, size) {
                sink.push(i420);
            }
        });
        if let Err(err) = got {
            log::warn!("câmera: {err}");
            stop.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(not(windows))]
fn capture(
    _device: Option<String>,
    stop: &AtomicBool,
    ready: &mpsc::Sender<Ready>,
    _sink: impl FnOnce(Format) -> Result<Sink, String>,
) {
    stop.store(true, Ordering::Relaxed);
    let _ = ready.send(Err("a câmera só funciona no Windows".into()));
}

#[cfg(test)]
mod tests {
    use livekit::webrtc::video_frame::VideoBuffer;

    use super::{Format, Pixel, best, i420_of_nv12};

    fn f(width: u32, height: u32, fps: u32, pixel: Pixel) -> Format {
        Format { width, height, fps, pixel }
    }

    #[test]
    fn best_is_the_biggest_up_to_1080p_at_up_to_30_fps() {
        use Pixel::{Mjpeg, Nv12, Yuy2};
        // Uma webcam comum: 1080p só a 5 fps sem compressão, e a 30 em MJPEG.
        let webcam = [
            f(640, 480, 30, Yuy2),
            f(1920, 1080, 5, Yuy2),
            f(1280, 720, 30, Mjpeg),
            f(1920, 1080, 30, Mjpeg),
        ];
        assert_eq!(best(&webcam), Some(3));
        // 4K e 60 fps ficam de fora: 1080p a 30, mesmo anunciando 1080p a 60.
        let fancy = [f(3840, 2160, 30, Mjpeg), f(1920, 1080, 60, Mjpeg), f(1920, 1080, 30, Mjpeg)];
        assert_eq!(best(&fancy), Some(2));
        // Só 60 fps: fica ele (a thread descarta quadros).
        assert_eq!(best(&[f(1280, 720, 60, Nv12), f(640, 480, 30, Nv12)]), Some(0));
        // No mesmo tamanho e fps, o que custa menos converter.
        assert_eq!(best(&[f(1280, 720, 30, Mjpeg), f(1280, 720, 30, Nv12)]), Some(1));
        // Uma câmera lenta: o maior a 15 fps ganha de um maior a 5.
        assert_eq!(best(&[f(1920, 1080, 5, Yuy2), f(1280, 720, 15, Yuy2)]), Some(1));
        assert_eq!(best(&[f(1920, 1080, 5, Yuy2)]), Some(0));
        // Só acima de 1080p: o menor.
        assert_eq!(best(&[f(3840, 2160, 30, Mjpeg), f(2560, 1440, 30, Mjpeg)]), Some(1));
        assert_eq!(best(&[]), None);
    }

    #[test]
    fn nv12_becomes_i420_with_the_chroma_split() {
        // 4x2 com 6 bytes por linha (sobra no fim de cada uma).
        let (w, h, stride) = (4, 2, 6);
        let mut data = vec![0u8; stride * 3];
        data[..6].copy_from_slice(&[10, 11, 12, 13, 0, 0]);
        data[6..12].copy_from_slice(&[20, 21, 22, 23, 0, 0]);
        // UV intercalado: (U, V) de cada bloco 2x2.
        data[12..18].copy_from_slice(&[100, 200, 101, 201, 0, 0]);
        let i420 = i420_of_nv12(&data, 6, (w, h)).unwrap();
        assert_eq!((i420.width(), i420.height()), (4, 2));
        let (y, u, v) = i420.data();
        let (sy, _, _) = i420.strides();
        assert_eq!(&y[..4], &[10, 11, 12, 13]);
        assert_eq!(&y[sy as usize..sy as usize + 4], &[20, 21, 22, 23]);
        assert_eq!(&u[..2], &[100, 101]);
        assert_eq!(&v[..2], &[200, 201]);
        // Faltando byte, nada (em vez de ler fora do quadro).
        assert!(i420_of_nv12(&data[..17], 6, (w, h)).is_none());
        assert!(i420_of_nv12(&data, 3, (w, h)).is_none());
    }
}
