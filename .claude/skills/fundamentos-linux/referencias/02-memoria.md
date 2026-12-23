# 2. Memória

Leia para: "o Linux comeu a RAM", OOM, contêiner que reinicia sozinho, swap, vazamento, quanto dar
para a VM do WSL e para cada serviço.

## 2.1 Memória virtual

Cada processo enxerga um espaço de endereços só dele, dividido em páginas (4 KiB no x86-64). O
núcleo mapeia páginas virtuais em físicas sob demanda. Por isso `malloc` de 1 GB quase não gasta
nada: a memória só é entregue no primeiro toque, num **page fault**.

- **Falta menor:** a página já está na RAM, só faltava o mapa. Barata.
- **Falta maior:** é preciso ler do disco. Cara. `pidstat -r 1` mostra `majflt/s`.

### Quatro medidas que todo mundo confunde

| Medida | O que conta | Serve para |
|---|---|---|
| VSZ/VIRT | Tudo que foi reservado, tocado ou não | Quase nada |
| RSS/RES | Páginas na RAM, contando inteiras as compartilhadas | Olhada rápida; somar processos conta em dobro |
| PSS | Como RSS, dividindo as compartilhadas entre quem usa | Somar processos |
| USS / Private | Só o que é exclusivo | Quanto volta se o processo morrer |

PSS e Private ficam em `/proc/PID/smaps_rollup`. Para achar vazamento, acompanhe `Private_Dirty` ao
longo do tempo sob carga constante. Um valor alto e **estável** não é vazamento.

## 2.2 O page cache: RAM usada que está livre

O núcleo guarda na RAM o que leu e o que vai gravar no disco. Isso ocupa quase toda a memória ociosa
de propósito, e é devolvido quando alguém precisa. Portanto:

- No `free -h`, olhe **`available`**, não `free`. `available` estima quanto dá para usar sem ir ao
  swap. [man: proc_meminfo(5)]
- `Dirty` são páginas alteradas que ainda não foram ao disco. Elas somem numa queda de energia se
  ninguém chamou `fsync` (capítulo 3).
- `echo 3 > /proc/sys/vm/drop_caches` é ferramenta de teste. A documentação do kernel não recomenda
  em produção: o que foi jogado fora terá de ser lido de novo. [kernel: sysctl/vm]

## 2.3 Falta de memória: o que acontece, em ordem

1. Sobra menos que a marca baixa: o `kswapd` recupera páginas em segundo plano.
2. Não basta: a própria thread que pediu memória para e recupera (*direct reclaim*). Aqui nasce a
   latência que ninguém explica. O PSI de memória sobe.
3. Páginas de arquivo limpas são descartadas; páginas anônimas vão para o swap, se houver.
4. Nada mais a recuperar: o **OOM killer** escolhe um processo e o mata com SIGKILL.

Procure a prova: `dmesg -T | grep -iE 'out of memory|oom-kill'` ou `journalctl -k`. A linha diz se
foi o sistema inteiro (`CONSTRAINT_NONE`) ou um cgroup (`CONSTRAINT_MEMCG`). A diferença muda a
solução: no primeiro caso falta memória na máquina; no segundo, um contêiner bateu no próprio teto.

O OOM killer é o último recurso, e a máquina sofre bastante antes dele. Não conte com ele como
mecanismo de proteção: ponha limites.

## 2.4 Limites por serviço (cgroup v2)

| Arquivo | systemd | Docker/compose | Efeito |
|---|---|---|---|
| `memory.high` | `MemoryHigh=` | sem equivalente direto | Freia e força recuperação. Nunca chama o OOM killer |
| `memory.max` | `MemoryMax=` | `mem_limit` / `--memory` | Teto duro. Passou, OOM **dentro do grupo** |
| `memory.low` | `MemoryLow=` | `mem_reservation` / `--memory-reservation` | Proteção: os outros são espremidos primeiro, **se os grupos de cima também a tiverem** |
| `memory.min` | `MemoryMin=` | não tem | Proteção rígida |

[kernel: cgroup-v2; man: systemd.resource-control(5)]

- **O page cache conta** no uso do grupo. Contêiner "a 95%" pode estar só com cache. Em
  `memory.stat`, não se devolve `anon` nem `shmem`. O `shmem` aparece **dentro** de `file`, então o
  cache descartável é `file` − `shmem`.
