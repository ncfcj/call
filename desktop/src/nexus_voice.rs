//! A "voz nova": a voz pelo Nexus (a nossa mídia, no lugar do LiveKit), ligada pela linha
//! `voz=nexus` do config.txt. Por enquanto só a voz: sem tela, câmera, cancelamento de eco nem
//! redução de ruído (use fone).
//!
//! Duas qualidades ([`Quality`]):
//! - Opus (`voz=nexus`, o padrão): híbrido em banda cheia (até 20 kHz) a 48 kbps, a mesma taxa
//!   máxima do LiveKit no Call, e cada pacote leva também o anterior (como o RED do LiveKit), então
//!   um pacote perdido sai do seguinte: ~97 kbps por pessoa falando;
//! - estúdio (`voz=nexus-estudio`): PCM de 24 bits a 48 kHz, sem compressão nenhuma: o que o
//!   microfone captou chega igual, bit a bit, em pacotes de 5 ms (1,15 Mbps por pessoa falando).
//!
//! Quem recebe entende os dois (cada pacote começa com o seu [`STUDIO_MAGIC`] ou [`RED_MAGIC`]) e
//! o Opus puro das versões anteriores.
//!
//! O microfone e a saída são do `cpal` (abertos a 48 kHz quando o dispositivo deixa), o Opus é o
//! `ruopus`, a troca de taxa é o `rubato` (FFT) e a sala é o `nexus-cliente`:
//! - captura: mono, em 48 kHz, em quadros do tamanho do pacote; a porta do limiar e o mute
//!   decidem o que passa; uma thread codifica e manda;
//! - recepção: cada pessoa tem a sua fila (60 ms antes de começar a tocar); a saída soma as
//!   filas, com o volume de cada um, e converte para a taxa do dispositivo.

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
use audioadapter_buffers::direct::InterleavedSlice;
use call_core::{Gate, level_db};
use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use nexus_cliente::{Aviso, Cliente, Falante, Opcoes, Participante, ParticipanteId};
use proto::ChannelId;
use rubato::{Fft, FixedSync, Resampler as _};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::voice::{Event, Prefs};

/// A taxa da voz e da mistura.
const RATE: u32 = 48_000;
/// 20 ms a 48 kHz: o pacote do Opus.
const FRAME: usize = 960;
/// 5 ms a 48 kHz: o pacote de estúdio (722 bytes, abaixo dos ~1200 de um pacote UDP seguro).
const STUDIO_FRAME: usize = 240;
/// O começo do pacote de estúdio. O nosso Opus é mono, e um pacote Opus mono nunca começa com
/// 0xFF (o bit de estéreo do primeiro byte é o 0x04), então não há como confundir.
pub const STUDIO_MAGIC: [u8; 2] = [0xFF, 0x18];
/// A escala do PCM de 24 bits.
const PCM24_MAX: f32 = 8_388_607.0;
/// O começo do pacote com redundância: `RED_MAGIC`, o tamanho do quadro anterior (u16 LE), o
/// quadro anterior e o atual. Também nunca é um Opus mono.
pub const RED_MAGIC: [u8; 2] = [0xFF, 0x52];
/// A taxa do Opus: a mesma do LiveKit no Call (o `MUSIC`, 48 kbps, padrão do SDK).
const OPUS_BITRATE: u32 = 48_000;
/// O orçamento de cada quadro de 20 ms a [`OPUS_BITRATE`] (o híbrido é taxa constante: 121 bytes).
///
/// Medido em 16/12 com fala real e PESQ-WB (de 1 a 4,64): o híbrido do `ruopus` a 48 kbps dá
/// 4,42, o libopus (o do LiveKit) 4,30; com 5% de perda, 4,42 com a redundância contra 2,92 do
/// libopus sem ela. O automático do `ruopus` caía em banda estreita (2,85, a voz abafada) e o CELT
/// puro trava abaixo de 64 kbps.
const OPUS_BYTES: usize = (OPUS_BITRATE / 400) as usize;
/// Até quantos quadros perdidos seguidos inventar (a ocultação do Opus); mais que isso, silêncio.
const MAX_CONCEAL: u64 = 5;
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

/// Como a voz sai. Quem recebe toca as duas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Quality {
    /// Opus híbrido em banda cheia, 48 kbps, com o pacote anterior junto.
    #[default]
    Opus,
    /// PCM de 24 bits, sem compressão.
    Studio,
}

