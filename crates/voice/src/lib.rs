//! A voz do Call, igual no PC e no celular: o que acontece entre o dispositivo de som e o Nexus.
//!
//! O microfone passa pelo cancelamento de eco e de ruído ([`Cleaner`]), com a mistura tocada como
//! referência do eco, e pela porta do limiar e do mute ([`Capture`]).
//!
//! A voz vai em Opus CELT em banda cheia (até 20 kHz) a 128 kbps, e cada pacote leva também uma
//! cópia do quadro anterior (CELT a 64 kbps): um pacote perdido sai do seguinte ([`Encoder`]). No
//! total, ~192 kbps por pessoa falando. Quem recebe também toca o formato das versões anteriores (o
//! híbrido com a cópia em SILK, de ~47 kbps, e o Opus puro).
//!
//! Na chegada, cada pessoa tem a sua fila, que espera de 40 a 160 ms antes de tocar, conforme a rede
//! dela; a saída soma as filas, com o volume de cada um ([`Mixer`]), e converte para a taxa do
//! dispositivo ([`Playback`]). A música da sala entra na mesma soma, com o Opus dela ([`TrackDecoder`]).

mod cleaner;
mod codec;
mod converter;
mod device;
mod listener;
mod mixer;
mod track;

pub use cleaner::{Cleaner, FarEnd, Noise, set_noise, slow_frames};
pub use codec::{Encoder, Incoming};
pub use converter::Converter;
pub use device::{
    Capture, Playback, Sound, encode, mic_level_db, reset_mic_level, set_threshold_db,
};
pub use listener::{Listener, SPEAKING_TICK};
pub use mixer::{Board, Mixer, Music};
pub use track::{TRACK_FRAME, TrackDecoder, TrackEncoder};

/// A taxa da voz e da mistura.
pub const RATE: u32 = 48_000;
/// 20 ms a 48 kHz: o pacote do Opus.
pub const FRAME: usize = 960;
/// Acima disso, a pessoa está falando (o anel verde).
const SPEAKING_DB: f32 = -45.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// Um tom em quadros de 20 ms.
    pub fn tone(hz: f32) -> Vec<Vec<f32>> {
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..FRAME * 25)
            .map(|i| 0.3 * (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin())
            .collect();
        tone.chunks(FRAME).map(<[f32]>::to_vec).collect()
    }
}
