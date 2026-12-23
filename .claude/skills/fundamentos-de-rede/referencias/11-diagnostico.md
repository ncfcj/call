# 11. Diagnóstico

Conteúdo: método · sintoma e suspeita · separar os trechos · comandos no Windows e no Linux · ler ping e traceroute · iperf3 · capturar
pacotes · simular rede ruim · modelo de relato.

## Método

1. **Defina o sintoma com número e hora.** "Travou às 21h14 por 3 s", não "está ruim".
2. **Quem é afetado?** Um, todos, só os de fora, só no Wi-Fi? Isso corta metade das hipóteses.
3. **O que mudou?** Versão, rota, aparelho, provedor.
4. **Suba pelas camadas** ou **divida o caminho ao meio.** Teste o trecho do meio e fique com a metade ruim.
5. **Uma hipótese, um teste, um resultado esperado** escrito antes.
6. **Compare com o que funciona:** mesmo teste no PC bom.
7. Mudou, melhorou? **Desfaça e veja piorar.** Sem isso, pode ser coincidência.
8. Guarde os comandos e as saídas.

## Sintoma e primeira suspeita

| Sintoma | Suspeita | Teste que decide |
|---|---|---|
| Recusado na hora | nada escutando naquele IP e porta | `ss -lntup` no servidor |
| Demora e desiste | firewall, rota, porta não encaminhada, CGNAT | capturar no servidor: o SYN chega? |
| De fora funciona, de dentro não | hairpin | acessar pelo IP local |
| De dentro funciona, de fora não | porta, firewall, CGNAT, só em `127.0.0.1` | IP da WAN = IP público? |
| Abre e trava na primeira resposta grande | MTU (buraco negro) | ping com "não fragmentar" |
| Cai sempre após o mesmo tempo parado | prazo de NAT ou proxy | batimento a cada 20 s resolve? |
| Cai todos juntos | reinício, deploy, IP público mudou | hora do log do servidor |
| Lento só quando alguém baixa ou envia | bufferbloat | ping sob carga |
| Lento só no Wi-Fi | ar disputado ou sinal | ping no gateway, por cabo e por Wi-Fi |
| Trava com intervalo fixo | tarefa periódica, busca de canal, economia de energia | hora exata de cada pausa |
| Vazão presa em ~94 Mbps | enlace negociou 100 Mbps | velocidade da placa e do cabo |
| Vazão baixa só em destino longe | janela ou perda | conta do capítulo 07; `ss -ti` |
| Alguns sites abrem, outros não | IPv6 quebrado, MTU, DNS | `curl -4` e `curl -6` |
| Nome não resolve, IP funciona | DNS | consultar direto em 1.1.1.1 |
| Conecta, sem voz | mídia UDP barrada ou candidato errado | par de candidatos escolhido no ICE |
| Voz só para um lado | NAT ou firewall de um lado | contadores de envio e chegada nas duas pontas |
| Certificado inválido só num PC | relógio ou antivírus que intercepta | data, e emissor do certificado |

**Quem corta a conexão parada?** Abra a mesma conexão, sem batimento, por dois caminhos: direto no servidor e pelo proxy. Só o proxy cai: é o prazo dele. Os dois caem:
servidor, cliente ou sistema. Anote várias quedas: tempo constante é prazo; variável é rede ou reinício.

## Separar os trechos

```
PC ──① LAN── roteador ──② acesso── provedor ──③ internet── servidor ──④ máquina
```

Rode os quatro ao mesmo tempo, com hora, durante o problema:

| Trecho | Alvo do ping | Ruim aqui quer dizer |
|---|---|---|
| ① | IP do roteador | Wi-Fi, cabo, roteador |
| ② | primeiro salto do provedor | modem, fibra, fila no upload |
| ③ | o servidor, e também 1.1.1.1 para comparar | rota, congestionamento fora |
| ④ | no servidor: CPU, buffers, log | a máquina |

O problema está no **primeiro** trecho que piora. Se só ③ piora para o nosso servidor e não para 1.1.1.1, o defeito é da rota ou do nosso lado.

## Comandos

