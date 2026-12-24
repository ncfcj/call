# Armadilhas: quando "só mover o código" muda o comportamento em Rust

O compilador pega quase todo erro de mover código. Esta lista é do que **compila e muda**. Todos os exemplos foram rodados com o Rust 1.100.1, edição 2024. [medido]

## Trava solta antes da hora

Extrair duas funções de um trecho com trava divide uma operação em duas. Entre elas, outra thread entra.

```rust
use std::{collections::HashMap, sync::Mutex};

struct Chamadas { mapa: Mutex<HashMap<u32, &'static str>> }

impl Chamadas {
    fn toca(&self, id: u32) -> bool { self.mapa.lock().unwrap().get(&id) == Some(&"tocando") }
    fn tira(&self, id: u32) -> Option<&'static str> { self.mapa.lock().unwrap().remove(&id) }

    /// Errado: entre `toca` e `tira`, alguém pode atender, e a chamada atendida é derrubada.
    fn expira_errado(&self, id: u32, no_meio: impl FnOnce(&Self)) -> bool {
        if !self.toca(id) { return false; }
        no_meio(self); // o que outra thread faria aqui
        self.tira(id).is_some()
    }

    /// Certo: conferir e tirar sob a mesma trava.
    fn expira(&self, id: u32) -> bool {
        let mut mapa = self.mapa.lock().unwrap();
        mapa.get(&id) == Some(&"tocando") && mapa.remove(&id).is_some()
    }
}

let chamadas = Chamadas { mapa: Mutex::new(HashMap::from([(1, "tocando"), (2, "atendida")])) };
let atende = |c: &Chamadas| { c.mapa.lock().unwrap().insert(1, "atendida"); };
assert!(chamadas.expira_errado(1, atende)); // derrubou uma chamada já atendida
assert!(!chamadas.expira(2));
```

Para extrair sem abrir a trava, a função nova recebe `&mut HashMap`, já de dentro dela. O `server/src/calls.rs` do Call segue a forma certa: `decline` e `expire` conferem e tiram sob uma trava só. [nosso]

## `_` não é `_guarda`

`let _ = x()` solta o valor **na hora**. `let _guarda = x()` solta no fim do bloco. Para travas da biblioteca padrão, o compilador recusa `let _ =`. Para um tipo nosso, fica calado.

```rust
use std::cell::Cell;

struct Aberto<'a>(&'a Cell<bool>);
impl<'a> Aberto<'a> { fn novo(c: &'a Cell<bool>) -> Self { c.set(true); Self(c) } }
impl Drop for Aberto<'_> { fn drop(&mut self) { self.0.set(false) } }

let aberto = Cell::new(false);
{
    let _ = Aberto::novo(&aberto);
    assert!(!aberto.get()); // já fechou
    let _guarda = Aberto::novo(&aberto);
    assert!(aberto.get()); // fica até o fim do bloco
}
assert!(!aberto.get());
```

## Passar por valor encerra a vida do que foi passado

Uma função extraída que recebe `T` solta `T` quando **ela** termina, e não quando termina quem chamou. O som para, o arquivo fecha, a tarefa perde o cancelador. Receba `&T` ou devolva o valor.

```rust
use std::rc::Rc;

fn prepara(som: Rc<()>) { let _ = &som; }
fn prepara_sem_tomar(_som: &Rc<()>) {}

let som = Rc::new(());
let fraco = Rc::downgrade(&som);
prepara_sem_tomar(&som);
assert!(fraco.upgrade().is_some());
prepara(som);
assert!(fraco.upgrade().is_none()); // acabou junto com a função
```

## Trocar `if let` por `match` segura a trava por mais tempo

Na edição 2024, o temporário de `if let` é solto antes do `else`. No `match`, dura até o fim dele. [oficial]

```rust
use std::sync::Mutex;

let valor = Mutex::new(None::<u32>);

let livre_no_else = if let Some(_v) = *valor.lock().unwrap() { false } else { valor.try_lock().is_ok() };
let livre_no_match = match *valor.lock().unwrap() { Some(_v) => false, None => valor.try_lock().is_ok() };
assert!(livre_no_else);
assert!(!livre_no_match); // com `lock` em vez de `try_lock`, travaria para sempre
```

