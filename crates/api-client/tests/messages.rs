//! Editar e apagar uma mensagem pelo `ApiClient`, contra uma API falsa local.

use std::sync::{Arc, Mutex};

use api_client::{ApiClient, ApiError};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use proto::{ChannelId, ErrorCode, ErrorResponse, MessageId};
use serde_json::json;
use uuid::Uuid;

/// Verbo, caminho e corpo de cada pedido.
type Seen = Arc<Mutex<Vec<(String, String, String)>>>;

const CHANNEL: ChannelId = ChannelId(Uuid::from_u128(1));
const MESSAGE: MessageId = MessageId(Uuid::from_u128(3));
/// Já apagada.
const GONE: MessageId = MessageId(Uuid::from_u128(4));
/// Um servidor que não conhece a rota.
const OLD: MessageId = MessageId(Uuid::from_u128(5));
const REFUSED: MessageId = MessageId(Uuid::from_u128(6));

fn error(status: StatusCode, code: ErrorCode) -> Response {
    (status, Json(ErrorResponse { code, message: "não".into() })).into_response()
}

async fn any(State(seen): State<Seen>, req: Request) -> Response {
    let (method, path) = (req.method().to_string(), req.uri().path().to_owned());
    let body = axum::body::to_bytes(req.into_body(), 1 << 16).await.unwrap().to_vec();
    seen.lock().unwrap().push((method.clone(), path.clone(), String::from_utf8(body).unwrap()));
    match path.rsplit('/').next().unwrap() {
        id if id == GONE.to_string() => error(StatusCode::NOT_FOUND, ErrorCode::NotFound),
        id if id == OLD.to_string() => StatusCode::NOT_FOUND.into_response(),
        id if id == REFUSED.to_string() => error(StatusCode::FORBIDDEN, ErrorCode::Forbidden),
        _ if method == "DELETE" => StatusCode::NO_CONTENT.into_response(),
        _ => Json(json!({
            "id": MESSAGE, "channel_id": CHANNEL, "author": null, "content": "melhor",
            "created_at": "2027-01-01T00:00:00Z", "edited_at": "2027-01-01T00:01:00Z",
        }))
        .into_response(),
    }
}

#[tokio::test]
async fn editing_and_deleting_send_the_right_requests() {
    let seen = Seen::default();
    let app = Router::new().fallback(any).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));

    let edited = api.edit_message(CHANNEL, MESSAGE, "melhor").await.unwrap();
    assert_eq!(edited.content, "melhor");
    api.delete_message(CHANNEL, MESSAGE).await.unwrap();
    let path = format!("/channels/{CHANNEL}/messages/{MESSAGE}");
    let expected = [
        ("PATCH".to_owned(), path.clone(), r#"{"content":"melhor"}"#.to_owned()),
        ("DELETE".to_owned(), path, String::new()),
    ];
    assert_eq!(*seen.lock().unwrap(), expected);

    api.delete_message(CHANNEL, GONE).await.expect("outro aparelho já a apagou");
    assert!(api.edit_message(CHANNEL, GONE, "oi").await.is_err());
    let old = api.delete_message(CHANNEL, OLD).await.unwrap_err();
    assert!(matches!(old, ApiError::Status(404)), "servidor antigo: {old}");
    assert!(api.delete_message(CHANNEL, REFUSED).await.is_err());
}
