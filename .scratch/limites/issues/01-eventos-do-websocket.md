# Limite de frequência nos eventos do WebSocket

Status: ready-for-human
Prioridade: alta (2) — uma conexão pode fazer o servidor consultar o banco sem parar

## O problema

`SUBSCRIBE`, `TYPING_START` e `VOICE_STATE_UPDATE` consultam o banco a cada evento, e uma conexão
pode mandá-los sem limite. Um client com defeito ou mal-intencionado ocupa o pool do Postgres e
deixa a API lenta para todo mundo. Veja "Pendências conhecidas" no `Plano de MVP.md`.

## O que fazer

- Um limite por usuário, somando todas as conexões dele, com o `RateLimit` de `server/src/limit.rs`.
- Conta só os eventos que consultam o banco; o `HEARTBEAT` fica de fora.
- Folga para o uso normal: ao conectar, o app manda um `SUBSCRIBE` por servidor de uma vez.
- Passou do limite: o servidor responde `ERROR` com o código `rate_limited` e não consulta o banco.
  A conexão continua aberta.

## Como conferir

- Uma rajada acima do limite recebe `ERROR` `rate_limited`; o heartbeat continua respondendo.
- O uso normal (entrar com vários servidores, digitar, mutar) não esbarra no limite.

## Comments

### Feito

- `ws_event` em `Limits`: 60 de uma vez e depois um a cada 250 ms, por usuário, somando as
  conexões. O `HEARTBEAT` não conta.
- Acima do limite, o servidor responde `ERROR` `rate_limited` sem consultar o banco, e a conexão
  continua aberta.
- Teste de integração `burst_of_events_is_rate_limited_but_heartbeat_is_not` e o script
  `scripts\teste-limite-websocket.ps1`.
- Versão 0.9.1 (PATCH: reforço de segurança, sem mudar o uso normal).
