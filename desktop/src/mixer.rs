//! A mistura do que você ouve na chamada: a voz de cada um e o som da tela assistida, cada qual na
//! sua fila, somados em estéreo a 48 kHz.

use std::collections::{HashMap, VecDeque};

use nexus_cliente::ParticipanteId;

/// 1 ms a 48 kHz.
const MS: usize = 48;
/// Quanto juntar de alguém antes de começar a tocar: segura a variação de chegada da rede.
const PREFILL: usize = 60 * MS;
/// Mais que isso na fila de alguém, o mais velho sai (o som atrasou demais).
const MAX_QUEUE: usize = 300 * MS;
/// De quanto em quanto tempo rever se a fila tem folga demais.
const REVIEW: usize = 2000 * MS;
/// Uma fila que não baixou disto entre duas revisões só atrasa o som: a rede não precisou dela. É o
/// que sobra de um engasgo, ou de o relógio de quem manda andar mais rápido que o da caixa de som.
const SLACK: usize = 80 * MS;
/// A folga depois do corte: a mesma de quem acabou de começar a tocar.
const KEEP: usize = 40 * MS;
/// A emenda do corte: um som some enquanto o outro aparece, sem estalo.
const SPLICE: usize = 10 * MS;
/// O limitador volta ao volume normal com esta constante de tempo.
const RELEASE: f32 = 200.0 * MS as f32;

/// As filas de cada um, somadas na saída.
pub struct Mixer {
    /// A voz de cada um (mono).
    voices: HashMap<ParticipanteId, Queue<1>>,
    /// O volume da voz de cada um; quem não está aqui, 1.0.
    pub gains: HashMap<ParticipanteId, f32>,
    /// O som da tela assistida (estéreo intercalado), com volume próprio.
    screens: HashMap<ParticipanteId, Queue<2>>,
    pub screen_gains: HashMap<ParticipanteId, f32>,
    /// O quanto o limitador deixa passar agora: 1.0, tudo.
    limit: f32,
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            voices: HashMap::new(),
            gains: HashMap::new(),
            screens: HashMap::new(),
            screen_gains: HashMap::new(),
            limit: 1.0,
        }
    }
}

impl Mixer {
    /// A voz de `from` (mono).
    pub fn push(&mut self, from: ParticipanteId, samples: &[f32]) {
        self.voices.entry(from).or_default().push(samples);
    }

    /// O som da tela de `from` (estéreo intercalado), com as mesmas regras da voz.
    pub fn push_screen(&mut self, from: ParticipanteId, samples: &[f32]) {
        self.screens.entry(from).or_default().push(samples);
    }

    /// Só o som da tela de `who` continua: você trocou de tela, ou parou de assistir.
    pub fn only_screen(&mut self, who: Option<ParticipanteId>) {
        self.screens.retain(|id, _| Some(*id) == who);
    }

    /// `who` saiu da sala.
    pub fn remove(&mut self, who: ParticipanteId) {
        self.voices.remove(&who);
        self.screens.remove(&who);
    }

    /// O próximo par (esquerda, direita) da mistura: a voz no meio e o som da tela em estéreo.
    pub fn next_stereo(&mut self) -> (f32, f32) {
        let (mut left, mut right) = (0.0, 0.0);
        for (id, queue) in &mut self.voices {
            if let Some([s]) = queue.pop() {
                let s = s * self.gains.get(id).copied().unwrap_or(1.0);
                left += s;
                right += s;
            }
        }
        for (id, queue) in &mut self.screens {
            if let Some([l, r]) = queue.pop() {
                let gain = self.screen_gains.get(id).copied().unwrap_or(1.0);
                left += l * gain;
                right += r * gain;
            }
        }
        // Um jogo alto somado a uma voz passa do máximo da placa de som. Cortar a onda ali distorce:
        // o volume de tudo baixa na hora, o bastante para caber, e volta aos poucos.
        let peak = left.abs().max(right.abs());
        self.limit += (1.0 - self.limit) / RELEASE;
        if peak * self.limit > 1.0 {
            self.limit = 1.0 / peak;
        }
        ((left * self.limit).clamp(-1.0, 1.0), (right * self.limit).clamp(-1.0, 1.0))
    }
}

/// O som de alguém esperando a vez, em `N` canais intercalados.
struct Queue<const N: usize> {
    samples: VecDeque<f32>,
    /// Juntou o [`PREFILL`] e está tocando; esvaziou, junta de novo.
    playing: bool,
    /// O menor tamanho da fila desde a última revisão, e há quanto ela foi.
    low: usize,
    played: usize,
}

