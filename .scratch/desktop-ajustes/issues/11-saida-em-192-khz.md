# Sem som na chamada com a saída do Windows em 192 kHz

Status: ready-for-human

## O problema

Uma pessoa entrava na chamada e era ouvida, mas não ouvia ninguém. O log tinha
`IAudioClient::Initialize() failed` (0x88890008, formato não suportado) e `Unable to set playout
device`. A saída dela estava em "24 bits, 192000 Hz" no Windows; com 48000 Hz, funcionou.

O módulo de áudio antigo do WebRTC para Windows (`AudioDeviceWindowsCore`), que vem compilado no
libwebrtc do LiveKit, tenta uma lista fixa de taxas no modo compartilhado e não abre a saída
numa taxa fora dela. O erro só ia para o log.

## O que fazer

- Patch `vendor/saida-de-audio-do-windows.patch`: no Windows, o `AdmProxy` cria o módulo novo do
  WebRTC (`CreateWindowsCoreAudioAudioDeviceModule`), que abre o dispositivo no formato do
  próprio Windows e se recupera sozinho quando o dispositivo some ou muda de formato.
  - O libwebrtc pronto traz só os cabeçalhos dele: o código (7 arquivos, BSD) vem do
    `webrtc-sdk/webrtc` no commit da nossa biblioteca (`a545de4`) e compila no `webrtc-sys`.
  - O COM fica ligado (MTA) na thread worker, que o módulo novo usa.
  - O módulo novo lista primeiro "Default - " e "Communication - ", com o id do dispositivo de
    verdade; o proxy esconde os dois, para a lista e as escolhas salvas ficarem como antes.
  - Se o módulo novo não abrir, fica o antigo.

## Como conferir

- `scripts/teste-desktop-saida.ps1`: com a saída em 192 kHz, ouvir a chamada; e, de volta a 48
  kHz, o que já funcionava (escolha de dispositivo, eco, mudo e limiar).

## Comments

### 06/12/2026

- Conferido fora do app: a lista de dispositivos sai sem as duas entradas extras, com os mesmos
  ids, e a troca de saída funciona. O log não tem o aviso de reserva, então o módulo novo abriu.
- Achado de passagem: o APM do WebRTC processa a 32 kHz (`maximum_internal_processing_rate`).
  Isso afeta o cancelamento de ruído (PR do ruído 02), não esta issue.
