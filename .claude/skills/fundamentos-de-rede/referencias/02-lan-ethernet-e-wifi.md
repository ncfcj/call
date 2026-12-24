# 02. LAN: Ethernet e Wi-Fi

Conteúdo: Ethernet · switch e laços · ARP e NDP · VLAN · Wi-Fi por dentro · Wi-Fi contra cabo · prioridade
no Wi-Fi · a rede de casa.

Uma **LAN** é o conjunto de aparelhos que se alcançam pela camada 2, sem roteador no meio: um **domínio de
broadcast**.

## Ethernet

- Quadro: MAC de destino (6), MAC de origem (6), tipo (2), dados (46 a 1500), FCS (4). [norma: IEEE 802.3]
- O FCS é um CRC. Quadro errado é **descartado em silêncio**: a Ethernet não reenvia. Quem percebe é o
  TCP ou a aplicação.
- MAC de 48 bits identifica a placa **no enlace**. Não atravessa roteador. Celulares usam MAC sorteado no
  Wi-Fi, o que atrapalha reserva de DHCP.
- **Full duplex** desde o switch: não há colisão. Uma ponta em modo automático e outra fixa pode cair em
  *half duplex* de um lado só. Sintoma: funciona leve e desaba sob carga, com colisões tardias e erros de
  FCS.
- **Jumbo frame** (MTU 9000) só vale se **todos** os aparelhos do trecho usarem. Na internet, não serve.

| Cabo | Uso comum |
|---|---|
| Cat5e | 1 Gbps e 2,5 Gbps a 100 m |
| Cat6 | 5 Gbps a 100 m; 10 Gbps em trecho curto (até uns 55 m) |
| Cat6A | 10 Gbps a 100 m |

Um par rompido ou conector ruim derruba o enlace para **100 Mbps** sem avisar. Confira a velocidade
negociada antes de culpar o provedor: `Get-NetAdapter` no Windows, `ethtool eth0` no Linux.

**Adaptador de rede pela tomada (powerline)** é meio compartilhado e sujeito a ruído: latência variável.
Para servidor ou mídia, prefira cabo. MoCA (coaxial) costuma ficar entre os dois. [prática]

## Switch

- Aprende: "o MAC X apareceu na porta 3". Destino conhecido sai só por aquela porta. Desconhecido,
  broadcast e multicast sem controle saem por todas (*flooding*).
- *Store-and-forward*: recebe o quadro inteiro, confere o FCS e só então repassa. A 1 Gbps custa ~12 µs
  por quadro cheio. [conta]
- **Laço** (dois caminhos entre switches) multiplica broadcast até parar a rede: *broadcast storm*. O
  STP/RSTP corta o laço. Switch simples doméstico não tem STP: ligar as duas pontas de um cabo no mesmo
  switch derruba a casa inteira.
- **Microrrajada.** Duas portas de 1 Gbps mandando para uma terceira de 1 Gbps, ou entrada mais rápida que
  a saída, enchem o buffer do switch em poucos milissegundos. Perda sem uso médio alto é sinal disso.
- *Pause frames* (802.3x) param o vizinho quando o buffer enche. Evitam perda e criam atraso para todos
  daquela porta.

## ARP e NDP: do IP ao MAC

- **ARP** (IPv4): pergunta em broadcast, resposta direta, guarda em cache. [norma: RFC 826]
- **NDP** (IPv6): usa ICMPv6 e multicast. Também anuncia o roteador. **Bloquear ICMPv6 quebra o IPv6.**
  [norma: RFC 4861]
- Ambos **confiam em quem responde**. Alguém na LAN pode se passar pelo gateway (*ARP spoofing*). TLS e SRTP
  protegem o conteúdo; a rede, não.
- **IP repetido.** Duas máquinas com o mesmo IP disputam o cache dos vizinhos, e a conexão falha "de vez em
  quando". O sistema pode detectar sondando antes de usar. [norma: RFC 5227] Diagnóstico: `arp -a` mostra
  o MAC mudando para o mesmo IP.

## VLAN

- Divide um switch em redes separadas. O 802.1Q põe 4 bytes no quadro, com número de 1 a 4094.
- Entre VLANs só se passa por roteador, e é aí que entra o firewall.
- Provedor usa VLAN para separar internet, TV e telefone na mesma fibra. Trocar o roteador da operadora
  exige configurar a VLAN certa.
- Em casa: visitantes e aparelhos de IoT longe do servidor.

## Broadcast e multicast

- Broadcast chega a todos da LAN e **não passa** por roteador. DHCP e ARP dependem dele.
- Multicast: um envio, vários interessados. mDNS usa `224.0.0.251` e `ff02::fb`, porta 5353. Na LAN funciona;
  na internet comum, **não existe multicast** disponível.
- No Wi-Fi, multicast e broadcast vão sem confirmação e, em geral, na taxa básica: gastam muito ar. Vídeo em
  multicast no Wi-Fi costuma ir mal.

## Wi-Fi por dentro

O ar é **um só e compartilhado**. Todos no mesmo canal, inclusive os vizinhos, disputam o tempo.

1. **Escuta antes de falar** (CSMA/CA). Ocupado? Espera, sorteia um tempo e tenta de novo.
2. **Confirma cada quadro.** Sem ACK, reenvia, várias vezes, muitas vezes em taxa menor.
3. **Junta quadros** (agregação) para gastar menos com o protocolo.

