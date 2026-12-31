//! As rotas de amizade do `ApiClient` contra uma API falsa local: verbo, caminho e corpo.

use std::sync::{Arc, Mutex};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use proto::{Relation, Relationship, User, UserId};
use serde_json::{Value, json};
use uuid::Uuid;

type Seen = Arc<Mutex<Vec<(String, String, Value)>>>;

const BIA: UserId = UserId(Uuid::from_u128(2));

fn bia(relation: Relation) -> Relationship {
    let user = User {
        id: BIA,
        username: "bia".into(),
        display_name: "Bia".into(),
        avatar: None,
        status: Default::default(),
    };
    Relationship { user, relation, online: false }
}

async fn any(State(seen): State<Seen>, req: Request) -> Response {
    let (method, path) = (req.method().to_string(), req.uri().path().to_owned());
    let bytes = axum::body::to_bytes(req.into_body(), 1 << 16).await.unwrap();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    seen.lock().unwrap().push((method.clone(), path.clone(), body));
    match (method.as_str(), path.as_str()) {
        ("GET", _) => Json(vec![bia(Relation::Incoming)]).into_response(),
        ("POST", "/friends/requests") => {
            (StatusCode::CREATED, Json(bia(Relation::Outgoing))).into_response()
        }
        ("POST", _) => Json(bia(Relation::Friend)).into_response(),
        _ => StatusCode::NO_CONTENT.into_response(),
    }
}

#[tokio::test]
async fn friend_routes_send_the_right_requests() {
    let seen = Seen::default();
    let app = Router::new().fallback(any).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));

    assert_eq!(api.friends().await.unwrap(), [bia(Relation::Incoming)]);
    assert_eq!(api.request_friend("bia").await.unwrap().relation, Relation::Outgoing);
    assert_eq!(api.accept_friend(BIA).await.unwrap().relation, Relation::Friend);
    api.cancel_friend_request(BIA).await.unwrap();
    api.unfriend(BIA).await.unwrap();

    let expected = [
        ("GET", "/friends".to_owned(), Value::Null),
        ("POST", "/friends/requests".to_owned(), json!({"username": "bia"})),
        ("POST", format!("/friends/requests/{BIA}/accept"), Value::Null),
        ("DELETE", format!("/friends/requests/{BIA}"), Value::Null),
        ("DELETE", format!("/friends/{BIA}"), Value::Null),
    ];
    let seen = seen.lock().unwrap().clone();
    let seen: Vec<_> = seen.iter().map(|(m, p, b)| (m.as_str(), p.clone(), b.clone())).collect();
    assert_eq!(seen, expected);
}
