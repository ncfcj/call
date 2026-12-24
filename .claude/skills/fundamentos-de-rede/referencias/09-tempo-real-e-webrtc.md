# 09. Tempo real e WebRTC

Conteúdo: o que muda em tempo real · orçamento de atraso · RTP e RTCP · WebRTC peça a peça · topologias · quanto de banda · voz ·
prioridade.

Taxa de vídeo, perda, FEC, quadro-chave, ritmo de envio e relógios: skill `udp-tela-em-tempo-real`.
Codecs, qualidade, arquivos e como fazem Discord, Parsec e outros: skill `transmissao-multimidia`.

## O que muda

Em arquivo, tarde é melhor que nunca. Ao vivo, **tarde é igual a perdido**. Troca-se garantia por prazo: o receptor segue sem o pedaço e
disfarça. Por isso UDP.

| Uso | Atraso aceitável (um sentido) | Fonte |
|---|---|---|
| Conversa | até 150 ms quase não se nota; acima de 400 ms, inaceitável em projeto | ITU-T G.114 |
| Tarefa muito interativa | sente-se já abaixo de 100 ms | ITU-T G.114 |
| Controle remoto, jogo em nuvem | o menor possível; mire em menos de 50 ms no total | [prática] |
| Assistir ao vivo, sem interagir | 1 a 10 s servem | [prática] |

**Defina o prazo antes do protocolo.** Transmissão de um para muitos sem conversa pede HLS e CDN, não WebRTC.

## Orçamento de atraso (de boca a ouvido)

| Etapa | Valor típico |
|---|---|
| Captura e buffer do microfone | 5 a 20 ms |
| Juntar o quadro de áudio | 20 ms (o próprio tamanho do quadro) |
| Codificar | 2 a 7 ms (olhar adiante do Opus) |
| Rede, um sentido | metade do RTT + fila |
| Buffer de jitter | 20 a 60 ms |
| Decodificar, misturar e tocar | 10 a 30 ms |

[prática] Some a sua linha **antes** de otimizar. Com 20 ms de rede, o atraso está nas pontas.

## RTP e RTCP

- Cabeçalho de 12 bytes: número de sequência (perda e ordem), carimbo de tempo da mídia (quando tocar), **SSRC** (de qual fonte). [norma: RFC 3550]
- O carimbo conta amostras: 48.000 por segundo no Opus, 90.000 no vídeo. **Não é a hora do dia.** O RTCP *Sender Report* liga os dois, e é ele que permite
  sincronizar voz e imagem.
- **RTCP:** relatório de perda e jitter, NACK ("faltou o 812"), PLI ("mande quadro-chave"), e retorno de chegada para o controle de taxa. Custo sugerido de 5%
  da sessão.
- Sequência de 16 bits **dá a volta** a cada 65.536 pacotes: uns 25 s num vídeo de 25 Mbps. [conta] Compare com aritmética circular.
- **SRTP** cifra o conteúdo e deixa o cabeçalho legível. É o que permite ao SFU rotear. Num SFU comum, **o servidor vê a mídia aberta**; esconder dele exige
  cifra a mais, de ponta a ponta (SFrame, RFC 9605).

## WebRTC, peça a peça

| Etapa | Peça | O que resolve |
|---|---|---|
| 1. Combinar | **Sinalização** (por sua conta: WebSocket) e **SDP** (oferta e resposta) | codecs, chaves, candidatos |
| 2. Achar caminho | **ICE**, com STUN e TURN | NAT (capítulo 05) |
| 3. Segurança | **DTLS** | troca de chaves; a impressão digital vai no SDP |
| 4. Mídia | **SRTP / SRTCP** | voz e vídeo |
| 4. Dados | **SCTP sobre DTLS** | canal de dados, com ou sem garantia e ordem |

- Tudo na **mesma porta UDP** (*BUNDLE* e *rtcp-mux*). Separa-se pelo primeiro byte: 0 a 3 STUN, 20 a 63 DTLS, 64 a 79 canal TURN, 128 a 191 RTP e RTCP. [norma: RFC 7983]
- Tempo até a primeira mídia ≈ sinalização + ICE (≥1 RTT) + DTLS (2 RTT no 1.2, 1 no 1.3) + primeiro quadro-chave.
- **A segurança do WebRTC depende da sinalização.** Quem controla a sinalização pode trocar a impressão digital. Por isso ela vai em TLS e autenticada.
- Canal de dados: para posição de mouse, sem garantia e sem ordem; para clique e tecla, com garantia. Mensagem de até ~16 kB é a mais compatível.

