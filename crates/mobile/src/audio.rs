//! O microfone e a caixa de som. No Android, pelo AAudio; no PC (os testes), nada toca.

#[cfg(target_os = "android")]
mod aaudio;
#[cfg(target_os = "android")]
pub use aaudio::Audio;

#[cfg(not(target_os = "android"))]
pub use quiet::Audio;

#[cfg(not(target_os = "android"))]
mod quiet {
    use std::sync::Arc;

    use crate::room::Line;

    /// Só lembra como foi aberto, para os testes.
    #[cfg_attr(not(test), expect(dead_code, reason = "quem lê são os testes"))]
    pub struct Audio {
        pub mic: bool,
        pub clean: bool,
    }

    impl Audio {
        pub fn open(_line: &Arc<Line>, mic: bool, clean: bool) -> Self {
            Self { mic, clean }
        }

        pub fn close(self) {}
    }
}
