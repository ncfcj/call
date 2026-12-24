//! O Opus da voz: o quadro, a cópia do anterior que vai junto e o que fazer com o que se perdeu.

use crate::FRAME;

/// O começo do pacote com redundância: `RED_MAGIC`, o tamanho da cópia do quadro anterior (u16
/// LE), a cópia e o quadro atual. O nosso Opus é mono, e um pacote Opus mono nunca começa com
/// 0xFF (o bit de estéreo do primeiro byte é o 0x04), então não há como confundir.
const RED_MAGIC: [u8; 2] = [0xFF, 0x52];
/// A taxa do quadro principal: Opus CELT em banda cheia (até 20 kHz), 320 bytes a cada 20 ms.
const MAIN_BITRATE: u32 = 128_000;
/// A taxa da cópia do quadro anterior: CELT em banda cheia, 160 bytes.
const BACKUP_BITRATE: u32 = 64_000;
/// O pacote inteiro nunca passa disso: 484 bytes a cada 20 ms, ~194 kbps.
///
/// Medido em 16/12 com fala (a do PESQ, 9 s) e PESQ-WB (de 1 a 4,64), perda aleatória:
///
/// | combinação                   | kbps | sem perda | 5%   | 10%  | 20%  |
/// |------------------------------|------|-----------|------|------|------|
/// | 32 híbrido + 16 SILK (antes) | 48   | 4,07      | 3,89 | 3,51 | 3,21 |
/// | 128 CELT, sem cópia          | 128  | 4,58      | 2,70 | 2,17 | 1,47 |
/// | 128 CELT + 64 híbrido        | 193  | 4,58      | 2,74 | 2,22 | 1,52 |
/// | **128 CELT + 64 CELT**       | 192  | 4,58      | 4,21 | 3,78 | 3,28 |
/// | 144 CELT + 48 CELT           | 192  | 4,57      | 4,20 | 3,74 | 3,20 |
/// | 96 CELT + 96 CELT            | 192  | 4,53      | 4,15 | 3,77 | 3,28 |
///
/// A cópia em SILK ou híbrido não serve depois de um CELT: o decodificador troca de modo no meio
/// e o quadro recuperado sai ruim. O PESQ-WB só olha até 8 kHz; acima disso, só o CELT em banda
/// cheia guarda os agudos.
///
/// Refeito em 24/12 com o ViSQOL (de 1 a 5, banda cheia), que tomou o lugar do PESQ, em duas falas e
/// duas músicas, até 20% de perda: 128 + 64 continua a melhor, empatada com 144 + 48. Sem a cópia, a
/// fala cai de 4,50 para 4,30 com 5% de perda, e de 4,25 para 3,50 com 20%.
const MAX_PACKET: usize = 4 + bytes(MAIN_BITRATE) + bytes(BACKUP_BITRATE);
/// Até quantos quadros perdidos seguidos inventar (a ocultação do Opus); mais que isso, silêncio.
const MAX_CONCEAL: u64 = 5;

/// O Opus de quem fala: o quadro em CELT de banda cheia e, junto, a cópia mais leve do anterior.
pub struct Encoder {
    main: ruopus::OpusEncoder,
    backup: ruopus::OpusEncoder,
    /// A cópia do quadro anterior, que vai no próximo pacote.
    previous: Vec<u8>,
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Encoder {
    pub fn new() -> Self {
        Self { main: main_opus(), backup: backup_opus(), previous: Vec::new() }
    }

    /// O pacote do quadro, ou `None` se o Opus falhou nele (o quadro fica de fora).
    pub fn encode(&mut self, frame: &[f32]) -> Option<Vec<u8>> {
        // O `ruopus` documenta um pânico se o pacote não couber no orçamento; não aconteceu com
        // nenhum sinal medido (ruído cheio, estouro, silêncio), mas, se acontecer, perde-se um
        // quadro e não a chamada.
        let (main, backup) = (&mut self.main, &mut self.backup);
        let coded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Ok::<_, ruopus::EncodeError>((
                main.encode(frame, bytes(MAIN_BITRATE))?,
                backup.encode(frame, bytes(BACKUP_BITRATE))?,
            ))
        }));
        let (current, copy) = match coded {
            Ok(Ok(coded)) => coded,
            Ok(Err(err)) => {
                log::warn!("voz nova: o Opus recusou um quadro ({err:?})");
                return None;
            }
            Err(_) => {
                log::warn!("voz nova: o Opus falhou num quadro; recomeçando o codificador");
                *self = Self::new();
                return None;
            }
        };
        let previous = std::mem::replace(&mut self.previous, copy);
        let mut packet = Vec::with_capacity(MAX_PACKET);
        packet.extend_from_slice(&RED_MAGIC);
        packet.extend_from_slice(&u16::try_from(previous.len()).unwrap_or(0).to_le_bytes());
        packet.extend_from_slice(&previous);
        packet.extend_from_slice(&current);
        Some(packet)
    }
}

