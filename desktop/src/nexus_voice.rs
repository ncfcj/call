//! A "voz nova": a voz pelo Nexus (a nossa mídia, no lugar do LiveKit), ligada pela linha
//! `voz=nexus` do config.txt. Por enquanto só a voz: sem tela, câmera, cancelamento de eco nem
//! redução de ruído (use fone).
//!
//! O microfone e a saída são do `cpal`, o Opus é o `ruopus` e a sala é o `nexus-cliente`:
//! - captura: mono, reamostrada para 48 kHz, em quadros de 20 ms; a porta do limiar e o mute
//!   decidem o que passa; uma thread codifica e manda;
//! - recepção: cada pessoa tem o seu decodificador e a sua fila (60 ms antes de começar a tocar);
//!   a saída soma as filas, com o volume de cada um, e reamostra para a taxa do dispositivo.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI16, AtomicI32, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use api_client::ApiClient;
use call_core::{Gate, level_db};
use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use nexus_cliente::{Aviso, Cliente, Falante, Opcoes, Participante, ParticipanteId};
use proto::ChannelId;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::voice::{Event, Prefs};

/// A taxa do Opus e da mistura.
const RATE: u32 = 48_000;
/// 20 ms a 48 kHz.
const FRAME: usize = 960;
/// O tamanho de cada pacote: 160 bytes em 20 ms são 64 kbps. O CELT do `ruopus` gasta o que
/// pode, então este número é a taxa (medido em 13/12: o modo automático a 32 kbps escolhia o
/// híbrido até 12 kHz, com 4 dB de relação sinal-ruído, e a voz chegava abafada; o CELT em banda
/// cheia a 64 kbps passa de 15 dB).
const MAX_PACKET: usize = 160;
/// Quanto juntar de alguém antes de começar a tocar: segura a variação de chegada da rede.
const PREFILL: usize = FRAME * 3;
/// Mais que isso na fila de alguém, o mais velho sai (a voz atrasou demais).
const MAX_QUEUE: usize = FRAME * 15;
/// Acima disso, a pessoa está falando (o anel verde).
const SPEAKING_DB: f32 = -45.0;
/// Quanto tempo depois do último trecho alto a pessoa ainda conta como falando.
const SPEAKING_HOLD: Duration = Duration::from_millis(400);

/// O limiar da porta do microfone em dB (o mesmo do LiveKit, pelo `voice::set_input_mode`).
static THRESHOLD_DB: AtomicI16 = AtomicI16::new(i16::MIN);
/// O nível do microfone na chamada, em centésimos de dBFS, para o medidor.
static LEVEL: AtomicI32 = AtomicI32::new(-10_000);
/// Há uma chamada pela voz nova: o medidor lê o [`LEVEL`] em vez do LiveKit.
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub fn set_threshold_db(db: i16) {
    THRESHOLD_DB.store(db, Ordering::Relaxed);
}

pub fn mic_level_db() -> f32 {
    #[allow(clippy::cast_precision_loss)] // de -10000 a 0
    let level = LEVEL.load(Ordering::Relaxed) as f32 / 100.0;
    level
}

/// O que a captura, a saída e a tarefa da sala dividem.
#[derive(Default)]
struct Shared {
    mic_open: AtomicBool,
    /// A sala já aceita a voz (o Nexus abriu a faixa): antes disso, nada é codificado.
    can_speak: AtomicBool,
    deafened: AtomicBool,
    /// Quem mais está na sala.
    people: Mutex<Vec<Participante>>,
    mixer: Mutex<Mixer>,
}

/// Uma sala do Nexus aberta, com o microfone e a saída.
pub struct Room {
    /// Você (identidade e nome): o Nexus só lista os outros.
    me: (String, String),
    shared: Arc<Shared>,
    client: Mutex<Option<Cliente>>,
    /// Ao soltar, a thread do áudio fecha o microfone e a saída.
    audio: Mutex<Option<mpsc::Sender<()>>>,
    events: Mutex<Option<UnboundedReceiver<Event>>>,
    /// Avisa o [`Room::uplink`] quando a voz pode sair.
    uplink: tokio::sync::watch::Receiver<bool>,
}

