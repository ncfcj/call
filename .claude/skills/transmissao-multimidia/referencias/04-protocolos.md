# 04. Protocolos

Conteúdo: o mapa · RTP e WebRTC · WHIP e WHEP · RTMP · SRT e RIST · HLS e DASH · MoQ e QUIC · RTSP e NDI · qual atravessa a rede.

## O mapa

| Protocolo | Sobre | Atraso | Escala | Para |
|---|---|---|---|---|
| **WebRTC** (RTP) | UDP | < 0,5 s | SFU, até milhares | conversa, tela, controle |
| **WHIP / WHEP** | HTTP + WebRTC | < 0,5 s | igual | levar e buscar WebRTC sem sinalização própria |
| **SRT, RIST** | UDP | 0,1 a 1 s | ponto a ponto | levar sinal de qualidade por internet ruim |
| **RTMP** | TCP | 1 a 5 s | só a subida | OBS para Twitch e YouTube |
| **LL-HLS, LL-DASH** | HTTP | 2 a 5 s | CDN, milhões | ao vivo com alguma interação |
| **HLS, DASH** | HTTP | 10 a 30 s | CDN, milhões | ao vivo e gravado |
| **MoQ** | QUIC | < 1 s, regulável | retransmissores | promessa de unir os dois mundos |
| **RTSP** | TCP + RTP | < 1 s | rede local | câmera de segurança |
| **NDI** | rede local | < 100 ms | estúdio | produção de vídeo em LAN |

[prática] Os atrasos são ordens de grandeza: a configuração muda mais que o nome.

**Como nasceu essa divisão:** quem recupera perda **antes do prazo** usa UDP; quem prefere **cache e CDN** usa HTTP. O
resto é formato.

## RTP e WebRTC

O RTP é o envelope: sequência, hora e origem. O WebRTC junta RTP, cifra, travessia de NAT e controle de taxa. As peças
estão no capítulo 09 da `fundamentos-de-rede`.

O que as normas de mídia acrescentam:

| Peça | Norma | Serve para |
|---|---|---|
| Formato por codec | H.264 RFC 6184; HEVC RFC 7798; VP8 RFC 7741; VP9 RFC 9628; Opus RFC 7587; AV1 pela AOMedia | dividir quadro em pacotes |
| Pedidos de volta | RFC 4585 (NACK, PLI), RFC 5104 (FIR) | recuperar perda, pedir chave |
| Reenvio | RFC 4588 (RTX) | mandar de novo num fluxo à parte |
| FEC de vídeo | RFC 8627 (FlexFEC) | um pacote extra protege vários |
| Redundância de áudio | RFC 2198 (RED) | cópia do quadro anterior |
| Formas de grupo | RFC 7667 | SFU, MCU e outras |

**FEC ou reenvio?** A RFC 8854 manda preferir reenvio quando a ida e volta cabe no prazo, mandar só o FEC que cobre a
perda observada, e proteger só a camada de base. FEC em rede congestionada piora. [norma]

**Precisa do WebRTC inteiro?** Não, se os dois lados são seus. O Discord nativo tirou SDP, ICE e DTLS/SRTP, conecta
todos ao servidor e troca ~1.000 bytes para entrar. [produto] Ganhou velocidade e controle, e paga com uma cópia
própria do WebRTC para manter. Se há ou haverá navegador, mantenha o padrão no fio.

## WHIP e WHEP

- **WHIP** (RFC 9725, 03/2025): um `POST` com a oferta SDP devolve a resposta. Publicar WebRTC vira uma chamada HTTP.
  [norma] O OBS publica assim.
- **WHEP**: o mesmo para assistir. Rascunho 05, de 10/2026, em avaliação no IESG. [rascunho]
- Serve para **ligar ferramentas prontas** a um SFU. Não substitui a sinalização de uma chamada: não fala de quem
  entrou, nem de permissões.

## RTMP

