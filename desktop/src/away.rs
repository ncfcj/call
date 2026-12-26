//! A ausência automática: depois de um tempo sem mouse, sem teclado e sem falar, quem ficou na
//! chamada aparece como ausente para os outros, e volta sozinho ao mexer em algo.
//!
//! Só marca. Quem fecha o microfone é o botão ([`call_core::VoiceControls::toggle_away`]): a pessoa
//! pode estar ali, só ouvindo, e o que ela disser precisa sair.

use std::time::{Duration, Instant};

/// O mesmo tempo que o Discord espera antes de mostrar alguém como inativo.
pub const AWAY_AFTER: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy)]
pub struct Idle {
    active_at: Instant,
    away: bool,
}

impl Idle {
    pub fn new(now: Instant) -> Self {
        Self { active_at: now, away: false }
    }

    /// A pessoa falou, ou assiste a algo: está ali. Diz se ela estava como ausente.
    pub fn active(&mut self, now: Instant) -> bool {
        self.active_at = now;
        std::mem::take(&mut self.away)
    }

    /// Confere há quanto tempo o computador está parado (`input`, de [`input_idle`]). Diz se a
    /// ausência mudou.
    pub fn check(&mut self, now: Instant, input: Duration) -> bool {
        if let Some(at) = now.checked_sub(input) {
            self.active_at = self.active_at.max(at);
        }
        let away = now.duration_since(self.active_at) >= AWAY_AFTER;
        std::mem::replace(&mut self.away, away) != away
    }

    /// Desde quando está ausente: desde o último sinal de vida, e não desde que se percebeu.
    pub fn since(&self) -> Option<Instant> {
        self.away.then_some(self.active_at)
    }
}

/// Há quanto tempo ninguém mexe no mouse nem no teclado deste computador, em qualquer programa.
/// O Windows não conta aqui o controle de videogame.
#[cfg(windows)]
#[allow(unsafe_code, reason = "o GetLastInputInfo só existe como Win32")]
pub fn input_idle() -> Option<Duration> {
    use windows::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };

    let mut info = LASTINPUTINFO {
        cbSize: u32::try_from(size_of::<LASTINPUTINFO>()).ok()?,
        ..LASTINPUTINFO::default()
    };
    // SAFETY: `info` vive durante a chamada e leva o próprio tamanho em `cbSize`, como a função
    // pede; o GetTickCount não recebe nada.
    let now = unsafe {
        if !GetLastInputInfo(&raw mut info).as_bool() {
            return None;
        }
        GetTickCount()
    };
    // Os dois relógios dão a volta juntos a cada 49 dias.
    Some(Duration::from_millis(now.wrapping_sub(info.dwTime).into()))
}

#[cfg(not(windows))]
pub fn input_idle() -> Option<Duration> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_computer_becomes_away_and_moving_brings_it_back() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let secs = Duration::from_secs;
        let mut idle = Idle::new(start);

        // Já estava parado antes de entrar: conta da entrada, que foi um clique.
        assert!(!idle.check(at(599), secs(5_000)));
        assert_eq!(idle.since(), None);
        assert!(idle.check(at(600), secs(5_001)));
        assert_eq!(idle.since(), Some(start), "desde o último sinal de vida");
        assert!(!idle.check(at(601), secs(5_002)), "só avisa quando muda");

        assert!(idle.check(at(700), secs(0)), "mexeu no mouse");
        assert_eq!(idle.since(), None);
        assert!(!idle.check(at(1_299), secs(599)));
        assert!(idle.check(at(1_300), secs(600)));
        assert_eq!(idle.since(), Some(at(700)));
    }

    #[test]
    fn who_talks_is_not_away() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut idle = Idle::new(start);
        assert!(!idle.active(at(500)));
        assert!(!idle.check(at(1_000), Duration::from_secs(1_000)));
        assert!(idle.check(at(1_100), Duration::from_secs(1_100)));
        assert!(idle.active(at(1_101)), "voltou falando, sem tocar em nada");
        assert_eq!(idle.since(), None);
    }
}
