//! O som que vai junto com a tela, pelo loopback de processo do WASAPI (Windows 10 2004 ou mais
//! novo). De uma janela, o do processo dono dela (e dos filhos dele, onde o navegador toca o
//! áudio). De uma tela inteira, o do computador todo, menos o do próprio Call: senão quem está na
//! chamada ouviria a própria voz de volta. Sai em PCM de 16 bits, 48 kHz e estéreo.
//!
//! E, junto, o pedido ao Windows para capturar a tela sem a borda amarela.

/// Taxa e canais pedidos ao WASAPI (ele converte).
#[cfg(windows)]
const RATE: u32 = 48_000;
#[cfg(windows)]
const CHANNELS: u32 = 2;

/// De quais processos vem o som. Os filhos de um processo vão sempre junto com ele.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// Só o deste processo.
    Only(u32),
    /// O do computador inteiro, em qualquer saída de áudio, menos o deste processo.
    AllBut(u32),
}

impl Sound {
    /// O som da janela `id`. `None`: ela não tem processo (já fechou).
    pub fn of_window(id: u64) -> Option<Self> {
        process_of(id).map(Self::Only)
    }

    /// O som do computador, sem o do Call.
    pub fn of_computer() -> Self {
        Self::AllBut(std::process::id())
    }
}

/// Pede ao Windows para capturar sem a borda amarela em volta da tela ou da janela. Um app fora
/// da loja recebe sem perguntar nada; se negar ou o Windows for antigo, a borda fica.
#[cfg(windows)]
pub fn borderless() {
    use windows::Graphics::Capture::{GraphicsCaptureAccess, GraphicsCaptureAccessKind};
    let asked = GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless)
        .and_then(|op| op.join());
    log::info!("tela: captura sem borda: {asked:?}");
}

#[cfg(not(windows))]
pub fn borderless() {}

/// O processo dono da janela `id` (o `HWND` que a captura usa como id).
#[cfg(windows)]
#[allow(unsafe_code, reason = "o GetWindowThreadProcessId só existe no Win32")]
fn process_of(id: u64) -> Option<u32> {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::GetWindowThreadProcessId};
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(id as *mut _), Some(&raw mut pid)) };
    (pid != 0).then_some(pid)
}

#[cfg(not(windows))]
fn process_of(_id: u64) -> Option<u32> {
    None
}

/// Este Windows sabe capturar o som de um processo: o 10 versão 2004 (build 19041) ou mais novo.
#[cfg(windows)]
pub fn supported() -> bool {
    use windows::Foundation::Metadata::ApiInformation;
    // A versão 10 deste contrato é a do build 19041.
    let contract = windows::core::h!("Windows.Foundation.UniversalApiContract");
    ApiInformation::IsApiContractPresentByMajor(contract, 10).unwrap_or(false)
}

#[cfg(not(windows))]
pub fn supported() -> bool {
    false
}

/// Captura `sound` e entrega cada pedaço (amostras intercaladas) a `push`, até `stop`
/// virar `true`. Erra se o Windows não abrir a captura.
#[cfg(windows)]
#[allow(unsafe_code, reason = "o loopback de processo só existe como COM do WASAPI")]
// Constantes pequenas (2 canais, o tamanho de uma struct): nada a truncar.
#[allow(clippy::cast_possible_truncation)]
pub fn capture(
    sound: Sound,
    stop: &std::sync::atomic::AtomicBool,
    mut push: impl FnMut(&[i16]),
) -> windows::core::Result<()> {
    use std::sync::{atomic::Ordering, mpsc};

    use windows::{
        Win32::{
            Media::Audio::{
                AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
                AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDIOCLIENT_ACTIVATION_PARAMS,
                AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
                AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync,
                IAudioCaptureClient, IAudioClient,
                PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
                PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVE_FORMAT_PCM, WAVEFORMATEX,
            },
            System::{
                Com::{
                    BLOB, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize,
                    StructuredStorage::{
                        PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
                    },
                },
                Variant::VT_BLOB,
            },
        },
        core::{HRESULT, IUnknown, Interface},
    };

    // A thread é só desta captura: o COM dela abre e fecha aqui.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }
    let _com = Com;

    let (pid, mode) = match sound {
        Sound::Only(pid) => (pid, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE),
        Sound::AllBut(pid) => (pid, PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE),
    };
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: mode,
            },
        },
    };
    let blob = PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                        pBlobData: (&raw mut params).cast(),
                    },
                },
                ..Default::default()
            }),
        },
    };
    let (done_tx, done_rx) = mpsc::channel();
    let handler: windows::Win32::Media::Audio::IActivateAudioInterfaceCompletionHandler =
        Activated(done_tx).into();
    let op = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw const blob),
            &handler,
        )?
    };
    // O PROPVARIANT aponta para `params`, que não é dele: não pode passar pelo Drop.
    std::mem::forget(blob);
    let _ = done_rx.recv();
    let mut result = HRESULT(0);
    let mut unknown: Option<IUnknown> = None;
    unsafe { op.GetActivateResult(&raw mut result, &raw mut unknown)? };
    result.ok()?;
    let client: IAudioClient = unknown.ok_or(windows::core::Error::empty())?.cast()?;

    let block = (CHANNELS * 2) as u16;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: CHANNELS as u16,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * u32::from(block),
        nBlockAlign: block,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
        | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
        | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    // 200 ms de folga no buffer do Windows; lido a cada 10 ms.
    unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            2_000_000,
            0,
            &raw const format,
            None,
        )?;
    };
    let reader: IAudioCaptureClient = unsafe { client.GetService()? };
    unsafe { client.Start()? };
    log::info!("tela: som capturando ({sound:?})");

    let mut chunk = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(10));
        while unsafe { reader.GetNextPacketSize()? } > 0 {
            let mut data = std::ptr::null_mut();
            let (mut frames, mut flags) = (0, 0);
            unsafe {
                reader.GetBuffer(&raw mut data, &raw mut frames, &raw mut flags, None, None)?;
            };
            let samples = (frames * CHANNELS) as usize;
            chunk.clear();
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                chunk.resize(samples, 0);
            } else {
                let pcm = unsafe { std::slice::from_raw_parts(data.cast::<i16>(), samples) };
                chunk.extend_from_slice(pcm);
            }
            unsafe { reader.ReleaseBuffer(frames)? };
            push(&chunk);
        }
    }
    unsafe { client.Stop()? };
    Ok(())
}

