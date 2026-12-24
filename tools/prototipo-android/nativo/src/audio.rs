//! O microfone e a saída pelo AAudio. A captura só copia: a limpeza e o Opus rodam em outra thread,
//! para a chamada do sistema nunca atrasar.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI32, Ordering::Relaxed},
        mpsc::{self, RecvTimeoutError},
    },
    time::Duration,
};

use ndk::audio::{
    AudioCallbackResult, AudioContentType, AudioDirection, AudioError, AudioFormat,
    AudioInputPreset, AudioPerformanceMode, AudioStream, AudioStreamBuilder, AudioUsage, SessionId,
};

use crate::{
    mic_cleaner::Cleaner,
    sala::{Dividido, trava},
    voz::{Codificador, FRAME},
};

/// Quem tira o eco. Nunca dois ao mesmo tempo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eco {
    /// O do aparelho, ligado pelo modo de comunicação por voz.
    Aparelho,
    /// O nosso (`sonora` e RNNoise, como no desktop).
    Call,
    Nenhum,
}

impl From<i32> for Eco {
    fn from(n: i32) -> Self {
        match n {
            0 => Self::Aparelho,
            1 => Self::Call,
            _ => Self::Nenhum,
        }
    }
}

pub struct Audio {
    parar: Option<mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub descricao: Arc<Mutex<String>>,
    /// A sessão da captura, para o Kotlin conferir o cancelador do aparelho nela.
    pub sessao: Arc<AtomicI32>,
}

impl Audio {
    pub fn abrir(dividido: Arc<Dividido>, eco: Eco) -> Self {
        let (parar, parado) = mpsc::channel::<()>();
        let descricao = Arc::new(Mutex::new(String::new()));
        let sessao = Arc::new(AtomicI32::new(0));
        let (d, s) = (descricao.clone(), sessao.clone());
        let thread = std::thread::spawn(move || {
            loop {
                let quebrou = Arc::new(AtomicBool::new(false));
                let streams = abrir(&dividido, eco, &quebrou);
                match &streams {
                    Ok((entrada, saida, _)) => {
                        *trava(&d) = descrever(eco, entrada, saida);
                        if let SessionId::Allocated(id) = entrada.session_id() {
                            s.store(id.get(), Relaxed);
                        }
                    }
                    Err(e) => {
                        dividido.numeros.falhas_do_audio.fetch_add(1, Relaxed);
                        *trava(&d) = format!("o áudio não abriu: {e}");
                    }
                }
                log::info!("áudio: {}", trava(&d));
                // Fone ligado ou tirado: o AAudio fecha a stream, e abre-se outra na rota nova.
                loop {
                    match parado.recv_timeout(Duration::from_millis(200)) {
                        Err(RecvTimeoutError::Timeout) => {}
                        _ => return,
                    }
                    if streams.is_err() || quebrou.load(Relaxed) {
                        break;
                    }
                }
                drop(streams);
                dividido.numeros.reaberturas_do_audio.fetch_add(1, Relaxed);
                std::thread::sleep(Duration::from_millis(300));
            }
        });
        Self { parar: Some(parar), thread: Some(thread), descricao, sessao }
    }
}

impl Audio {
    pub fn fechar(&mut self) {
        self.parar.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.fechar();
    }
}

fn descrever(eco: Eco, entrada: &AudioStream, saida: &AudioStream) -> String {
    let um = |s: &AudioStream| {
        format!(
            "{} Hz, {:?}, rajada {}, aparelho {}",
            s.sample_rate(),
            s.performance_mode(),
            s.frames_per_burst(),
            s.device_id()
        )
    };
    format!(
        "eco {eco:?}; microfone {:?} {}; saída {}",
        entrada.input_preset(),
        um(entrada),
        um(saida)
    )
}

fn base() -> Result<AudioStreamBuilder, AudioError> {
    Ok(AudioStreamBuilder::new()?
        .sample_rate(48_000)
        .channel_count(1)
        .format(AudioFormat::PCM_Float))
}

type Aberto = (AudioStream, AudioStream, Codificacao);

