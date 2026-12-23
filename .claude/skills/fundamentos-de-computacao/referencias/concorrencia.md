# Concorrência: threads, travas, filas e tempo

Sumário: 1. Concorrência ou paralelismo · 2. Threads e agendador · 3. Travas · 4. Atômicos e ordem de memória ·
5. Assíncrono · 6. Filas · 7. Relógios e esperas · 8. Os defeitos clássicos · 9. Encerrar · 10. Regras práticas

## 1. Concorrência ou paralelismo

**Concorrência** é lidar com várias coisas em andamento; **paralelismo** é executar várias ao mesmo tempo. Um
servidor com um núcleo e mil conexões é concorrente. Somar um vetor em 8 núcleos é paralelo. O primeiro resolve
**espera**, o segundo resolve **conta**. Usar um para o problema do outro dá em nada: criar threads para esperar
disco não acelera cálculo, e assíncrono não acelera cálculo.

## 2. Threads e agendador

- O sistema dá fatias de tempo aos que estão **prontos**. Quem espera não gasta CPU.
- **Acordar custa e varia.** Mandar mensagem a uma thread que dormia e receber a resposta levou 86 a 92 µs na mediana e
  de 250 a 320 no p99, numa VM. [medido] Num desktop é menos, mas dezenas de trocas por quadro ainda aparecem.
- Mais threads de conta que núcleos só aumentam trocas. Para conta: um conjunto fixo, perto do número de
  núcleos. Para espera bloqueante: outro conjunto, separado, com limite.
- Criar thread custa dezenas de microssegundos e memória de pilha. Não crie uma por item.
- **Tamanho do pedaço:** cada tarefa precisa valer bem mais que o custo de distribuir. Abaixo de uns 100 µs de
  trabalho, junte. Exemplo: misturar 10 ms de áudio de 20 pessoas são 9.600 somas, coisa de microssegundos. Dividir isso entre
  threads custa mais que a conta; divida por **sala**, não por bloco.
- **Barreira:** se todos precisam terminar, o tempo é o da thread mais lenta. Mais threads, pior p99.
- **Prioridade:** suba só a que tem prazo curto e trabalho pequeno (som). Prioridade alta com trabalho longo trava
  o resto. No Windows, use o MMCSS. [qos]

## 3. Travas

- Trava **sem disputa** é barata: um atômico, dezenas de nanossegundos. Com disputa, vira espera no sistema.
- O custo é a **fila**. A solução é segurar por menos tempo: prepare fora, entre, troque um ponteiro, saia.
- **Nunca** dentro da trava: disco, rede, espera, log, chamar função de quem você não conhece, ou soltar um objeto
  grande.
- **Trava de leitura e escrita** só compensa com leitura demorada. Para leitura curta, a própria contagem de
  leitores é disputada e pode ficar pior que a trava comum.
- Sem trava e mesmo assim lento com várias threads? Veja **compartilhamento falso** em [memoria.md](memoria.md), seção 4.
- Dividir ajuda mais que trocar o tipo de trava: um contador por thread, um mapa em 16 partes.
- **Inversão de prioridade:** a thread do som espera uma trava que uma thread lenta segura, e outra média passa na
  frente das duas. Em caminho com prazo, não pegue trava: use fila de um produtor e um consumidor, ou troca
  atômica.
- **Girar esperando** (spin) só no núcleo do sistema ou por pouquíssimos ciclos. Em programa comum, quem segura a
  trava pode ter perdido a CPU, e girar atrasa a volta dele.

## 4. Atômicos e ordem de memória

Duas pessoas reordenam o seu código: o **compilador** e a **CPU**. Numa thread só você nunca percebe. Entre
threads, sim.

- No x86, a única troca visível é **uma leitura passar à frente de uma escrita anterior em outro endereço**, porque
  a escrita ainda está no buffer do núcleo. [x86-tso] Vale para memória comum: escrita não temporal e memória de combinação de escrita,
  como a de envio para a GPU, ficam fora e precisam de barreira própria. ARM permite muito mais trocas.
- Por isso, código errado passa em todos os testes no PC e falha no celular. O compilador também pode trocar, então
  nem no x86 "sempre funcionou" prova algo.