Se a trava não precisa durar, copie o valor antes: `let atual = *valor.lock().unwrap();`.

## Laço que virou iterador e parou no meio

`all`, `any`, `find` e `collect::<Result<_, _>>()` param no primeiro resultado que decide. Se a volta tem efeito, os outros itens ficam sem ele. E `map` sem ninguém consumindo não roda nada.

```rust
let mut enviados = Vec::new();
let mut envia = |n: i32| { enviados.push(n); n != 1 };

let mut tudo_certo = true;
for n in [1, 2, 3] { tudo_certo &= envia(n); } // tenta todos
let tudo_certo_2 = [1, 2, 3].into_iter().all(&mut envia); // para no 1

assert_eq!((tudo_certo, tudo_certo_2), (false, false)); // mesmo retorno
assert_eq!(enviados, [1, 2, 3, 1]); // efeito diferente
```

Regra: volta com efeito fica no `for`. Pelo mesmo motivo, trocar `&` por `&&`, ou `unwrap_or_else(f)` por `unwrap_or(f())`, muda **se** `f` roda.

## Um `?` novo pula a limpeza

Extrair código e devolver `Result` cria saídas antecipadas. O que vinha depois pode não rodar. Limpeza que precisa sempre acontecer vai num `Drop`.

```rust
use std::cell::Cell;

fn trabalho(falha: bool) -> Result<(), &'static str> { if falha { Err("caiu") } else { Ok(()) } }

fn errado(ocupado: &Cell<bool>, falha: bool) -> Result<(), &'static str> {
    ocupado.set(true);
    trabalho(falha)?; // sai daqui com `ocupado` ligado
    ocupado.set(false);
    Ok(())
}

struct Ocupado<'a>(&'a Cell<bool>);
impl Drop for Ocupado<'_> { fn drop(&mut self) { self.0.set(false) } }

fn certo(ocupado: &Cell<bool>, falha: bool) -> Result<(), &'static str> {
    ocupado.set(true);
    let _ocupado = Ocupado(ocupado);
    trabalho(falha)
}

let ocupado = Cell::new(false);
assert!(errado(&ocupado, true).is_err());
assert!(ocupado.get()); // preso para sempre
ocupado.set(false);
assert!(certo(&ocupado, true).is_err());
assert!(!ocupado.get());
```

## Reordenar ou renomear campos

A ordem e o nome dos campos podem ser parte do contrato:

| O que você muda | O que muda junto |
|---|---|
| Ordem de campos ou variantes com `derive(PartialOrd, Ord)` | O resultado de comparar e ordenar |
| Ordem de campos com `Drop` | A ordem em que são soltos (a da declaração) [oficial] |
| Ordem em `repr(C)` | A disposição na memória, e quem usa por FFI |
| Ordem em formato binário posicional (`bincode`, `postcard`) | A leitura de tudo o que já foi gravado |
| Nome de campo ou variante com `serde` | O JSON. Guarde o antigo com `#[serde(rename = "...")]` ou aceite os dois com `alias` |
| Nome de função exportada pelo UniFFI | O código Kotlin que a chama |

```rust
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct PorVersao { maior: u32, menor: u32 }
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Trocada { menor: u32, maior: u32 }

assert!(PorVersao { maior: 1, menor: 9 } < PorVersao { maior: 2, menor: 0 });
assert!(Trocada { maior: 1, menor: 9 } > Trocada { maior: 2, menor: 0 });
```

```rust
#[derive(serde::Deserialize)]
struct Antigo { #[allow(dead_code)] apelido: String }
#[derive(serde::Deserialize)]
struct Novo { #[serde(alias = "apelido")] nome: String }
#[derive(serde::Serialize)]
struct NovoEnvia { #[serde(rename = "apelido")] nome: String }

let velho = r#"{"apelido":"Ana"}"#;
assert_eq!(serde_json::from_str::<Novo>(velho).unwrap().nome, "Ana"); // lê o antigo
let enviado = serde_json::to_string(&NovoEnvia { nome: "Ana".into() }).unwrap();
assert!(serde_json::from_str::<Antigo>(&enviado).is_ok()); // o antigo lê o novo
```

## Reordenar contas

Inteiro trunca, e ponto flutuante arredonda. Reescrever a expressão "igual" muda o número.

