# CPU: do laço à instrução

Pré-requisito: o perfilador apontou este trecho. Sem isso, escreva a versão simples.

## O que o compilador já faz

Em release (`opt-level = 3`), o LLVM embute funções, desenrola laços, remove checagens que consegue provar e vetoriza. O seu trabalho é **deixar isso possível**, não fazer à mão.

O que atrapalha:
- chamada que não dá para embutir dentro do laço (`dyn`, FFI, função de outro crate sem LTO nem `#[inline]`, exceto as genéricas);
- tamanho que o compilador não conhece;
- soma de ponto flutuante em sequência;
- saída antecipada, `panic` possível ou trava no meio do laço.

## Checagem de limites

Todo `v[i]` confere o limite. Na prática pesa pouco: um estudo com crates reais viu de 1 a 3% de ganho típico ao tirar as checagens, com 15% no máximo. [artigo] No nosso teste de misturar áudio, índice solto, fatia e `zip` empataram, porque o LLVM moveu a checagem para fora do laço. [medido] A lição é: **não troque legibilidade por isso sem medir**.

Quando o perfil mostrar que pesa, do melhor para o pior:

```rust
/// 1. Iterador: não há índice para conferir.
fn mistura(saida: &mut [f32], entrada: &[f32]) {
    for (s, e) in saida.iter_mut().zip(entrada) { *s += e; }
}

/// 2. Fatiar uma vez, antes do laço. Falha cedo e com um erro só.
fn mistura_n(saida: &mut [f32], entrada: &[f32], n: usize) {
    let (saida, entrada) = (&mut saida[..n], &entrada[..n]);
    for i in 0..n { saida[i] += entrada[i]; }
}

/// 3. Blocos de tamanho fixo: o tamanho entra no tipo.
fn soma_pixels(rgba: &[u8]) -> u64 {
    let (pixels, resto) = rgba.as_chunks::<4>();
    assert!(resto.is_empty(), "o buffer precisa ter pixels inteiros");
    pixels.iter().map(|[r, g, b, _]| u64::from(*r) + u64::from(*g) + u64::from(*b)).sum()
}

let mut a = [1.0, 2.0];
mistura(&mut a, &[1.0, 1.0]);
mistura_n(&mut a, &[1.0, 1.0], 2);
assert_eq!(a, [3.0, 4.0]);
assert_eq!(soma_pixels(&[1, 2, 3, 255, 1, 1, 1, 255]), 9);
```

Atenção: `zip` para no menor dos dois em silêncio. Se os tamanhos têm de ser iguais, faça um `assert_eq!` antes. `assert!` também ajuda o otimizador; `debug_assert!` não, porque some no release. `get_unchecked` é o último recurso.

## Ponto flutuante

Somar `f32` em ordem tem um resultado definido, e mudar a ordem muda o arredondamento. Por isso o compilador **não pode** vetorizar `iter().sum()`.

| Somar 64 Ki `f32` [medido] | Tempo relativo |
|---|---|
| `iter().sum()` | 1 |
| 16 acumuladores com `as_chunks` | 0,09 a 0,11 |
| `algebraic_add` (Rust 1.98 ou mais novo) | 0,12 a 0,13 |

```rust
/// Energia do bloco com 16 somas independentes. Vetoriza em qualquer versão desde a 1.88.
fn energia(amostras: &[f32]) -> f32 {
    let (blocos, resto) = amostras.as_chunks::<16>();
    let mut faixas = [0.0f32; 16];
    for bloco in blocos {
        for (f, x) in faixas.iter_mut().zip(bloco) { *f += x * x; }
    }
    faixas.iter().sum::<f32>() + resto.iter().map(|x| x * x).sum::<f32>()
}
assert_eq!(energia(&[0.5; 100]), 25.0);
```

- As operações `algebraic_*` deixam o compilador reordenar. O resultado pode variar até entre duas chamadas iguais. [oficial] Não as use onde dois lados precisam do mesmo bit.
- Número subnormal, muito perto de zero, pode ser umas 30 vezes mais lento em processador Intel. [artigo] Filtro de áudio que vai se apagando cai nisso: zere o estado quando ficar abaixo de um limiar.

## Desvios

O processador adivinha o caminho do `if`. Acertando, sai quase de graça. Errando, perde uma dezena ou mais de ciclos. Com o mesmo laço, dados aleatórios levaram de 2,9 a 3,5 vezes o tempo dos ordenados, e a versão sem desvio ficou em 1,6. [medido]

