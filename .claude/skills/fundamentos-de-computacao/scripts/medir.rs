//! Mede, na máquina onde roda, os custos que a skill `fundamentos-de-computacao` explica.
//! Sem dependências. Leva menos de um minuto e usa até 1 GB de RAM.
//!
//! Compilar e rodar, em qualquer sistema:
//!   rustc --edition 2021 -O medir.rs -o medir     (no Windows: -o medir.exe)
//!   ./medir [pasta onde testar o disco]
//!
//! Sem a pasta, o teste do disco usa a pasta atual. Não use uma pasta em RAM (tmpfs).

use std::fs::{remove_file, OpenOptions};
use std::hint::black_box;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

const KIB: usize = 1024;
const MIB: usize = 1024 * KIB;
/// Bytes de um quadro 4K em RGBA.
const QUADRO_4K: usize = 3840 * 2160 * 4;

/// Uma linha de cache. O campo `proxima` forma a corrente da medida de latência.
#[repr(align(64))]
#[derive(Clone, Copy)]
struct Linha {
    proxima: usize,
}

/// Contadores que dividem a mesma linha de cache.
#[repr(align(64))]
#[derive(Default)]
struct Juntos([AtomicU64; 8]);

/// Contador sozinho: 128 bytes também cobrem o prefetch de linhas em par e os chips da Apple.
#[repr(align(128))]
#[derive(Default)]
struct Separado(AtomicU64);

/// xorshift64: aleatório bastante para embaralhar, e repetível.
struct Sorteio(u64);

