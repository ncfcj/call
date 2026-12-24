//! Câmera na chamada (`.scratch/chamada-de-video`). A captura é a do Media Foundation do Windows
//! (`mf`), numa thread que entrega os quadros, em I420, ao codificador H.264 do
//! [`crate::nexus_screen`] (numa thread à parte), que manda pela [`Filmadora`]. Numa camada só
//! (sem simulcast), com o bitrate da regra da tela (`screen`).
// Fora do Windows não há câmera: a captura e a escolha do formato só servem aos testes.
#![cfg_attr(not(windows), allow(dead_code, reason = "a câmera só existe no Windows"))]

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, SyncSender, TrySendError},
    },
    time::{Duration, Instant},
};

use nexus_cliente::Filmadora;

use crate::{
    i420::I420,
    nexus_screen,
    screen::Preview,
    video::{Frame, Tap},
};

#[cfg(windows)]
#[allow(unsafe_code, reason = "a câmera só existe como COM do Media Foundation")]
mod mf;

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
}

/// O formato padrão entre os que a câmera anuncia: a qualidade nativa, como na tela (decisão do
/// Nilton, 21/12): o maior tamanho, no maior fps (se a webcam faz 1080p a 60, vai 1080p a 60).
/// Um fps baixo demais só ganha se não houver outro; no mesmo tamanho e fps, o que menos custa
/// converter.
pub fn best(formats: &[Format]) -> Option<usize> {
    let key = |f: Format| (f.fps >= MIN_FPS, f.pixels(), f.fps, f.pixel.rank());
    formats
        .iter()
        .enumerate()
        .filter(|(_, f)| f.pixels() > 0)
        .max_by_key(|(_, f)| key(**f))
        .map(|(i, _)| i)
}

/// A câmera no ar. `stop` avisa a thread, que solta a câmera e tira a faixa da sala.
#[derive(Clone)]
pub struct Camera {
    stop: Arc<AtomicBool>,
    /// Muda a cada vez que liga: a prévia troca junto.
    pub sid: String,
    /// A prévia no seu bloco: a captura entregando direto (já espelhada).
    pub preview: Preview,
}

/// A câmera publicada no Nexus, do jeito que a captura precisa: por onde mandar, quando o próximo
/// quadro deve ser chave e o que fazer ao parar (tirar a câmera da sala). A sala é do
/// `nexus_voice`; aqui não se sabe dela.
pub struct NexusLink {
    pub filmadora: Filmadora,
    /// Quanto vídeo cabe na rede: a taxa segue ela.
    pub budget: nexus_cliente::Banda,
    pub keyframe: Arc<AtomicBool>,
    pub on_end: Box<dyn FnOnce() + Send>,
}

/// A taxa da câmera: 0,05 bit por pixel por quadro, uns 6 Mbps em 1080p 60 fps.
fn bitrate((w, h): (u32, u32), fps: u32) -> u64 {
    u64::from(w) * u64::from(h) * u64::from(fps) / 20
}

/// De quanto em quanto tempo o log ganha a linha do [`Meter`].
const METER_EVERY: Duration = Duration::from_secs(30);

/// O que a câmera fez desde a última linha do log: quadros que a webcam entregou, quantos foram
/// para a sala, quantos caíram porque o codificador ainda estava ocupado com o anterior, quantos o
/// codificador pulou (taxa) e o tempo médio de codificar. É o que separa "a webcam manda pouco"
/// de "o PC não dá conta".
#[derive(Default)]
pub struct Meter {
    captured: AtomicU64,
    sent: AtomicU64,
    busy: AtomicU64,
    skipped: AtomicU64,
    encode_us: AtomicU64,
}

