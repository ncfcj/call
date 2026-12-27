# Crates do workspace

O `proto` é o contrato entre o servidor e os apps, então uma mudança incompatível nele
quebra a compilação do lado que ficou para trás. O áudio nunca passa pelo `call-server`.

```mermaid
flowchart LR
    subgraph nativo["Alvo nativo (VM / localhost:3000)"]
        server["call-server<br/><i>server/</i><br/>axum · tokio · sqlx"]
        desktop["call-desktop<br/><i>desktop/</i><br/>iced · nexus-cliente"]
    end

    subgraph android["Android"]
        mobile["call-mobile<br/><i>crates/mobile</i><br/>UniFFI, para o Kotlin"]
    end

    subgraph shared["Crates comuns"]
        proto["proto<br/><i>crates/proto</i><br/>serde · uuid · chrono"]
        api["api-client<br/><i>crates/api-client</i><br/>reqwest · tokio-tungstenite"]
        core["call-core<br/><i>crates/core</i>"]
        voice["call-voice<br/><i>crates/voice</i>"]
    end

    pg[("Postgres<br/>migrations/")]
    nx["Nexus SFU<br/>(ncfcj/nexus)"]

    server --> proto
    api --> proto
    core --> proto
    voice --> proto
    desktop --> api
    desktop --> core
    desktop --> voice
    mobile --> api
    mobile --> core
    mobile --> voice

    server == "sqlx" ==> pg
    desktop == "HTTP REST e WebSocket" ==> server
    mobile == "HTTP REST e WebSocket" ==> server
    desktop == "mídia (WebRTC, UDP)" ==> nx
    mobile == "mídia (WebRTC, UDP)" ==> nx
    server == "avisos e pedidos (HTTP)" ==> nx
```

Legenda: as setas finas são dependências no `Cargo.toml`, as grossas são chamadas em tempo de
execução. O Nexus é outro repositório (`ncfcj/nexus`), num contêiner à parte.

| Crate | Depende de | O que tem hoje |
| --- | --- | --- |
| `proto` | `serde`, `uuid`, `chrono` | Health, auth, servidores, canais e mensagens (DTOs e validação), erros, IDs tipados e envelope WS |
| `call-server` | `proto`, `axum`, `sqlx`, `tokio`, `argon2`, `jsonwebtoken` | `/health`, `/auth/*`, `/users/@me`, os e-mails de código, servidores, canais, convites e mensagens, WebSocket (`/ws`) e migrations |
| `api-client` | `proto`, `reqwest`, `tokio-tungstenite` | Todas as rotas REST, refresh automático e o WebSocket |
| `call-core` | `proto` | `MessageLog`, `Typing`, `Backoff` e `ConnState` |
| `call-voice` | `proto`, `call-core`, `nexus-cliente`, `ruopus`, `sonora` | A voz entre o dispositivo de som e o Nexus: eco e ruído, Opus, filas, mistura e o codec das músicas. É do app do PC e do Android |
| `call-mobile` | `api-client`, `call-core`, `call-voice`, `uniffi` | O miolo do app Android: sessão, conexão, chamadas e estado, entregues ao Kotlin |
