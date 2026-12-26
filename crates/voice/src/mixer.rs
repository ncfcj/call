//! As filas de quem fala e da tela assistida, somadas na saída.

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

use nexus_cliente::ParticipanteId;

use crate::{FRAME, RATE};

/// Quanto juntar do som da tela antes de começar a tocar: segura a variação de chegada da rede.
const PREFILL: usize = FRAME * 3;
/// O menos e o mais que a voz de alguém junta antes de tocar; entre os dois, a rede decide.
///
/// Medido em 24/12 numa rede simulada (20 min de fala com pausas em cada uma), contra os 60 ms fixos
/// de antes. As falhas são por minuto de fala, e o atraso é a média do que a fila acrescenta:
///
/// | rede                        | 60 ms fixos      | de 40 a 160 ms     |
/// |-----------------------------|------------------|--------------------|
/// | cabo                        | 0 falha, 50 ms   | 0 falha, 30 ms     |
/// | Wi-Fi bom                   | 1,1 falha, 50 ms | 0,7 falha, 58 ms   |
/// | 4G, engasgos de 40 a 120 ms | 21 falhas, 78 ms | 1,4 falha, 134 ms  |
/// | Wi-Fi ruim, de 60 a 180 ms  | 16 falhas, 88 ms | 4,1 falhas, 153 ms |
const VOICE_PREFILL: (usize, usize) = (FRAME * 2, FRAME * 8);
/// Por quanto tempo um atraso conta para a espera da voz.
const LATE_MEMORY: Duration = Duration::from_secs(20);
/// Até quando um pacote que chega na hora mostra que os anteriores se atrasaram.
const LATE_WINDOW: Duration = Duration::from_secs(1);
/// Mais que isso na fila de alguém, o mais velho sai (a voz atrasou demais).
const MAX_QUEUE: usize = FRAME * 15;
/// De quanto em quanto tempo de som ver se a fila de alguém tem mais do que precisa. Depois de um
/// engasgo da rede, o que se atrasou chega de uma vez e a fila fica grande: um som contínuo (o da
/// tela) seguia até 300 ms atrás da imagem até o fim. O que sobrou por esse tempo todo não faz falta;
/// numa rede que engasga mais vezes que isso, a fila seca de novo antes, e a folga fica.
const SPARE_CHECK: usize = RATE as usize * 10;
/// A emenda quando a fila encurta: 10 ms de um trecho no outro, para não estalar.
const SPLICE: usize = FRAME / 2;
/// Quanto do corte do limitador resta de uma amostra para a outra: o volume volta em uns 0,2 s.
const RELEASE: f32 = 0.9999;
/// Quantos sons do quadro de áudios tocam ao mesmo tempo: o seguinte toma o lugar do mais antigo.
const MOST_SOUNDS: usize = 3;

/// As filas de cada um, somadas na saída.
#[derive(Default)]
pub struct Mixer {
    /// A voz de cada um (mono), e como ela chega.
    queues: HashMap<ParticipanteId, (Queue<1>, Arrivals)>,
    /// O volume da voz de cada um; quem não está aqui, 1.0.
    pub gains: HashMap<ParticipanteId, f32>,
    /// O som da tela assistida (estéreo), com volume próprio.
    screen: HashMap<ParticipanteId, Queue<2>>,
    pub screen_gains: HashMap<ParticipanteId, f32>,
    pub board: Board,
    pub music: Music,
    /// Quanto o limitador tira do volume agora: 0 não mexe.
    cut: f32,
}

/// Os sons do quadro de áudios que estão tocando (mono, em [`RATE`]).
pub struct Board {
    /// Do mais antigo ao mais novo, cada um com a próxima amostra dele.
    sounds: VecDeque<(Arc<[f32]>, usize)>,
    pub gain: f32,
}

impl Default for Board {
    fn default() -> Self {
        Self { sounds: VecDeque::new(), gain: 1.0 }
    }
}

