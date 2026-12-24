//! Testes de integração da flashbang: só o administrador joga, e só quem recebe baixa a imagem.

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use call_server::routes::known_admins;
use common::{register, router, state};
use http_body_util::BodyExt;
use proto::UserId;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nresto";

async fn user(app: &Router, name: &str) -> (String, UserId) {
    let body = register(app, name).await.body;
    let id = body["user"]["id"].as_str().unwrap().parse().unwrap();
    (body["access_token"].as_str().unwrap().to_owned(), UserId(id))
}

async fn raw(
    app: &Router,
    method: &str,
    uri: &str,
    body: Vec<u8>,
    token: &str,
) -> (StatusCode, Vec<u8>) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(body))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    (status, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_admin_throws_and_only_the_target_downloads(db: PgPool) {
    let mut state = state(db);
    state.admin_logins = vec!["login_ana".into()];
    let app = router(state.clone());
    let ((ana, ana_id), (bia, bia_id), (caio, caio_id)) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);
    let at_bia = format!("/flashbangs/{bia_id}");

    // A bia está com o app fechado.
    assert_eq!(raw(&app, "POST", &at_bia, PNG.into(), &ana).await.0, StatusCode::CONFLICT);

    let (_, mut queue) = state.hub.register(bia_id, None);
    let (_, mut other) = state.hub.register(caio_id, None);
    // Quem não é o administrador não joga em ninguém, nem em si mesmo; ninguém recebe nada.
    for token in [&bia, &caio] {
        assert_eq!(raw(&app, "POST", &at_bia, PNG.into(), token).await.0, StatusCode::FORBIDDEN);
    }
    let gif = raw(&app, "POST", &at_bia, b"GIF89a".into(), &ana).await.0;
    assert_eq!(gif, StatusCode::UNPROCESSABLE_ENTITY);
    let huge = vec![0; proto::flash::MAX_BYTES + 1];
    assert_eq!(raw(&app, "POST", &at_bia, huge, &ana).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(queue.try_recv().is_err());

    let (status, body) = raw(&app, "POST", &at_bia, PNG.into(), &ana).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = serde_json::from_slice::<Value>(&body).unwrap();
    let event: Value = serde_json::from_str(&queue.try_recv().unwrap()).unwrap();
    assert_eq!((&event["t"], &event["d"]["id"]), (&Value::from("FLASHBANG"), &id));
    assert!(other.try_recv().is_err(), "só a pessoa escolhida recebe");

    let image = format!("/flashbangs/{}", id.as_str().unwrap());
    assert_eq!(raw(&app, "GET", &image, vec![], &bia).await, (StatusCode::OK, PNG.to_vec()));
    assert_eq!(raw(&app, "GET", &image, vec![], &caio).await.0, StatusCode::NOT_FOUND);

    // Outra na mesma pessoa espera; em outra pessoa (ou em si, para testar), não.
    let again = raw(&app, "POST", &at_bia, PNG.into(), &ana).await.0;
    assert_eq!(again, StatusCode::TOO_MANY_REQUESTS);
    let _mine = state.hub.register(ana_id, None);
    for target in [caio_id, ana_id] {
        let (status, _) =
            raw(&app, "POST", &format!("/flashbangs/{target}"), PNG.into(), &ana).await;
        assert_eq!(status, StatusCode::CREATED);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn without_admin_login_nobody_throws(db: PgPool) {
    let state = state(db);
    let app = router(state.clone());
    let (ana, id) = user(&app, "ana").await;
    let _open = state.hub.register(id, None);
    let (status, _) = raw(&app, "POST", &format!("/flashbangs/{id}"), PNG.into(), &ana).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../migrations")]
async fn every_admin_throws_and_a_login_without_account_is_dropped(db: PgPool) {
    let mut state = state(db.clone());
    let app = router(state.clone());
    let ((_, ana_id), _, (caio, _)) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);

    let logins = ["login_ana", "login_bia", "login_futuro"].map(String::from);
    let admins = known_admins(&db, &logins).await.unwrap();
    assert_eq!(admins, ["login_ana", "login_bia"], "sem conta, fica de fora");

    state.admin_logins = admins;
    let app = router(state.clone());
    let _open = state.hub.register(ana_id, None);
    let at_ana = format!("/flashbangs/{ana_id}");
    // Quem se cadastra depois com o login que sobrou não vira administrador.
    let (futuro, _) = user(&app, "futuro").await;
    for token in [&caio, &futuro] {
        assert_eq!(raw(&app, "POST", &at_ana, PNG.into(), token).await.0, StatusCode::FORBIDDEN);
    }
    let login = serde_json::json!({"login": "login_bia", "password": "senha-forte-1"});
    let bia = common::call(&app, "POST", "/auth/login", Some(login), None, None).await.body;
    let bia = bia["access_token"].as_str().unwrap();
    assert_eq!(raw(&app, "POST", &at_ana, PNG.into(), bia).await.0, StatusCode::CREATED);
}
