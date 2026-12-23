# 12. A rede dentro do computador

Conteúdo: a chegada de um pacote · a saída · onde se perde · buffers · modelos de E/S · um socket para muitos clientes · lotes e GSO ·
ajustes que valem · Windows · Rust.

Administração do servidor Linux, contêiner e WSL: skill `fundamentos-linux`. Como CPU, RAM e barramento trabalham: skill de fundamentos de computação.

## Chegada (Linux)

1. A **placa** recebe o quadro, confere o FCS e escreve na RAM por **DMA**, num anel de descritores. A CPU não copia.
2. **Interrupção.** Com tráfego, o **NAPI** desliga a interrupção e passa a buscar em lotes: melhor vazão, um pouco mais de atraso.
3. **GRO** junta segmentos vizinhos do mesmo fluxo num pacote grande, para o resto do caminho rodar uma vez só.
4. Filtros e NAT (netfilter, conntrack), decisão de rota.
5. **Transporte:** acha o socket pela quíntupla e põe na fila dele.
6. Acorda a tarefa; o `recv` **copia** para a memória do programa.

A 25 Mbps de pacotes de 1200 bytes são 2.600 pacotes por segundo: leve. A 1 Gbps cheio, ~99 mil por segundo: aí cada passo conta. [conta]

## Saída

Programa → cópia para o buffer do socket → TCP ou UDP → rota e filtro → **fila de saída** (*qdisc*: fq_codel, fq) → anel da placa → **TSO/GSO** divide em
pacotes → fio.

- `fq` espaça os pacotes de cada fluxo (*pacing*); o BBR precisa disso, e o TCP moderno faz também sem ele.
- Pacote na fila da máquina também é atraso. Para tempo real, **pouco buffer de envio**.

## Onde o pacote morre em silêncio

Anel da placa cheio · fila do kernel cheia · regra de firewall · tabela de conexões cheia · **buffer do socket cheio** · verificação errada. Os contadores estão
no capítulo 11.

O caso clássico: o programa pausou 50 ms (trava, disco, alocação), chegou um quadro-chave de 300 pacotes, e o buffer padrão encheu. Parece perda de rede.

## Buffers de socket

- **Recepção grande, em UDP, protege contra pausa do programa.** Quanto? `taxa × maior pausa`. 100 Mbps × 100 ms = 1,25 MB.
- O `SO_RCVBUF` é limitado por `net.core.rmem_max`, e o Linux **dobra** o pedido para cobrir a própria contabilidade. **Leia de volta** com `getsockopt` e registre em log. O Nexus
  faz isso.
- **Envio grande esconde congestionamento:** o programa acha que mandou, e está tudo na fila. Em tempo real, buffer curto e controle próprio.
- No TCP, **não fixe** o tamanho: desliga o ajuste automático. Para limitar atraso de envio, `TCP_NOTSENT_LOWAT`.

## Modelos de E/S

| Modelo | Como | Quando |
|---|---|---|
| Uma thread por conexão | bloqueia | dezenas de conexões; simples |
| **Prontidão** (`epoll`, `kqueue`) | "pode ler" → você lê | milhares; é o do tokio no Linux |
| **Conclusão** (`io_uring`, **IOCP**) | "já li para você" | milhares; é o do Windows |
| Espera ocupada | gira perguntando | microssegundos valem uma CPU inteira |

- No modo por borda (*edge-triggered*), leia **até** `WouldBlock`; senão, dado fica esquecido.
- **Nunca bloqueie a tarefa que lê o socket.** Disco, banco, criptografia pesada e decodificação vão para outra.
- Fila entre tarefas sempre com **limite** e com a decisão do que fazer ao encher: esperar, descartar o velho ou desconectar.

## Um socket UDP para muita gente

- Uma porta atende todos; separa-se por endereço de origem, ou por identificador dentro do pacote (sobrevive a troca de IP).
- **`SO_REUSEPORT`** deixa vários sockets na mesma porta, e o kernel divide por hash da quíntupla: escala por núcleo. A mesma pessoa cai sempre no mesmo, até mudar de
  endereço. [produto: socket(7)]
- Em placa com várias filas, o **RSS** divide por núcleo; o **RPS** faz isso por software. Muita placa, por padrão, só usa os IPs no hash de UDP: um par de IPs vai
  todo para um núcleo.
- Para poucos megabits, **uma thread com um socket resolve** e evita trava entre threads. Meça antes de dividir.

## Lotes

| Recurso | Linux | Efeito |
|---|---|---|
| `sendmmsg` / `recvmmsg` | vários pacotes por chamada | menos troca de contexto |
| **UDP GSO** (`UDP_SEGMENT`, 4.18+) | um buffer vira até 64 datagramas iguais | bem menos CPU por byte |
| **UDP GRO** (5.0+) | recebe vários de uma vez | idem |
| `MSG_ZEROCOPY`, `sendfile` | evita cópia | só compensa em envio grande |

[produto: udp(7)] O GSO solta **em rajada**: pequeno demais não ajuda, grande demais estoura fila rasa. No Windows há o equivalente (USO e URO).

## Ajustes que valem (servidor de mídia ou web)

| Ajuste | Por quê |
|---|---|
| `net.core.rmem_max` e `wmem_max` maiores | deixar o programa pedir buffer de alguns MB |
| `net.core.default_qdisc = fq` ou `fq_codel` | fila justa na saída |
| `net.ipv4.tcp_mtu_probing = 1` | sair de buraco negro de MTU |
| `net.ipv4.tcp_slow_start_after_idle = 0` | conexão ociosa que volta com volume |
| `net.core.somaxconn` e `backlog` do programa | pico de conexões |
| limite de arquivos abertos | cada conexão é um |

**Regra:** só mude o que uma medição pediu, um por vez, e registre o porquê. Lista de "sysctl mágicos" da internet costuma piorar. `tcp_tw_recycle` nem existe mais, e
quebrava clientes atrás de NAT.

## Windows

- `WSAECONNRESET` em UDP e `WSAEMSGSIZE`: capítulo 06.
- **Resolução do relógio:** esperas curtas arredondam para até ~15,6 ms sem pedir resolução maior. Um laço "a cada 5 ms" pode virar 15.
- **DSCP:** `IP_TOS` é ignorado por padrão; o caminho é `QOSAddSocketToFlow` (qWAVE).
- **Dois firewalls** quando há VM ou WSL: o do sistema e o do Hyper-V.
- TCP de cliente usa CUBIC. `Get-NetTCPSetting` mostra. [produto: Microsoft]
- A primeira escuta de porta faz o Windows perguntar ao usuário sobre o firewall. App que só **sai** não precisa de regra de entrada.

## Em Rust

- `tokio::net::UdpSocket` para o comum; `socket2` para buffers, `SO_REUSEPORT` e DSCP; `quinn-udp` para GSO, GRO e ECN em várias plataformas.
- **Lógica sem E/S** (*sans-IO*): o protocolo recebe bytes e hora, e devolve bytes e "me chame em tal hora". Testa-se com rede simulada e relógio falso, sem dormir. É
  o desenho do `nexus-transporte` e do `str0m`.
- Reaproveite o buffer de leitura. `BytesMut` evita alocar por pacote.
- Tempo de protocolo com `Instant`, nunca com a hora do dia.
- `set_nodelay(true)` em TCP interativo: o padrão é Nagle ligado.

Fontes: [bibliografia.md](bibliografia.md), itens L8 a L10, P6 a P8, P12.