impl Board {
    /// Começa a tocar `samples`, por cima dos outros.
    pub fn play(&mut self, samples: Arc<[f32]>) {
        // O que acabou sai aqui, e não no `next`: a thread do áudio não devolve memória.
        self.sounds.retain(|(samples, at)| *at < samples.len());
        if self.sounds.len() == MOST_SOUNDS {
            self.sounds.pop_front();
        }
        self.sounds.push_back((samples, 0));
    }

    fn next(&mut self) -> f32 {
        let mut sum = 0.0;
        for (samples, at) in &mut self.sounds {
            if let Some(sample) = samples.get(*at) {
                sum += sample;
                *at += 1;
            }
        }
        sum * self.gain
    }
}

/// A música da sala: o trecho já decodificado, em estéreo intercalado. Quem a enche conta o ponto da
/// faixa pelo que ainda falta tocar daqui.
pub struct Music {
    samples: VecDeque<f32>,
    playing: bool,
    /// De 0 a 1: sobe ao tocar e desce ao pausar, para não estalar.
    fade: f32,
    pub gain: f32,
}

impl Default for Music {
    fn default() -> Self {
        Self { samples: VecDeque::new(), playing: false, fade: 0.0, gain: 1.0 }
    }
}

impl Music {
    /// Quanto falta tocar do que já chegou, em ms.
    pub fn queued_ms(&self) -> usize {
        self.samples.len() / 2 * 1000 / RATE as usize
    }

    /// Toca, a partir de onde a fila está.
    pub fn play(&mut self) {
        self.playing = true;
    }

    /// Para, sem perder a fila.
    pub fn pause(&mut self) {
        self.playing = false;
    }

    /// Esquece a fila: o que vier é de outro ponto ou de outra faixa.
    pub fn clear(&mut self) {
        self.samples.clear();
        self.fade = 0.0;
    }

    pub fn push(&mut self, samples: &[f32]) {
        self.samples.extend(samples);
    }

    fn next(&mut self) -> [f32; 2] {
        #[allow(clippy::cast_precision_loss)]
        let step = 1.0 / SPLICE as f32;
        self.fade = (self.fade + if self.playing { step } else { -step }).clamp(0.0, 1.0);
        if self.fade == 0.0 || self.samples.len() < 2 {
            return [0.0; 2];
        }
        let volume = self.fade * self.gain;
        std::array::from_fn(|_| self.samples.pop_front().unwrap_or_default() * volume)
    }
}

/// O quanto a voz de alguém chega fora de hora, para saber quanto juntar antes de tocar.
///
/// O relógio da voz não anda no silêncio: uma pausa e um engasgo da rede começam iguais, com a
/// chegada se afastando do relógio. Só no engasgo ela volta, com os pacotes seguintes chegando na
/// hora. O atraso de um pacote é o quanto ela voltou depois dele.
struct Arrivals {
    start: Instant,
    /// A chegada menos o relógio da voz, em amostras, no último [`LATE_WINDOW`].
    recent: VecDeque<(Instant, i64)>,
    /// Os atrasos dos últimos [`LATE_MEMORY`], em amostras.
    late: VecDeque<(Instant, i64)>,
}

impl Arrivals {
    fn new(start: Instant) -> Self {
        Self { start, recent: VecDeque::new(), late: VecDeque::new() }
    }

