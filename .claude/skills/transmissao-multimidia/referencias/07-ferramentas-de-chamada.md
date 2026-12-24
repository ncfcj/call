# 07. Ferramentas de chamada e de transmissão ao vivo

Conteúdo: quadro geral · Discord · Zoom · Meet · Teams · WhatsApp e Messenger · Signal · Jitsi e SFUs abertos · Twitch
e YouTube · ferramentas de quem constrói · o que copiar.

Tudo aqui é o que está **publicado**, com a data. Produto fechado muda sem aviso.

## Quadro geral

| | Transporte | Grupo | Áudio | Vídeo | Cifra de ponta a ponta |
|---|---|---|---|---|---|
| **Discord** | UDP, WebRTC adaptado | SFU próprio | Opus | H.264, VP8, HEVC, AV1 | sim, em toda chamada desde 03/2026, menos palco |
| **Zoom** | UDP 8801, RTP próprio | SFU; direto com 2 pessoas | não divulgado | H.264 | opcional |
| **Meet** | WebRTC, UDP 19305 | SFUs ligados entre si | Opus | VP8, VP9, AV1 | opcional, em planos |
| **Teams** | RTP sobre UDP | servidor | Satin, Opus e outros | H.264, AV1 na tela | opcional, só a dois |
| **WhatsApp, Messenger** | WebRTC adaptado | direto a dois; SFU | MLow, Opus | H.264, AV1 | sim |
| **Signal** | WebRTC (RingRTC) | SFU próprio em Rust | Opus | VP8 em 2021 | sim |
| **Jitsi** | WebRTC | SFU aberto | Opus | AV1, VP9, VP8, H.264 | opcional |

[produto e estudos citados abaixo; o que não tem fonte abaixo é [prática] e deve ser conferido]

## Discord

**Como era em 2018** [produto]: mais de 2,6 milhões de pessoas em voz ao mesmo tempo, 850 servidores em 13 regiões,
220 Gbps e 120 milhões de pacotes por segundo de saída.

- **Motor nativo em C++** sobre o WebRTC, sem SDP, ICE nem DTLS/SRTP no app; no navegador, o padrão. O SFU próprio faz
  a ponte entre os dois.
- **Sem conexão direta:** ninguém vê o IP de ninguém, e o NAT deixa de ser problema.
- Nada é enviado no silêncio. O servidor apaga pacotes de quem foi silenciado pela moderação.
- Cada servidor de voz junta sinalização e SFU. Se o SFU cai, volta sem o cliente agir; se o servidor morre, o cliente
  percebe pela sinalização e recebe outro.

**Hoje:**
- **Borda da Cloudflare:** mais de 80% da voz e do vídeo, em mais de 300 cidades (eram 30). ~70% das regiões migradas
  melhoraram. [produto]
- **DAVE**, a cifra de ponta a ponta: grupo de chaves por MLS (RFC 9420), quadros cifrados depois do codificador e
  antes dos pacotes. O SFU continua repassando sem conseguir abrir. Protocolo e biblioteca abertos, auditados pela
  Trail of Bits. [produto]
- **Transmissão de tela (Go Live):** [produto, 03/2024]
  - vários métodos de captura, com troca automática se um falha;
  - som só do processo compartilhado e dos filhos;
  - codec que todos decodificam, renegociado a cada entrada e saída;
  - só transmite se alguém assiste, no ritmo do espectador mais lento;
  - mede fps, regularidade, atraso, VMAF e uso da rede, e pergunta a opinião no fim;
  - não sincroniza a tela com a conversa.

**Lição maior:** conserto de qualidade veio de **olhar os números de campo por tipo de placa**. O problema das AMD não
aparecia na média ([03](03-video.md)).

## Zoom

[estudo: Michel et al., 2022; arXiv 2109.13113 e 2105.13478, de 2021]

- Cabeçalho próprio de 8 bytes antes do RTP. Mídia ao servidor pela UDP 8801.
- Com 2 pessoas vai **direto**, depois de STUN na 3478, às vezes após dezenas de segundos. Entrou a terceira, volta ao
  servidor e fica lá.
- FEC de vídeo em fluxo separado (tipo 110 ao lado do 98).
- Modo de vídeo econômico a ~14 fps, contra ~28.
- Agressivo com os vizinhos: tomou mais de 75% de um enlace apertado contra outra chamada.

## Google Meet

