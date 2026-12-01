# Cargos, interruptores e a checagem de permissão

Status: ready-for-agent
Depende de: nada

## O que fazer

- **Migração nova em `migrations/`:**
  - `guild_members.role` (`member` ou `moderator`, com `CHECK`), padrão `member`;
  - `guild_members.timeout_until`, nulo, sem uso nesta issue;
  - os quatro interruptores como colunas booleanas em `guilds`, todos `false`:
    `mods_can_kick`, `mods_can_timeout`, `mods_can_remove_voice` e `mods_can_restrict`;
  - a tabela do registro de moderação, que nesta issue só recebe as trocas de cargo.
- **`server/src/access.rs`:**
  - `GuildAccess` ganha o cargo de quem pede;
  - uma função `can(acao, alvo)` decide tudo:
    - a hierarquia;
    - ninguém age sobre si mesmo;
    - o dono é imune;
    - o moderador só faz o que o interruptor dele deixa.
  - O `require_owner` continua com os mesmos resultados, agora como um caso de `can`.
- **Rotas:**
  - `PUT /guilds/{id}/members/{user}/role`: só o dono nomeia e destitui;
  - `PATCH /guilds/{id}/moderation`: só o dono muda os interruptores.
- **Proto e eventos:** `Member` ganha `role` e `timeout_until`. A rota de cargo difunde
  `GUILD_MEMBER_UPDATE` para os membros do servidor.

## Como conferir

- Testes de unidade de `can`, cobrindo a matriz inteira:
  - quem age: dono, moderador com o interruptor ligado, moderador com ele desligado e membro;
  - ações: cada uma das quatro;
  - alvos: dono, moderador, membro e a própria pessoa.
- Testes de integração em `server/tests/guilds.rs`:
  - um moderador não se promove nem promove outro;
  - quem é destituído perde o poder na requisição seguinte;
  - quem não é membro recebe 404.
