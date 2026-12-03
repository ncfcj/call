//! Testes de integração das amizades (ADR 0001): pedir, aceitar, recusar, cancelar e desfazer.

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

async fn ask(app: &Router, from: &User, username: &str) -> Reply {
    send(app, from, "POST", "/friends/requests", Some(json!({"username": username}))).await
}

/// A relação de `u` com cada pessoa da lista dele, por id.
async fn relations(app: &Router, u: &User) -> Vec<(String, String)> {
    let r = send(app, u, "GET", "/friends", None).await;
    assert_eq!(r.status, StatusCode::OK);
    r.body
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let id = f["user"]["id"].as_str().unwrap().to_owned();
            (id, f["relation"].as_str().unwrap().to_owned())
        })
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn request_accept_and_unfriend(db: PgPool) {
    let app = app(db);
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);

    let r = ask(&app, &ana, "  BIA ").await;
    assert_eq!(r.status, StatusCode::CREATED, "o nome é normalizado: {}", r.body);
    assert_eq!(r.body["relation"], "outgoing");
    assert_eq!(r.body["user"]["id"], bia.id.as_str());
    assert_eq!(r.body["online"], false);
    assert_eq!(relations(&app, &ana).await, [(bia.id.clone(), "outgoing".into())]);
    assert_eq!(relations(&app, &bia).await, [(ana.id.clone(), "incoming".into())]);

    let accept = format!("/friends/requests/{}/accept", bia.id);
    assert_eq!(
        send(&app, &ana, "POST", &accept, None).await.status,
        StatusCode::NOT_FOUND,
        "só quem recebeu aceita"
    );
    let accept = format!("/friends/requests/{}/accept", ana.id);
    let r = send(&app, &bia, "POST", &accept, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["relation"], "friend");
    assert_eq!(relations(&app, &ana).await, [(bia.id.clone(), "friend".into())]);

    assert_eq!(ask(&app, &ana, "bia").await.status, StatusCode::CONFLICT, "já são amigos");
    let cancel = format!("/friends/requests/{}", bia.id);
    assert_eq!(
        send(&app, &ana, "DELETE", &cancel, None).await.status,
        StatusCode::NOT_FOUND,
        "não há pedido pendente"
    );

    let unfriend = format!("/friends/{}", ana.id);
    assert_eq!(send(&app, &bia, "DELETE", &unfriend, None).await.status, StatusCode::NO_CONTENT);
    assert!(relations(&app, &ana).await.is_empty());
    assert_eq!(send(&app, &bia, "DELETE", &unfriend, None).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn bad_requests_and_crossed_requests(db: PgPool) {
    let app = app(db);
    let (ana, bia, caio) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);

    assert_eq!(ask(&app, &ana, "ana").await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(ask(&app, &ana, "ninguem").await.status, StatusCode::NOT_FOUND);

    assert_eq!(ask(&app, &ana, "bia").await.status, StatusCode::CREATED);
    assert_eq!(ask(&app, &ana, "bia").await.status, StatusCode::CONFLICT, "pedido repetido");
    let r = ask(&app, &bia, "ana").await;
    assert_eq!(r.status, StatusCode::OK, "o pedido cruzado vira amizade");
    assert_eq!(r.body["relation"], "friend");
    assert_eq!(relations(&app, &ana).await, [(bia.id.clone(), "friend".into())]);

    // O caio pede, a ana recusa; o caio pede de novo e cancela.
    assert_eq!(ask(&app, &caio, "ana").await.status, StatusCode::CREATED);
    let refuse = format!("/friends/requests/{}", caio.id);
    assert_eq!(send(&app, &ana, "DELETE", &refuse, None).await.status, StatusCode::NO_CONTENT);
    assert!(relations(&app, &caio).await.is_empty());
    assert_eq!(ask(&app, &caio, "ana").await.status, StatusCode::CREATED);
    let cancel = format!("/friends/requests/{}", ana.id);
    assert_eq!(send(&app, &caio, "DELETE", &cancel, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(relations(&app, &ana).await, [(bia.id.clone(), "friend".into())]);
}
