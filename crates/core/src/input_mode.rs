//! Modo de entrada do microfone e o ajuste automático do limiar (spec `limiar-do-microfone`).

use std::collections::VecDeque;

/// Nível de silêncio, em dBFS. Um limiar aqui ou abaixo fica desligado: tudo passa.
pub const THRESHOLD_OFF_DB: i16 = -100;

/// Como o microfone abre, fora o mute e o deaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    /// Detecção de voz: só passa o som acima de `threshold_db` (dBFS). Com `auto`, o app ajusta o
    /// limiar pelo ruído de fundo.
    Voice { auto: bool, threshold_db: i16 },
    /// Só com a tecla de Push-to-Talk apertada; o limiar não vale.
    PushToTalk,
}

impl Default for InputMode {
    /// O de antes do limiar: microfone sempre aberto.
    fn default() -> Self {
        Self::Voice { auto: false, threshold_db: THRESHOLD_OFF_DB }
    }
}

impl InputMode {
    /// O limiar que a porta do microfone aplica.
    pub fn gate_db(self) -> i16 {
        match self {
            Self::Voice { threshold_db, .. } => threshold_db,
            Self::PushToTalk => THRESHOLD_OFF_DB,
        }
    }

    /// Formato guardado: `voz,auto,-45`, `voz,manual,-40` ou `ptt`.
    pub fn encode(self) -> String {
        match self {
            Self::Voice { auto, threshold_db } => {
                format!("voz,{},{threshold_db}", if auto { "auto" } else { "manual" })
            }
            Self::PushToTalk => "ptt".to_owned(),
        }
    }

    /// Lê o formato de [`Self::encode`]. Algo ilegível volta `None`.
    pub fn decode(text: &str) -> Option<Self> {
        let mut parts = text.trim().split(',');
        match parts.next()? {
            "ptt" => Some(Self::PushToTalk),
            "voz" => {
                let auto = match parts.next()? {
                    "auto" => true,
                    "manual" => false,
                    _ => return None,
                };
                let threshold_db = parts.next()?.trim().parse::<i16>().ok()?;
                Some(Self::Voice { auto, threshold_db: threshold_db.clamp(THRESHOLD_OFF_DB, 0) })
            }
            _ => None,
        }
    }
}

/// Uma leitura do nível a cada 100 ms: 50 leituras são os ~5 s de histórico.
const WINDOW: usize = 50;
/// Quanto acima do ruído de fundo fica o limiar.
const MARGIN_DB: f32 = 12.0;
const AUTO_MIN_DB: f32 = -70.0;
const AUTO_MAX_DB: f32 = -20.0;

/// Estima o limiar pelo ruído de fundo: o 10º percentil dos últimos ~5 s de nível, mais 12 dB.
/// O percentil baixo ignora a fala, que é mais alta e mais curta que o ruído.
#[derive(Debug, Default)]
pub struct AutoThreshold {
    levels: VecDeque<f32>,
}

impl AutoThreshold {
    /// Guarda uma leitura do nível (dBFS) e devolve o limiar novo, entre -70 e -20 dB.
    pub fn push(&mut self, level_db: f32) -> i16 {
        if self.levels.len() == WINDOW {
            self.levels.pop_front();
        }
        self.levels.push_back(level_db);
        let mut sorted: Vec<f32> = self.levels.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let noise = sorted[sorted.len() / 10];
        let threshold = (noise + MARGIN_DB).clamp(AUTO_MIN_DB, AUTO_MAX_DB).round();
        // Já entre -70 e -20: cabe num i16.
        #[allow(clippy::cast_possible_truncation)]
        let threshold = threshold as i16;
        threshold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_survive_a_round_trip_and_garbage_is_ignored() {
        for mode in [
            InputMode::default(),
            InputMode::Voice { auto: true, threshold_db: -45 },
            InputMode::Voice { auto: false, threshold_db: -40 },
            InputMode::PushToTalk,
        ] {
            assert_eq!(InputMode::decode(&mode.encode()), Some(mode));
        }
        for bad in ["", "voz", "voz,auto", "voz,talvez,-40", "voz,manual,x", "outro"] {
            assert_eq!(InputMode::decode(bad), None, "{bad}");
        }
        assert_eq!(
            InputMode::decode("voz,manual,-300"),
            Some(InputMode::Voice { auto: false, threshold_db: THRESHOLD_OFF_DB })
        );
    }

    #[test]
    fn the_default_and_push_to_talk_leave_the_gate_open() {
        assert_eq!(InputMode::default().gate_db(), THRESHOLD_OFF_DB);
        assert_eq!(InputMode::PushToTalk.gate_db(), THRESHOLD_OFF_DB);
        assert_eq!(InputMode::Voice { auto: false, threshold_db: -40 }.gate_db(), -40);
    }

    #[test]
    fn steady_noise_puts_the_threshold_12_db_above_it() {
        let mut auto = AutoThreshold::default();
        let mut last = 0;
        for _ in 0..WINDOW {
            last = auto.push(-55.0);
        }
        assert_eq!(last, -43);
    }

    #[test]
    fn short_speech_does_not_raise_the_threshold() {
        let mut auto = AutoThreshold::default();
        for _ in 0..WINDOW {
            auto.push(-55.0);
        }
        // Um quarto do histórico com fala alta: o 10º percentil continua no ruído.
        let mut last = 0;
        for _ in 0..WINDOW / 4 {
            last = auto.push(-15.0);
        }
        assert_eq!(last, -43);
    }

    #[test]
    fn the_threshold_stays_between_minus_70_and_minus_20() {
        let mut quiet = AutoThreshold::default();
        assert_eq!(quiet.push(-100.0), -70);
        let mut loud = AutoThreshold::default();
        assert_eq!(loud.push(-5.0), -20);
    }
}
