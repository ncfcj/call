//! Os dois lados do dispositivo de som: o que o microfone capta vira quadros prontos para mandar, e
//! a mistura vira o que a caixa toca. Quem abre o dispositivo é cada app.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI16, AtomicI32, Ordering},
        mpsc,
    },
};

use call_core::{Gate, level_db};

use crate::{Cleaner, Converter, Encoder, FRAME, FarEnd, Mixer, RATE, SPEAKING_DB};

/// O limiar da porta do microfone em dB ([`set_threshold_db`]).
static THRESHOLD_DB: AtomicI16 = AtomicI16::new(i16::MIN);
/// O nível do microfone na chamada, em centésimos de dBFS, para o medidor.
static LEVEL: AtomicI32 = AtomicI32::new(SILENCE);
/// -100 dBFS.
const SILENCE: i32 = -10_000;

pub fn set_threshold_db(db: i16) {
    THRESHOLD_DB.store(db, Ordering::Relaxed);
}

pub fn mic_level_db() -> f32 {
    #[allow(clippy::cast_precision_loss)] // de -10000 a 0
    let level = LEVEL.load(Ordering::Relaxed) as f32 / 100.0;
    level
}

/// A chamada acabou: o medidor volta ao silêncio.
pub fn reset_mic_level() {
    LEVEL.store(SILENCE, Ordering::Relaxed);
}

/// O som de uma chamada: o que a captura, a saída e a tarefa da sala dividem.
#[derive(Default)]
pub struct Sound {
    pub mic_open: AtomicBool,
    /// A sua voz saiu alta desde a última olhada da tarefa da sala: o seu anel verde.
    pub(crate) my_voice: AtomicBool,
    /// A sala já aceita a voz (o Nexus abriu a faixa): antes disso, nada é codificado.
    pub can_speak: AtomicBool,
    pub deafened: AtomicBool,
    pub mixer: Mutex<Mixer>,
    /// O que sai na caixa de som, para o cancelamento de eco.
    far: FarEnd,
}

/// Codifica cada quadro da captura e o entrega a `send`, com quantas amostras ele tem. Termina
/// quando a captura fecha.
pub fn encode(frames: &mpsc::Receiver<Vec<f32>>, send: impl Fn(Vec<u8>, u64)) {
    let mut encoder = Encoder::new();
    for frame in frames {
        if let Some(packet) = encoder.encode(&frame) {
            send(packet, frame.len() as u64);
        }
    }
}

/// O lado da captura: mono, 48 kHz, quadros de 20 ms, medidor, porta e mute.
pub struct Capture {
    channels: usize,
    converter: Converter,
    /// `None`: o aparelho já entrega a voz limpa.
    cleaner: Option<Cleaner>,
    /// A voz convertida e a limpa, reaproveitadas a cada chamada.
    converted: Vec<f32>,
    cleaned: Vec<f32>,
    frame: Vec<f32>,
    gate: Gate,
    sound: Arc<Sound>,
    frames: mpsc::Sender<Vec<f32>>,
}

impl Capture {
    /// De um microfone com `channels` canais a `rate` Hz; cada quadro que passa vai para `frames`.
    /// `clean` tira o eco e o ruído aqui; só um cancelador por vez, então nunca com o do aparelho.
    pub fn new(
        channels: usize,
        rate: u32,
        clean: bool,
        sound: Arc<Sound>,
        frames: mpsc::Sender<Vec<f32>>,
    ) -> Result<Self, String> {
        Ok(Self {
            channels,
            converter: Converter::new(rate, RATE)?,
            cleaner: clean.then(Cleaner::default),
            converted: Vec::new(),
            cleaned: Vec::new(),
            frame: Vec::with_capacity(FRAME),
            gate: Gate::default(),
            sound,
            frames,
        })
    }

    /// O que o microfone captou, em canais intercalados.
    pub fn push(&mut self, data: &[f32]) {
        #[allow(clippy::cast_precision_loss)] // 1 ou 2 canais
        let mono: Vec<f32> = data
            .chunks(self.channels.max(1))
            .map(|c| c.iter().sum::<f32>() / c.len() as f32)
            .collect();
        let mut converted = std::mem::take(&mut self.converted);
        let mut cleaned = std::mem::take(&mut self.cleaned);
        converted.clear();
        cleaned.clear();
        self.converter.push(&mono, &mut converted);
        match &mut self.cleaner {
            Some(cleaner) => cleaner.push(&converted, &self.sound.far, &mut cleaned),
            None => std::mem::swap(&mut converted, &mut cleaned),
        }
        for &sample in &cleaned {
            self.frame.push(sample);
            if self.frame.len() == FRAME {
                let frame = std::mem::replace(&mut self.frame, Vec::with_capacity(FRAME));
                self.frame_ready(frame);
            }
        }
        self.converted = converted;
        self.cleaned = cleaned;
    }

