# Como o Rust funciona por baixo

O que o compilador garante, o que ele não garante e quanto cada escolha custa na máquina.

## O modelo em uma página

- **Posse:** cada valor tem um dono. Quando o dono sai de escopo, o valor é destruído ali, num ponto conhecido na compilação. Não há coletor de lixo nem pausa que ele causaria.
- **Mover** copia os bytes do próprio valor e proíbe o uso do original. Mover um `Vec` copia três palavras (ponteiro, tamanho e capacidade), não os elementos. Mover um `[u8; 65536]` copia, em princípio, os 64 KiB: o otimizador pode evitar a cópia, mas não há garantia.
- **Emprestar** custa um ponteiro. `&T` promete que ninguém muda o valor (fora de `UnsafeCell`) e `&mut T` promete acesso exclusivo. [oficial]
- **Essas promessas também valem para o otimizador.** Com `&mut` exclusivo, ele pode guardar um valor em registrador e vetorizar um laço sem temer que outro ponteiro mexa no mesmo lugar. Por isso quebrar a regra com `unsafe` é comportamento indefinido mesmo quando "funciona". [oficial]
- **Tempo de vida** existe só na compilação. Não gera código.

O nome disso é *abstração de custo zero*: iterador, fechamento e genérico viram código direto. Vale no release. Sem otimização, cada camada é uma chamada de verdade.

## Tamanho e formato dos tipos

- O padrão, `repr(Rust)`, não garante a ordem dos campos, e o formato pode mudar a cada compilação. O compilador aproveita para reduzir o preenchimento, então **não reordene campos à mão** para economizar. [oficial]
- Use `#[repr(C)]` quando o formato importa: FFI, buffer da GPU, memória compartilhada. Aí a ordem volta a ser sua.
- `Option<&T>`, `Option<Box<T>>` e `Option<NonZeroU32>` têm o mesmo tamanho do tipo de dentro: o zero, que seria inválido, representa o `None`. [oficial]
- Um `enum` ocupa ao menos o tamanho da maior variante. Se a grande for rara, ponha-a numa `Box`.

```rust
use std::mem::size_of;
use std::num::NonZeroU32;

#[repr(C)]
struct OrdemFixa { a: u8, b: u32, c: u8 }
struct OrdemLivre { a: u8, b: u32, c: u8 }

assert_eq!(size_of::<OrdemFixa>(), 12);
assert!(size_of::<OrdemLivre>() <= 12); // hoje são 8, mas não é garantido
assert_eq!(size_of::<Option<NonZeroU32>>(), 4);
assert_eq!(size_of::<Option<Box<u8>>>(), size_of::<Box<u8>>());

enum Pesado { Raro([u8; 1000]), Comum(u32) }
enum Leve { Raro(Box<[u8; 1000]>), Comum(u32) }
assert!(size_of::<Pesado>() > 1000);
assert!(size_of::<Leve>() <= 16);
```

Num tipo quente, trave o tamanho com uma asserção na compilação. Quem o aumentar sem querer descobre na hora:

```rust
struct Pacote { dados: Box<[u8]>, sequencia: u16, camada: u8 }
const _: () = assert!(size_of::<Pacote>() <= 24);
```

## Genérico, `dyn` ou `enum`

| Forma | Como chama | Custa | Use quando |
|---|---|---|---|
| Genérico (`impl Trait`, `<T: Trait>`) | Direto, pode ser embutido | Uma cópia do código por tipo; compila mais devagar | O tipo é conhecido na compilação e o caminho é quente |
| `dyn Trait` | Pela tabela de métodos | Chamada indireta, que quase sempre impede embutir | Os tipos variam em execução, ou a chamada é por bloco |
| `enum` | `match` | Precisa listar todas as variantes | O conjunto é fechado |

O custo grande do `dyn` não é o salto, é **perder o que vem depois de embutir**, como a vetorização. Aplicar um ganho em 48 mil amostras ficou de 10 a 15 vezes mais lento chamando o `dyn` por amostra. [medido] A saída é chamar por bloco:

```rust
trait Efeito { fn aplica(&self, bloco: &mut [f32]); }

struct Ganho(f32);
impl Efeito for Ganho {
    fn aplica(&self, bloco: &mut [f32]) {
        for x in bloco { *x *= self.0; } // o laço está dentro: vetoriza
    }
}

let cadeia: Vec<Box<dyn Efeito>> = vec![Box::new(Ganho(0.5)), Box::new(Ganho(2.0))];
let mut bloco = [1.0f32; 480];
for efeito in &cadeia { efeito.aplica(&mut bloco); } // uma chamada indireta por bloco
assert_eq!(bloco[0], 1.0);
```

Para uma função genérica grande, deixe uma casca fina genérica chamando um miolo comum. É o que o guia do rust-analyzer recomenda para não pagar compilação repetida. [artigo]

## Destruição (`Drop`)

- Variáveis morrem na ordem inversa da declaração. Campos de um `struct` morrem na ordem declarada. [oficial] Se um campo depende de outro, a ordem no `struct` importa.
- **Temporário vive mais do que parece.** Num `match fila.lock().unwrap().pop() { ... }`, a trava dura o `match` inteiro. Na edição 2024, o `if let` solta o temporário antes do `else`, mas ainda o segura no corpo do `if`. [oficial]

