//! Medições da skill `rust-performatico`: cada número marcado como [medido] nos capítulos sai daqui.
//!
//! Não faz parte do workspace. Para rodar, na raiz do repositório:
//!
//! ```text
//! rustc --edition 2024 -C opt-level=3 -C codegen-units=1 -o /tmp/medir .claude/skills/rust-performatico/medicoes/medir.rs
//! /tmp/medir
//! ```
//!
//! São microbenchmarks: mostram a ordem de grandeza de um efeito, não o ganho no aplicativo.
//! Cada caso roda várias vezes e o resultado é a mediana.

use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::fs::File;
use std::hash::{BuildHasher, BuildHasherDefault, Hasher};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const RODADAS: usize = 15;

/// Mede `f` algumas vezes, descarta o aquecimento e devolve a mediana.
fn mediana(mut f: impl FnMut()) -> Duration {
    f();
    let mut tempos: Vec<Duration> = (0..RODADAS)
        .map(|_| {
            let inicio = Instant::now();
            f();
            inicio.elapsed()
        })
        .collect();
    tempos.sort_unstable();
    tempos[RODADAS / 2]
}

fn mostra(nome: &str, tempo: Duration, base: Duration) {
    println!(
        "  {nome:<46} {:>10.3} ms   {:>6.2}x",
        tempo.as_secs_f64() * 1e3,
        tempo.as_secs_f64() / base.as_secs_f64()
    );
}

/// xorshift: números pseudoaleatórios sem dependência.
struct Sorteio(u64);

