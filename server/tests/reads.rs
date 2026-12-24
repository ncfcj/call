//! Testes de integração da leitura sincronizada: a marca de até onde cada pessoa leu.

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
    User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].as_str().unwrap().to_owned(),
    }
}

async fn send(app: &Router, u: &User, method: &str, uri: &str, body: Option<Value>) -> Reply {
    call(app, method, uri, body, Some(&u.token), None).await
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

/// Um servidor da `owner` com a `guest`, e o canal de texto dele.
async fn guild(app: &Router, owner: &User, guest: &User) -> String {
    let r = send(app, owner, "POST", "/guilds", Some(json!({"name": "Casa"}))).await;
    let guild = text(&r.body["id"]);
    let r = send(app, owner, "GET", &format!("/guilds/{guild}/channels"), None).await;
    let channels = r.body.as_array().unwrap().clone();
    let channel = channels.iter().find(|c| c["kind"] == "text").unwrap();
    let invite = json!({"expires_in": "1h"});
    let r = send(app, owner, "POST", &format!("/guilds/{guild}/invites"), Some(invite)).await;
    let r = send(app, guest, "POST", &format!("/invites/{}", text(&r.body["code"])), None).await;
    assert!(r.status.is_success(), "{}", r.body);
    text(&channel["id"])
}

async fn dm(app: &Router, a: &User, b: &User, b_name: &str) -> String {
    send(app, a, "POST", "/friends/requests", Some(json!({"username": b_name}))).await;
    send(app, b, "POST", &format!("/friends/requests/{}/accept", a.id), None).await;
    let r = send(app, a, "POST", "/dms", Some(json!({"user_id": b.id}))).await;
    text(&r.body["channel_id"])
}

async fn say(app: &Router, u: &User, channel: &str) -> String {
    let uri = format!("/channels/{channel}/messages");
    text(&send(app, u, "POST", &uri, Some(json!({"content": "oi"}))).await.body["id"])
}

async fn mark(app: &Router, u: &User, channel: &str, message: &str) -> StatusCode {
    let body = json!({"message_id": message});
    send(app, u, "PUT", &format!("/channels/{channel}/read"), Some(body)).await.status
}

/// `(read, unread)` do canal, ou `None` se ele não está na lista.
async fn state(app: &Router, u: &User, channel: &str) -> Option<(Value, Value)> {
    let r = send(app, u, "GET", "/users/@me/reads", None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let list = r.body.as_array().unwrap();
    let item = list.iter().find(|s| s["channel_id"] == channel)?;
    Some((item["read"].clone(), item["unread"].clone()))
}

#[sqlx::test(migrations = "../migrations")]
async fn a_channel_starts_read_and_then_keeps_the_mark(db: PgPool) {
    let app = app(db);
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    let channel = guild(&app, &ana, &bia).await;
    let old = say(&app, &ana, &channel).await;
    let some = |read: &str, unread: Option<&str>| Some((json!(read), json!(unread)));

    assert_eq!(state(&app, &bia, &channel).await, some(&old, None), "o que já existia");
    let new = say(&app, &ana, &channel).await;
    let newer = say(&app, &ana, &channel).await;
    assert_eq!(state(&app, &bia, &channel).await, some(&old, Some(&newer)));
    let own = say(&app, &bia, &channel).await;
    assert_eq!(state(&app, &bia, &channel).await, some(&old, Some(&newer)), "a sua não conta");

    assert_eq!(mark(&app, &bia, &channel, &new).await, StatusCode::NO_CONTENT);
    assert_eq!(state(&app, &bia, &channel).await, some(&new, Some(&newer)));
    assert_eq!(mark(&app, &bia, &channel, &newer).await, StatusCode::NO_CONTENT);
    assert_eq!(mark(&app, &bia, &channel, &old).await, StatusCode::NO_CONTENT);
    assert_eq!(state(&app, &bia, &channel).await, some(&newer, None), "não anda para trás");

    // Um id do futuro não marca como lido o que ainda não existe.
    let future = "ffffffff-ffff-7fff-bfff-ffffffffffff";
    assert_eq!(mark(&app, &bia, &channel, future).await, StatusCode::NO_CONTENT);
    assert_eq!(state(&app, &bia, &channel).await, some(&own, None));
}

#[sqlx::test(migrations = "../migrations")]
async fn an_empty_channel_marks_the_first_message_as_unread(db: PgPool) {
    let app = app(db);
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    let channel = guild(&app, &ana, &bia).await;
    let nil = json!("00000000-0000-0000-0000-000000000000");
    assert_eq!(state(&app, &bia, &channel).await, Some((nil.clone(), Value::Null)));
    assert_eq!(mark(&app, &bia, &channel, &ana.id).await, StatusCode::NO_CONTENT, "nada a marcar");
    let first = say(&app, &ana, &channel).await;
    assert_eq!(state(&app, &bia, &channel).await, Some((nil, json!(first))));
}

#[sqlx::test(migrations = "../migrations")]
async fn a_dm_without_a_mark_says_so(db: PgPool) {
    let app = app(db);
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    let channel = dm(&app, &ana, &bia, "bia").await;
    assert_eq!(state(&app, &bia, &channel).await, Some((Value::Null, Value::Null)));
    let id = say(&app, &ana, &channel).await;
    assert_eq!(state(&app, &bia, &channel).await, Some((Value::Null, json!(id))));
    assert_eq!(mark(&app, &bia, &channel, &id).await, StatusCode::NO_CONTENT);
    assert_eq!(state(&app, &bia, &channel).await, Some((json!(id), Value::Null)));
    assert_eq!(state(&app, &ana, &channel).await, Some((Value::Null, Value::Null)), "a dela");
}

#[sqlx::test(migrations = "../migrations")]
async fn outsiders_neither_see_nor_mark(db: PgPool) {
    let app = app(db);
    let (ana, bia, caio) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);
    let channel = guild(&app, &ana, &bia).await;
    let private = dm(&app, &ana, &bia, "bia").await;
    for channel in [channel, private] {
        let id = say(&app, &ana, &channel).await;
        assert_eq!(state(&app, &caio, &channel).await, None);
        assert_eq!(mark(&app, &caio, &channel, &id).await, StatusCode::NOT_FOUND);
    }
}
