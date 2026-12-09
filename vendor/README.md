# Cópias do SDK do LiveKit com patch

O app desktop usa o SDK Rust do LiveKit (`livekit` 0.12.1). Duas crates dele estão copiadas aqui,
com um patch, e entram no build pelo `[patch.crates-io]` do `Cargo.toml` da raiz:

| Pasta | Crate original | O que mudou |
| --- | --- | --- |
| `webrtc-sys/` | `webrtc-sys` 0.3.55 | `AudioTrack::set_volume` em C++ (`include/livekit/audio_track.h`, `src/audio_track.cpp`) e na ponte cxx (`src/audio_track.rs`) |
| `libwebrtc/` | `libwebrtc` 0.4.2 | `RtcAudioTrack::set_volume` (`src/audio_track.rs`, `src/native/audio_track.rs`) |

Mais três patches em cima dele, todos no `AdmProxy` (`webrtc-sys/src/adm_proxy.cpp`):

- `aec-do-windows.patch` esconde o AEC do Windows (`BuiltInAECIsAvailable` e
  `EnableBuiltInAEC`). Motivo: o WebRTC o ligava ou não conforme a ordem em que a chamada abria,
  e com ele ligado o microfone falhava quando abria antes da saída (issue 07). Sem ele, fica
  sempre o AEC do próprio WebRTC.
- `porta-do-microfone.patch` põe uma porta entre o microfone e o WebRTC: `GatedTransport` e
  `set_capture_gated` em `webrtc-sys` (`include/livekit/adm_proxy.h`, `src/adm_proxy.cpp`,
  `src/audio_device_controller.rs`), reexportada como `libwebrtc::native::set_capture_gated`.
- `limiar-do-microfone.patch` (depois do anterior) dá limiar à porta: mede o nível RMS de cada
  quadro em dBFS e só deixa passar acima do limiar, com 300 ms de soltura. Reexporta
  `set_capture_threshold_db` (-100 desliga) e `capture_level_db` em `libwebrtc::native`.

E um em `webrtc-sys` fora do `AdmProxy`:

- `cancelamento-de-ruido.patch` (depois dos outros) monta o APM com um processamento de
  pós-captura (`include/livekit/capture_denoise.h`, `src/capture_denoise.cpp`), que passa cada
  quadro de 10 ms a 48 kHz, já sem eco, pelo RNNoise em Rust (`src/capture_denoise.rs`, crate
  `nnnoiseless`). Também guarda o APM, para ligar e desligar a supressão clássica ao vivo: a
  função do SDK só mexe no processamento por hardware, que o desktop não tem. Reexporta
  `set_capture_denoise`, `set_noise_suppression` e `capture_denoise_slow_frames` em
  `libwebrtc::native`.

E o último, de novo no `AdmProxy` e no `build.rs`:

- `saida-de-audio-do-windows.patch` (depois de todos): no Windows, o `AdmProxy` cria o
  módulo de áudio novo do WebRTC (`CreateWindowsCoreAudioAudioDeviceModule`) no lugar do antigo,
  que não abria a saída em 192 kHz (issue 11 de `.scratch/desktop-ajustes/`). O libwebrtc pronto
  traz só os cabeçalhos dele: o código vem do `webrtc-sdk/webrtc` no commit da biblioteca
  (`a545de4`), em `webrtc-sys/src/core_audio_win/` (licença BSD, com `LICENSE` e `PATENTS`), e
  compila no `build.rs`. O proxy esconde as entradas "Default - " e "Communication - " que o
  módulo novo põe no começo da lista, e os fluxos abrem na categoria `AudioCategory_Other`, não
  em `Communications` (`SetClientProperties`, issue 14): com ela, o Windows abaixava os outros
  apps em 80% assim que a saída tocava. Cada sessão também pede `SetDuckingPreference(TRUE)`
  (issue 13), que só impede o Call de ser abaixado por outro app de chamada. Para diagnóstico,
  `CALL_TESTE_ADM=antigo` força o módulo antigo e `CALL_TESTE_CATEGORIA` troca a categoria
  (issue 14). O `build.rs`
  observa os `.cc`, para uma mudança neles recompilar. Ao atualizar o SDK, baixe de novo esses arquivos do commit
  novo do libwebrtc antes de reaplicar o patch.

O resto é o conteúdo publicado no crates.io, sem mudança. A licença das duas é Apache-2.0
(veja o `Cargo.toml` e o `NOTICE.md` de cada uma).

## Por quê

O SDK 0.12.1 não expõe o volume de uma faixa remota (issue 03 de `.scratch/desktop-ajustes/`:
volume de cada pessoa de 0% a 200%). O libwebrtc dentro dele já tem o ajuste
(`AudioSourceInterface::SetVolume`, de 0 a 10), que o patch só liga ao Rust. O áudio continua
saindo pelo próprio WebRTC, e o cancelamento de eco segue funcionando.

A porta resolve a issue 04 (chiado no microfone). Mutar a faixa (`set_enabled`) deixava o áudio
chiando, e parar e retomar a captura deixava um chiado curto a cada volta. Com a porta, a captura
e a faixa ficam sempre ligadas, e com o microfone fechado o áudio é descartado antes de chegar ao
processamento do WebRTC. O SDK 0.12.1 não deixa fazer isso pelo `RtpSender` (o transceiver é
`pub(crate)`).

## Ao atualizar o SDK

1. Veja se a versão nova já expõe o volume da faixa remota. Se sim, apague esta pasta e o
   `[patch.crates-io]` e use a API dela.
2. Se não, copie as versões novas das duas crates do registro do cargo
   (`~/.cargo/registry/src/index.crates.io-*/`) para cá, apague o `.cargo-ok` e reaplique o
   patch na raiz desta pasta: `git apply --directory=vendor vendor/volume-remoto.patch`,
   `git apply --directory=vendor vendor/aec-do-windows.patch`,
   `git apply --directory=vendor vendor/porta-do-microfone.patch`,
   `git apply --directory=vendor vendor/limiar-do-microfone.patch`,
   `git apply --directory=vendor vendor/cancelamento-de-ruido.patch` e
   `git apply --directory=vendor vendor/saida-de-audio-do-windows.patch`.
3. Confira o volume com `scripts\teste-desktop-volume.ps1`, o microfone e a saída com
   `scripts\teste-desktop-dispositivo.ps1` e o chiado com `scripts\teste-desktop-chiado.ps1` e o limiar com
   `scripts\teste-desktop-limiar.ps1` e o cancelamento de ruído com
   `scripts\teste-desktop-ruido.ps1`.

O `exclude = ["vendor"]` do workspace deixa estas crates fora do clippy e dos testes do projeto.
