# Threads, atômicos, async e tempo real

## O que o Rust garante

`Send` diz que o valor pode mudar de thread. `Sync` diz que várias podem ter `&T`. Com isso, corrida de **dados** não compila em código seguro. Impasse, ordem errada e corrida de **lógica** continuam possíveis. [oficial]

## Escolher a ferramenta

| Trabalho | Ferramenta | Evite |
|---|---|---|
| Muita espera de rede | `tokio` | Uma thread por conexão aos milhares |
| Conta pesada e divisível | `rayon`, `thread::scope` | `par_iter` dentro de tarefa async |
| Chamada que bloqueia (disco, biblioteca antiga) | `spawn_blocking` | Chamar direto na tarefa |
| Laço que nunca acaba (captura, codificador) | `std::thread` própria | `spawn_blocking`, que ficaria preso para sempre |
| Prazo rígido (áudio) | Thread do sistema de áudio, sem trava | Qualquer runtime async |

Estado: prefira **um dono só, que recebe mensagens**. Depois, trava curta. Só então estrutura sem trava, e pronta de biblioteca.

## Disputa: o que derruba o ganho

| 4 threads, 2 milhões de incrementos cada [medido] | Tempo relativo |
|---|---|
| Soma local, junta no fim | 1 |
| Um atômico por thread, em linhas de cache separadas | 2,4 a 2,7 |
| Um atômico por thread, na **mesma** linha | 40 a 50 |
| Um atômico só para todos | 42 a 44 |
| `Mutex` a cada incremento | 213 a 250 |

- A terceira linha é o **falso compartilhamento**: ninguém divide o dado, mas dividem a linha de cache, e ela fica indo e voltando entre os núcleos. Separe com `crossbeam_utils::CachePadded`, que usa 128 bytes em x86-64 e ARM64 porque alguns processadores trazem as linhas aos pares. [código: crossbeam-utils 0.8.23]
- O remédio melhor é acumular localmente e publicar de vez em quando.

```rust
let dados: Vec<u64> = (0..1000).collect();
let partes = 4;
let total: u64 = std::thread::scope(|s| {
    let threads: Vec<_> = dados
        .chunks(dados.len().div_ceil(partes))
        .map(|parte| s.spawn(move || parte.iter().sum::<u64>())) // cada uma soma o seu
        .collect();
    threads.into_iter().map(|t| t.join().unwrap()).sum()
});
assert_eq!(total, 499_500);
```

## Travas

- O `Mutex` do `std` é bom. No Linux e no Windows, ele resolve sem chamar o sistema quando ninguém disputa, tenta até 100 vezes girando e só então dorme. [código: std 1.100] Não escreva a própria trava giratória: em desktop com mais threads que núcleos, ela perdeu para o `Mutex` em toda disputa. [artigo]
- `parking_lot` pode ser mais rápido sob disputa. Meça antes, porque o `std` melhorou.
- `RwLock` só compensa com leitura longa. Com leitura curta, o contador de leitores vira o ponto de disputa.
- **Dentro da trava:** copie o que precisa e saia. Nada de I/O, log, `.await` ou chamada a código de fora.
- Duas travas ao mesmo tempo pedem uma ordem fixa, escrita no comentário do tipo.
- Trava envenenada: o `unwrap()` do `lock()` espalha o `panic` de outra thread. Costuma ser o certo. Num serviço que precisa continuar, trate de propósito.

## Atômicos

| Ordem | Use para |
|---|---|
| `Relaxed` | Contador, métrica, id único. Só a própria variável importa |
| `Release` ao gravar, `Acquire` ao ler | "Os dados estão prontos". Quem vê a marca vê tudo que veio antes dela |
| `AcqRel` | Ler e gravar numa operação só que faz os dois papéis |
| `SeqCst` | Raro: ordem única entre **várias** variáveis atômicas |

- Em x86-64, `Acquire` e `Release` saem com as mesmas instruções do `Relaxed`. Só a gravação `SeqCst` é mais cara. Em ARM64, há instruções próprias. [livro]
- Por isso código errado passa no PC e falha no celular. Um exemplo do livro de Mara Bos com `Relaxed` onde devia haver `Acquire` e `Release` contou certo em x86-64 e errou num Apple M1. [livro] O app de Android roda em ARM: vale para nós.
- `Relaxed` não significa "demora a aparecer". Significa só que nada se ordena por ele. [livro]
- Se a dúvida existir, use uma trava ou um canal. Se escrever algo próprio, teste com `loom`.

```rust
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

static DADO: AtomicU32 = AtomicU32::new(0);
static PRONTO: AtomicBool = AtomicBool::new(false);

std::thread::scope(|s| {
    s.spawn(|| {
        DADO.store(42, Ordering::Relaxed);
        PRONTO.store(true, Ordering::Release); // publica tudo que veio antes
    });
    while !PRONTO.load(Ordering::Acquire) { std::thread::yield_now(); }
    assert_eq!(DADO.load(Ordering::Relaxed), 42);
});
```

## Canais e contrapressão

