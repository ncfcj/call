# Banco de dados

Este é o esquema das migrations em `migrations/`, aplicadas na subida do servidor. Hoje o código
usa todas as tabelas: `users` e `refresh_tokens` na autenticação, e as outras nas rotas de
servidores, canais e mensagens ([06-servidores.md](06-servidores.md)). Os IDs são UUIDv7
gerados pela aplicação e correspondem aos tipos `UserId`, `GuildId`, `ChannelId` e `MessageId`
do `proto`.

```mermaid
erDiagram
    users ||--o{ guilds : "é dono (owner_id)"
    users ||--o{ guild_members : participa
    guilds ||--o{ guild_members : "tem (CASCADE)"
    guilds ||--o{ channels : "tem (CASCADE)"
    channels ||--o{ messages : "tem (CASCADE)"
    users |o--o{ messages : "escreve (SET NULL)"
    channels ||--o{ message_images : "tem (CASCADE)"
    messages |o--o{ message_images : "leva (CASCADE)"
    users |o--o{ message_images : "enviou (SET NULL)"
    message_images ||--o| message_image_files : "guarda (CASCADE)"
    guilds ||--o{ music_tracks : "tem (CASCADE)"
    users |o--o{ music_tracks : "enviou (SET NULL)"
    users ||--o{ refresh_tokens : "tem (CASCADE)"
    users |o--o{ retired_usernames : "usava (SET NULL)"
    users |o--o{ email_codes : "pede (CASCADE)"
    email_codes ||--o| pending_signups : "guarda (CASCADE)"

    users {
        UUID id PK
        TEXT username UK "2 a 32 caracteres"
        TEXT display_name "1 a 32 caracteres; até 64 nas contas antigas"
        TIMESTAMPTZ username_changed_at "nulo até a primeira troca"
        TEXT login UK "o nome de entrar, privado"
        TEXT email UK "confirmado; nulo até adicionar"
        TEXT password_hash "Argon2id"
        TEXT about "até 250 caracteres"
        UUID avatar_id UK "novo a cada troca; nulo sem foto"
        BYTEA avatar "JPEG de 256x256, gerado pelo servidor"
        TIMESTAMPTZ created_at
    }
    guilds {
        UUID id PK
        TEXT name "1 a 100 caracteres"
        UUID owner_id FK
        TIMESTAMPTZ created_at
    }
    guild_members {
        UUID guild_id PK,FK
        UUID user_id PK,FK
        TIMESTAMPTZ joined_at
    }
    channels {
        UUID id PK
        UUID guild_id FK
        TEXT name "1 a 100 caracteres"
        TEXT kind "text ou voice"
        INT position
        TIMESTAMPTZ created_at
    }
    refresh_tokens {
        UUID id PK
        UUID user_id FK
        UUID family_id "uma família por login"
        BYTEA token_hash UK "SHA-256 do token"
        TIMESTAMPTZ expires_at "365 dias parado"
        TIMESTAMPTZ used_at "preenchido na rotação"
        TIMESTAMPTZ revoked_at "logout ou reuso"
        TEXT device "o nome do aparelho"
        TIMESTAMPTZ created_at
    }
    email_codes {
        UUID id PK "o desafio, que volta com o código"
        TEXT purpose "signup, login, email ou reset"
        UUID user_id FK "nulo no cadastro"
        TEXT email "nulo se não há para quem mandar"
        TEXT limit_key "de quem é o limite de envios"
        BYTEA code_hash "HMAC; nulo num desafio de fachada"
        INT attempts "até 5 por envio"
        TIMESTAMPTZ created_at
        TIMESTAMPTZ sent_at
        TIMESTAMPTZ expires_at "10 min"
    }
    retired_usernames {
        TEXT username PK "o @ antigo, guardado para quem o usava"
        UUID user_id FK
        TIMESTAMPTZ free_at "30 dias depois da troca; nulo é nunca"
    }
    pending_signups {
        UUID code_id PK,FK
        TEXT login
        TEXT username
        TEXT display_name
        TEXT password_hash
    }
    music_tracks {
        UUID id PK
        UUID guild_id FK
        TEXT title "1 a 80 caracteres"
        TEXT artist "opcional"
        INT packets "a duração, em pacotes de 20 ms"
        BYTEA audio "Opus, até 9,6 MB"
        UUID created_by FK "nulo se a conta for apagada"
        TIMESTAMPTZ created_at
    }
    messages {
        UUID id PK
        UUID channel_id FK
        UUID author_id FK "nulo se o autor for apagado"
        TEXT content "1 a 4000 caracteres"
        TIMESTAMPTZ created_at
        TIMESTAMPTZ edited_at
    }
    message_images {
        UUID id PK
        UUID channel_id FK
        UUID uploader_id FK "nulo se a conta for apagada"
        UUID message_id FK "nulo até a mensagem ser enviada"
        SMALLINT position "a ordem na mensagem"
        INT width
        INT height
        INT bytes "o tamanho da imagem"
        INT stored "a imagem e a miniatura, para os tetos"
        TIMESTAMPTZ created_at
    }
    message_image_files {
        UUID image_id PK,FK
        BYTEA jpeg
        BYTEA thumb "lado de até 640 px"
    }
```

## Índices

| Índice | Para que serve |
| --- | --- |
| `guild_members_user_idx (user_id)` | Listar os servidores de um usuário |
| `channels_guild_idx (guild_id, position)` | Listar os canais de um servidor em ordem |
| `refresh_tokens_family_idx (family_id)` | Revogar a família inteira no logout ou no reuso |
| `refresh_tokens_user_idx (user_id)` | Sessões de um usuário |
| `users_email_key (lower(email))` | Um e-mail por conta, sem diferenciar maiúsculas, e a entrada por ele |
| `email_codes_user_idx (user_id)` | Apagar os códigos junto com a conta |
| `messages_channel_idx (channel_id, id DESC)` | Paginação `?before=<id>` do histórico. Funciona porque o UUIDv7 é ordenável por tempo |

## Observações

- Apagar um servidor (guild) apaga em cascata os membros, os canais e as mensagens. Apagar um
  usuário mantém as mensagens dele, com `author_id` nulo.
- Apagar o usuário dono de um servidor falha, porque `guilds.owner_id` não tem `ON DELETE`.
  Defina o comportamento na Fase 1 (transferir o servidor ou bloquear a exclusão).
- **Retenção:** o servidor apaga as mensagens com mais de `MESSAGE_TTL_DAYS` dias (padrão 30) na
  subida e a cada 6 h, em lotes de 1000, pelo tempo contido no próprio id (`retention.rs`).
- **Foto e banner de perfil:** ficam em `users.avatar` e `users.banner`, fora da linha (TOAST): nunca
  peça `SELECT *` de `users`. Só `GET /avatars/{id}` e `GET /banners/{id}` leem essas colunas ([ADR 0005](../adr/0005-foto-de-perfil-em-pixels.md)).
- **Imagens das mensagens:** saem com a mensagem, pelo CASCADE. A que nenhuma mensagem levou some depois de
  1 hora (`retention.rs`). O porquê do Postgres está no [ADR 0006](../adr/0006-imagens-das-mensagens-em-jpeg.md).
- **Backup:** o diário leva vazias as tabelas `music_tracks` e `message_image_files` (`deploy/wsl/backup.sh`).
- O fluxo dos refresh tokens está em [05-auth.md](05-auth.md).
