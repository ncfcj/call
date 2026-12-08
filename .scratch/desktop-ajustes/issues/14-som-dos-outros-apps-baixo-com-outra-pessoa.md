# O som dos outros apps ainda abaixa na chamada com outra pessoa

Status: ready-for-human

## O problema

Report da 0.22.2: sozinho no canal de voz, o som dos outros apps fica normal. Com outra pessoa na
chamada, ele abaixa, como antes da issue 13.

## Por que a issue 13 não resolveu

`SetDuckingPreference(TRUE)` não serve para isso. Pela documentação ("Disabling the Default
Ducking Experience"), ele é chamado na sessão que *seria abaixada* (a do jogo ou da música) para
ela sair do ducking. Na sessão do app de chamada, ele não impede o app de abaixar os outros.

Quem dispara o ducking é o fluxo de categoria `AudioCategory_Communications`, que o módulo de
áudio novo (issue 11) pede em `SetClientProperties`. Sozinho, o WebRTC só abre o microfone; a
saída só começa a tocar quando chega o áudio de outra pessoa, e é aí que o Windows entra em
"atividade de comunicação". Por isso o teste da issue 13 passou sozinho e falhou a dois.
(Hipótese pelo comportamento; o teste no Windows confirma.)

## O que fazer

Em `SetClientProperties` (`vendor/webrtc-sys/src/core_audio_win/core_audio_utility_win.cc`),
a categoria passa a ser `AudioCategory_Other`, a mesma do módulo antigo, que não abaixava nada.
O AEC continua sendo o do WebRTC (o do Windows já estava escondido, `aec-do-windows.patch`). O
`SetDuckingPreference` fica, com o comentário corrigido: ele evita que o Call seja abaixado por
outro app de chamada. O `vendor/saida-de-audio-do-windows.patch` é regerado.

## Teste

`scripts\teste-desktop-som-dos-outros-apps.ps1`, com a outra pessoa falando: com a opção em
"Reduzir em 80%", a música continua no mesmo volume durante a chamada. No Mixer de volume do
Windows, o slider do jogo não desce.
