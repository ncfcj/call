---
name: rust-performatico
description: Consultar sempre que for escrever, revisar, depurar ou otimizar código Rust. Fundamentos, legibilidade e desempenho em CPU, RAM, GPU, threads e async.
---

# Rust correto, legível e rápido

Pesquisa de 23/12/2026, com o Rust 1.100.1. Este arquivo tem as regras do dia a dia. A teoria, os exemplos e as fontes ficam nos capítulos em `referencias/`: abra só o do assunto.

A ordem de prioridade é fixa: **correto, legível, rápido**. Código rápido que ninguém consegue mudar com segurança perde a velocidade na próxima mudança.

## Qual capítulo abrir

| Você vai... | Leia |
|---|---|
| Escolher tipos, tempo de vida, `trait` ou `dyn`, ou escrever `unsafe` | [linguagem.md](referencias/linguagem.md) |
| Escolher coleção, reduzir memória, alocação ou cópia | [memoria.md](referencias/memoria.md) |
| Acelerar um laço, usar SIMD, `target_feature` ou `inline` | [cpu.md](referencias/cpu.md) |
| Usar threads, trava, atômico, canal, `tokio`, `rayon` ou áudio | [concorrencia.md](referencias/concorrencia.md) |
| Mandar dados para a GPU, disco ou rede | [gpu-e-io.md](referencias/gpu-e-io.md) |
| Achar o que está lento, medir ou mudar o perfil de build | [medicao.md](referencias/medicao.md) |
| Desenhar API, erros, módulos, nomes ou testes | [legibilidade.md](referencias/legibilidade.md) |
| Ver como projetos conhecidos resolveram | [projetos.md](referencias/projetos.md) |

Cada afirmação técnica dos capítulos traz a origem: **[oficial]** documentação ou código do Rust; **[código]** lido no código da biblioteca, na versão citada; **[livro]** ou **[artigo]** de autor reconhecido; **[relato]** números de uma empresa sobre o próprio sistema; **[medido]** rodado por nós com `medicoes/medir.rs`; **[nosso]** do Call ou do Nexus. O que não tem marca é recomendação desta skill.

## Regras do dia a dia

**Correção**
1. Faça o estado inválido não compilar: `enum` no lugar de vários `bool`, tipo novo no lugar de `u64` solto, `Option` no lugar de valor mágico.
2. Falha esperada é `Result`. Bug é `panic`. Nunca engula um erro com `let _ =` sem dizer por quê.
3. Conversão numérica que pode perder valor usa `try_from`, `saturating_*` ou `wrapping_*`, conforme a intenção. No release, a soma comum que estoura dá a volta em silêncio.
4. `unsafe` só com medição ou FFI que o justifique, no menor bloco possível, com `// SAFETY:` explicando por que as condições valem.

**Memória**
5. Receba `&str`, `&[T]` e `&Path`. Receba o valor quando for guardá-lo.
6. Sabe o tamanho? `Vec::with_capacity`. Repete a cada quadro ou pacote? Guarde o buffer e use `clear()`.
7. `clone()` em caminho frio é aceitável e muitas vezes mais legível. Em caminho quente, precisa de motivo.
8. Toda fila e todo cache têm limite, e alguém decidiu o que acontece quando enche.

**CPU**
9. Primeiro o algoritmo e a estrutura de dados, depois o acesso em sequência, e só então instruções.
10. Prefira iteradores e fatias de tamanho conhecido a índices soltos. Não use `get_unchecked` sem prova de ganho.
11. Tire a decisão de dentro do laço: `if` para fora, `for` para dentro.

**Concorrência**
12. Em tarefa async, não passe de 10 a 100 µs entre dois `.await`. Trabalho de CPU vai para uma thread própria ou para o `rayon`.
13. Trava curta, sem `.await`, sem I/O e sem alocação grande dentro dela.
14. No callback de áudio: sem alocar, sem travar, sem I/O, sem log.
15. Contador isolado usa `Relaxed`. Publicar dados para outra thread usa `Release` com `Acquire`.