- Canal **com limite** por padrão. O tamanho é uma decisão de atraso: 100 pacotes de 20 ms são 2 s de som na fila.
- Decida o que fazer quando enche: esperar (dados que não podem sumir), jogar fora o novo, ou jogar fora o velho (vídeo ao vivo, posição do mouse).
- Só o último valor importa? `tokio::sync::watch`, ou uma vaga com `Mutex<Option<T>>`.
- `broadcast` do `tokio` pula mensagens de quem fica para trás e avisa com `Lagged`. Trate esse erro.

## Tokio

**O runtime é cooperativo.** Uma tarefa só sai da thread num `.await` que espera de verdade. O critério de Alice Ryhl, do time do `tokio`: no máximo de 10 a 100 µs entre dois `.await`. [artigo] No PostHog, `par_iter` chamado dentro das tarefas causava picos de 2,5 s. Tirar a conta das threads do `tokio`, dividir os núcleos entre os dois, limitar os lotes e melhorar o algoritmo baixaram o p99 médio de 460 para 94 ms. [relato]

```rust
async fn comprime(dados: Vec<u8>) -> Option<Vec<u8>> {
    let (envia, recebe) = tokio::sync::oneshot::channel();
    rayon::spawn(move || {
        let pronto: Vec<u8> = dados.iter().map(|b| b / 2).collect(); // a conta pesada
        let _ = envia.send(pronto); // quem pediu pode ter desistido
    });
    recebe.await.ok()
}
let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
assert_eq!(rt.block_on(comprime(vec![4, 8])), Some(vec![2, 4]));
```

- **`Mutex` do `std` em código async é aceito e preferido**, desde que a trava não atravesse `.await`. O do `tokio` é mais caro e serve para segurar um recurso de I/O durante a espera. [código: tokio 1.55]
- `spawn_blocking` aceita até 512 threads por padrão. [código: tokio 1.55] Serve para disco, não para conta em massa: limite com um `Semaphore`.
- O `tokio` obriga uma tarefa a ceder depois de 128 operações das suas próprias funções. [código: tokio 1.55] Laço seu, sem elas, não conta: ceda com `yield_now`.
- **Relógio:** `tokio::time` trabalha em milissegundos, e no Windows a precisão é pior que isso. [código: tokio 1.55] Ritmo fino de envio ou de quadro pede thread própria. O `std::thread::sleep` usa o temporizador de alta resolução do Windows 10 1803 em diante. [código: std 1.100]
- `interval`: escolha o que acontece quando atrasa. O padrão, `Burst`, dispara as voltas perdidas em sequência. Para medidor ou quadro, use `MissedTickBehavior::Skip`.
- **Cancelamento:** ao largar a tarefa, o `JoinHandle` não a cancela. Use `JoinSet`, `abort` ou `CancellationToken`, e saiba quem espera quem no desligamento.
- `panic` numa tarefa vira erro no `JoinHandle`. Se ninguém olha, só resta a mensagem no `stderr`, que um aplicativo com janela não mostra. Com `panic = "abort"`, derruba o processo.

## Áudio em tempo real

Com blocos de 480 amostras a 48 kHz, há 10 ms para entregar cada um. Um único atraso já se ouve, então conta o **pior caso**, não a média. As regras de Ross Bencina: [artigo]

- não alocar nem liberar memória, o que inclui destruir um `Vec` ou o último `Arc`;
- não travar `Mutex`: se a thread da interface for interrompida com a trava, o áudio espera por ela (inversão de prioridade);
- não ler arquivo, não escrever log, não chamar o sistema;
- não usar algoritmo cujo pior caso é muito maior que a média.

A comunicação usa uma fila circular de um produtor e um consumidor. A `rtrb` aloca na criação e nunca mais:

```rust
let (mut produtor, mut consumidor) = rtrb::RingBuffer::<f32>::new(4800);

// Outra thread: decodifica e abastece. Se encher, decide aqui o que descartar.
for amostra in [0.1, 0.2, 0.3] { let _ = produtor.push(amostra); }

// Callback do áudio: nunca espera. Faltou amostra, sai silêncio.
let mut saida = [9.0f32; 5];
for s in &mut saida { *s = consumidor.pop().unwrap_or(0.0); }
assert_eq!(saida, [0.1, 0.2, 0.3, 0.0, 0.0]);
```

Parâmetros simples, como volume e mudo, vão por atômico (`AtomicU32` com `f32::to_bits`). Conte as faltas num atômico `Relaxed` e registre em outra thread. O `assert_no_alloc` acusa alocação no callback durante os testes.

## Fontes

- *Rust Atomics and Locks*, Mara Bos (O'Reilly), aberto em https://mara.nl/atomics/
- Corridas no Rustonomicon: https://doc.rust-lang.org/nomicon/races.html
- O que é bloquear: https://ryhl.io/blog/async-what-is-blocking
- PostHog, `rayon` e `tokio`: https://posthog.com/blog/untangling-rayon-and-tokio
- `Mutex` contra trava giratória: https://matklad.github.io/2020/01/04/mutexes-are-faster-than-spinlocks.html
- Áudio: Ross Bencina, *Real-time audio programming 101: time waits for nothing*, http://www.rossbencina.com/code/real-time-audio-programming-101-time-waits-for-nothing
- `rtrb`: https://docs.rs/rtrb. `tokio`, runtime: https://docs.rs/tokio/latest/tokio/runtime/index.html