impl Sorteio {
    fn proximo(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn ate(&mut self, limite: usize) -> usize {
        (self.proximo() % limite as u64) as usize
    }
}

fn main() {
    let pasta = std::env::args().nth(1).map_or_else(|| PathBuf::from("."), PathBuf::from);
    let nucleos = thread::available_parallelism().map_or(1, |n| n.get());
    println!("CPUs lógicas: {nucleos}\n");

    latencia_da_memoria();
    ordem_de_acesso();
    paginas_novas();
    copia_de_quadro();
    desvios();
    contadores(nucleos.min(4));
    acordar_thread();
    dormir();
    disco(&pasta);
}

/// Segue uma corrente de ponteiros embaralhada: cada leitura depende da anterior, então a CPU não
/// consegue adiantar nem sobrepor nada. O tempo por passo é a latência, com o erro de TLB junto. Só é
/// RAM quando o conjunto é bem maior que o L3 da máquina.
fn latencia_da_memoria() {
    println!("Latência de uma leitura dependente, por tamanho do conjunto de dados");
    let mut sorteio = Sorteio(0x9E37_79B9_7F4A_7C15);
    for tamanho in [16 * KIB, 256 * KIB, MIB, 4 * MIB, 16 * MIB, 64 * MIB, 256 * MIB, 1024 * MIB] {
        let total = tamanho / size_of::<Linha>();
        let mut linhas: Vec<Linha> = (0..total).map(|proxima| Linha { proxima }).collect();
        // Algoritmo de Sattolo: uma permutação de ciclo único, que passa por todas as linhas.
        for i in (1..total).rev() {
            let j = sorteio.ate(i);
            let guardada = linhas[i].proxima;
            linhas[i].proxima = linhas[j].proxima;
            linhas[j].proxima = guardada;
        }
        let andar = |passos: usize| {
            let mut onde = 0;
            for _ in 0..passos {
                onde = linhas[onde].proxima;
            }
            black_box(onde);
        };
        andar(total.min(2_000_000));
        let passos = 4_000_000;
        let inicio = Instant::now();
        andar(passos);
        println!("  {:>8}  {:>7.1} ns", em_bytes(tamanho), por_vez(inicio.elapsed(), passos));
    }
    println!();
}

/// Soma os mesmos dados na ordem da memória e saltando de linha em linha da matriz. A diferença junta
/// localidade, erro de TLB e o SIMD, que só o laço em ordem consegue usar.
fn ordem_de_acesso() {
    let lado = 8192;
    // Uma linha a mais de cache em cada linha da matriz. Com o salto numa potência de 2, a coluna
    // inteira disputaria as mesmas posições do cache, e a medida seria outra.
    let passo = lado + 16;
    let matriz: Vec<u32> = (0..lado * passo).map(|n| n as u32).collect();
    let por_linha = melhor_de(3, || {
        let mut soma = 0u32;
        for linha in 0..lado {
            for coluna in 0..lado {
                soma = soma.wrapping_add(matriz[linha * passo + coluna]);
            }
        }
        black_box(soma);
    });
    let por_coluna = melhor_de(3, || {
        let mut soma = 0u32;
        for coluna in 0..lado {
            for linha in 0..lado {
                soma = soma.wrapping_add(matriz[linha * passo + coluna]);
            }
        }
        black_box(soma);
    });
    println!("Somar a mesma matriz de 256 MiB");
    println!("  na ordem da memória   {:>8.1} ms", ms(por_linha));
    println!(
        "  coluna por coluna     {:>8.1} ms  ({:.0}x)\n",
        ms(por_coluna),
        por_coluna.as_secs_f64() / por_linha.as_secs_f64()
    );
}

/// A primeira escrita numa página nova chama o sistema operacional; a segunda, não.
fn paginas_novas() {
    let tamanho = 256 * MIB;
    let mut memoria: Vec<u8> = Vec::with_capacity(tamanho);
    let livre = memoria.spare_capacity_mut();
    let mut escrever = || {
        let inicio = Instant::now();
        for posicao in (0..tamanho).step_by(4096) {
            livre[posicao].write(1);
        }
        black_box(&livre);
        por_vez(inicio.elapsed(), tamanho / 4096)
    };
    let primeira = escrever();
    let segunda = escrever();
    println!("Escrever um byte em cada página de 4 KiB (256 MiB)");
    println!("  memória recém-pedida  {primeira:>8.1} ns por página");
    println!("  memória já usada      {segunda:>8.1} ns por página\n");
}

/// Copia um quadro 4K inteiro para um buffer que já existe.
fn copia_de_quadro() {
    let origem = vec![7u8; QUADRO_4K];
    let mut destino = vec![0u8; QUADRO_4K];
    let tempo = melhor_de(20, || {
        destino.copy_from_slice(black_box(&origem));
        black_box(&destino);
    });
    println!(
        "Copiar um quadro 4K RGBA ({}): {:.2} ms ({:.1} GB/s)\n",
        em_bytes(QUADRO_4K),
        ms(tempo),
        QUADRO_4K as f64 / tempo.as_secs_f64() / 1e9
    );
}

/// O mesmo laço com um desvio previsível e com um imprevisível.
fn desvios() {
    let total = 8 * MIB;
    let mut sorteio = Sorteio(0x2545_F491_4F6C_DD1D);
    let sorteados: Vec<u8> = (0..total).map(|_| sorteio.proximo() as u8).collect();
    let mut ordenados = sorteados.clone();
    ordenados.sort_unstable();
    let contar = |dados: &[u8]| {
        melhor_de(3, || {
            let mut grandes = 0u64;
            for &valor in dados {
                if valor >= 128 {
                    // O black_box impede o compilador de trocar o desvio por conta sem desvio.
                    grandes = black_box(grandes + 1);
                }
            }
            black_box(grandes);
        })
    };
    let previsivel = por_vez(contar(&ordenados), total);
    let imprevisivel = por_vez(contar(&sorteados), total);
    println!("Um `if` por elemento, os mesmos dados");
    println!("  ordenados (acerta)    {previsivel:>8.2} ns por elemento");
    println!("  embaralhados (erra)   {imprevisivel:>8.2} ns por elemento");
    // Metade dos desvios embaralhados sai errada.
    println!("  custo de cada erro    {:>8.1} ns, aproximado\n", (imprevisivel - previsivel) * 2.0);
}

/// Cada thread soma no próprio contador, ou todas no mesmo.
fn contadores(threads: usize) {
    let juntos = Juntos::default();
    let separados: Vec<Separado> = (0..threads).map(|_| Separado::default()).collect();
    println!("Somar 1 num contador atômico, {threads} threads");
    let mostrar = |nome: &str, tempo: f64| println!("  {nome:<21} {tempo:>8.1} ns por soma");
    mostrar("um para cada, longe", somar(threads, |t| &separados[t].0));
    mostrar("um para cada, juntos", somar(threads, |t| &juntos.0[t]));
    mostrar("o mesmo para todas", somar(threads, |_| &juntos.0[0]));
    println!();
}

fn somar<'a>(threads: usize, contador: impl Fn(usize) -> &'a AtomicU64) -> f64 {
    let vezes = 5_000_000;
    let largada = Barrier::new(threads);
    let tempos: Vec<Duration> = thread::scope(|escopo| {
        let largada = &largada;
        let ajudantes: Vec<_> = (0..threads)
            .map(|t| {
                let meu = contador(t);
                escopo.spawn(move || {
                    largada.wait();
                    let inicio = Instant::now();
                    for _ in 0..vezes {
                        meu.fetch_add(1, Ordering::Relaxed);
                    }
                    inicio.elapsed()
                })
            })
            .collect();
        ajudantes.into_iter().map(|a| a.join().unwrap()).collect()
    });
    por_vez(tempos.into_iter().max().unwrap(), vezes)
}