## Topologias

`N` pessoas, cada uma mandando taxa `B`:

| | **Mesh (P2P)** | **SFU** | **MCU** |
|---|---|---|---|
| Sobe por pessoa | (N-1) × B | **B** | B |
| Desce por pessoa | (N-1) × B | (N-1) × B, com escolha | **B** |
| Sobe do servidor | 0 | até N × (N-1) × B | N × B |
| CPU do servidor | 0 | baixa | **alta** (decodifica e recodifica) |
| Atraso a mais | nenhum | um salto | um salto + recodificar |
| Serve para | 2, talvez 3 | **3 a centenas** | aparelho fraco, telefone, gravação única |

- O SFU **repassa** sem abrir o vídeo. Pode escolher camada, pular quadros e silenciar por pessoa.
- **Servidor no meio não quer dizer lento.** Se fica perto e tem rede boa, o salto custa poucos ms, e às vezes a rota é melhor que a direta.
- Muita gente longe uma da outra: SFUs em cascata, um por região.

## Quanto de banda

**Cabeçalhos por pacote, IPv4:** IP 20 + UDP 8 + RTP 12 + autenticação 10 = **50 bytes**, mais extensões. IPv6: 70. Com AES-GCM a
autenticação ocupa 16, e a soma sobe 6.

**Voz**, quadro de 20 ms (50 pacotes por segundo) [conta]:

| Opus | No fio, IPv4 | Só de cabeçalho |
|---|---|---|
| 32 kbps | 52 kbps | 38% |
| 64 kbps | 84 kbps | 24% |
| 128 kbps | 148 kbps | 14% |
| 192 kbps (Call, com a cópia do quadro anterior) | 212 kbps | 9% |

Quadro de 40 ou 60 ms gasta menos cabeçalho, e cada perda dói mais.

**Subida do servidor**, no pior caso [conta]:

| Cena | Conta | Subida |
|---|---|---|
| 10 pessoas, todas falando, 212 kbps | 90 × 212 kbps | 19 Mbps |
| 1 tela de 25 Mbps, 4 assistindo | 4 × 25 | 100 Mbps |
| 1 tela de 25 Mbps, 9 assistindo | 9 × 25 | 225 Mbps |

**A tela manda no orçamento.** Reserve 20 a 30% de folga. Silêncio (DTX ou não repassar) corta quase toda a conta da voz.

## Voz: o que a rede precisa saber

- **Opus** tem quadros de 2,5 a 60 ms. O de 20 ms é o equilíbrio usual. [norma: RFC 6716]
- **Perda isolada** de 1 a 2%: o disfarce (PLC) resolve. **Rajada** de 60 ms ou mais ouve-se sempre.
- **FEC dentro do Opus** cobre um pacote perdido e só existe com a camada SILK (modos SILK e híbrido, não no CELT puro). Cópia do quadro anterior (*RED*) funciona em qualquer modo e custa banda. O Call usa a
  cópia. [nosso]
- **Voz tem prioridade sobre vídeo**, sempre: pesa pouco, e a falha incomoda mais. Num aperto, corte o vídeo.
- Voz e tela no mesmo gargalo sem ritmo de envio: um quadro grande de vídeo enfileira na frente da voz.

## Marcar prioridade (DSCP)

| Fluxo, prioridade alta | DSCP [norma: RFC 8837] |
|---|---|
| Áudio | EF (46) |
| Vídeo interativo | AF41 ou AF42 (34, 36) |
| Dados | AF21 |

Vale na LAN e no Wi-Fi (capítulo 02). A internet costuma apagar.

## Fora do navegador

O WebRTC é um conjunto de normas, não o navegador. Um app próprio pode usar só parte (ICE, DTLS, SRTP) e decidir a taxa por conta. O preço de usar a pilha é a
complexidade do SDP; o ganho é NAT, criptografia e um futuro cliente web resolvidos. Navegadores exigem ICE completo do lado deles e TURN sobre TCP e TLS disponível.
[norma: RFC 8835]

Fontes: [bibliografia.md](bibliografia.md), itens N12 a N16, N34 a N39.