impl Sorteio {
    fn proximo(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn embaralha<T>(&mut self, itens: &mut [T]) {
        for i in (1..itens.len()).rev() {
            let j = (self.proximo() % (i as u64 + 1)) as usize;
            itens.swap(i, j);
        }
    }
}

fn ordem_de_acesso() {
    println!("\n1. Ordem de acesso: somar 32 Mi de u32 (128 MiB)");
    const N: usize = 32 << 20;
    let dados: Vec<u32> = (0..N as u32).collect();
    let em_ordem: Vec<u32> = (0..N as u32).collect();
    let mut embaralhada = em_ordem.clone();
    Sorteio(0x9E37_79B9).embaralha(&mut embaralhada);
    let soma = |ordem: &[u32]| -> u64 { ordem.iter().map(|&i| u64::from(dados[i as usize])).sum() };
    let a = mediana(|| {
        black_box(soma(black_box(&em_ordem)));
    });
    let b = mediana(|| {
        black_box(soma(black_box(&embaralhada)));
    });
    mostra("índices em ordem", a, a);
    mostra("mesmos índices embaralhados", b, a);
}

#[derive(Clone)]
struct Particula {
    x: f32,
    _frio: [f32; 15],
}

fn aos_e_soa() {
    println!("\n2. Um campo de 4 bytes num struct de 64: 1 Mi de itens");
    const N: usize = 1 << 20;
    let aos = vec![Particula { x: 1.0, _frio: [0.0; 15] }; N];
    let soa = vec![1.0f32; N];
    let a = mediana(|| {
        let mut m = 0.0f32;
        for p in black_box(&aos) {
            m = m.max(p.x);
        }
        black_box(m);
    });
    let b = mediana(|| {
        let mut m = 0.0f32;
        for x in black_box(&soa) {
            m = m.max(*x);
        }
        black_box(m);
    });
    mostra("vetor só do campo (SoA)", b, b);
    mostra("vetor de structs (AoS)", a, b);
}

fn alocacao() {
    println!("\n3. Alocação: 100 mil listas de 100 u32");
    let monta = |v: &mut Vec<u32>| {
        for i in 0..100u32 {
            v.push(black_box(i));
        }
        black_box(v.len());
    };
    let a = mediana(|| {
        for _ in 0..100_000 {
            let mut v = Vec::new();
            monta(&mut v);
        }
    });
    let b = mediana(|| {
        for _ in 0..100_000 {
            let mut v = Vec::with_capacity(100);
            monta(&mut v);
        }
    });
    let mut reusado = Vec::with_capacity(100);
    let c = mediana(|| {
        for _ in 0..100_000 {
            reusado.clear();
            monta(&mut reusado);
        }
    });
    mostra("reusar com clear()", c, c);
    mostra("Vec::with_capacity(100) por volta", b, c);
    mostra("Vec::new() crescendo por volta", a, c);
}

fn soma_de_floats() {
    println!("\n4. Soma de 64 Ki f32, 200 vezes");
    let v = vec![0.5f32; 64 << 10];
    let repete = |f: fn(&[f32]) -> f32| {
        mediana(|| {
            for _ in 0..200 {
                black_box(f(black_box(&v)));
            }
        })
    };
    let a = repete(|v| v.iter().sum());
    let b = repete(|v| v.iter().fold(0.0, |s: f32, x| s.algebraic_add(*x)));
    let c = repete(|v| {
        let (blocos, resto) = v.as_chunks::<16>();
        let mut faixas = [0.0f32; 16];
        for bloco in blocos {
            for (f, x) in faixas.iter_mut().zip(bloco) {
                *f += x;
            }
        }
        faixas.iter().sum::<f32>() + resto.iter().sum::<f32>()
    });
    mostra("iter().sum()", a, a);
    mostra("algebraic_add", b, a);
    mostra("16 acumuladores com as_chunks", c, a);
}

#[inline(never)]
fn mistura_indices(a: &[i16], b: &[i16], saida: &mut [i16], n: usize) {
    for i in 0..n {
        saida[i] = a[i].saturating_add(b[i]);
    }
}

#[inline(never)]
fn mistura_fatias(a: &[i16], b: &[i16], saida: &mut [i16], n: usize) {
    let (a, b, saida) = (&a[..n], &b[..n], &mut saida[..n]);
    for i in 0..n {
        saida[i] = a[i].saturating_add(b[i]);
    }
}

#[inline(never)]
fn mistura_zip(a: &[i16], b: &[i16], saida: &mut [i16], n: usize) {
    for ((s, a), b) in saida[..n].iter_mut().zip(&a[..n]).zip(&b[..n]) {
        *s = a.saturating_add(*b);
    }
}

fn limites() {
    println!("\n5. Checagem de limites: misturar 48 mil amostras i16, 500 vezes");
    let n = 48_000;
    let (a, b, mut s) = (vec![1i16; n], vec![2i16; n], vec![0i16; n]);
    let mut roda = |f: fn(&[i16], &[i16], &mut [i16], usize)| {
        mediana(|| {
            for _ in 0..500 {
                f(black_box(&a), black_box(&b), black_box(&mut s), black_box(n));
            }
        })
    };
    let x = roda(mistura_indices);
    let y = roda(mistura_fatias);
    let z = roda(mistura_zip);
    mostra("iteradores com zip", z, z);
    mostra("fatiar antes do laço", y, z);
    mostra("indexar com n solto", x, z);
}

#[repr(align(128))]
struct Isolado(AtomicU64);

fn contadores() {
    let nucleos = thread::available_parallelism().map_or(4, |n| n.get()).min(4);
    println!("\n6. {nucleos} threads, 2 milhões de incrementos cada");
    const N: u64 = 2_000_000;
    let em_threads = |f: &(dyn Fn(usize) + Sync)| {
        mediana(|| {
            thread::scope(|s| {
                for t in 0..nucleos {
                    s.spawn(move || f(t));
                }
            });
        })
    };
    let local = Mutex::new(0u64);
    let a = em_threads(&|_| {
        let mut soma = 0u64;
        for i in 0..N {
            soma = black_box(soma + (i & 1));
        }
        *local.lock().unwrap() += soma;
    });
    let isolados: Vec<Isolado> = (0..nucleos).map(|_| Isolado(AtomicU64::new(0))).collect();
    let b = em_threads(&|t| {
        for _ in 0..N {
            isolados[t].0.fetch_add(1, Ordering::Relaxed);
        }
    });
    let juntos: Vec<AtomicU64> = (0..nucleos).map(|_| AtomicU64::new(0)).collect();
    let c = em_threads(&|t| {
        for _ in 0..N {
            juntos[t].fetch_add(1, Ordering::Relaxed);
        }
    });
    let unico = AtomicU64::new(0);
    let d = em_threads(&|_| {
        for _ in 0..N {
            unico.fetch_add(1, Ordering::Relaxed);
        }
    });
    let trava = Mutex::new(0u64);
    let e = em_threads(&|_| {
        for _ in 0..N {
            *trava.lock().unwrap() += 1;
        }
    });
    mostra("soma local, junta no fim", a, a);
    mostra("um atômico por thread, linhas separadas", b, a);
    mostra("um atômico por thread, mesma linha", c, a);
    mostra("um atômico só para todos", d, a);
    mostra("Mutex a cada incremento", e, a);
}

/// Multiplicação e rotação, no espírito do FxHash. Só para chaves de confiança.
#[derive(Default)]
struct Rapido(u64);

impl Hasher for Rapido {
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0 ^ n).wrapping_mul(0xf135_7aea_2e62_a9c5);
    }
}

fn mapas() {
    println!("\n7. Um milhão de buscas num HashMap<u64, u64> de 1.000 entradas");
    fn roda<S: BuildHasher + Default>() -> Duration {
        let mut m: HashMap<u64, u64, S> = HashMap::default();
        for i in 0..1000 {
            m.insert(i * 7, i);
        }
        mediana(|| {
            let mut soma = 0u64;
            for i in 0..1_000_000u64 {
                soma = soma.wrapping_add(m[&((i % 1000) * 7)]);
            }
            black_box(soma);
        })
    }
    let a = roda::<BuildHasherDefault<Rapido>>();
    let b = roda::<RandomState>();
    mostra("hasher simples (só chave de confiança)", a, a);
    mostra("SipHash, o padrão", b, a);
}

