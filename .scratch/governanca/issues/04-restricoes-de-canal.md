# Restringir quem escreve ou modifica num canal de texto

Status: ready-for-human
Depende de: 01

## O que fazer

- **Tabela `channel_restrictions`:**
  - colunas: canal, alvo (um cargo ou um usuário), `deny_send` e `deny_modify`;
  - uma linha por alvo e por canal.
- **`GET` e `PUT /channels/{id}/restrictions`:**
  - o `PUT` troca a lista inteira e grava no registro de moderação;
  - quem pode ver é quem pode mudar: o dono, ou um moderador com `mods_can_restrict`;
  - um moderador restringe só o cargo de membro e membros específicos.
- **Checagem:** uma função "pode escrever" e outra "pode modificar".
  - Vale a soma: se o cargo ou a pessoa estiver restrita, ela não pode.
  - O dono nunca é restringido.
  - O `create` de `server/src/routes/messages.rs` recusa quem não pode escrever, com 403 e
    "Você não pode escrever neste canal".
  - O "digitando" dessa pessoa naquele canal não é difundido.
- **Canais:** `Channel` ganha `can_send` e `can_modify`, calculados para quem pede em
  `GET /guilds/{id}/channels`.
- **Evento:** `CHANNEL_PERMISSIONS_UPDATE` leva só o id do canal, e o client pede os canais de
  novo.
- **Modificar:** editar e apagar mensagens ainda não existem. A checagem de "modificar" nasce aqui,
  com testes de unidade, para a edição usar quando existir.

## Como conferir

Testes:

- membro com o cargo restrito, membro restrito como pessoa e moderador com o cargo restrito
  recebem 403; o dono, nunca;
- a mesma pessoa escreve noutro canal;
- um moderador não restringe o cargo de moderador, outro moderador nem o dono;
- `can_send` bate com a recusa real;
- promover e destituir trocam as restrições de cargo que valem para a pessoa.

## Comments

- **Tabela** `channel_restrictions` (migração `20261202000000_restricoes_de_canal.sql`): o alvo é
  `target_role` ou `target_user` (um `CHECK` exige exatamente um), com índices únicos por canal e
  alvo. Apagar o canal ou a conta apaga as linhas.
- **Proto:**
  - `ChannelRestriction { target, deny_send, deny_modify }`, com o alvo no JSON como
    `{"role": "member"}` ou `{"user": "<id>"}`;
  - `Channel` ganhou `can_send` e `can_modify` (padrão `true` para um servidor antigo);
  - evento `CHANNEL_PERMISSIONS_UPDATE {guild_id, channel_id}`.
- **Regra:** `GuildAccess::rights(&[ChannelRestriction])` em `server/src/access.rs`, pura e com
  testes de unidade (inclusive a de modificar, que ainda não tem rota). Vale a soma do cargo e da
  pessoa; o dono nunca é restringido.
- **Rotas** `GET` e `PUT /channels/{id}/restrictions` (`server/src/routes/channels.rs`):
  - só canais de texto (voz dá 422); ver e mudar exigem `can(RestrictChannels, cargo de membro)`:
    o dono, ou um moderador com o interruptor;
  - o `PUT` troca a lista inteira. Linhas sem restrição nenhuma saem, e um alvo repetido dá 422;
  - cada linha que muda (entra, sai ou troca) passa por `require(RestrictChannels, alvo)`. Assim
    o moderador não restringe moderadores, o dono nem a si, e também não desfaz uma linha que o
    dono pôs para os moderadores; as linhas que ficam iguais não são conferidas;
  - restringir quem não é membro dá 422; uma linha antiga de quem saiu pode sair;
  - grava `restrictions` no registro, com o id do canal, e difunde o evento.
- **Efeito:** o envio de mensagem recusa com 403 "Você não pode escrever neste canal", e o
  "digitando" dessa pessoa naquele canal não é difundido. `GET /guilds/{id}/channels` calcula
  `can_send` e `can_modify` para quem pede.
- **Clients:** o desktop e a web ignoram o evento por enquanto; a caixa de mensagem desligada é a
  issue 06. Quem está restrito vê o erro do servidor ao enviar.
- **Testes:** `server/tests/restrictions.rs` (cargo e pessoa, outro canal, promover e destituir,
  a matriz do moderador, validação) e
  `restricted_typing_is_not_broadcast_and_members_learn_of_new_restrictions` em
  `server/tests/ws.rs`.
- v0.5.0 (minor: funcionalidade nova e compatível). Teste: `scripts\teste-restricoes.ps1`, contra
  a API local.
