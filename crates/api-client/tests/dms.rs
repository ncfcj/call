//! As rotas de conversa privada do `ApiClient` contra uma API falsa local: verbo, caminho e corpo.

use std::sync::{Arc, Mutex};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{Request, State},
    response::{IntoResponse, Response},
};
use proto::{ChannelId, Dm, MessageId, ReadState, User, UserId};
use serde_json::{Value, json};
use uuid::Uuid;

type Seen = Arc<Mutex<Vec<(String, String, Value)>>>;

const BIA: UserId = UserId(Uuid::from_u128(2));

fn dm() -> Dm {
    let user = User {
        id: BIA,
        username: "bia".into(),
        display_name: "Bia".into(),
        avatar: None,
        status: Default::default(),
    };
    Dm { channel_id: ChannelId(Uuid::from_u128(9)), user, last_message_id: None }
}

async fn any(State(seen): State<Seen>, req: Request) -> Response {
    let (method, path) = (req.method().to_string(), req.uri().path().to_owned());
    let bytes = axum::body::to_bytes(req.into_body(), 1 << 16).await.unwrap();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    seen.lock().unwrap().push((method.clone(), path, body));
    if method == "GET" { Json(vec![dm()]).into_response() } else { Json(dm()).into_response() }
}

#[tokio::test]
async fn dm_routes_send_the_right_requests() {
    let seen = Seen::default();
    let app = Router::new().fallback(any).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));

    assert_eq!(api.dms().await.unwrap(), [dm()]);
    assert_eq!(api.open_dm(BIA).await.unwrap(), dm());
    let channel = dm().channel_id;
    api.place_call(channel).await.unwrap();
    api.accept_call(channel).await.unwrap();
    api.decline_call(channel).await.unwrap();
    api.end_call(channel).await.unwrap();
    // A API falsa responde sempre a mesma lista; dela, só o canal interessa aqui.
    let read = ReadState { channel_id: channel, read: None, unread: None };
    assert_eq!(api.reads().await.unwrap(), [read]);
    api.mark_read(channel, MessageId(Uuid::from_u128(7))).await.unwrap();

    let seen = seen.lock().unwrap().clone();
    let call = format!("/dms/{}/call", dm().channel_id);
    let expected = [
        ("GET".to_owned(), "/dms".to_owned(), Value::Null),
        ("POST".to_owned(), "/dms".to_owned(), json!({"user_id": BIA})),
        ("POST".to_owned(), call.clone(), Value::Null),
        ("POST".to_owned(), format!("{call}/accept"), Value::Null),
        ("POST".to_owned(), format!("{call}/decline"), Value::Null),
        ("POST".to_owned(), format!("{call}/end"), Value::Null),
        ("GET".to_owned(), "/users/@me/reads".to_owned(), Value::Null),
        (
            "PUT".to_owned(),
            format!("/channels/{channel}/read"),
            json!({"message_id": Uuid::from_u128(7)}),
        ),
    ];
    assert_eq!(seen, expected);
}
