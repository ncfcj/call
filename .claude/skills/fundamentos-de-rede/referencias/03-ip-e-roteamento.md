# 03. IP e roteamento

Conteúdo: endereço e máscara · faixas especiais · DHCP · IPv6 · rota · TTL e ICMP · MTU e fragmentação ·
BGP, pares e trânsito · anycast.

## Endereço e máscara (CIDR)

`192.168.0.10/24`: os 24 primeiros bits são a rede; os 8 que sobram, a máquina.

| Prefixo | Máscara | Endereços | Uso típico |
|---|---|---|---|
| /32 | 255.255.255.255 | 1 | uma máquina, numa rota ou regra |
| /30 | 255.255.255.252 | 4 (2 úteis) | enlace entre dois roteadores |
| /24 | 255.255.255.0 | 256 (254 úteis) | rede de casa |
| /16 | 255.255.0.0 | 65.536 | rede grande |

O primeiro é o endereço da rede e o último é o broadcast. **Máscara errada** dá um sintoma traiçoeiro:
alguns destinos funcionam e outros não.

### Faixas especiais do IPv4

| Faixa | O que é |
|---|---|
| 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 | privadas [norma: RFC 1918] |
| **100.64.0.0/10** | entre o provedor e o cliente, no **CGNAT** [norma: RFC 6598] |
| 127.0.0.0/8 | a própria máquina |
| 169.254.0.0/16 | automático: **o DHCP falhou** |
| 224.0.0.0/4 | multicast |
| 192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24 | para documentação e exemplos |
| 0.0.0.0 | ao escutar: "todas as interfaces" |

**Está atrás de CGNAT?** Compare o IP da WAN no roteador com o que um site mostra. Se forem diferentes, ou
se o da WAN estiver em 100.64.0.0 a 100.127.255.255 (ou numa faixa privada), há um NAT acima do seu.

## DHCP

Descobrir, oferecer, pedir, confirmar (DORA), em UDP 67 e 68. Entrega IP, máscara, gateway, DNS e prazo.
[norma: RFC 2131]

- O cliente renova na metade do prazo. Se o servidor sumir, usa até o fim e então perde o endereço.
- **Servidor precisa de IP fixo por reserva** no roteador, senão a porta encaminhada aponta para outro
  aparelho depois de um tempo.
- Dois servidores DHCP na mesma LAN (um segundo roteador ligado pela porta LAN) dão gateway errado para parte
  dos aparelhos.

## IPv6

- 128 bits. `2001:db8::1`, com `::` no lugar de uma sequência de zeros, uma vez só. Cabeçalho fixo de 40 bytes.
- **Sem NAT no desenho**: cada aparelho tem endereço global. Quem protege é o firewall, não a tradução.
- A LAN é sempre um **/64**. O aparelho monta o próprio endereço (SLAAC) com o prefixo que o roteador anuncia.
- O provedor delega um prefixo à casa (DHCPv6-PD). Muda de tempos em tempos em plano residencial.
- **Um aparelho tem vários endereços ao mesmo tempo**: `fe80::/10` (só no enlace), global estável e global
  temporário, que muda por privacidade. Servidor deve anunciar o estável.
- `fc00::/7` (na prática `fd…`) é o equivalente ao privado.
- A RFC 6092 descreve o firewall do roteador doméstico: barrar a entrada não pedida e guardar o fluxo UDP parado por ao
  menos 2 min, com 5 min de padrão. Ela também admite um modo transparente, que deixa tudo entrar. **Confira o do seu
  roteador.** Não há porta para "encaminhar": há regra de firewall para liberar.
- Só a origem fragmenta; roteador nenhum fragmenta. [norma: RFC 8200]

**Por que interessa a quem hospeda em casa:** com IPv6 dos dois lados não há CGNAT nem hairpin. No Brasil, 60%
dos usuários tinham IPv6 em 28/10/2026 (medição da APNIC). [NIC.br] Logo, IPv6 **soma**, não substitui: quem só
tem IPv4 ainda precisa de um caminho.

**Pilha dupla e Happy Eyeballs.** O cliente tenta IPv6 e, se demorar, tenta IPv4 em paralelo. Esperas sugeridas:
50 ms pela resposta AAAA e 250 ms entre tentativas. [norma: RFC 8305] A versão 3, que inclui QUIC e registros
SVCB, ainda é rascunho (rev. 06, 11/2026). Programa que tenta um endereço por vez, com o timeout inteiro em cada um,
parece "travado" quando o IPv6 está quebrado.

**Armadilha do `localhost`.** Pode virar `::1` ou `127.0.0.1`. Escute nos dois.

## Como um roteador escolhe

