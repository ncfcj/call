# Log em arquivo e aviso quando o áudio não sai

Status: ready-for-human

## O problema

Um amigo entrou num canal de voz, via os nomes acenderem, mas não ouvia ninguém e ninguém o
ouvia. No painel do LiveKit Cloud ele aparecia como *subscriber*, mas não como *publisher*. O app
mostrava "Voz conectada", e a versão instalada não guarda log nenhum (o `Logger` só escrevia no
stderr), então não havia como saber o que aconteceu.

## O que fazer

- Log em arquivo: `%APPDATA%\Call\log.txt`, com data e hora, sem crescer sem fim.
- Avisar quando a conexão de envio do áudio não se estabelece, em vez de mostrar "Voz conectada".

## Como conferir

`scripts\teste-desktop-log.ps1`: uma chamada normal grava no log a abertura e "envio do áudio
conectado", e não mostra o aviso.

## Comments

- Causa provável, lida no SDK 0.12.1: o `Room::connect` só espera a conexão de recepção
  (`wait_pc_connection_inner` só exige o publisher depois de publicar), e o `publish_track` não
  espera a de envio (só chama `publisher_negotiation_needed`). Então o app dizia "Voz conectada"
  com o envio ainda sem conexão, ou sem conexão nunca.
- O `Room::publisher_connection_state` do SDK é só de teste (`__lk-e2e-test`). O app usa o
  `room.get_stats()`, público: o envio está aberto quando um `RtcStats::Transport` do
  `publisher_stats` tem `dtls_state == Connected`. `Handle::uplink` (em `desktop/src/voice.rs`)
  confere a cada 1 s, por até 15 s, depois de entrar na sala.
- Sem envio: o painel mostra "Seu áudio não sai" em vermelho, um aviso diz que os outros não te
  ouvem e aponta o log, e o log ganha um erro. Se o SDK entrar em reconexão nesse meio-tempo, o
  estado fica com a reconexão (`Reconnected` só sai com o envio aberto).
- O log (`Logger` em `desktop/src/main.rs`) grava os avisos e erros de tudo (o LiveKit inclusive)
  e o info do app. Acima de 1 MB, na abertura, vira `log.old.txt`.
- Não testado: o caso da falha de verdade (não há como bloquear só o envio aqui). O caminho do
  aviso só roda quando o `get_stats` não acha o transporte conectado.
- Feita no PR #21 (v0.1.5). Testada e aprovada pelo usuário em 29/11/2026 com
  `scripts\teste-desktop-log.ps1` (caminho normal). O aviso de falha espera um caso real, como o
  do amigo, com a v0.1.5 instalada.
