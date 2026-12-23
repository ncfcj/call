# Testes instáveis: tempo, concorrência e rede

Teste instável (*flaky*) passa e falha sem o código mudar. Ele ensina a equipe a clicar em "rodar de novo", e aí a falha de verdade passa junto. O Google calcula que os testes perdem o valor perto de 1% de instabilidade. [livro]

## De onde vem

Em 161 correções classificadas, de 51 projetos da Apache: [artigo]

| Causa | Parte | Conserto que funcionou |
|---|---|---|
| Espera de algo assíncrono | 45% | Esperar a condição. **Nenhuma** correção com `sleep` resolveu de vez |
| Concorrência | 20% | Trava, ou tirar o acaso |
| Ordem dos testes | 12% | Cada teste monta o seu estado |

- 78% já nasceram instáveis. A hora de achar é no PR que cria o teste.
- 24% das correções mexeram no **código do programa**. Às vezes o teste instável está certo, e o defeito é real.

## Um caso nosso

`a_refused_session_goes_back_to_the_entrance_once`, em `crates/mobile/tests/app.rs`, falhou três vezes no CI em 23/12/2026, uma delas num PR que só tinha texto. [nosso] O programa, ao perder a sessão, faz nesta ordem: volta para a tela de entrada, apaga os arquivos, avisa a pessoa. O teste esperava a tela de entrada e **logo em seguida** conferia o aviso, que podia não ter saído ainda:

```text
ana.until("sair", |a| a.stage() == Stage::Entrance).await;
assert_eq!(ana.notices(), ["Sua sessão acabou. Entre de novo."]); // às vezes []
```

Corrigido assim:

```text
ana.until("sair", |a| a.stage() == Stage::Entrance).await;
ana.until("avisar", |_| !ana.notices().is_empty()).await;
```

Conferimos: na nossa máquina ele passava sempre. Com uma pausa de 50 ms no programa, entre as duas coisas, falhou em 3 de 3. Com o teste esperando o aviso, passou em 3 de 3, mesmo com a pausa. [medido]

A lição: **espere o último efeito, não o primeiro.**

## Esperar direito

Do melhor para o pior:

1. **Não ter espera.** A lógica é uma função que recebe a hora e devolve a decisão.
2. **Esperar o sinal:** `JoinHandle`, canal, `Notify`, a resposta do pedido.
3. **Relógio pausado** do `tokio`.
4. **Perguntar de novo até valer**, com intervalo curto e prazo folgado, e uma mensagem que diz o que faltou.
5. `sleep` fixo: **não use para esperar**. Curto falha em máquina ocupada, longo atrasa todo mundo.

```rust
use std::time::Duration;
use tokio::{sync::mpsc, time::{Instant, sleep, timeout}};

/// Avisa a cada 20 s até alguém fechar o canal.
async fn bate(aviso: mpsc::Sender<()>) {
    loop {
        sleep(Duration::from_secs(20)).await;
        if aviso.send(()).await.is_err() { return; }
    }
}

// #[tokio::test(start_paused = true)]
async fn bate_a_cada_20_segundos() {
    let (tx, mut rx) = mpsc::channel(1);
    let inicio = Instant::now(); // o do tokio, não o da biblioteca padrão
    tokio::spawn(bate(tx));
    rx.recv().await.unwrap();
    rx.recv().await.unwrap();
    assert_eq!(inicio.elapsed(), Duration::from_secs(40)); // na hora, sem esperar 40 s
    // Nada antes da próxima batida:
    assert!(timeout(Duration::from_secs(19), rx.recv()).await.is_err());
}
tokio::runtime::Builder::new_current_thread()
    .enable_all().start_paused(true).build().unwrap()
    .block_on(bate_a_cada_20_segundos());
```

Limites do relógio pausado: [oficial]

- precisa da *feature* `test-util` e do runtime de uma thread só (o padrão do `#[tokio::test]`);
- só vale para o relógio do `tokio`. `std::time::Instant`, o `chrono` e o `now()` do banco seguem reais;
- quando não há trabalho, o relógio **pula** para o próximo temporizador. Com socket ou banco de verdade no teste, o prazo pode vencer antes de a resposta chegar.

