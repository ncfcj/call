//! As rotas do quadro de áudios do `ApiClient` contra uma API falsa local: verbo, caminho e corpo.
#![cfg(not(target_arch = "wasm32"))]

use std::sync::{Arc, Mutex};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use proto::{GuildId, GuildSound, SoundId, UserId};
use uuid::Uuid;

type Seen = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

const GUILD: GuildId = GuildId(Uuid::from_u128(1));
const HORN: SoundId = SoundId(Uuid::from_u128(2));
const PCM: [u8; 4] = [1, 0, 255, 127];

fn horn(name: &str) -> GuildSound {
    GuildSound { id: HORN, name: name.into(), created_by: Some(UserId(Uuid::from_u128(3))) }
}

async fn any(State(seen): State<Seen>, req: Request) -> Response {
    let (method, uri) = (req.method().to_string(), req.uri().to_string());
    let body = axum::body::to_bytes(req.into_body(), 1 << 16).await.unwrap().to_vec();
    seen.lock().unwrap().push((method.clone(), uri.clone(), body));
    match method.as_str() {
        "GET" if uri.ends_with("/sounds") => Json(vec![horn("Buzina")]).into_response(),
        "GET" => PCM.into_response(),
        "POST" if uri.contains("?name=") => {
            (StatusCode::CREATED, Json(horn("Que é isso?"))).into_response()
        }
        "PATCH" => Json(horn("Corneta")).into_response(),
        _ => StatusCode::NO_CONTENT.into_response(),
    }
}

#[tokio::test]
async fn soundboard_routes_send_the_right_requests() {
    let seen = Seen::default();
    let app = Router::new().fallback(any).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));

    assert_eq!(api.guild_sounds(GUILD).await.unwrap(), [horn("Buzina")]);
    let added = api.add_guild_sound(GUILD, "Que é isso?", PCM.to_vec()).await.unwrap();
    assert_eq!(added, horn("Que é isso?"));
    let renamed = api.rename_guild_sound(GUILD, HORN, "Corneta".into()).await.unwrap();
    assert_eq!(renamed, horn("Corneta"));
    assert_eq!(api.guild_sound(GUILD, HORN).await.unwrap(), PCM);
    api.play_guild_sound(GUILD, HORN).await.unwrap();
    api.delete_guild_sound(GUILD, HORN).await.unwrap();

    let sounds = format!("/guilds/{GUILD}/sounds");
    let one = format!("{sounds}/{HORN}");
    let expected = [
        ("GET", sounds.clone(), vec![]),
        ("POST", format!("{sounds}?name=Que%20%C3%A9%20isso%3F"), PCM.to_vec()),
        ("PATCH", one.clone(), br#"{"name":"Corneta"}"#.to_vec()),
        ("GET", one.clone(), vec![]),
        ("POST", format!("{one}/play"), vec![]),
        ("DELETE", one, vec![]),
    ];
    let seen = seen.lock().unwrap().clone();
    let seen: Vec<_> = seen.iter().map(|(m, u, b)| (m.as_str(), u.clone(), b.clone())).collect();
    assert_eq!(seen, expected);
}
