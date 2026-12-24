---
name: transmissao-multimidia
description: Consultar em dúvidas e decisões sobre transmitir áudio, vídeo, tela ou arquivos, seja codec, protocolo, qualidade ou travamento, e para ver como fazem Discord, TeamViewer, AnyDesk, Parsec e outros.
---

# Transmissão de áudio, vídeo e arquivos

Base técnica e bibliografia para decidir como levar som, imagem, tela e arquivo de um computador a outro, e para ver
como os produtos conhecidos resolveram o mesmo problema. Pesquisa de 24/12/2026. Este arquivo traz o essencial; os
capítulos em `referencias/` trazem os números e as fontes.

Se a pasta `referencias/` não estiver ao lado deste arquivo, leia os capítulos em
`https://raw.githubusercontent.com/ncfcj/call/main/.claude/skills/transmissao-multimidia/referencias/<arquivo>`.

## Como usar

1. Ache a pergunta na tabela e **abra o capítulo antes de responder**. O resumo daqui não basta para decidir.
2. Há um sintoma? Vá direto ao [09](referencias/09-problemas-e-solucoes.md): problema, prova a colher, soluções em
   ordem e quem já faz assim.
3. Olhe a origem de cada número (legenda abaixo). Número de fabricante é propaganda até ser medido.
4. Codec novo, licença, preço, limite de produto e rascunho do IETF mudam em meses. Confira na fonte antes de fechar a
   decisão.
5. Ideia de produto pode ser aproveitada; **código GPL ou AGPL não entra no Call**
   ([11](referencias/11-seguranca-e-licencas.md)).

| A pergunta é sobre | Capítulo |
|---|---|
| O caminho da captura à tela, prazos, orçamento de atraso, quanto pesa sem comprimir | [01-cadeia-e-prazos.md](referencias/01-cadeia-e-prazos.md) |
| Voz e som: Opus, eco, ruído, volume, fila de chegada, perda, mistura | [02-audio.md](referencias/02-audio.md) |
| Vídeo: H.264, HEVC, AV1, AV2, cor, quadros, taxa, codificador da placa, texto na tela | [03-video.md](referencias/03-video.md) |
| RTP, WebRTC, WHIP, SRT, RTMP, HLS, DASH, MoQ, QUIC: qual serve para quê | [04-protocolos.md](referencias/04-protocolos.md) |
| Várias pessoas, redes diferentes: SFU, simulcast, SVC, adaptação | [05-grupo-e-adaptacao.md](referencias/05-grupo-e-adaptacao.md) |
| Arquivos: envio, retomada, pedaços, hash, ponto a ponto, sincronização, limites | [06-arquivos.md](referencias/06-arquivos.md) |
| Como fazem Discord, Zoom, Meet, Teams, WhatsApp, Signal, Jitsi, Twitch e YouTube | [07-ferramentas-de-chamada.md](referencias/07-ferramentas-de-chamada.md) |
| Como fazem TeamViewer, AnyDesk, Parsec, Moonlight, RustDesk, RDP, VNC, Steam e GeForce NOW | [08-ferramentas-de-acesso-remoto.md](referencias/08-ferramentas-de-acesso-remoto.md) |
| "Está travando", "borrado", "com eco", "atrasado": problemas e melhores soluções | [09-problemas-e-solucoes.md](referencias/09-problemas-e-solucoes.md) |
| Medir qualidade e atraso: VMAF, POLQA, congelamento, bancada, ffmpeg | [10-qualidade-e-medicao.md](referencias/10-qualidade-e-medicao.md) |
| Cifra de ponta a ponta, captura e controle seguros, patentes e licenças | [11-seguranca-e-licencas.md](referencias/11-seguranca-e-licencas.md) |
| Escolher codec, protocolo e caminho; listas de conferência | [12-decisoes.md](referencias/12-decisoes.md) |
| O que o Call faz hoje, comparado com os outros, e o que vale testar | [13-no-call.md](referencias/13-no-call.md) |
| Livros, normas, artigos e páginas, com o que ler primeiro | [bibliografia.md](referencias/bibliografia.md) |

**Outras skills.** Pacotes, NAT, STUN, TURN e contas de banda: `fundamentos-de-rede`. Congestionamento, reenvio, FEC,
ritmo de envio, relógios e o laboratório do Nexus: `udp-tela-em-tempo-real` (na conta do Nilton). Quantos servidores e
salas: `arquitetura-de-software`. GPU por dentro: `fundamentos-de-computacao`. Aqui ficam a mídia em si, os arquivos e
a comparação entre produtos.

