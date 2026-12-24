# iOS: falar com o hardware

Antes, leia [comum/01-hardware.md](../comum/01-hardware.md).

## Mapa

| Recurso | API | Texto no `Info.plist` | Pegadinha |
|---|---|---|---|
| Câmera | `AVCaptureSession` | `NSCameraUsageDescription` | **sem o texto o app é encerrado** ao pedir |
| Escolher foto | `PhotosPicker` | nenhum | roda fora do app: dispensa acesso à galeria |
| Microfone, som | `AVAudioSession` com Voice-Processing I/O ou `AVAudioEngine` | `NSMicrophoneUsageDescription` | abaixo |
| Codificar e decodificar | VideoToolbox; `AVSampleBufferDisplayLayer` para mostrar | nenhum | abaixo |
| Capturar a tela | ScreenCaptureKit (27), ReplayKit (até 26) | conforme o caso | abaixo |
| Bluetooth LE | CoreBluetooth | `NSBluetoothAlwaysUsageDescription` | abaixo |
| Acessório, com escolha guiada | AccessorySetupKit | declaração dos serviços | sem permissão ampla de Bluetooth |
| Localização | Core Location (`CLLocationUpdate`) | *WhenInUse* e, se preciso, *Always* | a pessoa pode dar só a aproximada |
| Movimento | Core Motion | `NSMotionUsageDescription` para atividade | um gerente só por app |
| NFC, UWB | Core NFC, Nearby Interaction | próprios, com *entitlement* | leitura de NFC mostra janela do sistema |
| Biometria | LocalAuthentication | `NSFaceIDUsageDescription` | amarre a uma chave (07), não só ao "sim" |
| GPU | Metal | nenhum | no fundo, GPU é negada fora dos modos previstos |
| IA no aparelho | Core ML, Foundation Models | nenhum | verifique a disponibilidade |
| Vibração | `sensoryFeedback`, Core Haptics | nenhum | |
| Rede local | qualquer socket | `NSLocalNetworkUsageDescription` | 04 |

O texto explica **para que a pessoa ganha**, não o que o app quer. Texto vago é recusado na revisão.

## Áudio: a sessão manda em tudo

`AVAudioSession` é o acordo do app com o sistema: categoria (o que faço), modo (como), opções.

**Voz** [doc: I10]:

```
categoria .playAndRecord   modo .voiceChat   (ou .videoChat: prefere o alto-falante)
opções: .allowBluetoothHFP (microfone do fone), .allowBluetoothA2DP (só saída, com qualidade)
entrada e saída: Voice-Processing I/O
```

- O cancelamento de eco e o ganho vêm da **unidade Voice-Processing I/O**. Só o modo `voiceChat`, sem ela, **não** cancela eco. [doc: I10]
- O bloco preferido (`setPreferredIOBufferDuration`) é um **pedido**; leia o que veio. 5 ou 10 ms são comuns.
- No callback de áudio: sem alocar, travar, Objective-C, Swift que conte referências, ou log. É o lugar ideal para C ou Rust com fila sem trava.

Eventos a tratar, todos comuns:

| Evento | Faça |
|---|---|
| Interrupção (ligação, Siri, alarme) | pare; ao terminar, reative. No iOS 27 há avisos novos (ficou ativa, ficou inativa, vale retomar) e o antigo está desaconselhado [doc: I9] |
| Troca de rota (tirou o fone) | releia a taxa e reconstrua o grafo; pause mídia |
| Serviço de mídia reiniciado | **tudo** o que era de áudio morreu: recrie |

Com CallKit ou LiveCommunicationKit, quem ativa a sessão é o **sistema**: comece o áudio no aviso de ativação, nunca antes (04).

## Vídeo

- **Codificar ao vivo**: `VTCompressionSession` com controle de taxa de baixa latência. Em 720p30, até **100 ms a menos**; sem reordenar quadros, sempre em hardware, H.264. Traz camadas
  temporais, quadro de referência longa e teto de quantização. [doc: I15]
- Fora desse modo: `RealTime` ligado, `AllowFrameReordering` desligado, quadro-chave sob pedido.
- **Mostrar**: `AVSampleBufferDisplayLayer`, sem relógio, com "mostrar já". Ou `VTDecompressionSession` com Metal, quando precisa mexer no quadro.
- Quadro em `CVPixelBuffer` no formato biplanar 4:2:0 e com `IOSurface`: vai do decodificador à GPU **sem copiar**. Converter para RGB na CPU é o erro caro.
- A sessão de codec **é invalidada** ao ir para o fundo. Trate `kVTInvalidSessionErr`: recrie e peça quadro-chave.
- Capacidades: `VTIsHardwareDecodeSupported`. AV1 em hardware, só nos chips mais novos.

## Câmera

- Uma fila serial própria: `startRunning()` **bloqueia**, nunca na principal.
- Escolha o `activeFormat` (tamanho e taxa), não um preset, quando precisar de 60 quadros.
- Trate a interrupção: outro app, tela dividida e **calor** param a câmera. Fechar não é erro.
- `alwaysDiscardsLateVideoFrames` ligado ao vivo. Reter o quadro esgota a fila e a câmera para calada.

## Compartilhar a tela

| iOS | Caminho |
|---|---|
| 27 ou mais novo | **ScreenCaptureKit**, com o seletor do sistema e modo de fundo `screen-capture` [doc: I11]. A Apple confirmou que substitui a extensão [doc: I12] |
| até 26 | extensão ReplayKit: processo à parte com teto de **50 MB** [terceiro: I42]. Codifique **dentro dela** e mande só o resultado |

Ainda aberto: há relato no fórum de que o som da chamada de **outros** apps chega em silêncio, sem resposta da Apple. [doc: I13] Teste antes de prometer som.
Conteúdo protegido sempre sai preto.

## Bluetooth LE

- No fundo, a busca é mais lenta, junta repetidos e exige filtrar por serviço. Cada despertar dá **~10 s**. [doc: I14]
- **Restauração de estado**: o sistema guarda as conexões e reabre o app. Sem ela, morreu o app, acabou.
- `connect()` não expira: é como se pede "conecte quando aparecer".
- O identificador do aparelho é **deste iPhone**: não sirva de chave no servidor.
- Escreva sem resposta só quando `canSendWriteWithoutResponse`.

## Código nativo e Rust

- Rust vira biblioteca estática por arquitetura, reunida num **XCFramework**, com a ponte do UniFFI em Swift, distribuída como Swift Package.
- Alvos: `aarch64-apple-ios` (aparelho) e `aarch64-apple-ios-sim` (simulador). Ambos no nível 2: compilam, sem garantia de testes. [doc: C5]
- Página de **16 KB** desde sempre em aparelho de 64 bits. [doc: I21]
- Os objetos gerados pelo UniFFI pedem cuidado com a concorrência do Swift 6: o assíncrono ainda tem ressalva de `Sendable`. [doc: C6] Isole atrás de um `actor`.
- Pânico no Rust precisa virar erro na ponte. Callback do Rust chega em **thread qualquer**: volte à principal antes da tela.
