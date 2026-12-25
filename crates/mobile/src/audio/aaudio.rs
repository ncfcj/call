//! O AAudio direto, no modo de comunicação por voz: é ele que liga o cancelamento de eco do
//! aparelho. Quem escolhe a saída (ouvido, alto-falante, fone) é o Android, pelo Core-Telecom; a
//! cada troca ele fecha as streams, e aqui se abrem outras.

use std::{
    ffi::c_void,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::JoinHandle,
    time::Duration,
};

use call_voice::{Capture, RATE};
use ndk::audio::{
    AudioCallbackResult, AudioContentType, AudioDirection, AudioError, AudioFormat,
    AudioInputPreset, AudioPerformanceMode, AudioStream, AudioStreamBuilder, AudioUsage,
};

use crate::room::Line;

/// 10 ms: o que se lê do microfone de cada vez.
const BLOCK: usize = RATE as usize / 100;
/// Quanto o microfone guarda enquanto a limpeza e o Opus trabalham.
const MIC_SLACK: i32 = RATE as i32 / 10;
/// Sem som nenhum do microfone por este tempo, a leitura desiste e confere se é hora de fechar.
const READ_WITHIN: i64 = 200_000_000;
/// Antes de abrir de novo: na troca de saída, a rota nova leva um instante.
const REOPEN_AFTER: Duration = Duration::from_millis(300);
const SPEAKER_CHANNELS: usize = 2;

/// O som ligado, até [`Audio::close`].
pub struct Audio {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Audio {
    pub fn open(line: &Arc<Line>, mic: bool, clean: bool) -> Self {
        let stop = Arc::<AtomicBool>::default();
        let mut threads = Vec::new();
        let (l, s) = (line.clone(), stop.clone());
        threads.push(std::thread::spawn(move || keep_open("saída", &s, || speaker(&l, &s))));
        if mic {
            let (l, s) = (line.clone(), stop.clone());
            threads.push(std::thread::spawn(move || match l.microphone(clean) {
                Ok(mut capture) => {
                    keep_open("microfone", &s, || microphone(&mut capture, clean, &s));
                }
                Err(err) => log::error!("microfone: {err}"),
            }));
        }
        Self { stop, threads }
    }

    /// Fecha o aparelho e espera ele fechar.
    pub fn close(self) {
        self.stop.store(true, Relaxed);
        for thread in self.threads {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

/// Roda `stream` até mandarem parar; se ela quebra, abre outra.
fn keep_open(name: &str, stop: &AtomicBool, mut stream: impl FnMut() -> Result<(), AudioError>) {
    while !stop.load(Relaxed) {
        if let Err(err) = stream() {
            log::warn!("{name}: {err}; abrindo de novo");
            std::thread::park_timeout(REOPEN_AFTER);
        }
    }
}

fn microphone(capture: &mut Capture, clean: bool, stop: &AtomicBool) -> Result<(), AudioError> {
    let builder = AudioStreamBuilder::new()?
        .direction(AudioDirection::Input)
        .sample_rate(RATE as i32)
        .channel_count(1)
        .format(AudioFormat::PCM_Float)
        .buffer_capacity_in_frames(MIC_SLACK);
    let builder = if clean {
        // Sem os efeitos do aparelho: dois canceladores de eco juntos estragam a voz.
        builder.input_preset(AudioInputPreset::VoiceRecognition)
    } else {
        builder.input_preset(AudioInputPreset::VoiceCommunication)
    };
    // Sem pedir baixa latência: nesse caminho os efeitos do aparelho não entram.
    let stream = checked(builder.performance_mode(AudioPerformanceMode::None).open_stream()?, 1)?;
    stream.request_start()?;
    describe("microfone", &stream);
    let mut block = [0.0_f32; BLOCK];
    while !stop.load(Relaxed) {
        // SAFETY: `block` tem `BLOCK` quadros mono em f32, o formato conferido em `checked`.
        let read =
            unsafe { stream.read(block.as_mut_ptr().cast::<c_void>(), BLOCK as i32, READ_WITHIN) };
        capture.push(&block[..frames(read)?.min(BLOCK)]);
    }
    Ok(())
}

/// Quantos quadros vieram. O `ndk` 0.9 devolve a contagem de uma leitura boa como se fosse um erro;
/// os erros de verdade são negativos.
fn frames(read: Result<u32, AudioError>) -> Result<usize, AudioError> {
    let err = match read {
        Ok(_) => return Ok(0),
        Err(err) => err,
    };
    usize::try_from(i32::from(err)).map_err(|_| err)
}

fn speaker(line: &Line, stop: &AtomicBool) -> Result<(), AudioError> {
    let Ok(mut playback) = line.speaker(SPEAKER_CHANNELS) else {
        return Err(AudioError::InvalidFormat);
    };
    let broken = Arc::<AtomicBool>::default();
    let flag = broken.clone();
    let thread = std::thread::current();
    let stream = AudioStreamBuilder::new()?
        .direction(AudioDirection::Output)
        .sample_rate(RATE as i32)
        .channel_count(SPEAKER_CHANNELS as i32)
        .format(AudioFormat::PCM_Float)
        .usage(AudioUsage::VoiceCommunication)
        .content_type(AudioContentType::Speech)
        .performance_mode(AudioPerformanceMode::LowLatency)
        .data_callback(Box::new(move |_, data, frames| {
            let len = usize::try_from(frames).unwrap_or(0) * SPEAKER_CHANNELS;
            // SAFETY: o AAudio pede `frames` quadros estéreo em f32, o formato conferido em
            // `checked` antes de começar, e o buffer é só desta chamada.
            let data = unsafe { std::slice::from_raw_parts_mut(data.cast::<f32>(), len) };
            playback.fill(data, |sample| sample);
            AudioCallbackResult::Continue
        }))
        .error_callback(Box::new(move |_, _| {
            // Aqui não dá para fechar a stream: quem a abriu acorda e fecha.
            flag.store(true, Relaxed);
            thread.unpark();
        }))
        .open_stream()?;
    let stream = checked(stream, SPEAKER_CHANNELS as i32)?;
    stream.request_start()?;
    describe("saída", &stream);
    while !stop.load(Relaxed) {
        if broken.load(Relaxed) {
            return Err(AudioError::Disconnected);
        }
        std::thread::park();
    }
    Ok(())
}

fn checked(stream: AudioStream, channels: i32) -> Result<AudioStream, AudioError> {
    let ok = stream.format() == AudioFormat::PCM_Float
        && stream.channel_count() == channels
        && stream.sample_rate() == RATE as i32;
    if ok { Ok(stream) } else { Err(AudioError::InvalidFormat) }
}

fn describe(name: &str, stream: &AudioStream) {
    log::info!(
        "{name}: aparelho {}, {:?}, rajada {}",
        stream.device_id(),
        stream.performance_mode(),
        stream.frames_per_burst()
    );
}
