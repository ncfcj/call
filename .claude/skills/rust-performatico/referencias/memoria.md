# Memória: coleções, alocação, cache e cópia

A teoria geral de RAM e cache está na skill de fundamentos de computação. Aqui interessa o que o seu código Rust decide.

## Por que a memória costuma mandar

O processador lê a memória em linhas de cache, em geral de 64 bytes, e adivinha acessos em sequência. Dado contíguo e lido em ordem quase sempre ganha de estrutura esperta cheia de ponteiros.

| Experimento [medido] | Tempo |
|---|---|
| Somar 32 Mi de `u32` em ordem | 31 a 33 ms |
| Os mesmos valores, em ordem embaralhada | 420 a 426 ms (cerca de 13x) |
| Ler um campo de 4 bytes de 1 Mi de itens, vetor só do campo | 0,33 a 0,37 ms |
| O mesmo campo dentro de um `struct` de 64 bytes | 4,6 a 5,4 ms (cerca de 14x) |

Na segunda dupla, parte da diferença é cache e parte é vetorização, que só o vetor contíguo permite.

Consequências:
- **Separe o quente do frio.** Se o laço lê só dois campos, deixe-os juntos num `struct` pequeno e mande o resto para outro lugar.
- **`struct` de vetores (SoA)** quando o laço percorre muitos itens e poucos campos. **Vetor de `struct` (AoS)** quando cada passo usa o item inteiro. Comece pelo AoS, que é mais legível.
- **Índice no lugar de ponteiro.** Um `Vec<No>` com filhos em `u32` ocupa menos que uma árvore de `Box` e fica junto na memória. Também resolve grafo e referência circular sem `Rc<RefCell<_>>`.

## Qual coleção

O próprio Rust recomenda começar por `Vec` e `HashMap`. [oficial]

| Preciso de | Use | Observação |
|---|---|---|
| Sequência, pilha | `Vec` | Remover do meio é O(n). Sem ordem, `swap_remove` é O(1) |
| Fila | `VecDeque` | Limite você mesmo o tamanho |
| Chave e valor | `HashMap` | SwissTable; ocupa até 7/8 antes de crescer [código: hashbrown 0.17] |
| Chave ordenada ou intervalo | `BTreeMap` | Vários itens por nó, amigo do cache |
| Poucos itens (dezenas) | `Vec` com busca linear | Costuma ganhar do mapa; meça |
| Sequência que não muda mais | `Box<[T]>` ou `Arc<[T]>` | Duas palavras em vez de três |
| Quase sempre poucos itens | `SmallVec` | Guarda N no próprio lugar; cada acesso confere onde está |
| Máximo conhecido | `ArrayVec` ou `[T; N]` | Nunca aloca |
| Fatias de um buffer de rede | `bytes::Bytes` | Clonar e fatiar não copiam os bytes |
| Lista ligada | Quase nunca | O próprio manual desencoraja `LinkedList` [oficial] |

**Hash:** o padrão é o SipHash 1-3, que resiste a ataques de colisão. [oficial] Trocar por um hasher simples deixou um milhão de buscas de 4 a 5 vezes mais rápido no nosso teste. [medido] Só troque se o perfil mostrar o hash no topo **e** a chave não vier de fora: nome, texto e id que o usuário escolhe continuam no padrão. Opções: `rustc-hash`, `foldhash`, `ahash`.

## Alocação

Alocar é uma chamada ao alocador, às vezes com trava, às vezes com ida ao sistema. O problema raramente é uma alocação: é uma por item, por quadro ou por pacote.

- `Vec::new()` não aloca. O primeiro `push` reserva 8 itens de um byte, 4 de até 1 KiB ou 1 acima disso, e depois a capacidade dobra. É o comportamento atual, não uma garantia. [código: std 1.100]
- Crescer copia tudo para o lugar novo. Com listas de 100 números, crescer aos poucos levou cerca de 1,5 a 2 vezes o tempo de reservar antes. [medido]
- `Vec` nunca encolhe sozinho. [oficial] Um pico deixa a memória presa: em coleção de vida longa, use `shrink_to` depois do pico.
- `format!` e `to_string` sempre alocam. Para escrever num texto que já existe, use `write!`.
- `collect` seguido de outro laço costuma ser um `Vec` à toa. Encadeie o iterador ou use `extend`.

```rust
use std::fmt::Write;

// Um buffer para muitas linhas: aloca nas primeiras e depois só reaproveita.
let mut linha = String::with_capacity(64);
let mut total = 0;
for (nome, fps) in [("tela", 60), ("câmera", 30)] {
    linha.clear();
    write!(linha, "{nome}: {fps} fps").unwrap(); // escrever em String não falha
    total += linha.len();
}
assert!(total > 0);
```

**Reaproveitar tem limite.** Entre `with_capacity` a cada volta e `clear()` num buffer guardado, as nossas duas rodadas deram resultados opostos, para lista pequena de vida curta. [medido] O alocador resolve bem esse caso. O ganho aparece com buffer grande, vida cruzada entre threads ou prazo rígido, em que o que importa é o pior caso.

