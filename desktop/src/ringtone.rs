//! O toque da chamada privada recebida, em loop até atender, recusar ou a chamada desistir. O
//! padrão é gerado aqui (dois tons juntos, 1 s tocando e 2 s em silêncio); a pessoa pode trocar
//! por um áudio dela (mp3, wav, ogg, opus ou flac) de até [`MAX_SECS`]. Sai pela saída escolhida nas
//! Configurações pelo `cpal`, como o teste do microfone.

use std::{
    fs::File,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::{CODEC_TYPE_OPUS, Decoder, DecoderOptions},
    errors::Error as DecodeError,
    formats::{FormatOptions, Packet},
    io::MediaSourceStream,
    meta::MetadataOptions,
    probe::Hint,
};

/// O áudio mais longo aceito como toque. A chamada toca 30 s; o resto fica para o futuro (o
/// toque de quem liga, por exemplo).
pub const MAX_SECS: u32 = 60;
/// Os formatos aceitos (e os que a janela de escolher arquivo mostra). O conteúdo é conferido de
/// novo ao decodificar: a extensão sozinha não basta.
pub const EXTENSIONS: [&str; 5] = ["mp3", "wav", "ogg", "opus", "flac"];
/// O maior arquivo lido. Um minuto de WAV estéreo em 96 kHz e 24 bits cabe; mais que isso não é
/// um toque, e não vale ler para a memória.
pub const MAX_BYTES: u64 = 40 * 1024 * 1024;
/// As taxas e os canais que fazem sentido. Um cabeçalho fora disso é arquivo estragado (ou feito
/// para estourar a memória ao calcular o limite).
const RATES: std::ops::RangeInclusive<u32> = 8_000..=192_000;
const MAX_CHANNELS: usize = 8;
/// O Opus sempre decodifica em 48 kHz.
const OPUS_RATE: u32 = 48_000;

/// Os dois tons e o volume do padrão (baixo, para não assustar).
const TONES: [f32; 2] = [440.0, 480.0];
const VOLUME: f32 = 0.12;
/// 1 s tocando e 2 s em silêncio.
const ON_SECS: f32 = 1.0;
const CYCLE_SECS: f32 = 3.0;

/// Um toque escolhido pela pessoa, já decodificado: mono, na taxa do arquivo.
#[derive(Debug)]
pub struct Clip {
    pub samples: Vec<f32>,
    pub rate: u32,
}

/// O toque tocando. Ao soltar, para.
pub struct Ringer {
    stop: Option<mpsc::Sender<()>>,
}

impl Ringer {
    /// Abre a saída `output` (o id do Windows; `None` ou sumida, o padrão) numa thread própria e
    /// toca `clip` em loop, ou o toque padrão.
    pub fn start(output: Option<String>, clip: Option<Arc<Clip>>) -> Result<Self, String> {
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, started) = mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || match open(output.as_deref(), |rate| Source::new(clip, rate)) {
            Ok(stream) => {
                let _ = ready.send(Ok(()));
                let _ = stopped.recv();
                drop(stream);
            }
            Err(err) => {
                let _ = ready.send(Err(err));
            }
        });
        started.recv().map_err(|_| "o toque não abriu".to_owned())??;
        Ok(Self { stop: Some(stop) })
    }
}

/// Quantos sons curtos (entrada e saída da sala) tocam ao mesmo tempo, no máximo.
const MAX_SHORT: usize = 3;
static SHORT_PLAYING: AtomicUsize = AtomicUsize::new(0);

