---
name: fundamentos-de-rede
description: Consultar em qualquer dúvida ou decisão de rede, seja sobre camadas, LAN, Wi-Fi, modem, WAN, IP, NAT, DNS, TCP, UDP, QUIC, TLS, WebRTC, latência, segurança e diagnóstico.
---

# Fundamentos de rede

Base técnica para responder perguntas e tomar decisões de rede, no Call, no Nexus ou em qualquer
outro projeto. Pesquisa de 23/12/2026. Este arquivo traz o essencial; os capítulos em
`referencias/` trazem a teoria, os números e as fontes.

Se a pasta `referencias/` não estiver ao lado deste arquivo, leia os capítulos em
`https://raw.githubusercontent.com/ncfcj/call/main/.claude/skills/fundamentos-de-rede/referencias/<arquivo>`.

## Como usar

1. Ache a pergunta na tabela e **abra o capítulo antes de responder**. O resumo aqui não basta para
   decidir.
2. Separe o que é **norma**, o que é **medição** e o que é **suposição**. Cada afirmação dos
   capítulos traz a origem dela (legenda abaixo).
3. Falta um número da rede real? Peça a medição do capítulo 11 em vez de adivinhar.
4. Faça a conta: banda, ida e volta, fila e pacotes por segundo cabem em poucas linhas (capítulo 7).
5. Preço, versão, regra da Anatel, rascunho do IETF e limite de produto mudam. Confira na fonte antes
   de fechar a decisão.

| A pergunta é sobre | Capítulo |
|---|---|
| Como um dado sai de um PC e chega a outro; camadas; encapsulamento; de onde vem a latência | [01-caminho-do-pacote.md](referencias/01-caminho-do-pacote.md) |
| Cabo, switch, MAC, ARP, VLAN, Wi-Fi | [02-lan-ethernet-e-wifi.md](referencias/02-lan-ethernet-e-wifi.md) |
| Endereço IP, máscara, DHCP, IPv6, rota, MTU, ICMP, BGP | [03-ip-e-roteamento.md](referencias/03-ip-e-roteamento.md) |
| Modem, ONT, fibra, cabo, 5G, satélite, PPPoE, provedor, regras do Brasil | [04-modem-e-wan.md](referencias/04-modem-e-wan.md) |
| NAT, CGNAT, abrir porta, hairpin, STUN, TURN, ICE, túnel | [05-nat-e-travessia.md](referencias/05-nat-e-travessia.md) |
| TCP e UDP por dentro, portas, estados, timeouts, retransmissão | [06-transporte-tcp-e-udp.md](referencias/06-transporte-tcp-e-udp.md) |
| Vazão, fila, bufferbloat, congestionamento, justiça, contas | [07-desempenho-e-congestionamento.md](referencias/07-desempenho-e-congestionamento.md) |
| DNS, TLS, HTTP/1.1, 2 e 3, QUIC, WebSocket, SSE, WebTransport | [08-aplicacao-dns-tls-http-quic.md](referencias/08-aplicacao-dns-tls-http-quic.md) |
| Voz e vídeo: RTP, SRTP, WebRTC, SFU, mesh, jitter, quanto de banda | [09-tempo-real-e-webrtc.md](referencias/09-tempo-real-e-webrtc.md) |
| Ameaças, firewall, DDoS, VPN, o que expor | [10-seguranca.md](referencias/10-seguranca.md) |
| "Está lento", "caiu", "não conecta": método, comandos, como ler | [11-diagnostico.md](referencias/11-diagnostico.md) |
| Placa, interrupção, buffer de socket, epoll, IOCP, GSO, ajuste do sistema | [12-sockets-e-sistema.md](referencias/12-sockets-e-sistema.md) |
| Escolher protocolo, topologia, hospedagem; listas de conferência | [13-decisoes.md](referencias/13-decisoes.md) |
| A rede do Call e do Nexus hoje, e por que é assim | [14-rede-do-call.md](referencias/14-rede-do-call.md) |
| Livros, artigos e RFCs, com o que ler primeiro | [bibliografia.md](referencias/bibliografia.md) |

**Outras skills:** transmissão de tela, controle de taxa de vídeo, FEC, quadro-chave e relógios ficam
na `udp-tela-em-tempo-real`. A rede do WSL, `iptables`, `nftables` e administração do servidor ficam
na `fundamentos-linux`. Aqui fica a teoria que sustenta as duas.

