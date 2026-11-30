# Microfone e fone salvos não funcionam ao entrar na chamada

Status: ready-for-agent

## O problema

De vez em quando, ao entrar num canal de voz, o microfone e o fone não funcionam: ninguém ouve
você e você não ouve ninguém. Nas Configurações, o microfone e a saída salvos aparecem
selecionados, e são os certos. O que corrige: escolher outro microfone e outra saída e depois
voltar aos certos.

## O que fazer

- Ao entrar na voz, o app abre o microfone e a saída salvos de verdade, toda vez, sem precisar
  trocar e destrocar.
- Se o dispositivo salvo não puder ser aberto, registrar no log (`%APPDATA%\Call\log.txt`) em
  vez de falhar calado.

## Como conferir

Entrar e sair da voz várias vezes seguidas, com um microfone e uma saída que não são o padrão
do Windows: em todas, os outros ouvem você e você ouve os outros, sem mexer nas Configurações.

## Comments

- Primeira tentativa: reaplicar os dispositivos salvos quando o envio conecta. O teste de 30/11
  mostrou a causa de verdade no log, e a reaplicação saiu:
  `Playout must be started before recording when using the built-in AEC`, seguido de
  `o microfone ... não abriu (start_recording failed)`.
- Causa: o AEC do Windows (o DMO do `audio_device_core_win`). O WebRTC tenta ligá-lo
  (`EnableBuiltInAEC`) porque a faixa do microfone pede cancelamento de eco. Se isso cai antes da
  captura começar, ele liga; se cai depois, falha e fica desligado (os
  `Attempt to set Windows AEC with recording already initialized` do log). Ligado, ele exige que
  a saída comece antes do microfone, e a ordem na entrada da chamada varia. Daí o "às vezes".
  Trocar e destrocar nas Configurações reinicia os dois numa ordem que funciona.
- Correção: um patch no `AdmProxy` do `webrtc-sys` (`vendor/aec-do-windows.patch`) diz que o
  Windows não tem AEC próprio. Fica sempre o AEC do WebRTC, o mesmo de quando o do Windows falhava
  ao ligar, que é o caso comum hoje.
- `voice::select_devices` agora grava no log cada troca (o nome, ou o erro), em vez de ignorar o
  resultado.
- Com "Padrão do sistema" salvo o caminho é o mesmo, então a correção vale também ali.
- Teste: `scripts\teste-desktop-dispositivo.ps1`.
