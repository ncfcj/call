//! Mede o RNNoise e o DeepFilterNet fora da chamada (issue 01 de `.scratch/cancelamento-de-ruido`).
//!
//! Lê `amostras/voz.wav` (a voz limpa) e cada `amostras/ruido-*.wav` (gravações de ruído), soma
//! três ruídos gerados aqui (ventilador, teclado e batidas), mistura cada um com a voz a
//! [`SNR_DB`] e passa cada mistura pelos filtros em quadros de 10 ms, um por vez, como a thread de
//! áudio faria. Escreve as saídas em `saida/`, para ouvir, e imprime a tabela em Markdown.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use deep_filter_rt::tract::DfTract;
use ndarray::Array2;
use nnnoiseless::DenoiseState;

const RATE: u32 = 48_000;
/// 10 ms a 48 kHz: o quadro do WebRTC, do RNNoise e do DeepFilterNet.
const FRAME: usize = 480;
/// Voz 5 dB acima do ruído: uma sala barulhenta, mas ainda inteligível.
const SNR_DB: f32 = 5.0;
/// Um quadro da voz limpa abaixo disto (-50 dBFS) é pausa: lá só tem ruído.
const PAUSE_RMS: f32 = 0.003_16;

type Filter = Box<dyn FnMut(&[f32], &mut [f32])>;

fn filters() -> Vec<(&'static str, Filter)> {
    vec![
        ("sem filtro", Box::new(|i: &[f32], o: &mut [f32]| o.copy_from_slice(i))),
        ("RNNoise", rnnoise()),
        ("DeepFilterNet", deepfilter()),
    ]
}

fn rnnoise() -> Filter {
    let mut state = DenoiseState::new();
    let (mut inp, mut out) = ([0.0_f32; FRAME], [0.0_f32; FRAME]);
    Box::new(move |i, o| {
        // O RNNoise trabalha na escala do i16.
        for (d, s) in inp.iter_mut().zip(i) {
            *d = s * 32_768.0;
        }
        state.process_frame(&mut out, &inp);
        for (d, s) in o.iter_mut().zip(&out) {
            *d = s / 32_768.0;
        }
    })
}

fn deepfilter() -> Filter {
    let mut df = DfTract::default();
    assert_eq!((df.sr, df.hop_size, df.ch), (RATE as usize, FRAME, 1));
    let mut inp = Array2::<f32>::zeros((1, FRAME));
    let mut out = Array2::<f32>::zeros((1, FRAME));
    Box::new(move |i, o| {
        inp.row_mut(0).as_slice_mut().expect("contíguo").copy_from_slice(i);
        df.process(inp.view(), out.view_mut()).expect("o DeepFilterNet falhou");
        o.copy_from_slice(out.row(0).as_slice().expect("contíguo"));
    })
}

/// A saída e o tempo de cada quadro, em ms.
fn run(filter: &mut Filter, input: &[f32]) -> (Vec<f32>, Vec<f64>) {
    let mut out = vec![0.0; input.len()];
    let mut times = Vec::with_capacity(input.len() / FRAME);
    for (i, o) in input.chunks_exact(FRAME).zip(out.chunks_exact_mut(FRAME)) {
        let start = Instant::now();
        filter(i, o);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    (out, times)
}

fn dot(a: &[f32], b: &[f32]) -> f64 {
    a.iter().zip(b).map(|(x, y)| f64::from(*x) * f64::from(*y)).sum()
}

/// O atraso da saída em relação à voz, em amostras (até 100 ms): o pico da correlação.
fn delay(out: &[f32], clean: &[f32]) -> usize {
    let corr = |lag: usize| dot(&out[lag..], clean);
    let coarse = (0..=4800).step_by(24).max_by(|a, b| corr(*a).total_cmp(&corr(*b))).unwrap();
    (coarse.saturating_sub(24)..=coarse + 24).max_by(|a, b| corr(*a).total_cmp(&corr(*b))).unwrap()
}

/// SI-SDR em dB: quanto de `est` é a voz `reference` (numa escala qualquer) e quanto é o resto,
/// ruído ou distorção. Maior é melhor.
fn si_sdr(est: &[f32], reference: &[f32]) -> f64 {
    let alpha = dot(est, reference) / dot(reference, reference);
    let (mut target, mut rest) = (0.0, 0.0);
    for (e, r) in est.iter().zip(reference) {
        let t = alpha * f64::from(*r);
        target += t * t;
        rest += (f64::from(*e) - t).powi(2);
    }
    10.0 * (target / rest.max(1e-12)).log10()
}

/// Quanto o ruído baixou nas pausas da voz, em dB (negativo é menos ruído).
fn pause_drop(out: &[f32], input: &[f32], clean: &[f32]) -> Option<f64> {
    let (mut before, mut after) = (0.0, 0.0);
    for ((c, i), o) in clean.chunks(FRAME).zip(input.chunks(FRAME)).zip(out.chunks(FRAME)) {
        if rms(c) < PAUSE_RMS {
            before += dot(i, i);
            after += dot(o, o);
        }
    }
    (before > 1e-9).then(|| 10.0 * (after.max(1e-12) / before).log10())
}

fn rms(x: &[f32]) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let n = x.len().max(1) as f64;
    (dot(x, x) / n).sqrt() as f32
}

