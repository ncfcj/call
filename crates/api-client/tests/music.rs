//! As rotas da música na sala do `ApiClient` contra uma API falsa local: verbo, caminho e corpo.

use std::sync::{Arc, Mutex};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use proto::{GuildId, MusicCommand, MusicTrack, TrackId, UserId};
use uuid::Uuid;

type Seen = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

const GUILD: GuildId = GuildId(Uuid::from_u128(1));
const TRACK: TrackId = TrackId(Uuid::from_u128(2));
const AUDIO: [u8; 4] = [0xFC, 0, 255, 127];

fn track() -> MusicTrack {
    MusicTrack {
        id: TRACK,
        title: "Que é isso?".into(),
        artist: Some("A & B".into()),
        duration_ms: 1000,
        created_by: Some(UserId(Uuid::from_u128(3))),
    }
}

async fn any(State(seen): State<Seen>, req: Request) -> Response {
    let (method, uri) = (req.method().to_string(), req.uri().to_string());
    let body = axum::body::to_bytes(req.into_body(), 1 << 16).await.unwrap().to_vec();
    seen.lock().unwrap().push((method.clone(), uri.clone(), body));
    match method.as_str() {
        "GET" if uri.ends_with("/music") => Json(vec![track()]).into_response(),
        "GET" => AUDIO.into_response(),
        "POST" if uri.contains("?title=") => (StatusCode::CREATED, Json(track())).into_response(),
        _ => StatusCode::NO_CONTENT.into_response(),
    }
}

#[tokio::test]
async fn music_routes_send_the_right_requests() {
    let seen = Seen::default();
    let app = Router::new().fallback(any).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));

    assert_eq!(api.music(GUILD).await.unwrap(), [track()]);
    let sent = api.add_music(GUILD, "Que é isso?", Some("A & B"), AUDIO.to_vec()).await.unwrap();
    assert_eq!(sent, track());
    api.add_music(GUILD, "x", None, AUDIO.to_vec()).await.unwrap();
    assert_eq!(api.music_chunk(GUILD, TRACK, 800).await.unwrap(), AUDIO);
    api.music_command(GUILD, &MusicCommand::Pause).await.unwrap();
    api.delete_music(GUILD, TRACK).await.unwrap();

    let music = format!("/guilds/{GUILD}/music");
    let one = format!("{music}/{TRACK}");
    let expected = [
        ("GET", music.clone(), vec![]),
        (
            "POST",
            format!("{music}?title=Que%20%C3%A9%20isso%3F&artist=A%20%26%20B"),
            AUDIO.to_vec(),
        ),
        ("POST", format!("{music}?title=x"), AUDIO.to_vec()),
        ("GET", format!("{one}?from=800"), vec![]),
        ("POST", format!("{music}/player"), br#"{"command":"pause"}"#.to_vec()),
        ("DELETE", one, vec![]),
    ];
    let seen = seen.lock().unwrap().clone();
    let seen: Vec<_> = seen.iter().map(|(m, u, b)| (m.as_str(), u.clone(), b.clone())).collect();
    assert_eq!(seen, expected);
}

#[tokio::test]
async fn the_title_of_a_video_comes_from_youtube() {
    let app = Router::new().route(
        "/oembed",
        axum::routing::get(|uri: axum::http::Uri| async move {
            let known = "format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3DaB3-_678901";
            match uri.query() {
                Some(query) if query == known => Ok(r#"{"title":"Clipe","author_name":"Cor"}"#),
                _ => Err(StatusCode::NOT_FOUND),
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let youtube = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    assert_eq!(ApiClient::video_title(&youtube, "aB3-_678901").await.unwrap(), "Clipe");
    let missing = ApiClient::video_title(&youtube, "aB3-_678902").await;
    assert!(matches!(missing, Err(api_client::ApiError::Status(404))));
}
