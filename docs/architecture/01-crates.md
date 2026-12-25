# Crates do workspace

O `proto` é o contrato: é o único crate compilado para os dois alvos, então uma mudança nele
quebra a compilação do lado que ficou para trás. O áudio nunca passa pelo `call-server`.

```mermaid
flowchart LR
    subgraph nativo["Alvo nativo (VM / localhost:3000)"]
        server["call-server<br/><i>server/</i><br/>axum · tokio · sqlx"]
        desktop["call-desktop<br/><i>desktop/</i><br/>iced · nexus-cliente"]
    end

    voice["call-voice<br/><i>crates/voice</i>"]

    subgraph shared["Nativo e wasm32"]
        proto["proto<br/><i>crates/proto</i><br/>serde · uuid · chrono"]
    end

    subgraph wasm["Alvo wasm32 (navegador / Tauri)"]
        web["web<br/><i>web/</i><br/>Leptos CSR · Trunk"]
        api["api-client<br/><i>crates/api-client</i><br/>reqwest sobre fetch"]
        core["call-core<br/><i>crates/core</i>"]
    end

    pg[("Postgres<br/>migrations/")]
    nx["Nexus SFU<br/>(ncfcj/nexus)"]

    server --> proto
    api --> proto
    core --> proto
    web --> api
    web --> core
    desktop --> api
    desktop --> core
    desktop --> voice

    web == "HTTP REST e WebSocket" ==> server
    server == "sqlx" ==> pg
    desktop == "HTTP REST e WebSocket" ==> server
    desktop == "mídia (WebRTC, UDP)" ==> nx
    server == "avisos e pedidos (HTTP)" ==> nx
```

Legenda: as setas finas são dependências no `Cargo.toml`, as grossas são chamadas em tempo de
execução. O Nexus é outro repositório (`ncfcj/nexus`), num contêiner à parte.

| Crate | Depende de | O que tem hoje |
| --- | --- | --- |
| `proto` | `serde`, `uuid`, `chrono` | Health, auth, servidores, canais e mensagens (DTOs e validação), erros, IDs tipados e envelope WS |
| `call-server` | `proto`, `axum`, `sqlx`, `tokio`, `argon2`, `jsonwebtoken` | `/health`, `/auth/*`, `/users/@me`, servidores, canais, convites e mensagens, WebSocket (`/ws`), CORS e migrations |
| `api-client` | `proto`, `reqwest`, `gloo-net` | Todas as rotas REST, refresh automático e o WebSocket |
| `call-core` | `proto` | `MessageLog`, `Typing`, `Backoff` e `ConnState` |
| `call-voice` | `call-core`, `nexus-cliente`, `ruopus`, `sonora` | A voz entre o dispositivo de som e o Nexus: eco e ruído, Opus, filas e mistura. É do app do PC e do Android |
| `web` | `api-client`, `call-core`, `leptos` | Login, servidores, canais, chat em tempo real e reconexão ([08-client.md](08-client.md)) |
