//! As rotas de perfil do `ApiClient` contra uma API falsa local.

use std::sync::{Arc, Mutex};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{Request, State},
    response::{IntoResponse, Response},
};
use proto::{AvatarId, UserId};
use serde_json::json;
use uuid::Uuid;

/// Verbo, caminho e corpo de cada pedido.
type Seen = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

const USER: UserId = UserId(Uuid::from_u128(2));
const AVATAR: AvatarId = AvatarId(Uuid::from_u128(3));

async fn any(State(seen): State<Seen>, req: Request) -> Response {
    let (method, path) = (req.method().to_string(), req.uri().path().to_owned());
    let body = axum::body::to_bytes(req.into_body(), 1 << 16).await.unwrap().to_vec();
    seen.lock().unwrap().push((method.clone(), path.clone(), body));
    if path.starts_with("/avatars/") {
        return vec![7_u8, 8, 9].into_response();
    }
    let mut user = json!({"id": USER, "username": "ana", "display_name": "Ana"});
    if method != "DELETE" {
        user["avatar"] = json!(AVATAR);
    }
    if path.ends_with("/profile") {
        return Json(json!({"user": user, "about": "oi"})).into_response();
    }
    Json(user).into_response()
}

#[tokio::test]
async fn profile_routes_send_the_right_requests() {
    let seen = Seen::default();
    let app = Router::new().fallback(any).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));

    assert_eq!(api.set_avatar(vec![1, 2, 3]).await.unwrap().avatar, Some(AVATAR));
    assert_eq!(api.remove_avatar().await.unwrap().avatar, None);
    assert_eq!(api.avatar(AVATAR).await.unwrap(), [7, 8, 9]);
    assert_eq!(api.profile(USER).await.unwrap().about, "oi");
    assert_eq!(api.update_profile("oi".into()).await.unwrap().user.id, USER);

    let expected = [
        ("PUT", "/users/@me/avatar".to_owned(), vec![1, 2, 3]),
        ("DELETE", "/users/@me/avatar".to_owned(), vec![]),
        ("GET", format!("/avatars/{AVATAR}"), vec![]),
        ("GET", format!("/users/{USER}/profile"), vec![]),
        ("PATCH", "/users/@me/profile".to_owned(), br#"{"about":"oi"}"#.to_vec()),
    ];
    let seen = seen.lock().unwrap().clone();
    let seen: Vec<_> = seen.iter().map(|(m, p, b)| (m.as_str(), p.clone(), b.clone())).collect();
    assert_eq!(seen, expected);
}
