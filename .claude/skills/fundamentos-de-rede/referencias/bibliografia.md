# Bibliografia

Consultas em 23/12/2026. Os códigos (L1, N9…) são os citados nos capítulos. **Lido**: página ou trecho consultado nesta pesquisa. **Referência**: obra conhecida da área, indicada
para estudo, não relida aqui.

## Por onde começar

1. *High Performance Browser Networking* (L5), capítulos 1 a 4: latência, TCP, UDP e TLS. Grátis.
2. Kurose e Ross (L1), de cima para baixo, com os laboratórios de Wireshark.
3. RFC 8085 (N11) antes de escrever qualquer coisa em UDP.
4. O guia de traceroute (G1) antes de culpar um provedor.
5. *TCP/IP Illustrated* (L2) como obra de consulta.

## Livros

| | Obra | Situação |
|---|---|---|
| L1 | Kurose e Ross. *Computer Networking: A Top-Down Approach*, 9ª ed. (inclui HTTP/3, QUIC, BBR e satélite LEO). https://gaia.cs.umass.edu/kurose_ross/ | página da edição lida |
| L2 | Fall e Stevens. *TCP/IP Illustrated, Volume 1: The Protocols*, 2ª ed., 2011 | referência |
| L3 | Peterson e Davie. *Computer Networks: A Systems Approach*. Código aberto: https://github.com/SystemsApproach/book | referência |
| L4 | Peterson, Brakmo e Davie. *TCP Congestion Control: A Systems Approach* | referência |
| L5 | Ilya Grigorik. *High Performance Browser Networking*, 2013. https://hpbn.co | cap. 1 lido; anterior ao HTTP/3 |
| L6 | Leonard Kleinrock. *Queueing Systems, Volume 1: Theory*, 1975 | referência |
| L7 | Ivan Ristić. *Bulletproof TLS and PKI*, 2ª ed. | referência |
| L8 | Stevens, Fenner e Rudoff. *UNIX Network Programming, Volume 1*, 3ª ed. | referência |
| L9 | Varghese e Xu. *Network Algorithmics*, 2ª ed., 2022: por dentro de placas, roteadores e servidores | referência |
| L10 | Michael Kerrisk. *The Linux Programming Interface*, 2010; Brendan Gregg, *Systems Performance*, 2ª ed. | referência |
| L11 | Tanenbaum, Feamster e Wetherall. *Computer Networks*, 6ª ed. (há edição brasileira) | referência |
| L12 | Peter Dordal. *An Introduction to Computer Networks*. Grátis: https://intronetworks.cs.luc.edu | referência |
| L13 | Radia Perlman. *Interconnections*, 2ª ed.: pontes, switches e roteadores | referência |

## Artigos

| | Artigo | Situação |
|---|---|---|
| A1 | Saltzer, Reed e Clark. *End-to-End Arguments in System Design*, 1984. https://web.mit.edu/Saltzer/www/publications/endtoend/endtoend.txt | lido |
| A2 | David Clark. *The Design Philosophy of the DARPA Internet Protocols*, SIGCOMM 1988 | referência |
| A3 | Mathis, Semke, Mahdavi e Ott. *The Macroscopic Behavior of the TCP Congestion Avoidance Algorithm*, 1997. https://courses.cs.duke.edu/fall24/compsci514/readings/mathis-tcpmodel-ccr97.pdf | lido |
| A4 | Van Jacobson. *Congestion Avoidance and Control*, SIGCOMM 1988 | referência |
| A5 | Gettys e Nichols. *Bufferbloat: Dark Buffers in the Internet*, ACM Queue, 2011. https://queue.acm.org/detail.cfm?id=2071893 | referência |
| A6 | Høiland-Jørgensen, Täht e Morton. *Piece of CAKE*, 2018. https://arxiv.org/abs/1804.07617 | lido |
| A7 | Høiland-Jørgensen et al. *Ending the Anomaly: Achieving Low Latency and Airtime Fairness in WiFi*, USENIX ATC 2017. https://arxiv.org/abs/1703.00064 | lido |
| A8 | Cardwell et al. *BBR: Congestion-Based Congestion Control*, ACM Queue, 2016 | referência |
| A9 | Nichols e Jacobson. *Controlling Queue Delay*, ACM Queue, 2012 | referência |
| A10 | Jason Donenfeld. *WireGuard: Next Generation Kernel Network Tunnel*, NDSS 2017. https://www.wireguard.com/papers/wireguard.pdf | lido |
| A11 | *IEEE 802.11be Wi-Fi 7: Feature Summary and Performance Evaluation*. https://arxiv.org/abs/2309.15951 | lido |