```rust
let ms: u64 = 1_500;
assert_eq!(ms / 1_000 * 48, 48);
assert_eq!(ms * 48 / 1_000, 72);

let (a, b, c) = (1e8_f32, -1e8_f32, 1.0_f32);
assert_eq!((a + b) + c, 1.0);
assert_eq!(a + (b + c), 0.0);
```

## Async

- **Dois `.await` no lugar de um** abrem um ponto a mais em que a tarefa pode ser cancelada ou outra pode rodar. O estado precisa estar inteiro em cada um.
- **Mover um futuro para dentro do `select!`** faz com que ele seja descartado quando outro ramo vence. Se já tinha lido meia mensagem, ela se perde. Guarde o futuro fora do laço com `pin!` ou mova o trabalho para uma tarefa.
- **Trocar `tokio::spawn` por chamada direta** passa a cancelar junto com quem chama, e a esperar. O contrário deixa a tarefa solta.
- **`try_join!`** abandona os outros quando um falha. `join!` espera todos.

```rust
use std::{cell::Cell, time::Duration};

#[tokio::main(flavor = "current_thread", start_paused = true)]
async fn main() {
let etapas = Cell::new(0);
let grava = async {
    etapas.set(1);
    tokio::time::sleep(Duration::from_secs(1)).await; // cancelado aqui
    etapas.set(2);
};
let venceu = tokio::time::timeout(Duration::from_millis(10), grava).await.is_err();
assert!(venceu);
assert_eq!(etapas.get(), 1); // metade feita
}
```

## Código que parece morto

Antes de apagar, confira se não é usado por:

- outro sistema: `cfg(windows)`, `cfg(target_os = "android")`, `cfg(debug_assertions)`;
- outra linguagem: função do UniFFI, comando em script, workflow do GitHub;
- um texto: `#[serde(default = "nome_da_funcao")]`, consulta SQL, nome lido do ambiente;
- quem lê o log: um painel ou roteiro de diagnóstico procura aquela frase;
- exemplos e testes: `cargo clippy --all-targets` inclui os dois. O lint `dead_code` só vê o alvo que está sendo compilado, e se cala para item `pub` de biblioteca.

## Trocas quase iguais

| De | Para | O que muda |
|---|---|---|
| `HashMap` | `BTreeMap` | A ordem ao percorrer, que no primeiro varia a cada execução |
| `sort` | `sort_unstable` | Itens iguais podem trocar de lugar |
| `get(i)` | `[i]` | Falta vira `panic` |
| `iter().max_by_key` | Laço com `>` | No empate, `max_by_key` fica com o último, e o laço com o primeiro |
| Dois vetores percorridos por índice | `zip` | `zip` para no menor, sem avisar |
| `match` exaustivo | `_ =>` | Variante nova deixa de dar erro de compilação |
| `x as u8` | `u8::try_from(x)` | Antes cortava os bits, agora devolve erro |

```rust
let itens = [("a", 2), ("b", 2)];
assert_eq!(itens.iter().max_by_key(|i| i.1).unwrap().0, "b");
let mut maior = itens[0];
for i in itens { if i.1 > maior.1 { maior = i; } }
assert_eq!(maior.0, "a");
assert_eq!([1, 2, 3].iter().zip([1, 2]).count(), 2);
assert_eq!(300_i32 as u8, 44);
assert!(u8::try_from(300_i32).is_err());
```

## Ferramentas não garantem

O "extrair função" dos editores recusa casos complexos ou gera código que não compila, e não promete manter o comportamento. [estudo: Britton e outros, 2026] Renomear pelo editor é seguro para o que o compilador vê, e cego para texto, SQL, JSON e scripts.

## Fontes

- Escopo dos temporários na edição 2024: https://doc.rust-lang.org/edition-guide/rust-2024/temporary-if-let-scope.html e https://doc.rust-lang.org/edition-guide/rust-2024/temporary-tail-expr-scope.html
- Ordem de destruição: https://doc.rust-lang.org/reference/destructors.html
- O que quebra quem usa a biblioteca: https://doc.rust-lang.org/cargo/reference/semver.html
- Cancelamento em async (Oxide): https://rfd.shared.oxide.computer/rfd/400
- Refatoração e equivalência em Rust: https://arxiv.org/abs/2601.19207
