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

- Lido no SDK 0.12.1 (`PlatformAudio::switch_recording_device` e `switch_playout_device`): a
  troca só para e reinicia o dispositivo quando ele já está inicializado. O app escolhia os
  salvos logo depois de criar o `PlatformAudio`, antes de entrar na sala, quando a captura ainda
  não começou; ali o SDK só anota o índice, e o WebRTC abre depois. Trocar e destrocar nas
  Configurações faz a troca com o áudio rodando, que para e reinicia os dois: por isso corrige.
- A causa exata de "às vezes" não está provada (pode ser o WASAPI recusando o dispositivo naquele
  instante). O app ignorava o resultado da troca (`let _ =`), então nem o log mostrava.
- Correção: `voice::select_devices` grava no log cada troca (o nome do dispositivo, ou o erro), e
  o app reaplica o microfone e a saída salvos quando o envio do áudio conecta
  (`Event::Uplink(true)` em `desktop/src/chat.rs`), com o áudio já rodando. É o mesmo que trocar
  e destrocar, feito sozinho a cada entrada.
- Fica de fora: com "Padrão do sistema" salvo não há troca nenhuma, nem reaplicação.
- Teste: `scripts\teste-desktop-dispositivo.ps1`. Se o problema voltar, o log mostra o erro.
