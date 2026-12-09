//! Helpers dos testes de integração: monta o app e faz chamadas HTTP sem abrir socket.

#![allow(dead_code)] // cada arquivo de teste usa uma parte

use std::{
    future::Future,
    net::SocketAddr,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use axum::{
    Router,
    body::Body,
    extract::connect_info::MockConnectInfo,
    http::{HeaderValue, Request, StatusCode, header},
};
use call_server::{
    routes,
    state::AppState,
    voice::{LiveKit, RoomAdmin},
};
use http_body_util::BodyExt;
use proto::{ChannelId, UserId};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

/// Origem aceita no upgrade do WebSocket nos testes.
pub const WEB_ORIGIN: &str = "http://localhost:8080";

/// Chaves do `livekit-server --dev` (as mesmas do docker compose).
pub const LIVEKIT_URL: &str = "ws://localhost:7880";
pub const LIVEKIT_KEY: &str = "devkey";
pub const LIVEKIT_SECRET: &str = "secret";

const SECRET: &str = "segredo-de-teste-com-mais-de-32-bytes";

pub fn app(db: PgPool) -> Router {
    router(state(db))
}

pub fn router(state: AppState) -> Router {
    routes::router(state).layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 9))))
}

/// LiveKit de mentira: guarda cada remoção (sala, identidade) em vez de chamar a API.
#[derive(Default)]
pub struct FakeRooms {
    pub removed: Mutex<Vec<(String, String)>>,
    /// Liga para o `ping` falhar, como um LiveKit fora do ar.
    pub down: AtomicBool,
    /// Quantas vezes o `ping` foi chamado.
    pub pings: Mutex<u32>,
}

impl FakeRooms {
    pub fn removed(&self) -> Vec<(String, String)> {
        self.removed.lock().unwrap().clone()
    }
}

impl RoomAdmin for FakeRooms {
    fn remove(
        &self,
        channel: ChannelId,
        user: UserId,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> {
        self.removed.lock().unwrap().push((channel.to_string(), user.to_string()));
        Box::pin(async { Ok(()) })
    }

    fn ping(&self) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> {
        *self.pings.lock().unwrap() += 1;
        let down = self.down.load(Ordering::Relaxed);
        Box::pin(async move { if down { anyhow::bail!("fora do ar") } else { Ok(()) } })
    }
}

/// O estado dos testes, sempre com o LiveKit de mentira (nenhum teste chama a rede).
pub fn state(db: PgPool) -> AppState {
    state_with_rooms(db).0
}

pub fn state_with_rooms(db: PgPool) -> (AppState, Arc<FakeRooms>) {
    let mut state = AppState::new(
        db,
        SECRET,
        true,
        vec![HeaderValue::from_static(WEB_ORIGIN)],
        LiveKit::new(LIVEKIT_URL, LIVEKIT_KEY, LIVEKIT_SECRET),
        30,
    );
    let rooms = Arc::new(FakeRooms::default());
    state.rooms = rooms.clone();
    (state, rooms)
}

pub struct Reply {
    pub status: StatusCode,
    /// Valor do cookie `refresh_token` no `Set-Cookie`, se houver (vazio quando é apagado).
    pub refresh_cookie: Option<String>,
    pub set_cookie: Option<String>,
    pub body: Value,
}

pub async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    bearer: Option<&str>,
    refresh_cookie: Option<&str>,
) -> Reply {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(token) = bearer {
        req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(value) = refresh_cookie {
        req = req.header(header::COOKIE, format!("refresh_token={value}"));
    }
    let req = match body {
        Some(json) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json.to_string()))
            .unwrap(),
        None => req.body(Body::empty()).unwrap(),
    };

    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let set_cookie = res.headers().get(header::SET_COOKIE).map(|v| v.to_str().unwrap().to_owned());
    let refresh_cookie = set_cookie.as_deref().and_then(|c| {
        c.strip_prefix("refresh_token=").map(|rest| rest.split(';').next().unwrap().to_owned())
    });
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body = if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap() };
    Reply { status, refresh_cookie, set_cookie, body }
}

/// Um convite de 7 dias e sem limite de entradas, gerado por `token` (o dono ou um moderador).
/// Devolve o caminho `/invites/{code}` para entrar no servidor.
pub async fn invite_path(app: &Router, token: &str, guild: &Value) -> String {
    let uri = format!("/guilds/{}/invites", guild["id"].as_str().unwrap());
    let r = call(app, "POST", &uri, Some(json!({"expires_in": "7d"})), Some(token), None).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    format!("/invites/{}", r.body["code"].as_str().unwrap())
}

/// Cadastra `username` (o nome público) com o login `login_{username}`.
pub async fn register(app: &Router, username: &str) -> Reply {
    let body = json!({
        "login": format!("login_{}", username.trim()),
        "username": username,
        "display_name": "Fulano",
        "password": "senha-forte-1",
    });
    call(app, "POST", "/auth/register", Some(body), None, None).await
}
