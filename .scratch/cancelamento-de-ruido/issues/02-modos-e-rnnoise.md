# Os três modos de cancelamento de ruído, com o RNNoise no Avançado

Status: ready-for-human
Prioridade: média (12)
Depende de: 01 (a escolha do RNNoise)

## O que fazer

- **Patch `vendor/cancelamento-de-ruido.patch`** (depois dos outros quatro), em `webrtc-sys`:
  - o APM passa a ser montado com um `CustomProcessing` de pós-captura, que roda depois do
    cancelamento de eco e antes do Opus;
  - esse processamento chama o RNNoise (crate `nnnoiseless`) em cada quadro de 10 ms a 48 kHz,
    só com o Avançado ligado: sem alocar, sem log e sem esperar trava na thread de áudio;
  - o APM montado fica guardado para ligar e desligar a supressão clássica ao vivo. A função do
    SDK (`PlatformAudio::set_noise_suppression`) não serve: no desktop ela só mexe no
    processamento por hardware;
  - reexporta em `libwebrtc::native`: `set_capture_denoise`, `set_noise_suppression` e
    `capture_denoise_slow_frames`.
- **Desktop:** "Cancelamento de ruído" na aba Áudio, com Desligado, Padrão e Avançado.
  - Salvo em `noise=` no `config.txt`. Instalação nova vem com o **Avançado**: na medição da 01
    ele gastou ~0,4% de um núcleo, abaixo dos 2% da spec.
  - Vale na hora, com ou sem chamada. Ao entrar numa chamada, o modo é reaplicado depois de
    publicar o microfone, porque o WebRTC regrava a configuração do APM nesse momento.
  - Com o Avançado, a supressão clássica fica desligada; o eco e o ganho continuam.
  - **Volta automática:** com 20 quadros acima de 5 ms (metade do tempo de um quadro) em 10 s,
    o app volta para o Padrão, salva e avisa.

## Fora desta issue

- O "Testar microfone" com e sem o filtro (issue 3): o teste atual abre o microfone por fora
  do WebRTC.
- Um quadro que não seja de 480 amostras (o APM processando em outra taxa) passa sem filtro.

## Como conferir

- Unidade: `settings.rs` (o `noise=` e o padrão de uma instalação nova) e a regra da volta
  automática.
- `scripts/teste-desktop-ruido.ps1`: duas contas na chamada; a bia ouve a ana digitando nos
  três modos, trocando no meio da chamada sem reconectar.

## Comments

### 06/12/2026

- O APM deste libwebrtc processa a 32 kHz por padrão (`maximum_internal_processing_rate`), e
  aí os quadros têm 320 amostras e o RNNoise nunca rodava. O construtor do APM passa a pedir
  48 kHz. Conferido no log ao abrir o áudio: `maximum_internal_processing_rate: 48000` e
  `Capture post processor: 1`.
