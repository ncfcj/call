# Métricas, lints e dívida

Métrica serve para achar **onde olhar**. Quem decide é a leitura. Meta numérica vira jogo: funções picadas, testes sem afirmação, `#[allow]` espalhado.

## O que cada número diz

| Métrica | Serve para | Cuidado |
|---|---|---|
| Linhas do arquivo e da função | O melhor sinal barato. Explica boa parte do que as outras medem | Tabela, `match` de despacho e tela declarativa são longos sem serem difíceis |
| Frequência de mudança (git) | Onde o esforço de fato vai | Arquivo de versão e changelog mudam sempre |
| Complexidade cognitiva | Aninhamento e desvios | Ver abaixo o que ela mede de verdade |
| Cobertura | Mostrar o que **não** é testado | Linha executada não é linha conferida |
| Mutação | Se os testes percebem mudança | Lenta. Alguns mutantes são iguais ao original |
| Repetição | Regra copiada | Semelhança por acaso |

**Complexidade cognitiva.** Uma análise que juntou 10 conjuntos de dados, com cerca de 24 mil avaliações de 427 trechos, achou correlação com o tempo para entender (0,54) e fraca com acertar a resposta (-0,13). [estudo: Muñoz Barón e outros, 2020] Ela aponta código demorado de ler. Não prova que está errado, e o estudo não achou um limite certo.

## Lints do Rust

O Call e o Nexus já rodam o Clippy com `-D warnings` e regras a mais em `[workspace.lints]`. Para uma olhada extra, sem mudar o projeto:

```bash
cargo clippy -p call-server -- \
  -W clippy::too_many_lines -W clippy::cognitive_complexity \
  -W clippy::struct_excessive_bools -W clippy::fn_params_excessive_bools \
  -W clippy::wildcard_enum_match_arm -W clippy::match_same_arms \
  -W clippy::allow_attributes
```

| Lint | Padrão | Já vem ligado? |
|---|---|---|
| `too_many_arguments` | 7 parâmetros | Sim |
| `type_complexity` | 250 | Sim |
| `too_many_lines` | 100 linhas | Não |
| `cognitive_complexity` | 25 | Não |
| `struct_excessive_bools`, `fn_params_excessive_bools` | 3 | Não |
| `excessive_nesting` | 0, que quer dizer desligado | Precisa de um valor no `clippy.toml` |
| `wildcard_enum_match_arm` | | Não |

### Leia o aviso, não obedeça ao aviso

Rodamos a lista em `proto`, `api-client`, `call-core` e `call-server` em 23/12/2026. [medido]

- `cognitive_complexity` apontou três funções. Uma é `retention::run`, com **14 linhas** fáceis de ler e nota 34. O lint conta o código **depois** de abrir as macros: num teste nosso, um `match` de dois braços foi de 2 para 4 só por ter `tracing::info!` e `tracing::error!`. Não há o que refatorar ali.
- `ws::run` teve nota 45. Nela há de fato um laço com `select!` e `match` dentro: vale olhar quando for mexer.
- `struct_excessive_bools` apontou cinco. `Moderation` são quatro permissões independentes, e está certa.
- `too_many_lines` não apontou nada nesses crates. O tamanho está no desktop: `Chat::handle` tem 1.366 linhas.

Para calar um aviso de propósito, use `#[expect(clippy::nome, reason = "...")]`. Ele avisa quando deixa de ser preciso.

## Outras ferramentas

| Para | Ferramenta |
|---|---|
| Formatar | `cargo fmt` |
| Consertos mecânicos do lint | `cargo clippy --fix`, e leia o diff |
| Testes que não percebem mudança | `git diff origin/main...HEAD > pr.diff` e `cargo mutants --in-diff pr.diff` |
| Dependência sem uso | `cargo machete` ou `cargo shear`: podem errar com macro e código gerado |
| Quebra de API entre versões | `cargo semver-checks` |
| Quem usa o quê | CodeGraph, no Call |
| Só mudança de lugar | `git diff --color-moved=dimmed-zebra` |

## Dívida: o que pagar primeiro

Dívida só cobra juros quando alguém passa por ali. Cruze **tamanho ou dificuldade** com **frequência de mudança**:

```bash
git log --since='6 months ago' --format= --name-only -- '*.rs' | grep . | sort | uniq -c | sort -rn | head -20
```

| | Muda pouco | Muda muito |
|---|---|---|
| **Fácil de ler** | Deixe | Deixe |
| **Difícil de ler** | Deixe, e anote | **Aqui** |

Na análise da CodeScene em projetos abertos, os pontos prioritários eram 2% a 3% do código e recebiam 11% a 16% dos commits. [artigo, de quem vende a ferramenta]

No Call, nos últimos 50 commits antes de 23/12/2026, `desktop/src/chat.rs` mudou em 19 e tem 7.375 linhas: é de longe o primeiro da fila. [medido] Isso orienta para onde ir **quando uma tarefa passar por ali**, em pedaços. Não autoriza uma reescrita.

Para registrar uma dívida, escreva: onde está, o que ela atrapalha, o menor passo que ajuda e o que a faria virar urgente.

## Qualidade se paga?

- Em 39 bases de código fechadas, os arquivos de pior nota tiveram 15 vezes mais defeitos, e resolver uma tarefa neles levou 124% mais tempo. [estudo: Tornhill e Borg, 2022] Tornhill é fundador da CodeScene, que criou a nota usada. É associação: código difícil também costuma ser o do problema difícil.
- Fowler defende que o código ruim atrasa a equipe em **semanas**, e não em anos. [artigo] É a experiência dele, sem medição.

O argumento honesto é econômico: arrume quando isso barateia o que vem a seguir.

## Agentes e refatoração, em números

- Em 3.907 commits de agentes que se diziam refatoração, em Java, predominaram mudanças pequenas: trocar tipo e renomear. O tamanho das classes caiu, e os cheiros quase não. [estudo: 2025, 89% dos commits de um agente só]
- Em 2.528 arquivos Python refatorados por agentes, 24% ganharam aviso novo do Pylint e 20% perderam algum. [estudo: 2026, sem comparação com pessoas]

Leitura prática: agente renomeia bem e raramente ataca a estrutura. Se a intenção é melhorar o desenho, diga **qual** problema de desenho some, e confira se sumiu.

## Fontes

- Complexidade cognitiva, validação: https://arxiv.org/abs/2007.12520
- Configuração dos lints do Clippy: https://doc.rust-lang.org/clippy/lint_configuration.html
- Pontos quentes: https://codescene.com/blog/prioritize-technical-debt/
- *Code Red*: https://arxiv.org/abs/2203.04374
- Fowler, qualidade vale o custo?: https://martinfowler.com/articles/is-quality-worth-cost.html
- Refatoração por agentes, Java: https://arxiv.org/abs/2511.04824
- Refatoração por agentes, Python: https://arxiv.org/abs/2605.21453
- `cargo mutants`: https://mutants.rs/in-diff.html
