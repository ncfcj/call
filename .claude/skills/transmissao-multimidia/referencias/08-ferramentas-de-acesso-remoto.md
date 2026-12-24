# 08. Ferramentas de acesso remoto e jogo pela rede

Conteúdo: quadro geral · TeamViewer · AnyDesk · Parsec · Moonlight e Sunshine · RustDesk · RDP · VNC · Chrome Remote
Desktop · Steam · GeForce NOW e outros · o que copiar.

Número de fabricante é medido em condição ideal. Nenhum atraso abaixo foi conferido por nós.

## Quadro geral

| | Transporte | Direto? | Vídeo | Foco |
|---|---|---|---|---|
| **TeamViewer** | UDP ou TCP 5938; 443; 80 | ~70% [produto] | não divulgado | suporte, qualquer rede |
| **AnyDesk** | TCP 80, 443 ou 6568, com TLS | sim, quando dá | DeskRT, próprio | leveza |
| **Parsec** | UDP próprio (BUD), DTLS | 95% a 97% [produto] | H.264, H.265; 4:4:4 opcional | jogo e criação |
| **Moonlight + Sunshine** | RTP e ENet sobre UDP | sempre | H.264, HEVC, AV1 | jogo, aberto |
| **RustDesk** | UDP ou TCP, servidor próprio | tenta | VP8, VP9, AV1, H.264, H.265 | alternativa aberta |
| **RDP** | TCP, e UDP próprio com taxa controlada | sim | H.264, HEVC, codec de texto | escritório Windows |
| **VNC** | TCP | sim | retângulos, sem vídeo | simplicidade |
| **Chrome Remote Desktop** | WebRTC | tenta | do WebRTC | navegador |
| **Steam Remote Play** | UDP | tenta | H.264, HEVC, AV1, PyroWave | jogo em casa |
| **GeForce NOW** | RTP | servidor deles | H.264, HEVC, AV1 | jogo na nuvem |

[prática onde não há marca nem detalhe abaixo]

## TeamViewer

[produto]
- Os dois lados abrem conexão **de saída** a um servidor mestre, que os apresenta. Nenhuma porta de entrada.
- ~70% das sessões ficam diretas, em UDP ou TCP, até atrás de NAT. As outras passam pelos roteadores deles.
- **Escada:** 5938 por UDP ou TCP, depois TCP 443, depois TCP 80 (lento e sem reconectar). Mudou entre versões: a 13 tirou a 443.
- Chave RSA trocada entre os dois e sessão em AES-256; o roteador do meio não abre. A senha usa SRP: nunca viaja.

**Lição:** a fama de "sempre funciona" vem da **escada**, e não do codec. É o que falta em quase todo projeto próprio.

## AnyDesk

[produto]
- Codec próprio, o **DeskRT**, feito para interface: letras, linhas e áreas lisas. Diz funcionar com 100 kb/s e somar
  menos de 16 ms em rede local. Como funciona **não é divulgado**.
- Precisa de uma entre as portas TCP 80, 443 e 6568. As UDP 50001 a 50003 são só para achar aparelhos na rede local. A
  documentação de firewall **não cita UDP para a sessão**.
- TLS 1.3, RSA 2048 e AES-256. Inspeção de TLS quebra a conexão.

**Lição:** para área de trabalho, tratar a tela como interface economiza mais que um codec de filme melhor. O caminho
aberto mais próximo é o AV1 com ferramentas de conteúdo de tela.

## Parsec

[produto; parte dos textos é antiga]
- Protocolo próprio, o **BUD**: UDP, DTLS 1.2, garantia opcional e controle de congestionamento. Começou em TCP e
  saiu, porque "acrescenta uma tonelada de atraso".
- **Prioridade declarada: atraso, depois quadros, depois qualidade.**
- **Sem fila de vídeo.** Por isso precisa perceber o congestionamento **antes** de ele acontecer, encostando no limite
  sem formar fila.
- A rede fala com o codificador o tempo todo.
- Quadro na GPU da captura ao codificador e do decodificador à tela. ~7 ms acrescentados em rede local com cabo.
- Queda curta: **pausa** e mostra; encerra só após 60 s.
- Ajustes padrão que ensinam: 10 Mbps, 60 fps, H.265 com volta para H.264, fila de som de 50 a 100 ms, e sincronia
  vertical ligada ("evita corte, acrescenta atraso").
- Pede 10 Mbps de subida, 30 recomendados para 1080p60, e avisa que nenhum dos lados pode estar atrás de NAT duplo ou
  CGNAT.