Esperar com pergunta, quando não há sinal:

```rust
use std::time::{Duration, Instant};

fn ate(o_que: &str, prazo: Duration, mut vale: impl FnMut() -> bool) {
    let inicio = Instant::now();
    while !vale() {
        assert!(inicio.elapsed() < prazo, "esperei {prazo:?} por: {o_que}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
let mut n = 0;
ate("contar até 3", Duration::from_secs(5), || { n += 1; n == 3 });
```

## Rede simulada

Para o que depende de atraso, perda e ordem, troque a rede e o relógio por uma simulação com semente. O mesmo teste dá sempre o mesmo resultado, e minutos de chamada rodam em milissegundos. É assim que o TigerBeetle testa um conjunto inteiro de máquinas, com falhas de rede, disco e processo. [relato]

As condições: [artigo]

- uma thread, com o tempo avançado por quem comanda;
- nada de relógio do sistema, sorteio sem semente ou I/O direto lá dentro;
- **nada de percorrer `HashMap`** quando a ordem importa: ela muda a cada execução. Use `BTreeMap` ou ordene;
- a semente aparece na mensagem de falha.

O Nexus já tem isso em `crates/nexus-transporte/src/rede.rs`: a `RedeSimulada` recebe atraso, variação, perda e semente. **Toda mudança no comportamento da conexão ganha um teste no `contrato.rs`.** [nosso] Para código em `tokio`, o crate `turmoil` faz o mesmo com `partition`, `repair`, `hold` e `release`, com um TCP simplificado. [oficial]

A simulação só tem as falhas que alguém imaginou. A rede de verdade continua sendo testada, fora do que barra o PR.

## Concorrência

- Primeiro, **tire a concorrência da regra**: uma tarefa dona do estado, que recebe mensagens, se testa como função comum.
- **`loom`** roda o teste em todas as ordens possíveis de um trecho pequeno. Use para atômico e trava feitos por nós. Pode deixar passar algumas ordens e trata `SeqCst` como mais fraco do que é. [oficial]
- **Miri** interpreta o programa e acusa comportamento indefinido, corrida de dados e vazamento. Obrigatório para `unsafe` nosso. Não faz rede nem a maioria das chamadas a C, é lento, e cada execução vê uma ordem só. `-Zmiri-many-seeds` tenta 64. [oficial]
- Repetir mil vezes acha corrida, mas não prova que acabou.

## Quando um teste falha às vezes

1. **Não rode de novo e siga.** Guarde o log e o nome.
2. **Procure nas outras execuções:** a mesma linha falhou em PR que não mexe nisso? Então é instável.
3. **Reproduza:** repita o teste sozinho, depois com o arquivo todo, depois com a máquina ocupada. Ou ponha um `sleep` temporário **no programa**, no ponto suspeito: se passa a falhar sempre, achou.
4. **Conserte a causa**, no teste ou no programa.
5. Não dá agora? **Quarentena**: `#[ignore = "instável: motivo e issue"]`, com issue e data. Fowler sugere limitar a oito testes ou a uma semana. [artigo] Quarentena sem dono é teste apagado.

Repetição automática (`cargo nextest --retries 2`) esconde o problema. Se usar, use também `--flaky-result fail`, para achar os instáveis sem aprovar o PR. [oficial]

## Fontes

- Análise de testes instáveis, FSE 2014: https://huang.isis.vanderbilt.edu/cs8395/paper/flakytest.pdf
- *Eradicating Non-Determinism in Tests*: https://www.martinfowler.com/articles/nonDeterminism.html
- `tokio::time::pause`: https://docs.rs/tokio/latest/tokio/time/fn.pause.html
- Simulação determinística: https://martinfowler.com/articles/deterministic-simulation-testing.html
- TigerBeetle: https://docs.tigerbeetle.com/concepts/safety/
- `turmoil`: https://docs.rs/turmoil
- `loom`: https://docs.rs/crate/loom/0.7.2/source/README.md
- Miri: https://rust.googlesource.com/miri/+show/HEAD/README.md
- Repetição no nextest: https://nexte.st/book/retries
