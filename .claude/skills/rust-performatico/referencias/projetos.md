# Projetos para estudar

O que cada um ensina, com o arquivo por onde começar. As versões são as lidas em 23/12/2026. Copie a **ideia**. Antes de copiar código, confira a licença: o Call é MIT e público.

## Por legibilidade

**ripgrep 16.0** (busca em arquivos, Andrew Gallant)
- `crates/core/main.rs` tem uns 500 linhas e lê como um índice: `run` escolhe entre busca, listagem e ajuda, e cada caso é uma função.
- As opções passam por duas formas: a crua (`flags/lowargs.rs`) e a pronta para uso (`flags/hiargs.rs`). Quem busca nunca vê texto de linha de comando.
- O trabalho pesado mora em crates que servem a outros programas: `grep-searcher`, `ignore`, `grep-printer`.
- Os comentários explicam decisões, como por que trocar o alocador só no musl.

**rust-analyzer** (o suporte a Rust nos editores)
- O documento de arquitetura diz as **regras que não podem quebrar**, não só o mapa. Exemplo: digitar dentro de uma função nunca invalida o que se sabe das outras.
- O analisador nunca falha: devolve a árvore e a lista de erros.
- Quase todo teste é um texto de entrada e um de saída, por uma função `check`.

**axum 0.8** (servidor HTTP, usado no Call)
- Proíbe `unsafe` no crate inteiro. A assinatura da função já declara o que a rota precisa.

**Biblioteca padrão**
- O link "source" em cada página da documentação. Citada em mais de uma lista da comunidade como Rust idiomático e bem comentado. Comece por `Option`, `slice` e `VecDeque`, e pule a pasta `sys`.

**mini-redis** (servidor didático do time do `tokio`)
- O melhor começo para async: conexão, desligamento limpo e estado compartilhado com `Mutex` do `std` escondido atrás de métodos comuns.

## Por desempenho

**memchr 2.8**
- Escolhe a melhor versão (AVX2, SSE2 ou comum) na primeira chamada e guarda o ponteiro da função num atômico. As seguintes vão direto. Veja `src/arch/x86_64/memchr.rs`.
- Para achar um texto, procura primeiro o byte **mais raro** dele, com uma tabela de frequências. A ideia vale mais que a instrução.

**ripgrep, de novo**
- Extrai o pedaço literal da expressão e só chama o motor completo nas linhas candidatas.
- Escolhe `mmap` ou leitura com buffer conforme o caso, porque mediu os dois.
- O artigo de 2016 é uma aula de benchmark: explica cada teste, admite o viés do autor e mostra onde perde.

**regex-automata 0.4**
- Monta o autômato aos poucos, durante a busca, com um limite de memória definido. Trabalho adiado e com teto.

**hashbrown 0.17** (o `HashMap` por dentro)
- Um byte de controle por item, conferido em grupos de 16 com SSE2. A maior parte das comparações erradas morre ali, sem tocar no item.

**rtrb 0.4** (fila circular para áudio)
- Um arquivo que cabe numa tarde. Cada lado guarda uma cópia do índice do outro e só relê o atômico quando a cópia diz que encheu ou esvaziou. Os índices ficam em linhas de cache separadas.

**bevy_ecs 0.20** (motor de jogo)
- Guarda componentes em tabelas, para percorrer rápido, ou em conjuntos esparsos, para inserir e remover rápido. Quem usa escolhe por componente. É AoS contra SoA como decisão de projeto.

**str0m 0.26** (WebRTC, usado no Nexus)
- Uma grande máquina de estados sem socket, sem thread e sem relógio próprio, com `unsafe` proibido. É por isso que o Nexus testa conexão em rede simulada.

**rayon** e **tokio**
- `rayon`: laço comum vira paralelo trocando `iter` por `par_iter`. `tokio`: a documentação do módulo `runtime` conta como as filas funcionam, com os números.

## Casos em produção

| Caso | O que se aprendeu |
|---|---|
| **Discord**, serviço de mensagens lidas, de Go para Rust | O coletor varria um cache enorme e causava picos a cada 2 minutos. Sem coletor, a memória sai na hora do descarte. O ganho cresceu depois, ao trocar o `HashMap` do cache por `BTreeMap`, que gastava menos memória, e ao copiar menos [relato] |
| **Cloudflare Pingora**, no lugar do NGINX | 70% menos CPU e 67% menos memória. A maior causa da melhora de resposta foi a **arquitetura**: threads dividem as conexões abertas, e um cliente foi de 87,1% para 99,92% de reuso [relato] |
| **Zed**, editor com interface própria na GPU | Só cinco formas básicas, cada uma com o seu shader e desenhada em lote. As letras ficam num atlas, reaproveitadas [relato] |
| **PostHog**, `rayon` dentro do `tokio` | Misturar conta pesada com espera de rede derruba as duas. Separe as threads [relato] |
| **O próprio `rustc`** | Anos de ganhos pequenos somados: caminho rápido para o caso comum, menos alocação, trabalho só quando pedido. Um valor calculado só para uma linha de depuração custava mais de 3% das instruções num dos testes [relato] |

O padrão entre eles: **o ganho grande veio de mudar a estrutura** (menos cópias, menos conexões, menos trabalho). A linguagem tirou o teto, não fez o serviço sozinha.

## Como estudar um projeto

1. Leia o documento de arquitetura e o `Cargo.toml`: os crates mostram as fronteiras.
2. Rode os testes e escolha um que cubra o que lhe interessa.
3. Siga **um** caminho de ponta a ponta.
4. Procure comentários com "because", "we don't" e "SAFETY": é onde estão as decisões.
5. Olhe o histórico do trecho estranho. O motivo costuma estar no PR.

## Fontes

- ripgrep: https://github.com/BurntSushi/ripgrep, https://burntsushi.net/ripgrep/
- rust-analyzer: https://fuchsia.googlesource.com/third_party/github.com/rust-lang/rust-analyzer/+/HEAD/docs/dev/architecture.md
- mini-redis: https://github.com/tokio-rs/mini-redis
- memchr: https://docs.rs/memchr. regex-automata: https://docs.rs/regex-automata. rtrb: https://docs.rs/rtrb
- hashbrown: https://github.com/rust-lang/hashbrown. bevy_ecs: https://docs.rs/bevy_ecs. str0m: https://docs.rs/str0m
- Discord: https://discord.com/blog/why-discord-is-switching-from-go-to-rust
- Pingora: https://blog.cloudflare.com/how-we-built-pingora-the-proxy-that-connects-cloudflare-to-the-internet/
- Zed: https://zed.dev/blog/videogame, https://zed.dev/blog/120fps
- PostHog: https://posthog.com/blog/untangling-rayon-and-tokio
- rustc: https://nnethercote.github.io/2025/12/05/how-to-speed-up-the-rust-compiler-in-december-2025.html
- Listas da comunidade: https://users.rust-lang.org/t/reading-high-quality-code/137997, https://users.rust-lang.org/t/well-written-code-examples/84851
