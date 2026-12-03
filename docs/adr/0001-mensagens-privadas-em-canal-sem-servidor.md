# 0001: Mensagens privadas são canais sem servidor, só entre amigos

Status: aceito (03/12/2026)

## Contexto

Todo canal pertence a um servidor: `channels.guild_id` é obrigatório, o acesso
(`access::channel_member`) exige ser membro do servidor do canal, e o `MESSAGE_CREATE` sai pelo
hub para quem está inscrito no servidor. As mensagens privadas precisam de histórico,
paginação, "digitando", tempo real e o expurgo de 30 dias, que os canais de texto já têm.

## Decisão

- Uma conversa privada é uma linha de `channels` com `guild_id` nulo e o tipo `dm`, mais a
  tabela `channel_participants (channel_id, user_id)` com os dois participantes. Existe no máximo
  uma conversa por par de pessoas.
- As mensagens ficam na mesma tabela `messages`. O histórico e o envio usam as rotas de sempre
  (`GET`/`POST /channels/{id}/messages`). O acesso ganha um segundo caminho: num canal `dm`, quem
  lê precisa ser participante, e quem manda precisa também ser amigo da outra pessoa agora.
- Só amigos conversam. A amizade nasce de um pedido aceito (tabela `friendships`). Desfazer a
  amizade mantém o histórico, mas impede mandar mensagens novas.
- O hub entrega eventos por usuário (a todas as conexões dele), sem inscrição: as mensagens
  privadas, o "digitando" delas, os pedidos de amizade e a presença dos amigos.

## Alternativas descartadas

- **Tabelas próprias de conversas e mensagens:** isolariam melhor, mas duplicariam rotas,
  paginação, expurgo e o `MessageLog` do desktop. Se a Fase 7 pedir cifra só nas conversas
  privadas, as linhas delas se distinguem pelo tipo do canal.
- **Qualquer pessoa num servidor em comum:** abre espaço para spam e assédio sem um dono de
  servidor para agir. A lista de amigos resolve isso e dá a tela inicial do app.

## Consequências

- Todo código que lê `channels` supondo um servidor precisa filtrar pelo tipo ou tratar o
  `guild_id` nulo: a lista de canais de um servidor, as restrições e a voz.
- O web congelado não mostra as conversas, mas a API serve as duas.
- O expurgo de 30 dias vale igual, porque apaga por id em `messages`.

## Nota (issue 02)

Os participantes ficaram em `dm_channels (channel_id, user_low, user_high)`, com os dois ids
ordenados, no lugar de `channel_participants`: assim o índice único garante uma conversa por par.
Uma conversa em grupo, se vier, pede a tabela de participantes.