## Normas

RFC em `https://www.rfc-editor.org/rfc/rfcNNNN`. As marcadas com * tiveram o trecho citado conferido.

| | Norma | Assunto |
|---|---|---|
| N1 | RFC 791, 1918, 6598* | IPv4, faixas privadas, faixa do CGNAT |
| N2 | RFC 8200*, 8504*, 4861, 4862, 6092* | IPv6, requisitos, vizinhos, SLAAC, firewall doméstico |
| N3 | RFC 792, 4443, 4271 | ICMP, ICMPv6 e BGP |
| N4 | RFC 2131, 2516*, 4638 | DHCP, PPPoE, PPPoE com MTU 1500 |
| N5 | RFC 4787*, 5382* | NAT para UDP e TCP |
| N6 | RFC 6888*, 6887* | CGNAT e PCP |
| N7 | RFC 8899*, 8201, 4821 | tamanho de pacote no caminho |
| N8 | RFC 8305* e *draft-ietf-happy-happyeyeballs-v3-06** | IPv4 e IPv6 em paralelo |
| N9 | RFC 9000*, 9001, 9002*, 9221, 9308* | QUIC e como aplicar |
| N10 | RFC 826, 5227* | ARP e conflito de IP |
| N11 | RFC 768, 8085* | UDP e regras de uso |
| N12 | RFC 8445*, 7675* | ICE e consentimento |
| N13 | RFC 8489*, 8656* | STUN e TURN |
| N14 | RFC 9293*, 6298*, 5681*, 7323*, 8985* | TCP, RTO, congestionamento, janelas, RACK |
| N15 | RFC 7983* | separar STUN, DTLS e RTP na mesma porta |
| N16 | RFC 8325*, 8837* | DSCP no Wi-Fi e no WebRTC |
| N17 | ITU-T G.984, G.9807.1; visão geral dos PON*: https://itu.int/en/ITU-T/studygroups/2017-2020/15/Documents/flyers/Flyer_ITU-T_PON_Overview.pdf | fibra |
| N18 | Anatel, Resolução 717/2019* e Resolução Interna 444/2025*: https://informacoes.anatel.gov.br/legislacao/resolucoes-internas/2032-resolucao-interna-444 | qualidade no Brasil |
| N19 | RFC 9438*, 9406, 6928*, 6817 | CUBIC, HyStart++, janela inicial, LEDBAT |
| N20 | RFC 8289*, 8290* | CoDel e FQ-CoDel |
| N21 | RFC 3168, 9330*, 9331 | ECN e L4S |
| N22 | *draft-ietf-ccwg-bbr* (07, 11/2026)*, *draft-ietf-ippm-responsiveness* (09, 07/2026) | BBR; atraso sob carga |
| N23 | RFC 1034, 1035, 9460, 8484, 7858 | DNS, SVCB, DoH, DoT |
| N24 | RFC 9846, 9851, 9852, 10024 (lista conferida em https://www.rfc-editor.org/subjects/tls/) | TLS 1.3 atual, congelamento do 1.2, exigência do 1.3, híbrido pós-quântico |
| N25 | RFC 8446* | TLS 1.3 de 2018, substituída; base do que se diz sobre 0-RTT |
| N26 | RFC 9849* | ECH |
| N27 | RFC 9110, 9112, 9113, 9114* | HTTP |
| N28 | RFC 6455* | WebSocket |
| N29 a N33 | *draft-ietf-webtrans-http3*, *draft-ietf-moq-transport-23**, RFC 9297 | WebTransport e MoQ |
| N34 | RFC 3550*, 3711, 5764 | RTP, SRTP, DTLS-SRTP |
| N35 | RFC 6716, 7587 | Opus |
| N36 | RFC 8825, 8827, 8831, 8834, 8835* | WebRTC: visão, segurança, dados, mídia, transporte |
| N37 | ITU-T G.114 (05/2003)* | atraso na voz |
| N38 | RFC 9605 | SFrame |
| N39 | RFC 2198 | cópia redundante de áudio |
| N40 | RFC 2827* (BCP 38) | filtro de origem forjada |

## Produto e prática

| | Fonte |
|---|---|
| P1 | CableLabs, evolução do DOCSIS*: https://www.cablelabs.com/blog/docsis-technology-evolution |
| P2 | Starlink, latência (2024)*: https://www.starlink.com/public-files/StarlinkLatency.pdf |
| P3 | Cloudflare, vídeo pela rede deles*: https://developers.cloudflare.com/fundamentals/reference/policies-compliances/delivering-videos-with-cloudflare/ |
| P4 | Cloudflare, WebSockets*: https://developers.cloudflare.com/network/websockets/ |
| P5 | Cloudflare, portas do túnel*: https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/configure-tunnels/tunnel-with-firewall/ |
| P6 | Kernel Linux, ip-sysctl*: https://docs.kernel.org/networking/ip-sysctl.html |
| P7 | `udp(7)`* e `socket(7)`*: https://man7.org/linux/man-pages/man7/udp.7.html |
| P8 | Microsoft, `recvfrom`*, `pktmon`* e `Get-NetTCPSetting`*: https://learn.microsoft.com |
| P9 | AWS Builders' Library, *Timeouts, retries, and backoff with jitter**: https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter |
| P10 | CISA, TA14-017A, amplificação em UDP*: https://www.cisa.gov/ncas/alerts/TA14-017A |
| P11 | Wireshark, `mtr`, `iperf3`, `tc-netem(8)`: manuais das ferramentas |
| P12 | Kernel Linux, *scaling** e *segmentation offloads**: https://docs.kernel.org/networking/segmentation-offloads.html |
| P13 | WireGuard, conta do cabeçalho*: https://lists.zx2c4.com/pipermail/wireguard/2017-December/002201.html |
| G1 | Richard Steenbergen. *A Practical Guide to (Correctly) Troubleshooting with Traceroute*, NANOG 47*: https://major.io/wp-content/uploads/2012/06/RAS_Traceroute_Book_Format.pdf |

## Brasil

| | Fonte |
|---|---|
| B1 | NIC.br, 60% dos usuários com IPv6, 28/10/2026*: https://nic.br/noticia/releases/brasil-atinge-marca-de-60-de-usuarios-de-internet-ja-com-ipv6-habilitado/ |
| B2 | SIMET, perguntas frequentes*: https://medicoes.nic.br/faq/respostas-interpretacao-dos-resultados/ |
| B3 | Teletime, IX.br em 55 Tbps, 22/07/2026*: https://teletime.com.br/22/07/2026/ix-br-recorde-55-tbps-brasil/ |
| B4 | Café com Bytes, exigências de IPv6, 31/08/2026*: https://cafecombytes.com.br/2026/08/31/anatel-amplia-exigencias-de-ipv6-e-inclui-pequenos-provedores-em-novo-plano-nacional/ |
| B5 | Transmitter, porta lógica e Decreto 12.975/2026*: https://transmitter.com.br/cgnat-guardar-o-ip-nao-basta-mais-a-porta-logica-virou-obrigacao-e-ja-esta-em-vigor/ |
| B6 | Minha Operadora, 6 GHz e Ato 10.400/2026*: https://www.minhaoperadora.com.br/2026/08/decisao-da-anatel-rebaixa-wi-fi-6e-e-7-privilegiando-redes-moveis-entenda.html |

B3 a B6 são imprensa ou análise: para decisão legal ou de compra, leia o ato original.
