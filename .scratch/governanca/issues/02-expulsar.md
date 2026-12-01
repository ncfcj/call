# Expulsar do servidor

Status: ready-for-human
Depende de: 01

## O que fazer

- **`DELETE /guilds/{id}/members/{user}`:** passa por `can(Expulsar, alvo)`.
  - Apaga a linha de `guild_members` e grava no registro de moderação.
  - Usa o mesmo caminho do `leave` de hoje para a limpeza.
- **`Hub`:** tira as conexões da pessoa daquele servidor, como o `remove_guild` faz para todos.
  - A pessoa recebe um evento que tira o servidor da lista dela.
  - Os outros membros recebem `GUILD_MEMBER_REMOVE`.
- **Voz:** se ela estiver numa chamada do servidor, sai, pela mesma remoção do LiveKit da issue 03.
  Se a 03 ainda não existir, fica só a saída do `VoiceStates`, e a remoção do LiveKit entra na 03.
- **Volta:** um convite novo traz a pessoa de volta como membro, sem o cargo antigo.

## Como conferir

Testes de integração:

- a pessoa some de `GET /guilds/{id}/members`;
- o WebSocket dela para de receber mensagens daquele servidor, sem precisar reconectar;
- canais e histórico respondem 403 ou 404 para ela;
- o convite a traz de volta como `member`;
- moderador sem o interruptor, membro e alvo dono recebem 403.

## Comments

- **Rota** `DELETE /guilds/{id}/members/{user}` (`kick`, em `server/src/routes/guilds.rs`):
  - o cargo do alvo vem do próprio `guild_member`, e o `require(Action::Kick, ...)` decide. Isso
    barra o dono, a própria pessoa e outro moderador; o moderador precisa do interruptor ligado;
  - um alvo que não é membro dá 404;
  - apagar a linha e gravar `kick` no `moderation_log` acontecem na mesma transação.
- **Evento novo** `GUILD_MEMBER_REMOVE {guild_id, user_id}`, que os clients antigos ignoram.
  - Quem foi expulso recebe o evento **antes** de sair do hub; os outros também o recebem.
  - Depois disso, as conexões da pessoa saem do servidor sem reconectar (`Hub::remove_member`),
    e ela sai da voz pelo `VoiceStates`.
  - A remoção da sala do LiveKit entra na issue 03, como a issue previa.
- **Sair pelo botão** (`leave`) passa pelo mesmo `member_removed`. Os outros membros agora
  também recebem o `GUILD_MEMBER_REMOVE`, mas quem saiu não, para o app não dizer "você foi
  removido" a quem saiu por vontade própria.
- **Volta:** um convite novo traz a pessoa como `member`. O cargo antigo se perde junto com a
  linha apagada.
- **Desktop:**
  - com o evento sobre si mesmo, o app mostra "Você foi removido do servidor X", tira o servidor
    da lista e sai da chamada, se estava numa chamada nele;
  - com o evento sobre outra pessoa, tira essa pessoa da lista de membros;
  - o "Sair do servidor" usa a mesma limpeza (`forget_guild`).
- **Web (congelada):** ignora o evento. Quem for expulso pela web vê o servidor na lista até
  recarregar a página, mas as rotas respondem 404.
- **Testes:**
  - `kick_follows_the_permission_matrix` (`server/tests/guilds.rs`);
  - `kicked_member_is_told_and_stops_receiving` e `leaving_tells_the_others_but_not_the_one_who_left`
    (`server/tests/ws.rs`).
- v0.3.0 (minor: funcionalidade nova e compatível). Teste: `scripts\teste-expulsar.ps1`, contra
  a API local.