| Quero | Windows (PowerShell) | Linux |
|---|---|---|
| Meu IP, gateway, DNS | `Get-NetIPConfiguration` | `ip a; ip route; resolvectl status` |
| Meu IP público | `curl.exe https://1.1.1.1/cdn-cgi/trace` | `curl https://1.1.1.1/cdn-cgi/trace` |
| Velocidade do enlace | `Get-NetAdapter` | `ethtool eth0` |
| Vizinhos (MAC) | `arp -a` | `ip neigh` |
| Rota até um destino | `Find-NetRoute -RemoteIPAddress 1.1.1.1` | `ip route get 1.1.1.1` |
| Caminho | `tracert -d destino` | `mtr -rwzbc 100 destino` |
| Porta TCP aberta? | `Test-NetConnection destino -Port 443` | `nc -vz destino 443` |
| Quem escuta | `Get-NetTCPConnection -State Listen; Get-NetUDPEndpoint` | `ss -lntup` |
| Conexões, RTT e reenvio | `Get-NetTCPConnection` | `ss -tin` |
| Contadores de erro | `netstat -s`; `Get-NetAdapterStatistics` | `nstat -az`; `ip -s link` |
| DNS | `Resolve-DnsName nome -Server 1.1.1.1` | `dig nome @1.1.1.1` |
| Wi-Fi | `netsh wlan show interfaces` | `iw dev wlan0 link` |
| Tempo por etapa HTTP | `curl.exe -w` (abaixo) | igual |
| Vazão | `iperf3` | `iperf3` |
| Capturar | `pktmon` ou Wireshark | `tcpdump` |

`Test-NetConnection -Port` só testa **TCP**.

```bash
curl -so /dev/null -w 'dns %{time_namelookup} tcp %{time_connect} tls %{time_appconnect} 1º byte %{time_starttransfer} total %{time_total} ip %{remote_ip} http %{http_version}\n' https://exemplo.com
```

No Windows, use `curl.exe` e `-o NUL`. São tempos **acumulados**: a etapa é a diferença entre dois. `1º byte - tls` é um RTT mais o tempo do servidor.

## Ler o ping

- Mínimo ≈ distância. Mediana - mínimo ≈ fila comum. Máximo ≈ pior pausa.
- Faça 100 ou mais, não 4. `ping -n 300` no Windows, `ping -c 300 -i 0.2` no Linux.
- Perda em ping pode ser só limite de ICMP. Confirme com o protocolo de verdade.

## Ler o traceroute

A maioria lê errado. [guia: Steenbergen, NANOG 47]

1. **Latência ou perda alta num salto do meio que some nos seguintes não é problema.** O roteador trata a resposta ICMP como última prioridade, com
   limite de taxa, e continua repassando normalmente.
2. **Só vale se continuar até o fim.** Aumento que começa num salto e permanece em todos os seguintes: ali, ou na volta dali.
3. **Mostra só a ida, mas o tempo inclui a volta.** Peça também o traceroute do outro lado.
4. **Vários roteadores no mesmo salto** é divisão de carga: cada sonda foi por um caminho.
5. **Vários saltos com a mesma latência** podem ser um túnel MPLS.
6. **Se o último salto está bom, o caminho está bom.** `* * *` no fim, com o serviço funcionando, é firewall.
7. O nome do roteador costuma trazer cidade e operadora: `gru` é São Paulo; `mia`, Miami.

Prefira `mtr` por alguns minutos a um `tracert` único.

## iperf3

No servidor: `iperf3 -s`. No cliente:

```bash
iperf3 -c SERVIDOR -t 30            # sobe, TCP, 1 fluxo
iperf3 -c SERVIDOR -t 30 -R         # desce
iperf3 -c SERVIDOR -t 30 -P 4       # 4 fluxos: ficou bem maior? era janela ou perda
iperf3 -c SERVIDOR -t 30 -u -b 25M -l 1200   # UDP: perda e jitter na taxa que o app usa
```

- Em UDP, **suba a taxa aos poucos**: o ponto em que a perda começa é a banda real.
- Deixe um ping rodando junto: mostra o bufferbloat.
- `-R` mede o **upload do servidor**, que é o que importa para quem hospeda. Teste também na taxa total prevista, não só na de um.
- Teste também dentro da LAN. Se já é ruim ali, a internet é inocente.
- Não deixe o servidor do iperf3 aberto na internet.

