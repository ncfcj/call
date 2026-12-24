//! O atraso da tela, etapa por etapa (`.scratch/atraso-da-tela`). Quem transmite manda, em cada
//! quadro, a hora da captura e quanto levou até ele sair ([`Shots`]); quem assiste completa com o
//! que aconteceu do lado de cá ([`Trip`]) quando o quadro sobe para a placa. As horas dos dois PCs
//! se comparam pelo [`Relogio`] comum do Nexus.
//!
//! O resumo (a mediana e o p95 de cada etapa) vai para o log a cada 30 s, e o atraso do último
//! segundo aparece ao lado do nome de quem transmite. O monitor ainda leva até um quadro para
//! mostrar a imagem, e isso não dá para medir daqui.

use std::{
    collections::VecDeque,
    fmt::Write as _,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use nexus_cliente::Relogio;
use nexus_video::{Carimbo, Codificado};

/// De quanto em quanto tempo o resumo vai para o log.
const REPORT: Duration = Duration::from_secs(30);
/// O número na tela muda uma vez por segundo, para dar para ler.
const REFRESH: Duration = Duration::from_secs(1);
/// Sem quadro novo por mais que isto, o número some.
const STALE: Duration = Duration::from_secs(3);

fn micros(d: Duration) -> u32 {
    u32::try_from(d.as_micros()).unwrap_or(u32::MAX)
}

/// Os tempos de `N` etapas, em microssegundos, desde o último resumo.
struct Stages<const N: usize> {
    names: [&'static str; N],
    samples: [Vec<u32>; N],
    since: Instant,
}

impl<const N: usize> Stages<N> {
    fn new(names: [&'static str; N]) -> Self {
        Self { names, samples: std::array::from_fn(|_| Vec::new()), since: Instant::now() }
    }

    /// Guarda um quadro e devolve o resumo quando chega a hora dele.
    fn add(&mut self, frame: [u32; N], now: Instant) -> Option<String> {
        for (samples, value) in self.samples.iter_mut().zip(frame) {
            samples.push(value);
        }
        if now.duration_since(self.since) < REPORT {
            return None;
        }
        self.since = now;
        let mut line = format!("{} quadros, mediana/p95 em ms:", self.samples[0].len());
        for (i, (name, samples)) in self.names.iter().zip(&mut self.samples).enumerate() {
            samples.sort_unstable();
            let at = |percent: usize| f64::from(samples[(samples.len() - 1) * percent / 100]) / 1e3;
            let comma = if i == 0 { "" } else { "," };
            let _ = write!(line, "{comma} {name} {:.1}/{:.1}", at(50), at(95));
            samples.clear();
        }
        Some(line)
    }
}

/// Um quadro que entrou no codificador.
#[derive(Debug, Clone, Copy)]
struct Shot {
    captured: Instant,
    began: Instant,
}

/// Os quadros que entraram no codificador e ainda não saíram.
#[derive(Default)]
struct Inside(VecDeque<Shot>);

impl Inside {
    /// Depois de codificar o quadro `shot`: de que quadro é a saída, se houve uma.
    fn finished(&mut self, shot: Shot, coded: Codificado) -> Option<Shot> {
        if coded.entrou {
            self.0.push_back(shot);
        }
        let mut out = None;
        while self.0.len() > coded.na_fila as usize {
            out = self.0.pop_front();
        }
        out
    }
}

/// O lado de quem transmite: sabe de que captura é cada quadro que sai do codificador (o de
/// hardware pode entregar um mais velho que o que acabou de entrar) e escreve o [`Carimbo`] dele.
pub struct Shots {
    clock: Relogio,
    inside: Inside,
    stages: Stages<2>,
}

impl Shots {
    pub fn new(clock: Relogio) -> Self {
        let stages = Stages::new(["captura", "codificação"]);
        Self { clock, inside: Inside::default(), stages }
    }

    /// Depois de codificar o quadro capturado em `captured` (de `began` até agora), escreve o carimbo da saída do codificador no começo de `packet` (vazio até aqui), se ela
    /// não veio vazia. Sem o relógio comum ainda, o quadro vai sem carimbo.
    pub fn stamp(
        &mut self,
        captured: Instant,
        began: Instant,
        coded: Codificado,
        empty: bool,
        packet: &mut Vec<u8>,
    ) {
        let shot = self.inside.finished(Shot { captured, began }, coded);
        let Some(shot) = shot.filter(|_| !empty) else { return };
        let now = Instant::now();
        let capture = micros(shot.began.saturating_duration_since(shot.captured));
        let encode = micros(now.saturating_duration_since(shot.began));
        if let Some(line) = self.stages.add([capture, encode], now) {
            log::info!("atraso da sua tela: {line}");
        }
        if let Some(hora) = self.clock.hora(shot.captured) {
            Carimbo { hora, capturar: capture, codificar: encode }.escrever(packet);
        }
    }
}

/// As vezes em que a imagem parou, pela conta do W3C (`freezeCount`): um intervalo entre quadros de 3
/// vezes a média ou da média mais 150 ms, o que for maior. Tela parada não conta, porque quem
/// transmite repete a imagem 10 vezes por segundo.
#[derive(Default)]
struct Freezes {
    last: Option<Instant>,
    /// A média dos últimos 30 intervalos, mais ou menos.
    usual: Option<Duration>,
    count: u32,
    total: Duration,
    longest: Duration,
}

impl Freezes {
    fn frame(&mut self, now: Instant) {
        let Some(last) = self.last.replace(now) else { return };
        let gap = now.saturating_duration_since(last);
        let usual = *self.usual.get_or_insert(gap);
        if gap >= (usual * 3).max(usual + Duration::from_millis(150)) {
            self.count += 1;
            self.total += gap;
            self.longest = self.longest.max(gap);
        }
        self.usual = Some((usual * 29 + gap) / 30);
    }

    /// O resumo desde o último.
    fn report(&mut self) -> String {
        let (count, total) = (std::mem::take(&mut self.count), std::mem::take(&mut self.total));
        let longest = std::mem::take(&mut self.longest);
        format!(
            "{count} congelamentos, {} ms ao todo, o maior de {} ms",
            total.as_millis(),
            longest.as_millis()
        )
    }
}

/// O lado de quem assiste: junta as etapas de cada quadro desenhado.
pub struct Latency {
    clock: Relogio,
    seen: Mutex<Seen>,
}

struct Seen {
    stages: Stages<7>,
    freezes: Freezes,
    /// Os atrasos deste segundo, e desde quando.
    recent: Vec<u32>,
    since: Instant,
    /// O número da tela (em ms) e quando ele foi feito.
    shown: Option<(u32, Instant)>,
}

impl Latency {
    pub fn new(clock: Relogio) -> Arc<Self> {
        let stages = Stages::new([
            "total",
            "captura",
            "codificação",
            "rede",
            "espera",
            "decodificação",
            "desenho",
        ]);
        let seen = Seen {
            stages,
            freezes: Freezes::default(),
            recent: Vec::new(),
            since: Instant::now(),
            shown: None,
        };
        Arc::new(Self { clock, seen: Mutex::new(seen) })
    }

    /// O atraso do último segundo, da captura até a placa de vídeo, em milissegundos. `None` se
    /// não dá para saber: quem transmite ou o Nexus são de uma versão antiga, ou nada chega.
    pub fn now_ms(&self) -> Option<u32> {
        let (ms, when) = self.seen.lock().ok()?.shown?;
        (when.elapsed() < STALE).then_some(ms)
    }

    fn drawn(&self, trip: &Trip, now: Instant) {
        let (Some(arrived), Some(end)) = (self.clock.hora(trip.arrived), self.clock.hora(now))
        else {
            return;
        };
        let stamp = trip.stamp;
        // O relógio comum pode errar um pouco: nada fica negativo.
        let until = |to: u64, from: u64| u32::try_from(to.saturating_sub(from)).unwrap_or(u32::MAX);
        let sent = stamp.hora + u64::from(stamp.capturar) + u64::from(stamp.codificar);
        let total = until(end, stamp.hora);
        let frame = [
            total,
            stamp.capturar,
            stamp.codificar,
            until(arrived, sent),
            micros(trip.complete.saturating_duration_since(trip.arrived)),
            micros(trip.decoded.saturating_duration_since(trip.complete)),
            micros(now.saturating_duration_since(trip.decoded)),
        ];
        let Ok(mut seen) = self.seen.lock() else { return };
        seen.recent.push(total);
        if now.duration_since(seen.since) >= REFRESH {
            let mut recent = std::mem::take(&mut seen.recent);
            recent.sort_unstable();
            seen.shown = Some(((recent[recent.len() / 2] + 500) / 1000, now));
            seen.since = now;
        }
        if let Some(line) = seen.stages.add(frame, now) {
            let error = self.clock.erro().map_or(0.0, |e| e.as_secs_f64() * 1e3);
            let freezes = seen.freezes.report();
            log::info!(
                "atraso da tela assistida: {line} (o relógio pode errar {error:.1} ms); {freezes}"
            );
        }
    }
}

/// O caminho de um quadro do lado de quem assiste, até ser desenhado.
pub struct Trip {
    latency: Arc<Latency>,
    stamp: Carimbo,
    /// O primeiro pacote dele chegou.
    arrived: Instant,
    /// O último pacote chegou, e o quadro foi para a fila do decodificador.
    complete: Instant,
    decoded: Instant,
}

impl Trip {
    /// O quadro `data` acabou de ser decodificado. `None` se ele não traz a hora da captura.
    pub fn decoded(
        latency: &Arc<Latency>,
        data: &[u8],
        arrived: Instant,
        complete: Instant,
    ) -> Option<Self> {
        let decoded = Instant::now();
        if let Ok(mut seen) = latency.seen.lock() {
            seen.freezes.frame(decoded);
        }
        let stamp = Carimbo::ler(data)?;
        Some(Self { latency: latency.clone(), stamp, arrived, complete, decoded })
    }

    /// O quadro subiu para a placa de vídeo.
    pub fn drawn(self) {
        self.latency.drawn(&self, Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn the_report_has_the_median_and_p95_and_starts_over() {
        let mut stages = Stages::new(["rede", "desenho"]);
        let start = stages.since;
        for n in 1..=100u32 {
            assert_eq!(stages.add([n * 1000, 500], start + MS * n), None);
        }
        let line = stages.add([101_000, 500], start + REPORT).unwrap();
        assert_eq!(line, "101 quadros, mediana/p95 em ms: rede 51.0/96.0, desenho 0.5/0.5");
        assert_eq!(stages.add([1, 1], start + REPORT + MS), None);
        assert_eq!(stages.samples[0].len(), 1);
    }

    #[test]
    fn a_freeze_is_a_gap_far_from_the_usual() {
        let mut freezes = Freezes::default();
        let mut now = Instant::now();
        let mut wait = |ms: u32, times: u32, freezes: &mut Freezes| {
            for _ in 0..times {
                now += MS * ms;
                freezes.frame(now);
            }
        };
        wait(16, 60, &mut freezes);
        // Tela parada: a imagem vai de novo a cada 100 ms.
        wait(100, 60, &mut freezes);
        assert_eq!(freezes.report(), "0 congelamentos, 0 ms ao todo, o maior de 0 ms");
        wait(16, 90, &mut freezes);
        wait(400, 1, &mut freezes);
        wait(16, 60, &mut freezes);
        wait(1000, 1, &mut freezes);
        assert_eq!(freezes.report(), "2 congelamentos, 1400 ms ao todo, o maior de 1000 ms");
        assert_eq!(freezes.report(), "0 congelamentos, 0 ms ao todo, o maior de 0 ms");
    }

    #[test]
    fn each_output_gets_the_capture_it_came_from() {
        let mut inside = Inside::default();
        let start = Instant::now();
        let coded = |entrou, na_fila| Codificado { chave: false, entrou, na_fila };
        let mut turn = |n: u32, entrou, na_fila| {
            let at = start + MS * n;
            let shot = Shot { captured: at, began: at };
            inside.finished(shot, coded(entrou, na_fila)).map(|s| s.captured - start)
        };
        // O codificador que devolve na hora.
        assert_eq!(turn(0, true, 0), Some(Duration::ZERO));
        // O que segura um quadro: a saída passa a ser a do anterior.
        assert_eq!(turn(1, true, 1), None);
        assert_eq!(turn(2, true, 1), Some(MS));
        // Recusou o quadro 3, mas entregou o 2.
        assert_eq!(turn(3, false, 0), Some(MS * 2));
        // Trocou para o que devolve na hora, com um lá dentro: vale o mais novo.
        assert_eq!(turn(4, true, 1), None);
        assert_eq!(turn(5, true, 0), Some(MS * 5));
    }
}