impl Quality {
    /// As amostras (a 48 kHz) de cada pacote.
    fn frame(self) -> usize {
        match self {
            Self::Studio => STUDIO_FRAME,
            Self::Opus => FRAME,
        }
    }
}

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
    quality: Quality,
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
    log::info!("voz nova: qualidade {quality:?}");
    let audio = start_audio(&prefs, shared.clone(), client.falante(), quality)?;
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
    let mut incoming: HashMap<ParticipanteId, Incoming> = HashMap::new();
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
                incoming.remove(&id);
                loud.remove(&id);
                let _ = events.send(Event::Changed);
            }
            Aviso::Conectado => log::info!("voz nova: mídia conectada"),
            Aviso::PodeFalar => {
                log::info!("voz nova: envio da voz aberto");
                shared.can_speak.store(true, Ordering::Relaxed);
                let _ = uplink.send(true);
            }
            Aviso::Voz { de, tempo, dados } => {
                let samples = incoming.entry(de).or_default().receive(tempo, &dados);
                if samples.is_empty() {
                    continue;
                }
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
    quality: Quality,
) -> Result<mpsc::Sender<()>, String> {
    let (stop, stopped) = mpsc::channel::<()>();
    let (ready, started) = mpsc::channel::<Result<(), String>>();
    let (input, output) = (prefs.input.clone(), prefs.output.clone());
    std::thread::spawn(move || {
        let (frames_tx, frames) = mpsc::channel::<Vec<f32>>();
        match open(input.as_deref(), output.as_deref(), shared, frames_tx, quality.frame()) {
            Ok(streams) => {
                let _ = ready.send(Ok(()));
                let encoder = std::thread::spawn(move || encode(&frames, &falante, quality));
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

/// Codifica cada quadro e manda. Termina quando a captura fecha.
fn encode(frames: &mpsc::Receiver<Vec<f32>>, falante: &Falante, quality: Quality) {
    match quality {
        Quality::Studio => {
            for frame in frames {
                falante.falar_trecho(pcm24(&frame), frame.len() as u64);
            }
        }
        Quality::Opus => {
            let mut encoder = Encoder::new();
            for frame in frames {
                if let Some(packet) = encoder.encode(&frame) {
                    falante.falar_trecho(packet, frame.len() as u64);
                }
            }
        }
    }
}

/// O pacote de estúdio: [`STUDIO_MAGIC`] e as amostras em PCM de 24 bits (little-endian).
fn pcm24(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(STUDIO_MAGIC.len() + samples.len() * 3);
    out.extend_from_slice(&STUDIO_MAGIC);
    for &s in samples {
        #[allow(clippy::cast_possible_truncation)] // de -2^23 a 2^23
        let v = (s.clamp(-1.0, 1.0) * PCM24_MAX).round() as i32;
        out.extend_from_slice(&v.to_le_bytes()[..3]);
    }
    out
}

/// Lê um pacote de estúdio; `None` se não for um (é Opus).
fn decode_pcm24(data: &[u8]) -> Option<Vec<f32>> {
    let body = data.strip_prefix(&STUDIO_MAGIC)?;
    if body.len() % 3 != 0 {
        return None;
    }
    Some(
        body.as_chunks::<3>()
            .0
            .iter()
            .map(|&[a, b, c]| {
                let sign = if c & 0x80 == 0 { 0 } else { 0xFF };
                #[allow(clippy::cast_precision_loss)] // 24 bits cabem no f32
                let v = i32::from_le_bytes([a, b, c, sign]) as f32;
                v / PCM24_MAX
            })
            .collect(),
    )
}

/// O Opus de quem fala: híbrido em banda cheia e o quadro anterior junto em cada pacote.
struct Encoder {
    opus: ruopus::OpusEncoder,
    previous: Vec<u8>,
}

impl Encoder {
    fn new() -> Self {
        Self { opus: new_opus(), previous: Vec::new() }
    }

    /// O pacote do quadro, ou `None` se o Opus falhou nele (o quadro fica de fora).
    fn encode(&mut self, frame: &[f32]) -> Option<Vec<u8>> {
        // O `ruopus` documenta um pânico se o pacote não couber no orçamento; não aconteceu com
        // nenhum sinal medido (ruído cheio, estouro, silêncio), mas, se acontecer, perde-se um
        // quadro e não a chamada.
        let opus = &mut self.opus;
        let current = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            opus.encode_hybrid(frame, OPUS_BYTES)
        })) {
            Ok(Ok(packet)) => packet,
            Ok(Err(err)) => {
                log::warn!("voz nova: o Opus recusou um quadro ({err:?})");
                return None;
            }
            Err(_) => {
                log::warn!("voz nova: o Opus falhou num quadro; recomeçando o codificador");
                self.opus = new_opus();
                self.previous.clear();
                return None;
            }
        };
        let previous = std::mem::replace(&mut self.previous, current);
        let mut packet = Vec::with_capacity(4 + previous.len() + self.previous.len());
        packet.extend_from_slice(&RED_MAGIC);
        packet.extend_from_slice(&u16::try_from(previous.len()).unwrap_or(0).to_le_bytes());
        packet.extend_from_slice(&previous);
        packet.extend_from_slice(&self.previous);
        Some(packet)
    }
}

fn new_opus() -> ruopus::OpusEncoder {
    let mut opus = ruopus::OpusEncoder::new(1);
    opus.set_application(ruopus::Application::Audio);
    opus.set_bitrate(Some(OPUS_BITRATE));
    opus.set_bandwidth(ruopus::Bandwidth::FullBand);
    opus
}

/// Separa um pacote com redundância em (anterior, atual); `None` se não for um.
fn split_red(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let body = data.strip_prefix(&RED_MAGIC)?;
    let (len, rest) = body.split_first_chunk::<2>()?;
    let len = usize::from(u16::from_le_bytes(*len));
    (len < rest.len()).then(|| rest.split_at(len))
}

/// A voz que chega de uma pessoa: o decodificador e onde o relógio dela parou.
#[derive(Default)]
struct Incoming {
    decoder: Option<ruopus::OpusDecoder>,
    /// O relógio (48 kHz) do último quadro tocado.
    last: Option<u64>,
}

impl Incoming {
    /// As amostras a tocar por este pacote: os quadros que faltavam (do pacote anterior que veio
    /// junto, ou inventados pelo Opus) e o dele. Vazio se o pacote atrasou ou não presta.
    fn receive(&mut self, tempo: u64, data: &[u8]) -> Vec<f32> {
        if let Some(samples) = decode_pcm24(data) {
            self.last = None;
            return samples;
        }
        let (previous, current) = split_red(data).unwrap_or((&[], data));
        let frame = FRAME as u64;
        let missing = match self.last {
            Some(last) if tempo <= last => return Vec::new(),
            Some(last) => (tempo - last) / frame - 1,
            None => 0,
        };
        let decoder = self.decoder.get_or_insert_with(|| ruopus::OpusDecoder::new(1));
        let mut out = Vec::new();
        if (1..=MAX_CONCEAL).contains(&missing) {
            for _ in 1..missing {
                out.extend(decoder.decode_lost(FRAME));
            }
            if previous.is_empty() {
                out.extend(decoder.decode_lost(FRAME));
            } else {
                match decoder.decode_packet(previous) {
                    Ok(samples) => out.extend(samples),
                    Err(_) => out.extend(decoder.decode_lost(FRAME)),
                }
            }
        }
        match decoder.decode_packet(current) {
            Ok(samples) => out.extend(samples),
            Err(err) => {
                log::debug!("voz nova: pacote ruim ({err:?})");
                return out;
            }
        }
        self.last = Some(tempo);
        out
    }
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

/// A configuração do dispositivo a 48 kHz, quando ele deixa (sem troca de taxa nenhuma); senão,
/// a padrão.
fn config_48k(device: &cpal::Device, input: bool) -> Result<cpal::SupportedStreamConfig, String> {
    let default =
        if input { device.default_input_config() } else { device.default_output_config() }
            .map_err(|e| e.to_string())?;
    if default.sample_rate() == RATE {
        return Ok(default);
    }
    let ranges: Vec<_> = if input {
        device.supported_input_configs().map(Iterator::collect)
    } else {
        device.supported_output_configs().map(Iterator::collect)
    }
    .unwrap_or_default();
    Ok(ranges
        .into_iter()
        .filter(|r| {
            r.channels() == default.channels()
                && r.min_sample_rate() <= RATE
                && RATE <= r.max_sample_rate()
        })
        .max_by_key(|r| r.sample_format() == SampleFormat::F32)
        .map_or(default, |r| r.with_sample_rate(RATE)))
}

fn open(
    input: Option<&str>,
    output: Option<&str>,
    shared: Arc<Shared>,
    frames: mpsc::Sender<Vec<f32>>,
    frame_len: usize,
) -> Result<(cpal::Stream, cpal::Stream), String> {
    let host = cpal::default_host();
    let mic = find(&host, input, true).ok_or("nenhum microfone")?;
    let out = find(&host, output, false).ok_or("nenhuma saída")?;
    let mic_config = config_48k(&mic, true)?;
    let out_config = config_48k(&out, false)?;
    let capture = Capture {
        channels: usize::from(mic_config.channels()),
        converter: Converter::new(mic_config.sample_rate(), RATE)?,
        frame: Vec::with_capacity(frame_len),
        frame_len,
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
        converter: Converter::new(RATE, out_config.sample_rate())?,
        ready: VecDeque::new(),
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

/// Troca de taxa em fluxo, mono, pelo `rubato` (FFT: a mesma qualidade do sinc, mais barata).
/// Na mesma taxa, passa direto, sem tocar nas amostras. A linear de antes perdia os agudos:
/// medido em 16/12, 15 dB de relação sinal-ruído de 44,1 para 48 kHz; o FFT dá 51 dB.
struct Converter {
    fft: Option<Fft<f32>>,
    input: Vec<f32>,
}

impl Converter {
    fn new(from: u32, to: u32) -> Result<Self, String> {
        let fft = if from == to {
            None
        } else {
            let (from, to) = (from as usize, to as usize);
            Some(Fft::new(from, to, 480, 1, FixedSync::Input).map_err(|e| e.to_string())?)
        };
        Ok(Self { fft, input: Vec::new() })
    }

    /// Empurra as amostras de `input` e põe em `out` as que já saíram.
    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let Some(fft) = &mut self.fft else {
            out.extend_from_slice(input);
            return;
        };
        self.input.extend_from_slice(input);
        loop {
            let n = fft.input_frames_next();
            if self.input.len() < n {
                break;
            }
            let Ok(chunk) = InterleavedSlice::new(&self.input[..n], 1, n) else { break };
            match fft.process(&chunk, None) {
                Ok(done) => out.extend(done.take_data()),
                Err(err) => log::warn!("voz nova: troca de taxa ({err})"),
            }
            self.input.drain(..n);
        }
    }
}

/// O lado da captura: mono, 48 kHz, quadros de 20 ms, medidor, porta e mute.
struct Capture {
    channels: usize,
    converter: Converter,
    frame: Vec<f32>,
    frame_len: usize,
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
        let mut converted = Vec::with_capacity(mono.len() * 2);
        self.converter.push(&mono, &mut converted);
        for sample in converted {
            self.frame.push(sample);
            if self.frame.len() == self.frame_len {
                let frame = std::mem::replace(&mut self.frame, Vec::with_capacity(self.frame_len));
                self.frame_ready(frame);
            }
        }
    }

    fn frame_ready(&mut self, frame: Vec<f32>) {
        let level = level_db(&frame);
        #[allow(clippy::cast_possible_truncation)] // de -100 a 0 dB
        LEVEL.store((level * 100.0) as i32, Ordering::Relaxed);
        let threshold = THRESHOLD_DB.load(Ordering::Relaxed);
        let open = self.gate.pass(level, threshold, self.frame_len, RATE);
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
    converter: Converter,
    /// Já na taxa do dispositivo, esperando a vez.
    ready: VecDeque<f32>,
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
        let mut chunk = Vec::with_capacity(480);
        let mut converted = Vec::new();
        for frame in data.chunks_mut(self.channels.max(1)) {
            while self.ready.is_empty() {
                chunk.clear();
                chunk.extend((0..480).map(|_| mixer.next()));
                converted.clear();
                self.converter.push(&chunk, &mut converted);
                self.ready.extend(&converted);
            }
            let sample = self.ready.pop_front().unwrap_or(0.0);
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
    fn the_converter_keeps_the_rate_and_the_highs() {
        // 44,1 para 48 kHz, em pedaços do tamanho do callback do cpal: um tom de 15 kHz chega
        // com o mesmo nível (a linear de antes perdia uns 10 dB aqui).
        let mut up = Converter::new(44_100, 48_000).unwrap();
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..44_100)
            .map(|i| 0.3 * (i as f32 * 15_000.0 * std::f32::consts::TAU / 44_100.0).sin())
            .collect();
        let mut out = Vec::new();
        for chunk in tone.chunks(441) {
            up.push(chunk, &mut out);
        }
        assert!(out.len().abs_diff(48_000) <= 960, "{}", out.len());
        let (sent, got) = (level_db(&tone[4410..]), level_db(&out[4800..out.len() - 960]));
        assert!((sent - got).abs() < 0.5, "{sent} dB, {got} dB");

        let mut same = Converter::new(48_000, 48_000).unwrap();
        let mut out = Vec::new();
        same.push(&[0.1, -0.2, 0.3], &mut out);
        assert_eq!(out, [0.1, -0.2, 0.3], "na mesma taxa, passa igual");
    }

    #[test]
    fn studio_is_lossless_and_never_looks_like_our_opus() {
        #[allow(clippy::cast_precision_loss)]
        let samples: Vec<f32> =
            (0..STUDIO_FRAME).map(|i| ((i as f32) / 37.0).sin() * 0.9).collect();
        let packet = pcm24(&samples);
        assert_eq!(packet.len(), 722);
        let back = decode_pcm24(&packet).unwrap();
        for (a, b) in samples.iter().zip(&back) {
            assert!((a - b).abs() <= 0.5 / PCM24_MAX, "24 bits: {a} {b}");
        }
        assert_eq!(decode_pcm24(&pcm24(&[-1.0, 1.0])).unwrap(), [-1.0, 1.0]);
        // O nosso Opus é mono: o primeiro byte nunca tem o bit de estéreo, e nunca é 0xFF.
        let mut encoder = Encoder::new();
        let packet = encoder.encode(&[0.1; FRAME]).unwrap();
        assert!(decode_pcm24(&packet).is_none());
        let (previous, current) = split_red(&packet).unwrap();
        assert!(previous.is_empty(), "o primeiro não tem anterior");
        assert_eq!(current[0] & 0x04, 0);
        assert!(split_red(current).is_none() && decode_pcm24(current).is_none());
    }

    /// Um tom em quadros de 20 ms.
    fn tone(hz: f32) -> Vec<Vec<f32>> {
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..FRAME * 25)
            .map(|i| 0.3 * (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin())
            .collect();
        tone.chunks(FRAME).map(<[f32]>::to_vec).collect()
    }

    /// Codifica `frames`, entrega só os pacotes que `arrives` deixa e devolve o que tocou.
    fn through(frames: &[Vec<f32>], arrives: impl Fn(usize) -> bool) -> Vec<f32> {
        let mut encoder = Encoder::new();
        let mut incoming = Incoming::default();
        let mut out = Vec::new();
        for (i, frame) in frames.iter().enumerate() {
            let packet = encoder.encode(frame).unwrap();
            assert_eq!(packet.len(), if i == 0 { 125 } else { 246 }, "48 kbps, com o anterior");
            let current = split_red(&packet).unwrap().1;
            let toc = ruopus::Toc::new(current[0]);
            assert_eq!(toc.bandwidth(), ruopus::Bandwidth::FullBand, "banda cheia");
            if arrives(i) {
                out.extend(incoming.receive((i * FRAME) as u64 + 7, &packet));
            }
        }
        out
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
        let frames = tone(440.0);
        let out = through(&frames, |_| true);
        let sent = frames.concat();
        assert_eq!(out.len(), sent.len());
        let (sent, got) = (level_db(&sent[FRAME * 5..]), level_db(&out[FRAME * 5..]));
        assert!((sent - got).abs() < 3.0, "{sent} dB enviados, {got} dB recebidos");
    }

    #[test]
    fn a_lost_packet_comes_back_from_the_next_one() {
        let frames = tone(440.0);
        let whole = through(&frames, |_| true);
        let lost_one = through(&frames, |i| i != 10);
        assert_eq!(lost_one, whole, "o 10 veio dentro do 11, igual");
        // Dois seguidos: o primeiro o Opus inventa, o segundo vem no seguinte; o tempo não anda.
        let lost_two = through(&frames, |i| i != 10 && i != 11);
        assert_eq!(lost_two.len(), whole.len());
        let (got, want) = (level_db(&lost_two[FRAME * 10..]), level_db(&whole[FRAME * 10..]));
        assert!((got - want).abs() < 1.0, "{got} dB, {want} dB");
    }

    #[test]
    fn late_packets_are_dropped_and_old_opus_still_plays() {
        let mut encoder = Encoder::new();
        let mut incoming = Incoming::default();
        let first = encoder.encode(&[0.1; FRAME]).unwrap();
        let second = encoder.encode(&[0.1; FRAME]).unwrap();
        assert_eq!(incoming.receive(1920, &second).len(), FRAME);
        assert!(incoming.receive(960, &first).is_empty(), "chegou atrasado");
        // As versões anteriores mandam o Opus sem a redundância.
        let plain = new_opus().encode_hybrid(&[0.1; FRAME], OPUS_BYTES).unwrap();
        assert_eq!(Incoming::default().receive(0, &plain).len(), FRAME);
    }

    #[test]
    fn the_highs_are_not_cut() {
        // Um tom de 14 kHz (o brilho do "s") chega inteiro; o híbrido cortava em 12 kHz e o
        // banda-larga em 8 kHz, e a voz ficava abafada.
        let frames = tone(14_000.0);
        let out = through(&frames, |_| true);
        let tone = frames.concat();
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