```rust
use std::sync::Mutex;
let fila = Mutex::new(vec![1, 2, 3]);

// A trava sai no fim desta linha, antes do trabalho demorado.
let item = fila.lock().unwrap().pop();
if let Some(n) = item {
    assert_eq!(n, 3);
    assert!(fila.try_lock().is_ok());
}
```

- Destruir uma árvore ou um `Vec` enorme custa tempo. Num caminho com prazo, mande o valor para outra thread destruir.
- `Drop` não devolve erro. Quem precisa saber se fechou bem oferece um método explícito, como o `flush`.

## Números

- Soma que estoura: `panic` no desenvolvimento, volta ao começo no release (`overflow-checks = false`). [oficial] Nunca é comportamento indefinido, mas pode ser um valor errado em silêncio.
- Diga a intenção: `checked_*` para tratar, `saturating_*` para limitar (áudio, taxa), `wrapping_*` para dar a volta (hash, número de sequência).
- `as` corta sem avisar. De `f32` para inteiro, ele satura, e `NaN` vira zero.

```rust
// Números de sequência de 16 bits dão a volta: a distância é que diz quem é mais novo.
fn mais_novo(a: u16, b: u16) -> bool {
    a != b && a.wrapping_sub(b) < 0x8000
}
assert!(mais_novo(3, 65_534));
assert_eq!(32_000i16.saturating_add(1_000), i16::MAX);
assert_eq!(300u32 as u8, 44);
assert!(u8::try_from(300u32).is_err());
```

## `async` por baixo

- Uma `async fn` não roda ao ser chamada: devolve um valor, a *future*, que é uma máquina de estados. Ela só anda quando alguém chama `poll`.
- O tamanho dela inclui **tudo que continua vivo em algum `.await`**. Um buffer local de 64 KiB que atravessa um `.await` mora dentro da future, e futures aninhadas somam. O projeto Rust trata esse crescimento como problema em aberto em 2026. [oficial]

```rust
async fn pausa() {}

async fn gorda() -> u8 {
    let buffer = [0u8; 16 * 1024];
    pausa().await;
    buffer[0]
}
async fn magra() -> u8 {
    let buffer = vec![0u8; 16 * 1024];
    pausa().await;
    buffer[0]
}
assert!(size_of_val(&gorda()) >= 16 * 1024);
assert!(size_of_val(&magra()) < 128);
```

- **Cancelar é destruir.** Largar uma future a interrompe no `.await` em que estava. No `select!`, o ramo que perde é cancelado. O que já foi tirado de um socket ou de uma fila e estava só numa variável local se perde. Guarde o estado fora da future ou use operações documentadas como seguras para cancelar.

## `unsafe`

`unsafe` não desliga o verificador. Ele libera poucas operações a mais e passa a responsabilidade para você. Continua sendo comportamento indefinido, entre outros: [oficial]

- corrida de dados;
- ler ou escrever por ponteiro solto ou desalinhado;
- ter duas `&mut` para o mesmo lugar, ou mudar o que está atrás de uma `&T`;
- criar um valor inválido: `bool` que não é 0 nem 1, inteiro lido de memória não inicializada, `enum` com discriminante inexistente;
- chamar código compilado para uma instrução que o processador não tem.

Regras:

1. Uma função segura precisa ser segura para **qualquer** chamada. Se depende de quem chama, marque-a `unsafe` e documente em `# Safety`.
2. `UnsafeCell`, direta ou por `Cell`, `Mutex` e atômicos, é a única forma permitida de mudar através de `&T`.
3. Mantenha o `unsafe` num módulo pequeno: quem lê só o bloco não vê o código seguro ao lado que quebra a condição.
4. Teste com o Miri (`cargo +nightly miri test`). Ele acha muita coisa, mas só no caminho que o teste executa, e não passa por FFI em geral.
5. Reinterpretar bytes tem saída segura: `zerocopy` e `bytemuck` checam tamanho, alinhamento e preenchimento.

As regras exatas de apelidos ainda não estão fechadas. O modelo Tree Borrows, premiado na PLDI de 2025, rejeita 54% menos testes que o anterior, o Stacked Borrows, em 30 mil crates. [artigo] Não escreva código que só passa por conta de uma brecha dessas.

## Fontes

- Referência, formato dos tipos: https://doc.rust-lang.org/reference/type-layout.html
- Referência, comportamento indefinido: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
- Referência, destrutores: https://doc.rust-lang.org/reference/destructors.html
- `if let` na edição 2024: https://doc.rust-lang.org/edition-guide/rust-2024/temporary-if-let-scope.html
- Rustonomicon: https://doc.rust-lang.org/nomicon/
- `Option` e representação: https://doc.rust-lang.org/std/option/index.html#representation
- Tamanho das futures: https://goals.rust-lang.org/2026/async-future-memory-optimisation.html
- Tree Borrows: https://pldi25.sigplan.org/details/pldi-2025-papers/42/Tree-Borrows
- Estilo do rust-analyzer: https://git.peppe.rs/languages/rust-analyzer/plain/docs/dev/style.md
- Livro: *Programming Rust*, Blandy, Orendorff e Tindall (O'Reilly). Livro: *Rust for Rustaceans*, Jon Gjengset (No Starch).