impl Room {
    /// Os eventos da sala, uma vez só (a subscription pega).
    pub fn take_events(&self) -> Option<UnboundedReceiver<Event>> {
        self.events.lock().ok()?.take()
    }

    pub fn me(&self) -> (String, String) {
        self.me.clone()
    }

    pub fn people(&self) -> Vec<Participante> {
        self.shared.people.lock().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn set_mic(&self, open: bool) {
        self.shared.mic_open.store(open, Ordering::Relaxed);
    }

    /// Aplica o deaf e o volume (por identidade, 1.0 = original) de cada um.
    pub fn set_gains(&self, deafened: bool, gain: impl Fn(&str) -> f64) {
        self.shared.deafened.store(deafened, Ordering::Relaxed);
        let people = self.people();
        if let Ok(mut mixer) = self.shared.mixer.lock() {
            for person in people {
                #[allow(clippy::cast_possible_truncation)] // de 0 a 2
                let g = gain(&person.identidade) as f32;
                mixer.gains.insert(person.id, g);
            }
        }
    }

    /// Espera a voz poder sair, até 15 s, como o do LiveKit.
    pub async fn uplink(&self) -> bool {
        let mut rx = self.uplink.clone();
        tokio::time::timeout(Duration::from_secs(15), rx.wait_for(|ok| *ok))
            .await
            .is_ok_and(|r| r.is_ok())
    }

    pub async fn close(&self) {
        self.audio.lock().ok().and_then(|mut a| a.take());
        let client = self.client.lock().ok().and_then(|mut c| c.take());
        if let Some(client) = client {
            client.sair().await;
        }
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Relaxed);
        LEVEL.store(-10_000, Ordering::Relaxed);
    }
}

/// Pede o token do Nexus, entra na sala e abre o microfone e a saída.
pub async fn connect(
    api: ApiClient,
    channel: ChannelId,
    mic_open: bool,
    prefs: Prefs,
    identity: String,
    name: String,
) -> Result<Room, String> {
    let token = api.nexus_token(channel).await.map_err(|err| err.to_string())?;
    log::info!("voz nova: entrando na sala em {}", token.url);
    let options = Opcoes { url: token.url, token: token.token, publicar: true };
    let (client, avisos) = tokio::time::timeout(Duration::from_secs(20), Cliente::entrar(options))
        .await
        .map_err(|_| "o servidor de voz não respondeu".to_owned())?
        .map_err(|err| err.to_string())?;
    let shared = Arc::new(Shared::default());
    shared.mic_open.store(mic_open, Ordering::Relaxed);
    let audio = start_audio(&prefs, shared.clone(), client.falante())?;
    let (events_tx, events) = unbounded_channel();
    let (uplink_tx, uplink) = tokio::sync::watch::channel(false);
    tokio::spawn(run(avisos, shared.clone(), events_tx, uplink_tx));
    log::info!("voz nova: na sala");
    ACTIVE.store(true, Ordering::Relaxed);
    Ok(Room {
        me: (identity, name),
        shared,
        client: Mutex::new(Some(client)),
        audio: Mutex::new(Some(audio)),
        events: Mutex::new(Some(events)),
        uplink,
    })
}

