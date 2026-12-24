# 11. Diagnóstico

Leia para: servidor lento, travando, caindo, ou "não sei por onde começar".

## 11.1 O método

1. **Escreva o sintoma com número e hora.** "A API passou de 50 ms para 3 s às 14h05." Sem isso não dá
   para saber se consertou.
2. **O que mudou?** Deploy, atualização, configuração, carga. A maioria das quedas vem de uma mudança.
3. **Guarde a prova antes de reiniciar.** Reiniciar pode resolver e apagar a causa. Um minuto para
   `scripts/diagnostico.sh` e os logs.
4. **Uma hipótese por vez**, com a prova que a derruba. Prefira o teste que descarta mais coisas.
5. **Uma mudança por vez**, com jeito de desfazer. Meça de novo com o mesmo número do passo 1.
6. **Anote** causa, prova e correção. Se não achou a causa, escreva "causa não confirmada".

Se há gente parada, a ordem muda: guarde o mínimo, **volte ao estado bom** (versão anterior) e investigue
depois.

## 11.2 O primeiro minuto

Adaptado da lista de 60 segundos de Gregg. [Gregg, *Systems Performance*, 2020]

| Comando | O que procurar |
|---|---|
| `uptime` | Subindo ou descendo? Reiniciou há pouco sem ninguém pedir? |
| `dmesg -T \| tail -30` | OOM, erro de disco, `table full` |
| `vmstat 1 5` | `r` maior que os núcleos; `si`/`so` diferente de zero; `wa`, `st` |
| `mpstat -P ALL 1 3` | Um núcleo só a 100% |
| `pidstat 1 3` | Quem gasta |
| `iostat -xz 1 3` | `await` alto, `aqu-sz` crescendo |
| `free -m` | `available` |
| `cat /proc/pressure/*` | Quem espera, e por qual recurso |
| `ss -s`, `nstat -az` | Conexões, descartes |
| `top` | Conferência geral |

A primeira linha do `vmstat` e do `iostat` é a média **desde o boot**. Ignore-a. `mpstat`, `pidstat` e
`iostat` vêm no pacote `sysstat`. A hora do `dmesg -T` erra depois de uma suspensão: use `journalctl -k`.

## 11.3 Método USE

Para **cada recurso**, três perguntas: quanto está em **uso**, quanto está **esperando** (saturação) e
quantos **erros**. [Gregg, USE method] Erros primeiro, por serem os mais fáceis de interpretar.

| Recurso | Uso | Saturação | Erros |
|---|---|---|---|
| CPU | `mpstat -P ALL 1` | `vmstat` `r`; PSI `cpu`; `nr_throttled` no grupo | raro |
| Memória | `free -m` | PSI `memory`; `si`/`so` | OOM no `dmesg`; `memory.events` |
| Disco | `iostat -xz 1` | `aqu-sz`, `await`; PSI `io` | `dmesg`; `smartctl` (no Windows, em WSL) |
| Espaço | `df -h`, `df -i` | | `ENOSPC` nos logs |
| Rede | `sar -n DEV 1` | fila do socket em `ss` | `ip -s link`; `RcvbufErrors` (por contêiner: 6.1) |
| Descritores | `ls /proc/PID/fd \| wc -l` | | `EMFILE` |
| conntrack | contagem | | `table full` |

Para **serviços**, use a outra trinca: taxa de pedidos, taxa de erros, duração (em percentis, nunca só
média).

## 11.4 Do sintoma à suspeita

