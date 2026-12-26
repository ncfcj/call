# 13. O Call comparado com os outros

Retrato de 24/12/2026, tirado do código e da documentação do Call (versão 0.30.0). **Confira antes de usar.**
Repositório público: nada de segredo, IP ou detalhe interno do Nexus aqui.

A rede está no capítulo 14 da `fundamentos-de-rede`; medições de atraso e o laboratório, na `udp-tela-em-tempo-real`.

## O que existe

| Peça | No Call | Onde |
|---|---|---|
| Topologia | SFU próprio (Nexus), sem conexão direta | `docs/architecture/09-voz.md` |
| Voz | Opus CELT, 48 kHz, 20 ms, 128 kbps, mais cópia do quadro anterior a 64: ~192 kbps | `crates/voice/src/codec.rs` |
| Eco e ruído | AEC3, depois supressão clássica ou RNNoise; referência é a mistura tocada | `crates/voice/src/cleaner.rs` |
| Fila de voz | de 40 a 160 ms, conforme a rede de cada um; teto de 300 ms | `crates/voice/src/mixer.rs`, `Arrivals` e `MAX_QUEUE` |
| Perda de voz | cópia, depois até 5 quadros inventados | `crates/voice/src/codec.rs` |
| Tela | captura por evento, NV12 na GPU, H.264 da placa, OpenH264 como volta | `capture.rs`, `screen.rs` |
| Taxa da tela | teto de 10 Mbps em 1080p60 e 25 em 4K60; desce com a banda | `screen.rs`, `bitrate` |
| Espectador lento | perde quadros, só ele | novidades da 0.28.0 |
| Som da tela | do processo da janela ou, na tela inteira, do PC menos o Call; Opus estéreo a 128 kbps | `loopback.rs`, `nexus_screen.rs` |
| Quem assiste | decodifica e mostra só o quadro mais novo | `nexus_screen.rs` |
| Atraso | medido por etapa, com mediana e p95 no log | `latency.rs` |
| Controle remoto | permissão a cada vez, faixa e atalho de corte independentes da janela do app | `desktop/src/remote.rs` |
| Arquivos | especificado, sem código | `.scratch/arquivos-no-chat/spec.md` |

## Onde já está no nível dos bons

- Servidor no meio, só transmite a quem assiste, som do processo: iguais ao Discord.
- Captura avisada pelo sistema e quadro na GPU até o codificador: o desenho do Parsec.
- Cópia do quadro anterior em CELT, com a combinação escolhida por medição.
- Corte do controle remoto que funciona com o app travado.

## O que foi testado

As nove hipóteses da primeira versão deste capítulo, com a resposta de 24/12/2026:

| # | Hipótese | Resultado |
|---|---|---|
| 1 | O som da tela ficava até 300 ms atrás da imagem depois de um engasgo | confirmado; corrigido na 0.29.0: volta ao normal em 10 s |
| 2 | Fila de voz fixa em 60 ms | confirmado em rede simulada: 21 falhas por minuto num 4G ruim e 20 ms à toa no cabo. Na 0.30.0 a fila vai de 40 a 160 ms: 1,4 falha no 4G, com 56 ms a mais; 30 ms no cabo |
| 3 | A mistura cortava em ±1 | confirmado; na 0.29.0 há um limitador |
| 4 | 0,05 bit por pixel em qualquer tamanho | confirmado por VMAF; 1080p60 foi de 6 para 10 Mbps na 0.29.0 |
| 5 | Só 4:2:0 borra texto colorido | confirmado: com x264 e código na tela, o erro de cor para em 35,6 dB **com qualquer taxa**; em 4:4:4 chega a 54 a 56 dB com taxa parecida. **Falta fazer** |
| 6 | AV1 no lugar do H.264 | em código na tela, depois de parada, empata com o H.264 (AV1 por software) e tem o mesmo limite de cor. Jogo e codificador da placa: **não testado** |
| 7 | A escolha da voz usou PESQ | refeita com ViSQOL em 48 kHz: 128 + 64 kbps segue a melhor, empatada com 144 + 48 |
| 8 | Sem registro de som inventado e congelamento | confirmado; os dois estão no log desde a 0.29.0 |
| 9 | Rede que barra UDP | confirmado: a sala abre, a mídia nunca conecta e, em 15 s, a conexão cai e o app fica tentando. **Falta fazer** |

As redes do item 2 são simuladas, e nada disto foi conferido ainda entre dois PCs reais.

**O que sobra, na ordem:** 5, porque a pessoa vê em toda tela com código; 9, só se alguém aparecer numa rede assim; 6,
com duas placas que tenham AV1.

- **Para o 5:** o codificador do Windows usado hoje recebe NV12, que é 4:2:0. Os caminhos são falar direto com o NVENC
  em 4:4:4, ou mandar a cor que falta num segundo quadro 4:2:0, como o modo AVC444 do RDP. Os dois lados precisam
  decodificar.
- **Para o 9:** levar a mídia por TCP ou TLS na 443, por um TURN ou pelo próprio WebSocket da sala. Com perda, atrasa
  mais que UDP: serve de último degrau da escada.

## Arquivos no chat

A spec já acerta: gravação em fluxo, hash no caminho, nome gerado, prazo e cota. Desta pesquisa, conferir:

- **25 MB** cabem folgados nos 100 MB por pedido da Cloudflare, e ficam acima dos 20 MB grátis do Discord.
- Nesse tamanho, **retomada é dispensável**. Passou de ~100 MB, ela e a divisão em pedaços viram obrigatórias.
- Durante uma chamada, **limite a taxa do envio**: é a mesma subida da voz e da tela. E a saída de cada download gasta
  a subida da casa do servidor.

## Decisões do dono que limitam as escolhas

- Conexão direta entre pessoas: descartada.
- Tela na maior qualidade que o host consegue; quem tem rede fraca perde fluidez **sozinho**.
- Voz por volta de 200 kbps, com cancelamento de eco e ruído.
- A chamada só acaba se a pessoa sai, fecha o app ou fica sem internet.
- Antes de mudar rede ou tela, pesquisar o que já funciona. O caminho mais curto é o [09](09-problemas-e-solucoes.md).