## Ver a saúde de uma conexão TCP (`ss -tin`)

`rtt:12.3/1.5` média e variação · `cwnd:10` janela em segmentos · `retrans:0/7` reenvios · `delivery_rate` vazão · `rwnd_limited` o outro lado não lê rápido ·
`sndbuf_limited` nosso buffer é curto · `app_limited` o programa é que não manda.

As três últimas respondem "de quem é a culpa" antes de qualquer teoria.

## Capturar pacotes

**Capture nas duas pontas ao mesmo tempo.** Saiu de A e não chegou em B: rede. Chegou e o programa não viu: máquina.

```bash
sudo tcpdump -ni any udp port 7892 -c 200          # chega alguma coisa?
sudo tcpdump -ni eth0 -s 128 -w /tmp/c.pcap host 203.0.113.7
```

```powershell
pktmon filter add -p 7892; pktmon start --capture --comp nics --pkt-size 128 --file-name c.etl
pktmon stop; pktmon etl2pcap c.etl --out c.pcapng     # abre no Wireshark; não traz os descartados
pktmon etl2txt c.etl --out c.txt                      # descartes, com o motivo
```

O `pktmon` já vem no Windows e mostra **descarte com o motivo**, o que o Wireshark não faz. [produto: Microsoft] Com
`--comp nics` cada pacote aparece uma vez; para caçar descarte dentro do Windows, tire essa opção.

| Filtro do Wireshark | Acha |
|---|---|
| `tcp.analysis.retransmission` | reenvios |
| `tcp.analysis.zero_window` | programa que não lê |
| `tcp.flags.reset == 1` | quem cortou |
| `tls.handshake.type == 1` | abertura TLS e o nome pedido |
| `stun` / `rtp` / `quic` | mídia e QUIC |
| `icmp.type == 3 and icmp.code == 4`, ou `icmpv6.type == 2` | pacote grande demais |

- Captura na própria máquina mostra pacote **maior que o MTU** e "checksum errado": é a placa que divide e calcula depois. Normal.
- A captura traz dado pessoal. Corte o tamanho (`-s 128`), não publique, apague depois.

## Descarte dentro da máquina

| Onde | Linux |
|---|---|
| Placa | `ethtool -S eth0 \| grep -i drop` |
| Fila do kernel | 2ª coluna de `/proc/net/softnet_stat` |
| Buffer do socket UDP | `nstat -az UdpRcvbufErrors UdpSndbufErrors`; coluna `d` em `ss -uamn` |
| Fila de aceitação TCP | `nstat -az TcpExtListenOverflows` |
| Tabela de NAT | `dmesg \| grep conntrack` |

Subiu durante o problema? A rede é inocente.

## Simular rede ruim

```bash
sudo tc qdisc add dev eth0 root netem delay 50ms 10ms distribution normal loss 1% rate 20mbit limit 300
sudo tc qdisc del dev eth0 root
```

- Só age na **saída**. Para os dois sentidos, aplique nas duas pontas.
- `limit` conta **todos** os pacotes retidos, também os que só esperam o atraso. Some `taxa × atraso ÷ (8 × tamanho)` à fila que
  quer simular. 20 Mbps com 50 ms já guarda ~100 pacotes: com `limit 100`, haveria perda que você não pediu. O que passa disso é
  a fila: pequena simula roteador raso; grande, bufferbloat.
- Perda real vem em rajada: `loss gemodel 0.2% 20%` dá o mesmo ~1% de média, em grupos de ~5. A média é
  `p ÷ (p + r)`: `gemodel 1% 20%` seria quase 5%.
- Variação grande de atraso **troca a ordem** dos pacotes. Se não quer isso, use só `rate`.
- No Windows, `clumsy`. Nunca em produção.

## Modelo de relato

```
Sintoma: … (número, hora com fuso, quem)
Não acontece quando: …
Trechos: ① … ms p50/p95  ② …  ③ …  ④ …
Vazão: sobe … desce … | perda … | MTU … | IP público? CGNAT?
Hipótese: … porque …
Teste que confirma: … Resultado: …
Correção e prova de que voltou a piorar sem ela: …
```

Fontes: [bibliografia.md](bibliografia.md), itens G1, P6, P8, P11, L2.
