# Android: falar com o hardware

Antes, leia [comum/01-hardware.md](../comum/01-hardware.md). A regra de ouro: **pergunte a capacidade, tenha plano B, trate a perda**.

## Mapa

| Recurso | API | Permissão | Pegadinha |
|---|---|---|---|
| Foto simples | app de câmera do sistema (`ACTION_IMAGE_CAPTURE`) | nenhuma | se o manifesto declara `CAMERA`, ela passa a ser exigida |
| Câmera no app | **CameraX** (1.7) [doc: A18] | `CAMERA` | girar o aparelho muda a rotação do quadro, não só da tela |
| Câmera fina (manual, RAW) | Camera2 | `CAMERA` | nível de suporte muda por aparelho |
| Escolher foto | seletor de fotos | nenhuma | não peça acesso à galeria |
| Som em tempo real | **AAudio** ou Oboe (NDK) | `RECORD_AUDIO` | abaixo |
| Tocar mídia | Media3 / ExoPlayer | nenhuma | precisa de `MediaSession` para fone e tela bloqueada |
| Codificar e decodificar | `MediaCodec`, ou `AMediaCodec` no NDK | nenhuma | abaixo |
| Capturar a tela | `MediaProjection` | consentimento por sessão | abaixo |
| Bluetooth LE | `BluetoothLeScanner`, `BluetoothGatt` | `BLUETOOTH_SCAN`, `_CONNECT` | abaixo |
| Acessório pareado | `CompanionDeviceManager` | diálogo do sistema | acorda o app quando o aparelho aparece |
| Localização | `FusedLocationProvider` (Google) ou `LocationManager` | aproximada ou precisa | no fundo, só alguns pontos por hora [doc: A43] |
| Movimento | `SensorManager` | nenhuma até 200 Hz | abaixo |
| NFC, USB, UWB | `NfcAdapter`, `UsbManager`, `core.uwb` | próprias | declare `uses-feature required="false"` |
| Biometria | `BiometricPrompt` | nenhuma | use com chave do Keystore (07) |
| GPU | Vulkan, OpenGL ES, AGSL no Compose | nenhuma | desenhe em `SurfaceView` se for contínuo |
| Widget na tela inicial | Glance (Compose) | nenhuma | desenhado por outro processo, atualização espaçada |
| Vibração | `HapticFeedback` no Compose, `VibrationEffect` | `VIBRATE` | prefira os efeitos prontos do sistema |

## Áudio em tempo real

Para jogo, instrumento e chamada, em C++ ou Rust: [doc: A16, A17]

1. Modo de desempenho `LOW_LATENCY`; compartilhamento `EXCLUSIVE` (pode ser negado, e tudo bem).
2. **Callback**, nunca escrita bloqueante. Dentro dele: sem alocar, travar, dormir, fazer disco, rede ou log.
3. Não peça taxa de amostragem: use a do aparelho, quase sempre 48 kHz.
4. Buffer de **dois blocos** (*bursts*). Falhou (`getXRunCount` subiu)? Aumente um bloco.
5. **O fluxo se desconecta** ao tirar o fone ou trocar a saída. No callback de erro, passe para outra thread, feche e abra de novo; o novo pode ter outro tamanho de bloco.
   Fechar dentro do próprio callback trava.

Para **voz**, declare: uso `VOICE_COMMUNICATION` e entrada `VOICE_COMMUNICATION`. É o que liga o cancelamento de eco e o volume de chamada. O tratamento do fabricante varia
muito, então compare com um cancelador próprio, **um de cada vez**, em aparelho real. [prática] Numa chamada pelo Core-Telecom, quem troca a saída é ele (04).

## Codec de vídeo

- **Pergunte antes**: `MediaCodecList` e `VideoCapabilities.areSizeAndFrameRateSupported()`; para saber o que se sustenta, `getSupportedPerformancePoints()`.
- **Desenhe na superfície**: dê um `Surface` ao decodificador e mostre num `SurfaceView`. Copiar para `ByteBuffer` e desenhar no Compose estoura o prazo em 1080p60.
- **Ao vivo**: ligue `KEY_LOW_LATENCY` quando `FEATURE_LowLatency` existir (Android 11 ou mais novo). O decodificador passa a devolver cada quadro assim que pode, sem economizar
  energia. [doc: A19] Mande a prioridade 0 (tempo real) e a taxa em `KEY_OPERATING_RATE`.
- **Codificar ao vivo**: sem quadros B, taxa em CBR, pedido de quadro-chave por `PARAMETER_KEY_REQUEST_SYNC_FRAME`.
- Modo assíncrono (callback). `release()` em todo caminho: codec é recurso **contado** no aparelho inteiro, e vazar um faz o próximo falhar.
- Tamanho mudou no meio? `FEATURE_AdaptivePlayback` evita recriar.

## Capturar a tela

Regras do Android 14 em diante [doc: A22]:

- Consentimento **a cada sessão**; o token serve para um `createVirtualDisplay()`. Repetir lança `SecurityException`.
- A pessoa pode escolher **um app só**, e o tamanho muda: trate `onCapturedContentResize`.
- Registre o `Callback` antes, ou lança `IllegalStateException`. Solte tudo no `onStop`.
- Serviço do tipo `mediaProjection`, iniciado depois do consentimento.
- Desde o 15 QPR1, **bloquear a tela encerra** a captura, e há um botão no topo que também encerra.
- O som é só o dos apps que permitem (`AudioPlaybackCapture`, Android 10 ou mais novo).

## Sensores

- Escolha a taxa **mais lenta** que resolve: normal 200 ms, tela 60 ms, jogo 20 ms. [doc: A20] Acima de 200 Hz precisa de permissão.
- No fundo, sensor contínuo não entrega nada desde o Android 9: use serviço em primeiro plano, ou os que contam sozinhos (passos).
- Solte no `onPause`. O sistema **não** desliga por você quando a tela apaga.
- Prefira os sensores já combinados (vetor de rotação, gravidade) a combinar o giroscópio na mão.

## Bluetooth LE

- Descobrir é caro: filtre por serviço, por poucos segundos. No fundo, use `startScan` com `PendingIntent` ou o `CompanionDeviceManager`; varredura periódica é
  desaconselhada. [doc: A21]
- O GATT faz **uma operação por vez**: monte fila e espere cada resposta. Quase todo "Bluetooth instável" é isto. [prática]
- Peça MTU maior logo após conectar; o padrão leva 20 bytes úteis.
- Conexão longa no fundo: `CompanionDeviceService`, ou serviço `connectedDevice`.

## Código nativo (NDK, JNI)

- Atravessar a ponte tem custo: menos chamadas, com mais dados em cada uma. [doc: A23]
- Thread criada no Rust ou no C++ precisa se anexar à máquina virtual antes de chamar Java, e se soltar antes de morrer.
- Referência local vale só durante a chamada; para guardar, referência global, e apague depois.
- Exceção pendente: verifique antes da próxima chamada. Pânico do Rust não pode cruzar a fronteira.
- **Páginas de 16 KB**: a Play exige o suporte para apps com alvo 35 ou mais, e a partir de **01/02/2027** barra a atualização sem ele. NDK 28 ou mais novo já alinha. Inclui os `.so` de
  bibliotecas de terceiros. São duas conferências: o pacote, com
  `zipalign -c -P 16 -v 4 app.apk`, e cada `.so`, com `llvm-objdump -p lib.so | grep LOAD`, que deve mostrar `align 2**14`. [doc: A24]
