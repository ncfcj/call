# 1. Núcleo, processos e CPU

Leia para: serviço que não para, processo travado, CPU alta, load alto, prioridade entre serviços,
limite de CPU em contêiner.

## 1.1 A fronteira entre programa e núcleo

O processador roda em dois modos. O programa fica no modo de usuário e não toca no hardware. Para
abrir um arquivo, mandar um pacote ou pedir memória, ele faz uma **chamada de sistema** (syscall): a
CPU troca para o modo do núcleo, o núcleo confere permissões, faz o trabalho e devolve o resultado.

Consequências práticas:

- **Toda syscall custa.** Muitas pequenas (ler 1 byte por vez, um `sendto` por pacote) custam mais
  que poucas grandes. Daí vêm buffers, `sendmmsg`, `epoll` e `io_uring`.
- **Nem tudo que parece syscall é.** `clock_gettime` costuma ser atendido pelo vDSO, sem trocar de
  modo, desde que a fonte de relógio permita.
- **`strace` mostra a fronteira.** Ele responde "o que este programa pede ao sistema e o que recebe
  de volta", mas deixa o programa bem mais lento. Em produção, use por poucos segundos, ou prefira
  `perf trace` e eBPF.

"Tudo é arquivo" quer dizer que arquivos, sockets, pipes, terminais e temporizadores são acessados
por **descritores** (fd). Descritor esquecido é vazamento: `ls /proc/PID/fd | wc -l` crescendo sem
parar termina em `EMFILE` ("Too many open files"). O limite que vale é o do processo:
`grep 'open files' /proc/PID/limits`, e não o `ulimit` do seu terminal.

## 1.2 A vida de um processo

1. `fork()`/`clone()` cria uma cópia. A memória é **copiada na escrita**: as páginas só se duplicam
   quando alguém escreve. [man: fork(2)]
2. `execve()` troca o programa, mantendo o PID e os descritores não marcados com `CLOEXEC`.
3. Ao terminar, o processo vira **zumbi** até o pai ler o código de saída com `wait()`.
4. Se o pai morre antes, o filho é adotado pelo PID 1 do *namespace* (ou por um *subreaper*).

Threads são criadas pela mesma chamada, compartilhando memória e descritores. Para o escalonador, a
unidade é a thread (`ps -eLf`, `top -H`).

### Estados que importam (`ps -eo pid,stat,wchan:32,comm`)

| Estado | Significa | O que fazer |
|---|---|---|
| `R` | Rodando ou na fila da CPU | Muitos ao mesmo tempo: falta CPU |
| `S` | Dormindo, pode ser acordado por sinal | Normal |
| `D` | Espera ininterrupta, em geral disco ou rede de arquivos | Não morre com `kill -9` enquanto a espera não acaba; investigue a E/S |
| `Z` | Zumbi: já morreu, falta o pai ler | Não gasta memória; o defeito está no pai |
| `T` | Parado (SIGSTOP ou depurador) | `kill -CONT` |

### Sinais

| Sinal | Uso certo |
|---|---|
| `SIGTERM` (15) | Pedir para terminar com calma. É o padrão de `kill`, `systemctl stop` e `docker stop`. A imagem pode trocar com `STOPSIGNAL`: a do PostgreSQL usa `SIGINT` |
| `SIGKILL` (9) | Matar sem aviso. Não pode ser tratado: nada é salvo |
| `SIGHUP` (1) | Terminal fechou; por costume, serviços recarregam a configuração |
| `SIGINT` (2) | Ctrl+C |

**Código de saída 128+N** quer dizer morto pelo sinal N. `137` é 128+9: SIGKILL. É o que aparece
quando o núcleo mata por falta de memória, mas também quando o `docker stop` cansou de esperar.
O roteiro para separar os casos está no capítulo 11.5.

### O PID 1 é especial

O núcleo não aplica a ação padrão de um sinal ao PID 1 de um *namespace*: se o programa não trata
`SIGTERM`, ele é ignorado. [man: pid_namespaces(7)] Num contêiner, isso aparece como "o `docker stop`
demora exatamente 10 s". Soluções, em ordem:

1. Tratar `SIGTERM` no programa (feche conexões, grave o que falta e saia).
2. No Dockerfile, usar a forma `ENTRYPOINT ["/app"]`. A forma de texto põe um `sh` no meio, que não
   repassa o sinal.