/// Toca `clip` uma vez, com o ganho `gain`, numa thread própria que fecha a saída no fim. Com
/// [`MAX_SHORT`] já tocando, o som é descartado.
pub fn play_once(output: Option<String>, clip: Arc<Clip>, gain: f32) {
    if SHORT_PLAYING.fetch_add(1, Ordering::SeqCst) >= MAX_SHORT {
        SHORT_PLAYING.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    #[allow(clippy::cast_precision_loss)] // poucos segundos
    let secs = clip.samples.len() as f32 / clip.rate.max(1) as f32;
    std::thread::spawn(move || {
        match open(output.as_deref(), |rate| Source::once(clip, rate, gain)) {
            // Um respiro depois do fim, para o buffer da saída esvaziar antes de fechar.
            Ok(_stream) => std::thread::sleep(Duration::from_secs_f32(secs + 0.2)),
            Err(err) => log::warn!("som curto: {err}"),
        }
        SHORT_PLAYING.fetch_sub(1, Ordering::SeqCst);
    });
}

impl Drop for Ringer {
    fn drop(&mut self) {
        self.stop.take();
    }
}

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

/// Decodifica o arquivo inteiro para mono. Recusa o que não for um dos [`EXTENSIONS`], passar de
/// [`MAX_BYTES`] ou de [`MAX_SECS`], tiver um cabeçalho absurdo ou não tiver áudio.
pub fn decode(path: &Path) -> Result<Clip, String> {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase);
    if !ext.as_deref().is_some_and(|e| EXTENSIONS.contains(&e)) {
        return Err(format!("só {} são aceitos", EXTENSIONS.join(", ")));
    }
    let file = File::open(path).map_err(|e| format!("não abriu o arquivo ({e})"))?;
    let size = file.metadata().map_err(|e| format!("não leu o arquivo ({e})"))?.len();
    if size > MAX_BYTES {
        return Err(format!("o arquivo passa de {} MB", MAX_BYTES / 1024 / 1024));
    }
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let probed = symphonia::default::get_probe()
        .format(&hint, stream, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|_| "o formato do arquivo não é de áudio conhecido".to_owned())?;
    let mut format = probed.format;
    let track = format.default_track().ok_or("o arquivo não tem áudio")?;
    let (track_id, params) = (track.id, track.codec_params.clone());
    let channels = params.channels.map_or(1, |c| c.count());
    if channels == 0 || channels > MAX_CHANNELS {
        return Err("o arquivo diz ter um número de canais estranho".to_owned());
    }
    let (mut codec, rate) = if params.codec == CODEC_TYPE_OPUS {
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
    let max = MAX_SECS as usize * rate as usize;
    let mut samples = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(DecodeError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("o arquivo está corrompido ({e})")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let Some((interleaved, channels)) = codec.decode(&packet)? else { continue };
        let channels = channels.max(1);
        #[allow(clippy::cast_precision_loss)] // poucos canais
        samples
            .extend(interleaved.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32));
        if samples.len() > max {
            return Err(format!("o áudio passa de {MAX_SECS} s"));
        }
    }
    if samples.is_empty() {
        return Err("o arquivo não tem áudio".to_owned());
    }
    Ok(Clip { samples, rate })
}

/// A amostra do toque padrão no instante `t`, em segundos.
fn tone(t: f32) -> f32 {
    if t % CYCLE_SECS >= ON_SECS {
        return 0.0;
    }
    let tau = std::f32::consts::TAU;
    TONES.iter().map(|f| (tau * f * t).sin()).sum::<f32>() * VOLUME / TONES.len() as f32
}

/// O que toca: a amostra seguinte, já na taxa da saída.
enum Source {
    Tone {
        frame: u64,
        cycle: u64,
        rate: f32,
    },
    /// `pos` anda `step` amostras do clipe por quadro da saída e volta ao começo no fim.
    Clip {
        clip: Arc<Clip>,
        pos: f64,
        step: f64,
    },
    /// Como o `Clip`, mas uma vez só, com ganho: no fim, silêncio.
    Once {
        clip: Arc<Clip>,
        pos: f64,
        step: f64,
        gain: f32,
    },
}

impl Source {
    fn new(clip: Option<Arc<Clip>>, out_rate: u32) -> Self {
        match clip {
            Some(clip) => {
                let step = f64::from(clip.rate) / f64::from(out_rate.max(1));
                Self::Clip { clip, pos: 0.0, step }
            }
            None => {
                #[allow(clippy::cast_precision_loss)] // taxas de áudio cabem no f32
                let rate = out_rate.max(1) as f32;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let cycle = (CYCLE_SECS * rate) as u64;
                Self::Tone { frame: 0, cycle: cycle.max(1), rate }
            }
        }
    }

    fn once(clip: Arc<Clip>, out_rate: u32, gain: f32) -> Self {
        let step = f64::from(clip.rate) / f64::from(out_rate.max(1));
        Self::Once { clip, pos: 0.0, step, gain }
    }

    fn next(&mut self) -> f32 {
        match self {
            Self::Tone { frame, cycle, rate } => {
                #[allow(clippy::cast_precision_loss)] // menor que um ciclo
                let value = tone(*frame as f32 / *rate);
                *frame = (*frame + 1) % *cycle;
                value
            }
            Self::Clip { clip, pos, step } => {
                let len = clip.samples.len();
                // shortcut: interpolação linear entre duas amostras; serve para um toque.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let i = *pos as usize % len;
                #[allow(clippy::cast_possible_truncation)]
                let frac = (*pos - pos.floor()) as f32;
                let (a, b) = (clip.samples[i], clip.samples[(i + 1) % len]);
                #[allow(clippy::cast_precision_loss)]
                let wrap = len as f64;
                *pos = (*pos + *step) % wrap;
                a + (b - a) * frac
            }
            Self::Once { clip, pos, step, gain } => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let i = *pos as usize;
                let Some(&a) = clip.samples.get(i) else { return 0.0 };
                *pos += *step;
                a * *gain
            }
        }
    }
}