    /// Chegou o som que começa em `tempo`; devolve quanto juntar antes de tocar.
    fn arrived(&mut self, tempo: u64, now: Instant) -> usize {
        let forget = |list: &mut VecDeque<(Instant, i64)>, after: Duration| {
            while list.front().is_some_and(|(at, _)| now.duration_since(*at) >= after) {
                list.pop_front();
            }
        };
        forget(&mut self.recent, LATE_WINDOW);
        forget(&mut self.late, LATE_MEMORY);
        let elapsed = now.duration_since(self.start).as_micros() * u128::from(RATE) / 1_000_000;
        let lag = i64::try_from(elapsed).unwrap_or(i64::MAX).saturating_sub_unsigned(tempo);
        let late = self.recent.iter().map(|(_, before)| before.saturating_sub(lag)).max();
        self.recent.push_back((now, lag));
        if let Some(late) = late.filter(|late| late.is_positive()) {
            self.late.push_back((now, late));
        }
        let worst = self.late.iter().map(|(_, late)| *late).max().unwrap_or(0);
        let worst = usize::try_from(worst).unwrap_or(0).min(VOICE_PREFILL.1);
        (FRAME + worst.next_multiple_of(FRAME)).clamp(VOICE_PREFILL.0, VOICE_PREFILL.1)
    }
}

/// O som de alguém esperando a vez de tocar, em `N` canais intercalados.
struct Queue<const N: usize> {
    samples: VecDeque<f32>,
    /// Quanto juntar antes de tocar.
    prefill: usize,
    /// Juntou o `prefill` e está tocando; esvaziou, junta de novo.
    playing: bool,
    /// Quanto chegou desde a última olhada na sobra, e o menos que a fila teve nesse tempo.
    arrived: usize,
    floor: usize,
}

impl<const N: usize> Queue<N> {
    fn new(prefill: usize) -> Self {
        Self { samples: VecDeque::new(), prefill, playing: false, arrived: 0, floor: 0 }
    }

    fn push(&mut self, samples: &[f32]) {
        self.floor = self.floor.min(self.samples.len() / N);
        self.samples.extend(samples);
        self.arrived += samples.len() / N;
        if self.arrived >= SPARE_CHECK {
            // O normal é restar o `prefill` menos o quadro que acabou de chegar.
            let spare = self.floor.saturating_sub(self.prefill - FRAME);
            if spare >= FRAME {
                self.shorten(spare);
            }
            self.watch();
        }
        let excess = self.samples.len().saturating_sub(MAX_QUEUE * N);
        self.samples.drain(..excess);
    }

    /// Recomeça a conta da sobra.
    fn watch(&mut self) {
        self.arrived = 0;
        self.floor = usize::MAX;
    }

    /// Pula `spare` quadros de som, passando de um trecho ao outro aos poucos.
    fn shorten(&mut self, spare: usize) {
        let skip = spare * N;
        if self.samples.len() < skip + SPLICE * N {
            return;
        }
        for i in 0..SPLICE * N {
            #[allow(clippy::cast_precision_loss)] // até 480
            let new = (i / N) as f32 / SPLICE as f32;
            self.samples[i + skip] = self.samples[i] * (1.0 - new) + self.samples[i + skip] * new;
        }
        self.samples.drain(..skip);
        log::info!(
            "voz nova: um som estava {} ms atrasado à toa, e pulou",
            spare * 1000 / RATE as usize
        );
    }

    /// A próxima amostra de cada canal; `None` enquanto junta o começo.
    fn next(&mut self) -> Option<[f32; N]> {
        if !self.playing {
            if self.samples.len() < self.prefill * N {
                return None;
            }
            self.playing = true;
            self.watch();
        }
        if self.samples.len() < N {
            self.playing = false;
            return None;
        }
        Some(std::array::from_fn(|_| self.samples.pop_front().unwrap_or_default()))
    }
}

impl Mixer {
    /// `id` saiu da sala: o som que faltava tocar dele se vai junto.
    pub fn left(&mut self, id: ParticipanteId) {
        self.queues.remove(&id);
        self.screen.remove(&id);
    }

    /// Só o som da tela de `who` continua (ou de ninguém).
    pub fn keep_screen(&mut self, who: Option<ParticipanteId>) {
        self.screen.retain(|id, _| Some(*id) == who);
    }

