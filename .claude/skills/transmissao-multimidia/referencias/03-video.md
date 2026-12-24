# 03. Vídeo

Conteúdo: como se comprime · tipos de quadro · cor · codecs · quanto de taxa · controle de taxa · codificador da placa
· câmera, jogo e texto · captura · quem assiste.

## Como se comprime

1. **Divide** a imagem em blocos.
2. **Prevê** cada bloco: pelos vizinhos (*intra*) ou por um quadro anterior, com movimento (*inter*).
3. Guarda só a **diferença**, transforma em frequências e **arredonda** (quantização, o QP). É aqui que se perde qualidade.
4. **Compacta** o que sobrou, sem perda.

O QP é o botão de tudo: QP alto, poucos bits e blocos à vista. O controle de taxa só escolhe o QP de cada bloco.

## Tipos de quadro

| Quadro | Depende de | Tamanho | Em tempo real |
|---|---|---|---|
| **Chave** (IDR) | nada | 6 a 10 vezes o P [produto: Discord, Meta] | só sob pedido |
| **P** | anteriores | base | quase todos |
| **B** | anteriores **e futuros** | menor | não: obriga a esperar o futuro |

- **GOP** é a distância entre chaves. Ao vivo por HLS usa-se 1 a 2 s, porque todo segmento começa com chave. Em
  chamada, infinito: a chave sai quando alguém entra ou perde quadro.
- **Alternativas à chave cheia:** renovar a imagem aos poucos (*intra refresh*), voltar a um quadro antigo que o outro
  confirmou (*referência longa*, LTR) ou invalidar a referência perdida. A Meta usa LTR com confirmação e só recorre à
  chave se não houver uma. [produto]
- **Mudar a resolução** em H.264 e HEVC custa uma chave. O AV1 muda sem ela, reescalando a referência. [produto: Meta]
- **Mexer na configuração do codificador pode gerar chave sem você pedir.** Aconteceu no Discord com placas AMD: cada
  mudança de fps reiniciava o ciclo, e saíam chaves até uma vez por segundo, em vez de uma a cada 60 s. Corrigido isso
  e o teto por quadro, as sessões abaixo de 50 fps caíram de 39% para 18%. [produto]

## Cor

- A tela é RGB. O codec trabalha em **luz e cor separadas** (YUV), porque o olho vê melhor a luz.
- **4:2:0** guarda um quarto da cor. Ótimo para câmera e jogo. Em **texto colorido e linha fina**, borra e cria franja.
- **4:4:4** guarda tudo. Custa mais banda, e o apoio em hardware varia. Na NVIDIA, a placa codifica 4:4:4 em H.264 e
  HEVC; em AV1, a tabela oficial só lista 4:2:0. [produto] Parsec e RDP oferecem 4:4:4 como opção.
- **Matriz e faixa** (BT.601 ou BT.709; 16 a 235 ou 0 a 255): os dois lados precisam usar a mesma. Erro aqui aparece
  como preto cinza, imagem lavada ou cor levemente trocada.
- **HDR e 10 bits:** só faz sentido com tela, codec e decodificador prontos. Tela HDR capturada como SDR sem conversão
  sai estourada. [prática]

## Codecs

| Codec | Compressão | Hardware | Licença | Situação em 12/2026 |
|---|---|---|---|---|
| **H.264** | referência | todo aparelho | patentes, com faixa gratuita | o denominador comum |
| **HEVC** | 25% a 50% menos que H.264 [produto: Microsoft] | quase toda placa desde ~2016 | patentes, várias fontes de cobrança | no WebRTC, rascunho em última chamada [rascunho] |
| VP8 | parecida com H.264 | pouco codificador | livre | legado do WebRTC |
| VP9 | entre H.264 e AV1 | decodificação comum | livre | tem camadas espaciais |
| **AV1** | "30% a 50%" melhor que VP9, VP8 e H.264, diz o Jitsi; 20% ou mais em celular, mede a Meta | codifica: RTX 40, RX 7000, Intel Arc ou mais novas | livre, com contestação | o padrão novo para chamada e tela |
| AV2 | ~30% sobre AV1 [produto: AOMedia] | nenhum ainda | livre | norma publicada em 2026; esperar hardware |
| PyroWave | nenhuma entre quadros | qualquer GPU, por *shader* | aberto | só rede local: Steam mediu 5 a 10 vezes mais banda |

- **AV1 na tela** é onde ele mais ganha: tem paleta e cópia dentro do quadro, feitas para texto e janela, no perfil
  principal. O Teams diz ter cortado 63% da banda contra H.264 [produto], e o Jitsi o chama de melhor codec de tela em
  todas as plataformas. [produto] **Esse ganho é de codificador em software.** A nota técnica do NVENC não cita paleta
  nem cópia no quadro: meça a placa antes de contar com ele.
- **O codec da sala é o que todos decodificam.** O Discord renegocia a cada entrada e saída. [produto] O Jitsi cai
  para o próximo da lista quando entra alguém sem AV1. [produto]
- **Enviar e receber podem ter codecs diferentes:** na Meta, o aparelho médio envia H.264 e recebe AV1. [produto]

## Quanto de taxa

Compare por **bits por pixel**: `taxa ÷ (largura × altura × quadros)`.

| Referência | Taxa | Bits por pixel |
|---|---|---|
| Call, teto da tela [nosso] | 10 Mbps em 1080p60; 25 em 4K60 | 0,08 e 0,05 |
| Parsec, padrão do host [produto] | 10 Mbps | 0,08 em 1080p60 |
| Discord, teste em placas AMD [produto] | 8 Mbps | 0,064, se em 1080p60 |
| GeForce NOW, **rede pedida** [produto] | 25 Mbps em 1080p60; 45 em 4K120 | 0,20 e 0,045, com folga incluída |

