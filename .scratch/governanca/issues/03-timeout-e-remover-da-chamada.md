# Timeout com prazo e remover da chamada

Status: ready-for-agent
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
