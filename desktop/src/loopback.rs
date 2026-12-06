//! O som de uma janela compartilhada: a captura de loopback do processo dono da janela (e dos
//! filhos dele, onde o navegador toca o áudio), pelo WASAPI do Windows 10 2004 ou mais novo. Sai
//! em PCM de 16 bits, 48 kHz e estéreo, no formato do `NativeAudioSource`.
//!
//! E, junto, o pedido ao Windows para capturar a tela sem a borda amarela.

/// Taxa e canais pedidos ao WASAPI (ele converte) e entregues ao WebRTC.
pub const RATE: u32 = 48_000;
pub const CHANNELS: u32 = 2;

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
pub fn process_of(id: u64) -> Option<u32> {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::GetWindowThreadProcessId};
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(id as *mut _), Some(&raw mut pid)) };
    (pid != 0).then_some(pid)
}

#[cfg(not(windows))]
pub fn process_of(_id: u64) -> Option<u32> {
    None
}

/// Captura o áudio de `pid` e entrega cada pedaço (amostras intercaladas) a `push`, até `stop`
/// virar `true`. Erra se o Windows não abrir a captura.
#[cfg(windows)]
#[allow(unsafe_code, reason = "o loopback de processo só existe como COM do WASAPI")]
// Constantes pequenas (2 canais, o tamanho de uma struct): nada a truncar.
#[allow(clippy::cast_possible_truncation)]
pub fn capture(
    pid: u32,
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

    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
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
    log::info!("tela: som da janela (processo {pid}) capturando");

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
    _pid: u32,
    _stop: &std::sync::atomic::AtomicBool,
    _push: impl FnMut(&[i16]),
) -> Result<(), &'static str> {
    Err("o som de uma janela só existe no Windows")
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
