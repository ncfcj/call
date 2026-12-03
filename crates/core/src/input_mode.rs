//! Modo de entrada do microfone, o ajuste automático do limiar e a porta do teste do microfone
//! (spec `limiar-do-microfone`).

use std::collections::VecDeque;

/// Nível de silêncio, em dBFS. Um limiar aqui ou abaixo fica desligado: tudo passa.
pub const THRESHOLD_OFF_DB: i16 = -100;
/// Depois do último quadro acima do limiar, a porta continua aberta por este tempo (soltura),
/// para não cortar o fim das palavras. O mesmo valor do patch `vendor/limiar-do-microfone.patch`.
pub const HANGOVER_MS: u32 = 300;

/// Como o microfone abre, fora o mute e o deaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// Tudo o que o microfone capta vai para a chamada.
    Open,
    /// Só passa o som acima do limiar.
    Voice,
    /// Só com a tecla de Push-to-Talk apertada.
    PushToTalk,
}

/// O modo, mais o limiar e o automático, que ficam guardados mesmo fora da detecção de voz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputMode {
    pub kind: InputKind,
    /// O app ajusta o limiar pelo ruído de fundo.
    pub auto: bool,
    /// Em dBFS, de -100 (tudo passa) a 0.
    pub threshold_db: i16,
}

impl Default for InputMode {
    /// O de antes do limiar: microfone sempre aberto.
    fn default() -> Self {
        Self { kind: InputKind::Open, auto: true, threshold_db: -50 }
    }
}

impl InputMode {
    /// Instalação nova: detecção de voz com o ajuste automático.
    pub const NEW_INSTALL: Self = Self { kind: InputKind::Voice, auto: true, threshold_db: -50 };

    /// O limiar que a porta do microfone aplica.
    pub fn gate_db(self) -> i16 {
        match self.kind {
            InputKind::Voice => self.threshold_db,
            InputKind::Open | InputKind::PushToTalk => THRESHOLD_OFF_DB,
        }
    }

    /// Formato guardado: `voz,auto,-45`, `aberto,manual,-40` ou `ptt,auto,-50`.
    pub fn encode(self) -> String {
        let kind = match self.kind {
            InputKind::Open => "aberto",
            InputKind::Voice => "voz",
            InputKind::PushToTalk => "ptt",
        };
        let auto = if self.auto { "auto" } else { "manual" };
        format!("{kind},{auto},{}", self.threshold_db)
    }

    /// Lê o formato de [`Self::encode`]. Algo ilegível volta `None`.
    pub fn decode(text: &str) -> Option<Self> {
        let mut parts = text.trim().split(',');
        let kind = match parts.next()? {
            "aberto" => InputKind::Open,
            "voz" => InputKind::Voice,
            "ptt" => InputKind::PushToTalk,
            _ => return None,
        };
        let auto = match parts.next()? {
            "auto" => true,
            "manual" => false,
            _ => return None,
        };
        let threshold_db = parts.next()?.trim().parse::<i16>().ok()?;
        Some(Self { kind, auto, threshold_db: threshold_db.clamp(THRESHOLD_OFF_DB, 0) })
    }
}

/// Nível RMS de um trecho em dBFS, no mínimo -100. O mesmo cálculo da porta em C++.
pub fn level_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return f32::from(THRESHOLD_OFF_DB);
    }
    let sum: f32 = samples.iter().map(|s| s * s).sum();
    #[allow(clippy::cast_precision_loss)] // um trecho de áudio tem bem menos de 2^24 amostras
    let rms = (sum / samples.len() as f32).sqrt();
    (20.0 * rms.log10()).max(f32::from(THRESHOLD_OFF_DB))
}

/// A porta com limiar e soltura, como a do patch em C++, para o teste do microfone.
#[derive(Debug, Default)]
pub struct Gate {
    /// Amostras que ainda passam depois do último trecho acima do limiar.
    hold: usize,
}

impl Gate {
    /// Se um trecho de `samples` amostras a `rate` Hz, com nível `level_db`, passa.
    pub fn pass(&mut self, level_db: f32, threshold_db: i16, samples: usize, rate: u32) -> bool {
        if threshold_db <= THRESHOLD_OFF_DB {
            return true;
        }
        if level_db >= f32::from(threshold_db) {
            self.hold = (rate * HANGOVER_MS / 1000) as usize;
            true
        } else if self.hold > 0 {
            self.hold = self.hold.saturating_sub(samples);
            true
        } else {
            false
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
            InputMode::NEW_INSTALL,
            InputMode { kind: InputKind::Voice, auto: false, threshold_db: -40 },
            InputMode { kind: InputKind::PushToTalk, auto: true, threshold_db: -60 },
        ] {
            assert_eq!(InputMode::decode(&mode.encode()), Some(mode));
        }
        for bad in ["", "voz", "voz,auto", "voz,talvez,-40", "voz,manual,x", "outro,auto,-40"] {
            assert_eq!(InputMode::decode(bad), None, "{bad}");
        }
        assert_eq!(InputMode::decode("voz,manual,-300").map(|m| m.threshold_db), Some(-100));
    }

    #[test]
    fn only_voice_detection_closes_the_gate() {
        let mode = |kind| InputMode { kind, auto: false, threshold_db: -40 };
        assert_eq!(mode(InputKind::Voice).gate_db(), -40);
        assert_eq!(mode(InputKind::Open).gate_db(), THRESHOLD_OFF_DB);
        assert_eq!(mode(InputKind::PushToTalk).gate_db(), THRESHOLD_OFF_DB);
    }

    #[test]
    fn level_is_rms_in_dbfs() {
        assert_eq!(level_db(&[]), -100.0);
        assert_eq!(level_db(&[0.0; 480]), -100.0);
        assert!((level_db(&[1.0; 480])).abs() < 0.01);
        // Uma onda quadrada de amplitude 0,1 tem RMS 0,1: -20 dBFS.
        let square: Vec<f32> = (0..480).map(|i| if i % 2 == 0 { 0.1 } else { -0.1 }).collect();
        assert!((level_db(&square) + 20.0).abs() < 0.01);
    }

    #[test]
    fn the_gate_opens_above_the_threshold_and_holds_for_300_ms() {
        let mut gate = Gate::default();
        // Quadros de 10 ms a 48 kHz.
        assert!(!gate.pass(-60.0, -40, 480, 48_000));
        assert!(gate.pass(-30.0, -40, 480, 48_000));
        // 300 ms de soltura são 30 quadros abaixo do limiar.
        for _ in 0..30 {
            assert!(gate.pass(-60.0, -40, 480, 48_000));
        }
        assert!(!gate.pass(-60.0, -40, 480, 48_000));
        assert!(gate.pass(-60.0, THRESHOLD_OFF_DB, 480, 48_000));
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
