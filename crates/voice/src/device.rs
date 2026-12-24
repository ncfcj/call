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
use nexus_cliente::Falante;

use crate::{Cleaner, Converter, Encoder, FRAME, FarEnd, Mixer, RATE, SPEAKING_DB};

/// O limiar da porta do microfone em dB ([`set_threshold_db`]).
static THRESHOLD_DB: AtomicI16 = AtomicI16::new(i16::MIN);
/// O nível do microfone na chamada, em centésimos de dBFS, para o medidor.
static LEVEL: AtomicI32 = AtomicI32::new(-10_000);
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
    LEVEL.store(-10_000, Ordering::Relaxed);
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

/// Codifica cada quadro da captura e manda. Termina quando a captura fecha.
pub fn encode(frames: &mpsc::Receiver<Vec<f32>>, falante: &Falante) {
    let mut encoder = Encoder::new();
    for frame in frames {
        if let Some(packet) = encoder.encode(&frame) {
            falante.falar_trecho(packet, frame.len() as u64);
        }
    }
}

/// O lado da captura: mono, 48 kHz, quadros de 20 ms, medidor, porta e mute.
pub struct Capture {
    channels: usize,
    converter: Converter,
    cleaner: Cleaner,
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
    pub fn new(
        channels: usize,
        rate: u32,
        sound: Arc<Sound>,
        frames: mpsc::Sender<Vec<f32>>,
    ) -> Result<Self, String> {
        Ok(Self {
            channels,
            converter: Converter::new(rate, RATE)?,
            cleaner: Cleaner::default(),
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
        self.cleaner.push(&converted, &self.sound.far, &mut cleaned);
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
            if level > SPEAKING_DB {
                self.sound.my_voice.store(true, Ordering::Relaxed);
            }
            let _ = self.frames.send(frame);
        }
    }
}

/// O lado da saída: a mistura em estéreo, reamostrada para o dispositivo. Num dispositivo mono,
/// a média dos dois lados; com mais de dois canais, os outros ficam em silêncio.
pub struct Playback {
    channels: usize,
    converter: Converter,
    /// Já na taxa do dispositivo, esperando a vez.
    ready: VecDeque<f32>,
    sound: Arc<Sound>,
}

impl Playback {
    /// Para uma saída com `channels` canais a `rate` Hz.
    pub fn new(channels: usize, rate: u32, sound: Arc<Sound>) -> Result<Self, String> {
        let converter = Converter::with_channels(RATE, rate, 2)?;
        Ok(Self { channels, converter, ready: VecDeque::new(), sound })
    }

    /// Enche `data`; o `sample` leva cada amostra para o formato do dispositivo.
    pub fn fill<T: Clone>(&mut self, data: &mut [T], sample: impl Fn(f32) -> T) {
        let deafened = self.sound.deafened.load(Ordering::Relaxed);
        let mixer = self.sound.mixer.lock();
        let Ok(mut mixer) = mixer else {
            data.fill(sample(0.0));
            return;
        };
        let mut chunk = Vec::with_capacity(960);
        let mut converted = Vec::new();
        for frame in data.chunks_mut(self.channels.max(1)) {
            while self.ready.len() < 2 {
                chunk.clear();
                for _ in 0..480 {
                    let (l, r) = mixer.next_stereo();
                    chunk.extend([l, r]);
                }
                // A referência do eco é o que sai de fato: em silêncio quando ensurdecido.
                let gain = if deafened { 0.0 } else { 0.5 };
                self.sound.far.push(chunk.as_chunks::<2>().0.iter().map(|[l, r]| (l + r) * gain));
                converted.clear();
                self.converter.push(&chunk, &mut converted);
                self.ready.extend(&converted);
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
    use super::*;

    #[test]
    fn only_a_voice_that_goes_out_lights_you_up() {
        let sound = Arc::new(Sound::default());
        let (frames, sent) = mpsc::channel();
        let mut capture = Capture::new(1, RATE, sound.clone(), frames).unwrap();
        let mut lights = |sample| {
            capture.frame_ready(vec![sample; FRAME]);
            sound.my_voice.swap(false, Ordering::Relaxed)
        };
        sound.can_speak.store(true, Ordering::Relaxed);
        assert!(!lights(0.1), "mudo");
        sound.mic_open.store(true, Ordering::Relaxed);
        assert!(lights(0.1), "falando");
        assert!(!lights(0.0001), "em silêncio");
        sound.can_speak.store(false, Ordering::Relaxed);
        assert!(!lights(0.1), "sem a conexão de envio, ninguém ouve");
        assert_eq!(sent.try_iter().count(), 2);
    }
}