### O padrão para quadros e pacotes

Quem produz recebe de volta o buffer que quem consome já terminou de usar:

```rust
use std::sync::Mutex;

/// Guarda só o quadro mais novo. Trocar devolve o antigo, para reusar a memória.
#[derive(Default)]
struct Vaga(Mutex<Option<Vec<u8>>>);

impl Vaga {
    fn poe(&self, quadro: Vec<u8>) -> Option<Vec<u8>> {
        self.0.lock().unwrap().replace(quadro)
    }
    fn tira(&self) -> Option<Vec<u8>> {
        self.0.lock().unwrap().take()
    }
}

let vaga = Vaga::default();
assert!(vaga.poe(vec![1; 1024]).is_none());
let mut reuso = vaga.poe(vec![2; 1024]).expect("o quadro antigo volta");
reuso.clear();
assert!(reuso.capacity() >= 1024); // pronto para o próximo quadro, sem alocar
assert_eq!(vaga.tira().unwrap()[0], 2);
```

O Call faz isso em `desktop/src/video.rs`: nunca há mais de um quadro esperando, então a memória não cresce quando a GPU atrasa. [nosso]

### Onde está a memória que ninguém libera

Rust impede uso depois de liberar, mas não impede vazamento. Procure, nesta ordem: fila sem limite, cache sem descarte, tarefa que nunca termina e segura um `Arc`, ciclo de `Rc` ou `Arc` (use `Weak`), recurso do sistema ou da GPU criado por quadro. A queixa de memória do Call em dezembro de 2026 era o último caso: uma textura nova por quadro na prévia fazia o aplicativo crescer cerca de 130 MB por segundo em 1080p60. [nosso]

## Compartilhar ou copiar

- `Arc::clone` não copia o conteúdo, mas mexe num contador atômico. Se várias threads clonam o mesmo `Arc` sem parar, elas disputam essa linha de cache. Passe `&T` quando der.
- `Arc<Mutex<T>>` protege quem escreve. Para configuração que quase só se lê, guarde `Arc<T>` e troque o `Arc` inteiro (`arc-swap`, ou um `Mutex<Arc<T>>` com trava curtíssima).
- `Cow<'_, str>` serve para "quase sempre empresto, às vezes preciso mudar".
- `Arc::make_mut` só copia se mais alguém estiver usando.

```rust
use std::borrow::Cow;

/// Só aloca quando há o que trocar.
fn sem_quebras(texto: &str) -> Cow<'_, str> {
    if texto.contains('\n') { Cow::Owned(texto.replace('\n', " ")) } else { Cow::Borrowed(texto) }
}
assert!(matches!(sem_quebras("oi"), Cow::Borrowed(_)));
assert_eq!(sem_quebras("oi\nvocê"), "oi você");
```

## Quanto custa copiar um quadro

Numa cópia simples, um núcleo da nossa máquina de teste chegou a uns 11 GiB/s. [medido]

| Quadro BGRA | Tamanho | Uma cópia | A 60 por segundo |
|---|---|---|---|
| 1080p | 7,9 MiB | cerca de 0,7 ms | 4% de um núcleo |
| 4K | 31,6 MiB | 2,8 a 4,6 ms | 17 a 28% de um núcleo |

Cada cópia do caminho captura, conversão, codificação e desenho entra nessa conta. Conte-as antes de procurar instrução mais rápida. I420 tem 1,5 byte por pixel contra 4 do BGRA: converter cedo barateia todas as cópias seguintes.

## Pilha

- A thread principal tem uma pilha definida pelo sistema (1 MiB no Windows por padrão). As criadas por `std::thread` têm 2 MiB por padrão. [oficial, para a segunda]
- `Box::new([0u8; 4_000_000])` pode montar o vetor na pilha antes de mover, e estourar. Use `vec![0; n].into_boxed_slice()`, que além disso pede memória já zerada ao sistema.

## Alocador global

Trocar o alocador é uma linha e às vezes ajuda muito, mas o resultado depende do programa. O guia da Microsoft recomenda `mimalloc` em aplicativos e cita até 25% em testes dela. [artigo] O ripgrep só troca quando compila com musl, cujo alocador é lento. [código: ripgrep 16.0] Meça velocidade **e** memória residente antes de adotar: alocador rápido costuma guardar memória.

## Fontes

- Coleções: https://doc.rust-lang.org/std/collections/index.html
- Garantias do `Vec`: https://doc.rust-lang.org/std/vec/struct.Vec.html#guarantees
- `HashMap`: https://doc.rust-lang.org/std/collections/struct.HashMap.html
- Alocações, tamanhos e hash: https://nnethercote.github.io/perf-book/heap-allocations.html, https://nnethercote.github.io/perf-book/type-sizes.html, https://nnethercote.github.io/perf-book/hashing.html
- hashbrown: https://github.com/rust-lang/hashbrown
- Guia da Microsoft (`M-MIMALLOC-APPS`): https://microsoft.github.io/rust-guidelines/agents/all.txt