- Cada pessoa entra no servidor mais próximo e eles conversam entre si: 30 a 40 ms na Europa, onde os outros passavam
  de 75. [estudo, 2021]
- Laboratório do WebRTC: o que entra no Chrome costuma ter nascido aqui.

## Microsoft Teams

- **Satin:** voz super larga desde 6 kbps, 1,7 ponto de nota acima do Silk nessa taxa; cada pacote é independente, e a
  sobra de banda vira redundância contra rajada. [produto]
- **AV1 na tela** desde 03/2024: 63% menos banda que H.264, segundo a própria Microsoft. [produto]

## WhatsApp e Messenger (Meta)

[produto, 06/2026 e 06/2024]

- AV1 na maioria dos celulares. Aparelho médio **recebe** AV1 e **envia** H.264.
- Memória, ano e versão do Android não previram quem aguenta AV1. Criaram uma nota a partir de medições de chamadas reais.
- Um codificador AV1 comum gastou 14% mais energia num Pixel 8; usam um próprio, mais leve.
- **Duas camadas de tempo com FEC só na de base**, ligado quando a perda sobe. Referência longa com confirmação para evitar chave.
- **MLow**, no áudio de rede ruim: nota 3,9 contra 1,89 do Opus a 6 kbps.

## Signal

[produto, 12/2021; código aberto, AGPL]

- SFU em Rust, escrito do zero: um pronto, modificado, não passava de 8 pessoas por causa da CPU. O próprio chegou a 40.
- Simulcast com VP8 e reescrita de sequência, tempo e identificador do quadro.
- Controle por atraso, no estilo do Google. Controle ao modo do TCP foi mal em vídeo.
- Chave por pessoa, trocada quando alguém entra ou sai, valendo 3 s depois.

É a melhor leitura para quem mantém um SFU em Rust. **Só leitura:** a licença não permite copiar para o Call.

## Jitsi e SFUs abertos

| Projeto | Linguagem | Licença | Para |
|---|---|---|---|
| Jitsi Videobridge | Java, Kotlin | Apache 2.0 | reunião pronta |
| LiveKit | Go | Apache 2.0 | SDK pronto, robôs de voz |
| mediasoup | C++ e Rust | ISC | biblioteca para montar o próprio |
| Janus | C | GPL 3 | *gateway* com plugins |
| str0m | Rust | MIT ou Apache | biblioteca sem rede própria; base do Nexus |
| Pion | Go | MIT | biblioteca completa |

[prática: confira a licença antes de usar]

O **Jitsi** escolhe AV1 primeiro, usa SVC cheio em AV1 e VP9, troca de codec quando entra um navegador sem apoio e
desce a complexidade quando a CPU aperta. [produto]

## Twitch e YouTube

O caminho é outro: OBS → RTMP (TCP) → recodificação em várias qualidades → pedaços HLS → CDN → player.

- O atraso é **escolha**: YouTube promete menos de 10 s na baixa latência e menos de 5 s na ultrabaixa. [produto]
- Quem assiste guarda segundos de vídeo; por isso não trava, e por isso não serve para conversar.
- Enhanced RTMP com várias faixas deixa quem transmite mandar todas as qualidades.

## Ferramentas de quem constrói

| Ferramenta | Para |
|---|---|
| **FFmpeg, ffprobe, ffplay** | converter, inspecionar, medir qualidade ([10](10-qualidade-e-medicao.md)) |
| **GStreamer** | montar uma cadeia de mídia em peças; tem WebRTC |
| **OBS Studio** | capturar e transmitir; GPL: referência de captura no Windows |
| **MediaMTX** | servidor que traduz RTSP, RTMP, SRT, HLS e WebRTC; ótimo para bancada |
| **Wireshark** | ver RTP, perda e variação |
| `chrome://webrtc-internals` | ver tudo de uma chamada no navegador |

## O que copiar

1. **Servidor no meio** esconde IP e resolve NAT. Conexão direta é otimização, não base.
2. **Transmitir só com plateia, e só o que está na tela.**
3. **Som do processo, não do computador.**
4. **Redundância que liga com a perda**, e só onde vale mais.
5. **Plano B em cada peça:** captura, codec, codificador, servidor.
6. **Medição de campo separada por hardware e região**, com a opinião da pessoa ao lado.
7. **Cifra de ponta a ponta sem perder o SFU**, com MLS e quadro cifrado.

Fontes: [bibliografia.md](bibliografia.md), N13, A5 a A7, P1 a P12, P40.
