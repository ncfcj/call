# Investigação: como o áudio está hoje e quanto custam o RNNoise e o DeepFilterNet

Status: ready-for-human
Prioridade: média (12)
Depende de: nada

## O que fazer

- Confirmar como o processamento do WebRTC (APM) está configurado hoje no desktop.
- Medir os candidatos grátis dos Comments da spec (B, RNNoise, e C, DeepFilterNet) com
  gravações fixas, fora da chamada: CPU, atraso e qualidade.
- Com o resultado, escolher o que vira o "Avançado" (issue 2).

Pedido do dono do produto (06/12): seguir só com a alternativa grátis. O Krisp (D e E) fica fora.

## Como conferir

- `scripts/medir-ruido.ps1`: gera as amostras com as vozes do Windows na primeira vez, roda
  `tools/medir-ruido` e imprime a tabela. As saídas ficam em `tools/medir-ruido/amostras/saida`,
  para ouvir.
- `tools/medir-ruido` fica fora do workspace, para as dependências não entrarem no app nem no CI.

## Comments

### 06/12/2026 — resultado

**Áudio de hoje.** O desktop não mexe nas opções de áudio (`desktop/src/voice.rs`, `connect`):
valem os padrões do `livekit` 0.12.1, com cancelamento de eco, supressão de ruído clássica e
ganho automático ligados (`AudioProcessingOptions::default`), no APM do próprio WebRTC. No
desktop o processamento por hardware é ignorado, e o AEC do Windows está escondido pelo patch
`aec-do-windows`. Ou seja, o "Padrão" da spec já é o que roda hoje. O SDK troca a supressão com
o app aberto (`PlatformAudio::set_noise_suppression`), e isso dá o "Desligado".

Ficou para a issue 2: confirmar que o gancho de pós-captura (`SetCapturePostProcessing`) funciona
com o áudio da plataforma. Isso só dá para ver com o patch montado.

**Medição.** Fala sintética (Maria, pt-BR) de 28,8 s, cada ruído misturado a 5 dB, quadros de
10 ms um por vez, como na thread de áudio. Intel de 12ª geração (família 6, modelo 151), 24
threads. "Ruído nas pausas" é quanto o ruído baixou onde não há voz. SI-SDR é quanto da saída é
a voz limpa (maior é melhor; a entrada tem 5 dB).

| Cenário | Filtro | CPU (1 núcleo) | Pior quadro | Atraso | SI-SDR | Ruído nas pausas |
| --- | --- | --- | --- | --- | --- | --- |
| voz limpa | RNNoise | 0,50% | 0,86 ms | 10 ms | 12,1 dB | – |
| voz limpa | DeepFilterNet | 4,20% | 1,63 ms | 30 ms | 11,9 dB | – |
| ventilador | RNNoise | 0,38% | 0,27 ms | 10 ms | 8,3 dB | -28,7 dB |
| ventilador | DeepFilterNet | 4,35% | 2,01 ms | 30 ms | 12,4 dB | -27,9 dB |
| teclado | RNNoise | 0,34% | 0,20 ms | 10 ms | 12,1 dB | -32,8 dB |
| teclado | DeepFilterNet | 3,74% | 1,49 ms | 30 ms | 14,9 dB | -41,2 dB |
| batidas | RNNoise | 0,44% | 1,00 ms | 10 ms | 5,3 dB | -2,7 dB |
| batidas | DeepFilterNet | 3,56% | 1,61 ms | 30 ms | 5,8 dB | -20,8 dB |
| vozes de fundo | RNNoise | 0,40% | 0,70 ms | 10 ms | 4,1 dB | -0,2 dB |
| vozes de fundo | DeepFilterNet | 3,93% | 1,33 ms | 30 ms | 1,0 dB | -2,3 dB |

- **CPU:** o RNNoise custa ~0,4% de um núcleo; o DeepFilterNet, ~4%, dez vezes mais. Na unidade
  do `scripts/medir.ps1` (todos os núcleos desta máquina), fica ~0,02% e ~0,17%. Os dois passam
  folgados dos 10 ms de um quadro: o pior foi 2 ms.
- **Atraso:** 10 ms no RNNoise e 30 ms no DeepFilterNet. Os 30 ms passam dos 20 ms que a spec
  marca como perceptíveis.
- **Ventilador e teclado:** os dois tiram quase todo o ruído das pausas, de 28 a 41 dB. O
  DeepFilterNet preserva mais a voz (SI-SDR maior).
- **Batidas graves (porta, mesa):** o RNNoise praticamente não age (-2,7 dB); o DeepFilterNet
  tira bem nas pausas (-20,8 dB), mas não durante a fala.
- **Vozes de fundo:** nenhum dos dois tira, como esperado. O DeepFilterNet ainda piora um pouco
  a mistura.
- **Voz limpa:** os dois mexem na voz sem ruído (SI-SDR de 12 dB); falta ouvir para saber se é
  audível.

**Limites da medição.** A fala é sintética e os ruídos de ventilador, teclado e batidas são
gerados pela ferramenta. Gravações reais podem dar outros números, principalmente no teclado. A
ferramenta aceita a sua voz (`amostras/voz.wav`) e qualquer `ruido-*.wav` gravado. A CPU é desta
máquina; um notebook fraco deve gastar de 3 a 4 vezes mais.

**Decisão (06/12):** o RNNoise vira o "Avançado". O DeepFilterNet fica de fora pelo atraso de 30 ms e pelo peso no instalador.