/// O orçamento de um quadro de 20 ms à taxa `bitrate`.
const fn bytes(bitrate: u32) -> usize {
    (bitrate / 400) as usize
}

fn main_opus() -> ruopus::OpusEncoder {
    celt(MAIN_BITRATE)
}

fn backup_opus() -> ruopus::OpusEncoder {
    celt(BACKUP_BITRATE)
}

fn celt(bitrate: u32) -> ruopus::OpusEncoder {
    let mut opus = ruopus::OpusEncoder::new(1);
    opus.set_application(ruopus::Application::Audio);
    opus.set_bitrate(Some(bitrate));
    opus.set_bandwidth(ruopus::Bandwidth::FullBand);
    opus
}

/// Separa um pacote com redundância em (anterior, atual); `None` se não for um.
pub fn split_red(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let body = data.strip_prefix(&RED_MAGIC)?;
    let (len, rest) = body.split_first_chunk::<2>()?;
    let len = usize::from(u16::from_le_bytes(*len));
    (len < rest.len()).then(|| rest.split_at(len))
}

/// O áudio que chega de uma pessoa (a voz, mono, ou o som da tela, estéreo): o decodificador e
/// onde o relógio dela parou.
pub struct Incoming {
    channels: usize,
    decoder: Option<ruopus::OpusDecoder>,
    /// O relógio (48 kHz) do último quadro tocado.
    last: Option<u64>,
    /// Desde o último resumo no log: os quadros que deviam tocar, os que não chegaram e, destes, os
    /// que nem a cópia salvou.
    expected: u64,
    missed: u64,
    invented: u64,
}

/// De quantos em quantos quadros resumir as perdas no log: 30 s.
const LOSS_REPORT: u64 = 1500;

impl Default for Incoming {
    fn default() -> Self {
        Self::new(1)
    }
}

impl Incoming {
    pub fn new(channels: usize) -> Self {
        Self { channels, decoder: None, last: None, expected: 0, missed: 0, invented: 0 }
    }

