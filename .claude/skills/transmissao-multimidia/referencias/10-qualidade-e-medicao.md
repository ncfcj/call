# 10. Qualidade e medição

Conteúdo: o que a pessoa sente · indicadores de campo · notas de voz · notas de vídeo · medir atraso · bancada ·
receitas de ffmpeg · como comparar · relatório.

## O que a pessoa sente

Em ordem de incômodo, numa chamada: não ouvir; ouvir cortado; atraso que atropela a fala; tela congelada; tela
borrada. [prática] Priorize o painel nessa ordem.

## Indicadores de campo

Nomes do W3C, úteis mesmo fora do navegador, porque a definição é pública. [norma: webrtc-stats]

| Indicador | Conta | Alerta, ponto de partida [prática] |
|---|---|---|
| **Som inventado** | `concealedSamples ÷ totalSamplesReceived` | > 1% nota-se; > 5% ruim |
| **Falhas de som** | `concealmentEvents` por minuto | uma falha longa e dez curtas pesam diferente |
| **Fila de chegada** | `jitterBufferDelay ÷ jitterBufferEmittedCount` | acima do alvo por mais de 10 s |
| **Congelamentos** | `freezeCount`, `totalFreezesDuration` | > 1 por minuto |
| **Regularidade** | variância dos intervalos entre quadros | |
| **Motivo da piora** | banda ou CPU | separa rede de máquina |
| **Sincronia** | diferença entre `estimatedPlayoutTimestamp` de som e imagem | fora de -45 a +125 ms |

**Congelamento** é um intervalo entre quadros maior ou igual ao maior valor entre 3 quadros médios e 1 quadro médio +
150 ms, com a média dos últimos 30. A 60 fps, ~167 ms. [norma, conta]

Cuidado: tela parada que não manda quadro **parece** congelada para essa conta. Marque a parada na origem.

Separe por placa, codec, sistema, rede e versão. O defeito mora num grupo, e a média o esconde.

## Notas de voz

| Método | O que é | Uso |
|---|---|---|
| **MOS** (P.800, P.808) | gente ouvindo, de 1 a 5 | a verdade; caro |
| **POLQA** (P.863) | compara com o original, até banda cheia | padrão atual; **pago** |
| **PESQ** (P.862) | o anterior, até 8 kHz | **retirado pela ITU em 05/01/2024**. Serve para comparar com medições antigas, não para afirmar qualidade |
| **ViSQOL** | aberto (Apache 2.0), do Google; modo de áudio em 48 kHz e de fala em 16 kHz | bom substituto livre do PESQ. Trechos de 5 a 10 s, e a média de vários [produto] |
| Sem referência (DNSMOS e outros) | rede neural ouve só a saída | ruído e campo |

- Notas de métodos diferentes **não se comparam**.
- PESQ e modos de banda larga não enxergam acima de 8 kHz: dois codecs podem empatar e soar diferentes.
- Alinhe no tempo e no volume antes de medir. Use várias vozes, homens e mulheres, em português também.
- Atraso não entra na nota. O modelo E (G.107) junta os dois para telefonia.

## Notas de vídeo

| Métrica | Enxerga | Não enxerga |
|---|---|---|
| **PSNR** | erro de pixel | gosto humano |
| **SSIM** | estrutura | movimento |
| **VMAF** | aproxima o olho em filme | texto, congelamento, interação |

**VMAF em 2026:** saiu a **v1**, em 20/06. Passou a olhar cor e faixas de degradê, usa o modo que não se deixa enganar
por realce (NEG) como padrão e é mais rápida. A escala é parecida, mas anote a versão: não misture notas de v0 e v1.
[produto: Netflix] A própria Netflix lista altas taxas de quadros como ponto a melhorar.

- **VMAF não foi feito para texto.** Para código e planilha, compare recortes em 100% e meça se dá para ler (OCR
  contra o texto original serve).
- 6 pontos de VMAF é a diferença que costuma ser notada. [prática]
- Olhe o **pior trecho** (percentil 5 e a média harmônica), e não só a média. O Discord achou o defeito das AMD
  olhando o VMAF **quadro a quadro**: um vale a cada 120. [produto]
- Mais nota com mais atraso não é melhora. Registre os dois juntos.

## Medir atraso

| Método | Mede | Precisão |
|---|---|---|
| **Relógio na tela, filmado** com os dois monitores | tudo, inclusive monitor | um quadro da câmera: use 240 fps |
| **Quadrado que pisca + sensor de luz** | tudo | < 1 ms |
| **Hora em cada quadro**, com relógio comum | por etapa, sem o monitor | o erro do relógio |
| **Clique até mudar a imagem** | a volta inteira do controle remoto | o que mais importa nele |
| Palma ou bipe com clarão | sincronia de som e imagem | alguns ms |

Meça **com a rede ocupada** também. Publique mediana, p95 e pior caso.

## Bancada

1. Material fixo: fala, música, jogo rápido, código rolando, tela parada.
2. Rede simulada: `tc netem` no Linux, `clumsy` no Windows. Matriz mínima na `udp-tela-em-tempo-real`.
3. Queda de banda **no meio**, e a volta. Meça quanto demora a recuperar.
4. Outro tráfego junto: um download, um envio de arquivo.
5. Uma hora sem parar: memória, fila, sincronia.
6. Cada placa disponível, e o caminho por software.

## Receitas

```bash
# O que há dentro: codec, perfil, cor, quadros
ffprobe -v error -show_streams -show_format arquivo.mp4

# Tipo e tamanho de cada quadro: acha chave grande ou fora de hora
ffprobe -v error -select_streams v -show_entries frame=pict_type,pkt_size,pts_time -of csv arquivo.mp4

# VMAF do recebido contra o original: mesmo tamanho, fps e começo
ffmpeg -i recebido.mp4 -i original.mp4 -lavfi libvmaf=log_path=vmaf.json:log_fmt=json -f null -

# Fonte de teste com relógio e bipe
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=60 -f lavfi -i sine=frequency=1000 -t 60 teste.mp4

# H.264 de baixa latência por software, para comparar com o seu
ffmpeg -i original.mp4 -c:v libx264 -preset veryfast -tune zerolatency -b:v 6M -maxrate 6M -bufsize 100k -g 9999 saida.mp4
```

`libvmaf` só existe se o ffmpeg foi compilado com ela. No primeiro lugar do comando vai o **distorcido**.

## Como comparar dois codecs ou ajustes

- Mesmo material, tamanho e quadros. Mesma taxa **real**, e não a pedida.
- Três ou quatro taxas e a curva inteira (*BD-rate*); um ponto só engana.
- Mesma restrição de atraso. Comparar x265 lento com NVENC rápido não diz nada sobre chamada.
- Some CPU, GPU, energia e atraso à tabela.

## Relatório

Versão, placa e driver, codec e ajustes, material, rede, duração, repetições, mediana, p95 e pior caso, e o que
**não** foi testado.

Fontes: [bibliografia.md](bibliografia.md), N17, N20, N21, P6, P43, P57.