3. `init: true` no compose, que põe um init mínimo para repassar sinais e recolher zumbis.

## 1.3 O escalonador

O Linux troca de thread na CPU com o **EEVDF**, que começou a substituir o CFS na versão 6.6. A
ideia: cada thread tem direito a uma parte igual do tempo; quem recebeu menos que a sua parte é
elegível; entre os elegíveis, roda quem tem o prazo virtual mais próximo. Fatias curtas dão prazo
mais próximo, o que favorece quem precisa de resposta rápida. [kernel: scheduler/sched-eevdf]

Três formas de dar prioridade, da mais simples à mais perigosa:

| Forma | Efeito | Quando usar |
|---|---|---|
| `Nice=` (−20 a 19) | Peso **dentro do mesmo grupo**. Cada ponto vale perto de 1,25 vez | Tarefa de fundo no mesmo serviço |
| `CPUWeight=` (1 a 10000, padrão 100) | Peso **entre serviços** do systemd ou contêineres | Proteger o serviço principal de um backup ou compilação |
| Tempo real (`SCHED_FIFO`, `SCHED_RR`) | Passa na frente de tudo que é normal | Só áudio profissional e afins. Um laço infinito aqui toma até 95% da CPU e deixa a máquina quase inutilizável |

Peso só age quando falta CPU: com CPU sobrando, um serviço de peso 20 usa tudo que quiser. É isso
que o torna mais seguro que um teto.

**Armadilha:** `nice` compara só threads do mesmo cgroup. Dois serviços do systemd com `nice`
diferentes dividem a CPU pelo peso do **serviço**, não pelo `nice`, quando o controlador de CPU está
ligado para eles (`systemctl show -p CPUWeight NOME` e `systemd-cgls`). [kernel: cgroup-v2]

### Teto de CPU e a latência que ele cria

`cpus: 1.0` no Docker ou `CPUQuota=100%` no systemd viram `cpu.max`: tantos ms de CPU a cada período
de 100 ms. [kernel: cgroup-v2] Acabou a cota, o grupo **inteiro** fica parado até o próximo período.

Exemplo: um programa com 4 threads ocupadas e teto de 1 CPU gasta os 100 ms em 25 ms de relógio e
fica **75 ms parado**. [conta] A média de uso parece ótima, e a voz engasga.

- Veja em `cpu.stat`: `nr_throttled` subindo é a prova.
- Para serviço em tempo real, prefira peso a teto. Ponha o teto em quem atrapalha, não em quem
  precisa responder.

## 1.4 Load average sem superstição

No Linux, o load conta threads rodando, na fila **e em estado `D`**. Não é "uso de CPU". Os três
números são médias que decaem com constantes de 1, 5 e 15 minutos, não médias dessas janelas.
[Gregg, *Linux Load Averages*]

- Load alto com CPU ociosa: alguém espera disco, `/mnt/c` ou uma trava do núcleo. Procure `D`.
- Compare com o número de CPUs (`nproc`) e, melhor ainda, com o próprio histórico da máquina.
- Para uma resposta direta, use o PSI: `/proc/pressure/cpu`, `memory` e `io` dizem a **porcentagem do
  tempo** em que alguém ficou parado por falta do recurso. `some` é "pelo menos uma tarefa";
  `full` é "todas as tarefas ativas". Memória ou disco com `full` alto por muito tempo é a máquina
  se debatendo. [kernel: accounting/psi]

## 1.5 Interrupções e trabalho invisível

Placa de rede e disco avisam a CPU por interrupções. O grosso do trabalho de rede roda depois, em
*softirq*. No `top`, `hi` e `si` mostram isso, e `st` (*steal*) mostra tempo que o **hipervisor** tirou
da VM. Num servidor virtual (WSL incluído), CPU "ociosa" dentro da VM não prova que o computador
hospedeiro está folgado: olhe os dois lados.

## 1.6 Conferência rápida

- [ ] O serviço trata `SIGTERM` e sai em menos tempo que o prazo de parada?
- [ ] O PID 1 do contêiner é o programa, e não um `sh`?
- [ ] O serviço que não pode engasgar tem peso maior, e não teto?
- [ ] `nr_throttled` está parado?
- [ ] O número de descritores e de threads é estável depois de horas?