/// `noise` repetido até o tamanho da voz, com o volume para dar [`SNR_DB`].
fn mix(voice: &[f32], noise: &[f32]) -> Vec<f32> {
    let gain = rms(voice) / (rms(noise).max(1e-9) * 10_f32.powf(SNR_DB / 20.0));
    let mut out: Vec<f32> =
        voice.iter().zip(noise.iter().cycle()).map(|(v, n)| v + gain * n).collect();
    let peak = out.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    if peak > 0.99 {
        out.iter_mut().for_each(|s| *s *= 0.99 / peak);
    }
    out
}

/// Gerador fixo: as mesmas amostras a cada rodada.
struct Rng(u64);

impl Rng {
    fn white(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        #[allow(clippy::cast_precision_loss)]
        let unit = (self.0 >> 40) as f32 / (1_u64 << 24) as f32;
        unit * 2.0 - 1.0
    }

    /// Um intervalo em amostras entre `lo` e `hi` segundos.
    fn gap(&mut self, lo: f32, hi: f32) -> usize {
        ((lo + (hi - lo) * (self.white() * 0.5 + 0.5)) * RATE as f32) as usize
    }
}

/// Ruído constante e grave, com um zumbido de 100 Hz: ventilador ou ar-condicionado.
fn fan(len: usize) -> Vec<f32> {
    let mut rng = Rng(1);
    let mut low = 0.0;
    (0..len)
        .map(|i| {
            low = low * 0.97 + rng.white() * 0.03;
            let hum = (std::f32::consts::TAU * 100.0 * i as f32 / RATE as f32).sin();
            low * 4.0 + 0.1 * hum + 0.02 * rng.white()
        })
        .collect()
}

/// Estalos curtos e agudos a cada 100 a 300 ms: digitação.
fn keyboard(len: usize) -> Vec<f32> {
    bursts(len, 2, (0.1, 0.3), 0.02, |rng, t, prev| {
        let x = rng.white() * (-t / 0.004).exp();
        x - prev // tira o grave: o estalo fica seco
    })
}

/// Batidas graves e fortes a cada 0,6 a 1,2 s: porta, mesa, latido curto.
fn knocks(len: usize) -> Vec<f32> {
    bursts(len, 3, (0.6, 1.2), 0.12, |rng, t, _| {
        let tone = (std::f32::consts::TAU * 150.0 * t).sin();
        (0.7 * tone + 0.3 * rng.white()) * (-t / 0.03).exp()
    })
}

fn bursts(
    len: usize,
    seed: u64,
    (lo, hi): (f32, f32),
    secs: f32,
    shape: impl Fn(&mut Rng, f32, f32) -> f32,
) -> Vec<f32> {
    let mut rng = Rng(seed);
    let mut out = vec![0.0; len];
    let mut at = rng.gap(lo, hi);
    let size = (secs * RATE as f32) as usize;
    while at < len {
        let mut prev = 0.0;
        for i in 0..size.min(len - at) {
            let x = shape(&mut rng, i as f32 / RATE as f32, prev);
            prev = x;
            out[at + i] = x;
        }
        at += rng.gap(lo, hi);
    }
    out
}

