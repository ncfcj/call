//! Testes de integração das conversas privadas (ADR 0001): abrir, mandar, ler, quem não pode e
//! o expurgo.

mod common;

use axum::{Router, http::StatusCode};
use call_server::retention::purge;
use chrono::{TimeDelta, Utc};
use common::{Reply, app, call, register};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::{NoContext, Timestamp, Uuid};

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

async fn befriend(app: &Router, a: &User, b: &User, b_name: &str) {
    let r = send(app, a, "POST", "/friends/requests", Some(json!({"username": b_name}))).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let r = send(app, b, "POST", &format!("/friends/requests/{}/accept", a.id), None).await;
    assert_eq!(r.status, StatusCode::OK);
}

async fn open(app: &Router, from: &User, to: &User) -> Reply {
    send(app, from, "POST", "/dms", Some(json!({"user_id": to.id}))).await
}

#[sqlx::test(migrations = "../migrations")]
async fn friends_talk_in_one_conversation(db: PgPool) {
    let app = app(db);
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    befriend(&app, &ana, &bia, "bia").await;

    let first = open(&app, &ana, &bia).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["user"]["id"], bia.id.as_str());
    assert_eq!(first.body["last_message_id"], Value::Null);
    let channel = first.body["channel_id"].as_str().unwrap().to_owned();
    let again = open(&app, &bia, &ana).await;
    assert_eq!(again.body["channel_id"], channel.as_str(), "uma conversa só por par");
    assert_eq!(again.body["user"]["id"], ana.id.as_str());

    let uri = format!("/channels/{channel}/messages");
    let r = send(&app, &ana, "POST", &uri, Some(json!({"content": "oi, bia"}))).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let r = send(&app, &bia, "POST", &uri, Some(json!({"content": "oi, ana"}))).await;
    let last = r.body["id"].clone();
    let history = send(&app, &bia, "GET", &uri, None).await;
    let contents: Vec<_> =
        history.body.as_array().unwrap().iter().map(|m| m["content"].clone()).collect();
    assert_eq!(contents, ["oi, bia", "oi, ana"]);

    let list = send(&app, &ana, "GET", "/dms", None).await;
    assert_eq!(list.body.as_array().unwrap().len(), 1);
    assert_eq!(list.body[0]["last_message_id"], last);

    // A sala de voz da conversa só abre com uma chamada atendida (`tests/calls.rs`).
    let r = send(&app, &ana, "POST", &format!("/channels/{channel}/voice/nexus-token"), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../migrations")]
async fn list_comes_newest_first(db: PgPool) {
    let app = app(db);
    let (ana, bia, caio) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);
    befriend(&app, &ana, &bia, "bia").await;
    befriend(&app, &ana, &caio, "caio").await;
    let with_bia = open(&app, &ana, &bia).await.body["channel_id"].clone();
    let with_caio = open(&app, &ana, &caio).await.body["channel_id"].clone();
    let order = |list: Value| -> Vec<Value> {
        list.as_array().unwrap().iter().map(|d| d["channel_id"].clone()).collect()
    };
    assert_eq!(
        order(send(&app, &ana, "GET", "/dms", None).await.body),
        [with_caio.clone(), with_bia.clone()]
    );

    let uri = format!("/channels/{}/messages", with_bia.as_str().unwrap());
    send(&app, &bia, "POST", &uri, Some(json!({"content": "oi"}))).await;
    assert_eq!(
        order(send(&app, &ana, "GET", "/dms", None).await.body),
        [with_bia.clone(), with_caio.clone()]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn strangers_and_ex_friends_are_kept_out(db: PgPool) {
    let app = app(db.clone());
    let (ana, bia, caio) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);
    assert_eq!(open(&app, &ana, &bia).await.status, StatusCode::FORBIDDEN, "ainda não são amigas");
    assert_eq!(open(&app, &ana, &ana).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    befriend(&app, &ana, &bia, "bia").await;
    let channel = open(&app, &ana, &bia).await.body["channel_id"].as_str().unwrap().to_owned();
    let uri = format!("/channels/{channel}/messages");

    // Um terceiro não lê nem manda.
    assert_eq!(send(&app, &caio, "GET", &uri, None).await.status, StatusCode::NOT_FOUND);
    let r = send(&app, &caio, "POST", &uri, Some(json!({"content": "oi"}))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // Desfeita a amizade, o histórico fica, mas ninguém manda mais.
    send(&app, &ana, "POST", &uri, Some(json!({"content": "antes"}))).await;
    let r = send(&app, &bia, "DELETE", &format!("/friends/{}", ana.id), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = send(&app, &ana, "POST", &uri, Some(json!({"content": "depois"}))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.body["message"], "Vocês não são mais amigos");
    let history = send(&app, &bia, "GET", &uri, None).await;
    assert_eq!(history.body.as_array().unwrap().len(), 1);

    // O expurgo apaga as mensagens vencidas da conversa, como as dos canais.
    let old = Utc::now() - TimeDelta::days(31);
    let secs = u64::try_from(old.timestamp()).unwrap();
    sqlx::query("INSERT INTO messages (id, channel_id, content) VALUES ($1, $2::uuid, 'velha')")
        .bind(Uuid::new_v7(Timestamp::from_unix(NoContext, secs, 0)))
        .bind(&channel)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(purge(&db, 30, Utc::now()).await.unwrap(), 1);
}
