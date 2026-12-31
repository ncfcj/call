//! As rotas de imagem do `ApiClient` contra uma API falsa local.

use std::sync::{Arc, Mutex};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{Request, State},
    response::{IntoResponse, Response},
};
use proto::{ChannelId, ImageId, MessageImage};
use serde_json::json;
use uuid::Uuid;

/// Verbo, caminho e corpo de cada pedido.
type Seen = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

const CHANNEL: ChannelId = ChannelId(Uuid::from_u128(1));
const IMAGE: ImageId = ImageId(Uuid::from_u128(2));

async fn any(State(seen): State<Seen>, req: Request) -> Response {
    let (method, path) = (req.method().to_string(), req.uri().path().to_owned());
    let body = axum::body::to_bytes(req.into_body(), 1 << 16).await.unwrap().to_vec();
    seen.lock().unwrap().push((method, path.clone(), body));
    let image = json!({"id": IMAGE, "width": 640, "height": 480});
    if path.ends_with("/thumb") {
        vec![1_u8, 2].into_response()
    } else if path.starts_with("/images/") {
        vec![7_u8, 8, 9].into_response()
    } else if path.ends_with("/images") {
        Json(image).into_response()
    } else {
        Json(json!({
            "id": Uuid::from_u128(3), "channel_id": CHANNEL, "author_id": Uuid::from_u128(4),
            "content": "olha", "created_at": "2026-12-31T00:00:00Z", "edited_at": null,
            "images": [image],
        }))
        .into_response()
    }
}

#[tokio::test]
async fn image_routes_send_the_right_requests() {
    let seen = Seen::default();
    let app = Router::new().fallback(any).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));

    let image = MessageImage { id: IMAGE, width: 640, height: 480 };
    assert_eq!(api.upload_image(CHANNEL, vec![4, 5]).await.unwrap(), image);
    let message = api.send_with_images(CHANNEL, "olha", vec![IMAGE]).await.unwrap();
    assert_eq!(message.images, [image]);
    assert_eq!(api.image(IMAGE).await.unwrap(), [7, 8, 9]);
    assert_eq!(api.image_thumb(IMAGE).await.unwrap(), [1, 2]);

    let message = format!(r#"{{"content":"olha","images":["{IMAGE}"]}}"#);
    let expected = [
        ("POST", format!("/channels/{CHANNEL}/images"), vec![4, 5]),
        ("POST", format!("/channels/{CHANNEL}/messages"), message.into_bytes()),
        ("GET", format!("/images/{IMAGE}"), vec![]),
        ("GET", format!("/images/{IMAGE}/thumb"), vec![]),
    ];
    let seen = seen.lock().unwrap().clone();
    let seen: Vec<_> = seen.iter().map(|(m, p, b)| (m.as_str(), p.clone(), b.clone())).collect();
    assert_eq!(seen, expected);
}
