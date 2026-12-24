# 13. O Call comparado com os outros

Retrato de 24/12/2026, tirado do código e da documentação do Call (versão 0.29.0). **Confira antes de usar.**
Repositório público: nada de segredo, IP ou detalhe interno do Nexus aqui.

A rede está no capítulo 14 da `fundamentos-de-rede`; medições de atraso e o laboratório, na `udp-tela-em-tempo-real`.

## O que existe

| Peça | No Call | Onde |
|---|---|---|
| Topologia | SFU próprio (Nexus), sem conexão direta | `docs/architecture/09-voz.md` |
| Voz | Opus CELT, 48 kHz, 20 ms, 128 kbps, mais cópia do quadro anterior a 64: ~192 kbps | `desktop/src/nexus_voice.rs` |
| Eco e ruído | AEC3, depois supressão clássica ou RNNoise; referência é a mistura tocada | `desktop/src/mic_cleaner.rs` |
| Fila de voz | fixa: 60 ms para começar, teto de 300 ms | `nexus_voice.rs`, `PREFILL` e `MAX_QUEUE` |
| Perda de voz | cópia, depois até 5 quadros inventados | `nexus_voice.rs` |
| Tela | captura por evento, NV12 na GPU, H.264 da placa, OpenH264 como volta | `capture.rs`, `screen.rs` |
| Taxa da tela | teto de 0,05 bit por pixel; desce com a banda | `screen.rs`, `bitrate` |
| Espectador lento | perde quadros, só ele | novidades da 0.28.0 |
| Som da tela | do processo da janela, Opus estéreo a 128 kbps | `loopback.rs`, `nexus_screen.rs` |
| Quem assiste | decodifica e mostra só o quadro mais novo | `nexus_screen.rs` |
| Atraso | medido por etapa, com mediana e p95 no log | `latency.rs` |
| Controle remoto | permissão a cada vez, faixa e atalho de corte independentes da janela do app | `desktop/src/remote.rs` |
| Arquivos | especificado, sem código | `.scratch/arquivos-no-chat/spec.md` |

## Onde já está no nível dos bons

- Servidor no meio, só transmite a quem assiste, som do processo: iguais ao Discord.
- Captura avisada pelo sistema e quadro na GPU até o codificador: o desenho do Parsec.
- Cópia do quadro anterior em CELT, com a combinação escolhida por medição.
- Corte do controle remoto que funciona com o app travado.

## O que vale testar

São **hipóteses**, tiradas da leitura do código contra a prática dos outros. Nenhuma foi medida. Cada uma vira tarefa
só depois da prova.

| # | O que se vê no código | Por que pode importar | Prova que decide |
|---|---|---|---|
| 1 | A fila de som não encurta depois de um pico: só há o teto de 300 ms. A voz se recompõe quando a pessoa cala. O **som da tela** é contínuo e pode ficar atrasado até o fim | a imagem mostra o quadro mais novo; som 300 ms atrás passa do limite de 185 ms da ITU | pausar a rede por 300 ms com vídeo tocando e ver a fila 1 minuto depois; bipe com clarão |
| 2 | Fila de voz fixa em 60 ms | atraso à toa no cabo, pouco em Wi-Fi ruim; o NetEq adapta | variação de chegada e falhas por minuto, nos dois casos |
| 3 | A mistura corta em ±1, sem limitador | duas vozes altas distorcem | gravar a mistura com três pessoas falando alto |
| 4 | 0,05 bit por pixel em qualquer resolução | 1080p60 fica em 6,2 Mbps; o Parsec parte de 10. Resolução menor pede **mais** bits por pixel | VMAF com jogo em 6, 8, 10 e 12 Mbps |
| 5 | Só 4:2:0, e taxa igual para texto e jogo | texto colorido borra; tela parada poderia refinar | recorte de código em 100% de zoom |
| 6 | Só H.264 | AV1 pode render mais, com placas RTX 40 ou mais novas nos dois lados | VMAF e atraso com o AV1 da placa, no conteúdo real |
| 7 | As medições de voz usaram PESQ, retirado pela ITU em 2024 e surdo acima de 8 kHz | a escolha segue plausível, mas falta a parte aguda | repetir a tabela com ViSQOL em 48 kHz |
| 8 | Não há registro de "som inventado" e "congelamento" com a definição do W3C | sem isso, não se compara versão com versão | dois contadores no log |
| 9 | Sem TURN | rede que barra UDP fica sem voz | já anotado na `fundamentos-de-rede` |

**Ordem sugerida:** 8, porque sem ele não se prova nada; 1 e 3, baratos e audíveis; 4 e 5, que decidem a nitidez; 6,
quando os dois lados tiverem placa.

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
