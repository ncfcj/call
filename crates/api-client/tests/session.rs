//! A sessão do `ApiClient` contra uma API falsa local: o access token fica guardado depois do
//! login, um 401 faz um refresh e repete a chamada uma vez, e um refresh recusado encerra a
//! sessão.

use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU16, AtomicUsize, Ordering},
    },
};

use api_client::{ApiClient, ApiError, Entry};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use proto::{
    ChangeEmailRequest, CodeSent, LoginRequest, ResetPasswordRequest, User, UserId,
    VerifyCodeRequest, auth::DEVICE_HEADER,
};
use serde_json::json;

/// O que a API falsa viu e como deve responder ao refresh.
#[derive(Default)]
struct Fake {
    refreshes: AtomicUsize,
    /// Status do refresh: 200 (padrão), 401 ou 500.
    refresh_status: AtomicU16,
    /// `Authorization` de cada `GET /users/@me/guilds`.
    seen_auth: Mutex<Vec<Option<String>>>,
    /// `Cookie` de cada refresh.
    seen_cookie: Mutex<Vec<Option<String>>>,
    /// O nome do aparelho em cada pedido: o caminho e o cabeçalho.
    seen_device: Mutex<Vec<(&'static str, Option<String>)>>,
}

impl Fake {
    fn saw_device(&self, path: &'static str, headers: &HeaderMap) {
        let name = headers.get(DEVICE_HEADER).map(|v| String::from_utf8(v.as_bytes().into()));
        self.seen_device.lock().unwrap().push((path, name.transpose().unwrap()));
    }
}

type Shared = Arc<Fake>;

fn auth_body(token: &str) -> serde_json::Value {
    let user = User {
        id: UserId(uuid::Uuid::nil()),
        username: "ana".into(),
        display_name: "Ana".into(),
        avatar: None,
        status: Default::default(),
    };
    json!({"access_token": token, "expires_in": 900, "user": user})
}

fn unauthorized() -> Response {
    (StatusCode::UNAUTHORIZED, Json(json!({"code": "unauthorized", "message": "sessão inválida"})))
        .into_response()
}

/// Com `two_factor`, a senha certa manda o código, como numa conta com e-mail.
async fn login(
    State(fake): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Response {
    fake.saw_device("login", &headers);
    if req.two_factor { (StatusCode::ACCEPTED, Json(sent())).into_response() } else { session() }
}

fn sent() -> CodeSent {
    CodeSent { challenge: uuid::Uuid::from_u128(7), email_hint: Some("an***@ex***.com".into()) }
}

/// O código certo é "123456", e a conta ainda não tem e-mail.
async fn verify(Json(req): Json<VerifyCodeRequest>) -> Response {
    assert_eq!(req.challenge, sent().challenge);
    if req.code != "123456" {
        let body = json!({"code": "invalid_code", "message": "código errado"});
        return (StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response();
    }
    let mut body = auth_body("novo");
    body["email_required"] = json!(true);
    ([(header::SET_COOKIE, "refresh_token=r2; Path=/auth")], Json(body)).into_response()
}

async fn change_email(Json(req): Json<ChangeEmailRequest>) -> Response {
    assert_eq!(req.email, "ana@exemplo.com");
    (StatusCode::ACCEPTED, Json(sent())).into_response()
}

fn session() -> Response {
    // "velho" faz o papel de um access token já vencido.
    let cookie = "refresh_token=r1; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=3600";
    ([(header::SET_COOKIE, cookie)], Json(auth_body("velho"))).into_response()
}

/// Como o servidor de verdade (`clear_refresh`): o cookie vazio, vencido, no mesmo caminho.
async fn logout() -> Response {
    let cookie = "refresh_token=; Path=/auth; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT";
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

async fn refresh(State(fake): State<Shared>, headers: HeaderMap) -> Response {
    fake.refreshes.fetch_add(1, Ordering::SeqCst);
    let cookie = headers.get(header::COOKIE).map(|v| v.to_str().unwrap().to_owned());
    fake.seen_cookie.lock().unwrap().push(cookie);
    match fake.refresh_status.load(Ordering::SeqCst) {
        0 | 200 => Json(auth_body("novo")).into_response(),
        401 => StatusCode::UNAUTHORIZED.into_response(),
        other => StatusCode::from_u16(other).unwrap().into_response(),
    }
}

/// Só aceita o token "novo".
async fn guilds(State(fake): State<Shared>, headers: HeaderMap) -> Response {
    let auth = headers.get(header::AUTHORIZATION).map(|v| v.to_str().unwrap().to_owned());
    fake.saw_device("guilds", &headers);
    fake.seen_auth.lock().unwrap().push(auth.clone());
    if auth.as_deref() == Some("Bearer novo") {
        Json(json!([])).into_response()
    } else {
        unauthorized()
    }
}

async fn start() -> (ApiClient, Shared) {
    let fake = Shared::default();
    let app = Router::new()
        .route("/auth/login", post(login))
        .route("/auth/verify", post(verify))
        .route("/auth/password/reset", post(async || session()))
        .route("/users/@me/email", put(change_email))
        .route("/users/@me/email/verify", post(async || Json(json!({"email": "ana@exemplo.com"}))))
        .route("/auth/refresh", post(refresh))
        .route("/auth/logout", post(logout))
        .route("/users/@me/guilds", get(guilds))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    (ApiClient::new(format!("http://{addr}")), fake)
}

#[tokio::test]
async fn refresh_cookie_survives_a_new_client() {
    let (api, fake) = start().await;
    assert_eq!(api.refresh_cookie(), None, "sem sessão, sem cookie");
    sign_in(&api).await;
    let saved = api.refresh_cookie().unwrap();
    assert_eq!(saved, "refresh_token=r1");

    // Como abrir o app de novo: um cliente novo com o cookie salvo.
    let reopened = ApiClient::new(api.base_url());
    reopened.restore_refresh_cookie(&saved);
    assert_eq!(reopened.refresh().await.unwrap().username, "ana");
    assert_eq!(fake.seen_cookie.lock().unwrap().clone(), [Some(saved)]);

    reopened.logout().await.unwrap();
    assert_eq!(reopened.refresh_cookie(), None, "o logout apaga o cookie");
}

async fn sign_in(api: &ApiClient) {
    match api.login(&password(false)).await.unwrap() {
        Entry::Open(user) => assert_eq!(user.username, "ana"),
        code @ Entry::Code(_) => panic!("esperava a sessão, veio {code:?}"),
    }
}

fn password(two_factor: bool) -> LoginRequest {
    LoginRequest { login: "ana".into(), password: "senha-forte-1".into(), two_factor }
}

#[tokio::test]
async fn the_code_opens_the_session_the_password_did_not() {
    let (api, _fake) = start().await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    api.on_session_change(move |cookie| log.lock().unwrap().push(cookie));

    assert_eq!(api.login(&password(true)).await.unwrap(), Entry::Code(sent()));
    assert!(!api.signed_in());
    assert!(seen.lock().unwrap().is_empty(), "sem sessão, nada para guardar");

    let challenge = sent().challenge;
    let wrong = VerifyCodeRequest { challenge, code: "000000".into() };
    assert_eq!(api.verify(&wrong).await.unwrap_err().to_string(), "código errado");
    assert!(!api.signed_in());

    let right = VerifyCodeRequest { challenge, code: "123456".into() };
    assert_eq!(api.verify(&right).await.unwrap().username, "ana");
    assert!(api.signed_in());
    assert_eq!(*seen.lock().unwrap(), [Some("refresh_token=r2".to_owned())]);

    // A resposta disse que falta o e-mail, até a pessoa confirmar um.
    assert!(api.email_required());
    let change = ChangeEmailRequest { email: "ana@exemplo.com".into(), password: String::new() };
    assert_eq!(api.change_email(&change).await.unwrap(), sent());
    assert!(api.email_required());
    let account = api.verify_email(&right).await.unwrap();
    assert_eq!(account.email.as_deref(), Some("ana@exemplo.com"));
    assert!(!api.email_required());
}

#[tokio::test]
async fn a_new_password_opens_the_session() {
    let (api, _fake) = start().await;
    let req = ResetPasswordRequest {
        challenge: sent().challenge,
        code: "12345678".into(),
        password: "senha-forte-2".into(),
    };
    assert_eq!(api.reset_password(&req).await.unwrap().username, "ana");
    assert_eq!(api.refresh_cookie().as_deref(), Some("refresh_token=r1"));
    assert!(!api.email_required());
}

#[tokio::test]
async fn the_device_name_goes_only_with_the_session() {
    let (api, fake) = start().await;
    let api = api.with_device("PC do João");
    sign_in(&api).await;
    let _ = api.my_guilds().await;
    let seen = fake.seen_device.lock().unwrap().clone();
    assert_eq!(seen[..2], [("login", Some("PC do João".to_owned())), ("guilds", None)]);
}

#[tokio::test]
async fn expired_access_token_is_refreshed_and_the_call_repeated_once() {
    let (api, fake) = start().await;
    sign_in(&api).await;

    assert!(api.my_guilds().await.unwrap().is_empty());
    assert_eq!(fake.refreshes.load(Ordering::SeqCst), 1);
    let seen = fake.seen_auth.lock().unwrap().clone();
    assert_eq!(seen, [Some("Bearer velho".to_owned()), Some("Bearer novo".to_owned())]);

    // O token novo fica guardado: a próxima chamada já vai com ele, sem refresh.
    api.my_guilds().await.unwrap();
    assert_eq!(fake.refreshes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn without_a_session_there_is_no_refresh() {
    let (api, fake) = start().await;
    let err = api.my_guilds().await.unwrap_err();
    assert!(err.is_unauthorized());
    assert_eq!(fake.refreshes.load(Ordering::SeqCst), 0);
    assert_eq!(fake.seen_auth.lock().unwrap().clone(), [None], "sem Authorization");
}

#[tokio::test]
async fn refused_refresh_ends_the_session() {
    let (api, fake) = start().await;
    sign_in(&api).await;
    fake.refresh_status.store(401, Ordering::SeqCst);

    let err = api.my_guilds().await.unwrap_err();
    assert!(err.is_unauthorized(), "{err:?}");
    // Sem token, a próxima chamada vai sem Authorization e não tenta outro refresh.
    let _ = api.my_guilds().await;
    assert_eq!(fake.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(fake.seen_auth.lock().unwrap().last().cloned().flatten(), None);
}

#[tokio::test]
async fn refresh_server_error_is_reported_as_is() {
    let (api, fake) = start().await;
    fake.refresh_status.store(500, Ordering::SeqCst);
    assert!(matches!(api.refresh().await, Err(ApiError::Status(500))));
    fake.refresh_status.store(200, Ordering::SeqCst);
    assert_eq!(api.refresh().await.unwrap().username, "ana");
}

#[tokio::test]
async fn api_errors_carry_the_server_message() {
    let (api, _fake) = start().await;
    match api.my_guilds().await {
        Err(ApiError::Api { status, body }) => {
            assert_eq!(status, 401);
            assert_eq!(body.message, "sessão inválida");
        }
        other => panic!("esperava ApiError::Api, veio {other:?}"),
    }
}

#[tokio::test]
async fn every_new_cookie_reaches_the_watcher_right_away() {
    let (api, fake) = start().await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    api.on_session_change(move |cookie| log.lock().unwrap().push(cookie));
    assert!(!api.signed_in());

    sign_in(&api).await;
    assert!(api.signed_in());
    let r1 = Some("refresh_token=r1".to_owned());
    assert_eq!(*seen.lock().unwrap(), std::slice::from_ref(&r1), "ao entrar");

    api.my_guilds().await.unwrap();
    assert_eq!(*seen.lock().unwrap(), [r1.clone(), r1.clone()], "ao renovar no meio de um pedido");

    api.logout().await.unwrap();
    assert_eq!(*seen.lock().unwrap(), [r1.clone(), r1, None], "ao sair");
    assert!(!api.signed_in());
    assert_eq!(fake.refreshes.load(Ordering::SeqCst), 1);
}

#[test]
fn debug_shows_the_address_and_no_secret() {
    let api = ApiClient::new("http://x");
    api.restore_refresh_cookie("refresh_token=segredo");
    let text = format!("{api:?}");
    assert!(text.contains("http://x"), "{text}");
    assert!(!text.contains("segredo"), "{text}");
}
