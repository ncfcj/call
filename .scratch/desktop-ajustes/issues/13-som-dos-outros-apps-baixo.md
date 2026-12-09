# O som do jogo fica baixo durante a chamada

Status: resolved

Não resolveu: a chamada com outra pessoa continuou abaixando os outros apps. Veja a issue 14.

## O problema

Na chamada, o som do jogo e dos outros apps ficava bem mais baixo. Começou na 0.21.1.

O módulo de áudio novo do Windows (issue 11) abre o microfone e a saída como fluxo de
comunicação (`AudioCategory_Communications`, em `SetClientProperties`). Com isso, o Windows
aplica a "Atividade de comunicação" do painel de som (`mmsys.cpl` > Comunicações), que no padrão
reduz os outros sons em 80% enquanto o fluxo está aberto. O módulo antigo não marcava o fluxo
assim. Quem tinha mudado a opção para "Não fazer nada" não percebia.

## O que fazer

No `CoreAudioBase::Init` (`vendor/webrtc-sys/src/core_audio_win/core_audio_base_win.cc`), a
sessão de cada fluxo pede `IAudioSessionControl2::SetDuckingPreference(TRUE)`, a forma
documentada de um app de comunicação sair do ducking padrão. O fluxo continua sendo de
comunicação.

O `build.rs` do `webrtc-sys` passa a observar os `.cc`: antes, mudar o módulo novo não
recompilava nada, nem no cache do CI. O `vendor/saida-de-audio-do-windows.patch` é regerado.

## Teste

`scripts\teste-desktop-som-dos-outros-apps.ps1`: com a opção em "Reduzir em 80%", a música
continua no mesmo volume durante a chamada.