| Ordem | Garante | Uso |
|---|---|---|
| Relaxada | Só que a operação é inteira | Contador de estatística |
| Publicar e adquirir (release, acquire) | Quem lê o aviso vê tudo o que foi escrito antes dele | Entregar dado a outra thread |
| Sequencial (seq cst) | Uma ordem única para todos | Quando duas variáveis atômicas decidem juntas |

O padrão que resolve quase tudo: **escreva o dado, publique o aviso com release; leia o aviso com acquire, use o
dado.**

- Atômico **disputado** custa como trava: 124 a 139 ns por soma com 4 threads, contra 7 a 12 sem disputa.
  [medido]
- **Problema ABA:** o valor voltou a ser A, mas o mundo mudou. Estrutura sem trava precisa resolver isso e também
  quando soltar a memória. Use a de uma biblioteca madura.
- **Corrida de dados** em C, C++ e Rust `unsafe` é comportamento indefinido, não "às vezes lê valor velho".

## 5. Assíncrono

- Uma tarefa assíncrona é uma máquina de estados que **devolve a thread** quando precisa esperar. Milhares de
  esperas cabem em poucas threads.
- **Não bloqueie a thread do executor.** Conta de mais de uns 100 µs, disco síncrono ou trava demorada param todas as
  tarefas daquela thread. Mande para o conjunto de threads bloqueantes.
- Não segure trava comum atravessando um ponto de espera.
- **Cancelar é parar no meio de uma espera.** O que já foi feito fica: garanta que cada passo deixa um estado
  válido.
- Toda espera de rede tem **prazo**. Toda tarefa criada tem **dono** que a encerra e lê o erro dela.
- Não limite só conexões: limite trabalho em andamento por tipo, com semáforo.

## 6. Filas

**Lei de Little:** `itens dentro = chegada × tempo dentro`. Três quadros parados a 60 por segundo são 50 ms de atraso.
Vale para qualquer fila estável, sem saber mais nada dela.

**Fila não cria capacidade.** Ela absorve **rajada**. Se em média chega mais do que sai, qualquer tamanho enche; o
tamanho só decide o atraso com que você descobre.

**Perto do limite, o atraso explode.** No modelo mais simples (chegadas ao acaso, um atendente), a espera média é
`uso ÷ (1 − uso)` vezes o tempo de um atendimento [livro]:

| Uso | 50% | 70% | 80% | 90% | 95% |
|---|---|---|---|---|---|
| Espera, em atendimentos | 1 | 2,3 | 4 | 9 | 19 |

Planeje para 60% a 70% no pico quando o atraso importa. O Gregg também aponta os 70% como começo de problema para
recurso que não pode ser interrompido, como disco. [use]

**Toda fila precisa de uma regra para quando enche:**

| Regra | Quando |
|---|---|
| Segurar quem produz | Nada pode se perder e o produtor pode esperar |
| Jogar fora o mais velho | Tempo real: só o agora interessa (vídeo, posição, medidor) |
| Jogar fora o mais novo, com erro | Servidor cheio: recusar logo é melhor que atender tarde |
| Juntar por chave | Só o último estado de cada coisa interessa (interface, presença) |

Cuidado com vídeo comprimido: um quadro depende do anterior. Jogar um do meio fora estraga os seguintes até o próximo
quadro-chave. Descarte **antes** de codificar.

**Meça a idade do item mais velho**, além da quantidade. É o número que o usuário sente.

Procure filas escondidas: buffer do socket, da placa de rede, de variação da rede (jitter), análise futura do codificador, reordenação
do decodificador, quadros em voo, canal sem limite, tarefas criadas sem controle, cache de páginas do disco.

**Teste rápido:** troque 60 por 30 quadros por segundo. Se o atraso dobra, ele é contado em **quadros** parados. Se não muda, é contado
em **tempo**: rede ou buffer com alvo em milissegundos.

## 7. Relógios e esperas

Há dois relógios, e trocá-los é defeito clássico:

| | Monotônico (`Instant`, `QueryPerformanceCounter`) | De parede (`SystemTime`, UTC) |
|---|---|---|
| Anda para trás | Não | Sim: acerto por rede, usuário, suspensão |
| Serve para | Duração, prazo, ritmo | Data para pessoas, registro |
| Vale em outra máquina | **Não** | Só com a precisão da sincronia |
| Conta o tempo suspenso | Windows, sim [qpc]. Linux (`CLOCK_MONOTONIC`), não: `CLOCK_BOOTTIME` conta | Sim |