fn desvios() {
    println!("\n8. Desvio imprevisível: 4 Mi de u32, escolher por comparação");
    let mut sorteio = Sorteio(42);
    let baguncado: Vec<u32> = (0..4 << 20).map(|_| sorteio.proximo() as u32 & 0xFF).collect();
    let mut ordenado = baguncado.clone();
    ordenado.sort_unstable();
    // O `black_box` no ramo impede o compilador de trocar o `if` por instrução sem desvio.
    let com_if = |v: &[u32]| {
        let mut s = 0u64;
        for &x in v {
            if x >= 128 {
                s = black_box(s + u64::from(x));
            }
        }
        s
    };
    let sem_desvio = |v: &[u32]| {
        let mut s = 0u64;
        for &x in v {
            s = black_box(s + u64::from(x) * u64::from(x >= 128));
        }
        s
    };
    let a = mediana(|| {
        black_box(com_if(black_box(&ordenado)));
    });
    let b = mediana(|| {
        black_box(com_if(black_box(&baguncado)));
    });
    let c = mediana(|| {
        black_box(sem_desvio(black_box(&baguncado)));
    });
    mostra("if, dados ordenados", a, a);
    mostra("if, dados aleatórios", b, a);
    mostra("sem desvio, dados aleatórios", c, a);
}

trait Efeito {
    fn aplica(&self, x: f32) -> f32;
}
struct Ganho(f32);
impl Efeito for Ganho {
    fn aplica(&self, x: f32) -> f32 {
        x * self.0
    }
}

fn despacho() {
    println!("\n9. Despacho: aplicar um ganho em 48 mil amostras, 500 vezes");
    fn estatico<E: Efeito>(e: &E, v: &mut [f32]) {
        for x in v {
            *x = e.aplica(*x);
        }
    }
    fn dinamico(e: &dyn Efeito, v: &mut [f32]) {
        for x in v {
            *x = e.aplica(*x);
        }
    }
    let mut v = vec![1.0f32; 48_000];
    let ganho = black_box(Ganho(1.0));
    let a = mediana(|| {
        for _ in 0..500 {
            estatico(&ganho, black_box(&mut v));
        }
    });
    let caixa: Box<dyn Efeito> = black_box(Box::new(Ganho(1.0)));
    let b = mediana(|| {
        for _ in 0..500 {
            dinamico(&*caixa, black_box(&mut v));
        }
    });
    mostra("genérico, uma chamada por amostra", a, a);
    mostra("dyn, uma chamada por amostra", b, a);
}

fn escrita() {
    println!("\n10. Gravar 200 mil linhas curtas em arquivo");
    let caminho = std::env::temp_dir().join("medir-rust-performatico.txt");
    let a = mediana(|| {
        let mut f = File::create(&caminho).unwrap();
        for i in 0..200_000u32 {
            writeln!(f, "{i}").unwrap();
        }
    });
    let b = mediana(|| {
        let mut f = BufWriter::new(File::create(&caminho).unwrap());
        for i in 0..200_000u32 {
            writeln!(f, "{i}").unwrap();
        }
        f.flush().unwrap();
    });
    let _ = std::fs::remove_file(&caminho);
    mostra("BufWriter", b, b);
    mostra("File direto", a, b);
}

/// BGRA para luma BT.601 em inteiros, faixa limitada.
#[inline(always)]
fn luma(bgra: &[u8], y: &mut [u8]) {
    for (p, y) in bgra.as_chunks::<4>().0.iter().zip(y) {
        let [b, g, r, _] = p.map(u32::from);
        *y = ((66 * r + 129 * g + 25 * b + 128) / 256 + 16) as u8;
    }
}

#[inline(never)]
fn luma_base(bgra: &[u8], y: &mut [u8]) {
    luma(bgra, y);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn luma_avx2(bgra: &[u8], y: &mut [u8]) {
    luma(bgra, y);
}

fn vetorizacao() {
    println!("\n11. BGRA para luma num quadro 1080p, um núcleo");
    let bgra = vec![127u8; 1920 * 1080 * 4];
    let mut y = vec![0u8; 1920 * 1080];
    let a = mediana(|| luma_base(black_box(&bgra), black_box(&mut y)));
    mostra("SSE2, o piso do x86-64", a, a);
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: o AVX2 acabou de ser confirmado neste processador.
        let b = mediana(|| unsafe { luma_avx2(black_box(&bgra), black_box(&mut y)) });
        mostra("mesmo código com target_feature avx2", b, a);
    }
}

fn copias() {
    println!("\n12. Copiar um quadro BGRA na RAM");
    for (nome, tamanho) in [("1080p", 1920 * 1080 * 4), ("4K", 3840 * 2160 * 4)] {
        let origem = vec![1u8; tamanho];
        let mut destino = vec![0u8; tamanho];
        let t = mediana(|| black_box(&mut destino).copy_from_slice(black_box(&origem)));
        println!(
            "  {nome:<46} {:>10.3} ms   {:.1} GiB/s",
            t.as_secs_f64() * 1e3,
            tamanho as f64 / t.as_secs_f64() / f64::from(1 << 30)
        );
    }
}

fn main() {
    ordem_de_acesso();
    aos_e_soa();
    alocacao();
    soma_de_floats();
    limites();
    contadores();
    mapas();
    desvios();
    despacho();
    escrita();
    vetorizacao();
    copias();
}