**GPU e I/O**
16. Crie recursos da GPU uma vez e reaproveite. Nada de textura ou buffer novo por quadro.
17. Nunca espere a GPU na thread da interface.
18. Muitas escritas pequenas passam por `BufWriter`, com `flush()` explícito no fim.

## Antes de otimizar

1. **Meça em release.** O build de desenvolvimento pode ser de 10 a 100 vezes mais lento.
2. **Ache o ponto quente com um perfilador**, não por intuição.
3. **Anote o número de antes**, com o cenário.
4. **Mude uma coisa** e meça de novo no mesmo cenário.
5. **Desfaça se não melhorou.** Otimização sem ganho é só complexidade.
6. **Comente o porquê** no código que ficou estranho, com o número que o justifica.

## Sintoma e primeira suspeita

| Sintoma | Primeira suspeita | Prova |
|---|---|---|
| Lento só em desenvolvimento | Falta `--release` | Rodar em release |
| CPU alta com `malloc` e `free` no perfil | Alocação por item ou por quadro | DHAT, ou contar alocações |
| `memcpy` alto | Cópia de quadro ou tipos grandes passados por valor | Perfilador com pilha, `size_of` |
| Memória que só cresce | Fila ou cache sem limite; `Vec` que nunca encolhe | Tamanho das coleções no log |
| Mais threads, mesma velocidade ou pior | Trava disputada ou falso compartilhamento | Tempo fora da CPU, contadores separados |
| Travadas em todas as tarefas async | Alguém bloqueia a thread do runtime | Tempo de cada `poll` |
| Estouro de pilha em async | Future enorme | `size_of_val(&future)`, lint `large_futures` |
| Interface trava com a GPU ocupada | Leitura de volta ou espera síncrona | Tempo em `Map`, `poll` ou `present` |
| Bom na média, ruim às vezes | Alocação, trava, disco ou realocação grande | p95, p99 e máximo |

## Revisão de um PR em Rust

- [ ] O nome e o tipo contam o que a função faz, sem ler o corpo?
- [ ] Há teste do comportamento novo, inclusive do erro?
- [ ] Algum `unwrap`, índice ou `as` depende de dado que vem de fora?
- [ ] Alguma coleção, fila ou tarefa cresce sem limite?
- [ ] Alguma trava atravessa `.await`, I/O ou uma chamada de código alheio?
- [ ] O que acontece se a tarefa for cancelada em cada `.await`?
- [ ] O caminho quente aloca, copia ou formata texto a cada volta?
- [ ] Um PR que promete desempenho traz o antes, o depois e o cenário?
- [ ] `cargo fmt`, `clippy -D warnings` e os testes passam?

## No Call e no Nexus

- `unsafe_code` é proibido por lint nos dois workspaces, e a exceção precisa de `#[allow]` no lugar, com o motivo. Prefira uma biblioteca que já encapsule o `unsafe`.
- O `rust-version` do Call é 1.88, e o clippy avisa quando se usa algo mais novo. Já dá para usar `as_chunks`, `LazyLock`, `let` em cadeia e `target_feature` em função segura. **Não dá** para usar `algebraic_add` (1.98), `cold_path` (1.95) ou `array_windows` (1.94) sem subir esse mínimo, que é uma decisão à parte.
- O executável do Windows roda em PCs variados: não compile com `target-cpu=native`. Detecte em tempo de execução ([cpu.md](referencias/cpu.md)).
- Vídeo guarda só o quadro mais novo e as texturas ficam na GPU. O modelo é `desktop/src/video.rs`: a `Slot` devolve o quadro antigo para reaproveitar os buffers.
- A referência de qualidade do CI está em `docs/qualidade.md`. Para fundamentos gerais de hardware, rede, Linux e arquitetura, use as skills próprias.
