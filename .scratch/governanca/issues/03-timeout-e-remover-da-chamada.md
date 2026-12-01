# Timeout com prazo e remover da chamada

Status: ready-for-human
Depende de: 01

## O que fazer

- **Timeout:**
  - `PUT /guilds/{id}/members/{user}/timeout` recebe o prazo: 5 min, 1 h, 1 dia ou 1 semana;
  - `DELETE` no mesmo endereço tira o timeout antes do prazo;
  - grava `timeout_until` com o `now()` do Postgres e difunde `GUILD_MEMBER_UPDATE`.
- **Efeito do timeout:**
  - `POST /channels/{id}/messages` e `POST /channels/{id}/voice/token` recusam com um erro que diz
    até quando vai;
  - o prazo é só uma comparação com o relógio, sem tarefa agendada.
- **Remover da chamada:** `DELETE /channels/{id}/voice/participants/{user}` chama o
  `RemoveParticipant` do `livekit-api`. O `VoiceStates` se atualiza pelo webhook, como hoje.
- **Quem leva timeout estando na voz** sai pelo mesmo caminho.
- **Corrida do token:** no webhook `participant_joined` (`receive_webhook` em
  `server/src/voice.rs`), quem entra sem poder (expulso ou de timeout) é removido de novo.
- **Testes sem LiveKit de verdade:** a chamada ao LiveKit passa por um ponto que os testes
  trocam por um de mentira.

## Como conferir

Testes de integração:

- mensagem e token recusados durante o timeout;
- liberados com o prazo vencido (teste com o horário do banco adiantado);
- tirar antes do prazo funciona;
- o LiveKit de mentira recebe a sala e a identidade certas;
- o webhook de entrada de quem está de timeout gera uma remoção.

## Comments

- **Timeout** (`set_timeout` e `clear_timeout`, em `server/src/routes/guilds.rs`):
  - corpo `{"duration": "5m" | "1h" | "1d" | "1w"}` (`TimeoutDuration` no proto); outro prazo dá 422;
  - um `UPDATE ... SET timeout_until = now() + make_interval(...)` só, com `RETURNING`: o `DELETE`
    grava nulo pelo mesmo caminho, e duas ações ao mesmo tempo resolvem pelo banco;
  - passa por `require(Action::Timeout, ...)`, grava `timeout` (com o prazo) ou `timeout_clear`
    no `moderation_log` e difunde `GUILD_MEMBER_UPDATE`;
  - a resposta é o `Member` atualizado.
- **Efeito:** o `GuildAccess` ganhou `timeout_until`, só preenchido enquanto vale (o `CASE` com o
  `now()` do Postgres fica no `ACCESS_COLUMNS`). `require_not_timed_out` recusa o envio de
  mensagem e o token de voz com 403 `forbidden` e a mensagem "você está de timeout até
  DD/MM/AAAA HH:MM (UTC)". A lista de membros também esconde o prazo vencido.
- **Remover da chamada:** `DELETE /channels/{id}/voice/participants/{user}`, com
  `require(Action::RemoveFromVoice, ...)`, chama o `RemoveParticipant` e grava
  `remove_from_voice` no registro. Quem já não estava na sala conta como removido.
- **LiveKit:** o trait `RoomAdmin` (`server/src/voice.rs`) é o ponto que os testes trocam; o
  `AppState.rooms` usa o `RoomClient` do `livekit-api`, agora com as features `services` e
  `rustls-tls-webpki-roots` (o `cargo deny` passa).
- **Quem sai da sala:** o timeout e a expulsão (a parte que a issue 02 deixou para cá) tiram a
  pessoa da sala em que o `VoiceStates` a vê, sem esperar a resposta do LiveKit; uma falha fica
  no log. O webhook `participant_joined` de quem foi expulso ou está de timeout remove de novo
  e não entra no mapa.
- **Testes** (`server/tests/timeout.rs`, com o `FakeRooms` de `tests/common`, que agora é o
  padrão de todos os testes):
  - `timeout_blocks_messages_and_voice_until_it_ends` (com o prazo vencido no banco);
  - `timeout_can_be_lifted_before_its_end`, `timeout_follows_the_permission_matrix`;
  - `timeout_takes_the_person_out_of_the_call`;
  - `remove_from_call_calls_livekit_with_room_and_identity`;
  - `joining_without_permission_is_removed_again`.
- **Desktop:** sem tela nova nesta issue (menus e escolha do prazo são a issue 05). O app já
  mostra a mensagem de erro do servidor ao mandar mensagem ou entrar na voz de timeout.
- v0.4.0 (minor: funcionalidades novas e compatíveis). Teste: `scripts\teste-timeout.ps1`, contra
  a API local.
