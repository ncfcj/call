//! "Testar microfone" nas Configurações, fora da chamada: capta o microfone escolhido, aplica o
//! mesmo limiar da porta da chamada e toca na saída escolhida, para a pessoa se ouvir. O áudio do
//! LiveKit só capta dentro de uma sala, daí o `cpal` aqui.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI16, AtomicI32, Ordering},
        mpsc,
    },
};

use call_core::{Gate, level_db};
use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::voice::Prefs;

/// Até 200 ms de áudio esperando a saída; mais que isso, o mais velho é descartado (atraso).
const MAX_QUEUE_MS: usize = 200;

/// O teste rodando. Ao soltar, as duas pontas fecham.
pub struct MicTest {
    /// O nível do último trecho, em centésimos de dBFS (o medidor lê).
    level: Arc<AtomicI32>,
    /// O limiar que a porta do teste aplica (o app escreve quando muda).
    threshold: Arc<AtomicI16>,
    stop: Option<mpsc::Sender<()>>,
}

impl MicTest {
    /// Abre a captura e a saída numa thread própria (as streams do `cpal` vivem nela).
    pub fn start(prefs: &Prefs, threshold_db: i16) -> Result<Self, String> {
        let level = Arc::new(AtomicI32::new(-10_000));
        let threshold = Arc::new(AtomicI16::new(threshold_db));
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, started) = mpsc::channel::<Result<(), String>>();
        let (input, output) = (prefs.input.clone(), prefs.output.clone());
        let (lvl, thr) = (level.clone(), threshold.clone());
        std::thread::spawn(move || match open(input.as_deref(), output.as_deref(), lvl, thr) {
            Ok(streams) => {
                let _ = ready.send(Ok(()));
                // Espera o `Drop` do `MicTest`; as streams fecham quando saem de escopo.
                let _ = stopped.recv();
                drop(streams);
            }
            Err(err) => {
                let _ = ready.send(Err(err));
            }
        });
        started.recv().map_err(|_| "o teste não abriu".to_owned())??;
        Ok(Self { level, threshold, stop: Some(stop) })
    }

    pub fn level_db(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)] // de -10000 a 0
        let level = self.level.load(Ordering::Relaxed) as f32 / 100.0;
        level
    }

    pub fn set_threshold(&self, db: i16) {
        self.threshold.store(db, Ordering::Relaxed);
    }
}

impl Drop for MicTest {
    fn drop(&mut self) {
        self.stop.take();
    }
}

/// O dispositivo salvo pelo id do Windows (o mesmo do LiveKit); sumiu ou `None`, o padrão.
fn find(host: &cpal::Host, id: Option<&str>, input: bool) -> Option<cpal::Device> {
    let saved = id.and_then(|id| {
        let mut devices =
            if input { host.input_devices().ok()? } else { host.output_devices().ok()? };
        devices.find(|d| d.id().is_ok_and(|d| d.id() == id))
    });
    saved.or_else(|| if input { host.default_input_device() } else { host.default_output_device() })
}

fn open(
    input: Option<&str>,
    output: Option<&str>,
    level: Arc<AtomicI32>,
    threshold: Arc<AtomicI16>,
) -> Result<(cpal::Stream, cpal::Stream), String> {
    let host = cpal::default_host();
    let mic = find(&host, input, true).ok_or("nenhum microfone")?;
    let out = find(&host, output, false).ok_or("nenhuma saída")?;
    let mic_config = mic.default_input_config().map_err(|e| e.to_string())?;
    let out_config = out.default_output_config().map_err(|e| e.to_string())?;
    let queue = Arc::new(Mutex::new(VecDeque::new()));
    let capture = Capture {
        rate: mic_config.sample_rate(),
        channels: usize::from(mic_config.channels()),
        out_rate: out_config.sample_rate(),
        gate: Gate::default(),
        level,
        threshold,
        queue: queue.clone(),
    };
    let input = match mic_config.sample_format() {
        SampleFormat::F32 => input_stream::<f32>(&mic, &mic_config.config(), capture),
        SampleFormat::I16 => input_stream::<i16>(&mic, &mic_config.config(), capture),
        SampleFormat::I32 => input_stream::<i32>(&mic, &mic_config.config(), capture),
        other => return Err(format!("formato do microfone sem suporte ({other})")),
    }?;
    let channels = usize::from(out_config.channels());
    let output = match out_config.sample_format() {
        SampleFormat::F32 => output_stream::<f32>(&out, &out_config.config(), channels, queue),
        SampleFormat::I16 => output_stream::<i16>(&out, &out_config.config(), channels, queue),
        SampleFormat::I32 => output_stream::<i32>(&out, &out_config.config(), channels, queue),
        other => return Err(format!("formato da saída sem suporte ({other})")),
    }?;
    input.play().map_err(|e| e.to_string())?;
    output.play().map_err(|e| e.to_string())?;
    Ok((input, output))
}

/// O lado da captura: mede, passa pela porta e põe na fila já na taxa da saída.
struct Capture {
    rate: u32,
    channels: usize,
    out_rate: u32,
    gate: Gate,
    level: Arc<AtomicI32>,
    threshold: Arc<AtomicI16>,
    queue: Arc<Mutex<VecDeque<f32>>>,
}

impl Capture {
    fn push(&mut self, data: &[f32]) {
        let mono: Vec<f32> = data
            .chunks(self.channels.max(1))
            .map(|c| c.iter().sum::<f32>() / c.len() as f32)
            .collect();
        let level = level_db(&mono);
        #[allow(clippy::cast_possible_truncation)] // de -100 a 0 dB
        self.level.store((level * 100.0) as i32, Ordering::Relaxed);
        let open =
            self.gate.pass(level, self.threshold.load(Ordering::Relaxed), mono.len(), self.rate);
        // shortcut: reamostra pegando a amostra mais próxima; serve para se ouvir no teste, não
        // para a chamada.
        let count = mono.len() * self.out_rate as usize / self.rate.max(1) as usize;
        let max = self.out_rate as usize * MAX_QUEUE_MS / 1000;
        let Ok(mut queue) = self.queue.lock() else { return };
        for i in 0..count {
            let sample = mono[i * self.rate as usize / self.out_rate.max(1) as usize];
            queue.push_back(if open { sample } else { 0.0 });
        }
        let excess = queue.len().saturating_sub(max);
        queue.drain(..excess);
    }
}

fn input_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut capture: Capture,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            *config,
            move |data: &[T], _: &_| {
                let data: Vec<f32> = data.iter().map(|&s| f32::from_sample_(s)).collect();
                capture.push(&data);
            },
            |err| log::warn!("teste do microfone: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

fn output_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    queue: Arc<Mutex<VecDeque<f32>>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &_| {
                let mut queue = queue.lock().ok();
                for frame in data.chunks_mut(channels.max(1)) {
                    let sample = queue.as_mut().and_then(|q| q.pop_front()).unwrap_or(0.0);
                    frame.fill(T::from_sample_(sample));
                }
            },
            |err| log::warn!("teste do microfone: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}