    /// As amostras a tocar por este pacote: os quadros que faltavam (do pacote anterior que veio
    /// junto, ou inventados pelo Opus) e o dele. Vazio se o pacote atrasou ou não presta.
    pub fn receive(&mut self, tempo: u64, data: &[u8]) -> Vec<f32> {
        let (previous, current) = split_red(data).unwrap_or((&[], data));
        let frame = FRAME as u64;
        let missing = match self.last {
            Some(last) if tempo <= last => return Vec::new(),
            Some(last) => (tempo - last) / frame - 1,
            None => 0,
        };
        let channels = self.channels;
        let decoder = self.decoder.get_or_insert_with(|| ruopus::OpusDecoder::new(channels));
        self.expected += missing + 1;
        self.missed += missing;
        let mut saved = 0;
        let mut out = Vec::new();
        if (1..=MAX_CONCEAL).contains(&missing) {
            for _ in 1..missing {
                out.extend(decoder.decode_lost(FRAME));
            }
            if previous.is_empty() {
                out.extend(decoder.decode_lost(FRAME));
            } else {
                match decoder.decode_packet(previous) {
                    Ok(samples) => {
                        saved = 1;
                        out.extend(samples);
                    }
                    Err(_) => out.extend(decoder.decode_lost(FRAME)),
                }
            }
        }
        self.invented += missing - saved;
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

    /// A cada 30 s de som com perda, o resumo dela para o log.
    pub fn losses(&mut self) -> Option<String> {
        if self.expected < LOSS_REPORT {
            return None;
        }
        let (expected, missed, invented) = (self.expected, self.missed, self.invented);
        (self.expected, self.missed, self.invented) = (0, 0, 0);
        (missed != 0).then(|| {
            format!(
                "de {expected} quadros, {missed} não chegaram, {invented} deles sem recuperação"
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use call_core::level_db;

    use super::*;
    use crate::tests::tone;

    #[test]
    fn the_packet_never_looks_like_plain_opus() {
        // O nosso Opus é mono: o primeiro byte nunca tem o bit de estéreo, e nunca é 0xFF.
        let mut encoder = Encoder::new();
        let packet = encoder.encode(&[0.1; FRAME]).unwrap();
        let (previous, current) = split_red(&packet).unwrap();
        assert!(previous.is_empty(), "o primeiro não tem anterior");
        assert_eq!(current[0] & 0x04, 0);
        assert!(split_red(current).is_none());
        assert_eq!(MAX_PACKET, 4 + 320 + 160);
        // Uma cópia que ocupa tudo não deixa quadro para tocar.
        let cut = |len| [&RED_MAGIC[..], &[len, 0, 7, 7, 7]].concat();
        assert_eq!(split_red(&cut(2)), Some((&[7, 7][..], &[7][..])));
        assert_eq!(split_red(&cut(3)), None);
    }

    /// Codifica `frames`, entrega só os pacotes que `arrives` deixa e devolve o que tocou.
    fn through(frames: &[Vec<f32>], arrives: impl Fn(usize) -> bool) -> Vec<f32> {
        let mut encoder = Encoder::new();
        let mut incoming = Incoming::default();
        let mut out = Vec::new();
        for (i, frame) in frames.iter().enumerate() {
            let packet = encoder.encode(frame).unwrap();
            assert!(packet.len() <= MAX_PACKET, "{} bytes: mais de ~194 kbps", packet.len());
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
        let level = |out: &[f32]| level_db(&out[FRAME * 10..FRAME * 11]);
        let lost_one = through(&frames, |i| i != 10);
        assert_eq!(lost_one.len(), whole.len());
        let (got, want) = (level(&lost_one), level(&whole));
        assert!((got - want).abs() < 1.0, "o 10 veio dentro do 11: {got} dB, {want} dB");
        // Dois seguidos: o primeiro o Opus inventa, o segundo vem no seguinte; o tempo não anda.
        let lost_two = through(&frames, |i| i != 10 && i != 11);
        assert_eq!(lost_two.len(), whole.len());
        let (got, want) = (level_db(&lost_two[FRAME * 10..]), level_db(&whole[FRAME * 10..]));
        assert!((got - want).abs() < 1.0, "{got} dB, {want} dB");
    }

    #[test]
    fn the_log_tells_what_was_lost() {
        let mut encoder = Encoder::new();
        let mut incoming = Incoming::default();
        let mut report = None;
        // Do segundo em diante, cada pacote leva a cópia do anterior: serve o mesmo para todos.
        encoder.encode(&[0.0; FRAME]);
        let packet = encoder.encode(&[0.0; FRAME]).unwrap();
        for i in 0..1500 {
            // Um sozinho, que a cópia salva, e dois seguidos, que perdem o primeiro.
            if !matches!(i, 10 | 20 | 21) {
                incoming.receive((i * FRAME) as u64, &packet);
                report = report.or_else(|| incoming.losses());
            }
        }
        let report = report.unwrap();
        assert_eq!(report, "de 1500 quadros, 3 não chegaram, 1 deles sem recuperação");
        assert_eq!(incoming.losses(), None, "recomeça a conta");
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
        let plain = main_opus().encode_hybrid(&[0.1; FRAME], bytes(MAIN_BITRATE)).unwrap();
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
    fn the_screen_sound_survives_the_round_trip_in_stereo() {
        // Um tom só na esquerda chega só na esquerda.
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let pcm: Vec<i16> = (0..FRAME * 10)
            .flat_map(|i| {
                let s = (0.3
                    * (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin()
                    * 32_767.0) as i16;
                [s, 0]
            })
            .collect();
        let mut encoder = ruopus::OpusEncoder::new(2);
        encoder.set_application(ruopus::Application::Audio);
        encoder.set_bitrate(Some(128_000));
        encoder.set_bandwidth(ruopus::Bandwidth::FullBand);
        let mut incoming = Incoming::new(2);
        let mut out = Vec::new();
        for (n, chunk) in pcm.chunks(FRAME * 2).enumerate() {
            let frame: Vec<f32> = chunk.iter().map(|s| f32::from(*s) / 32_768.0).collect();
            let packet = encoder.encode(&frame, 320).unwrap();
            assert!(packet.len() <= 320);
            out.extend(incoming.receive(n as u64 * FRAME as u64, &packet));
        }
        assert_eq!(out.len(), pcm.len());
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        let right: Vec<f32> = out.iter().skip(1).step_by(2).copied().collect();
        let (l, r) = (level_db(&left[FRAME * 2..]), level_db(&right[FRAME * 2..]));
        assert!(l > -15.0 && r < l - 30.0, "esquerda {l} dB, direita {r} dB");
    }
}
