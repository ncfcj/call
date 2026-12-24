# Análise estática

Confere o código sem rodar. É o teste mais barato: vale para todos os caminhos, inclusive os que ninguém exercitou, e responde em segundos. Não sabe se a regra de negócio está certa.

## A escada, do mais barato ao mais caro

1. **O tipo.** Estado impossível que não compila não precisa de teste. `enum` com dados, tipo novo para cada id, `#[must_use]` no que não pode ser ignorado.
2. **Formato** (`cargo fmt --check`). Acaba com a discussão.
3. **Lint** (`clippy`).
4. **Dependências** (`cargo deny`).
5. **Segurança** (CodeQL, busca de segredo).
6. **Os próprios workflows** (`actionlint`, `zizmor`).

## Clippy

| Grupo | O que é | Como usar |
|---|---|---|
| `correctness` | Errado quase com certeza | Já barra por padrão |
| `suspicious`, `style`, `complexity`, `perf` | Provável melhoria | Ligados. `-D warnings` no CI |
| `pedantic` | Exigente, com alarme falso | Escolha regra por regra |
| `restriction` | Proíbe coisas legítimas | **Nunca o grupo inteiro.** Só as que viram regra do projeto |
| `nursery` | Ainda em obras | Só pontualmente |

As recomendações sobre `pedantic`, `restriction` e `nursery` são da documentação do Clippy, exceto uma: ela aceita ligar o `pedantic` inteiro, com muitos `#[allow]`. [oficial] Nós preferimos escolher.

- As regras ficam em `[workspace.lints]` no `Cargo.toml`, e valem no computador e no CI.
- Exceção fica no menor lugar possível e com motivo. Prefira `#[expect(clippy::x, reason = "...")]`: ele avisa quando deixa de ser preciso.
- `cargo clippy --all-targets` inclui os testes. Sem isso, eles ficam de fora.
- Código de outro sistema (`#[cfg(windows)]`) só é conferido **naquele alvo**. Lint verde no Linux não diz nada sobre ele.

## Quando criar uma regra

O Google aprendeu, com milhares de pessoas, o que faz uma análise ser ouvida: [relato]

- O que conta é o **alarme falso percebido**: aviso que a pessoa não resolve, mesmo que esteja tecnicamente certo. O limite deles é 10% na revisão e **zero** no que barra a compilação.
- Aviso no lugar certo muda tudo: 74% dos problemas mostrados na compilação foram vistos como "de verdade", contra 21% dos achados em código já entregue. Um painel à parte não foi usado.
- Aviso bom é entendido sozinho e diz como consertar.

Consequência: **todo aviso ou barra, ou some.** Lista de 300 avisos amarelos é igual a nenhum.

Erro que apareceu duas vezes na revisão merece virar regra automática: um tipo, um lint, um `disallowed-methods` no `clippy.toml`, ou um teste que lê o código.

```toml
# clippy.toml: a hora entra por parâmetro, para o teste controlar.
disallowed-methods = [
  { path = "std::thread::sleep", reason = "bloqueia a thread do runtime" },
]
```

## Dependências

`cargo deny check` confere quatro coisas: vulnerabilidades e crates abandonados (`advisories`), licenças (`licenses`), crates proibidos e versões repetidas (`bans`), e de onde vem o código (`sources`). [oficial]

- A lista de exceções tem motivo escrito, e alguém a revê quando a dependência atualiza.
- **Rode também em horário marcado**, e não só no PR: a vulnerabilidade é publicada com o seu código parado.
- `Cargo.lock` no repositório e `--locked` no build de release.

## Segurança

- **CodeQL** segue o dado da entrada até o uso perigoso. Para Rust, cobre injeção de SQL e de comando, caminho controlado de fora, pedido a endereço controlado, segredo no log, TLS sem conferir e alocação sem limite, entre outras. [oficial]
- **Segredo no repositório:** ligue a busca e o bloqueio de push do GitHub. Segredo que vazou se **troca**, não se apaga do histórico.
- Análise estática não vê falta de autorização. "Quem pode?" se testa em [integracao.md](integracao.md).

## Workflows também são código

- `actionlint` acha erro de sintaxe e de expressão. `zizmor` acha problema de segurança: gatilho perigoso, permissão demais, action sem versão fixa, texto de fora dentro do `run`. [oficial]
- Mais em [ci.md](ci.md).

## Análise dinâmica (precisa rodar)

| Ferramenta | Acha |
|---|---|
| Miri | Comportamento indefinido, no que o teste executou |
| AddressSanitizer | Uso de memória inválida, inclusive em C chamado pelo Rust. Precisa do nightly |
| ThreadSanitizer | Corrida de dados. Precisa do nightly e de recompilar a biblioteca padrão |
| `cargo careful` | Conferências extras da biblioteca padrão, bem mais rápido que o Miri |

## Fontes

- Grupos do Clippy: https://doc.rust-lang.org/clippy/lints.html
- Análise estática no Google, CACM 2018: https://6826.csail.mit.edu/2020/papers/google-analysis-cacm.pdf
- `cargo-deny`: https://embarkstudios.github.io/cargo-deny/checks
- Consultas do CodeQL para Rust: https://codeql.github.com/codeql-query-help/rust/
- `zizmor`: https://docs.zizmor.sh/audits/
- Sanitizers: https://doc.rust-lang.org/unstable-book/compiler-flags/sanitizer.html