/// Uma mensagem vai a outra thread, que estava dormindo, e volta.
fn acordar_thread() {
    let (envia_ida, recebe_ida) = channel::<()>();
    let (envia_volta, recebe_volta) = channel::<()>();
    let eco = thread::spawn(move || {
        while recebe_ida.recv().is_ok() {
            if envia_volta.send(()).is_err() {
                break;
            }
        }
    });
    let mut tempos = Vec::new();
    for _ in 0..2_000 {
        // A pausa deixa a outra thread dormir de verdade, como numa espera por quadro ou pacote.
        thread::sleep(Duration::from_micros(200));
        let inicio = Instant::now();
        envia_ida.send(()).unwrap();
        recebe_volta.recv().unwrap();
        tempos.push(inicio.elapsed());
    }
    drop(envia_ida);
    eco.join().unwrap();
    println!("Acordar outra thread e receber a resposta");
    distribuicao(tempos);
}

/// O sistema promete dormir no mínimo o pedido, não exatamente o pedido. No Windows, o `sleep` do Rust
/// usa o temporizador de alta resolução, e a espera com prazo não: por isso as duas medidas.
fn dormir() {
    let tempos = (0..100)
        .map(|_| {
            let inicio = Instant::now();
            thread::sleep(Duration::from_millis(1));
            inicio.elapsed()
        })
        .collect();
    println!("Dormir 1 ms (sleep)");
    distribuicao(tempos);
    let (_envia, recebe) = channel::<()>();
    let tempos = (0..100)
        .map(|_| {
            let inicio = Instant::now();
            let _ = recebe.recv_timeout(Duration::from_millis(1));
            inicio.elapsed()
        })
        .collect();
    println!("Esperar uma mensagem por até 1 ms (recv_timeout)");
    distribuicao(tempos);
}

/// Grava 4 KiB e espera o disco confirmar, contra só entregar ao sistema operacional.
fn disco(pasta: &std::path::Path) {
    let caminho = pasta.join(format!("medir-{}.tmp", std::process::id()));
    let bloco = [7u8; 4096];
    let resultado = (|| -> std::io::Result<[Vec<Duration>; 3]> {
        let mut arquivo = OpenOptions::new().write(true).create_new(true).open(&caminho)?;
        // O arquivo já nasce com o tamanho final, para não medir o crescimento dele.
        arquivo.write_all(&vec![0u8; 4 * MIB])?;
        arquivo.sync_all()?;
        arquivo.seek(SeekFrom::Start(0))?;
        let mut so_entregar = Vec::new();
        for _ in 0..500 {
            let inicio = Instant::now();
            arquivo.write_all(&bloco)?;
            so_entregar.push(inicio.elapsed());
        }
        arquivo.seek(SeekFrom::Start(0))?;
        let mut confirmar = Vec::new();
        for _ in 0..500 {
            let inicio = Instant::now();
            arquivo.write_all(&bloco)?;
            arquivo.sync_data()?;
            confirmar.push(inicio.elapsed());
        }
        arquivo.seek(SeekFrom::End(0))?;
        let mut crescer = Vec::new();
        for _ in 0..500 {
            let inicio = Instant::now();
            arquivo.write_all(&bloco)?;
            arquivo.sync_all()?;
            crescer.push(inicio.elapsed());
        }
        Ok([so_entregar, confirmar, crescer])
    })();
    let _ = remove_file(&caminho);
    match resultado {
        Ok([so_entregar, confirmar, crescer]) => {
            println!("Gravar 4 KiB, só até o sistema operacional");
            distribuicao(so_entregar);
            println!("Regravar 4 KiB e esperar o disco confirmar (sync_data)");
            distribuicao(confirmar);
            println!("Acrescentar 4 KiB ao arquivo e confirmar (sync_all)");
            distribuicao(crescer);
        }
        Err(erro) => println!("Disco não medido em {}: {erro}", pasta.display()),
    }
}

fn distribuicao(mut tempos: Vec<Duration>) {
    tempos.sort_unstable();
    let em = |fracao: f64| {
        let posicao = ((tempos.len() - 1) as f64 * fracao).round() as usize;
        tempos[posicao].as_secs_f64() * 1e6
    };
    println!("  mediana {:.1} µs, p99 {:.1} µs, pior {:.1} µs\n", em(0.5), em(0.99), em(1.0));
}

fn melhor_de(vezes: usize, mut medida: impl FnMut()) -> Duration {
    (0..vezes)
        .map(|_| {
            let inicio = Instant::now();
            medida();
            inicio.elapsed()
        })
        .min()
        .unwrap()
}

fn por_vez(tempo: Duration, vezes: usize) -> f64 {
    tempo.as_secs_f64() * 1e9 / vezes as f64
}

fn ms(tempo: Duration) -> f64 {
    tempo.as_secs_f64() * 1e3
}

fn em_bytes(tamanho: usize) -> String {
    if tamanho >= MIB {
        format!("{} MiB", tamanho / MIB)
    } else {
        format!("{} KiB", tamanho / KIB)
    }
}