/// A tarefa da sala: quem entra e sai, a voz que chega e quem está falando.
async fn run(
    mut avisos: UnboundedReceiver<Aviso>,
    shared: Arc<Shared>,
    events: UnboundedSender<Event>,
    uplink: tokio::sync::watch::Sender<bool>,
) {
    let mut decoders: HashMap<ParticipanteId, ruopus::OpusDecoder> = HashMap::new();
    let mut loud: HashMap<ParticipanteId, Instant> = HashMap::new();
    let mut speaking: HashSet<String> = HashSet::new();
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    loop {
        let aviso = tokio::select! {
            aviso = avisos.recv() => aviso,
            _ = tick.tick() => {
                let now = Instant::now();
                let people = shared.people.lock().map(|p| p.clone()).unwrap_or_default();
                let next: HashSet<String> = people
                    .iter()
                    .filter(|p| loud.get(&p.id).is_some_and(|t| now.duration_since(*t) < SPEAKING_HOLD))
                    .map(|p| p.identidade.clone())
                    .collect();
                if next != speaking {
                    speaking = next;
                    let _ = events.send(Event::Speakers(speaking.iter().cloned().collect()));
                }
                continue;
            }
        };
        let Some(aviso) = aviso else { break };
        match aviso {
            Aviso::BemVindo { participantes, .. } => {
                if let Ok(mut people) = shared.people.lock() {
                    *people = participantes;
                }
                let _ = events.send(Event::Changed);
            }
            Aviso::Entrou(person) => {
                if let Ok(mut people) = shared.people.lock() {
                    people.retain(|p| p.id != person.id);
                    people.push(person);
                }
                let _ = events.send(Event::Changed);
            }
            Aviso::Saiu(id) => {
                if let Ok(mut people) = shared.people.lock() {
                    people.retain(|p| p.id != id);
                }
                if let Ok(mut mixer) = shared.mixer.lock() {
                    mixer.queues.remove(&id);
                }
                decoders.remove(&id);
                loud.remove(&id);
                let _ = events.send(Event::Changed);
            }
            Aviso::Conectado => log::info!("voz nova: mídia conectada"),
            Aviso::PodeFalar => {
                log::info!("voz nova: envio da voz aberto");
                shared.can_speak.store(true, Ordering::Relaxed);
                let _ = uplink.send(true);
            }
            Aviso::Voz { de, dados, .. } => {
                let decoder = decoders.entry(de).or_insert_with(|| ruopus::OpusDecoder::new(1));
                let samples = match decoder.decode_packet(&dados) {
                    Ok(samples) => samples,
                    Err(err) => {
                        log::debug!("voz nova: pacote ruim ({err:?})");
                        continue;
                    }
                };
                if level_db(&samples) > SPEAKING_DB {
                    loud.insert(de, Instant::now());
                }
                if let Ok(mut mixer) = shared.mixer.lock() {
                    mixer.push(de, &samples);
                }
            }
            Aviso::Caiu(reason) => {
                log::warn!("voz nova: a sala fechou ({reason})");
                break;
            }
        }
    }
    let _ = events.send(Event::Disconnected);
}

/// As filas de cada um, somadas na saída.
#[derive(Default)]
struct Mixer {
    queues: HashMap<ParticipanteId, Queue>,
    /// O volume de cada um; quem não está aqui, 1.0.
    gains: HashMap<ParticipanteId, f32>,
}

#[derive(Default)]
struct Queue {
    samples: VecDeque<f32>,
    /// Juntou o [`PREFILL`] e está tocando; esvaziou, junta de novo.
    playing: bool,
}

impl Mixer {
    fn push(&mut self, from: ParticipanteId, samples: &[f32]) {
        let queue = self.queues.entry(from).or_default();
        queue.samples.extend(samples);
        let excess = queue.samples.len().saturating_sub(MAX_QUEUE);
        queue.samples.drain(..excess);
    }

    /// A próxima amostra da mistura, a 48 kHz.
    fn next(&mut self) -> f32 {
        let mut sum = 0.0;
        for (id, queue) in &mut self.queues {
            if !queue.playing {
                if queue.samples.len() < PREFILL {
                    continue;
                }
                queue.playing = true;
            }
            match queue.samples.pop_front() {
                Some(s) => sum += s * self.gains.get(id).copied().unwrap_or(1.0),
                None => queue.playing = false,
            }
        }
        sum.clamp(-1.0, 1.0)
    }
}

/// Abre o microfone, a saída e o codificador numa thread própria (as streams do `cpal` vivem
/// nela). Soltar o `Sender` fecha tudo.
fn start_audio(
    prefs: &Prefs,
    shared: Arc<Shared>,
    falante: Falante,
) -> Result<mpsc::Sender<()>, String> {
    let (stop, stopped) = mpsc::channel::<()>();
    let (ready, started) = mpsc::channel::<Result<(), String>>();
    let (input, output) = (prefs.input.clone(), prefs.output.clone());
    std::thread::spawn(move || {
        let (frames_tx, frames) = mpsc::channel::<Vec<f32>>();
        match open(input.as_deref(), output.as_deref(), shared, frames_tx) {
            Ok(streams) => {
                let _ = ready.send(Ok(()));
                let encoder = std::thread::spawn(move || encode(&frames, &falante));
                let _ = stopped.recv();
                drop(streams);
                let _ = encoder.join();
            }
            Err(err) => {
                let _ = ready.send(Err(err));
            }
        }
    });
    started.recv().map_err(|_| "o áudio não abriu".to_owned())??;
    Ok(stop)
}