fn open(output: Option<&str>, source: impl FnOnce(u32) -> Source) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let saved = output
        .and_then(|id| host.output_devices().ok()?.find(|d| d.id().is_ok_and(|d| d.id() == id)));
    let device = saved.or_else(|| host.default_output_device()).ok_or("nenhuma saída")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let channels = usize::from(config.channels());
    let source = source(config.sample_rate());
    let stream = match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, &config.config(), channels, source),
        SampleFormat::I16 => stream::<i16>(&device, &config.config(), channels, source),
        SampleFormat::I32 => stream::<i32>(&device, &config.config(), channels, source),
        other => return Err(format!("formato da saída sem suporte ({other})")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    mut source: Source,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &_| {
                for out in data.chunks_mut(channels.max(1)) {
                    out.fill(T::from_sample_(source.next()));
                }
            },
            |err| log::warn!("toque da chamada: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_one_second_then_two_of_silence() {
        let loudest = |from: f32, to: f32| {
            (0..1000)
                .map(|i| tone(from + (to - from) * i as f32 / 1000.0).abs())
                .fold(0.0, f32::max)
        };
        assert!(loudest(0.0, ON_SECS) > VOLUME / 2.0, "toca no começo do ciclo");
        assert!(loudest(ON_SECS, CYCLE_SECS) == 0.0, "silêncio no resto");
        assert!(loudest(CYCLE_SECS, CYCLE_SECS + ON_SECS) > VOLUME / 2.0, "e toca de novo");
        assert!(loudest(0.0, CYCLE_SECS) <= VOLUME, "nunca passa do volume");
    }

    #[test]
    fn a_clip_loops_at_the_output_rate() {
        let clip = Arc::new(Clip { samples: vec![0.0, 1.0], rate: 2 });
        // A saída no dobro da taxa: uma amostra intermediária entre cada duas do clipe.
        let mut source = Source::new(Some(clip), 4);
        let got: Vec<f32> = (0..6).map(|_| source.next()).collect();
        assert_eq!(got, [0.0, 0.5, 1.0, 0.5, 0.0, 0.5]);
    }

    /// Um WAV PCM de 16 bits, mono, com `samples` amostras.
    fn wav(rate: u32, samples: &[i16]) -> Vec<u8> {
        let data = u32::try_from(samples.len() * 2).unwrap();
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + data).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes()); // PCM
        out.extend(1u16.to_le_bytes()); // mono
        out.extend(rate.to_le_bytes());
        out.extend((rate * 2).to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(data.to_le_bytes());
        for s in samples {
            out.extend(s.to_le_bytes());
        }
        out
    }

    fn write_temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("call-toque-{}-{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn decodes_a_wav_and_refuses_one_too_long() {
        let short = write_temp("curto.wav", &wav(8000, &[0, 16384, -16384, 0]));
        let clip = decode(&short).unwrap();
        assert_eq!(clip.rate, 8000);
        assert_eq!(clip.samples.len(), 4);
        assert!((clip.samples[1] - 0.5).abs() < 0.01);

        let rate = 8000;
        let long = vec![0i16; (MAX_SECS * rate + 1) as usize];
        let long = write_temp("longo.wav", &wav(rate, &long));
        assert!(decode(&long).unwrap_err().contains("passa de"));

        let junk = write_temp("lixo.mp3", b"isto nao e audio");
        assert!(decode(&junk).is_err());
        // Um WAV de verdade com outra extensão também é recusado.
        let renamed = write_temp("curto.exe", &wav(8000, &[0, 1]));
        assert!(decode(&renamed).unwrap_err().contains("aceitos"));
        // Um cabeçalho com taxa absurda não chega a calcular o limite.
        let absurd = write_temp("absurdo.wav", &wav(1, &[0, 1]));
        assert!(decode(&absurd).unwrap_err().contains("taxa"));
        for p in [short, long, junk, renamed, absurd] {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn decodes_ogg_opus_like_discord_voice_messages() {
        // 0,5 s de 440 Hz, mono, gerado com `ffmpeg -c:a libopus`.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/toque.ogg");
        let clip = decode(&path).unwrap();
        assert_eq!(clip.rate, OPUS_RATE);
        let secs = clip.samples.len() as f32 / OPUS_RATE as f32;
        assert!((0.45..0.6).contains(&secs), "{secs} s");
        assert!(clip.samples.iter().any(|s| s.abs() > 0.1), "tem som, não só silêncio");
    }
}
