# Cargos, interruptores e a checagem de permissão

Status: resolved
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

## Comments

- **Migração** `migrations/20261130000000_cargos_e_moderacao.sql`:
  - `guild_members.role` (padrão `member`) e `guild_members.timeout_until`;
  - `guilds.mods_can_kick`, `mods_can_timeout`, `mods_can_remove_from_voice` e
    `mods_can_restrict_channels`, todos `false`;
  - a tabela `moderation_log`.
- **`server/src/access.rs`:**
  - o `GuildAccess` ganhou `role` e `moderation`, lidos na mesma consulta de acesso de sempre;
  - `can(Action, Target)` e `require` decidem tudo, e o `require_owner` segue igual;
  - os testes de unidade cobrem a matriz inteira (dono, moderador com e sem o interruptor,
    membro) para as quatro ações e os alvos pessoa e cargo.
- **Rotas** em `server/src/routes/guilds.rs`:
  - `set_role` (`PUT /guilds/{id}/members/{user}/role`): só o dono, nunca sobre o dono, 404 para
    quem não é membro; grava no `moderation_log` na mesma transação e difunde
    `GUILD_MEMBER_UPDATE`;
  - `update_moderation` (`PATCH /guilds/{id}/moderation`): só o dono, e só os campos enviados
    mudam.
- **Proto:**
  - `Role`, `Moderation`, `SetRoleRequest` e `UpdateModerationRequest`;
  - `Member` ganhou `role` e `timeout_until`, e `Guild` ganhou `moderation`, todos com
    `#[serde(default)]`. Clients antigos ignoram os campos e o evento novos (o `api-client` já
    descartava evento desconhecido).
- **Clients:** o desktop atualiza o cargo na lista de membros quando chega o evento, ainda sem
  mostrar nada. A web, congelada, ignora o evento.
- **Fora daqui:** os interruptores não têm evento próprio quando mudam. A issue 05 decide se
  precisa de um `GUILD_UPDATE` para a aba Moderação.
- v0.1.8. Teste: `scripts\teste-cargos.ps1`, contra a API local (`cargo run -p call-server`),
  que aplica a migração ao subir.
- **Teste do usuário (01/12):** `scripts\teste-cargos.ps1` passou inteiro (17 passos OK), contra a
  API local com a migração aplicada.
