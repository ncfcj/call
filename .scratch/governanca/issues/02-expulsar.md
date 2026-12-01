# Expulsar do servidor

Status: ready-for-agent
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