1. **Prefixo mais específico vence.** Com `10.0.0.0/8` e `10.1.2.0/24` na tabela, `10.1.2.3` segue a segunda.
2. Empate no prefixo: menor distância administrativa (o tipo da rota), depois menor métrica.
3. Nada casou? **Rota padrão** (`0.0.0.0/0` ou `::/0`). Sem ela: "rede inacessível".

A origem também importa: máquina com duas saídas (cabo e VPN, por exemplo) pode responder por uma interface
diferente da que recebeu, e o outro lado descarta. Ver: `ip route get <destino>` e `Find-NetRoute`.

**Dentro de uma organização**, os roteadores trocam rotas por OSPF ou IS-IS (todos conhecem o mapa e calculam o
menor caminho). Em casa, a tabela tem duas linhas: a LAN e a rota padrão.

## TTL e ICMP

- **TTL** (Hop Limit no IPv6) perde 1 por roteador. Em zero, o pacote morre e o roteador avisa por ICMP. Existe
  para laço não durar para sempre. O `traceroute` abusa disso: manda TTL 1, 2, 3 e lê quem reclama.
- **ICMP não é só ping.** Traz "destino inacessível", "porta fechada" e **"pacote grande demais"**. Bloquear todo o
  ICMP cria defeito difícil de achar.

## MTU, fragmentação e o buraco negro

- **MTU**: o maior pacote IP que cabe no enlace. **MSS**: o maior dado de um segmento TCP. `MSS = MTU - 40` no
  IPv4 e `MTU - 60` no IPv6, sem opções.

| Caminho | MTU | UDP máximo IPv4 / IPv6 |
|---|---|---|
| Ethernet comum | 1500 | 1472 / 1452 |
| PPPoE | 1492 | 1464 / 1444 |
| WireGuard, valor padrão que serve aos dois | 1420 | 1392 / 1372 |
| Mínimo do IPv6 | 1280 | 1252 no IPv4 / 1232 |

[conta, com os cabeçalhos das RFCs 791, 768, 8200 e 2516 e a lista do WireGuard]

- **Fragmentar é ruim.** Perder um pedaço perde tudo; NAT e firewall descartam fragmento sem porta; remontar gasta
  memória e abre ataque.
- **Descoberta clássica (PMTUD):** manda com "não fragmentar"; o roteador que não consegue responde por ICMP com
  o tamanho certo. **Se o ICMP é barrado, vira buraco negro**: o pequeno passa e o grande some.
- **Sintoma do buraco negro:** o ping funciona, a conexão abre, e trava na primeira resposta grande (no TLS, no
  certificado).
- **Remédios:** *MSS clamping* no roteador; `tcp_mtu_probing=1` no Linux; em UDP, sondar o tamanho pela própria
  aplicação (DPLPMTUD), que parte de uma base de 1200 bytes. [norma: RFC 8899]
- **Regra para UDP nosso:** datagrama de até ~1200 bytes e sem fragmentar. É o mesmo piso que o QUIC exige do
  caminho. [norma: RFC 9000]

Achar o MTU: `ping -f -l 1472 1.1.1.1` no Windows, `ping -M do -s 1472 1.1.1.1` no Linux. Diminua até passar e some
28.

## A internet: redes de redes

- Cada rede grande é um **sistema autônomo** (AS) com número próprio. O **BGP** troca "eu alcanço este prefixo,
  passando por estes AS". [norma: RFC 4271]
- O BGP escolhe por **política e contrato**, não por latência. Por isso um pacote de São Paulo para São Paulo às
  vezes passa por Miami.
- **Trânsito:** paga-se a alguém para alcançar o resto do mundo. ***Peering*:** duas redes trocam só o tráfego
  delas, muitas vezes de graça.
- **Ponto de troca de tráfego (IXP):** um lugar onde muitas redes se ligam. O IX.br passou de 55 Tbps em 25/06/2026,
  com 35,9 Tbps em São Paulo. [imprensa: Teletime, 22/07/2026] Provedor presente no IX.br local dá latência baixa
  para o conteúdo e para outros provedores que também estão lá.
- **BGP confia no vizinho.** Anúncio errado ou malicioso desvia tráfego (*hijack*). O RPKI assina quem pode anunciar
  o quê e reduz o problema.
- Rota muda sem aviso. Latência que pula de 12 para 40 ms e fica lá, sem perda, costuma ser troca de rota.

**Anycast.** O mesmo IP anunciado de vários lugares; o BGP leva ao "mais perto" em rota. É como funcionam
`1.1.1.1` e as CDNs. Ótimo para DNS e para a porta de entrada; numa conexão longa, uma mudança de rota pode levar a
outro servidor, que não conhece a conexão.

Fontes: [bibliografia.md](bibliografia.md), itens L1 a L3, N1 a N4, N7, N8, B1, B3.