- **`memory.events`** guarda a história enquanto o grupo existe: `high` (freadas), `max` (bateu no
  teto), `oom_kill` (mortes por qualquer OOM, inclusive o da máquina). Os números somam os grupos
  filhos; só do próprio grupo é `memory.events.local`. Quando o contêiner para, o grupo some e a
  contagem vai junto: a prova que fica é o log do núcleo.
- **`memory.low` é limitado pelos ancestrais.** O Docker grava a reserva só no grupo do contêiner. Se o
  grupo de cima (em geral `system.slice`) está em 0, a proteção efetiva contra o resto da máquina é
  **zero**. Para valer, reserve também em cima (`systemctl set-property system.slice MemoryLow=...`) e
  confira cada nível. Sem isso, não conte com `mem_reservation`.
- **Swap no Docker:** com `--memory` e sem `--memory-swap`, o contêiner ainda pode usar em swap o
  mesmo tanto da memória. Para proibir, iguale os dois. [Docker: resource constraints]
- Runtimes que se dimensionam pela máquina (JVM, Node, número de threads) podem ignorar o teto.
  Confira o que cada um enxerga.

**Como escolher o número.** Meça o pico de `anon` + `shmem` numa carga real por dias (no PostgreSQL,
conte o `shared_buffers` inteiro: ele é `shmem` e enche aos poucos), some folga (comece com
50%) e ponha isso em `memory.max`. A soma dos tetos pode passar da RAM se os picos não coincidem,
mas então falta geral de memória volta a ser possível. O caminho seguro é a soma dos tetos caber na RAM.

## 2.5 Swap

Swap não é "RAM de emergência": ele dá ao núcleo a opção de tirar da RAM memória anônima que ninguém
usa, em vez de jogar fora cache útil. Sem swap, a pressão cai toda sobre os arquivos, inclusive o
código dos programas, que passa a ser relido do disco. [Down, *In defence of swap*]

- Em servidor, um pouco de swap costuma ser melhor que nenhum. O problema é swap **em uso
  constante**: veja `si`/`so` no `vmstat 1`, não o total ocupado.
- `vm.swappiness` (0 a 200, padrão 60) é o custo relativo entre swap e arquivo, não a porcentagem de
  RAM em que o swap começa. [kernel: sysctl/vm]
- Serviço sensível a latência: `MemorySwapMax=0` só nele, em vez de desligar o swap de todos.

## 2.6 Overcommit

Por padrão (`vm.overcommit_memory=0`) o núcleo aceita mais reservas do que tem e recusa só o
absurdo. No modo 2 ele nunca promete além do limite, e quem pede demais recebe erro em vez de levar
OOM depois. [kernel: overcommit-accounting] O manual do PostgreSQL sugere o modo 2 para máquina
dedicada ao banco. Numa máquina com vários serviços, ele costuma quebrar programas que reservam muito
e usam pouco: não mude sem medir `Committed_AS` contra `CommitLimit`.

## 2.7 Páginas grandes

Páginas de 2 MiB reduzem faltas no TLB, mas podem gastar mais memória e criar pausas de compactação.
O kernel do WSL vem com THP em `madvise`: só quem pede recebe. [código: config-wsl 6.18] É um padrão
bom; mude só com medição.

## 2.8 Particularidades do WSL2

- A VM recebe por padrão **50% da RAM do Windows**, e swap de 25%. [Microsoft: wsl-config]
- Memória liberada por processos volta ao Windows sozinha. O cache volta conforme `autoMemoryReclaim`,
  que hoje vale `dropCache` por padrão. [Microsoft: wsl-config] Efeito colateral: depois de um tempo
  ocioso, as primeiras leituras vão ao disco de novo.
- O `memory=` do `.wslconfig` é teto da **VM inteira**: Docker, banco, compilações e todas as distros
  dividem o mesmo teto. Uma compilação pode causar OOM no banco. Limite a compilação.
- Existem dois níveis de falta de memória: a VM sem memória (OOM no `dmesg`) e o **Windows** sem
  memória, que pagina a VM para o disco sem que o Linux saiba. O segundo aparece como lentidão geral
  sem causa dentro do Linux.

## 2.9 Conferência rápida

- [ ] `available` tem folga no pico, e não só agora?
- [ ] Cada contêiner tem teto, e a soma deles cabe na RAM?
- [ ] `journalctl -k` não tem `oom-kill`?
- [ ] O PSI de memória fica perto de zero?
- [ ] O teto da VM do WSL deixa RAM para o Windows?
