# Fluxos

## Subida do servidor

```mermaid
sequenceDiagram
    autonumber
    participant M as main()
    participant C as Config
    participant PG as Postgres
    participant R as routes::router
    participant L as TcpListener

    M->>M: dotenvy::dotenv() e tracing
    M->>C: Config::from_env()
    C-->>M: database_url, bind_addr, web_origins
    M->>PG: PgPoolOptions::connect (até 5 conexões, timeout de 10 s)
    M->>PG: sqlx::migrate!("../migrations").run()
    M->>R: router(AppState { db })
    R-->>M: Router com cors_layer() e TraceLayer
    M->>L: bind(bind_addr)
    M->>M: axum::serve(...) até o Ctrl+C (shutdown_signal)
```

Se faltar o `DATABASE_URL`, se o Postgres não responder ou se uma migration falhar, o processo
termina com erro antes de abrir a porta.

## `GET /health`

Usado para conferir se a API, o banco e o LiveKit estão de pé, e pelo monitor de fora (Better
Stack, `deploy/wsl/LEIA.md`, seção 7), que alerta quando a resposta não tem `"status":"ok"`. O
client não chama mais essa rota: o fluxo dele começa no refresh da sessão
([08-client.md](08-client.md)).

O LiveKit é conferido listando as salas (uma chamada autenticada, então pega também a chave
errada), com prazo de 3 s. A resposta fica guardada por 30 s, e quem chega durante uma conferência
espera por ela: o `/health` é público, e cada chamada de fora não vira uma chamada ao LiveKit.

```mermaid
sequenceDiagram
    participant C as Quem chama
    participant S as call-server
    participant H as health()
    participant PG as Postgres
    participant LK as LiveKit

    C->>S: GET /health
    S->>H: State(AppState)
    par
        H->>PG: SELECT 1
    and com mais de 30 s da última conferência
        H->>LK: ListRooms (prazo de 3 s)
    end
    alt banco e LiveKit respondem
        H-->>C: 200 {status: "ok", version, database: true, livekit: true}
    else algum fora
        H-->>C: 200 {status: "degraded", version, database, livekit}
    end
```