impl Meter {
    /// A linha do log com o que aconteceu em `elapsed`, zerando os contadores.
    fn line(&self, elapsed: Duration) -> String {
        let take = |n: &AtomicU64| n.swap(0, Ordering::Relaxed);
        let (captured, sent, busy, skipped) =
            (take(&self.captured), take(&self.sent), take(&self.busy), take(&self.skipped));
        let encode_us = take(&self.encode_us);
        let secs = elapsed.as_secs_f64().max(0.001);
        #[allow(clippy::cast_precision_loss)] // contadores pequenos
        let rate = |n: u64| n as f64 / secs;
        let mut line =
            format!("câmera: {:.1} fps da webcam, {:.1} fps enviados", rate(captured), rate(sent));
        let encoded = sent + skipped;
        if encoded > 0 {
            #[allow(clippy::cast_precision_loss)]
            let ms = encode_us as f64 / encoded as f64 / 1000.0;
            line.push_str(&format!(
                ", codificar {ms:.1} ms, {busy} descartados (codificador ocupado), {skipped} pulados \
                 pelo codificador"
            ));
        }
        line
    }
}

/// Para onde vão os quadros da câmera: uma thread à parte codifica e manda (a captura nunca
/// espera o codificador: quadro novo com ele ocupado cai); a prévia (espelhada) vai direto à
/// `Slot`, em todos os quadros.
struct Sink {
    frames: SyncSender<I420>,
    preview: Tap,
}