O que isso causa:

- **Perda vira atraso.** O IP vê pouca perda e muito jitter: a camada 2 escondeu a perda reenviando.
- **O tempo de ar é o recurso, não o Mbps.** Aparelho longe fala devagar e ocupa mais tempo. Num teste em
  UDP, a estação mais lenta tomou cerca de 80% do ar. [estudo: Høiland-Jørgensen et al., USENIX ATC 2017]
- **A vazão real fica bem abaixo da taxa anunciada**, muitas vezes perto da metade, pelo custo do protocolo e
  por ser half duplex. [prática]
- **A fila mora no ponto de acesso e na placa.** Com download cheio, o Linux da época somava centenas de
  milissegundos; com fila por estação e justiça de ar, caiu cerca de 10 vezes. As mudanças entraram no kernel
  4.8 a 4.11. [mesmo estudo]
- **Pausas periódicas.** Busca de outros canais e economia de energia param o rádio por dezenas de
  milissegundos ou mais. Travamento com intervalo fixo é pista disso.
- **Troca de ponto de acesso** (*roaming*) interrompe por um instante. Quem decide é o aparelho.
- **Terminal escondido.** Dois aparelhos que não se ouvem falam juntos e colidem no ponto de acesso.

### Faixas

| Faixa | A favor | Contra |
|---|---|---|
| 2,4 GHz | atravessa parede, vai longe | só 3 canais de 20 MHz sem sobreposição (1, 6 e 11); vizinhos, Bluetooth, micro-ondas |
| 5 GHz | muito mais canais, mais rápido | alcance menor; parte dos canais exige sair se houver radar (DFS), o que derruba por instantes |
| 6 GHz | limpo, canais largos | alcance curto; só aparelhos 6E e 7 |

**Brasil, 6 GHz:** o Ato 10.400, de 08/2026, deixou 5.925 a 6.425 MHz para o Wi-Fi e reservou 6.425 a
7.125 MHz ao celular. A regra vale a partir de 1º/03/2027. [relato de imprensa: Minha Operadora, 08/2026;
confira o ato na Anatel antes de comprar equipamento] Efeito prático: sobra 500 MHz, e canal de 320 MHz
do Wi-Fi 7 cabe uma vez só.

### Gerações

| Nome | Padrão | O que importa para latência |
|---|---|---|
| Wi-Fi 5 | 802.11ac | canais de 80 e 160 MHz em 5 GHz |
| Wi-Fi 6 / 6E | 802.11ax | **OFDMA**: o ponto de acesso agenda vários aparelhos no mesmo instante; melhora com muita gente |
| Wi-Fi 7 | 802.11be | **MLO**: usa mais de uma faixa ao mesmo tempo; canal de 320 MHz; 4096-QAM; reserva de tempo (R-TWT) |

Em simulação, dois enlaces de 160 MHz no Wi-Fi 7 deram atraso médio 28% a 36% menor que o do Wi-Fi 6.
[estudo: arXiv 2309.15951] Tudo depende de **os dois lados** terem o recurso.

**Canal largo não é sempre melhor.** Dobrar a largura dobra o ruído captado e a chance de vizinho. Em
apartamento, 20 MHz em 2,4 GHz e 40 ou 80 MHz em 5 GHz costumam ser mais estáveis. [prática]

### Sinal

- RSSI perto de -50 dBm é ótimo; -67 dBm é o limite usual para voz; abaixo de -75 dBm, ruim. [prática]
- O que decide é a **relação sinal-ruído** (SNR). Sinal forte com vizinho forte no canal é ruim.
- Repetidor sem fio no mesmo rádio gasta o ar duas vezes: cerca de metade da vazão. *Mesh* com cabo entre os
  pontos resolve.

## Prioridade no Wi-Fi (WMM)

O 802.11e tem quatro classes: voz (AC_VO), vídeo (AC_VI), normal (AC_BE) e fundo (AC_BK). As de cima esperam
menos para falar. A classe sai da marca DSCP do pacote:

| Tráfego | DSCP | Classe recomendada |
|---|---|---|
| Voz | EF (46) | voz |
| Vídeo interativo | AF41 (34), AF42 (36) | vídeo |
| Normal | 0 | normal |

- O mapeamento **padrão** de muito equipamento põe EF em *vídeo*, não em *voz*; a RFC 8325 recomenda
  corrigir. [norma: RFC 8325]
- A marca ajuda no **envio** do aparelho para o ponto de acesso. Na descida, depende do roteador. Na internet,
  costuma ser ignorada ou apagada.
- Prioridade não cria banda: com o ar cheio de vizinhos, ajuda pouco.

## Cabo ou Wi-Fi?

| Papel | Escolha |
|---|---|
| Servidor de qualquer coisa | **Cabo, sempre** |
| Quem transmite tela em qualidade alta | Cabo |
| Quem assiste ou fala | Wi-Fi de 5 ou 6 GHz, perto do ponto de acesso, serve |

Teste rápido: `ping` no **gateway** por um minuto. No cabo, abaixo de 1 ms e estável. No Wi-Fi, poucos
milissegundos com picos. Pico de 50 ms ou mais ali prova que o problema está dentro de casa.

Fontes: [bibliografia.md](bibliografia.md), itens L1, L2, A7, N10, N16.
