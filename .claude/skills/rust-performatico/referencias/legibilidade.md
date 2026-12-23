# Código que se lê bem

Os fundamentos de engenharia ficam na skill própria. Aqui está o que é particular do Rust.

## O tipo conta a história

```rust
use std::time::Duration;

/// Antes: conecta("sala", 5, true, false). O que é 5? O que é true?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct IdSala(u64);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Microfone { Ligado, Mudo }

struct Entrada { sala: IdSala, espera: Duration, microfone: Microfone }

fn entra(pedido: &Entrada) -> String {
    format!("{:?} {:?} {:?}", pedido.sala, pedido.espera, pedido.microfone)
}

let pedido = Entrada { sala: IdSala(7), espera: Duration::from_secs(5), microfone: Microfone::Mudo };
assert!(entra(&pedido).contains("Mudo"));
```

- **Tipo novo** (`IdSala`) impede trocar dois `u64` de lugar, e não custa nada em execução.
- **`enum` em vez de `bool`** em parâmetro. **`Duration` em vez de número** solto. Unidade no nome quando o tipo não diz: `taxa_kbps`.
- **Estado como `enum`**, com os dados dentro da variante que os usa. Assim não existe "conectado sem endereço".
- **Confira na fronteira, uma vez,** e devolva um tipo que já prova a condição. O resto do código não confere de novo.
- `match` sem `_` em `enum` nosso: a variante nova aparece como erro de compilação em cada lugar que precisa tratá-la.

## Funções

- Peça o que usa: `&str`, `&[T]`, `&Path`, `impl Iterator`. Quem vai guardar o valor pede o valor, para quem chama decidir se copia (`C-CALLER-CONTROL`).
- **Suba o `if`, desça o `for`.** Não receba `Option<T>` para não fazer nada no `None`: receba `T` e deixe quem chama decidir. Prefira operar em lote.
- Retorno cedo e `let ... else` no lugar de recuo dentro de recuo.
- Iterador quando a frase fica clara. Laço quando há estado, erro no meio ou mais de uns quatro passos encadeados. O desempenho é o mesmo na prática.
- Muitos parâmetros viram um `struct` de configuração. `builder` só quando há valores opcionais de verdade.
- Genérico precisa de segundo uso real. Até lá, tipo concreto.
- Nomes de conversão: `as_` empresta de graça, `to_` faz trabalho, `into_` consome.

## Erros

| Situação | Faça |
|---|---|
| Rede caiu, arquivo não existe, entrada inválida | `Result`, com contexto |
| Condição que só um bug nosso quebra | `expect("por que isto sempre vale")` ou `assert!` |
| Biblioteca | `enum` de erro próprio (`thiserror`), sem expor o tipo da dependência |
| Topo do aplicativo | Mensagem para a pessoa e a cadeia completa no log |

```rust
use std::{fs, io, path::{Path, PathBuf}};

#[derive(Debug, thiserror::Error)]
enum ErroConfig {
    #[error("não consegui ler {caminho}")]
    Leitura { caminho: PathBuf, #[source] causa: io::Error },
    #[error("porta inválida: {0:?}")]
    Porta(String),
}

fn porta(caminho: &Path) -> Result<u16, ErroConfig> {
    let texto = fs::read_to_string(caminho)
        .map_err(|causa| ErroConfig::Leitura { caminho: caminho.to_owned(), causa })?;
    let texto = texto.trim();
    texto.parse().map_err(|_| ErroConfig::Porta(texto.to_owned()))
}

let erro = porta(Path::new("/nao/existe")).unwrap_err();
assert!(erro.to_string().contains("/nao/existe"));
```

O critério de Andrew Gallant, autor do ripgrep: `panic` só para bug, e `unwrap` é aceitável quando a falha seria um bug. Em testes e exemplos, também. [artigo]

## Módulos

- Um módulo tem um assunto e uma frase de `//!` que diz o quê e o porquê. Diga também o que ele **não** sabe: "não conhece a biblioteca WebRTC".
- Comece privado. `pub(crate)` antes de `pub`.
- O lado de fora fica fino e o miolo não faz I/O. No rust-analyzer, só o crate de cima conhece o protocolo do editor, e a análise não lê disco. [artigo] No Nexus, só o `nexus-transporte` conhece a biblioteca WebRTC. [nosso]
- Arquivo de milhares de linhas não é erro por si, mas misturar assuntos é.
- Ordem no arquivo: o que é público e importante primeiro, detalhe depois.

## Comentários

Comente o **porquê**, o limite e o que surpreende. O código já diz o quê. Bom exemplo, de `desktop/src/video.rs`: conta que antes cada quadro virava uma textura nova, quanto isso pesava e por que mudou. Número mágico vira constante com nome e origem.

Toda função pública que falha, entra em `panic` ou é `unsafe` documenta isso em `# Errors`, `# Panics` e `# Safety`.

## Testes

- Teste o comportamento pela interface pública, com nome de frase: `quadro_velho_cai_quando_chega_outro`.
- Passe a hora como argumento e a aleatoriedade por semente. Teste que dorme é lento e falha às vezes.
- Exemplo de documentação (`///`) compila e roda: use para o uso normal.
- `proptest` para propriedade ("codificar e decodificar devolve o mesmo"). `cargo fuzz` para quem lê bytes da rede.
- Não use `#[ignore]` para esconder defeito: afirme o comportamento errado e escreva o que falta. É a regra do rust-analyzer. [artigo]

```rust
use std::time::{Duration, Instant};

struct Espera { ate: Instant }
impl Espera {
    fn nova(agora: Instant, prazo: Duration) -> Self { Self { ate: agora + prazo } }
    fn venceu(&self, agora: Instant) -> bool { agora >= self.ate } // a hora entra de fora
}
let zero = Instant::now();
let espera = Espera::nova(zero, Duration::from_secs(20));
assert!(!espera.venceu(zero + Duration::from_secs(19)));
assert!(espera.venceu(zero + Duration::from_secs(20))); // 20 s testados sem dormir
```

## Lints

- `cargo fmt` encerra a discussão de formato. `clippy` com `-D warnings` no CI.
- Prefira `#[expect(lint, reason = "...")]` a `#[allow]`: ele avisa quando a exceção deixa de ser necessária.
- Do grupo `pedantic`, escolha regra por regra. O grupo inteiro traz ruído.

## Quando desempenho e legibilidade brigam

1. Escreva a versão clara e meça.
2. Se precisar da rápida, esconda-a atrás da mesma assinatura.
3. Guarde a clara como referência nos testes e compare as duas saídas, com entradas variadas.
4. Diga no comentário quanto se ganhou, onde e quando.

## Fontes

- Diretrizes de API: https://rust-lang.github.io/api-guidelines/checklist.html
- Guia de estilo: https://doc.rust-lang.org/style-guide/
- Estilo do rust-analyzer: https://git.peppe.rs/languages/rust-analyzer/plain/docs/dev/style.md
- Arquitetura do rust-analyzer: https://fuchsia.googlesource.com/third_party/github.com/rust-lang/rust-analyzer/+/HEAD/docs/dev/architecture.md
- `if` para cima e `for` para baixo: https://matklad.github.io/2023/11/15/push-ifs-up-and-fors-down.html
- `unwrap`: https://burntsushi.net/unwrap/
- Diretrizes da Microsoft: https://microsoft.github.io/rust-guidelines/
