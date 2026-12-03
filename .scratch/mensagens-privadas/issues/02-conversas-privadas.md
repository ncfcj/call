# Conversas privadas entre amigos

Status: ready-for-human
Prioridade: alta (4)
Depende de: 01 (amizades). ADR `docs/adr/0001`.

## O que fazer

- **Servidor:**
  - migration: `channels.guild_id` passa a aceitar nulo, o tipo `dm` e a tabela
    `channel_participants`. Um `CHECK` garante que só o `dm` fica sem servidor, e um índice único
    garante uma conversa por par.
  - `POST /dms {user_id}`: abre ou devolve a conversa com um amigo. Para quem não é amigo, 403.
  - `GET /dms`: as conversas, com a outra pessoa e o id da última mensagem, da mais recente para a
    mais antiga.
  - `GET`/`POST /channels/{id}/messages`: num `dm`, quem não é participante recebe 404. Para
    mandar, os dois precisam ser amigos agora; sem isso, 403 "Vocês não são mais amigos".
  - O `MESSAGE_CREATE` e o `TYPING_START` da conversa vão por usuário, aos dois participantes.
  - Conferir os lugares que leem `channels` supondo um servidor (canais do servidor, restrições,
    voz e expurgo) para que um `dm` não apareça nem quebre nada.
- **Desktop:**
  - na tela de Amigos, a lista "MENSAGENS DIRETAS" da coluna dos canais (feita na 01) passa a
    ficar na ordem da última mensagem enviada ou recebida: se você falou com a Maria hoje e com o
    João ontem, a Maria fica acima. Quem ainda não tem conversa vem depois, em ordem de nome.
    Clicar num amigo abre ou cria a conversa: a 01 já seleciona o amigo e mostra o
    `dm_page` vazio, que ganha o histórico e a caixa de texto.
  - A conversa usa o mesmo painel de mensagens dos canais: histórico paginado, envio e
    "digitando", com o `MessageLog`.
  - Desfeita a amizade, a caixa de texto fica desligada com o aviso.

## Como conferir

- Integração (`server/tests/dms.rs`):
  - abrir duas vezes devolve a mesma conversa;
  - um terceiro recebe 404 ao ler ou mandar;
  - quem não é amigo recebe 403;
  - o expurgo apaga as mensagens vencidas da conversa.
- WebSocket: a mensagem privada chega só às conexões dos dois, nunca a quem só divide um servidor
  com eles.
- Regressão: `teste-websocket.ps1` e `teste-desktop-chat.ps1`.
- `scripts/teste-desktop-mensagens-privadas.ps1`:
  - duas contas amigas conversam, com o "digitando" aparecendo;
  - fechando e abrindo o app, o histórico continua;
  - desfeita a amizade, não dá mais para mandar.

## Comments

## Comments

- 03/12/2026: feita no branch `conversas-02` (v0.13.0), sobre o `amizades-01`. Desvios do texto
  acima:
  - no lugar de `channel_participants`, a tabela `dm_channels (channel_id, user_low, user_high)`:
    com os dois ids ordenados, o `UNIQUE (user_low, user_high)` garante uma conversa por par sem
    gatilho. O `CHECK ((kind = 'dm') = (guild_id IS NULL))` impede canal de servidor sem servidor.
  - o "digitando" da conversa é um evento novo, `DM_TYPING {channel_id, user_id}`, porque o
    `TYPING_START` exige o `guild_id`. Um client antigo descarta o evento.
  - na lista do desktop, a conversa vazia não sobe: só a última mensagem (enviada ou recebida)
    conta. O `GET /dms` ordena as vazias pela data em que foram abertas.

  As consultas de canal que juntam `guilds` (lista de canais, restrições, voz, acesso) não acham
  as conversas e devolvem 404, sem mudança. O expurgo apaga as mensagens delas igual.

  Teste: `scripts/teste-desktop-mensagens-privadas.ps1`. Os testes de integração
  (`server/tests/dms.rs` e o de entrega no `server/tests/ws.rs`) passaram contra o Postgres local.