fn read(path: &Path) -> Vec<f32> {
    let mut reader =
        hound::WavReader::open(path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    let spec = reader.spec();
    assert_eq!(spec.sample_rate, RATE, "{}: precisa ser 48 kHz", path.display());
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().map(Result::unwrap).collect(),
        hound::SampleFormat::Int => {
            let scale = (1_i64 << (spec.bits_per_sample - 1)) as f32;
            reader.samples::<i32>().map(|s| s.unwrap() as f32 / scale).collect()
        }
    };
    let ch = usize::from(spec.channels);
    samples.chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect()
}

fn write(path: &Path, samples: &[f32]) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).expect("escrever o wav");
    for s in samples {
        w.write_sample((s.clamp(-1.0, 1.0) * 32_767.0) as i16).expect("escrever o wav");
    }
    w.finalize().expect("escrever o wav");
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "amostras".into()));
    let out_dir = dir.join("saida");
    fs::create_dir_all(&out_dir).expect("criar a pasta de saída");
    let mut voice = read(&dir.join("voz.wav"));
    voice.truncate(voice.len() / FRAME * FRAME);
    let len = voice.len();

    let mut scenes: Vec<(String, Vec<f32>)> = vec![
        ("voz limpa".into(), voice.clone()),
        ("ventilador".into(), mix(&voice, &fan(len))),
        ("teclado".into(), mix(&voice, &keyboard(len))),
        ("batidas".into(), mix(&voice, &knocks(len))),
    ];
    let mut extra: Vec<_> = fs::read_dir(&dir)
        .expect("ler a pasta")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("ruido-") && name.ends_with(".wav")
        })
        .collect();
    extra.sort();
    for path in extra {
        let name =
            path.file_stem().unwrap().to_string_lossy().trim_start_matches("ruido-").to_owned();
        scenes.push((name, mix(&voice, &read(&path))));
    }

    let secs = len as f64 / f64::from(RATE);
    println!(
        "Voz de {secs:.1} s, ruído a {SNR_DB} dB, quadros de 10 ms. CPU: {}.\n",
        std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "?".into())
    );
    println!(
        "| Cenário | Filtro | CPU (1 núcleo) | Quadro p99 | Pior quadro | Atraso | SI-SDR | Ruído nas pausas |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- | --- |");
    for (scene, input) in &scenes {
        write(&out_dir.join(format!("{scene} - entrada.wav")), input);
        for (name, mut filter) in filters() {
            let (out, mut times) = run(&mut filter, input);
            let total: f64 = times.iter().sum();
            times.sort_by(f64::total_cmp);
            let lag = delay(&out, &voice);
            let aligned = &out[lag..];
            let sdr = si_sdr(aligned, &voice[..aligned.len()]);
            let pauses = pause_drop(aligned, &input[..aligned.len()], &voice[..aligned.len()])
                .filter(|_| scene != "voz limpa")
                .map_or("–".into(), |db| format!("{db:+.1} dB"));
            println!(
                "| {scene} | {name} | {:.2}% | {:.3} ms | {:.3} ms | {:.0} ms | {sdr:.1} dB | {pauses} |",
                total / (secs * 1000.0) * 100.0,
                percentile(&times, 0.99),
                times.last().copied().unwrap_or(0.0),
                lag as f64 / 48.0,
            );
            if name != "sem filtro" {
                write(&out_dir.join(format!("{scene} - {name}.wav")), &out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_and_si_sdr_find_a_shifted_copy() {
        let clean = keyboard(48_000);
        let mut late = vec![0.0; 480];
        late.extend_from_slice(&clean);
        assert_eq!(delay(&late, &clean), 480);
        assert!(si_sdr(&clean, &clean) > 100.0);
        assert!(si_sdr(&mix(&clean, &fan(48_000)), &clean) < 6.0);
    }

    #[test]
    fn mix_hits_the_target_snr() {
        let voice: Vec<f32> = knocks(48_000).iter().map(|s| s * 0.2).collect();
        let noisy = mix(&voice, &fan(48_000));
        let noise: Vec<f32> = noisy.iter().zip(&voice).map(|(m, v)| m - v).collect();
        let snr = 20.0 * (rms(&voice) / rms(&noise)).log10();
        assert!((snr - SNR_DB).abs() < 0.1, "{snr}");
    }
}
