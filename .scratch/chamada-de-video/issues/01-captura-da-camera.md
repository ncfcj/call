# Captura da câmera e o botão na chamada

Status: ready-for-human
Prioridade: alta
Depende de: nada

## O que entra

- **Captura:** Media Foundation direto (`desktop/src/camera/mf.rs`), pelo crate `windows` 0.62
  que o app já usa. O `IMFSourceReader` com o processamento avançado de vídeo converte MJPEG, YUY2
  ou NV12 em NV12, e o app leva para I420 (`yuv_helper::nv12_to_i420`). Decidido contra o
  `nokhwa`: uma dependência a menos, e o desktop é só Windows.
- **Formato padrão:** o maior até 1080p, no maior fps até 30 (`camera::best`). Um formato abaixo
  de 15 fps (o 1080p sem compressão das webcams costuma ser 5 fps) só ganha se não houver outro.
- **Publicação:** `TrackSource::Camera`, numa camada só, sem simulcast (decisão do Nilton em
  12/12/2026, como a tela no PR #118), com o bitrate da tela (`screen::bitrate`).
- **Botão de câmera** na barra da chamada e no rodapé da chamada, ao lado do compartilhar tela.
  A câmera nunca liga sozinha; sair da chamada desliga. Usa a primeira câmera do Windows (a
  escolha fica para a 03).
- **Servidor:** o token libera `camera`; `VoiceState` e `VoiceStateUpdate` ganham `camera`
  (`serde(default)`, compatível com os antigos); `VoiceFlags` guarda e repassa.

## Fora desta issue

- Ver as câmeras: por ora, a câmera dos outros nem desce (`set_subscribed(false)`). É a 02.
- A prévia da sua própria câmera e o ícone na lista de canais: 02.
- Escolher a câmera e a qualidade nas Configurações: 03.

## Como testar

Automatizados: `camera::tests` (a escolha do formato e o NV12 para I420), `voice_state_wire_format`
nos dois lados do `proto`, o token no servidor (`join_token_allows_only_the_microphone_the_camera_and_the_screen_in_that_room`
e `server/tests/voice.rs`) e o `flags_follow_the_user_into_the_call`.

À mão, com o exe de teste (Windows, uma câmera ligada):

1. Entrar num canal de voz. O botão de câmera aparece cinza ao lado do compartilhar.
2. Clicar: a luz da câmera acende e o botão fica verde. O `%APPDATA%\Call\log.txt` mostra
   `câmera: <nome>` e `câmera: ligada em LxA a N fps`.
3. Clicar de novo: a luz apaga e o log mostra `câmera: desligada`.
4. Ligar e sair da chamada: a luz apaga.
5. Com a câmera bloqueada em Configurações > Privacidade e segurança > Câmera: o aviso diz onde
   liberar, e o app não trava.
6. Tirar a câmera USB com ela ligada: o botão volta a cinza, sem travar.
7. Anotar a CPU do app no Gerenciador de Tarefas com a câmera ligada e desligada (é o número que
   decide se o padrão fica em 1080p).
