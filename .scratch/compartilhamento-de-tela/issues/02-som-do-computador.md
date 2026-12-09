# O som do computador junto com a tela

Status: needs-triage
Prioridade: baixa (18; nem urgente nem importante)
Depende de: 01.

## O que fazer

- Uma opção "Com o som do computador" no diálogo de compartilhar.
- Captura por loopback do WASAPI **excluindo o próprio app** (Windows 10 2004 ou mais novo,
  `PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE`), para os outros não ouvirem a própria voz.
- Publicada como `TrackSource::ScreenshareAudio`; o token passa a aceitar `screen_share_audio`.
- Quem assiste ouve o som junto com a tela, com o volume da pessoa.

## Como conferir

- No `teste-compartilhamento-de-tela.ps1`: compartilhar com o som tocando um vídeo e confirmar que
  os outros ouvem o vídeo e não a própria voz de volta.

## Comments

- 05/12: o som **de uma janela** entrou na issue 01, a pedido: a opção "Compartilhar também o som
  da janela" na aba Janelas, por loopback do processo dono da janela (`INCLUDE_TARGET_PROCESS_TREE`)
  em `desktop/src/loopback.rs`, publicado como `ScreenshareAudio` (o token já aceita
  `screen_share_audio`), e só quem assiste baixa. Falta o som do computador inteiro, com a tela.
