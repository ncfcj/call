//! As rotas de perfil do `ApiClient` contra uma API falsa local.

use std::sync::{Arc, Mutex};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{Request, State},
    response::{IntoResponse, Response},
};
use proto::{
    AvatarId, ChangeDisplayNameRequest, ChangeLoginRequest, ChangeUsernameRequest, ProfileDetails,
    Status, UserId,
};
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
    if path.starts_with("/avatars/") || path.starts_with("/banners/") {
        return vec![7_u8, 8, 9].into_response();
    }
    let mut user = json!({"id": USER, "username": "ana", "display_name": "Ana"});
    if method != "DELETE" {
        user["avatar"] = json!(AVATAR);
    }
    if path.ends_with("/profile") || path.ends_with("/banner") {
        let profile = json!({
            "user": user, "about": "oi", "games": ["Hades"], "steam": "ana_s",
            "since": "2026-01-02T03:04:05Z",
        });
        return Json(profile).into_response();
    }
    if path.ends_with("/login") {
        return Json(json!({"login": "nova", "email": null})).into_response();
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
    assert_eq!(api.set_banner(vec![4, 5]).await.unwrap().user.id, USER);
    assert_eq!(api.remove_banner().await.unwrap().banner, None);
    assert_eq!(api.banner(AVATAR).await.unwrap(), [7, 8, 9]);
    let details =
        ProfileDetails { about: "oi".into(), games: vec!["Hades".into()], steam: "ana_s".into() };
    assert_eq!(api.profile(USER).await.unwrap().details, details);
    assert_eq!(api.update_profile(&details).await.unwrap().user.id, USER);
    assert_eq!(api.set_status(Status::Busy).await.unwrap().id, USER);

    let name = ChangeDisplayNameRequest { display_name: "Ana".into() };
    assert_eq!(api.change_display_name(&name).await.unwrap().id, USER);
    let username = ChangeUsernameRequest { username: "ana".into(), password: "p".into() };
    assert_eq!(api.change_username(&username).await.unwrap().id, USER);
    let login = ChangeLoginRequest { login: "nova".into(), password: "p".into() };
    assert_eq!(api.change_login(&login).await.unwrap().login, "nova");

    let expected = [
        ("PUT", "/users/@me/avatar".to_owned(), vec![1, 2, 3]),
        ("DELETE", "/users/@me/avatar".to_owned(), vec![]),
        ("GET", format!("/avatars/{AVATAR}"), vec![]),
        ("PUT", "/users/@me/banner".to_owned(), vec![4, 5]),
        ("DELETE", "/users/@me/banner".to_owned(), vec![]),
        ("GET", format!("/banners/{AVATAR}"), vec![]),
        ("GET", format!("/users/{USER}/profile"), vec![]),
        (
            "PATCH",
            "/users/@me/profile".to_owned(),
            br#"{"about":"oi","games":["Hades"],"steam":"ana_s"}"#.to_vec(),
        ),
        ("PUT", "/users/@me/status".to_owned(), br#"{"status":"busy"}"#.to_vec()),
        ("PUT", "/users/@me/display-name".to_owned(), br#"{"display_name":"Ana"}"#.to_vec()),
        ("PUT", "/users/@me/username".to_owned(), br#"{"username":"ana","password":"p"}"#.to_vec()),
        ("PUT", "/users/@me/login".to_owned(), br#"{"login":"nova","password":"p"}"#.to_vec()),
    ];
    let seen = seen.lock().unwrap().clone();
    let seen: Vec<_> = seen.iter().map(|(m, p, b)| (m.as_str(), p.clone(), b.clone())).collect();
    assert_eq!(seen, expected);
}