**Legenda da origem:** **[norma]** RFC, IEEE, ITU ou regra da Anatel · **[estudo]** artigo com medição ·
**[livro]** · **[produto]** documentação do fabricante · **[conta]** calculado aqui · **[nosso]** código ou
medição do Call e do Nexus · **[prática]** costume da área, sem uma fonte única: valide no seu caso.

## As doze ideias que resolvem quase tudo

1. **A rede só promete tentar.** O IP pode perder, repetir, atrasar e trocar a ordem. Garantia se
   constrói nas pontas, e só a aplicação sabe qual ela precisa. É o argumento ponta a ponta.
   [estudo: Saltzer, Reed e Clark]
2. **Latência não se compra com banda.** Banda é a largura do cano; latência é o comprimento, mais as
   filas. A fibra leva cerca de 5 µs por km: São Paulo a Frankfurt custa ao menos ~98 ms de ida e
   volta, com qualquer plano. [conta]
3. **O caminho vale o que vale o seu pior trecho.** Só importa a banda, a perda e a fila do gargalo.
   Melhorar qualquer outro trecho não muda nada.
4. **Fila cheia é a causa mais comum de "a internet está ruim".** Um buffer de 1 MB num envio de
   20 Mbps soma 400 ms. [conta] Meça a latência **com a rede em uso**, não parada.
5. **Quem manda tem que se controlar.** O TCP e o QUIC fazem isso. No UDP puro, a obrigação é da
   aplicação. [norma: RFC 8085]
6. **TCP entrega tudo em ordem, ou espera.** Um pacote perdido segura todos os seguintes. Ótimo para
   arquivo e chat; ruim para voz e tela ao vivo.
7. **Perda e ida e volta multiplicam o prejuízo do TCP.** A vazão cai com o RTT e com a raiz da perda.
   [estudo: Mathis et al.]
8. **NAT é um porteiro com memória curta.** Quem está dentro sai; quem está fora não entra sem
   regra, e o registro expira parado. Mande algo antes de expirar.
9. **MTU: 1500 é o costume, não a garantia.** PPPoE, VPN e túnel encolhem. Datagrama de mídia por volta
   de 1200 bytes passa quase em todo lugar.
10. **Silêncio não é prova de queda, e conexão aberta não é prova de vida.** TCP parado não percebe que
    o outro sumiu. Use um batimento da aplicação e reconecte com espera crescente e sorteada.
11. **Endereço não é identidade.** IP muda, é dividido no CGNAT e pode ser falsificado em UDP. Autentique
    com criptografia.
12. **Meça nas duas pontas e nos dois sentidos.** Ida e volta podem usar caminhos diferentes, e uma média
    esconde o travamento: olhe mediana, p95, p99 e a maior pausa.

## Números de bolso

| O quê | Valor | Origem |
|---|---|---|
| Luz na fibra | ~200.000 km/s, ou 1 ms de ida e volta a cada 100 km | [livro: HPBN] |
| Cabeçalhos | Ethernet 14 + 4, IPv4 20, IPv6 40, UDP 8, TCP 20 a 60, RTP 12 | [norma] |
| Maior dado UDP sem fragmentar, MTU 1500 | 1472 no IPv4, 1452 no IPv6 | [conta] |
| Um quadro de 1500 bytes no fio | 1,2 ms a 10 Mbps; 123 µs a 100 Mbps; 12 µs a 1 Gbps | [conta] |
| TCP útil em 1 Gbps | ~941 Mbps | [conta] |
| MTU com PPPoE | 1492 | [norma: RFC 2516] |
| MTU mínima do IPv6 | 1280 | [norma: RFC 8200] |
| NAT UDP parado | deveria guardar 2 min ou mais; há quem solte em 30 s | [norma: RFC 4787, RFC 9308] |
| Redes que bloqueiam todo o UDP | 3% a 5% | [norma: RFC 9308] |
| Voz: atraso de boca a ouvido | abaixo de 150 ms quase não se nota; 400 ms é o teto de projeto | [norma: ITU-T G.114] |
| Corte de qualidade da Anatel, banda larga fixa | latência 80 ms, variação 40 ms, perda 2% | [norma: Res. Interna 444/2025] |

## Como responder

- Comece pela resposta ou recomendação, numa frase.
- Mostre o mecanismo: **em que camada** e **por que** acontece.
- Dê o número: a conta, a medição ou o limite da norma, com a origem.
- Diga o que faria a recomendação mudar.
- Termine com o teste que confirma, com o comando e o resultado esperado.
- Se for hipótese, diga que é. Se faltar medição, peça só a que decide.