impl Sink {
    fn push(&mut self, i420: I420, meter: &Meter) {
        meter.captured.fetch_add(1, Ordering::Relaxed);
        if self.preview.wanted() {
            let _ = self.preview.put(Frame::Own(i420.mirrored()));
        }
        if let Err(TrySendError::Full(_)) = self.frames.try_send(i420) {
            meter.busy.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// A thread do codificador do Nexus: até a captura largar o `SyncSender`.
fn encode(frames: &mpsc::Receiver<I420>, mut sender: nexus_screen::Sender, meter: &Meter) {
    while let Ok(i420) = frames.recv() {
        let started = Instant::now();
        match i420.quadro() {
            Some(quadro) => {
                let counter =
                    if sender.send(&quadro, started) { &meter.sent } else { &meter.skipped };
                counter.fetch_add(1, Ordering::Relaxed);
            }
            None => log::debug!("câmera: quadro recusado"),
        }
        let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        meter.encode_us.fetch_add(us, Ordering::Relaxed);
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

/// O que a thread da captura entrega ao começar: o formato da câmera.
type Ready = Result<Format, String>;

/// Espera a thread da captura começar.
async fn ready(rx: mpsc::Receiver<Ready>) -> Ready {
    tokio::task::spawn_blocking(move || rx.recv())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|_| "a câmera não começou".to_owned())?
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
    let NexusLink { filmadora, budget, keyframe, on_end } = link;
    let stop = Arc::new(AtomicBool::new(false));
    let preview = Tap::default();
    let (ready_tx, ready_rx) = mpsc::channel();
    {
        let (stop, preview) = (stop.clone(), preview.clone());
        std::thread::spawn(move || {
            let meter = Arc::new(Meter::default());
            let encoder_meter = meter.clone();
            let sink = |format: Format| {
                let fps = format.fps.max(1);
                let sender = nexus_screen::Sender::new(
                    nexus_screen::Out::Camera(filmadora),
                    budget,
                    keyframe,
                    bitrate((format.width, format.height), fps),
                    fps,
                )?;
                // Um quadro esperando: o mais novo chega ao codificador assim que ele termina.
                let (frames, rx) = mpsc::sync_channel(1);
                std::thread::Builder::new()
                    .name("camera-codificador".into())
                    .spawn(move || encode(&rx, sender, &encoder_meter))
                    .map_err(|err| err.to_string())?;
                Ok(Sink { frames, preview })
            };
            capture(device.as_deref(), &stop, &ready_tx, sink, &meter);
            on_end();
            log::info!("câmera: desligada");
        });
    }
    let format = ready(ready_rx).await?;
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let sid = format!("nexus-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    log_started(format);
    Ok(Camera { stop, sid, preview: Preview(preview) })
}

/// A thread da captura: abre a câmera, cria o destino (`sink`) do tamanho dela e entrega cada
/// quadro até mandarem parar ou a câmera sumir. Quem chamou solta a câmera da sala depois.
#[cfg(windows)]
fn capture(
    device: Option<&str>,
    stop: &AtomicBool,
    ready: &mpsc::Sender<Ready>,
    sink: impl FnOnce(Format) -> Result<Sink, String>,
    meter: &Meter,
) {
    let mut reader = match mf::Reader::open(device, best) {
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
    let _ = ready.send(Ok(format));
    let mut logged = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let got = reader.next(|data, stride| {
            if let Some(i420) = I420::from_nv12(data, stride, size) {
                sink.push(i420, meter);
            }
        });
        if logged.elapsed() >= METER_EVERY {
            log::info!("{}", meter.line(logged.elapsed()));
            logged = Instant::now();
        }
        // Mandaram parar enquanto esperava o quadro (ao religar, a câmera nova toma a webcam
        // desta e o Windows avisa aqui): não é erro.
        if let Err(err) = got
            && !stop.swap(true, Ordering::Relaxed)
        {
            log::warn!("câmera: {err}");
        }
    }
}

#[cfg(not(windows))]
fn capture(
    _device: Option<&str>,
    stop: &AtomicBool,
    ready: &mpsc::Sender<Ready>,
    _sink: impl FnOnce(Format) -> Result<Sink, String>,
    _meter: &Meter,
) {
    stop.store(true, Ordering::Relaxed);
    let _ = ready.send(Err("a câmera só funciona no Windows".into()));
}

#[cfg(test)]
mod tests {
    use std::{sync::atomic::Ordering, time::Duration};

    use super::{Format, Meter, Pixel, best};

    #[test]
    fn the_meter_line_says_where_the_frames_went_and_resets() {
        let meter = Meter::default();
        meter.captured.store(300, Ordering::Relaxed);
        meter.sent.store(240, Ordering::Relaxed);
        meter.busy.store(50, Ordering::Relaxed);
        meter.skipped.store(10, Ordering::Relaxed);
        meter.encode_us.store(250 * 40_000, Ordering::Relaxed);
        assert_eq!(
            meter.line(Duration::from_secs(10)),
            "câmera: 30.0 fps da webcam, 24.0 fps enviados, codificar 40.0 ms, 50 descartados \
             (codificador ocupado), 10 pulados pelo codificador"
        );
        assert_eq!(
            meter.line(Duration::from_secs(10)),
            "câmera: 0.0 fps da webcam, 0.0 fps enviados"
        );
    }

    fn f(width: u32, height: u32, fps: u32, pixel: Pixel) -> Format {
        Format { width, height, fps, pixel }
    }

    #[test]
    fn best_is_the_native_quality_biggest_then_fastest() {
        use Pixel::{Mjpeg, Nv12, Yuy2};
        // Uma webcam comum: 1080p só a 5 fps sem compressão, e a 30 em MJPEG.
        let webcam = [
            f(640, 480, 30, Yuy2),
            f(1920, 1080, 5, Yuy2),
            f(1280, 720, 30, Mjpeg),
            f(1920, 1080, 30, Mjpeg),
        ];
        assert_eq!(best(&webcam), Some(3));
        // Nada de teto: 4K a 30 ganha; no mesmo tamanho, 60 fps ganha de 30.
        let fancy = [f(3840, 2160, 30, Mjpeg), f(1920, 1080, 60, Mjpeg), f(1920, 1080, 30, Mjpeg)];
        assert_eq!(best(&fancy), Some(0));
        assert_eq!(best(&[f(1920, 1080, 30, Mjpeg), f(1920, 1080, 60, Mjpeg)]), Some(1));
        // No mesmo tamanho e fps, o que custa menos converter.
        assert_eq!(best(&[f(1280, 720, 30, Mjpeg), f(1280, 720, 30, Nv12)]), Some(1));
        // Uma câmera lenta: o maior a 15 fps ganha de um maior a 5.
        assert_eq!(best(&[f(1920, 1080, 5, Yuy2), f(1280, 720, 15, Yuy2)]), Some(1));
        assert_eq!(best(&[f(1920, 1080, 5, Yuy2)]), Some(0));
        assert_eq!(best(&[f(0, 0, 30, Nv12)]), None);
        assert_eq!(best(&[]), None);
    }
}
