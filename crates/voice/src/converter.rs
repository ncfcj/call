//! A troca de taxa entre o dispositivo e os 48 kHz da voz.

use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler as _};

/// Troca de taxa em fluxo, mono, pelo `rubato` (FFT: a mesma qualidade do sinc, mais barata).
/// Na mesma taxa, passa direto, sem tocar nas amostras. A linear de antes perdia os agudos:
/// medido em 16/12, 15 dB de relação sinal-ruído de 44,1 para 48 kHz; o FFT dá 51 dB.
pub struct Converter {
    fft: Option<Fft<f32>>,
    channels: usize,
    input: Vec<f32>,
}

impl Converter {
    pub fn new(from: u32, to: u32) -> Result<Self, String> {
        Self::with_channels(from, to, 1)
    }

    /// Com `channels` canais intercalados (a saída é estéreo, pelo som da tela).
    pub fn with_channels(from: u32, to: u32, channels: usize) -> Result<Self, String> {
        let fft = if from == to {
            None
        } else {
            let (from, to) = (from as usize, to as usize);
            Some(Fft::new(from, to, 480, channels, FixedSync::Input).map_err(|e| e.to_string())?)
        };
        Ok(Self { fft, channels, input: Vec::new() })
    }

    /// Empurra as amostras de `input` e põe em `out` as que já saíram.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let Some(fft) = &mut self.fft else {
            out.extend_from_slice(input);
            return;
        };
        self.input.extend_from_slice(input);
        let channels = self.channels;
        loop {
            let n = fft.input_frames_next();
            if self.input.len() < n * channels {
                break;
            }
            let Ok(chunk) = InterleavedSlice::new(&self.input[..n * channels], channels, n) else {
                break;
            };
            match fft.process(&chunk, None) {
                Ok(done) => out.extend(done.take_data()),
                Err(err) => log::warn!("voz nova: troca de taxa ({err})"),
            }
            self.input.drain(..n * channels);
        }
    }
}

#[cfg(test)]
mod tests {
    use call_core::level_db;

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
    fn a_block_goes_through_as_soon_as_it_is_whole() {
        let mut down = Converter::with_channels(48_000, 24_000, 2).unwrap();
        let mut push = |samples| {
            let mut out = Vec::new();
            down.push(&vec![0.1; samples], &mut out);
            out.len()
        };
        assert_eq!(push(958), 0);
        assert_eq!(push(2), 480);
        assert_eq!(push(960 * 4), 480 * 4, "vários de uma vez, cada um só uma vez");
        assert_eq!(push(958), 0);
    }

    #[test]
    fn the_stereo_converter_keeps_the_sides_apart() {
        let mut down = Converter::with_channels(48_000, 44_100, 2).unwrap();
        let input: Vec<f32> = (0..48_000).flat_map(|_| [0.5, 0.0]).collect();
        let mut out = Vec::new();
        for chunk in input.chunks(960) {
            down.push(chunk, &mut out);
        }
        let right: f32 = out.iter().skip(1).step_by(2).map(|s| s.abs()).sum();
        let left: f32 = out.iter().step_by(2).skip(1000).take(1000).sum::<f32>() / 1000.0;
        assert!((left - 0.5).abs() < 0.01, "esquerda {left}");
        assert!(right < 1.0, "vazou para a direita: {right}");
    }
}
