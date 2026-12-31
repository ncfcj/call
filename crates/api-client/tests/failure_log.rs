//! O que o `ApiClient` conta no log quando um pedido falha: a rota e o motivo, sem ids, nomes,
//! tokens nem o endereço da API.

use std::sync::Mutex;

use api_client::ApiClient;
use axum::{
    Json, Router,
    http::StatusCode,
    routing::{get, post},
};
use proto::UserId;
use serde_json::json;
use uuid::Uuid;

/// O log é um só por processo: por isso, um teste só neste arquivo.
struct Lines(Mutex<Vec<String>>);

static LINES: Lines = Lines(Mutex::new(Vec::new()));

impl Lines {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

impl log::Log for Lines {
    fn enabled(&self, meta: &log::Metadata<'_>) -> bool {
        meta.target().starts_with("api_client")
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            self.0.lock().unwrap().push(format!("{} {}", record.level(), record.args()));
        }
    }

    fn flush(&self) {}
}

#[tokio::test]
async fn failures_go_to_the_log_without_private_data() {
    log::set_logger(&LINES).unwrap();
    log::set_max_level(log::LevelFilter::Info);

    let refused = |status, code| (status, Json(json!({"code": code, "message": "da Ana"})));
    let app = Router::new()
        // Como o Cloudflare: uma página, e não o erro da API.
        .route("/flashbangs/{user}", post(async || (StatusCode::BAD_GATEWAY, "<html>")))
        .route("/friends", get(async move || refused(StatusCode::FORBIDDEN, "forbidden")))
        .route("/dms", get(async move || refused(StatusCode::UNAUTHORIZED, "unauthorized")))
        .route(
            "/health",
            get(async || Json(json!({"status": "ok", "version": "x", "database": true}))),
        )
        .route("/auth/refresh", post(async || StatusCode::BAD_GATEWAY));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async { axum::serve(listener, app).await.unwrap() });
    let api = ApiClient::new(url.as_str());

    api.throw_flashbang(UserId(Uuid::from_u128(7)), vec![1]).await.unwrap_err();
    assert_eq!(LINES.take(), ["WARN POST /flashbangs/{}: 502, sem o motivo"]);

    api.friends().await.unwrap_err();
    assert_eq!(LINES.take(), ["WARN GET /friends: 403 (Forbidden)"]);

    api.refresh().await.unwrap_err();
    assert_eq!(LINES.take(), ["WARN POST /auth/refresh: 502, sem o motivo"]);

    // O token vencido é rotina, e o que deu certo não interessa.
    api.dms().await.unwrap_err();
    api.health().await.unwrap();
    assert_eq!(LINES.take(), [""; 0]);

    server.abort();
    let _ = server.await;
    let offline = ApiClient::new(url.as_str());
    offline.friends().await.unwrap_err();
    offline.refresh().await.unwrap_err();
    assert_eq!(
        LINES.take(),
        ["WARN GET /friends: não conectou", "WARN POST /auth/refresh: não conectou"]
    );
}