| Sintoma | Suspeitas em ordem | Prova que decide | Cap. |
|---|---|---|---|
| Processo morre com 137 | OOM da máquina; OOM do grupo; parada fora do prazo; `docker kill` | Log do núcleo (11.5) | 2 |
| Lento, CPU baixa | Disco; trava no programa; limite `cpu.max`; DNS | PSI; `nr_throttled`; pilha do programa | 1, 3 |
| Load alto, CPU baixa | Processos em estado `D` | `ps -eo state,wchan:32,cmd \| grep ^D` | 1 |
| Disco cheio, `du` não acha | Arquivo apagado e aberto; coberto por montagem; inodes | `lsof +L1`; `df -i` | 3 |
| Contêiner reinicia sem parar | Erro na partida; *healthcheck* mal medido por script; OOM | `docker logs --tail 50`, `docker inspect` | 5 |
| "Permission denied" | UID em volume; `x` num diretório; `noexec`; LSM | `namei -l`; `id`; `dmesg` | 5, 7 |
| "Address already in use" | Outro processo; no WSL, o Windows | `ss -tulpn`; `Get-NetTCPConnection` | 9 |
| UDP some | Firewall do Hyper-V; DNAT; fila do socket | `tcpdump` em cada etapa; `RcvbufErrors` no contêiner | 6, 9 |
| Servidor sumiu de madrugada | Windows Update; ociosidade do WSL; energia | Eventos do Windows; `journalctl --list-boots` | 8 |
| Fila ou atraso constante sem perda | Relógio torto | Ritmo contra um relógio de fora | 10 |
| Timer não rodou | Máquina desligada sem `Persistent`; unidade falhou | `systemctl list-timers --all` | 4 |
| Deploy ok, comportamento antigo | Contêiner não recriado; imagem em cache | `docker inspect -f '{{.Image}}'` | 5 |

## 11.5 Contêiner morto com 137

137 é SIGKILL. O código não diz **quem** mandou. Guarde as provas antes de religar:

```bash
docker inspect -f '{{.State.Status}} saida={{.State.ExitCode}} oom={{.State.OOMKilled}} fim={{.State.FinishedAt}} teto={{.HostConfig.Memory}}' NOME
journalctl -k --since yesterday | grep -iE 'out of memory|oom-kill|killed process'
journalctl -u docker --since yesterday | grep -iE 'using the force|restarting container'
docker logs --since 24h NOME 2>&1 | tail -50
```

| Achado | Leitura |
|---|---|
| `CONSTRAINT_NONE` no log do núcleo | Faltou memória na **máquina** (no WSL, na VM). Veja quem cresceu, não só quem morreu |
| `CONSTRAINT_MEMCG` | O grupo bateu no próprio teto |
| `using the force` no log do Docker | Parada que passou do prazo |
| Continua parado, apesar de `unless-stopped`, com o Docker no ar | Parada ou `docker kill`: depois de um OOM ele teria voltado |
| Nada disso | Não confirmada. Procure quem alcança o Docker |

- **Se o contêiner já voltou, `OOMKilled=false` não prova nada:** o Docker zera esse campo e o código de saída
  ao religar. [código: moby, `state.go`]
- No PostgreSQL, a morte de um processo **filho** faz o banco se recuperar sem derrubar o contêiner. 137 quer
  dizer que caiu o processo principal.
- Depois de religar, confira o log de recuperação e se o backup daquele horário existe.
- Conserto usual: limitar quem consome (compilação, CI), e não apertar o banco.

## 11.6 Entrar no processo

| Pergunta | Ferramenta | Custo |
|---|---|---|
| O que ele tem aberto? | `ls -l /proc/PID/fd`, `lsof -p PID` | Baixo |
| Em que chamada ele está parado? | `cat /proc/PID/wchan`, `cat /proc/PID/stack` | Baixo |
| Que chamadas ele faz? | `strace -f -p PID -c` | **Alto**: freia muito o processo |
| Onde gasta CPU? | `perf top -p PID`, `perf record -g` | Baixo a médio |
| Perguntas finas ao núcleo | `bpftrace`, ferramentas do BCC | Baixo, se bem escrito |

Em produção, prefira `perf` e eBPF a `strace`. No WSL, o `perf` do pacote do Ubuntu pode não casar com o
núcleo da Microsoft. [conhecimento geral: confira]

## 11.7 Depois de um travamento total

```bash
journalctl --list-boots
journalctl -b -1 -e              # as últimas linhas antes da queda
journalctl -b -1 -k -p warning
last -x | head
```

Log que para no meio, sem mensagens de desligamento, indica corte seco: energia, VM morta pelo Windows ou
travamento. Em WSL, cruze com o Visualizador de Eventos na mesma hora.

## 11.8 Erros de raciocínio comuns

- **Correlação de horário** tomada por causa.
- **Olhar só onde há painel.** Falta de alarme não é prova de saúde.
- **Média** escondendo os piores casos: olhe p95 e p99.
- **Testar do lugar errado**: `curl` dentro do servidor não prova acesso de fora.
- **Consertar três coisas juntas** e não saber qual resolveu.
- **Confiar no relógio** da máquina com defeito.