#[cfg(not(windows))]
pub fn capture(
    _sound: Sound,
    _stop: &std::sync::atomic::AtomicBool,
    _push: impl FnMut(&[i16]),
) -> Result<(), &'static str> {
    Err("o som da tela só existe no Windows")
}

/// Avisa quando a ativação assíncrona do WASAPI termina.
#[cfg(windows)]
#[allow(unsafe_code, reason = "o macro do COM gera o vtable com código unsafe")]
mod activated {
    use windows::Win32::Media::Audio::{
        IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
        IActivateAudioInterfaceCompletionHandler_Impl,
    };

    #[windows::core::implement(IActivateAudioInterfaceCompletionHandler)]
    pub struct Activated(pub std::sync::mpsc::Sender<()>);

    impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
        fn ActivateCompleted(
            &self,
            _operation: windows::core::Ref<IActivateAudioInterfaceAsyncOperation>,
        ) -> windows::core::Result<()> {
            let _ = self.0.send(());
            Ok(())
        }
    }
}
#[cfg(windows)]
use activated::Activated;

/// A janela `id` ainda existe.
#[cfg(windows)]
#[allow(unsafe_code, reason = "o IsWindow só existe no Win32")]
pub fn window_alive(id: u64) -> bool {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsWindow};
    unsafe { IsWindow(Some(HWND(id as *mut _))) }.as_bool()
}

#[cfg(not(windows))]
pub fn window_alive(_id: u64) -> bool {
    true
}

/// Conferido num PC de verdade, com uma saída de som: `cargo test -p call-desktop loopback --
/// --ignored`. Toca um tom baixinho por este processo e ouve o que cada captura pega.
#[cfg(all(test, windows))]
mod tests {
    use std::{
        process::{Command, Stdio},
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    };

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    use super::{Sound, capture};

    /// Um tom que ninguém mais deve estar tocando, bem abaixo do volume de uma conversa.
    const TONE_HZ: f32 = 1_237.0;
    const LEVEL: f32 = 0.02;

    /// Toca o tom até a stream ser solta.
    fn play() -> cpal::Stream {
        let device = cpal::default_host().default_output_device().expect("sem saída de som");
        let config: cpal::StreamConfig = device.default_output_config().unwrap().into();
        let step = std::f32::consts::TAU * TONE_HZ / config.sample_rate as f32;
        let channels = usize::from(config.channels);
        let mut phase = 0.0f32;
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    for frame in out.chunks_mut(channels) {
                        phase = (phase + step) % std::f32::consts::TAU;
                        frame.fill(phase.sin() * LEVEL);
                    }
                },
                |err| panic!("{err}"),
                None,
            )
            .unwrap();
        stream.play().unwrap();
        stream
    }

    /// A altura do tom no que `sound` captura em 1 s (de 0 a 1), sem contar os outros sons do PC.
    fn tone_in(sound: Sound) -> f32 {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut left = Vec::new();
                capture(sound, &stop, |pcm| {
                    left.extend(
                        pcm.as_chunks::<2>().0.iter().map(|[l, _]| f32::from(*l) / 32_768.0),
                    );
                })
                .unwrap();
                left
            })
        };
        std::thread::sleep(Duration::from_secs(1));
        stop.store(true, Ordering::Relaxed);
        let left = thread.join().unwrap();
        assert!(!left.is_empty(), "{sound:?} não entregou nada");
        // A correlação com o tom, em fase e em quadratura.
        let step = std::f32::consts::TAU * TONE_HZ / super::RATE as f32;
        let (mut i, mut q, mut phase) = (0.0f32, 0.0f32, 0.0f32);
        for s in &left {
            phase = (phase + step) % std::f32::consts::TAU;
            i += s * phase.cos();
            q += s * phase.sin();
        }
        2.0 * i.hypot(q) / left.len() as f32
    }

    #[test]
    #[ignore = "toca um tom baixo e precisa de uma saída de som"]
    fn the_computer_sound_has_everything_but_the_call() {
        // Um processo mudo, para o lugar de "outro programa".
        let mut other = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let _tone = play();
        std::thread::sleep(Duration::from_millis(500));
        let own = tone_in(Sound::Only(std::process::id()));
        let without_other = tone_in(Sound::AllBut(other.id()));
        let without_call = tone_in(Sound::of_computer());
        let _ = other.kill();
        let _ = other.wait();
        let heard = format!(
            "só o Call {own}, tudo menos o outro {without_other}, tudo menos o Call {without_call}"
        );
        assert!(own > LEVEL / 4.0, "{heard}");
        assert!(without_other > LEVEL / 4.0, "{heard}");
        assert!(without_call < own / 20.0, "{heard}");
    }
}