impl<const N: usize> Default for Queue<N> {
    fn default() -> Self {
        Self { samples: VecDeque::new(), playing: false, low: usize::MAX, played: 0 }
    }
}

impl<const N: usize> Queue<N> {
    fn push(&mut self, samples: &[f32]) {
        self.samples.extend(samples);
        let excess = self.samples.len().saturating_sub(MAX_QUEUE * N);
        self.samples.drain(..excess);
    }

    /// A próxima amostra de cada canal, ou `None` se não há o que tocar.
    fn pop(&mut self) -> Option<[f32; N]> {
        let waiting = self.samples.len() / N;
        let enough = if self.playing { 1 } else { PREFILL };
        if waiting < enough {
            *self = Self { samples: std::mem::take(&mut self.samples), ..Self::default() };
            return None;
        }
        self.playing = true;
        self.low = self.low.min(waiting);
        self.played += 1;
        if self.played == REVIEW {
            if self.low > SLACK {
                self.skip(self.low - KEEP);
            }
            (self.low, self.played) = (usize::MAX, 0);
        }
        let mut out = [0.0; N];
        for (out, sample) in out.iter_mut().zip(self.samples.drain(..N)) {
            *out = sample;
        }
        Some(out)
    }

    /// Pula `cut` amostras de cada canal, emendando o som de antes com o de depois. A fila tem mais
    /// que `cut + SPLICE`.
    fn skip(&mut self, cut: usize) {
        for i in 0..SPLICE * N {
            #[allow(clippy::cast_precision_loss)] // até 960
            let t = (i / N) as f32 / SPLICE as f32;
            self.samples[i + cut * N] = self.samples[i] * (1.0 - t) + self.samples[i + cut * N] * t;
        }
        self.samples.drain(..cut * N);
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    const ID: ParticipanteId = ParticipanteId(1);
    /// Um pacote: 20 ms.
    const FRAME: usize = 20 * MS;

    #[test]
    fn a_voice_waits_60_ms_then_plays_and_waits_again_when_it_runs_dry() {
        let mut mixer = Mixer::default();
        mixer.push(ID, &[0.1; FRAME * 2]);
        assert_eq!(mixer.next_stereo(), (0.0, 0.0), "40 ms ainda não toca");
        mixer.push(ID, &[0.1; FRAME]);
        for _ in 0..PREFILL {
            assert_eq!(mixer.next_stereo(), (0.1, 0.1), "com 60 ms, toca");
        }
        assert_eq!(mixer.next_stereo(), (0.0, 0.0), "esvaziou: silêncio");
        mixer.push(ID, &[0.1; FRAME]);
        assert_eq!(mixer.next_stereo(), (0.0, 0.0), "e junta de novo antes de tocar");
    }

    #[test]
    fn the_screen_sound_plays_in_stereo_with_its_own_volume() {
        let mut mixer = Mixer::default();
        mixer.gains.insert(ID, 0.0);
        mixer.screen_gains.insert(ID, 0.5);
        mixer.push(ID, &[0.4; PREFILL]);
        // Esquerda 0,2 e direita -0,2: o estéreo não vira mono no caminho.
        let stereo: Vec<f32> = (0..PREFILL).flat_map(|_| [0.2, -0.2]).collect();
        mixer.push_screen(ID, &stereo);
        assert_eq!(mixer.next_stereo(), (0.1, -0.1));
        // Voz a 100% e tela muda: só a voz, igual nos dois lados.
        mixer.gains.insert(ID, 1.0);
        mixer.screen_gains.insert(ID, 0.0);
        assert_eq!(mixer.next_stereo(), (0.4, 0.4));
        // Outra pessoa, com o volume dela.
        mixer.gains.insert(ParticipanteId(2), 0.5);
        mixer.push(ParticipanteId(2), &[0.2; PREFILL]);
        assert_eq!(mixer.next_stereo(), (0.5, 0.5));
        mixer.remove(ParticipanteId(2));
        mixer.screen_gains.insert(ID, 0.5);
        mixer.only_screen(Some(ID));
        assert_eq!(mixer.next_stereo(), (0.5, 0.3), "a mesma tela segue");
        mixer.only_screen(None);
        assert_eq!(mixer.next_stereo(), (0.4, 0.4), "parou de assistir");
        mixer.remove(ID);
        assert_eq!(mixer.next_stereo(), (0.0, 0.0), "saiu da sala");
    }

    #[test]
    fn a_late_voice_drops_the_oldest() {
        let mut mixer = Mixer::default();
        mixer.push(ID, &[0.1; MAX_QUEUE]);
        mixer.push(ID, &[0.2; FRAME]);
        let samples = &mixer.voices[&ID].samples;
        assert_eq!((samples.len(), samples.back()), (MAX_QUEUE, Some(&0.2)));
    }

    /// O som contínuo da tela, um pacote a cada 20 ms do relógio de quem manda, que anda `rate` vezes
    /// o da caixa de som, com a rede parada nos passos `held` (de 10 ms; depois chega tudo junto).
    /// Devolve o atraso da fila no fim, em ms, e o maior salto entre duas amostras tocadas.
    fn listen(seconds: usize, rate: f64, held: std::ops::Range<usize>) -> (usize, f32) {
        let mut mixer = Mixer::default();
        let (mut due, mut sent) = (0.0, 0usize);
        let (mut last, mut jump) = (0.0f32, 0.0f32);
        for step in 0..seconds * 100 {
            due += rate / 2.0;
            #[allow(clippy::cast_precision_loss)]
            while !held.contains(&step) && (sent as f64) < due {
                // 437 Hz: o corte nunca cai no mesmo ponto da onda.
                let at = |i: usize| ((sent * FRAME + i) * 437 % 48_000) as f32 / 48_000.0 * TAU;
                let tone: Vec<f32> = (0..FRAME).flat_map(|i| [0.5 * at(i).sin(); 2]).collect();
                mixer.push_screen(ID, &tone);
                sent += 1;
            }
            for _ in 0..10 * MS {
                let (now, _) = mixer.next_stereo();
                // Fora da falta de som, que cala de repente.
                if now != 0.0 && last != 0.0 {
                    jump = jump.max((now - last).abs());
                }
                last = now;
            }
        }
        (mixer.screens[&ID].samples.len() / (2 * MS), jump)
    }

    #[test]
    fn the_sound_catches_up_after_the_network_stops_for_a_moment() {
        let (calm, step) = listen(6, 1.0, 0..0);
        assert!(calm <= 60, "{calm} ms sem engasgo");
        let (late, jump) = listen(6, 1.0, 200..230);
        assert!(late <= 80, "{late} ms de atraso 3 s depois de um engasgo de 300 ms");
        assert!(jump < step * 3.0, "estalo na emenda: {jump}, e o tom anda {step}");
    }

    #[test]
    fn a_faster_clock_on_the_other_side_does_not_pile_up_sound() {
        // 0,5% mais rápido, para um minuto valer por muitos com um relógio de verdade.
        let (late, _) = listen(60, 1.005, 0..0);
        assert!(late <= 120, "{late} ms");
    }

    #[test]
    fn a_loud_mix_is_turned_down_instead_of_clipped() {
        const LONG: usize = 280 * MS;
        let mut mixer = Mixer::default();
        #[allow(clippy::cast_precision_loss)]
        let tone = |hz: f32, i: usize| (i as f32 * hz * TAU / 48_000.0).sin();
        let game: Vec<f32> = (0..LONG).flat_map(|i| [0.9 * tone(500.0, i); 2]).collect();
        let voice: Vec<f32> = (0..LONG).map(|i| 0.6 * tone(300.0, i)).collect();
        mixer.push_screen(ID, &game);
        mixer.push(ID, &voice);
        let played: Vec<f32> = (0..LONG).map(|_| mixer.next_stereo().0).collect();
        assert!(played.iter().all(|s| s.abs() <= 1.0));
        // A distorção: o que sobra (em energia) tirando o som original em qualquer volume.
        let whole: Vec<f32> =
            voice.iter().zip(game.iter().step_by(2)).map(|(v, g)| v + g).collect();
        let cut: Vec<f32> = whole.iter().map(|s| s.clamp(-1.0, 1.0)).collect();
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        let distortion =
            |out: &[f32]| 1.0 - dot(out, &whole).powi(2) / (dot(out, out) * dot(&whole, &whole));
        let (now, clipped) = (distortion(&played), distortion(&cut));
        assert!(now < clipped / 10.0, "{now} com o limitador, {clipped} cortando");
        // Sem passar do máximo, nada muda.
        let mut quiet = Mixer::default();
        quiet.push(ID, &voice);
        assert!(voice.iter().all(|s| quiet.next_stereo().0.to_bits() == s.to_bits()));
    }
}
