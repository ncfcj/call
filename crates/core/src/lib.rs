//! Estado do client, independente da UI.
//!
//! Aqui fica a lógica que dá para testar sem navegador: o histórico de um canal sem duplicatas,
//! o backoff da reconexão e quem está digitando. A UI (Leptos) guarda esses tipos em sinais e
//! só reage a eles.

mod backoff;
mod call;
mod call_clock;
mod input_mode;
mod messages;
mod read_marks;
mod typing;
pub mod ui;
mod voice_controls;

pub use backoff::Backoff;
pub use call::{CallError, CallPhase, CallState, RING_TIMEOUT_MS, ended_notice};
pub use call_clock::CallClocks;
pub use input_mode::{
    AutoThreshold, Gate, HANGOVER_MS, InputKind, InputMode, THRESHOLD_OFF_DB, level_db,
};
pub use messages::{MessageLog, unread_count};
pub use read_marks::ReadMarks;
pub use typing::Typing;
pub use voice_controls::VoiceControls;

/// Estado do WebSocket, exibido na barra lateral.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnState {
    Connecting,
    Connected,
    /// Caiu; tenta de novo em `in_secs` segundos.
    Reconnecting {
        in_secs: u32,
    },
}