/// Codifica cada quadro de 20 ms e manda. Termina quando a captura fecha.
fn encode(frames: &mpsc::Receiver<Vec<f32>>, falante: &Falante) {
    let mut encoder = new_encoder();
    for frame in frames {
        match encoder.encode(&frame, MAX_PACKET) {
            Ok(packet) => falante.falar(packet),
            Err(err) => log::warn!("voz nova: o Opus recusou um quadro ({err:?})"),
        }
    }
}

/// Só o CELT (o `encode`), em banda cheia: até 20 kHz, como a voz do LiveKit.
fn new_encoder() -> ruopus::OpusEncoder {
    let mut encoder = ruopus::OpusEncoder::new(1);
    encoder.set_application(ruopus::Application::Audio);
    encoder.set_bandwidth(ruopus::Bandwidth::FullBand);
    encoder
}

/// O dispositivo salvo pelo id do Windows (o mesmo do LiveKit); sumiu ou `None`, o padrão.
fn find(host: &cpal::Host, id: Option<&str>, input: bool) -> Option<cpal::Device> {
    let saved = id.and_then(|id| {
        let mut devices =
            if input { host.input_devices().ok()? } else { host.output_devices().ok()? };
        devices.find(|d| d.id().is_ok_and(|d| d.id() == id))
    });
    if id.is_some() && saved.is_none() {
        log::warn!("voz nova: o dispositivo salvo sumiu; fica o padrão do sistema");
    }
    saved.or_else(|| if input { host.default_input_device() } else { host.default_output_device() })
}

fn open(
    input: Option<&str>,
    output: Option<&str>,
    shared: Arc<Shared>,
    frames: mpsc::Sender<Vec<f32>>,
) -> Result<(cpal::Stream, cpal::Stream), String> {
    let host = cpal::default_host();
    let mic = find(&host, input, true).ok_or("nenhum microfone")?;
    let out = find(&host, output, false).ok_or("nenhuma saída")?;
    let mic_config = mic.default_input_config().map_err(|e| e.to_string())?;
    let out_config = out.default_output_config().map_err(|e| e.to_string())?;
    let capture = Capture {
        channels: usize::from(mic_config.channels()),
        resampler: Resampler::new(mic_config.sample_rate(), RATE),
        frame: Vec::with_capacity(FRAME),
        gate: Gate::default(),
        shared: shared.clone(),
        frames,
    };
    let input = match mic_config.sample_format() {
        SampleFormat::F32 => input_stream::<f32>(&mic, &mic_config.config(), capture),
        SampleFormat::I16 => input_stream::<i16>(&mic, &mic_config.config(), capture),
        SampleFormat::I32 => input_stream::<i32>(&mic, &mic_config.config(), capture),
        other => return Err(format!("formato do microfone sem suporte ({other})")),
    }?;
    let playback = Playback {
        channels: usize::from(out_config.channels()),
        resampler: Resampler::new(RATE, out_config.sample_rate()),
        shared,
    };
    let output = match out_config.sample_format() {
        SampleFormat::F32 => output_stream::<f32>(&out, &out_config.config(), playback),
        SampleFormat::I16 => output_stream::<i16>(&out, &out_config.config(), playback),
        SampleFormat::I32 => output_stream::<i32>(&out, &out_config.config(), playback),
        other => return Err(format!("formato da saída sem suporte ({other})")),
    }?;
    input.play().map_err(|e| e.to_string())?;
    output.play().map_err(|e| e.to_string())?;
    log::info!(
        "voz nova: microfone {} Hz x{}, saída {} Hz x{}",
        mic_config.sample_rate(),
        mic_config.channels(),
        out_config.sample_rate(),
        out_config.channels()
    );
    Ok((input, output))
}

/// Reamostragem linear de uma taxa para outra, em fluxo contínuo. Basta para a voz.
struct Resampler {
    /// Quanto a entrada anda a cada amostra de saída.
    step: f64,
    /// A posição da próxima saída entre `prev` (0) e `cur` (1).
    pos: f64,
    prev: f32,
    cur: f32,
}