    fn frame_ready(&mut self, frame: Vec<f32>) {
        let level = level_db(&frame);
        #[allow(clippy::cast_possible_truncation)] // de -100 a 0 dB
        LEVEL.store((level * 100.0) as i32, Ordering::Relaxed);
        let threshold = THRESHOLD_DB.load(Ordering::Relaxed);
        let open = self.gate.pass(level, threshold, FRAME, RATE);
        if open
            && self.sound.mic_open.load(Ordering::Relaxed)
            && self.sound.can_speak.load(Ordering::Relaxed)
        {
            if level >= SPEAKING_DB {
                self.sound.my_voice.store(true, Ordering::Relaxed);
            }
            let _ = self.frames.send(frame);
        }
    }
}

/// Quantos blocos de 10 ms da mistura a troca de taxa pede, no máximo, antes de devolver som. Se ela
/// falhar, sai silêncio, e o aparelho de som não fica preso aqui.
const MOST_BLOCKS: usize = 4;

/// O lado da saída: a mistura em estéreo, reamostrada para o dispositivo. Num dispositivo mono,
/// a média dos dois lados; com mais de dois canais, os outros ficam em silêncio.
pub struct Playback {
    channels: usize,
    converter: Converter,
    /// Já na taxa do dispositivo, esperando a vez.
    ready: VecDeque<f32>,
    /// Um pedaço da mistura e ele convertido, reaproveitados: o dispositivo não espera a memória.
    chunk: Vec<f32>,
    converted: Vec<f32>,
    sound: Arc<Sound>,
}

impl Playback {
    /// Para uma saída com `channels` canais a `rate` Hz.
    pub fn new(channels: usize, rate: u32, sound: Arc<Sound>) -> Result<Self, String> {
        let converter = Converter::with_channels(RATE, rate, 2)?;
        Ok(Self {
            channels,
            converter,
            ready: VecDeque::new(),
            chunk: Vec::new(),
            converted: Vec::new(),
            sound,
        })
    }