- Vive da subida: todo programa de transmissão fala, toda plataforma aceita. TCP: perda vira fila.
- **Enhanced RTMP v2** (última revisão em 11/2026) traz HEVC, AV1, VP9, VVC, Opus, várias faixas e pedido de
  reconexão. [norma do grupo Veovera] As várias faixas permitem ao **emissor** mandar todas as qualidades e poupar o
  servidor de recodificar.

## SRT e RIST

Reenvio dentro de um **prazo fixo**: o pacote que não chegou a tempo é abandonado. Regra do SRT: `prazo =
multiplicador × RTT`, entre 20 e 8.000 ms. [produto: Haivision]

| Perda até | Multiplicador mínimo do RTT | Banda extra |
|---|---|---|
| 1% | 3 | 1% |
| 3% | 4 | 4% |
| 7% | 6 | 9% |
| 10% | 8 | 15% |
| 21% | 10 | 38% |

O fabricante avisa que os números são de uma versão antiga e que rajada pede mais. A tabela vale como **intuição para
qualquer reenvio**: com 3% de perda, espere quatro idas e voltas para quase nunca faltar nada. SRT não reduz a taxa do
vídeo sozinho: isso é com o codificador.

## HLS e DASH

O vídeo vira pedaços de poucos segundos, em várias qualidades, com uma lista. O **receptor** escolhe a qualidade de
cada pedaço. É arquivo por HTTP: atravessa tudo e cabe em qualquer CDN.

- **De onde vem o atraso:** tamanho do pedaço vezes quantos o player guarda. Pedaço de 6 s e três guardados dão ~18 s. [conta]
- **LL-HLS:** pedacinhos de ~200 ms dentro do pedaço, pedido que espera a novidade (acaba a sondagem) e dica do
  próximo. [produto: Apple]
- **CMAF** é o formato comum aos dois: guarde uma vez, sirva HLS e DASH.
- O YouTube promete menos de 10 s em baixa latência e menos de 5 s em ultrabaixa, sem 4K em nenhuma das duas. [produto]

## MoQ e QUIC

- **MoQ** (*Media over QUIC*): publicar e assinar faixas, com retransmissores no meio. A faixa se divide em **grupos**
  (dá para entrar no começo de um), e estes em **objetos**. `SUBSCRIBE` acompanha o ao vivo; `FETCH` busca o que
  passou.
- **Situação:** `draft-ietf-moq-transport-23`, de 02/11/2026. Ainda não é RFC; a meta é ir ao IESG no fim de 2026.
  [rascunho] A Cloudflare tem retransmissores em beta, recomendando a versão **18** do rascunho. [produto] Versões
  diferentes não conversam.
- **Quando olhar:** ao vivo para muitos com menos de 1 s, com navegador. Para chamada pequena, WebRTC está pronto e o
  MoQ não traz controle de eco, taxa ou codec.
- **QUIC puro** com datagramas (RFC 9221) é uma base boa para protocolo próprio: cifra, ida e volta medida e
  congestionamento já vêm. O controle de congestionamento comum dele mira vazão, não atraso: confira qual a biblioteca
  usa.

## RTSP e NDI

- **RTSP** só comanda (tocar, pausar); a mídia vai em RTP. Câmera IP fala isso. Não exponha na internet.
- **NDI** gasta dezenas a centenas de Mbps por fluxo para ter atraso e perda mínimos em rede local. É a mesma troca do PyroWave.

## O que atravessa a rede

| Barreira | O que passa |
|---|---|
| Rede doméstica com NAT | UDP com ICE, ou servidor público |
| Rede que barra UDP (3% a 5%) | TURN por TCP ou TLS na 443 |
| Rede que inspeciona TLS | quase só HTTPS comum; AnyDesk e Parsec pedem exceção [produto] |
| Proxy e CDN HTTP | HLS, DASH, WebSocket |

Todos os produtos de acesso remoto têm uma **escada**: UDP direto, UDP por retransmissor, TCP por porta própria, 443
([08](08-ferramentas-de-acesso-remoto.md)). Quem não tem a escada perde uma parte dos usuários e nem fica sabendo.

Fontes: [bibliografia.md](bibliografia.md), N1 a N12, N22, N23, P1, P38 a P41.