[conta sobre os números de cada um]

- **Resolução maior precisa de menos bits por pixel:** os vizinhos se parecem mais. Regra linear dá de menos em 1080p
  e de mais em 4K.
- Jogo com folhagem, chuva e câmera rápida pede várias vezes mais que uma área de trabalho parada.
- Ajuste por medição de VMAF com o **seu** conteúdo ([10](10-qualidade-e-medicao.md)), e não por tabela.

## Controle de taxa

| Modo | Para |
|---|---|
| CQP, CRF | arquivo: qualidade fixa, taxa livre |
| VBR | arquivo e vídeo gravado |
| **CBR com VBV pequeno** | tempo real |

- **VBV** é o quanto um quadro pode passar da média. Pequeno (um quadro) segura o atraso e empobrece cenas difíceis;
  grande melhora a imagem e cria rajada.
- **O extremo também é ruim:** com o teto rígido de 1/60 da taxa por quadro, o Discord tinha chaves feias e taxa
  abaixo do alvo. Melhorou ao medir a média num período maior. [produto] A Meta mira menos de 200 ms de atraso no VBV.
  [produto]
- **Quadros por segundo reais importam:** configurado a 60 e recebendo 30, o codificador gasta metade da taxa.
- **Meça a obediência:** peça a taxa nova e conte quantos quadros ele leva para chegar nela.

## O codificador da placa

- Bloco dedicado: quase não tira desempenho do jogo. A cópia em volta dele tira.
- **Receita de baixa latência:** CBR, sem B, sem análise adiante, uma chave no começo, VBV curto, ajuste "baixa
  latência" ou "ultrabaixa latência". A NVIDIA indica o primeiro para banda larga e o segundo para banda apertada.
  [produto]
- **Medição independente** (4K60 a 25 Mbps, por WHIP e WHEP, incluindo captura e rede) [estudo: arXiv 2511.18688]:

  | | Quadros de atraso (16,7 ms cada) |
  |---|---|
  | NVIDIA | ~7; mas 37 em H.264 no preset de qualidade com latência normal, por causa da passada dupla |
  | AMD | 6 a 9, em qualquer ajuste |
  | Intel | 10 a 12; 5 a 8 em ultrabaixa latência |
  | Software | 41 a mais de 90; x264 em ultrabaixa, 7 |

  Baixa latência custou só ~0,27 dB em H.264, por perder os quadros B. **É quase de graça: use sempre.**
- **Tenha um plano B** em software e registre qual codificador ficou no ar. Driver, sessão esgotada e placa híbrida
  falham no computador dos outros.

## Câmera, jogo e texto

| Conteúdo | Se faltar banda | Dica do W3C |
|---|---|---|
| Câmera, jogo, vídeo | cai a resolução, mantém os quadros | `motion` |
| Apresentação, desenho | caem os quadros, mantém a nitidez | `detail` |
| Código, planilha, terminal | igual, e liga as ferramentas de texto do AV1 | `text` |

[norma: mst-content-hint]

- **Tela parada:** mande menos quadros e use a sobra para refinar a imagem até ficar nítida. O Azure separa texto,
  imagem e vídeo, cada um com o seu codec, e diz que vídeo na tela inteira é **pior** quando quase tudo é texto.
  [produto]
- Zoom, medido na prática: metade das amostras de tela tinha 5 quadros por segundo ou menos. [estudo] Para reunião,
  serve. Para jogo e controle, não.
- **Escala:** reduzir a tela antes de enviar borra letra. Se a letra importa, prefira resolução nativa com menos quadros.

## Captura

| Sistema | Interface | Observação |
|---|---|---|
| Windows | Windows Graphics Capture | tela ou janela, avisa quando muda |
| Windows | Desktop Duplication | tela; entrega áreas mudadas, áreas movidas e o cursor à parte, na GPU [produto] |
| macOS | ScreenCaptureKit | exige permissão |
| Linux | PipeWire pelo portal | a pessoa escolhe o que mostrar |
| Android | MediaProjection | aviso permanente e serviço em primeiro plano |

- Ganchos dentro do jogo (injeção de DLL) capturam tela cheia exclusiva e **assustam antitrapaça e antivírus**. O
  Discord usa, com troca automática de método quando um falha. [produto]
- Conteúdo protegido (DRM) sai preto, por projeto do sistema. Não há o que corrigir.
- **Cursor à parte:** mande forma e posição num canal próprio, e desenhe em quem assiste. É a maior melhora percebida
  em controle remoto, porque a mão não espera o vídeo. O VNC já fazia isso. [norma: RFC 6143]

## Quem assiste

- Decodifique em hardware, com a imagem ficando na placa até o desenho.
- Mostre **o quadro mais novo**; não enfileire quadro pronto.
- Decodificador comum pode segurar quadros para reordenar. Sem B, peça saída imediata.
- Quadro perdido: melhor congelar o último bom e pedir recuperação do que mostrar blocos quebrados.
- Teto de tamanho e nível: 1080p60 cabe no nível 4.2 do H.264; 4K60, no 5.2.

Fontes: [bibliografia.md](bibliografia.md), N5, N8, N14, N19, A4, A5, P2, P6, P7, P10, P12, P18, P20, P22, P25, P28,
P29, P31, P32, P42.
