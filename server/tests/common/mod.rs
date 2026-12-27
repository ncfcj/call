//! Helpers dos testes de integração: monta o app e faz chamadas HTTP sem abrir socket.

#![allow(dead_code)] // cada arquivo de teste usa uma parte

use std::{
    future::Future,
    net::SocketAddr,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    extract::connect_info::MockConnectInfo,
    http::{Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use call_server::{
    mail::{Mail, Mailer},
    nexus::Nexus,
    routes,
    state::AppState,
    voice::RoomAdmin,
};
use hmac::{Hmac, KeyInit, Mac};
use http_body_util::BodyExt;
use proto::{ChannelId, UserId};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// O Nexus dos testes: os tokens e os avisos usam este segredo; nada chama a rede.
pub const NEXUS_URL: &str = "wss://nexus.exemplo/rtc";
pub const NEXUS_SEGREDO: &str = "segredo-do-nexus-com-mais-de-32-bytes";

const SECRET: &str = "segredo-de-teste-com-mais-de-32-bytes";

pub fn app(db: PgPool) -> Router {
    router(state(db))
}

pub fn router(state: AppState) -> Router {
    routes::router(state).layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 9))))
}

/// Nexus de mentira: guarda cada remoção (sala, identidade) em vez de chamar o `/call` dele.
#[derive(Default)]
pub struct FakeRooms {
    pub removed: Mutex<Vec<(String, String)>>,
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
}

/// Um serviço de e-mail de mentira: guarda cada e-mail, com o destinatário.
#[derive(Default)]
pub struct Inbox(Mutex<Vec<(String, Mail)>>);

impl Mailer for Inbox {
    fn send(
        &self,
        _id: Uuid,
        to: &str,
        mail: &Mail,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> {
        self.0.lock().unwrap().push((to.to_owned(), mail.clone()));
        Box::pin(async { Ok(()) })
    }
}

impl Inbox {
    /// Tira o próximo e-mail; o envio é em segundo plano, então espera por ele.
    pub async fn next(&self) -> (String, Mail) {
        let arrived = async {
            loop {
                let first = {
                    let mut mails = self.0.lock().unwrap();
                    (!mails.is_empty()).then(|| mails.remove(0))
                };
                match first {
                    Some(mail) => return mail,
                    None => tokio::time::sleep(Duration::from_millis(5)).await,
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(5), arrived).await.expect("nenhum e-mail")
    }

    /// O código do próximo e-mail, que precisa ser para `to`.
    pub async fn code(&self, to: &str) -> String {
        let (sent_to, mail) = self.next().await;
        assert_eq!(sent_to, to);
        match mail {
            Mail::SignupCode(c) | Mail::LoginCode(c) | Mail::EmailCode(c) | Mail::ResetCode(c) => c,
            other => panic!("esperava um código, veio {other:?}"),
        }
    }

    /// Nada chegou, nem o que estivesse a caminho.
    pub async fn assert_empty(&self) {
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert_eq!(*self.0.lock().unwrap(), []);
    }
}

/// O estado com o envio de e-mail ligado.
pub fn state_with_mail(db: PgPool) -> (AppState, Arc<Inbox>) {
    let inbox = Arc::new(Inbox::default());
    let mut state = state(db);
    state.mailer = Some(inbox.clone());
    (state, inbox)
}

/// O estado dos testes, sempre com o Nexus de mentira (nenhum teste chama a rede).
pub fn state(db: PgPool) -> AppState {
    state_with_rooms(db).0
}

pub fn state_with_rooms(db: PgPool) -> (AppState, Arc<FakeRooms>) {
    let nexus = Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes());
    let mut state = state_with_nexus(db, Some(nexus));
    let rooms = Arc::new(FakeRooms::default());
    state.rooms = rooms.clone();
    (state, rooms)
}

/// O estado com este Nexus (ou sem nenhum). A chamada privada acaba assim que a sala esvazia.
pub fn state_with_nexus(db: PgPool, nexus: Option<Nexus>) -> AppState {
    let mut state = AppState::new(db, SECRET, true, nexus, 30);
    state.empty_room_grace = Duration::ZERO;
    state
}

/// Um aviso do Nexus: `evento` é `entrou` ou `saiu`; `sala` é o canal e `identidade` o usuário.
pub fn notice(evento: &str, sala: &str, identidade: &str, participante: u64) -> Value {
    json!({
        "evento": evento,
        "sala": sala,
        "identidade": identidade,
        "participante": participante,
        "quando": 1,
    })
}

/// A assinatura que o Nexus põe num aviso: HMAC-SHA256 do corpo, em base64 url.
pub fn sign_notice(body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(NEXUS_SEGREDO.as_bytes()).unwrap();
    mac.update(body);
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// Manda um aviso assinado ao `/nexus/avisos`, como o Nexus manda.
pub async fn send_notice(app: &Router, body: &Value) -> StatusCode {
    let body = body.to_string();
    let req = Request::post("/nexus/avisos")
        .header("x-nexus-assinatura", sign_notice(body.as_bytes()))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap();
    app.clone().oneshot(req).await.unwrap().status()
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