- Tire do laço a decisão que não muda dentro dele.
- Se o caso é imprevisível e as duas contas são baratas, calcule as duas e escolha: `select_unpredictable` (1.88), `min`, `max` ou multiplicar por `u32::from(cond)`. Se for previsível, isso piora. [oficial]
- Caminho raro vai para uma função `#[cold]`, ou recebe `cold_path()` (1.95).

```rust
#[derive(Clone, Copy)]
enum Modo { Mudo, Ganho(f32) }

/// A decisão fica fora: cada laço faz uma coisa só.
fn aplica(modo: Modo, bloco: &mut [f32]) {
    match modo {
        Modo::Mudo => bloco.fill(0.0),
        Modo::Ganho(g) => for x in bloco { *x *= g; },
    }
}
let mut b = [1.0; 4];
aplica(Modo::Ganho(0.5), &mut b);
assert_eq!(b, [0.5; 4]);
aplica(Modo::Mudo, &mut b);
assert_eq!(b, [0.0; 4]);
```

## `#[inline]`

- Sem atributo, o compilador decide, e em geral decide bem.
- `#[inline]` permite embutir em outro crate. Serve para função pequena, pública e quente.
- `#[inline(always)]` só com medição: código maior ocupa o cache de instruções e pode piorar.
- `#[inline(never)]` ajuda a enxergar a função no perfilador.

## SIMD

Suba um degrau só quando o anterior não bastar:

1. **Vetorização automática.** Laço simples, tipos pequenos, blocos fixos. É frágil: uma versão nova do compilador pode mudar o resultado, então proteja com um benchmark.
2. **O mesmo código com outra instrução.** O piso do x86-64 é o SSE2. Em ARM de 64 bits, o NEON já é o piso. Compilar a mesma função com `target_feature` e escolher em execução é barato:

```rust
#[inline(always)]
fn luma(bgra: &[u8], y: &mut [u8]) {
    for (p, y) in bgra.as_chunks::<4>().0.iter().zip(y) {
        let [b, g, r, _] = p.map(u32::from);
        *y = ((66 * r + 129 * g + 25 * b + 128) / 256 + 16) as u8;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn luma_avx2(bgra: &[u8], y: &mut [u8]) { luma(bgra, y); }

fn converte(bgra: &[u8], y: &mut [u8]) {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: o AVX2 acabou de ser confirmado neste processador.
        return unsafe { luma_avx2(bgra, y) };
    }
    luma(bgra, y);
}

let mut y = [0u8; 2];
converte(&[255, 255, 255, 0, 0, 0, 0, 0], &mut y);
assert_eq!(y, [235, 16]);
```

   Num quadro 1080p, essa função caiu de 1,5 ms para 0,65 ms, sem mudar o algoritmo. [medido] Repare no `#[inline(always)]` do miolo: sem ele, o corpo seria compilado para o piso.
3. **Biblioteca de SIMD portátil em Rust estável.** O levantamento de 2026 de Sergey Davidoff aponta o `fearless_simd` como o mais completo, com detecção em execução. O `wide` é simples, mas não combina com ela. O `std::simd` ainda exige a versão nightly. [artigo]
4. **Intrínsecos de `std::arch`.** Desde a 1.87, boa parte é segura dentro de uma função com o `target_feature` certo. Ler e gravar por ponteiro ainda é `unsafe`. [artigo]

Antes de tudo isso, procure a biblioteca pronta: `memchr` para achar bytes, `simdutf8` para validar texto, `rubato` para taxa de áudio. Cerca de 15% dos processadores x86 dos usuários do Firefox não têm AVX2, segundo o mesmo levantamento. **Sempre tenha o caminho de reserva**, e teste os dois.

## Conferir o que saiu

- `cargo asm` (do `cargo-show-asm`) mostra o código de uma função. Procure `ymm` ou `xmm` com operação empacotada (`paddw`, `mulps`) e chamadas a `panic_bounds_check`.
- `std::hint::black_box` impede o compilador de apagar o que você quer medir.

## Fontes

- Limites: https://shnatsel.medium.com/how-to-avoid-bounds-checks-in-rust-without-unsafe-f65e618b4c1e
- Estado do SIMD em 2026: https://shnatsel.github.io/state-of-simd-rust-2026/
- `std::arch`: https://doc.rust-lang.org/core/arch/index.html
- Operadores algébricos: https://doc.rust-lang.org/std/primitive.f32.html#algebraic-operators
- `select_unpredictable`: https://doc.rust-lang.org/std/hint/fn.select_unpredictable.html
- Embutir: https://nnethercote.github.io/perf-book/inlining.html
- "Push ifs up and fors down": https://matklad.github.io/2023/11/15/push-ifs-up-and-fors-down.html