- **Cristais variam**: de 30 a 50 partes por milhão é normal, até 4,3 s por dia. [qpc] Raramente, até 500. Entre duas
  máquinas, a diferença vai de quase nada a 6 ms por minuto [conta]: quem subtrai a hora de uma da hora da outra vê uma fila que não existe.
- **Máquina virtual pode andar bem mais torta.** Antes de acreditar num atraso medido entre máquinas, compare os dois
  relógios com um terceiro por alguns minutos.
- **Atraso só na ida:** ida e volta dividida por dois é uma estimativa, e supõe caminho igual nos dois sentidos, o que falha com fila no
  envio. Corrigir a deriva acerta o ritmo, não a diferença inicial. Sem relógio comum, meça a ida e volta, ou a **variação** da ida.
- Gravação e reprodução de som têm relógios diferentes: o buffer cresce ou seca em minutos. Precisa de reamostragem
  leve ou de descarte controlado.

**Esperar:**

- `sleep(1 ms)` é "no mínimo 1 ms". No Linux saiu 1,1 ms. [medido] No Windows, a resolução padrão
  é de cerca de 15,6 ms. [go-timer]
- Desde o Windows 10 2004, `timeBeginPeriod` só vale para o processo que chamou. No Windows 11, processo com a janela minimizada, toda
  coberta, ou que não se vê nem se ouve **pode perder** essa garantia [timer-res]; `SetProcessInformation` com
  `PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION` recusa isso. [set-proc] O temporizador de alta resolução existe desde o Windows 10 1803 [timer-hr], e o
  `thread::sleep` do Rust já o usa. Um `sleep` bom não vale para `Sleep` nem para esperas com prazo (`recv_timeout`, variável de condição):
  meça a espera que o programa usa.
- **Ritmo sem deriva:** calcule o próximo instante somando o período ao anterior, não ao agora. Atrasou muito? Pule para
  o presente, não tente recuperar todos de uma vez.
- **Prefira ser avisado a perguntar.** Evento do sistema, cerca, condição. Consultar a cada 1 ms gasta energia e ainda
  atrasa meio milissegundo em média.
- Perder um aviso: a condição pode mudar entre olhar e dormir. Variável de condição se usa com a trava e **dentro de um
  laço**, porque também existe despertar falso.

## 8. Os defeitos clássicos

| Defeito | Como aparece | Como evitar |
|---|---|---|
| Corrida | Raro, muda com log e com velocidade | Um dono por dado; passar mensagem; verificador |
| Impasse (deadlock) | Para tudo, CPU em zero | Uma ordem fixa para pegar travas; nunca duas se der |
| Falta de vez (starvation) | Uma thread nunca anda | Fila justa, limite por cliente |
| Todos acordam juntos | Pico de CPU a cada evento | Acordar um só; espalhar o horário com sorteio |
| Olhar e depois agir | "Existe?" sim, e sumiu antes do uso | Operação única: criar se não existe, trocar se igual |
| Tarefa órfã | Memória e CPU sobem com o uso | Dono, cancelamento, contagem de tarefas vivas |
| Tempestade de nova tentativa | Servidor volta e cai de novo | Espera que dobra, com sorteio e teto |

Impasse precisa de quatro condições juntas: exclusão, segurar e esperar, sem tomar à força, e ciclo. Tire uma. [livro]

Ferramentas: ThreadSanitizer, Miri e loom em Rust, `helgrind`. Para impasse, pegue a pilha de **todas** as threads: cada
uma mostra o que espera.

## 9. Encerrar

Parar é mais difícil que começar. Ordem que funciona: pare de aceitar trabalho, avise todos, esvazie ou descarte as
filas conforme a regra, espere cada thread com **prazo**, solte os recursos na ordem inversa. Teste fechar no meio de
tudo.

## 10. Regras práticas

- Comece com uma thread. Separe por **prazo**: desenho, som, rede, trabalho pesado, disco.
- Passe a posse do dado, não divida o acesso.
- Fila limitada, regra para cheia, idade medida.
- Trava curta, uma por vez, sem chamada externa dentro.
- Não escreva estrutura sem trava. Se escrever, prove com verificador e teste em ARM.
