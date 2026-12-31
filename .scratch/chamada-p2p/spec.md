# A chamada privada direta entre os dois (P2P)

Status: wontfix (descartada pelo Nilton em 23/12/2026)
Prioridade: baixa (35; nem urgente nem importante) — com o LiveKit em casa, a chamada a dois já não custa nada a mais; o ganho é privacidade
Depende de: `chamada-privada` (a chamada pelo LiveKit, que hoje é o caminho único).

## Objetivo

Na chamada privada, o áudio vai direto de um app ao outro, sem passar pelo servidor de mídia
(LiveKit). Dois motivos:

- **Privacidade:** o áudio não passa por uma máquina nossa. Hoje o LiveKit (SFU) recebe e repassa
  cada pacote. Ele não grava, mas poderia.
- **Disponibilidade e custo:** uma chamada entre dois não ocupa banda nem CPU do servidor de mídia.
  Com o LiveKit fora do ar, a chamada ainda funciona, se a sinalização (o servidor do Call)
  estiver no ar.

## O que precisa ser decidido

Esta spec é para discutir, testar e comparar antes de virar issue.

- **Como conectar.** WebRTC puro entre os dois (ICE com STUN, e TURN quando não houver caminho
  direto), com a oferta e a resposta (SDP) e os candidatos indo pelo WebSocket do Call. O SDK do
  LiveKit não faz P2P. Opções:
  - usar o `libwebrtc` que já vem com o SDK (o `webrtc-sys` em `vendor/`) direto, com o
    `PeerConnection`;
  - usar o `webrtc-rs` (Rust puro), como segunda pilha de áudio;
  - manter o LiveKit e só trocar a sala por uma P2P quando ela der certo, voltando para o LiveKit
    se não der.
- **TURN.** Sem TURN, uma parte das chamadas não conecta (redes corporativas, NAT simétrico, 4G;
  as estimativas comuns ficam entre 10% e 20%). Com TURN, o áudio volta a passar por uma máquina
  nossa (cifrado de ponta a ponta pelo DTLS-SRTP, mas pela nossa banda). Quanto custa um coturn, e onde ele roda (o Render não dá UDP)?
- **Privacidade de rede.** No P2P, cada um vê o IP do outro (é o candidato ICE). Isso pode ser
  pior para a privacidade que o LiveKit, que esconde os IPs. Uma opção "só pelo servidor" para
  quem não quer mostrar o IP.
- **Criptografia de ponta a ponta no LiveKit** (E2EE com chave por chamada) como alternativa ao
  P2P, se o objetivo for só privacidade.
- **O que muda na tela:** nada para quem usa, além de um indicador de "direto" ou "pelo servidor",
  talvez.

## Plano de testes e comparação

Um teste extensivo, com números, antes de decidir:

- **Modelos comparados:** LiveKit (como hoje), P2P direto, P2P pelo TURN e LiveKit com E2EE.
- **Medidas, em cada modelo:** tempo até conectar (do atender ao primeiro áudio), latência de ponta
  a ponta, jitter, perda de pacotes, CPU e memória do app, banda de cada lado e do servidor.
- **Redes:** mesma rede local, duas casas diferentes, um dos dois no 4G, uma rede corporativa com
  firewall e uma VPN.
- **Disponibilidade:** a chamada com o LiveKit fora do ar, com o TURN fora do ar e com a rede
  trocando no meio (Wi-Fi para 4G).
- **Custo:** a conta mensal estimada de cada modelo para 100, 1000 e 10000 chamadas por dia.
- O resultado vira uma tabela num ADR (`docs/adr/`), com a decisão.

## Muda o que já existe

Se aprovado, a sala da chamada privada deixa de ser do LiveKit (ou passa a ser só o plano B). O
token de voz da conversa (`POST /channels/{id}/voice/token`) pode sobrar para o plano B, e o
WebSocket ganha os eventos da oferta, da resposta e dos candidatos.
