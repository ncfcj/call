//! `GET /health`: usado pelo monitor externo (issue 07 do servidor-em-casa) para conferir o banco
//! e o LiveKit.

mod common;

use std::sync::atomic::Ordering;

use axum::http::StatusCode;
use common::{app, call, router, state_with_rooms};
use sqlx::PgPool;

#[sqlx::test(migrations = "../migrations")]
async fn health_reports_the_database(db: PgPool) {
    let app = app(db.clone());
    let r = call(&app, "GET", "/health", None, None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["status"], "ok");
    assert_eq!(r.body["database"], true);
    assert_eq!(r.body["livekit"], true);
    assert_eq!(r.body["version"], env!("CARGO_PKG_VERSION"));

    // Sem banco, continua respondendo, mas avisa.
    db.close().await;
    let r = call(&app, "GET", "/health", None, None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["status"], "degraded");
    assert_eq!(r.body["database"], false);
}

#[sqlx::test(migrations = "../migrations")]
async fn health_reports_the_livekit(db: PgPool) {
    let (state, rooms) = state_with_rooms(db);
    rooms.down.store(true, Ordering::Relaxed);
    let app = router(state);

    // Sem a voz, o servidor continua respondendo, mas o status deixa de ser ok.
    let r = call(&app, "GET", "/health", None, None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["status"], "degraded");
    assert_eq!(r.body["database"], true);
    assert_eq!(r.body["livekit"], false);

    // O /health é público: a resposta do LiveKit é reaproveitada, sem nova chamada a ele.
    rooms.down.store(false, Ordering::Relaxed);
    let r = call(&app, "GET", "/health", None, None, None).await;
    assert_eq!(r.body["livekit"], false);
    assert_eq!(*rooms.pings.lock().unwrap(), 1);
}