    /// A voz de `from` que chegou `now`, de um pacote no horário `tempo` do relógio dela.
    pub fn push(&mut self, from: ParticipanteId, samples: &[f32], tempo: u64, now: Instant) {
        let (queue, arrivals) = self
            .queues
            .entry(from)
            .or_insert_with(|| (Queue::new(VOICE_PREFILL.0), Arrivals::new(now)));
        // Os quadros recuperados deviam ter chegado antes do pacote que os trouxe.
        let recovered = samples.len().saturating_sub(FRAME) as u64;
        let prefill = arrivals.arrived(tempo.saturating_sub(recovered), now);
        if prefill != queue.prefill {
            log::info!(
                "voz nova: a voz de {} espera {} ms",
                from.0,
                prefill * 1000 / RATE as usize
            );
            queue.prefill = prefill;
        }
        queue.push(samples);
    }

    /// O som da tela de `from` (estéreo intercalado). A espera dele é fixa: ele acompanha a imagem,
    /// que mostra sempre o quadro mais novo.
    pub fn push_screen(&mut self, from: ParticipanteId, samples: &[f32]) {
        self.screen.entry(from).or_insert_with(|| Queue::new(PREFILL)).push(samples);
    }

    /// O próximo par (esquerda, direita) da mistura: a voz no meio, e o som da tela e a música em
    /// estéreo.
    pub fn next_stereo(&mut self) -> (f32, f32) {
        let (mut left, mut right) = (0.0, 0.0);
        for (id, (queue, _)) in &mut self.queues {
            if let Some([voice]) = queue.next() {
                let voice = voice * self.gains.get(id).copied().unwrap_or(1.0);
                left += voice;
                right += voice;
            }
        }
        for (id, queue) in &mut self.screen {
            if let Some([l, r]) = queue.next() {
                let gain = self.screen_gains.get(id).copied().unwrap_or(1.0);
                left += l * gain;
                right += r * gain;
            }
        }
        let board = self.board.next();
        let [l, r] = self.music.next();
        self.limit(left + board + l, right + board + r)
    }

