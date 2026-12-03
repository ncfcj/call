# Conversas privadas entre amigos

Status: ready-for-agent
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
