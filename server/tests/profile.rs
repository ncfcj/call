//! Testes de integração do perfil: a foto, o "sobre" e quem pode ver.

mod common;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use call_server::state::AppState;
use common::{Reply, call, invite_path, register, router, state};
use http_body_util::BodyExt;
use proto::{
    UserId,
    profile::{
        ABOUT_MAX, AVATAR_BYTES, AVATAR_SIDE, BANNER_BYTES, BANNER_HEIGHT, BANNER_WIDTH, GAME_MAX,
        STEAM_MAX,
    },
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

struct User {
    token: String,
    id: String,
}

struct Server {
    app: Router,
    state: AppState,
}

impl Server {
    fn new(db: PgPool) -> Self {
        let state = state(db);
        Self { app: router(state.clone()), state }
    }

    async fn user(&self, name: &str) -> User {
        let r = register(&self.app, name).await;
        assert_eq!(r.status, StatusCode::CREATED);
        User {
            token: r.body["access_token"].as_str().unwrap().to_owned(),
            id: r.body["user"]["id"].as_str().unwrap().to_owned(),
        }
    }

    async fn send(&self, u: &User, method: &str, uri: &str, body: Option<Value>) -> Reply {
        call(&self.app, method, uri, body, Some(&u.token), None).await
    }

    /// Uma chamada com corpo bruto, com ou sem login.
    async fn raw(
        &self,
        u: Option<&User>,
        method: &str,
        uri: &str,
        body: Vec<u8>,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(u) = u {
            req = req.header(header::AUTHORIZATION, format!("Bearer {}", u.token));
        }
        let res = self.app.clone().oneshot(req.body(Body::from(body)).unwrap()).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        (status, headers, res.into_body().collect().await.unwrap().to_bytes().to_vec())
    }

    /// Troca a foto de `u` e devolve o endereço da nova.
    async fn set_avatar(&self, u: &User, pixels: Vec<u8>) -> String {
        let (status, _, body) = self.raw(Some(u), "PUT", "/users/@me/avatar", pixels).await;
        assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
        let user: Value = serde_json::from_slice(&body).unwrap();
        format!("/avatars/{}", user["avatar"].as_str().unwrap())
    }

    /// O que `u` recebe ao baixar a foto e ao abrir o perfil de `of`.
    async fn sees(&self, u: &User, photo: &str, of: &User) -> (StatusCode, StatusCode) {
        let profile = format!("/users/{}/profile", of.id);
        (
            self.raw(Some(u), "GET", photo, vec![]).await.0,
            self.send(u, "GET", &profile, None).await.status,
        )
    }
}

const SEES: (StatusCode, StatusCode) = (StatusCode::OK, StatusCode::OK);
const BLIND: (StatusCode, StatusCode) = (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND);

fn color(rgb: [u8; 3]) -> Vec<u8> {
    rgb.repeat((AVATAR_SIDE * AVATAR_SIDE) as usize)
}

#[sqlx::test(migrations = "../migrations")]
async fn the_photo_others_download_is_a_jpeg_made_by_the_server(db: PgPool) {
    let s = Server::new(db);
    let ana = s.user("ana").await;

    let first = s.set_avatar(&ana, color([200, 40, 10])).await;
    let (status, headers, jpeg) = s.raw(Some(&ana), "GET", &first, vec![]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "image/jpeg");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(headers[header::CONTENT_DISPOSITION], "attachment");
    assert_eq!(headers[header::CONTENT_SECURITY_POLICY], "sandbox");
    let image = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).unwrap();
    assert_eq!((image.width(), image.height()), (AVATAR_SIDE, AVATAR_SIDE));
    let [r, g, b] = image.to_rgb8().get_pixel(128, 128).0;
    assert!(r.abs_diff(200) < 6 && g.abs_diff(40) < 6 && b.abs_diff(10) < 6, "{r} {g} {b}");

    // Trocar dá outro endereço, e o antigo some; tirar volta às iniciais.
    let second = s.set_avatar(&ana, color([0, 0, 0])).await;
    assert_ne!(first, second);
    assert_eq!(s.raw(Some(&ana), "GET", &first, vec![]).await.0, StatusCode::NOT_FOUND);
    let me = s.send(&ana, "GET", "/users/@me", None).await.body;
    assert_eq!(format!("/avatars/{}", me["avatar"].as_str().unwrap()), second);
    let r = s.send(&ana, "DELETE", "/users/@me/avatar", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.body.get("avatar").is_none(), "{}", r.body);
    assert_eq!(s.raw(Some(&ana), "GET", &second, vec![]).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_exact_pixels_are_accepted(db: PgPool) {
    let s = Server::new(db);
    let ana = s.user("ana").await;
    let put = |body: Vec<u8>| s.raw(Some(&ana), "PUT", "/users/@me/avatar", body);

    let (short, long) = (vec![0; AVATAR_BYTES - 1], vec![0; AVATAR_BYTES + 1]);
    for body in [vec![], b"<svg onload=alert(1)>".to_vec(), short, long] {
        let size = body.len();
        assert_eq!(put(body).await.0, StatusCode::UNPROCESSABLE_ENTITY, "{size} bytes");
    }

    // Um arquivo hostil do tamanho certo vira só uma foto feia: nada dele chega aos outros.
    let mut hostile = b"MZ<script>alert(1)</script>".to_vec();
    hostile.resize(AVATAR_BYTES, 0x41);
    let photo = s.set_avatar(&ana, hostile).await;
    let (_, _, jpeg) = s.raw(Some(&ana), "GET", &photo, vec![]).await;
    assert!(jpeg.starts_with(&[0xff, 0xd8, 0xff]));
    assert!(!jpeg.windows(8).any(|w| w == b"<script>" || w == b"AAAAAAAA"));
}

#[sqlx::test(migrations = "../migrations")]
async fn every_route_needs_a_login(db: PgPool) {
    let s = Server::new(db);
    let ana = s.user("ana").await;
    let photo = s.set_avatar(&ana, color([1, 2, 3])).await;
    let profile = format!("/users/{}/profile", ana.id);
    for (method, uri) in [
        ("PUT", "/users/@me/avatar"),
        ("DELETE", "/users/@me/avatar"),
        ("PATCH", "/users/@me/profile"),
        ("PUT", "/users/@me/status"),
        ("PUT", "/users/@me/banner"),
        ("DELETE", "/users/@me/banner"),
        ("GET", "/banners/00000000-0000-0000-0000-000000000000"),
        ("GET", photo.as_str()),
        ("GET", profile.as_str()),
    ] {
        let status = s.raw(None, method, uri, vec![]).await.0;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn too_many_changes_have_to_wait(db: PgPool) {
    let s = Server::new(db);
    let ana = s.user("ana").await;
    for _ in 0..10 {
        s.set_avatar(&ana, color([9, 9, 9])).await;
    }
    let pixels = color([9, 9, 9]);
    let (status, ..) = s.raw(Some(&ana), "PUT", "/users/@me/avatar", pixels).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrations = "../migrations")]
async fn an_upload_waits_for_a_free_slot(db: PgPool) {
    let s = Server::new(db);
    let ana = s.user("ana").await;
    let slots = s.state.picture_uploads.clone();
    let all = u32::try_from(slots.available_permits()).unwrap();
    let busy = slots.acquire_many(all).await.unwrap();
    let mut upload = std::pin::pin!(s.set_avatar(&ana, color([1, 2, 3])));
    let soon = std::time::Duration::from_millis(200);
    assert!(tokio::time::timeout(soon, &mut upload).await.is_err(), "sem vaga, espera");
    drop(busy);
    upload.await;
    assert_eq!(slots.available_permits(), all as usize, "a vaga volta");
}

#[sqlx::test(migrations = "../migrations")]
async fn a_shared_server_opens_the_profile(db: PgPool) {
    let s = Server::new(db);
    let (ana, bia) = (s.user("ana").await, s.user("bia").await);
    let photo = s.set_avatar(&ana, color([1, 2, 3])).await;
    assert_eq!(s.sees(&ana, &photo, &ana).await, SEES);
    assert_eq!(s.sees(&bia, &photo, &ana).await, BLIND);

    let guild = s.send(&ana, "POST", "/guilds", Some(json!({"name": "A"}))).await.body;
    let invite = invite_path(&s.app, &ana.token, &guild).await;
    assert_eq!(s.send(&bia, "POST", &invite, None).await.status, StatusCode::OK);
    assert_eq!(s.sees(&bia, &photo, &ana).await, SEES);

    // A foto vem em quem o app já lista: membros e autores das mensagens.
    let id = guild["id"].as_str().unwrap();
    let members = s.send(&bia, "GET", &format!("/guilds/{id}/members"), None).await.body;
    let of_ana = members.as_array().unwrap().iter().find(|m| m["user"]["id"] == ana.id.as_str());
    let avatar = of_ana.unwrap()["user"]["avatar"].clone();
    assert_eq!(format!("/avatars/{}", avatar.as_str().unwrap()), photo);
    let channels = s.send(&ana, "GET", &format!("/guilds/{id}/channels"), None).await.body;
    let text = channels.as_array().unwrap().iter().find(|c| c["kind"] == "text").unwrap();
    let messages = format!("/channels/{}/messages", text["id"].as_str().unwrap());
    let sent = s.send(&ana, "POST", &messages, Some(json!({"content": "oi"}))).await.body;
    assert_eq!(sent["author"]["avatar"], avatar);
    assert_eq!(s.send(&bia, "GET", &messages, None).await.body[0]["author"]["avatar"], avatar);

    // Quem saiu deixa de ver.
    let leave = format!("/guilds/{id}/members/@me");
    assert_eq!(s.send(&bia, "DELETE", &leave, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(s.sees(&bia, &photo, &ana).await, BLIND);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_friend_request_shows_who_asked_but_not_who_was_asked(db: PgPool) {
    let s = Server::new(db);
    let (ana, bia, caio) = (s.user("ana").await, s.user("bia").await, s.user("caio").await);
    let of_ana = s.set_avatar(&ana, color([1, 2, 3])).await;
    let of_bia = s.set_avatar(&bia, color([4, 5, 6])).await;

    s.send(&ana, "POST", "/friends/requests", Some(json!({"username": "bia"}))).await;
    assert_eq!(s.sees(&bia, &of_ana, &ana).await, SEES, "quem recebeu vê quem pediu");
    assert_eq!(s.sees(&ana, &of_bia, &bia).await, BLIND, "quem pediu ainda não vê");

    let accept = format!("/friends/requests/{}/accept", ana.id);
    assert_eq!(s.send(&bia, "POST", &accept, None).await.status, StatusCode::OK);
    assert_eq!(s.sees(&ana, &of_bia, &bia).await, SEES);
    assert_eq!(s.sees(&bia, &of_ana, &ana).await, SEES);
    let friends = s.send(&ana, "GET", "/friends", None).await.body;
    assert_eq!(format!("/avatars/{}", friends[0]["user"]["avatar"].as_str().unwrap()), of_bia);

    // Quem conversou em particular continua vendo, mesmo sem a amizade.
    s.send(&ana, "POST", "/dms", Some(json!({"user_id": bia.id}))).await;
    let unfriend = format!("/friends/{}", bia.id);
    assert_eq!(s.send(&ana, "DELETE", &unfriend, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(s.sees(&ana, &of_bia, &bia).await, SEES);
    assert_eq!(s.sees(&bia, &of_ana, &ana).await, SEES);
    let dms = s.send(&ana, "GET", "/dms", None).await.body;
    assert_eq!(format!("/avatars/{}", dms[0]["user"]["avatar"].as_str().unwrap()), of_bia);
    assert_eq!(s.sees(&caio, &of_ana, &ana).await, BLIND);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_new_photo_is_announced_only_to_who_sees_the_person(db: PgPool) {
    let s = Server::new(db);
    let (ana, bia, caio) = (s.user("ana").await, s.user("bia").await, s.user("caio").await);
    s.send(&ana, "POST", "/friends/requests", Some(json!({"username": "bia"}))).await;
    let id = |u: &User| UserId(u.id.parse().unwrap());
    let (_, mut mine) = s.state.hub.register(id(&ana), None);
    let (_, mut hers) = s.state.hub.register(id(&bia), None);
    let (_, mut his) = s.state.hub.register(id(&caio), None);

    let photo = s.set_avatar(&ana, color([1, 2, 3])).await;
    for queue in [&mut mine, &mut hers] {
        let event: Value = serde_json::from_str(&queue.try_recv().unwrap()).unwrap();
        assert_eq!((&event["t"], &event["d"]["id"]), (&json!("USER_UPDATE"), &json!(ana.id)));
        assert_eq!(format!("/avatars/{}", event["d"]["avatar"].as_str().unwrap()), photo);
    }
    s.send(&ana, "DELETE", "/users/@me/avatar", None).await;
    let event: Value = serde_json::from_str(&hers.try_recv().unwrap()).unwrap();
    assert!(event["d"].get("avatar").is_none(), "{event}");
    assert!(his.try_recv().is_err());
}

#[sqlx::test(migrations = "../migrations")]
async fn about_is_plain_text_with_a_limit(db: PgPool) {
    let s = Server::new(db);
    let ana = s.user("ana").await;
    let save = |about: String| {
        let details = json!({"about": about, "games": [], "steam": ""});
        s.send(&ana, "PATCH", "/users/@me/profile", Some(details))
    };
    let profile = format!("/users/{}/profile", ana.id);
    assert_eq!(s.send(&ana, "GET", &profile, None).await.body["about"], "");

    let r = save(" <b>oi</b>\u{202e}\nfim ".into()).await;
    assert_eq!((r.status, &r.body["about"]), (StatusCode::OK, &json!("<b>oi</b>\nfim")));
    let seen = s.send(&ana, "GET", &profile, None).await.body;
    assert_eq!((&seen["about"], &seen["user"]["id"]), (&json!("<b>oi</b>\nfim"), &json!(ana.id)));

    assert_eq!(save("é".repeat(ABOUT_MAX)).await.status, StatusCode::OK);
    assert_eq!(save("é".repeat(ABOUT_MAX + 1)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(save("a\n".repeat(7) + "a").await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let seen = s.send(&ana, "GET", &profile, None).await.body;
    assert_eq!(seen["about"], "é".repeat(ABOUT_MAX), "o recusado não troca nada");
}

#[sqlx::test(migrations = "../migrations")]
async fn games_steam_and_age_come_with_the_profile(db: PgPool) {
    let s = Server::new(db);
    let ana = s.user("ana").await;
    let profile = format!("/users/{}/profile", ana.id);
    let new = s.send(&ana, "GET", &profile, None).await.body;
    assert_eq!((&new["games"], &new["steam"]), (&json!([]), &json!("")));
    let since: chrono::DateTime<chrono::Utc> = new["since"].as_str().unwrap().parse().unwrap();
    let age = chrono::Utc::now() - since;
    assert!(age.num_seconds().abs() < 60, "{since}");

    let save = |games: Value, steam: String| {
        let details = json!({"about": "", "games": games, "steam": steam});
        s.send(&ana, "PATCH", "/users/@me/profile", Some(details))
    };
    let r = save(json!([" Hades ", "", "Celeste", "hades"]), " Zé  Tiro\u{202e} ".into()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let seen = s.send(&ana, "GET", &profile, None).await.body;
    assert_eq!(seen, r.body);
    assert_eq!((&seen["games"], &seen["steam"]), (&json!(["Hades", "Celeste"]), &json!("Zé Tiro")));

    for (games, steam) in [
        (json!(["a", "b", "c", "d", "e", "f", "g"]), String::new()),
        (json!(["x".repeat(GAME_MAX + 1)]), String::new()),
        (json!([]), "x".repeat(STEAM_MAX + 1)),
    ] {
        assert_eq!(save(games, steam).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(s.send(&ana, "GET", &profile, None).await.body, seen, "o recusado não troca nada");
    let max = json!(["a", "b", "c", "d", "e", "é".repeat(GAME_MAX)]);
    assert_eq!(save(max, "é".repeat(STEAM_MAX)).await.status, StatusCode::OK, "cabe no banco");
}

#[sqlx::test(migrations = "../migrations")]
async fn the_banner_follows_the_rules_of_the_photo(db: PgPool) {
    let s = Server::new(db);
    let (ana, bia) = (s.user("ana").await, s.user("bia").await);
    let put = |body: Vec<u8>| s.raw(Some(&ana), "PUT", "/users/@me/banner", body);
    for size in [0, AVATAR_BYTES, BANNER_BYTES - 1, BANNER_BYTES + 1] {
        assert_eq!(put(vec![0; size]).await.0, StatusCode::UNPROCESSABLE_ENTITY, "{size} bytes");
    }
    let (status, _, body) = put([200, 40, 10].repeat(BANNER_BYTES / 3)).await;
    assert_eq!(status, StatusCode::OK);
    let mine: Value = serde_json::from_slice(&body).unwrap();
    assert!(mine["user"].get("avatar").is_none(), "a foto não muda: {mine}");
    let banner = format!("/banners/{}", mine["banner"].as_str().unwrap());

    let (status, headers, jpeg) = s.raw(Some(&ana), "GET", &banner, vec![]).await;
    assert_eq!(
        (status, &headers[header::CONTENT_TYPE]),
        (StatusCode::OK, &"image/jpeg".parse().unwrap())
    );
    let image = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).unwrap();
    assert_eq!((image.width(), image.height()), (BANNER_WIDTH, BANNER_HEIGHT));

    assert_eq!(s.sees(&bia, &banner, &ana).await, BLIND);
    s.send(&ana, "POST", "/friends/requests", Some(json!({"username": "bia"}))).await;
    assert_eq!(s.sees(&bia, &banner, &ana).await, SEES);

    let r = s.send(&ana, "DELETE", "/users/@me/banner", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.body.get("banner").is_none(), "{}", r.body);
    assert_eq!(s.sees(&ana, &banner, &ana).await, (StatusCode::NOT_FOUND, StatusCode::OK));
}

/// O que há na fila de uma conexão, sem o que não interessa aqui.
fn events(queue: &mut tokio::sync::mpsc::Receiver<call_server::ws::hub::Outbound>) -> Vec<Value> {
    std::iter::from_fn(|| queue.try_recv().ok())
        .map(|json| serde_json::from_str(&json).unwrap())
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn the_status_reaches_the_others_but_never_as_invisible(db: PgPool) {
    let s = Server::new(db);
    let (ana, bia) = (s.user("ana").await, s.user("bia").await);
    s.send(&ana, "POST", "/friends/requests", Some(json!({"username": "bia"}))).await;
    let accept = format!("/friends/requests/{}/accept", ana.id);
    s.send(&bia, "POST", &accept, None).await;
    let id = |u: &User| UserId(u.id.parse().unwrap());
    let (_, mut mine) = s.state.hub.register(id(&ana), None);
    let (_, mut hers) = s.state.hub.register(id(&bia), None);
    let set = |status: &'static str| {
        s.send(&ana, "PUT", "/users/@me/status", Some(json!({"status": status})))
    };
    let friend = || async { s.send(&bia, "GET", "/friends", None).await.body[0].clone() };
    let profile = format!("/users/{}/profile", ana.id);

    let r = set("busy").await;
    assert_eq!((r.status, &r.body["status"]), (StatusCode::OK, &json!("busy")));
    for queue in [&mut mine, &mut hers] {
        let events = events(queue);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(
            (&events[0]["t"], &events[0]["d"]["status"]),
            (&json!("USER_UPDATE"), &json!("busy"))
        );
    }
    let seen = friend().await;
    assert_eq!((&seen["user"]["status"], &seen["online"]), (&json!("busy"), &json!(true)));

    // Invisível: para a amiga, ela só saiu.
    assert_eq!(set("invisible").await.body["status"], "invisible");
    assert_eq!(events(&mut mine)[0]["d"]["status"], "invisible");
    let left = json!([{"t": "FRIEND_PRESENCE", "d": {"user_id": ana.id, "status": "offline"}}]);
    assert_eq!(json!(events(&mut hers)), left);
    set("invisible").await;
    s.set_avatar(&ana, color([1, 2, 3])).await;
    let said = events(&mut hers);
    assert_eq!(said.len(), 1, "repetir não avisa nada; a foto, sim: {said:?}");
    let profile_of_ana = s.send(&bia, "GET", &profile, None).await.body;
    let seen = friend().await;
    assert_eq!(seen["online"], false);
    for text in [json!(said), profile_of_ana, seen] {
        assert!(!text.to_string().contains("invisible"), "{text}");
    }
    let own = s.send(&ana, "GET", &profile, None).await.body;
    assert_eq!(own["user"]["status"], "invisible");
    assert_eq!(s.send(&ana, "GET", "/users/@me", None).await.body["status"], "invisible");

    // De volta: primeiro o status novo, depois o online.
    set("away").await;
    let back = events(&mut hers);
    assert_eq!((&back[0]["t"], &back[0]["d"]["status"]), (&json!("USER_UPDATE"), &json!("away")));
    assert_eq!(
        (&back[1]["t"], &back[1]["d"]["status"]),
        (&json!("FRIEND_PRESENCE"), &json!("online"))
    );

    let wrong = s.send(&ana, "PUT", "/users/@me/status", Some(json!({"status": "dono"}))).await;
    assert!(wrong.status.is_client_error());
}
