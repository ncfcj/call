//! O ritmo da captura da tela: quando um quadro novo pode sair e quando a imagem parada vai de novo.
//!
//! O quadro sai no instante em que a tela muda, e não na próxima batida de um relógio (que, a 60 fps,
//! esperava 8 ms em média). O relógio só limita: um monitor de 144 Hz numa transmissão de 60 fps
//! manda 60 por segundo.

use std::time::{Duration, Instant};

/// Depois da última mudança, a imagem continua indo no ritmo do fps por este tempo: é quando o
/// codificador, com a tela já parada, gasta a taxa em nitidez.
const SHARPEN: Duration = Duration::from_millis(500);
/// Daí em diante, um quadro a cada tanto: basta para quem perdeu um pacote notar, e deixa o
/// codificador livre para o próximo quadro que mudar.
const IDLE: Duration = Duration::from_millis(100);

pub struct Pace {
    step: Duration,
    /// Quando sai o próximo quadro, no ritmo do fps.
    due: Instant,
    /// O último que saiu.
    sent: Option<Instant>,
    changed: Instant,
}

impl Pace {
    pub fn new(fps: u32, now: Instant) -> Self {
        Self { step: Duration::from_secs(1) / fps.max(1), due: now, sent: None, changed: now }
    }

    pub fn step(&self) -> Duration {
        self.step
    }

    /// Quando um quadro que mudou pode sair. Um pouco antes da hora vale: num monitor do mesmo fps, o
    /// quadro chega ora um pouco antes, ora um pouco depois dela. Como a hora do seguinte não muda
    /// por isso, a média continua a do fps.
    pub fn open_at(&self) -> Instant {
        self.due.checked_sub(self.step / 4).unwrap_or(self.due)
    }

    /// Quando a imagem parada vai de novo. `None`: nada saiu ainda (uma janela minimizada não manda
    /// nem o primeiro quadro), e não há o que repetir.
    pub fn repeat_at(&self) -> Option<Instant> {
        let sent = self.sent?;
        // Uma folga: o quadro novo que chega na hora certa passa na frente da repetição.
        let sharpening = sent.saturating_duration_since(self.changed) < SHARPEN;
        Some(sent + if sharpening { self.step * 3 / 2 } else { IDLE.max(self.step) })
    }

    /// Quanto esperar por um quadro novo: até a hora da repetição, no máximo um passo.
    pub fn wait(&self, now: Instant) -> Duration {
        self.repeat_at().map_or(self.step, |at| at.saturating_duration_since(now).min(self.step))
    }

    /// Um quadro saiu em `now`; `new`: a tela tinha mudado.
    pub fn sent(&mut self, now: Instant, new: bool) {
        self.sent = Some(now);
        if new {
            self.changed = now;
        }
        // Depois de uma pausa o ritmo recomeça daqui, sem uma rajada para compensar.
        self.due = (self.due + self.step).max(now + self.step / 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Quantos quadros saem em 10 s de uma tela que muda `hz` vezes por segundo, e a maior espera.
    fn run(hz: u32, fps: u32) -> (u32, Duration) {
        let start = Instant::now();
        let mut pace = Pace::new(fps, start);
        let (mut frames, mut worst, mut last) = (0, Duration::ZERO, start);
        let mut pending: Option<Instant> = None;
        for tick in 1..=10 * hz {
            let arrived = start + Duration::from_secs(1) / hz * tick;
            // O que esperava a vez sai antes de este chegar, se a vez dele chegou.
            if let Some(waiting) = pending
                && pace.open_at() < arrived
            {
                let now = pace.open_at().max(waiting);
                worst = worst.max(now - waiting);
                assert!(now >= last);
                last = now;
                pace.sent(now, true);
                frames += 1;
            }
            pending = Some(arrived);
        }
        (frames, worst)
    }

    #[test]
    fn a_changed_frame_leaves_at_once_and_the_fps_still_holds() {
        // Monitor do mesmo fps: nada espera, e nenhum quadro cai.
        let (frames, worst) = run(60, 60);
        assert!((598..=600).contains(&frames), "{frames}");
        assert!(worst < Duration::from_millis(1), "{worst:?}");
        for (hz, fps) in [(75, 60), (144, 60), (165, 60), (240, 60), (60, 30), (144, 30)] {
            let (frames, worst) = run(hz, fps);
            let target = fps * 10;
            assert!(frames.abs_diff(target) <= target / 50, "{hz} Hz em {fps} fps: {frames}");
            // Só espera quem chega antes da vez, e nunca mais que o intervalo entre dois quadros da
            // tela: aí já chegou outro mais novo.
            assert!(worst <= Duration::from_secs(1) / hz, "{hz} Hz em {fps} fps: {worst:?}");
        }
        // Uma tela mais lenta que o fps manda tudo, na hora.
        assert_eq!(run(24, 60), (239, Duration::ZERO));
    }

    #[test]
    fn a_still_screen_sharpens_and_then_rests() {
        let start = Instant::now();
        let mut pace = Pace::new(60, start);
        pace.sent(start, true);
        let mut repeats = 0;
        while let Some(now) = pace.repeat_at().filter(|at| *at < start + Duration::from_secs(2)) {
            pace.sent(now, false);
            repeats += 1;
            // Parada ou não, uma mudança sai logo.
            assert!(pace.open_at() <= now + pace.step());
        }
        // Uns 20 no primeiro meio segundo, e 10 por segundo depois.
        assert!((30..=40).contains(&repeats), "{repeats}");
    }

    /// A janela minimizada: sem o primeiro quadro, a captura dorme um passo por vez, em vez de girar
    /// sem parar atrás de uma repetição que não existe.
    #[test]
    fn without_a_first_frame_the_capture_sleeps() {
        let start = Instant::now();
        let mut pace = Pace::new(60, start);
        let later = start + Duration::from_secs(5);
        assert_eq!(pace.repeat_at(), None);
        assert_eq!(pace.wait(later), pace.step());
        // Com um quadro, vale a hora da repetição.
        pace.sent(later, true);
        assert_eq!(pace.wait(later), pace.step());
        assert_eq!(pace.wait(later + pace.step()), pace.step() / 2);
        assert_eq!(pace.wait(later + pace.step() * 2), Duration::ZERO);
    }
}
