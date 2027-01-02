# Servidores, canais e mensagens

Implementado no servidor na Fase 1. O client ainda não usa. Todas as rotas exigem
`Authorization: Bearer`.

## Rotas

| Rota | Quem pode | O que faz |
| --- | --- | --- |
| `POST /guilds` | Qualquer usuário | Cria o servidor com os canais `geral` (texto) e `Geral` (voz). Responde 201 |
| `GET /users/@me/guilds` | O próprio usuário | Servidores de que participa, na ordem em que entrou |
| `GET /guilds/{id}` | Membro | O servidor, com o código de convite |
| `PATCH /guilds/{id}` | Dono | Renomeia |
| `DELETE /guilds/{id}` | Dono | Apaga, com canais e mensagens. Responde 204 |
| `GET /guilds/{id}/members` | Membro | Membros, com a marca de dono |
| `DELETE /guilds/{id}/members/@me` | Membro que não é dono | Sai do servidor. Responde 204 |
| `POST /invites/{code}` | Qualquer usuário | Entra no servidor. Repetir não dá erro |
| `GET /guilds/{id}/channels` | Membro | Canais, ordenados por `position` |
| `POST /guilds/{id}/channels` | Dono | Cria um canal no fim da lista. Responde 201 |
| `PATCH /channels/{id}` | Dono | Renomeia |
| `DELETE /channels/{id}` | Dono | Apaga, com as mensagens. Responde 204 |
| `GET /channels/{id}/messages` | Membro | Histórico de um canal de texto (veja a paginação) |
| `POST /channels/{id}/messages` | Membro | Grava uma mensagem num canal de texto, com até 4 imagens (`images`). Responde 201 |
| `PATCH /channels/{id}/messages/{message}` | Autor | Muda o texto da mensagem, sem mudar a data nem a ordem |
| `DELETE /channels/{id}/messages/{message}` | Autor | Apaga a mensagem de vez, com as imagens. Responde 204 |

Cada pessoa é dona de até 2 servidores (participar dos outros não conta), e cada servidor tem até 2
canais de texto e 2 de voz, já contando os que nascem com ele. Passar do teto, inclusive ao
transferir um servidor para quem já está nele, dá **409** com `code: "conflict"` e o número na
mensagem. Os tetos vêm de `MAX_GUILDS_PER_OWNER` e `MAX_CHANNELS_PER_KIND`; baixar um deles não
apaga o que já existe.

Quem não é membro recebe **404**, e não 403, para não revelar que o servidor ou o canal existe.
Um membro que tenta uma ação de dono recebe **403** com `code: "forbidden"`.

O envio de mensagens é por REST. Depois de gravar, o servidor distribui o `MESSAGE_CREATE`
pelo WebSocket a quem está inscrito no servidor ([07-websocket.md](07-websocket.md)). Editar e apagar
fazem o mesmo, com o `MESSAGE_UPDATE` e o `MESSAGE_DELETE`.

## Paginação do histórico

`GET /channels/{id}/messages?before=<id>|after=<id>&limit=50`. O `limit` vai de 1 a 100, e o
padrão é 50. A resposta vem sempre em ordem cronológica, da mais antiga para a mais nova.

| Query | Devolve | Uso no client |
| --- | --- | --- |
| Sem cursor | As `limit` mais recentes | Abrir o canal e, ao reconectar, renovar a conversa |
| `before=<id>` | As `limit` imediatamente anteriores | Rolar o histórico para cima |
| `after=<id>` | As `limit` imediatamente posteriores | No Android, ao reconectar, o que chegou nas conversas fechadas |

Os cursores funcionam porque o UUIDv7 é ordenável por tempo. Mandar `before` e `after` juntos
dá 422.

## Módulos do servidor

```mermaid
classDiagram
    direction LR

    class access {
        <<module>>
        +guild_member(db, GuildId, UserId) GuildAccess
        +channel_member(db, ChannelId, UserId) ChannelAccess
    }
    class GuildAccess {
        +GuildId guild_id
        +UserId owner_id
        +UserId user_id
        +is_owner() bool
        +require_owner() Result
    }
    class ChannelAccess {
        +Channel channel
        +GuildAccess guild
    }
    class routes_guilds {
        <<handlers>>
        +create() list_mine() get()
        +update() delete()
        +members() leave() join()
    }
    class routes_channels {
        <<handlers>>
        +list() create() update() delete()
    }
    class routes_messages {
        <<handlers>>
        +list(MessagesQuery) create()
    }
    class AuthUser {
        <<extractor>>
    }

    ChannelAccess --> GuildAccess
    access ..> GuildAccess : devolve
    access ..> ChannelAccess : devolve
    routes_guilds ..> access : guild_member
    routes_channels ..> access : guild_member e channel_member
    routes_messages ..> access : channel_member
    routes_guilds ..> AuthUser
    routes_channels ..> AuthUser
    routes_messages ..> AuthUser
```

O módulo `access` é a única porta de permissão: os handlers não escrevem a checagem de membro
à mão. O `SUBSCRIBE` e o `TYPING_START` do WebSocket já usam o mesmo módulo, e o token de voz da
Fase 2 vai usar também.

## Tipos do contrato (`proto`)

```mermaid
classDiagram
    direction LR

    class Guild {
        +GuildId id
        +String name
        +UserId owner_id
        +String invite_code
    }
    class Member {
        +User user
        +bool is_owner
    }
    class Channel {
        +ChannelId id
        +GuildId guild_id
        +String name
        +ChannelKind kind
        +i32 position
    }
    class ChannelKind {
        <<enumeration>>
        Text
        Voice
    }
    class Message {
        +MessageId id
        +ChannelId channel_id
        +Option~User~ author
        +String content
        +DateTime created_at
        +Option~DateTime~ edited_at
    }
    class MessagesQuery {
        +Option~MessageId~ before
        +Option~MessageId~ after
        +Option~u32~ limit
    }

    Channel --> ChannelKind
    Member --> User
    Message --> User : autor, nulo se a conta foi apagada
```

Os corpos de entrada são `CreateGuildRequest`, `UpdateGuildRequest`, `CreateChannelRequest`,
`UpdateChannelRequest` e `CreateMessageRequest`. As regras (`validate_guild_name`,
`validate_channel_name` e `validate_message_content`) ficam no `proto`, para o client validar
igual ao servidor.

O código de convite tem 8 caracteres de um alfabeto sem `0`, `O`, `1`, `l` e `I`. Se ele colidir
com um existente, o servidor tenta de novo com outro.
