//! Testes de integração dos sons de entrada e saída de cada pessoa.

mod common;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use common::{app, call, invite_path, register};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn token(app: &Router, name: &str) -> String {
    register(app, name).await.body["access_token"].as_str().unwrap().to_owned()
}

/// Uma chamada com corpo bruto; devolve o status, os cabeçalhos e o corpo.
async fn raw(
    app: &Router,
    method: &str,
    uri: &str,
    body: Vec<u8>,
    token: &str,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(Body::from(body))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    (status, headers, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

/// `secs` segundos de um tom alto em 24 kHz.
fn tone(secs: f32) -> Vec<u8> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (secs * 24_000.0) as usize;
    (0..n).flat_map(|i| (if i % 20 < 10 { 20_000_i16 } else { -20_000 }).to_le_bytes()).collect()
}

fn id(body: &[u8], kind: &str) -> Value {
    serde_json::from_slice::<Value>(body).unwrap()[kind].clone()
}

#[sqlx::test(migrations = "../migrations")]
async fn upload_replace_reset_and_who_can_download(db: PgPool) {
    let app = app(db);
    let (ana, bia, caio) =
        (token(&app, "ana").await, token(&app, "bia").await, token(&app, "caio").await);

    let uri = "/users/@me/sounds/join?name=%20oi.mp3%20";
    let (status, _, body) = raw(&app, "PUT", uri, tone(1.0), &ana).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(id(&body, "join")["name"], "oi.mp3", "o nome sem os espaços");
    let first = id(&body, "join")["id"].clone();
    assert!(first.is_string() && id(&body, "leave").is_null());

    // Acima de 3 s, em silêncio, tipo errado.
    let (status, ..) = raw(&app, "PUT", "/users/@me/sounds/join", tone(3.1), &ana).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let (status, ..) = raw(&app, "PUT", "/users/@me/sounds/join", vec![0; 4800], &ana).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, ..) = raw(&app, "PUT", "/users/@me/sounds/hino", tone(1.0), &ana).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Trocar dá um id novo, e o antigo some.
    let (_, _, body) = raw(&app, "PUT", "/users/@me/sounds/join", tone(2.0), &ana).await;
    let second = id(&body, "join")["id"].clone();
    assert_eq!(id(&body, "join")["name"], "som", "sem nome, 'som'");
    assert_ne!(first, second);
    let old = format!("/user-sounds/{}", first.as_str().unwrap());
    let new = format!("/user-sounds/{}", second.as_str().unwrap());
    assert_eq!(raw(&app, "GET", &old, vec![], &ana).await.0, StatusCode::NOT_FOUND);

    // A dona baixa; quem não tem servidor em comum, não; quem tem, sim.
    let (status, headers, pcm) = raw(&app, "GET", &new, vec![], &ana).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(pcm.len(), 96_000);
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(headers[header::CONTENT_DISPOSITION], "attachment");
    assert_eq!(raw(&app, "GET", &new, vec![], &bia).await.0, StatusCode::NOT_FOUND);
    let guild =
        call(&app, "POST", "/guilds", Some(json!({"name": "A"})), Some(&caio), None).await.body;
    let open = invite_path(&app, &caio, &guild).await;
    for t in [&ana, &bia] {
        assert_eq!(call(&app, "POST", &open, None, Some(t), None).await.status, StatusCode::OK);
    }
    assert_eq!(raw(&app, "GET", &new, vec![], &bia).await.0, StatusCode::OK);

    // Voltar ao padrão.
    let (status, _, body) = raw(&app, "DELETE", "/users/@me/sounds/join", vec![], &ana).await;
    assert_eq!(status, StatusCode::OK);
    assert!(id(&body, "join").is_null());
    let mine = call(&app, "GET", "/users/@me/sounds", None, Some(&ana), None).await.body;
    assert_eq!(mine, json!({"join": null, "leave": null}));
    assert_eq!(raw(&app, "GET", &new, vec![], &bia).await.0, StatusCode::NOT_FOUND);
}

/// G2: baixar sem parar bate num teto por conta. Puxar a mesma coisa em repetição puxaria
/// gigabytes do banco e da banda; a folga é alta para não atrapalhar quem baixa de verdade.
#[sqlx::test(migrations = "../migrations")]
async fn downloads_are_rate_limited(db: PgPool) {
    let app = app(db);
    let ana = token(&app, "ana").await;
    let (_, _, body) = raw(&app, "PUT", "/users/@me/sounds/join", tone(1.0), &ana).await;
    let uri = format!("/user-sounds/{}", id(&body, "join")["id"].as_str().unwrap());

    let mut seen = Vec::new();
    for _ in 0..200 {
        seen.push(raw(&app, "GET", &uri, vec![], &ana).await.0);
    }
    assert!(seen[..100].iter().all(|s| *s == StatusCode::OK), "a folga nunca barra");
    assert!(seen.contains(&StatusCode::TOO_MANY_REQUESTS), "a repetição sem fim barra");
}

/// G1: os envios passam por um semáforo, então só um punhado ocupa memória ao mesmo tempo. Mais
/// envios que vagas não falham nem travam: esperam a vez e todos terminam, porque a vaga é
/// liberada no fim de cada um (sem vazamento de vaga).
#[sqlx::test(migrations = "../migrations")]
async fn many_uploads_at_once_all_finish(db: PgPool) {
    let app = app(db);
    // Seis contas (o cadastro é limitado por IP), cada uma enviando os dois sons de uma vez: doze
    // envios ao mesmo tempo, mais que as vagas do semáforo.
    let mut tokens = Vec::new();
    for i in 0..6 {
        tokens.push(token(&app, &format!("u{i}")).await);
    }
    let mut set = tokio::task::JoinSet::new();
    for t in tokens {
        for kind in ["join", "leave"] {
            let (app, sound, t) = (app.clone(), tone(1.0), t.clone());
            let uri = format!("/users/@me/sounds/{kind}");
            set.spawn(async move { raw(&app, "PUT", &uri, sound, &t).await.0 });
        }
    }
    let mut ok = 0;
    while let Some(res) = set.join_next().await {
        assert_eq!(res.unwrap(), StatusCode::OK);
        ok += 1;
    }
    assert_eq!(ok, 12, "todos os envios terminam");
}
