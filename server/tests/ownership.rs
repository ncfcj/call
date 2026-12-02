//! Testes de integração das opções do servidor: passar a titularidade e apagar o servidor.

mod common;

use axum::{Router, http::StatusCode};
use common::{Reply, app, call, register};
use serde_json::{Value, json};
use sqlx::PgPool;

struct User {
    token: String,
    id: String,
}

async fn user(app: &Router, name: &str) -> User {
    let r = register(app, name).await;
    assert_eq!(r.status, StatusCode::CREATED);
    User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].as_str().unwrap().to_owned(),
    }
}

async fn send(app: &Router, u: &User, method: &str, uri: &str, body: Option<Value>) -> Reply {
    call(app, method, uri, body, Some(&u.token), None).await
}

/// O servidor da ana (dona) com a bia (moderadora, de timeout) e o caio (membro).
async fn setup(app: &Router) -> (User, User, User, String) {
    let (ana, bia, caio) =
        (user(app, "ana").await, user(app, "bia").await, user(app, "caio").await);
    let guild = send(app, &ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await.body;
    let g = guild["id"].as_str().unwrap().to_owned();
    let invite = format!("/invites/{}", guild["invite_code"].as_str().unwrap());
    for u in [&bia, &caio] {
        assert_eq!(send(app, u, "POST", &invite, None).await.status, StatusCode::OK);
    }
    let role = format!("/guilds/{g}/members/{}/role", bia.id);
    let r = send(app, &ana, "PUT", &role, Some(json!({"role": "moderator"}))).await;
    assert_eq!(r.status, StatusCode::OK);
    let timeout = format!("/guilds/{g}/members/{}/timeout", bia.id);
    let r = send(app, &ana, "PUT", &timeout, Some(json!({"duration": "1h"}))).await;
    assert_eq!(r.status, StatusCode::OK);
    (ana, bia, caio, g)
}

fn member<'a>(members: &'a Value, u: &User) -> &'a Value {
    members.as_array().unwrap().iter().find(|m| m["user"]["id"] == u.id.as_str()).unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn owner_hands_the_guild_to_a_member(db: PgPool) {
    let app = app(db.clone());
    let (ana, bia, caio, g) = setup(&app).await;
    let owner = format!("/guilds/{g}/owner");

    // Só o dono passa, e só para outro membro.
    let to_bia = Some(json!({"user_id": bia.id}));
    assert_eq!(send(&app, &bia, "PUT", &owner, to_bia.clone()).await.status, StatusCode::FORBIDDEN);
    let to_self = Some(json!({"user_id": ana.id}));
    let r = send(&app, &ana, "PUT", &owner, to_self).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let eve = user(&app, "eve").await;
    let r = send(&app, &ana, "PUT", &owner, Some(json!({"user_id": eve.id}))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "quem não é membro");

    let r = send(&app, &ana, "PUT", &owner, to_bia).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["owner_id"], bia.id.as_str());

    // A bia é a dona: sem cargo nem timeout. A ana virou membro comum.
    let members = send(&app, &caio, "GET", &format!("/guilds/{g}/members"), None).await.body;
    let (b, a) = (member(&members, &bia), member(&members, &ana));
    assert_eq!((b["is_owner"].clone(), b["role"].clone()), (json!(true), json!("member")));
    assert_eq!(b["timeout_until"], Value::Null);
    assert_eq!((a["is_owner"].clone(), a["role"].clone()), (json!(false), json!("member")));
    assert_eq!(member(&members, &caio)["is_owner"], false);

    // Os poderes seguem a titularidade.
    let rename = Some(json!({"name": "Nossos"}));
    let uri = format!("/guilds/{g}");
    assert_eq!(send(&app, &ana, "PATCH", &uri, rename.clone()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(send(&app, &bia, "PATCH", &uri, rename).await.status, StatusCode::OK);
    let leave = format!("/guilds/{g}/members/@me");
    assert_eq!(send(&app, &ana, "DELETE", &leave, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(send(&app, &bia, "DELETE", &leave, None).await.status, StatusCode::FORBIDDEN);

    let log: Vec<(String, String)> = sqlx::query_as(
        "SELECT action, target_id::text FROM moderation_log
         WHERE guild_id = $1::uuid AND action = 'transfer'",
    )
    .bind(&g)
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(log, [("transfer".to_owned(), bia.id.clone())]);
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_owner_deletes_the_guild(db: PgPool) {
    let app = app(db);
    let (ana, bia, caio, g) = setup(&app).await;
    let uri = format!("/guilds/{g}");
    for u in [&bia, &caio] {
        assert_eq!(send(&app, u, "DELETE", &uri, None).await.status, StatusCode::FORBIDDEN);
    }
    assert_eq!(send(&app, &ana, "DELETE", &uri, None).await.status, StatusCode::NO_CONTENT);
    let mine = send(&app, &caio, "GET", "/users/@me/guilds", None).await.body;
    assert_eq!(mine, json!([]));
}