    /// Enche `data`; o `sample` leva cada amostra para o formato do dispositivo.
    pub fn fill<T: Clone>(&mut self, data: &mut [T], sample: impl Fn(f32) -> T) {
        let deafened = self.sound.deafened.load(Ordering::Relaxed);
        let mixer = self.sound.mixer.lock();
        let Ok(mut mixer) = mixer else {
            data.fill(sample(0.0));
            return;
        };
        for frame in data.chunks_mut(self.channels.max(1)) {
            for _ in 0..MOST_BLOCKS {
                if self.ready.len() >= 2 {
                    break;
                }
                self.chunk.clear();
                for _ in 0..480 {
                    let (l, r) = mixer.next_stereo();
                    self.chunk.extend([l, r]);
                }
                // A referência do eco é o que sai de fato: em silêncio quando ensurdecido.
                let gain = if deafened { 0.0 } else { 0.5 };
                self.sound
                    .far
                    .push(self.chunk.as_chunks::<2>().0.iter().map(|[l, r]| (l + r) * gain));
                self.converted.clear();
                self.converter.push(&self.chunk, &mut self.converted);
                self.ready.extend(&self.converted);
            }
            let (l, r) =
                (self.ready.pop_front().unwrap_or(0.0), self.ready.pop_front().unwrap_or(0.0));
            let (l, r) = if deafened { (0.0, 0.0) } else { (l, r) };
            match frame {
                [mono] => *mono = sample((l + r) / 2.0),
                [left, right, rest @ ..] => {
                    *left = sample(l);
                    *right = sample(r);
                    rest.fill(sample(0.0));
                }
                [] => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{MutexGuard, PoisonError};

    use nexus_cliente::ParticipanteId;

    use super::*;

    /// O medidor e o limiar são do processo inteiro: um teste da captura por vez.
    fn alone() -> MutexGuard<'static, ()> {
        static ALONE: Mutex<()> = Mutex::new(());
        ALONE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Uma captura de `channels` canais já em chamada, sem limpeza.
    fn capture(channels: usize) -> (Capture, mpsc::Receiver<Vec<f32>>, Arc<Sound>) {
        let sound = Arc::new(Sound::default());
        sound.can_speak.store(true, Ordering::Relaxed);
        sound.mic_open.store(true, Ordering::Relaxed);
        let (frames, sent) = mpsc::channel();
        (Capture::new(channels, RATE, false, sound.clone(), frames).unwrap(), sent, sound)
    }

    #[test]
    fn only_a_voice_that_goes_out_lights_you_up() {
        let _alone = alone();
        let (mut capture, sent, sound) = capture(1);
        let mut lights = |sample| {
            capture.frame_ready(vec![sample; FRAME]);
            sound.my_voice.swap(false, Ordering::Relaxed)
        };
        sound.mic_open.store(false, Ordering::Relaxed);
        assert!(!lights(0.1), "mudo");
        sound.mic_open.store(true, Ordering::Relaxed);
        assert!(lights(0.1), "falando");
        assert!(!lights(0.0001), "em silêncio");
        sound.can_speak.store(false, Ordering::Relaxed);
        assert!(!lights(0.1), "sem a conexão de envio, ninguém ouve");
        assert_eq!(sent.try_iter().count(), 2);
    }

    #[test]
    fn the_microphone_becomes_mono_frames_of_20_ms() {
        let _alone = alone();
        let (mut capture, sent, _) = capture(2);
        capture.push(&[0.2, 0.4].repeat(FRAME - 1));
        assert!(sent.try_recv().is_err(), "falta uma amostra");
        capture.push(&[0.2, 0.4].repeat(FRAME + 1));
        for _ in 0..2 {
            let frame = sent.try_recv().unwrap();
            assert_eq!(frame.len(), FRAME);
            assert!(frame.iter().all(|s| (s - 0.3).abs() < 1e-6), "a média dos dois canais");
        }
        assert!(sent.try_recv().is_err());
    }

    #[test]
    fn the_cleaner_takes_the_noise_off_when_asked() {
        let _alone = alone();
        let sound = Arc::new(Sound::default());
        let (frames, sent) = mpsc::channel();
        let mut capture = Capture::new(1, RATE, true, sound.clone(), frames).unwrap();
        sound.can_speak.store(true, Ordering::Relaxed);
        sound.mic_open.store(true, Ordering::Relaxed);
        capture.push(&[0.3; FRAME * 10]);
        let last = sent.try_iter().last().unwrap();
        assert!(level_db(&last) < -30.0, "{} dB: isso não é voz", level_db(&last));
    }

    #[test]
    fn the_meter_and_the_threshold_follow_the_microphone() {
        let _alone = alone();
        reset_mic_level();
        assert!((mic_level_db() + 100.0).abs() < 0.01);
        let (mut capture, sent, _) = capture(1);
        capture.push(&[0.01; FRAME]);
        assert!((mic_level_db() + 40.0).abs() < 0.1, "{} dB", mic_level_db());
        assert!(sent.try_recv().is_ok(), "sem limiar, passa tudo");
        set_threshold_db(-30);
        capture.push(&[0.01; FRAME]);
        assert!(sent.try_recv().is_err(), "abaixo do limiar");
        capture.push(&[0.1; FRAME]);
        assert!(sent.try_recv().is_ok());
        set_threshold_db(i16::MIN);
        reset_mic_level();
        assert!((mic_level_db() + 100.0).abs() < 0.01);
    }

    #[test]
    fn each_frame_leaves_as_a_packet_with_its_length() {
        let (tx, frames) = mpsc::channel();
        tx.send(vec![0.1; FRAME]).unwrap();
        tx.send(vec![0.1; FRAME]).unwrap();
        drop(tx);
        let packets = Mutex::new(Vec::new());
        encode(&frames, |packet, samples| packets.lock().unwrap().push((packet, samples)));
        let packets = packets.into_inner().unwrap();
        assert_eq!(packets.len(), 2);
        assert!(
            packets
                .iter()
                .all(|(packet, n)| *n == 960 && crate::codec::split_red(packet).is_some())
        );
    }

    /// Os 10 ms que uma saída de `channels` canais toca de um som com 0,4 à esquerda e 0,2 à
    /// direita, e o que o cancelamento de eco ouviu.
    fn played(channels: usize, deafened: bool) -> (Vec<f32>, Vec<[f32; 480]>) {
        let sound = Arc::new(Sound::default());
        sound.deafened.store(deafened, Ordering::Relaxed);
        sound.mixer.lock().unwrap().push_screen(ParticipanteId(1), &[0.4, 0.2].repeat(FRAME * 5));
        let mut data = vec![9.0; 480 * channels];
        Playback::new(channels, RATE, sound.clone()).unwrap().fill(&mut data, |s| s);
        let mut far = Vec::new();
        let mut block = [0.0; 480];
        while sound.far.pop(&mut block) {
            far.push(block);
        }
        (data, far)
    }

    fn all_near(samples: &[f32], frame: &[f32]) -> bool {
        let near = |f: &[f32]| f.iter().zip(frame).all(|(a, b)| (a - b).abs() < 1e-6);
        samples.chunks(frame.len()).all(near)
    }

    #[test]
    fn each_device_plays_the_mix_in_its_channels() {
        assert!(all_near(&played(2, false).0, &[0.4, 0.2]));
        assert!(all_near(&played(1, false).0, &[0.3]), "a média");
        let (surround, far) = played(4, false);
        assert!(all_near(&surround, &[0.4, 0.2, 0.0, 0.0]));
        assert_eq!(far.len(), 1, "só o que o dispositivo pediu sai da mistura");
        assert!(all_near(&far[0], &[0.3]), "e o cancelamento de eco ouve o mesmo");
    }

    #[test]
    fn deafened_nothing_plays_and_nothing_is_an_echo() {
        let (data, far) = played(2, true);
        assert!(all_near(&data, &[0.0]));
        assert!(all_near(&far[0], &[0.0]));
    }
}
