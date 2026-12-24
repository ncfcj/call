# Medir, comparar e configurar o build

## O método

1. **Escreva a pergunta com número.** "A CPU de quem assiste a 1080p60 passa de 15%?" serve. "Está lento" não.
2. **Reproduza no cenário real**, com os mesmos dados e a mesma máquina. Anote versão, máquina e carga.
3. **Perfilador primeiro.** Ele mostra onde o tempo vai. Benchmark só compara duas versões do mesmo trecho.
4. **Uma mudança por vez**, alternando antes e depois, várias rodadas. Mostre mediana e pior caso.
5. **Confira no aplicativo.** Um trecho 10 vezes mais rápido que ocupa 2% do tempo rende menos de 2%.

Separe duas situações: **CPU alta** pede perfil por amostragem. **CPU baixa e resposta lenta** é espera, e pede tempo fora da CPU, registros com hora e `tracing`.

## Ferramentas

| Pergunta | Ferramenta | Onde |
|---|---|---|
| Onde a CPU gasta? | `samply record`, com visual do Firefox Profiler | Windows, Linux, macOS |
| O mesmo, com contadores do processador | `perf`; `cargo flamegraph` | Linux |
| GPU, disco e agendador no Windows | Windows Performance Recorder e Analyzer | Windows |
| Quem aloca? | DHAT (Valgrind); `heaptrack` | Linux |
| O mesmo, em qualquer sistema e em testes | `dhat` (crate) | Todos |
| Tarefas presas no `tokio` | `tokio-console`, `RuntimeMetrics` | Todos |
| Quadro da GPU | RenderDoc, PIX | Conforme a placa e a API |
| Duas versões de uma função | `criterion`, `divan` | Todos |
| Regressão no CI, sem ruído de relógio | `gungraun` (antes `iai-callgrind`), conta instruções | Linux |
| Comando inteiro | `hyperfine` | Todos |

O CI compartilhado varia demais para comparar tempo. Conte instruções ali e meça tempo numa máquina parada. Contagem de instruções não vê cache nem espera: ela pega regressão, não prova ganho.

### Perfilar em release com nomes

O release não traz informação de depuração. Um perfil à parte resolve sem mudar o que vai ao usuário:

```toml
[profile.profiling]
inherits = "release"
debug = "line-tables-only"
```

`cargo build --profile profiling`, e depois `samply record target/profiling/programa`. No Linux, se as pilhas saírem quebradas, compile com `RUSTFLAGS="-C force-frame-pointers=yes"`.

Como ler: a função larga na base é só quem chama. Procure a larga **no topo**, onde o tempo é gasto. `memcpy`, `malloc`, espera de trava e formatação no topo apontam para o chamador logo abaixo.

## Benchmark que não mente

- Use `black_box` na entrada **e** na saída. Sem isso, o compilador pode calcular tudo antes ou apagar o laço. [oficial]
- Use dados do tamanho e da forma reais. Um caso que cabe no cache L1 não prevê o caso real, e dados ordenados escondem o custo dos desvios.
- Não meça a montagem dos dados junto.
- Rode de novo em outra hora. Duas rodadas do nosso medidor discordaram sobre reaproveitar um `Vec` pequeno: diferença menor que o ruído não é resultado. [medido]
- Para tempo real, guarde todos os tempos e mostre p50, p95, p99 e máximo:

```rust
/// Percentil pelo método do posto mais próximo.
fn percentil(tempos: &mut [u32], p: f64) -> Option<u32> {
    if tempos.is_empty() { return None; }
    tempos.sort_unstable();
    let posto = (p / 100.0 * tempos.len() as f64).ceil() as usize;
    Some(tempos[posto.clamp(1, tempos.len()) - 1])
}
let mut t = vec![5, 5, 5, 5, 5, 5, 5, 5, 5, 90];
assert_eq!(percentil(&mut t, 50.0), Some(5));
assert_eq!(percentil(&mut t, 99.0), Some(90)); // a média, 13,5, esconderia isto
```

## Perfil de build