    /// Abaixa tudo por um instante quando a soma passa do máximo (um jogo alto e alguém falando), em
    /// vez de cortar o topo da onda, que sai rachado.
    fn limit(&mut self, left: f32, right: f32) -> (f32, f32) {
        let peak = left.abs().max(right.abs());
        self.cut = (self.cut * RELEASE).max(1.0 - 1.0 / peak.max(1.0));
        let gain = 1.0 - self.cut;
        ((left * gain).clamp(-1.0, 1.0), (right * gain).clamp(-1.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::tone;

    /// Tira uma amostra da mistura; a voz sai igual dos dois lados.
    fn next(mixer: &mut Mixer) -> f32 {
        mixer.next_stereo().0
    }

    #[test]
    fn a_voice_waits_40_ms_then_plays_and_waits_again_when_it_runs_dry() {
        let (id, now) = (ParticipanteId(1), Instant::now());
        let mut mixer = Mixer::default();
        mixer.push(id, &[0.1; FRAME], 0, now);
        assert!(next(&mut mixer).abs() < f32::EPSILON, "20 ms ainda não toca");
        mixer.push(id, &[0.1; FRAME], 960, now + PACKET);
        assert!((next(&mut mixer) - 0.1).abs() < 1e-6, "com 40 ms, toca");
        for _ in 1..FRAME * 2 {
            next(&mut mixer);
        }
        assert!(next(&mut mixer).abs() < f32::EPSILON, "esvaziou: silêncio");
        mixer.push(id, &[0.1; FRAME], 1920, now + PACKET * 2);
        assert!(next(&mut mixer).abs() < f32::EPSILON, "e junta de novo antes de tocar");
    }

    #[test]
    fn skipping_ahead_crosses_from_one_stretch_to_the_other() {
        #[allow(clippy::cast_precision_loss)]
        let old: Vec<f32> = (0..(FRAME + SPLICE) * 2).map(|i| i as f32).collect();
        let queue =
            |len: usize| Queue::<2> { samples: old[..len].to_vec().into(), ..Queue::new(PREFILL) };
        let mut short = queue(old.len() - 1);
        short.shorten(FRAME);
        assert_eq!(short.samples.len(), old.len() - 1, "sem o bastante para emendar, não mexe");
        let mut full = queue(old.len());
        full.shorten(FRAME);
        assert_eq!(full.samples.len(), 960, "10 ms, estéreo");
        for (i, got) in full.samples.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let want = i as f32 + (i / 2) as f32 / 480.0 * (FRAME * 2) as f32;
            assert!((got - want).abs() < 0.01, "{i}: {got}, e não {want}");
        }
    }

    #[test]
    fn a_stereo_queue_plays_all_it_has_and_waits_again() {
        let mut queue = Queue::<2>::new(3);
        queue.push(&[0.1; 5]);
        assert_eq!(queue.next(), None, "falta uma amostra");
        queue.push(&[0.1]);
        for _ in 0..3 {
            assert_eq!(queue.next(), Some([0.1; 2]));
        }
        assert_eq!(queue.next(), None);
        queue.push(&[0.1; 2]);
        assert_eq!(queue.next(), None, "esvaziou, junta de novo");
    }

    #[test]
    fn who_leaves_goes_silent_and_only_the_watched_screen_stays() {
        let (a, b) = (ParticipanteId(1), ParticipanteId(2));
        let filled = || {
            let mut mixer = Mixer::default();
            mixer.push(a, &[0.1; PREFILL], 0, Instant::now());
            mixer.push_screen(a, &[0.2; PREFILL * 2]);
            mixer.push_screen(b, &[0.4; PREFILL * 2]);
            mixer
        };
        let plays = |mut mixer: Mixer| (next(&mut mixer) * 10.0).round();
        assert_eq!(plays(filled()), 7.0);
        let mut mixer = filled();
        mixer.left(a);
        assert_eq!(plays(mixer), 4.0);
        let mut mixer = filled();
        mixer.keep_screen(Some(a));
        assert_eq!(plays(mixer), 3.0, "a voz não é a tela");
        let mut mixer = filled();
        mixer.keep_screen(None);
        assert_eq!(plays(mixer), 1.0);
    }

    /// Um pacote de voz.
    const PACKET: Duration = Duration::from_millis(20);

    /// Quanto juntar da voz, em ms, depois de `packets` pacotes que chegam na hora.
    fn on_time(arrivals: &mut Arrivals, tempo: &mut u64, now: &mut Instant, packets: u32) -> usize {
        let mut prefill = 0;
        for _ in 0..packets {
            *now += PACKET;
            prefill = arrivals.arrived(*tempo, *now);
            *tempo += FRAME as u64;
        }
        prefill * 1000 / RATE as usize
    }

    #[test]
    fn the_voice_waits_more_only_while_the_network_chokes() {
        let mut now = Instant::now();
        let (mut arrivals, mut tempo) = (Arrivals::new(now), 0);
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 50), 40);
        // 90 ms sem chegar nada, e os quatro que faltavam de uma vez.
        now += Duration::from_millis(90);
        for _ in 0..4 {
            arrivals.arrived(tempo, now);
            tempo += FRAME as u64;
        }
        now -= Duration::from_millis(10);
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 1), 100, "cobre o engasgo");
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 900), 100, "e lembra dele");
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 200), 40, "20 s depois, esquece");
    }

    #[test]
    fn a_pause_in_the_speech_is_not_a_late_packet() {
        let mut now = Instant::now();
        let (mut arrivals, mut tempo) = (Arrivals::new(now), 0);
        for pause in [30, 100, 300, 700, 5000] {
            assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 50), 40, "antes de {pause}");
            now += Duration::from_millis(pause);
        }
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 50), 40);
    }

    #[test]
    fn a_frame_recovered_from_the_next_packet_counts_as_late() {
        let (id, start) = (ParticipanteId(1), Instant::now());
        let mut mixer = Mixer::default();
        let mut push = |packet: u32, frames: usize| {
            let samples = vec![0.1; FRAME * frames];
            // O segundo chega 5 ms depois da hora, com o que faltava.
            let late = Duration::from_millis(if frames > 1 { 5 } else { 0 });
            mixer.push(id, &samples, u64::from(packet) * 960, start + PACKET * packet + late);
            mixer.queues[&id].0.prefill
        };
        assert_eq!(push(0, 1), FRAME * 2);
        push(2, 2);
        assert_eq!(push(3, 1), FRAME * 3);
    }

    #[test]
    fn the_board_joins_the_mix_with_its_volume_and_ends_alone() {
        let mut mixer = Mixer::default();
        mixer.board.play([0.4, 0.2].into());
        assert_eq!(mixer.next_stereo(), (0.4, 0.4));
        mixer.board.gain = 0.5;
        assert_eq!(mixer.next_stereo(), (0.1, 0.1));
        assert_eq!(mixer.next_stereo(), (0.0, 0.0), "acabou");
    }

    #[test]
    fn the_fourth_sound_takes_the_place_of_the_oldest() {
        let mut board = Board::default();
        board.play([0.01; 4].into());
        board.play([0.5].into());
        board.next();
        board.play([0.02; 3].into());
        board.play([0.04; 3].into());
        assert!((board.next() - 0.07).abs() < 1e-6, "o que acabou é que dá o lugar");
        board.play([0.08; 2].into());
        assert!((board.next() - 0.14).abs() < 1e-6, "saiu o de 0,01");
    }

    #[test]
    fn the_music_fades_in_and_out_and_a_pause_keeps_the_queue() {
        let mut mixer = Mixer::default();
        mixer.music.push(&[0.4, -0.2].repeat(RATE as usize / 10));
        assert_eq!(mixer.music.queued_ms(), 100);
        assert_eq!(mixer.next_stereo(), (0.0, 0.0), "ainda não mandaram tocar");
        assert_eq!(mixer.music.queued_ms(), 100);

        mixer.music.gain = 0.5;
        mixer.music.play();
        let (first, _) = mixer.next_stereo();
        assert!(first > 0.0 && first < 0.001, "começa baixinho: {first}");
        for _ in 1..FRAME {
            mixer.next_stereo();
        }
        let (l, r) = mixer.next_stereo();
        assert!((l - 0.2).abs() < 1e-6 && (r + 0.1).abs() < 1e-6, "{l} {r}");

        mixer.music.pause();
        assert!(mixer.next_stereo().0 > 0.19, "não corta de uma vez");
        for _ in 0..FRAME {
            mixer.next_stereo();
        }
        let left = mixer.music.queued_ms();
        assert!((68..=70).contains(&left), "20 ms tocando e 10 parando: {left}");
        assert_eq!(mixer.next_stereo(), (0.0, 0.0));
        assert_eq!(mixer.music.queued_ms(), left);

        mixer.music.play();
        mixer.music.clear();
        assert_eq!((mixer.next_stereo(), mixer.music.queued_ms()), ((0.0, 0.0), 0));
    }

    #[test]
    fn the_mix_sums_with_each_volume() {
        let (a, b) = (ParticipanteId(1), ParticipanteId(2));
        let mut mixer = Mixer::default();
        mixer.gains.insert(b, 0.5);
        mixer.push(a, &[0.2; PREFILL], 0, Instant::now());
        mixer.push(b, &[0.2; PREFILL], 0, Instant::now());
        assert!((next(&mut mixer) - 0.3).abs() < 1e-6);
    }

    /// Um jogo no máximo e uma voz: a onda abaixa inteira, sem perder o topo, e o volume volta.
    #[test]
    fn a_loud_mix_turns_down_instead_of_clipping() {
        let mut mixer = Mixer::default();
        let wave: Vec<f32> = tone(440.0).concat().iter().map(|s| s * 1.6 / 0.3).collect();
        let out: Vec<f32> = wave.iter().map(|s| mixer.limit(*s, 0.0).0).collect();
        let worst = wave.iter().zip(&out).skip(FRAME);
        let worst = worst.map(|(w, o)| (w / 1.6 - o).abs()).fold(0.0, f32::max);
        assert!(worst < 0.02, "a onda mudou de forma: {worst}");
        assert_eq!(Mixer::default().limit(2.0, 1.0), (1.0, 0.5), "os dois lados abaixam juntos");
        for _ in 0..RATE {
            mixer.limit(0.5, 0.5);
        }
        assert!(
            (mixer.limit(0.5, 0.5).0 - 0.5).abs() < 0.01,
            "um segundo depois, o volume é o de antes"
        );
    }

    /// Toca `packets` pacotes de 20 ms que chegam na hora; devolve quanto resta na fila, em ms.
    fn play(mixer: &mut Mixer, id: ParticipanteId, packets: usize) -> usize {
        for _ in 0..packets {
            mixer.push_screen(id, &[0.1; FRAME * 2]);
            for _ in 0..FRAME {
                let (l, _) = mixer.next_stereo();
                assert!((l - 0.1).abs() < 1e-3, "o som não falha: {l}");
            }
        }
        mixer.screen[&id].samples.len() / 2 * 1000 / RATE as usize
    }

    #[test]
    fn the_screen_sound_catches_up_after_the_network_chokes() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push_screen(id, &[0.1; FRAME * 4]);
        assert_eq!(play(&mut mixer, id, 50), 40, "no normal, espera 40 ms");
        // 300 ms sem chegar nada, e tudo de uma vez.
        for _ in 0..FRAME * 15 {
            mixer.next_stereo();
        }
        mixer.push_screen(id, &[0.1; FRAME * 2 * 14]);
        assert_eq!(play(&mut mixer, id, 50), 280, "atrasado");
        assert_eq!(play(&mut mixer, id, 500), 40, "10 s depois, de volta ao normal");
    }

    #[test]
    fn a_network_that_keeps_choking_keeps_the_slack() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push_screen(id, &[0.1; FRAME * 2 * 14]);
        for _ in 0..5 {
            assert_eq!(play(&mut mixer, id, 250), 280);
            // Mais um engasgo, de 240 ms: a folga o cobre, e o som não falha.
            for _ in 0..FRAME * 12 {
                assert!(mixer.next_stereo().0 > 0.0);
            }
            mixer.push_screen(id, &[0.1; FRAME * 2 * 12]);
        }
    }

    #[test]
    fn the_screen_sound_plays_in_stereo_with_its_own_volume() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.gains.insert(id, 0.0);
        mixer.screen_gains.insert(id, 0.5);
        mixer.push(id, &[0.4; PREFILL], 0, Instant::now());
        // Esquerda 0,2 e direita -0,2: o estéreo não vira mono no caminho.
        let stereo: Vec<f32> = (0..PREFILL).flat_map(|_| [0.2, -0.2]).collect();
        mixer.push_screen(id, &stereo);
        let (l, r) = mixer.next_stereo();
        assert!((l - 0.1).abs() < 1e-6 && (r + 0.1).abs() < 1e-6, "{l} {r}");
        // Voz a 100% e tela muda: só a voz, igual nos dois lados.
        mixer.gains.insert(id, 1.0);
        mixer.screen_gains.insert(id, 0.0);
        let (l, r) = mixer.next_stereo();
        assert!((l - 0.4).abs() < 1e-6 && (r - 0.4).abs() < 1e-6, "{l} {r}");
    }

    #[test]
    fn a_late_voice_drops_the_oldest() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push(id, &vec![0.1; MAX_QUEUE], 0, Instant::now());
        mixer.push(id, &[0.2; FRAME], 960, Instant::now());
        let queue = &mixer.queues[&id].0;
        assert_eq!(queue.samples.len(), MAX_QUEUE);
        assert!((queue.samples.back().unwrap() - 0.2).abs() < f32::EPSILON);
    }
}
