/// Mute, deaf e ausente. Os dois primeiros, com as regras do Discord; o ausente, com as do
/// "Step away" do Webex.
///
/// - **Mute** fecha só o seu microfone.
/// - **Deaf** silencia os outros para você e também fecha o seu microfone, mas lembra se você
///   estava mutado antes: ao sair do deaf, o microfone volta a como estava.
/// - **Ausente** ("volto logo") fecha o seu microfone e, como o deaf, lembra como ele estava. Você
///   continua ouvindo.
/// - Desmutar estando em deaf ou ausente sai dos dois também (não faz sentido falar sem ouvir, nem
///   ausente).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VoiceControls {
    pub muted: bool,
    pub deafened: bool,
    pub away: bool,
}

impl VoiceControls {
    /// O microfone deve estar aberto?
    pub fn mic_open(self) -> bool {
        !self.muted && !self.deafened && !self.away
    }

    /// O que a UI mostra no botão do microfone: fechado por mute, por deaf ou por estar ausente.
    pub fn mic_shown_muted(self) -> bool {
        !self.mic_open()
    }

    pub fn toggle_mute(&mut self) {
        if self.deafened || self.away {
            *self = Self::default();
        } else {
            self.muted = !self.muted;
        }
    }

    pub fn toggle_deaf(&mut self) {
        self.deafened = !self.deafened;
    }

    pub fn toggle_away(&mut self) {
        self.away = !self.away;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_closes_only_the_mic() {
        let mut c = VoiceControls::default();
        assert!(c.mic_open());
        c.toggle_mute();
        assert_eq!(c, VoiceControls { muted: true, ..VoiceControls::default() });
        assert!(!c.mic_open());
        c.toggle_mute();
        assert!(c.mic_open());
    }

    #[test]
    fn deaf_closes_the_mic_and_restores_it() {
        let mut c = VoiceControls::default();
        c.toggle_deaf();
        assert!(!c.mic_open(), "deaf também fecha o microfone");
        c.toggle_deaf();
        assert!(c.mic_open(), "saindo do deaf o microfone volta a abrir");

        c.toggle_mute();
        c.toggle_deaf();
        c.toggle_deaf();
        assert!(!c.mic_open(), "quem estava mutado continua mutado depois do deaf");
    }

    #[test]
    fn mic_shown_muted_is_the_opposite_of_mic_open() {
        for c in [
            VoiceControls::default(),
            VoiceControls { muted: true, ..VoiceControls::default() },
            VoiceControls { deafened: true, ..VoiceControls::default() },
            VoiceControls { away: true, ..VoiceControls::default() },
        ] {
            assert_eq!(c.mic_shown_muted(), !c.mic_open());
        }
    }

    #[test]
    fn unmuting_while_deaf_leaves_deaf() {
        let mut c = VoiceControls { muted: true, deafened: true, away: false };
        c.toggle_mute();
        assert_eq!(c, VoiceControls::default());
        assert!(c.mic_open());
    }

    #[test]
    fn away_closes_the_mic_and_restores_it() {
        let mut c = VoiceControls::default();
        c.toggle_away();
        assert!(!c.mic_open());
        assert!(!c.deafened, "ausente continua ouvindo");
        c.toggle_away();
        assert!(c.mic_open());

        c.toggle_mute();
        c.toggle_away();
        c.toggle_away();
        assert!(!c.mic_open(), "quem estava mutado volta mutado");
    }

    #[test]
    fn unmuting_while_away_comes_back() {
        let mut c = VoiceControls { muted: true, deafened: false, away: true };
        c.toggle_mute();
        assert_eq!(c, VoiceControls::default());
    }
}
