//! Patch do Call (cancelamento de ruído): o RNNoise no quadro do microfone, depois do
//! cancelamento de eco. O C++ (`src/capture_denoise.cpp`) chama [`capture_denoise_process`] na
//! thread de áudio a cada 10 ms; o app liga e desliga com [`set_capture_denoise`].

use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
use std::time::{Duration, Instant};

use nnnoiseless::DenoiseState;

#[cxx::bridge(namespace = "livekit_ffi")]
pub mod ffi {
    extern "Rust" {
        fn capture_denoise_process(frame: &mut [f32]);
    }

    unsafe extern "C++" {
        include!("livekit/capture_denoise.h");

        /// Liga ou desliga a supressão de ruído clássica do APM, ao vivo. O WebRTC a regrava ao
        /// publicar o microfone: chame de novo depois disso.
        fn set_noise_suppression(enabled: bool);
    }
}

const FRAME: usize = nnnoiseless::FRAME_SIZE;
/// Metade do tempo de um quadro: acima disso o filtro está atrasando a thread de áudio.
const SLOW: Duration = Duration::from_millis(5);

static ENABLED: AtomicBool = AtomicBool::new(false);
static SLOW_FRAMES: AtomicU32 = AtomicU32::new(0);
/// Só a thread de áudio usa o estado; quem liga e desliga só o troca. A thread de áudio nunca
/// espera por ele (`try_lock`): na troca, um quadro passa sem filtro.
static STATE: Mutex<Option<Box<DenoiseState<'static>>>> = Mutex::new(None);

/// Liga ou desliga o RNNoise. Cria e solta o estado fora da thread de áudio.
pub fn set_capture_denoise(enabled: bool) {
    // Sem mudança, nem toca no estado: o app chama isto a cada segundo na chamada, e a trava
    // faria a thread de áudio pular o filtro num quadro.
    if ENABLED.load(Ordering::Acquire) == enabled {
        return;
    }
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if enabled && state.is_none() {
        *state = Some(DenoiseState::new());
    } else if !enabled {
        *state = None;
    }
    ENABLED.store(enabled, Ordering::Release);
}

/// Quantos quadros passaram de 5 ms no filtro desde que o app abriu.
pub fn capture_denoise_slow_frames() -> u32 {
    SLOW_FRAMES.load(Ordering::Relaxed)
}

fn capture_denoise_process(frame: &mut [f32]) {
    if !ENABLED.load(Ordering::Acquire) || frame.len() != FRAME {
        return;
    }
    let Ok(mut state) = STATE.try_lock() else { return };
    let Some(state) = state.as_mut() else { return };
    let start = Instant::now();
    // O APM e o RNNoise usam a mesma escala (a do i16, em f32).
    let mut out = [0.0_f32; FRAME];
    state.process_frame(&mut out, frame);
    frame.copy_from_slice(&out);
    if start.elapsed() > SLOW {
        SLOW_FRAMES.fetch_add(1, Ordering::Relaxed);
    }
}
