//! Testes de integração do token de voz.

mod common;

use axum::{Router, http::StatusCode};
use common::{LIVEKIT_KEY, LIVEKIT_SECRET, LIVEKIT_URL, app, call, invite_path, register};
use livekit_api::access_token::TokenVerifier;
use serde_json::{Value, json};
use sqlx::PgPool;

struct User {
    token: String,
    id: String,
}

async fn user(app: &Router, name: &str) -> User {
    let r = register(app, name).await;
    User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].as_str().unwrap().to_owned(),
    }
}

/// Servidor da ana, com os canais padrão. Devolve (texto, voz).
async fn guild(app: &Router, ana: &User) -> (Value, String, String) {
    let guild =
        call(app, "POST", "/guilds", Some(json!({"name": "Amigos"})), Some(&ana.token), None)
            .await
            .body;
    let uri = format!("/guilds/{}/channels", guild["id"].as_str().unwrap());
    let channels = call(app, "GET", &uri, None, Some(&ana.token), None).await.body;
    let id_of = |kind: &str| {
        channels.as_array().unwrap().iter().find(|c| c["kind"] == kind).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    (guild, id_of("text"), id_of("voice"))
}

fn token_uri(channel: &str) -> String {
    format!("/channels/{channel}/voice/token")
}

#[sqlx::test(migrations = "../migrations")]
async fn member_gets_a_token_for_the_voice_room(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let (_, _, voice) = guild(&app, &ana).await;

    let r = call(&app, "POST", &token_uri(&voice), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["url"], LIVEKIT_URL);
    assert_eq!(r.body["expires_in"], 300);

    let claims = TokenVerifier::with_api_key(LIVEKIT_KEY, LIVEKIT_SECRET)
        .verify(r.body["token"].as_str().unwrap())
        .expect("token assinado com a chave do LiveKit");
    assert_eq!(claims.sub, ana.id, "identidade = id do usuário");
    assert_eq!(claims.name, "Fulano", "nome de exibição");
    assert_eq!(claims.video.room, voice, "sala = id do canal");
    assert!(claims.video.room_join);
    assert!(claims.video.can_publish() && claims.video.can_subscribe());
    assert!(!claims.video.can_publish_data());
    assert_eq!(
        claims.video.can_publish_sources,
        ["microphone", "camera", "screen_share", "screen_share_audio"],
        "o microfone, a câmera, a tela e o som dela"
    );
    assert!(!claims.video.room_admin && !claims.video.room_create);
    assert_eq!(claims.exp - claims.nbf, 300);
    assert_eq!(claims.room_config.unwrap().max_participants, 10);
}

#[sqlx::test(migrations = "../migrations")]
async fn invite_member_also_gets_a_token(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let bia = user(&app, "bia").await;
    let (guild, _, voice) = guild(&app, &ana).await;
    let invite = invite_path(&app, &ana.token, &guild).await;
    call(&app, "POST", &invite, None, Some(&bia.token), None).await;

    let r = call(&app, "POST", &token_uri(&voice), None, Some(&bia.token), None).await;
    assert_eq!(r.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn token_is_refused_outside_voice_channels_of_my_guilds(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let eve = user(&app, "eve").await;
    let (_, text, voice) = guild(&app, &ana).await;

    let r = call(&app, "POST", &token_uri(&voice), None, Some(&eve.token), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "quem não é membro não vê o canal");

    let r = call(&app, "POST", &token_uri(&text), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "canal de texto não tem chamada");

    let r = call(&app, "POST", &token_uri(&voice), None, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

// O Nexus (a mídia própria em teste): o mesmo acesso do LiveKit, outro token.

const NEXUS_URL: &str = "wss://nexus.exemplo/rtc";
const NEXUS_SEGREDO: &str = "segredo-do-nexus-com-mais-de-32-bytes";

fn app_com_nexus(db: PgPool) -> Router {
    let mut state = common::state(db);
    state.nexus = Some(std::sync::Arc::new(call_server::nexus::Nexus::new(
        NEXUS_URL,
        NEXUS_SEGREDO.as_bytes(),
    )));
    common::router(state)
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_token_follows_the_voice_rules(db: PgPool) {
    let app = app_com_nexus(db);
    let ana = user(&app, "ana").await;
    let beto = user(&app, "beto").await;
    let (_, text, voice) = guild(&app, &ana).await;
    let uri = |c: &str| format!("/channels/{c}/voice/nexus-token");

    let r = call(&app, "POST", &uri(&voice), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["url"], NEXUS_URL);
    let mut validacao = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    validacao.required_spec_claims = ["exp".to_owned()].into();
    let p = jsonwebtoken::decode::<call_server::nexus::Permissao>(
        r.body["token"].as_str().unwrap(),
        &jsonwebtoken::DecodingKey::from_secret(NEXUS_SEGREDO.as_bytes()).unwrap(),
        &validacao,
    )
    .expect("token assinado com o segredo do Nexus")
    .claims;
    assert_eq!(p.sub, ana.id);
    assert_eq!(p.sala, voice);

    let r = call(&app, "POST", &uri(&text), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "canal de texto: {}", r.body);
    let r = call(&app, "POST", &uri(&voice), None, Some(&beto.token), None).await;
    assert!(r.status.is_client_error() && r.status != StatusCode::OK, "quem não é membro");
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_is_off_without_config(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let (_, _, voice) = guild(&app, &ana).await;
    let uri = format!("/channels/{voice}/voice/nexus-token");
    let r = call(&app, "POST", &uri, None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_notices_need_the_signature(db: PgPool) {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    let app = app_com_nexus(db);
    let corpo = r#"{"evento":"entrou","sala":"s","identidade":"42","quando":1}"#;
    let pedido = |assinatura: &str| {
        Request::post("/nexus/avisos")
            .header("x-nexus-assinatura", assinatura)
            .header("content-type", "application/json")
            .body(Body::from(corpo))
            .unwrap()
    };
    // HMAC-SHA256 de `corpo` com NEXUS_SEGREDO, em base64 url (o que o Nexus manda).
    let boa = "iUMUUCyPmVqCZi8jhY9vnVTJlqoQasKwl5U2p2Lxuwk";
    let r = app.clone().oneshot(pedido(boa)).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let r = app.clone().oneshot(pedido("AAAA")).await.unwrap();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
}

/// Um Nexus de mentira: devolve cada texto com "eco: " na frente e fecha quando recebe "fim".
async fn nexus_de_eco() -> String {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endereco = ouvinte.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = ouvinte.accept().await {
            tokio::spawn(async move {
                let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                while let Some(Ok(Message::Text(texto))) = ws.next().await {
                    if texto.as_str() == "fim" {
                        let _ = ws.close(None).await;
                        return;
                    }
                    ws.send(Message::text(format!("eco: {texto}"))).await.unwrap();
                }
            });
        }
    });
    format!("ws://{endereco}/rtc")
}

async fn servir_com_nexus(db: PgPool, interno: String) -> std::net::SocketAddr {
    let nexus = call_server::nexus::Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes());
    servir(db, nexus.com_interno(interno)).await
}

async fn servir(db: PgPool, nexus: call_server::nexus::Nexus) -> std::net::SocketAddr {
    let mut state = common::state(db);
    state.nexus = Some(std::sync::Arc::new(nexus));
    let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endereco = ouvinte.local_addr().unwrap();
    tokio::spawn(axum::serve(ouvinte, common::router(state)).into_future());
    endereco
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_goes_through_the_server(db: PgPool) {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let endereco = servir_com_nexus(db, nexus_de_eco().await).await;
    let (mut ws, _) =
        tokio_tungstenite::connect_async(format!("ws://{endereco}/nexus/rtc")).await.unwrap();
    let espera = std::time::Duration::from_secs(3);

    // Uma oferta grande (muitas faixas) também passa.
    let grande = "v".repeat(200 * 1024);
    for texto in ["{\"tipo\":\"entrar\"}", grande.as_str()] {
        ws.send(Message::text(texto)).await.unwrap();
        let volta = tokio::time::timeout(espera, ws.next()).await.unwrap().unwrap().unwrap();
        assert_eq!(volta, Message::text(format!("eco: {texto}")));
    }

    // O Nexus fecha: o app fica sabendo.
    ws.send(Message::text("fim")).await.unwrap();
    let fim = tokio::time::timeout(espera, ws.next()).await.unwrap();
    assert!(matches!(fim, Some(Ok(Message::Close(_))) | None), "{fim:?}");
}

/// A sinalização fica quieta durante a chamada; sem um ping, o túnel da Cloudflare fechava a
/// conexão e o app caía da chamada uns 2 minutos depois.
#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_pings_the_app_while_quiet(db: PgPool) {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let nexus = call_server::nexus::Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes())
        .com_interno(nexus_de_eco().await)
        .com_ping(std::time::Duration::from_millis(100));
    let endereco = servir(db, nexus).await;
    let (mut ws, _) =
        tokio_tungstenite::connect_async(format!("ws://{endereco}/nexus/rtc")).await.unwrap();
    let espera = std::time::Duration::from_secs(3);

    // Sem nada mandar, chegam pings seguidos.
    for _ in 0..2 {
        let m = tokio::time::timeout(espera, ws.next()).await.unwrap().unwrap().unwrap();
        assert!(matches!(m, Message::Ping(_)), "{m:?}");
    }

    // E a sinalização continua passando entre eles.
    ws.send(Message::text("oi")).await.unwrap();
    let eco = tokio::time::timeout(espera, async {
        loop {
            match ws.next().await.unwrap().unwrap() {
                Message::Ping(_) => continue,
                outra => return outra,
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(eco, Message::text("eco: oi"));
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_is_503_when_the_nexus_is_down(db: PgPool) {
    // Uma porta que acabou de ficar livre: ninguém atende.
    let livre = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
    let endereco = servir_com_nexus(db, format!("ws://{livre}/rtc")).await;
    let erro =
        tokio_tungstenite::connect_async(format!("ws://{endereco}/nexus/rtc")).await.unwrap_err();
    let tokio_tungstenite::tungstenite::Error::Http(resposta) = erro else { panic!("{erro:?}") };
    assert_eq!(resposta.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_is_off_without_config(db: PgPool) {
    let r = call(&app(db), "GET", "/nexus/rtc", None, None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_needs_a_websocket(db: PgPool) {
    let r = call(&app_com_nexus(db), "GET", "/nexus/rtc", None, None, None).await;
    assert!(r.status.is_client_error(), "{}", r.status);
}
