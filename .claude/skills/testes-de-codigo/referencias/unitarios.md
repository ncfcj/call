# Testes unitários

Um teste unitário confere **um comportamento**, roda em milissegundos e não depende de nada de fora. "Unidade" é o comportamento, não a função: um teste que passa por três funções nossas continua unitário. Fowler chama de *sociável* o teste que usa os colaboradores de verdade e de *solitário* o que troca todos por dublês. [artigo] **Prefira o sociável.**

## Forma

```rust
#[derive(Default)]
struct Fila { itens: Vec<u32>, limite: usize }

impl Fila {
    fn com_limite(limite: usize) -> Self { Self { limite, ..Self::default() } }
    /// Cheia, solta o mais velho.
    fn poe(&mut self, quadro: u32) -> Option<u32> {
        self.itens.push(quadro);
        (self.itens.len() > self.limite).then(|| self.itens.remove(0))
    }
}

// #[test]
fn fila_cheia_solta_o_quadro_mais_velho() {
    // Preparar
    let mut fila = Fila::com_limite(2);
    fila.poe(1);
    fila.poe(2);

    // Agir
    let solto = fila.poe(3);

    // Conferir
    assert_eq!(solto, Some(1));
    assert_eq!(fila.itens, [2, 3]);
}
fila_cheia_solta_o_quadro_mais_velho();
```

- **Preparar, agir, conferir**, nessa ordem, com uma linha vazia entre eles. Os comentários só entram quando a divisão não é óbvia.
- **Uma ação por teste.** Várias conferências do mesmo resultado são normais. "E depois faz outra coisa" é outro teste.
- **O nome é a frase da regra**: `fila_cheia_solta_o_quadro_mais_velho`, e não `test_poe_2`. Quem lê só o nome no CI já sabe o que quebrou. No servidor do Call os nomes são em inglês, no Nexus em português: siga o arquivo.
- **Sem lógica:** nada de `if`, de laço que decide ou de conta esperta. Teste com lógica precisa de teste. [livro]
- **Repetir é melhor que esconder** (*DAMP*, e não *DRY*): o que importa para o caso fica visível no corpo. O que não importa vai para um ajudante com valores padrão. [livro]

```rust
#[derive(Clone)]
struct Membro { nome: String, cargo: &'static str, silenciado: bool }

/// Um membro comum. O teste muda só o que interessa a ele.
fn membro() -> Membro { Membro { nome: "bia".into(), cargo: "membro", silenciado: false } }

fn pode_falar(m: &Membro) -> bool { !m.silenciado }

let calada = Membro { silenciado: true, ..membro() };
assert!(!pode_falar(&calada));
assert!(pode_falar(&membro()));
```

## O que conferir

Do melhor para o pior:

1. **O valor devolvido.** Função pura: entra dado, sai dado. É o teste mais fácil de ler e o que menos quebra à toa.
2. **O estado depois**, pela interface pública.
3. **A chamada feita a outra parte.** Só quando a chamada **é** o resultado. Veja [dubles.md](dubles.md).

Se é difícil testar, o problema costuma ser o desenho. O conserto usual é separar decidir de fazer: uma função recebe os dados e devolve a decisão, outra executa. No Call, `State::apply(evento, agora) -> Vec<Effect>`, do `crates/mobile`, é assim: a regra devolve os efeitos e não chama ninguém. [nosso]

## Rust na prática

| Onde | Para quê | Vê o que é privado |
|---|---|---|
| `mod tests` no fim do arquivo, com `#[cfg(test)]` | Regra do módulo | sim |
| `src/x_tests.rs`, declarado com `#[cfg(test)] mod` | O mesmo, quando o bloco fica grande | sim |
| `tests/*.rs` | A interface pública, como quem usa de fora | não |
| Exemplo em `///` | Ensinar o uso, e provar que o exemplo roda | não |

- **Cada arquivo em `tests/` vira um executável próprio**, que o Cargo liga separado e roda um depois do outro. Com muitos arquivos, junte: `tests/it/main.rs` com um `mod` por assunto. No próprio Cargo isso cortou o tempo de compilação dos testes em cerca de 3 vezes. [artigo]
- Ajudante compartilhado fica em `tests/common/mod.rs`. `tests/common.rs` viraria mais um executável. [oficial]
- O que está só no `main.rs` não pode ser importado por `tests/`. Deixe o `main` fino e ponha o resto na biblioteca. [oficial]
- Os testes de um executável rodam **em paralelo, no mesmo processo**: variável global, variável de ambiente e diretório atual são compartilhados. Passe por parâmetro.
- `#[should_panic(expected = "...")]` sempre com o texto. Sem ele, qualquer `panic` serve, até o errado.
- `assert_eq!(obtido, esperado, "contexto")`: em tipos nossos, derive `Debug` e `PartialEq`. Um `assert!(a == b)` que falha não diz os valores.
- Teste pode devolver `Result` e usar `?`. `unwrap` em teste também está certo: a falha aponta a linha.
- `assert!(matches!(x, Erro::Prazo { .. }))` para conferir a variante sem amarrar os campos.

Snapshot com `insta` serve para saída grande e estável (texto formatado, árvore, JSON): `assert_snapshot!(valor, @"...")` guarda o esperado na própria linha. No CI ele não grava nada, só compara. [oficial] Leia cada diferença antes de aceitar com `cargo insta review`. Tire do snapshot hora, id e caminho.

## Sinais de teste ruim

| Sinal | O que fazer |
|---|---|
| Quebra quando renomeio algo interno | Testar pela interface pública |
| Precisa de cinco dublês | A unidade conversa demais: separar decisão de execução |
| Falha e ninguém entende por quê | Nome de regra, contexto no `assert`, uma ação só |
| Preparação de 40 linhas | Ajudante com padrão, ou desenho menor |
| Só confere `is_ok()` | Conferir o valor |
| Só passa com os outros, ou só sozinho | Estado compartilhado: [instaveis.md](instaveis.md) |
| Repete a conta do código | Resultado escrito à mão: [casos.md](casos.md) |
| Função pública só para o teste | Testar por quem a usa, ou mover a regra para um tipo próprio |

## Fontes

- *Software Engineering at Google*, capítulo 12: https://abseil.io/resources/swe-book/html/ch12.html
- Organização de testes, livro do Rust: https://doc.rust-lang.org/stable/book/ch11-03-test-organization.html
- Um executável de integração só: https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html
- Solitário e sociável: https://martinfowler.com/articles/2021-test-shapes.html
- `insta`: https://docs.rs/insta/latest/insta/
- Livros: Khorikov, Beck, Meszaros, em [bibliografia.md](bibliografia.md)
