# 6. A rede dentro do Linux

Este capítulo cobre o que acontece **dentro da máquina**: sockets, filas, filtros e *namespaces*.
Protocolos, NAT de roteador, WAN, TCP e QUIC em teoria ficam na skill de fundamentos de rede. A ponte
com o Windows está no capítulo 9.

## 6.1 O caminho de um pacote que chega

```
placa → driver (NAPI, softirq) → GRO → [prerouting: conntrack, DNAT]
      → decisão de rota ─┬─ é para mim → [input] → fila do socket → recv()
                         └─ é para outro → [forward] → [postrouting: SNAT] → placa
```

Três lugares onde ele some, com a prova de cada um:

| Onde | Prova |
|---|---|
| Placa ou fila do driver | `ip -s link` (`dropped`, `missed`), `ethtool -S` |
| Filtro | `nft list ruleset` ou `iptables -L -v -n` com contadores |
| Fila do socket cheia | UDP: `RcvbufErrors` em `/proc/net/snmp`; por socket: `ss -uamnp`, campo `d` em `skmem` |

`nstat -az | grep -iE 'drop|err|overflow'` junta quase tudo.

**Esses contadores são por *namespace* de rede.** O hospedeiro mostra zero enquanto um contêiner perde
pacotes. Olhe dentro dele:

```bash
PID=$(docker inspect -f '{{.State.Pid}}' NOME)
grep ^Udp: /proc/$PID/net/snmp
sudo nsenter -t $PID -n ss -uamnp
```

## 6.2 Sockets e endereços

- `127.0.0.1` só a própria máquina (ou o próprio **namespace**). `0.0.0.0` todas as interfaces IPv4.
  `::` pode atender também IPv4, conforme `net.ipv6.bindv6only`.
- O `127.0.0.1` do contêiner não é o do hospedeiro. Programa em contêiner escuta em `0.0.0.0`, e quem
  restringe é a porta publicada.
- Portas abaixo de 1024 pedem root ou `CAP_NET_BIND_SERVICE`. O limite é ajustável em
  `net.ipv4.ip_unprivileged_port_start`.
- Portas de saída vêm de `ip_local_port_range` (32768 a 60999). Um serviço fixo dentro dessa faixa pode
  achar a porta ocupada por uma conexão de saída, de vez em quando.

| Quero saber | Comando |
|---|---|
| Quem escuta | `ss -tulpn` |
| Conexões e tempos | `ss -tino` |
| Memória e perdas por socket UDP | `ss -uamnp` |
| Rota que um destino usaria | `ip route get DESTINO` |
| Ver pacotes | `tcpdump -ni any udp port PORTA -c 50` |

**Tcpdump vê antes do filtro na entrada.** Aparece no tcpdump e não chega ao programa: suspeite do
filtro ou da fila do socket. Não aparece: o problema está antes desta máquina.

## 6.3 Buffers de socket

Um buffer de recepção absorve rajadas enquanto o programa está ocupado. Cheio, o UDP descarta em
silêncio e o TCP freia o outro lado.

- `setsockopt(SO_RCVBUF, n)` é limitado por `net.core.rmem_max`, **sem erro**. O núcleo dobra o valor
  para contar a administração, e `getsockopt` devolve o dobrado. [man: socket(7)] Leia de volta e
  registre no log o que conseguiu.
- O teto mudou: até o kernel 6.17, `rmem_max` e `wmem_max` saem em 212.992 bytes no x86-64; a partir do
  **6.18, em 4 MiB**. [código: net/core/sock.c] No WSL isso depende da série do kernel, 6.6 ou 6.18
  (`uname -r`).
- Pedir mais em kernel antigo: `/etc/sysctl.d/90-rede.conf` com `net.core.rmem_max=...`. Em contêiner,
  `net.core.rmem_max` não é por *namespace*: ajusta-se no hospedeiro, e no WSL isso vale para a VM toda.
- TCP se ajusta sozinho por `tcp_rmem`. Fixar `SO_RCVBUF` em TCP **desliga** o ajuste automático.
- **Buffer grande não conserta programa lento.** Ele troca perda por atraso. Em tempo real, leia rápido
  numa tarefa só para isso, e então dimensione para a maior pausa esperada: taxa × pausa. Ex.: 50 Mbps
  × 50 ms ≈ 312 KB. [conta]

## 6.4 Filtro e NAT

- O **netfilter** é o motor; `nftables` é a interface atual; `iptables` no Ubuntu costuma ser a versão
  que fala com o nftables. `ufw` é uma camada por cima. Ver os três ao mesmo tempo confunde:
  `nft list ruleset` mostra o que de fato está carregado, menos as regras feitas com `iptables-legacy`
  (`iptables-legacy -S`).
- Ordem na entrada: `raw` → conntrack → DNAT → rota → filtro. O DNAT do Docker vem antes do filtro de
  `INPUT` (capítulo 5).
- O **conntrack** guarda cada fluxo. Tabela cheia derruba conexão nova: `dmesg` diz `nf_conntrack:
  table full`. Compare `nf_conntrack_count` com `nf_conntrack_max`.
- UDP não tem conexão: o conntrack esquece o fluxo depois de um silêncio (30 s sem resposta e 120 s com
  ida e volta, por padrão). [kernel: nf_conntrack-sysctl] Mídia parada precisa de *keepalive*.
- Bloqueie com `drop` para fora e `reject` para dentro: em rede própria, um erro rápido ajuda o
  diagnóstico.

## 6.5 Fila de saída

Cada interface tem uma disciplina de fila (`tc -s qdisc`). `fq_codel` evita que uma transferência
grande atrase a voz **nesta máquina**. Ele não conserta a fila do roteador: isso é da skill de rede.
O kernel do WSL traz `fq`, `fq_codel` e `netem` como módulos, e não traz o `cake`. [código: config-wsl
6.18] O `netem` simula atraso e perda:

```bash
sudo tc qdisc add dev IFACE root netem delay 40ms 5ms loss 1%   # só em laboratório
sudo tc qdisc del dev IFACE root
```

## 6.6 Nomes (DNS) na máquina

O programa pergunta à libc, que segue `/etc/nsswitch.conf`: em geral `/etc/hosts` e depois DNS. O
endereço do servidor está em `/etc/resolv.conf`, muitas vezes um atalho para o `systemd-resolved`
(`127.0.0.53`). Use `getent ahosts NOME` para ver o que **o programa** veria. `dig` pula o `hosts` e o
nsswitch, então os dois podem discordar.

## 6.7 Ajuste de sysctl: a regra

Os padrões atuais são bons. Mude só com: sintoma medido, contador que prova o limite, um valor por vez,
arquivo em `/etc/sysctl.d/` com um comentário dizendo o porquê, e medição depois. Listas de "tuning"
copiadas da internet trazem ajustes de 2010 que hoje pioram.

## 6.8 Conferência rápida

- [ ] Cada porta aberta em `ss -tulpn` tem dono e motivo?
- [ ] `RcvbufErrors` parado durante uma chamada real, medido **dentro do contêiner**?
- [ ] O programa registra o tamanho de buffer que de fato recebeu?
- [ ] O filtro foi testado **de outra máquina**?
