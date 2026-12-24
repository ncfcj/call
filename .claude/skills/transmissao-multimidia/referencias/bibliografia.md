# Bibliografia

Consultas em 24/12/2026. Os códigos (L1, N9…) são os citados nos capítulos. **Lido**: página ou trecho consultado
nesta pesquisa, às vezes por resumo automático. **Referência**: obra conhecida da área, indicada para estudo, **não
relida aqui**. Antes de citar um número em decisão importante, abra a fonte.

## Por onde começar

1. *Digital Video Introduction* (L1): o vídeo digital do zero, em uma tarde. Grátis, com versão em português.
2. *WebRTC for the Curious* (L2): cada peça do WebRTC e o porquê. Grátis.
3. O texto do Discord de 2018 (P1) e o do Signal (P11): dois SFUs próprios contados por quem fez.
4. O texto do Parsec sobre o protocolo (P18): o que muda quando o atraso manda.
5. O texto da Meta sobre AV1 (P7): o que dá trabalho num codec novo, com números.
6. RFC 8854 (N4), sobre perda, antes de mexer em FEC.

## Livros

| | Obra | Situação |
|---|---|---|
| L1 | Leandro Moreira. *Digital Video Introduction*. https://github.com/leandromoreira/digital_video_introduction | referência |
| L2 | Sean DuBois e colaboradores. *WebRTC for the Curious*. https://webrtcforthecurious.com | referência |
| L3 | Colin Perkins. *RTP: Audio and Video for the Internet*, 2003. Velho nos codecs, atual em fila de chegada, sincronia e perda | referência |
| L4 | Iain Richardson. *The H.264 Advanced Video Compression Standard*, 2ª ed., 2010 | referência |
| L5 | David Bull e Fan Zhang. *Intelligent Image and Video Compression*, 2ª ed., 2021 | referência |
| L6 | Charles Poynton. *Digital Video and HD*, 2ª ed., 2012: cor, faixa, matriz | referência |
| L7 | Marina Bosi e Richard Goldberg. *Introduction to Digital Audio Coding and Standards*, 2002 | referência |
| L8 | Steven W. Smith. *The Scientist and Engineer's Guide to Digital Signal Processing*. Grátis: https://www.dspguide.com | referência |
| L9 | Ilya Grigorik. *High Performance Browser Networking*, 2013, cap. 18 sobre WebRTC. https://hpbn.co | referência |
| L10 | Salvatore Loreto e Simon Pietro Romano. *Real-Time Communication with WebRTC*, 2014 | referência |

## Normas e rascunhos

RFC em `https://www.rfc-editor.org/rfc/rfcNNNN`. As marcadas com * tiveram trecho consultado.