fn abrir(
    dividido: &Arc<Dividido>,
    eco: Eco,
    quebrou: &Arc<AtomicBool>,
) -> Result<Aberto, AudioError> {
    let (amostras, codificacao) = Codificacao::nova(dividido.clone(), eco);

    let (q, m) = (quebrou.clone(), dividido.clone());
    let mut entrada = base()?
        .direction(AudioDirection::Input)
        .data_callback(Box::new(move |_, dados, n| {
            #[allow(clippy::cast_sign_loss)]
            // SAFETY: o AAudio entrega `n` quadros mono em f32, o formato conferido abaixo antes
            // de começar.
            let dados = unsafe { std::slice::from_raw_parts(dados.cast::<f32>(), n as usize) };
            m.numeros.microfone_ms.fetch_add(dados.len() as u64 / 48, Relaxed);
            let _ = amostras.send(dados.to_vec());
            AudioCallbackResult::Continue
        }))
        .error_callback(Box::new(move |_, e| {
            log::warn!("microfone: {e}");
            q.store(true, Relaxed);
        }));
    entrada = match eco {
        // Os efeitos do aparelho não entram no caminho de baixa latência; e a sessão é por onde o
        // Kotlin confere se o cancelador ligou.
        Eco::Aparelho => entrada
            .input_preset(AudioInputPreset::VoiceCommunication)
            .performance_mode(AudioPerformanceMode::None)
            .session_id(None),
        Eco::Call | Eco::Nenhum => entrada
            .input_preset(AudioInputPreset::VoiceRecognition)
            .performance_mode(AudioPerformanceMode::LowLatency),
    };
    let entrada = conferida(entrada.open_stream()?)?;

    let (q, d) = (quebrou.clone(), dividido.clone());
    let saida = base()?
        .direction(AudioDirection::Output)
        .usage(AudioUsage::VoiceCommunication)
        .content_type(AudioContentType::Speech)
        .performance_mode(AudioPerformanceMode::LowLatency)
        .data_callback(Box::new(move |_, dados, n| {
            #[allow(clippy::cast_sign_loss)]
            // SAFETY: o AAudio pede `n` quadros mono em f32 (conferido abaixo) e o buffer é só
            // desta chamada.
            let dados = unsafe { std::slice::from_raw_parts_mut(dados.cast::<f32>(), n as usize) };
            d.numeros.saida_ms.fetch_add(dados.len() as u64 / 48, Relaxed);
            trava(&d.mistura).encher(dados);
            if eco == Eco::Call {
                d.longe.push(dados.iter().copied());
            }
            AudioCallbackResult::Continue
        }))
        .error_callback(Box::new(move |_, e| {
            log::warn!("saída: {e}");
            q.store(true, Relaxed);
        }))
        .open_stream()?;
    let saida = conferida(saida)?;
    entrada.request_start()?;
    saida.request_start()?;
    Ok((entrada, saida, codificacao))
}

fn conferida(s: AudioStream) -> Result<AudioStream, AudioError> {
    if s.format() == AudioFormat::PCM_Float && s.channel_count() == 1 && s.sample_rate() == 48_000 {
        Ok(s)
    } else {
        Err(AudioError::InvalidFormat)
    }
}

/// A thread que limpa e codifica. Acaba quando a captura fecha.
struct Codificacao;

impl Codificacao {
    fn nova(dividido: Arc<Dividido>, eco: Eco) -> (mpsc::Sender<Vec<f32>>, Self) {
        let (envia, recebe) = mpsc::channel::<Vec<f32>>();
        std::thread::spawn(move || {
            let mut limpeza = (eco == Eco::Call).then(Cleaner::default);
            let mut codificador = Codificador::default();
            let mut quadro = Vec::with_capacity(FRAME * 2);
            for amostras in recebe {
                match &mut limpeza {
                    Some(l) => l.push(&amostras, &dividido.longe, &mut quadro),
                    None => quadro.extend_from_slice(&amostras),
                }
                while quadro.len() >= FRAME {
                    let agora = &quadro[..FRAME];
                    #[allow(clippy::cast_precision_loss)]
                    let rms = (agora.iter().map(|s| s * s).sum::<f32>() / FRAME as f32).sqrt();
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    dividido.numeros.nivel.store((rms * 1000.0) as u64, Relaxed);
                    if !dividido.mudo.load(Relaxed)
                        && let Some(pacote) = codificador.codificar(agora)
                    {
                        dividido.falar(pacote);
                    }
                    quadro.drain(..FRAME);
                }
            }
        });
        (envia, Self)
    }
}