- 4:4:4 e 10 bits são opções para quem trabalha com cor e texto.

## Moonlight e Sunshine

O melhor material **aberto** sobre o assunto. Nasceu do GameStream da NVIDIA. [terceiro: documentação do Wolf]

| Etapa | Porta | Cifra |
|---|---|---|
| Parear | TCP 47989 e 47984 | HTTPS depois do par |
| Combinar | TCP 48010, RTSP | não |
| Vídeo, RTP | UDP 47998 | opcional |
| Comandos, ENet | UDP 47999 | AES-GCM |
| Som, Opus em RTP | UDP 48000 | AES |

- FEC em cada quadro, invalidação de referência e VBV de um quadro (detalhes na `udp-tela-em-tempo-real`).
- Comandos vão num canal com garantia, separado do vídeo.
- **GPL-3.0:** ideias sim, código não.

## RustDesk

- Dois serviços pequenos: `hbbs` apresenta e ajuda a furar o NAT (21115 e 21116), `hbbr` retransmite (21117). Portas
  21118 e 21119 para navegador. [produto]
- Aplicativo e servidor em Rust. **AGPL-3.0:** só leitura.
- Mostra o mínimo para hospedar um TeamViewer: um apresentador, um retransmissor e chaves.

## RDP

[produto: Microsoft]
- Nasceu mandando **comandos de desenho**; hoje manda imagem codificada.
- **Modo misto:** separa texto, imagem e vídeo, cada um com o seu codec. É o padrão, porque ~80% do conteúdo é texto.
  Vídeo na tela inteira só compensa com imagem ou filme.
- Começa em TCP e **troca para UDP** se conseguir, com um controle de taxa próprio (URCP). Nunca atrasa a abertura
  para tentar o melhor caminho.
- Filme pode ser desviado: o servidor manda o vídeo original, e o cliente decodifica.

## VNC

[norma: RFC 6143]
- O cliente **pede** cada atualização; o servidor manda retângulos mudados: cru, copiado de outra parte da tela, ou
  compactado em blocos.
- *CopyRect* (mover janela sem mandar pixels) e cursor desenhado no cliente seguem boas ideias.
- A autenticação padrão é fraca e **não há cifra**: só por túnel.

## Chrome Remote Desktop

[produto: código do Chromium]
- WebRTC inteiro, com dois modos: acesso sem ninguém, e ajuda por código curto, que **pausa após 30 minutos** até o
  host confirmar.
- **Separa processos por privilégio:** o que fala com a rede não captura nem digita; quem captura e digita não fala
  com a rede. Pacote malicioso que estoure o decodificador cai numa caixa sem poder. É o desenho a imitar em controle
  remoto.

## Steam Remote Play

- Em 09/2026 ganhou o **PyroWave**: cada quadro sozinho, em *shader* da GPU. ~210 Mbps num teste; a Valve pede rede de
  1 Gbps e fala em 5 a 10 vezes mais banda. [terceiro: Tom's Hardware]
- **Lição:** em rede local, banda sobra e atraso falta. Um modo LAN pode gastar 100 Mbps ou mais para codificar em
  menos tempo e **não ter quadro-chave**: perder um quadro estraga só aquele.

## GeForce NOW, Stadia e DCV

- **GeForce NOW:** RTP; 25 Mbps em 1080p60, 45 em 4K120, menos de 80 ms até o servidor. [produto]
- **Stadia** (encerrado): provou que WebRTC comum serve para jogo; até ~45 Mbps, como o GeForce NOW. O PS Now usava
  protocolo próprio e não passava de 13. [estudo: arXiv 2012.06774]
- **Amazon DCV:** QUIC; pedaço perdido vira falha localizada na imagem, em vez de parada. [produto]

## O que copiar

1. **Escada de conexão** com volta automática, sem a pessoa configurar nada.
2. **Abrir rápido pelo caminho certo e melhorar depois**, como o RDP.
3. **Atraso, quadros, qualidade**, nesta ordem, e escrito.
4. **Cursor fora do vídeo.**
5. **Pausar e avisar** na queda curta, em vez de encerrar.
6. **Comandos em canal com garantia; posição do mouse sem.**
7. **Isolar por processo** quem fala com a rede e quem mexe no computador.
8. **Modo texto e modo movimento** separados, com escolha automática e botão para forçar.
9. **Consentimento visível, corte a um toque, prazo** ([11](11-seguranca-e-licencas.md)).

Fontes: [bibliografia.md](bibliografia.md), N14, A2, P13 a P30.
