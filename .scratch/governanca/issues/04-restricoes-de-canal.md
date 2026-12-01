# Restringir quem escreve ou modifica num canal de texto

Status: ready-for-agent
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