impl Resampler {
    fn new(from: u32, to: u32) -> Self {
        Self { step: f64::from(from) / f64::from(to.max(1)), pos: 0.0, prev: 0.0, cur: 0.0 }
    }

    /// Empurra as amostras de `input` e devolve as de saída.
    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        for &sample in input {
            self.prev = self.cur;
            self.cur = sample;
            while self.pos < 1.0 {
                #[allow(clippy::cast_possible_truncation)] // de 0 a 1
                let t = self.pos as f32;
                out.push(self.prev + (self.cur - self.prev) * t);
                self.pos += self.step;
            }
            self.pos -= 1.0;
        }
    }

    /// Puxa uma amostra de saída, pedindo à `source` as de entrada que precisar.
    fn pull(&mut self, mut source: impl FnMut() -> f32) -> f32 {
        while self.pos >= 1.0 {
            self.prev = self.cur;
            self.cur = source();
            self.pos -= 1.0;
        }
        #[allow(clippy::cast_possible_truncation)] // de 0 a 1
        let t = self.pos as f32;
        let sample = self.prev + (self.cur - self.prev) * t;
        self.pos += self.step;
        sample
    }
}

/// O lado da captura: mono, 48 kHz, quadros de 20 ms, medidor, porta e mute.
struct Capture {
    channels: usize,
    resampler: Resampler,
    frame: Vec<f32>,
    gate: Gate,
    shared: Arc<Shared>,
    frames: mpsc::Sender<Vec<f32>>,
}

impl Capture {
    fn push(&mut self, data: &[f32]) {
        #[allow(clippy::cast_precision_loss)] // 1 ou 2 canais
        let mono: Vec<f32> = data
            .chunks(self.channels.max(1))
            .map(|c| c.iter().sum::<f32>() / c.len() as f32)
            .collect();
        let mut resampled = Vec::with_capacity(mono.len() * 2);
        self.resampler.push(&mono, &mut resampled);
        for sample in resampled {
            self.frame.push(sample);
            if self.frame.len() == FRAME {
                let frame = std::mem::replace(&mut self.frame, Vec::with_capacity(FRAME));
                self.frame_ready(frame);
            }
        }
    }

    fn frame_ready(&mut self, frame: Vec<f32>) {
        let level = level_db(&frame);
        #[allow(clippy::cast_possible_truncation)] // de -100 a 0 dB
        LEVEL.store((level * 100.0) as i32, Ordering::Relaxed);
        let open = self.gate.pass(level, THRESHOLD_DB.load(Ordering::Relaxed), FRAME, RATE);
        if open
            && self.shared.mic_open.load(Ordering::Relaxed)
            && self.shared.can_speak.load(Ordering::Relaxed)
        {
            let _ = self.frames.send(frame);
        }
    }
}

/// O lado da saída: a mistura, reamostrada para o dispositivo, em todos os canais.
struct Playback {
    channels: usize,
    resampler: Resampler,
    shared: Arc<Shared>,
}

impl Playback {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]) {
        let deafened = self.shared.deafened.load(Ordering::Relaxed);
        let mixer = self.shared.mixer.lock();
        let Ok(mut mixer) = mixer else {
            data.fill(T::from_sample_(0.0));
            return;
        };
        for frame in data.chunks_mut(self.channels.max(1)) {
            let sample = self.resampler.pull(|| mixer.next());
            frame.fill(T::from_sample_(if deafened { 0.0 } else { sample }));
        }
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
            |err| log::warn!("voz nova: microfone: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

fn output_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut playback: Playback,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &_| playback.fill(data),
            |err| log::warn!("voz nova: saída: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_keeps_the_rate() {
        let mut up = Resampler::new(44_100, 48_000);
        let mut out = Vec::new();
        up.push(&vec![0.5; 44_100], &mut out);
        assert!(out.len().abs_diff(48_000) <= 1, "{}", out.len());
        assert!(out[100..].iter().all(|s| (s - 0.5).abs() < 1e-6));

        let mut down = Resampler::new(48_000, 44_100);
        let pulled: Vec<f32> = (0..44_100).map(|_| down.pull(|| 0.25)).collect();
        assert!(pulled[10..].iter().all(|s| (s - 0.25).abs() < 1e-6));
    }

    #[test]
    fn a_voice_waits_60_ms_then_plays_and_waits_again_when_it_runs_dry() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push(id, &[0.1; FRAME * 2]);
        assert!((mixer.next()).abs() < f32::EPSILON, "40 ms ainda não toca");
        mixer.push(id, &[0.1; FRAME]);
        assert!((mixer.next() - 0.1).abs() < 1e-6, "com 60 ms, toca");
        for _ in 1..PREFILL {
            mixer.next();
        }
        assert!(mixer.next().abs() < f32::EPSILON, "esvaziou: silêncio");
        mixer.push(id, &[0.1; FRAME]);
        assert!(mixer.next().abs() < f32::EPSILON, "e junta de novo antes de tocar");
    }

