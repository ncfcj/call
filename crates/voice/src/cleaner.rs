//! O cancelamento de eco e de ruído do microfone na chamada, em Rust puro.
//!
//! - Eco: o AEC3 do `sonora` (o mesmo algoritmo do WebRTC), com a mistura que
//!   sai na caixa de som como referência. A Etapa 0 do Nexus mediu: tira o eco tanto quanto o do
//!   C++ (menos de 1 dB de diferença) a um quarto da CPU.
//! - Ruído: a escolha de Configurações > Voz (`noise=` no config.txt): Desligado, Padrão (a supressão
//!   clássica do WebRTC, aqui a do `sonora`) ou Avançado (o RNNoise, depois do eco).
//!
//! Tudo a 48 kHz, em quadros de 10 ms, dentro da thread do microfone: nada é alocado por quadro.

use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicU8, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use nnnoiseless::DenoiseState;
use sonora::config::{
    EchoCanceller, HighPassFilter, MaxProcessingRate, NoiseSuppression, Pipeline,
};

/// 10 ms a 48 kHz: o quadro do `sonora` e do RNNoise.
pub const STEP: usize = nnnoiseless::FRAME_SIZE;
/// Mais que isso de referência esperando (a captura parou), o mais velho sai: 500 ms.
const MAX_FAR: usize = STEP * 50;
/// Metade do tempo de um quadro: acima disso, a limpeza está atrasando o microfone.
const SLOW: Duration = Duration::from_millis(5);

/// O modo de ruído: 0 desligado, 1 padrão, 2 avançado (o RNNoise, o padrão do app).
static NOISE: AtomicU8 = AtomicU8::new(2);
static SLOW_FRAMES: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noise {
    Off,
    Standard,
    Advanced,
}

impl Noise {
    fn load() -> Self {
        match NOISE.load(Ordering::Relaxed) {
            0 => Self::Off,
            1 => Self::Standard,
            _ => Self::Advanced,
        }
    }
}

pub fn set_noise(noise: Noise) {
    NOISE.store(
        match noise {
            Noise::Off => 0,
            Noise::Standard => 1,
            Noise::Advanced => 2,
        },
        Ordering::Relaxed,
    );
}

/// Quantos quadros passaram de 5 ms na limpeza desde que o app abriu.
pub fn slow_frames() -> u32 {
    SLOW_FRAMES.load(Ordering::Relaxed)
}

/// O que sai na caixa de som (mono, 48 kHz): a saída põe, o microfone tira.
#[derive(Default)]
pub struct FarEnd(Mutex<VecDeque<f32>>);

impl FarEnd {
    pub fn push(&self, samples: impl IntoIterator<Item = f32>) {
        let Ok(mut far) = self.0.lock() else { return };
        far.extend(samples);
        let extra = far.len().saturating_sub(MAX_FAR);
        far.drain(..extra);
    }

    /// Tira um quadro de 10 ms, se houver.
    pub(crate) fn pop(&self, into: &mut [f32; STEP]) -> bool {
        let Ok(mut far) = self.0.lock() else { return false };
        if far.len() < STEP {
            return false;
        }
        for (slot, sample) in into.iter_mut().zip(far.drain(..STEP)) {
            *slot = sample;
        }
        true
    }
}

/// A limpeza do microfone: recebe a voz em 48 kHz, devolve limpa, com 10 ms de atraso no máximo.
pub struct Cleaner {
    apm: sonora::AudioProcessing,
    denoise: Box<DenoiseState<'static>>,
    noise: Noise,
    /// De onde vem o modo de ruído: o do app ([`set_noise`]) ou, nos testes, um fixo.
    source: fn() -> Noise,
    /// O que ainda não fechou 10 ms.
    pending: Vec<f32>,
    input: [f32; STEP],
    output: [f32; STEP],
    far: [f32; STEP],
    scratch: [f32; STEP],
}

impl Default for Cleaner {
    fn default() -> Self {
        Self::following(Noise::load)
    }
}

impl Cleaner {
    fn following(source: fn() -> Noise) -> Self {
        let noise = source();
        let stream = sonora::StreamConfig::new(48_000, 1);
        let apm = sonora::AudioProcessing::builder()
            .config(config(noise))
            .capture_config(stream)
            .render_config(stream)
            .build();
        Self {
            apm,
            denoise: DenoiseState::new(),
            noise,
            source,
            pending: Vec::with_capacity(STEP * 2),
            input: [0.0; STEP],
            output: [0.0; STEP],
            far: [0.0; STEP],
            scratch: [0.0; STEP],
        }
    }

    /// Limpa `samples` e põe o resultado em `out`, a cada 10 ms fechados.
    pub fn push(&mut self, samples: &[f32], far: &FarEnd, out: &mut Vec<f32>) {
        self.pending.extend_from_slice(samples);
        let mut start = 0;
        while self.pending.len() - start >= STEP {
            self.input.copy_from_slice(&self.pending[start..start + STEP]);
            start += STEP;
            self.step(far);
            out.extend_from_slice(&self.output);
        }
        self.pending.drain(..start);
    }