| | Norma | Assunto |
|---|---|---|
| N1 | RFC 3550, 3551, 7667 | RTP e as formas de grupo |
| N2 | RFC 8825 a 8835 | o conjunto WebRTC |
| N3 | RFC 4585, 5104, 4588, 8888, 8836 | pedidos de volta, reenvio, retorno e exigências do controle de taxa |
| N4 | RFC 8854*, 2198, 8627 | FEC no WebRTC, RED, FlexFEC |
| N5 | RFC 6184, 7798, 7741, 9628 | H.264, HEVC, VP8 e VP9 em RTP |
| N6 | RFC 6716, 8251, 7587 | Opus, correções, Opus em RTP |
| N7 | https://datatracker.ietf.org/doc/draft-ietf-mlcodec-opus-dred/ * | DRED; versão 07, 08/2026 |
| N8 | https://datatracker.ietf.org/doc/draft-ietf-avtcore-hevc-webrtc * | HEVC no WebRTC; versão 10, 10/2026 |
| N9 | RFC 9725; https://datatracker.ietf.org/doc/draft-ietf-wish-whep/ * | WHIP; WHEP, versão 05, 10/2026 |
| N10 | RFC 8216, 9317; https://datatracker.ietf.org/doc/html/draft-pantos-hls-rfc8216bis | HLS, LL-HLS e considerações de operação |
| N11 | https://datatracker.ietf.org/doc/draft-ietf-moq-transport/ * | MoQ; versão 23, 11/2026 |
| N12 | RFC 9000, 9221 | QUIC e datagramas |
| N13 | RFC 9605*, 9420, 3711, 5764 | SFrame, MLS, SRTP, DTLS-SRTP |
| N14 | RFC 6143* | RFB, o protocolo do VNC |
| N15 | RFC 9110, 9530; https://datatracker.ietf.org/doc/html/draft-ietf-httpbis-resumable-upload * | HTTP, hash em cabeçalho, envio retomável (versão 16, 11/2026) |
| N16 | RFC 6817 | LEDBAT, transferência que cede a vez |
| N17 | https://www.w3.org/TR/webrtc-stats/ * | definição de cada indicador |
| N18 | https://www.w3.org/TR/2026/WD-webrtc-svc-20260914/ * | modos de camadas |
| N19 | https://www.w3.org/TR/mst-content-hint * | dicas de conteúdo |
| N20 | ITU-T G.114, G.107, P.800, P.808, P.863, P.910; P.862 retirada: https://www.itu.int/rec/T-REC-P.862/en * | atraso e notas de qualidade |
| N21 | ITU-R BT.1359, ATSC IS-191 e EBU R37, lidos por https://www.its.ntia.gov/publications/download/11-474.pdf * e https://en.wikipedia.org/wiki/Audio-to-video_synchronization * | sincronia |
| N22 | https://veovera.org/docs/enhanced/enhanced-rtmp-v2 * | Enhanced RTMP v2, revisão de 11/2026 |
| N23 | https://datatracker.ietf.org/doc/html/draft-sharabayko-srt | SRT |

## Artigos

| | Artigo | Situação |
|---|---|---|
| A1 | Claypool et al. *The Effects of Network and Local Latency on CS:GO players*, 2021. https://web.cs.wpi.edu/~claypool/papers/csgo-net-local-21/paper.pdf | lido |
| A2 | *A Network Analysis on Cloud Gaming: Stadia, GeForce Now and PSNow*, 2021. https://arxiv.org/abs/2012.06774v4 | resumo |
| A3 | Valin et al. *DRED: Deep REDundancy Coding of Speech*, 2022. https://arxiv.org/pdf/2212.04453 | lido |
| A4 | *Evaluation of GPU Video Encoder for Low-Latency Real-Time 4K UHD Encoding*, 2025. https://arxiv.org/html/2511.18688v2 | lido |
| A5 | Michel et al. *Enabling Passive Measurement of Zoom Performance in Production Networks*, IMC 2022. https://www.cs.princeton.edu/~jrex/papers/zoom22.pdf | lido |
| A6 | *Measuring the Performance and Network Utilization of Popular Video Conferencing Applications*, 2021. https://arxiv.org/abs/2105.13478 | resumo |
| A7 | *Can You See Me Now? A Measurement Study of Zoom, Webex, and Meet*, 2021. https://arxiv.org/pdf/2109.13113 | lido |
| A8 | Fouladi et al. *Salsify: Low-Latency Network Video through Tighter Integration between a Video Codec and a Transport Protocol*, NSDI 2018. https://www.usenix.org/conference/nsdi18/presentation/fouladi | resumo; leitura para a ligação entre codificador e rede |
| A9 | Xia et al. *FastCDC*, USENIX ATC 2016. https://www.usenix.org/conference/atc16/technical-sessions/presentation/xia | resumo |

## Produtos

Chamada:

| | Página | O que tem |
|---|---|---|
| P1 | https://discord.com/blog/how-discord-handles-two-and-half-million-concurrent-voice-users-using-webrtc | Discord, arquitetura de voz, 2018 |
| P2 | https://discord.com/blog/how-it-all-goes-live-an-overview-of-discords-streaming-technology | Go Live, 2024 |
| P3 | https://discord.com/blog/meet-dave-e2ee-for-audio-video | DAVE; código em https://github.com/discord/libdave |
| P4 | https://discord.com/blog/every-voice-and-video-call-on-discord-is-now-end-to-end-encrypted | DAVE obrigatório, 05/2026 |
| P5 | https://discord.com/blog/how-we-moved-discord-voice-to-the-edge | voz na borda |
| P6 | https://discord.com/blog/from-blocky-to-brilliant-improving-video-quality-on-discord-go-live-on-amd-gpus | o defeito das chaves em AMD |
| P7 | https://engineering.fb.com/2026/06/22/video-engineering/adopting-av1-for-real-time-communication-rtc-meta/ | Meta, AV1 em chamada |
| P8 | https://engineering.fb.com/2024/06/13/web/mlow-metas-low-bitrate-audio-codec/ | Meta, MLow |
| P9 | https://techcommunity.microsoft.com/t5/microsoft-teams-blog/satin-microsoft-s-latest-ai-powered-audio-codec-for-real-time/ba-p/2141382 | Teams, Satin |
| P10 | https://aomedia.org/av1-adoption-showcase/microsoft-story | Teams, AV1 na tela |
| P11 | https://signal.org/blog/how-to-build-encrypted-group-calls/ | Signal, SFU em Rust |
| P12 | https://jitsi.org/blog/av1-and-more-how-does-jitsi-meet-pick-video-codecs/ | Jitsi, escolha de codec |

Acesso remoto e jogo:

| | Página | O que tem |
|---|---|---|
| P13 | https://community.teamviewer.com/English/kb/articles/108691-fundamental-security-overview | TeamViewer, conexão e cifra |
| P14 | https://www.teamviewer.com/global/support/knowledge-base/teamviewer-classic/troubleshooting/ports-used-by-teamviewer/ | TeamViewer, portas |
| P15 | https://anydesk.com/en/performance | AnyDesk, números do fabricante |
| P16 | https://support.anydesk.com/docs/firewall.md | AnyDesk, portas |
| P17 | https://anydesk.com/en/security | AnyDesk, cifra |
| P18 | https://parsec.app/blog/a-networking-protocol-built-for-the-lowest-latency-interactive-game-streaming-1fd5a03a6007 | Parsec, BUD |
| P19 | https://parsec.app/technology | Parsec, visão geral |
| P20 | https://support.parsec.app/hc/en-us/articles/360001562772-All-Advanced-Configuration-Options | Parsec, ajustes padrão |
| P21 | https://support.parsec.app/hc/en-us/articles/4440911373325-Parsec-Connectivity-Requirements | Parsec, rede |
| P22 | https://support.parsec.app/hc/en-us/articles/32381785123860-Improve-Stream-Quality-and-Color-Accuracy | Parsec, cor |
| P23 | https://games-on-whales.github.io/wolf/stable/protocols/index.html | protocolo do Moonlight |
| P24 | https://github.com/rustdesk/rustdesk-server ; https://deepwiki.com/rustdesk/rustdesk-server/2.1-system-overview | RustDesk, servidor e portas |
| P25 | https://learn.microsoft.com/en-us/azure/virtual-desktop/graphics-encoding | RDP, codificação da imagem |
| P26 | https://learn.microsoft.com/azure/virtual-desktop/rdp-shortpath | RDP por UDP |
| P27 | https://chromium.googlesource.com/chromium/src.git/+/HEAD/remoting/docs/architecture.md | Chrome Remote Desktop |
| P28 | https://www.tomshardware.com/video-games/pc-gaming/steam-adds-low-latency-pyrowave-codec-to-remote-play-new-codec-offers-better-game-streaming-on-local-networks-but-costs-5-10-times-more-bandwidth | Steam, PyroWave, 09/2026 |
| P29 | https://nvidia.com/en-us/geforce-now/system-reqs/ | GeForce NOW, rede pedida |
| P30 | https://aws.amazon.com/blogs/hpc/pushing-pixels-with-nice-dcv | Amazon DCV |

Codecs, captura e transmissão:

