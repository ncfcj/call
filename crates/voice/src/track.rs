//! O Opus das músicas da sala: o formato único que o servidor guarda (`proto::music`). A taxa é
//! constante, e por isso todo pacote tem o mesmo tamanho.

use proto::music::{PACKET_BYTES, PACKET_TOC};

/// Amostras de um pacote: 20 ms, estéreo intercalado.
pub const TRACK_FRAME: usize = crate::FRAME * 2;
const BITRATE: u32 = 128_000;

/// Codifica uma música, em estéreo intercalado a 48 kHz.
pub struct TrackEncoder {
    opus: ruopus::OpusEncoder,
    pending: Vec<f32>,
    packets: Vec<u8>,
}

impl Default for TrackEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackEncoder {
    pub fn new() -> Self {
        let mut opus = ruopus::OpusEncoder::new(2);
        opus.set_application(ruopus::Application::Audio);
        opus.set_bitrate(Some(BITRATE));
        opus.set_bandwidth(ruopus::Bandwidth::FullBand);
        opus.set_vbr(false);
        Self { opus, pending: Vec::new(), packets: Vec::new() }
    }

    /// Junta `samples` ao fim. Um erro perde a música inteira: não há como seguir sem o pacote.
    pub fn push(&mut self, samples: &[f32]) -> Result<(), String> {
        self.pending.extend_from_slice(samples);
        let whole = self.pending.len() / TRACK_FRAME * TRACK_FRAME;
        for frame in self.pending[..whole].chunks(TRACK_FRAME) {
            // O `ruopus` documenta um pânico se o pacote não couber no orçamento. Com a taxa
            // constante não aconteceu com nenhum sinal medido (ruído cheio, estouro, silêncio).
            let opus = &mut self.opus;
            let coded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                opus.encode(frame, PACKET_BYTES)
            }));
            match coded {
                Ok(Ok(packet)) if fits_the_track(&packet) => self.packets.extend(packet),
                _ => return Err("o Opus não codificou um trecho da música".to_owned()),
            }
        }
        self.pending.drain(..whole);
        Ok(())
    }

    /// A faixa pronta, com o último pacote completado com silêncio.
    pub fn finish(mut self) -> Result<Vec<u8>, String> {
        let missing = self.pending.len().next_multiple_of(TRACK_FRAME) - self.pending.len();
        self.push(&vec![0.0; missing])?;
        Ok(self.packets)
    }
}

/// Se o servidor aceita este pacote. Conferido aqui, o erro aparece antes de enviar a música.
fn fits_the_track(packet: &[u8]) -> bool {
    packet.len() == PACKET_BYTES && packet[0] == PACKET_TOC
}

/// Decodifica os pacotes de uma música, na ordem.
pub struct TrackDecoder(ruopus::OpusDecoder);

impl Default for TrackDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackDecoder {
    pub fn new() -> Self {
        Self(ruopus::OpusDecoder::new(2))
    }

    /// O som de um pacote, com [`TRACK_FRAME`] amostras. Um pacote estragado vira silêncio.
    pub fn decode(&mut self, packet: &[u8]) -> Vec<f32> {
        let mut samples = self.0.decode_packet(packet).unwrap_or_default();
        samples.resize(TRACK_FRAME, 0.0);
        samples
    }
}

#[cfg(test)]
mod tests {
    use proto::music::check_track;

    use super::*;
    use crate::RATE;

    #[test]
    fn a_track_is_what_the_server_takes_and_sounds_the_same() {
        // 1,01 s: 440 Hz na esquerda e 660 na direita, em pedaços que não casam com o pacote.
        #[allow(clippy::cast_precision_loss)]
        let wave =
            |i: usize, hz: f32| 0.3 * (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin();
        let sound: Vec<f32> = (0..48_480).flat_map(|i| [wave(i, 440.0), wave(i, 660.0)]).collect();
        let mut encoder = TrackEncoder::new();
        for chunk in sound.chunks(1001) {
            encoder.push(chunk).unwrap();
        }
        let track = encoder.finish().unwrap();
        assert_eq!(check_track(&track), Ok(51), "50 pacotes e meio");

        let mut decoder = TrackDecoder::new();
        let heard: Vec<f32> =
            track.chunks(PACKET_BYTES).flat_map(|packet| decoder.decode(packet)).collect();
        // Cada lado com o seu tom: conta as subidas pelo zero em meio segundo.
        let crossings = |side: usize| {
            let samples: Vec<f32> = heard.iter().skip(side).step_by(2).copied().collect();
            samples[12_000..36_000].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
        };
        assert!((219..=221).contains(&crossings(0)), "{}", crossings(0));
        assert!((329..=331).contains(&crossings(1)), "{}", crossings(1));
    }

    #[test]
    fn a_loud_noise_still_fits_the_packets() {
        let mut seed = 7_u32;
        let noise: Vec<f32> = (0..RATE * 2)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if seed >> 31 == 0 { 1.0 } else { -1.0 }
            })
            .collect();
        let mut encoder = TrackEncoder::new();
        encoder.push(&noise).unwrap();
        assert_eq!(check_track(&encoder.finish().unwrap()), Ok(50));
    }

    #[test]
    fn only_whole_packets_of_our_kind_fit_the_track() {
        let mut packet = vec![0; PACKET_BYTES];
        assert!(!fits_the_track(&packet), "outro tipo de Opus");
        packet[0] = PACKET_TOC;
        assert!(fits_the_track(&packet));
        assert!(!fits_the_track(&packet[1..]) && !fits_the_track(&packet[..PACKET_BYTES - 1]));
    }

    #[test]
    fn a_packet_the_server_would_refuse_stops_the_track() {
        let mut encoder = TrackEncoder::new();
        encoder.opus.set_bandwidth(ruopus::Bandwidth::WideBand);
        assert!(encoder.push(&[0.0; TRACK_FRAME]).is_err());
    }

    #[test]
    fn a_broken_packet_is_silence_of_the_same_length() {
        assert_eq!(TrackDecoder::new().decode(&[]), vec![0.0; TRACK_FRAME]);
    }
}