    fn step(&mut self, far: &FarEnd) {
        let begin = Instant::now();
        let noise = (self.source)();
        if noise != self.noise {
            self.noise = noise;
            self.apm.apply_config(config(noise));
        }
        // Toda a referência que chegou entra antes do quadro: o AEC3 acha o atraso sozinho.
        while far.pop(&mut self.far) {
            let _ = self.apm.process_render_f32(&[&self.far], &mut [&mut self.scratch]);
        }
        if self.apm.process_capture_f32(&[&self.input], &mut [&mut self.output]).is_err() {
            self.output.copy_from_slice(&self.input);
        }
        if noise == Noise::Advanced {
            // O RNNoise trabalha na escala do i16, em f32.
            for (slot, sample) in self.scratch.iter_mut().zip(&self.output) {
                *slot = sample * 32_768.0;
            }
            self.denoise.process_frame(&mut self.output, &self.scratch);
            for sample in &mut self.output {
                *sample /= 32_768.0;
            }
        }
        if begin.elapsed() > SLOW {
            SLOW_FRAMES.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Filtro passa-alta e AEC3 sempre; a supressão clássica só no Padrão. Processa a 48 kHz para
/// não cortar acima de 16 kHz (o padrão do `sonora` é 32 kHz).
fn config(noise: Noise) -> sonora::Config {
    sonora::Config {
        pipeline: Pipeline {
            maximum_internal_processing_rate: MaxProcessingRate::Rate48kHz,
            ..Pipeline::default()
        },
        high_pass_filter: Some(HighPassFilter::default()),
        echo_canceller: Some(EchoCanceller::default()),
        noise_suppression: (noise == Noise::Standard).then(NoiseSuppression::default),
        ..sonora::Config::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ruído branco determinístico, de -0,5 a 0,5.
    fn noise(n: usize, mut seed: u32) -> Vec<f32> {
        (0..n)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                #[allow(clippy::cast_precision_loss)]
                let r = (seed >> 8) as f32 / (1 << 24) as f32;
                r - 0.5
            })
            .collect()
    }

    /// Algo com o espectro largo e as sílabas de uma fala: ruído com envelope de 4 Hz, passado
    /// por um passa-baixa leve.
    fn speech(seconds: f32, seed: u32) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (48_000.0 * seconds) as usize;
        let mut low = 0.0;
        noise(n, seed)
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / 48_000.0;
                low = 0.7 * low + 0.3 * r;
                0.8 * (t * 4.0 * std::f32::consts::PI).sin().abs() * low
            })
            .collect()
    }

    fn energy_db(samples: &[f32]) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let mean = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
        10.0 * (mean + 1e-12).log10()
    }

    /// O microfone ouve só o eco do outro lado (atrasado 30 ms, 6 dB mais baixo): depois de o
    /// AEC3 aprender, sobra bem menos.
    #[test]
    fn the_echo_goes_away() {
        let far_end = FarEnd::default();
        let mut cleaner = Cleaner::following(|| Noise::Off);
        let other = speech(6.0, 7);
        let delay = 48 * 30;
        let mut out = Vec::new();
        for (k, chunk) in other.chunks(STEP).enumerate() {
            far_end.push(chunk.iter().copied());
            let mic: Vec<f32> = (k * STEP..k * STEP + chunk.len())
                .map(|i| i.checked_sub(delay).map_or(0.0, |j| other[j] * 0.5))
                .collect();
            cleaner.push(&mic, &far_end, &mut out);
        }
        let echo: Vec<f32> = other.iter().map(|s| s * 0.5).collect();
        let tail = 48_000 * 2;
        let before = energy_db(&echo[echo.len() - tail..]);
        let after = energy_db(&out[out.len() - tail..]);
        assert!(before - after > 15.0, "o eco caiu só {:.1} dB", before - after);
    }

    /// Sem ninguém do outro lado, a minha voz passa quase inteira (e com os agudos).
    #[test]
    fn my_voice_stays() {
        let far_end = FarEnd::default();
        let mut cleaner = Cleaner::following(|| Noise::Off);
        let mine = speech(3.0, 11);
        let mut out = Vec::new();
        for chunk in mine.chunks(STEP) {
            far_end.push(std::iter::repeat_n(0.0, chunk.len()));
            cleaner.push(chunk, &far_end, &mut out);
        }
        let tail = 48_000;
        let lost = energy_db(&mine[mine.len() - tail..]) - energy_db(&out[out.len() - tail..]);
        assert!(lost.abs() < 3.0, "a voz mudou {lost:.1} dB");
    }

    /// Um ventilador (ruído grave e constante) sem ninguém falando: quanto cai, em dB.
    fn fan_drop(noise_mode: fn() -> Noise) -> f32 {
        let far_end = FarEnd::default();
        let mut cleaner = Cleaner::following(noise_mode);
        let mut low = 0.0;
        let fan: Vec<f32> = noise(48_000 * 3, 1)
            .into_iter()
            .map(|r| {
                low = 0.9 * low + 0.1 * r;
                low * 0.1
            })
            .collect();
        let mut out = Vec::new();
        for chunk in fan.chunks(STEP) {
            cleaner.push(chunk, &far_end, &mut out);
        }
        let tail = 48_000;
        energy_db(&fan[fan.len() - tail..]) - energy_db(&out[out.len() - tail..])
    }

    #[test]
    fn the_noise_modes_remove_a_fan() {
        let off = fan_drop(|| Noise::Off);
        let standard = fan_drop(|| Noise::Standard);
        let advanced = fan_drop(|| Noise::Advanced);
        assert!(off < 3.0, "desligado, caiu {off:.1} dB");
        assert!(standard > 6.0, "padrão, caiu só {standard:.1} dB");
        assert!(advanced > 20.0, "avançado, caiu só {advanced:.1} dB");
    }

    #[test]
    fn the_far_end_keeps_only_half_a_second() {
        let far_end = FarEnd::default();
        far_end.push(std::iter::repeat_n(1.0, MAX_FAR * 2));
        let mut frame = [0.0; STEP];
        let mut frames = 0;
        while far_end.pop(&mut frame) {
            frames += 1;
        }
        assert_eq!(frames, MAX_FAR / STEP);
    }
}
