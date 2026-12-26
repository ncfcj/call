//! Ler um arquivo de áudio do computador, aos poucos: o toque da chamada, os sons curtos e as músicas
//! da sala.

use std::{fs::File, path::Path};

use symphonia::core::{
    audio::SampleBuffer,
    codecs::{CODEC_TYPE_OPUS, Decoder, DecoderOptions},
    errors::Error as DecodeError,
    formats::{FormatOptions, FormatReader, Packet},
    io::MediaSourceStream,
    meta::{MetadataOptions, MetadataRevision, StandardTagKey},
    probe::Hint,
};

/// Os formatos aceitos (e os que a janela de escolher arquivo mostra). O conteúdo é conferido de
/// novo ao decodificar: a extensão sozinha não basta.
pub const EXTENSIONS: [&str; 5] = ["mp3", "wav", "ogg", "opus", "flac"];
/// As taxas e os canais que fazem sentido. Um cabeçalho fora disso é arquivo estragado (ou feito
/// para estourar a memória ao calcular o limite).
const RATES: std::ops::RangeInclusive<u32> = 8_000..=192_000;
const MAX_CHANNELS: usize = 8;
/// O Opus sempre decodifica em 48 kHz.
const OPUS_RATE: u32 = 48_000;

/// Quem decodifica os pacotes: o symphonia, ou o `ruopus` no Opus (o symphonia só separa os
/// pacotes do Ogg).
enum Codec {
    Symphonia(Box<dyn Decoder>),
    Opus { decoder: Box<ruopus::OpusDecoder>, channels: usize },
}

impl Codec {
    /// As amostras do pacote, intercaladas, e quantos canais; `None` num pedaço estragado, que é
    /// pulado como faz um player.
    fn decode(&mut self, packet: &Packet) -> Result<Option<(Vec<f32>, usize)>, String> {
        match self {
            Self::Symphonia(decoder) => {
                let decoded = match decoder.decode(packet) {
                    Ok(decoded) => decoded,
                    Err(DecodeError::DecodeError(_)) => return Ok(None),
                    Err(e) => return Err(format!("o áudio não decodificou ({e})")),
                };
                let spec = *decoded.spec();
                let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                buf.copy_interleaved_ref(decoded);
                Ok(Some((buf.samples().to_vec(), spec.channels.count())))
            }
            Self::Opus { decoder, channels } => {
                Ok(decoder.decode_packet(&packet.data).ok().map(|pcm| (pcm, *channels)))
            }
        }
    }
}

/// Um arquivo aberto, lido um pacote por vez.
pub struct Reader {
    format: Box<dyn FormatReader>,
    codec: Codec,
    track_id: u32,
    pub rate: u32,
    /// O título e o artista escritos no arquivo, se houver.
    pub title: Option<String>,
    pub artist: Option<String>,
}

impl Reader {
    /// Abre `path`. Recusa o que não for um dos [`EXTENSIONS`], passar de `max_bytes`, tiver um
    /// cabeçalho absurdo ou não tiver áudio.
    pub fn open(path: &Path, max_bytes: u64) -> Result<Self, String> {
        let ext = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase);
        if !ext.as_deref().is_some_and(|e| EXTENSIONS.contains(&e)) {
            return Err(format!("só {} são aceitos", EXTENSIONS.join(", ")));
        }
        let file = File::open(path).map_err(|e| format!("não abriu o arquivo ({e})"))?;
        let size = file.metadata().map_err(|e| format!("não leu o arquivo ({e})"))?.len();
        if size > max_bytes {
            return Err(format!("o arquivo passa de {} MB", max_bytes / 1024 / 1024));
        }
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let mut probed = symphonia::default::get_probe()
            .format(&hint, stream, &FormatOptions::default(), &MetadataOptions::default())
            .map_err(|_| "o formato do arquivo não é de áudio conhecido".to_owned())?;
        // As etiquetas podem vir antes do áudio (o ID3 do mp3) ou dentro do formato (flac, ogg).
        let before = probed.metadata.get().and_then(|m| m.current().map(names));
        let mut format = probed.format;
        let (title, artist) = before
            .filter(|(title, _)| title.is_some())
            .or_else(|| format.metadata().current().map(names))
            .unwrap_or_default();
        let track = format.default_track().ok_or("o arquivo não tem áudio")?;
        let (track_id, params) = (track.id, track.codec_params.clone());
        let channels = params.channels.map_or(1, |c| c.count());
        if channels == 0 || channels > MAX_CHANNELS {
            return Err("o arquivo diz ter um número de canais estranho".to_owned());
        }
        let (codec, rate) = if params.codec == CODEC_TYPE_OPUS {
            if channels > 2 {
                return Err("Opus com mais de dois canais não é aceito".to_owned());
            }
            let decoder = Box::new(ruopus::OpusDecoder::new(channels));
            (Codec::Opus { decoder, channels }, OPUS_RATE)
        } else {
            let rate = params.sample_rate.ok_or("o arquivo não diz a taxa do áudio")?;
            let decoder = symphonia::default::get_codecs()
                .make(&params, &DecoderOptions::default())
                .map_err(|_| "o codec do arquivo não é suportado".to_owned())?;
            (Codec::Symphonia(decoder), rate)
        };
        if !RATES.contains(&rate) {
            return Err(format!("a taxa do áudio ({rate} Hz) não é aceita"));
        }
        Ok(Self { format, codec, track_id, rate, title, artist })
    }

    /// As próximas amostras, intercaladas, e quantos canais elas têm (nunca zero); `None` no fim.
    pub fn next(&mut self) -> Result<Option<(Vec<f32>, usize)>, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(DecodeError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(None);
                }
                Err(e) => return Err(format!("o arquivo está corrompido ({e})")),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            if let Some((samples, channels)) = self.codec.decode(&packet)? {
                return Ok(Some((samples, channels.max(1))));
            }
        }
    }
}

/// O título e o artista entre as etiquetas de um arquivo.
fn names(tags: &MetadataRevision) -> (Option<String>, Option<String>) {
    let find =
        |key| tags.tags().iter().find(|t| t.std_key == Some(key)).map(|t| t.value.to_string());
    (find(StandardTagKey::TrackTitle), find(StandardTagKey::Artist))
}