    #[test]
    fn the_mix_sums_with_each_volume_and_clips() {
        let (a, b) = (ParticipanteId(1), ParticipanteId(2));
        let mut mixer = Mixer::default();
        mixer.gains.insert(b, 0.5);
        mixer.push(a, &[0.2; PREFILL]);
        mixer.push(b, &[0.2; PREFILL]);
        assert!((mixer.next() - 0.3).abs() < 1e-6);
        mixer.gains.insert(a, 2.0);
        mixer.push(a, &[0.9; PREFILL]);
        mixer.queues.get_mut(&a).unwrap().samples.retain(|s| *s > 0.5);
        assert!((mixer.next() - 1.0).abs() < f32::EPSILON, "estoura em 1.0");
    }

    #[test]
    fn the_voice_survives_the_opus_round_trip() {
        let (tx, rx) = mpsc::channel();
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..FRAME * 25)
            .map(|i| 0.3 * (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin())
            .collect();
        for frame in tone.chunks(FRAME) {
            tx.send(frame.to_vec()).unwrap();
        }
        drop(tx);
        let mut encoder = new_encoder();
        let mut decoder = ruopus::OpusDecoder::new(1);
        let mut out = Vec::new();
        for frame in rx {
            let packet = encoder.encode(&frame, MAX_PACKET).unwrap();
            assert!(packet.len() <= MAX_PACKET);
            let toc = ruopus::Toc::new(packet[0]);
            assert_eq!(toc.bandwidth(), ruopus::Bandwidth::FullBand, "banda cheia");
            out.extend(decoder.decode_packet(&packet).unwrap());
        }
        assert_eq!(out.len(), tone.len());
        let (sent, got) = (level_db(&tone[FRAME * 5..]), level_db(&out[FRAME * 5..]));
        assert!((sent - got).abs() < 3.0, "{sent} dB enviados, {got} dB recebidos");
    }

    #[test]
    fn the_highs_are_not_cut() {
        // Um tom de 14 kHz (o brilho do "s") chega inteiro; o híbrido cortava em 12 kHz e o
        // banda-larga em 8 kHz, e a voz ficava abafada.
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..FRAME * 25)
            .map(|i| 0.3 * (i as f32 * 14_000.0 * std::f32::consts::TAU / RATE as f32).sin())
            .collect();
        let mut encoder = new_encoder();
        let mut decoder = ruopus::OpusDecoder::new(1);
        let mut out = Vec::new();
        for frame in tone.chunks(FRAME) {
            let packet = encoder.encode(frame, MAX_PACKET).unwrap();
            out.extend(decoder.decode_packet(&packet).unwrap());
        }
        let (sent, got) = (level_db(&tone[FRAME * 5..]), level_db(&out[FRAME * 5..]));
        assert!((sent - got).abs() < 3.0, "{sent} dB enviados, {got} dB recebidos");
    }

    #[test]
    fn a_late_voice_drops_the_oldest() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push(id, &vec![0.1; MAX_QUEUE]);
        mixer.push(id, &[0.2; FRAME]);
        let queue = &mixer.queues[&id];
        assert_eq!(queue.samples.len(), MAX_QUEUE);
        assert!((queue.samples.back().unwrap() - 0.2).abs() < f32::EPSILON);
    }
}