| | Página | O que tem |
|---|---|---|
| P31 | https://docs.nvidia.com/video-technologies/video-codec-sdk/13.1/nvenc-video-encoder-api-prog-guide/index.html ; https://docs.nvidia.com/video-technologies/video-codec-sdk/13.1/nvenc-application-note/index.html | NVENC, guia e tabela de recursos |
| P32 | https://learn.microsoft.com/en-us/windows-hardware/drivers/display/desktop-duplication-api | captura no Windows |
| P33 | https://opus-codec.org/demo/opus-1.6 | Opus 1.6 |
| P34 | https://wiki.xiph.org/Opus_Recommended_Settings | taxas do Opus |
| P35 | https://webrtc.googlesource.com/src/+/HEAD/modules/audio_coding/neteq/g3doc/index.md | NetEq |
| P36 | https://docs.rs/crate/aec3/0.1.8 | cancelador de eco em Rust: ordem e atraso |
| P37 | https://webrtchacks.com/red-improving-audio-quality-with-redundancy/ | RED contra o FEC do Opus |
| P38 | https://doc.haivision.com/SRT/1.5.4/Haivision/latency ; https://doc.haivision.com/SRT/1.5.3/Haivision/rtt-multiplier | SRT, prazo |
| P39 | https://developer.apple.com/documentation/http-live-streaming/enabling-low-latency-http-live-streaming-hls.md | LL-HLS |
| P40 | https://support.google.com/youtube/answer/7444635?hl=en | YouTube, atraso |
| P41 | https://developers.cloudflare.com/moq/index.md | MoQ na Cloudflare |
| P42 | https://aomedia.org/blog%20posts/AV2-What-the-Final-Specification-Means-for-Implementers/ | AV2, 07/2026 |
| P43 | https://noise.getoto.net/2026/06/20/vmaf-v1-good-is-not-good-enough/ | VMAF v1 (cópia do texto da Netflix) |

Arquivos e licenças:

| | Página | O que tem |
|---|---|---|
| P44 | https://docs.aws.amazon.com/AmazonS3/latest/userguide/qfacts.md | S3, envio em partes |
| P45 | https://developers.cloudflare.com/support/troubleshooting/http-status-codes/4xx-client-error/error-413 | Cloudflare, tamanho do corpo |
| P46 | https://support.discord.com/api/v2/help_center/en-us/articles/25444343291031.json | Discord, limite de envio |
| P47 | https://www.engadget.com/discord-is-switching-to-expiring-links-for-files-shared-off-platform-202533531.html | Discord, links que vencem |
| P48 | https://docs.syncthing.net/specs/bep-v1 | Syncthing |
| P49 | https://blog.libtorrent.org/2020/09/bittorrent-v2/ | BitTorrent v2 |
| P50 | https://magic-wormhole.readthedocs.io/en/latest/welcome.html | Magic Wormhole |
| P51 | https://docs.rs/crate/iroh/latest | iroh |
| P52 | https://en.wikipedia.org/wiki/Fast_and_Secure_Protocol | FASP, por fora |
| P53 | https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html | envio seguro |
| P54 | https://www.via-la.com/licensing-2/avc-h-264/avc-h-264-license-fees | H.264, valores |
| P55 | https://scancode-licensedb.aboutcode.org/cisco-avch264-patent.html | OpenH264, condições |
| P56 | https://www.streamingmedia.com/Articles/News/Online-Video-News/H.264-Streaming-Fees-What-Changed-Whos-Affected-and-What-It-Means-173935.aspx | H.264, tabela de 2026 |

Medição:

| | Página | O que tem |
|---|---|---|
| P57 | https://github.com/google/visqol | ViSQOL |

## Para acompanhar

- https://webrtchacks.com e https://bloggeek.me : WebRTC na prática.
- Notas de versão do Opus, do SDK do NVENC e do `str0m`.
- Blog de engenharia do Discord e da Meta, na parte de vídeo.
- Grupos do IETF: `avtcore` (mídia em RTP), `moq`, `mlcodec` (Opus), `ccwg` (congestionamento).
- Trabalhos das conferências USENIX NSDI, ACM IMC e ACM MMSys.
