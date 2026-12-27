# Autenticação

Usada pelos apps do Windows e do Android, pela mesma API (`crates/api-client`).

- **Access token:** JWT HS256 válido por 15 min, com `sub` = id do usuário e `sid` = a sessão. Vai no corpo da
  resposta e volta como `Authorization: Bearer`.
- **Refresh token:** 256 bits aleatórios, válido por 365 dias a partir do último uso, num cookie `HttpOnly`, `SameSite=Lax`
  e `Path=/auth`. O banco guarda só o SHA-256 dele. Os apps gravam cada cookie novo antes de usar a
  sessão que veio com ele (`ApiClient::on_session_change`).
- **Fim da sessão:** só ao sair da conta, no reuso de um token (roubo) ou com 365 dias sem abrir o
  app. O `retention.rs` apaga os tokens que há mais de 30 dias não servem para nada.
- **Senha:** Argon2id, executado fora do runtime async (`spawn_blocking`).
- **E-mail:** só entra na conta depois de confirmado. A conta que tem um pede um código a cada entrada
  nova; a que não tem entra com a senha, e o app exige adicionar um. Só o dono vê o próprio e-mail.
- **Envio ligado ou não:** sem `RESEND_API_KEY` nem `EMAIL_MODE=log`, o servidor não pede e-mail nem
  código ([ADR 0004](../adr/0004-email-pelo-resend.md)).

## Módulos do servidor

```mermaid
classDiagram
    direction LR

    class routes_auth {
        <<handlers>>
        +register(Json~RegisterRequest~)
        +login(Json~LoginRequest~)
        +refresh(CookieJar)
        +logout(CookieJar)
    }
    class routes_users {
        <<handlers>>
        +me(AuthUser) Json~User~
        +find_user(db, UserId) Option~User~
    }
    class password {
        <<module>>
        +hash(String) String
        +verify(String, Option~String~) bool
    }
    class JwtKeys {
        +new(secret) JwtKeys
        +issue(UserId, session) String
        +verify(token) Option~Access~
    }
    class refresh {
        <<module>>
        +start_session(db, UserId) Issued
        +rotate(db, key, token) Rotation
        +end_session(db, token) Option~Uuid~
        +is_active(db, session) bool
    }
    class cookie {
        <<module>>
        +set_refresh(jar, token, secure)
        +clear_refresh(jar)
        +read_refresh(jar)
    }
    class AuthUser {
        <<extractor>>
        +UserId 0
    }
    class AppError {
        <<enumeration>>
        Validation
        UsernameTaken
        InvalidCredentials
        Unauthorized
        NotFound
        Internal
    }
    class AppState {
        +PgPool db
        +Arc~JwtKeys~ jwt
        +bool cookie_secure
    }

    routes_auth ..> password
    routes_auth ..> refresh
    routes_auth ..> cookie
    routes_auth ..> JwtKeys : issue
    routes_auth ..> routes_users : find_user
    routes_users ..> AuthUser
    AuthUser ..> JwtKeys : verify
    AuthUser ..> AppState
    AppState --> JwtKeys
    routes_auth ..> AppError
    AuthUser ..> AppError : Unauthorized
```

O `AppError` vira uma resposta `proto::ErrorResponse { code, message }`. Os erros internos vão
para o log, e o client recebe só "erro interno do servidor".

## Cadastro e login sem e-mail

Vale num servidor que não manda e-mails, e na entrada de uma conta que ainda não tem um.

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant A as routes::auth
    participant P as password (Argon2)
    participant DB as Postgres

    alt register
        C->>A: POST /auth/register {username, display_name, password}
        A->>A: normalize_username + validate_* (proto)
        A->>P: hash(password)
        A->>DB: INSERT users
        Note over A,DB: violação de UNIQUE → 409 username_taken
    else login
        C->>A: POST /auth/login {username, password}
        A->>DB: SELECT users WHERE username
        A->>P: verify(password, hash ou None)
        Note over A,P: sem usuário, compara com um hash fictício<br/>(mesmo tempo de resposta) → 401 invalid_credentials
    end
    A->>DB: INSERT refresh_tokens (família nova)
    A-->>C: 201/200 {access_token, expires_in, user}<br/>Set-Cookie: refresh_token=...
```

## O código por e-mail

Quatro pedidos usam o mesmo mecanismo (`auth/code.rs`): cadastro, entrada, e-mail novo e senha esquecida.
Os módulos são `routes/auth.rs` (sem sessão), `routes/account.rs` (com sessão) e `mail.rs` (o texto e o
envio).

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant A as routes::auth
    participant K as auth::code
    participant M as mail (Resend)

    C->>A: POST /auth/login {login, password, two_factor: true}
    A->>A: confere a senha
    A->>K: abre o desafio (guarda só o HMAC)
    K-)M: manda o código, sem segurar a resposta
    A-->>C: 202 {challenge, email mascarado}
    C->>A: POST /auth/verify {challenge, code}
    A->>K: confere, conta a tentativa e gasta o desafio
    A-->>C: 200 {access_token, user}<br/>Set-Cookie: refresh_token=...
```

- O código tem 6 algarismos (8 na senha esquecida, que não prova nada antes), vale 10 min, aceita 5
  tentativas e serve uma vez só. Dá para pedir outro de 60 em 60 s.
- Os envios e as tentativas têm limite por conta, por endereço e por IP (`limit.rs`).
- O cadastro espera em `pending_signups`: a conta nasce com o código, e o nome pode ser tomado antes.
- A resposta não conta se um e-mail tem conta. No cadastro com o e-mail de outra pessoa, ela é a mesma, e o
  dono do e-mail recebe um aviso no lugar do código. Na senha esquecida, a conta que não existe recebe um
  desafio de fachada, que nenhum código resolve.
- Trocar a senha encerra as outras sessões. Trocar o e-mail avisa o endereço antigo.

## Refresh com rotação e detecção de reuso

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant A as routes::auth::refresh
    participant DB as Postgres

    C->>A: POST /auth/refresh (Cookie: refresh_token)
    A->>DB: tranca a família e lê o token
    alt não existe ou expirado
        A-->>C: 401 unauthorized
    else usado, e o sucessor ainda não: a resposta se perdeu
        Note over A: até 2 min, devolve o mesmo sucessor;<br/>depois, revoga o sucessor e emite outro
        A-->>C: 200 {access_token, ...}<br/>Set-Cookie: refresh_token=sucessor
    else usado há menos de 2 min, com o sucessor também usado
        A-->>C: 401 unauthorized, sem revogar
    else revogado, ou usado há mais tempo com o sucessor também usado
        Note over A,DB: token velho voltou: possível roubo
        A->>DB: UPDATE revoked_at em toda a família
        A-->>C: 401 unauthorized
    else válido
        A->>DB: UPDATE used_at = now()
        A->>DB: INSERT token novo na mesma família
        A-->>C: 200 {access_token, ...}<br/>Set-Cookie: refresh_token=novo
    end
```

## Estados de um refresh token

```mermaid
stateDiagram-v2
    [*] --> Ativo: login, cadastro ou rotação
    Ativo --> Usado: refresh (emite o próximo)
    Ativo --> Revogado: logout ou reuso na família
    Ativo --> Expirado: 365 dias
    Usado --> Revogado: reapresentado depois de 2 min, com o sucessor já usado
    Revogado --> [*]
    Expirado --> [*]
```
