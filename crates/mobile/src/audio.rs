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

    pub struct Audio;

    impl Audio {
        pub fn open(_line: &Arc<Line>, _mic: bool, _clean: bool) -> Self {
            Self
        }

        pub fn close(self) {}
    }
}