O release padrão: `opt-level = 3`, `lto = false`, `codegen-units = 16`, sem informação de depuração, `panic = "unwind"`. [oficial]

| Opção | Ganho | Preço |
|---|---|---|
| `codegen-units = 1` | Melhor código, binário menor | Compila mais devagar |
| `lto = "thin"` | Embute entre crates | Ligação mais demorada |
| `lto = "fat"` | Um pouco mais; o livro fala em 10 a 20% ou mais para LTO | Ligação bem mais demorada, muita memória |
| `panic = "abort"` | Pequeno | Perde `catch_unwind`; `panic` numa tarefa derruba tudo |
| `target-cpu=native` | Usa AVX2 e outras | **Não roda** em processador mais antigo |
| `opt-level = "s"` ou `"z"` | Binário menor | Pode ficar mais lento; o `"z"` desliga a vetorização de laços |
| PGO | 10% ou mais, segundo o livro | Exige rodar uma carga representativa no build |

- `lto = false` **não** desliga tudo: ainda faz o LTO entre as unidades do mesmo crate. Quem desliga é `"off"`. [oficial]
- O perfil só vale no `Cargo.toml` da raiz do workspace. [oficial]
- No servidor, que roda numa máquina conhecida, `target-cpu` pode subir para o que ela tem. No aplicativo distribuído, não.
- O ripgrep usa um perfil só para publicar, com `lto = "fat"`, `codegen-units = 1`, `panic = "abort"` e símbolos removidos. [código: ripgrep 16.0]
- O Call e o Nexus usam `lto = "fat"` e `codegen-units = 1`. Medido em 23/12/2026, em Linux com 4 núcleos, contra o release padrão: o `nexus-sfu` com 24 bots de voz gastou 14% menos CPU (13% com "thin"), o `call-desktop` ficou 29% menor (19% com "thin") e o build do Call foi de 415 para 599 s. O codec de vídeo por software não mudou, porque é código em C, e no `call-server` a diferença ficou dentro da variação entre as rodadas. Não troque o `panic` ali: o servidor conta com uma tarefa que falha não derrubar as outras. [nosso]

### Compilar mais rápido

- `cargo check` no dia a dia. `cargo build --timings` mostra quem demora.
- `debug = false` para as dependências no desenvolvimento, como o Call já faz. `debug = "line-tables-only"` para o próprio código também acelera, e o backtrace continua com linha.
- Menos funcionalidades por dependência (`default-features = false`) e menos genéricos em fronteira de crate.
- Se o desenvolvimento ficar lento demais para testar vídeo, otimize só as dependências, com `[profile.dev.package."*"] opt-level = 3`.

## Nossas medições

`medicoes/medir.rs` roda sozinho, sem dependência, em cerca de um minuto. Os números marcados **[medido]** vêm de duas rodadas em 23/12/2026, numa máquina virtual de 4 núcleos com Intel Xeon de 2,1 GHz, Linux e Rust 1.100.1. Valem pela **proporção**, não pelo valor absoluto. Num PC com Windows, rode de novo antes de decidir algo por eles.

Todos os exemplos dos capítulos foram compilados e executados como testes de documentação. Ao mudar um dos que só usam a biblioteca padrão (`linguagem`, `memoria`, `cpu` e `medicao`), confira com `rustdoc --test --edition 2024 <capitulo>.md`.

## Fontes

- *The Rust Performance Book*, Nicholas Nethercote: https://nnethercote.github.io/perf-book/ (perfiladores, build, dicas gerais)
- Perfis do Cargo: https://doc.rust-lang.org/cargo/reference/profiles.html
- Compilar mais rápido: https://doc.rust-lang.org/cargo/guide/build-performance.html
- `black_box`: https://doc.rust-lang.org/std/hint/fn.black_box.html
- `samply`: https://github.com/mstange/samply
- `gungraun` e `criterion`: https://gungraun.github.io/gungraun/latest/html/comparison/criterion.html
- Perfil no Windows: https://rustc-dev-guide.rust-lang.org/profiling/wpa-profiling.html