**Legenda da origem:** **[norma]** RFC, W3C ou ITU · **[rascunho]** ainda não é norma · **[estudo]** artigo com
medição · **[produto]** dito pelo próprio fabricante · **[terceiro]** análise de quem não é o fabricante · **[conta]**
calculado aqui · **[nosso]** código ou medição do Call · **[prática]** costume da área, sem uma fonte única: valide no
seu caso.

## As doze ideias que resolvem quase tudo

1. **O prazo escolhe tudo.** Conversa e controle vivem de décimos de segundo; assistir ao vivo aceita segundos;
   arquivo só precisa chegar inteiro. Defina o prazo antes do codec e do protocolo.
2. **Ao vivo, tarde é igual a perdido. Em arquivo, faltar um byte é igual a perder tudo.** Por isso um usa UDP e
   disfarça a falha, e o outro usa garantia, retomada e hash.
3. **Sem comprimir não cabe.** 1080p a 60 quadros são ~1,5 Gbps; 4K a 60, ~6 Gbps. [conta]
4. **O atraso se soma; a qualidade é a do pior trecho.** Meça cada etapa antes de otimizar uma.
5. **Fila é atraso escondido.** Toda fila tem limite e regra do que jogar fora. Em vídeo, sai o quadro velho; em voz,
   encurta-se a fila sem cortar palavra.
6. **O codificador obedece à rede, e não o contrário.** Parsec, Discord e WebRTC ligam os dois. Taxa fixa em rede
   variável acaba em fila ou em travamento.
7. **Quadro-chave é caro:** de 6 a 10 vezes um quadro comum. [produto: Discord, Meta] Só sob pedido, e com tamanho
   limitado.
8. **Texto não é filme.** Tela com letra pede nitidez, menos quadros e, se der, cor inteira (4:4:4) e ferramentas de
   conteúdo de tela. Jogo pede quadros.
9. **Cada um tem a sua rede.** O servidor repassa o que cabe em cada pessoa. Ninguém piora por causa do mais lento.
10. **A voz vem primeiro.** Pesa pouco, e a falha dela incomoda mais que a da imagem.
11. **O codec que vale é o que os dois lados têm em hardware.** O melhor no papel, rodando na CPU, perde.
12. **Meça o que a pessoa sente:** congelamentos, som inventado, atraso de ponta a ponta. Taxa e média enganam.

## Números de bolso

| O quê | Valor | Origem |
|---|---|---|
| Voz boa em Opus, mono | 24 kbps já dá banda cheia; 32 a 64 kbps com folga | [prática: Xiph] |
| Música em Opus, estéreo | 96 a 128 kbps, "praticamente transparente" em 128 | [prática: Xiph] |
| Quadro de voz usual | 20 ms | [prática: Xiph] |
| Som e imagem fora de sincronia: percebe-se | som 45 ms adiantado, ou 125 ms atrasado | [norma: ITU-R BT.1359] |
| O mesmo: incomoda | som 90 ms adiantado, ou 185 ms atrasado | [norma: ITU-R BT.1359] |
| Congelamento, na definição do W3C | intervalo ≥ o maior entre 3 quadros médios e 1 quadro + 150 ms | [norma: webrtc-stats] |
| Rede pedida pelo GeForce NOW | 25 Mbps em 1080p60; 45 em 4K120; menos de 80 ms | [produto] |
| Conexão direta conseguida | TeamViewer ~70%; Parsec diz 95% a 97% | [produto] |
| Atraso de cada protocolo | WebRTC < 0,5 s; SRT ~0,1 a 1 s; HLS rápido 2 a 5 s; HLS comum 10 a 30 s | [prática] |
| 1 GB para enviar | 800 s a 10 Mbps; 80 s a 100 Mbps | [conta] |

## Como responder

- Comece pela recomendação, numa frase. Depois o mecanismo, o número com a origem e **quem já faz assim**.
- Diga o custo: atraso, banda, CPU, licença e trabalho.
- Diga o que mudaria a recomendação, e o teste que confirma.
- Compare produtos só no que está publicado. Sobre produto fechado, escreva "não divulgado" em vez de supor.
- Sobre o Call, confira no código: o [13](referencias/13-no-call.md) é um retrato com data.
