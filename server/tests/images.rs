//! Testes de integração das imagens das mensagens: o envio, quem vê, os tetos e a validade.

mod common;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use call_server::{
    retention::{purge, purge_images},
    state::AppState,
};
use chrono::Utc;
use common::{Reply, call, invite_path, register, router, state};
use http_body_util::BodyExt;
use image::{Rgb, RgbImage, codecs::jpeg::JpegEncoder};
use proto::{
    GuildId, Message, MessageImage, UserId,
    image::{IMAGE_ONLY, MAX_BYTES},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

struct User {
    token: String,
    id: String,
}

/// O grupo da ana, com a bia dentro. O caio está fora, e é amigo da ana.
struct Setup {
    app: Router,
    state: AppState,
    db: PgPool,
    ana: User,
    bia: User,
    caio: User,
    guild: String,
    text: String,
    voice: String,
}

async fn user(app: &Router, name: &str) -> User {
    let r = register(app, name).await;
    assert_eq!(r.status, StatusCode::CREATED);
    User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].as_str().unwrap().to_owned(),
    }
}

async fn send(app: &Router, u: &User, method: &str, uri: &str, body: Option<Value>) -> Reply {
    call(app, method, uri, body, Some(&u.token), None).await
}

async fn setup(db: PgPool) -> Setup {
    let state = state(db.clone());
    let app = router(state.clone());
    let (ana, bia, caio) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);
    let guild = send(&app, &ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await.body;
    let invite = invite_path(&app, &ana.token, &guild).await;
    assert_eq!(send(&app, &bia, "POST", &invite, None).await.status, StatusCode::OK);
    send(&app, &ana, "POST", "/friends/requests", Some(json!({"username": "caio"}))).await;
    let accept = format!("/friends/requests/{}/accept", ana.id);
    assert_eq!(send(&app, &caio, "POST", &accept, None).await.status, StatusCode::OK);
    let guild = guild["id"].as_str().unwrap().to_owned();
    let channels = send(&app, &ana, "GET", &format!("/guilds/{guild}/channels"), None).await.body;
    let id_of = |kind: &str| {
        let found = channels.as_array().unwrap().iter().find(|c| c["kind"] == kind);
        found.unwrap()["id"].as_str().unwrap().to_owned()
    };
    let (text, voice) = (id_of("text"), id_of("voice"));
    Setup { app, state, db, ana, bia, caio, guild, text, voice }
}

impl Setup {
    /// Uma chamada com corpo bruto, com ou sem login.
    async fn raw(
        &self,
        u: Option<&User>,
        method: &str,
        uri: &str,
        body: Vec<u8>,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(u) = u {
            req = req.header(header::AUTHORIZATION, format!("Bearer {}", u.token));
        }
        let res = self.app.clone().oneshot(req.body(Body::from(body)).unwrap()).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        (status, headers, res.into_body().collect().await.unwrap().to_bytes().to_vec())
    }

    async fn upload_status(&self, u: &User, channel: &str, body: Vec<u8>) -> StatusCode {
        self.raw(Some(u), "POST", &format!("/channels/{channel}/images"), body).await.0
    }

    async fn upload(&self, u: &User, channel: &str, body: Vec<u8>) -> MessageImage {
        let uri = format!("/channels/{channel}/images");
        let (status, _, body) = self.raw(Some(u), "POST", &uri, body).await;
        assert_eq!(status, StatusCode::CREATED, "{}", String::from_utf8_lossy(&body));
        serde_json::from_slice(&body).unwrap()
    }

    async fn post(&self, u: &User, channel: &str, text: &str, images: &[MessageImage]) -> Reply {
        let ids: Vec<String> = images.iter().map(|i| i.id.to_string()).collect();
        let body = json!({"content": text, "images": ids});
        send(&self.app, u, "POST", &format!("/channels/{channel}/messages"), Some(body)).await
    }

    async fn history(&self, u: &User, channel: &str) -> Vec<Message> {
        let uri = format!("/channels/{channel}/messages");
        serde_json::from_value(send(&self.app, u, "GET", &uri, None).await.body).unwrap()
    }

    /// O que `u` recebe ao baixar a imagem inteira e a miniatura.
    async fn sees(&self, u: &User, image: MessageImage) -> (StatusCode, StatusCode) {
        let uri = format!("/images/{}", image.id);
        (
            self.raw(Some(u), "GET", &uri, vec![]).await.0,
            self.raw(Some(u), "GET", &format!("{uri}/thumb"), vec![]).await.0,
        )
    }

    /// A conversa privada da ana com o caio.
    async fn dm(&self) -> String {
        let body = Some(json!({"user_id": self.caio.id}));
        let dm = send(&self.app, &self.ana, "POST", "/dms", body).await.body;
        dm["channel_id"].as_str().unwrap_or_else(|| panic!("{dm}")).to_owned()
    }

    async fn count(&self, table: &str) -> i64 {
        let sql = format!("SELECT count(*) FROM {table}");
        sqlx::query_scalar(&sql).fetch_one(&self.db).await.unwrap()
    }
}

const SEES: (StatusCode, StatusCode) = (StatusCode::OK, StatusCode::OK);
const BLIND: (StatusCode, StatusCode) = (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND);

/// Um JPEG com ruído, que quase não comprime: o arquivo tem mais de um pedaço de 256 KB.
fn noisy(width: u32, height: u32) -> Vec<u8> {
    let mut seed = 1_u32;
    encode(&RgbImage::from_fn(width, height, |_, _| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let [a, b, c, _] = seed.to_be_bytes();
        Rgb([a, b, c])
    }))
}

fn encode(pixels: &RgbImage) -> Vec<u8> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 88).encode_image(pixels).unwrap();
    out
}

fn small() -> Vec<u8> {
    encode(&RgbImage::from_pixel(40, 30, Rgb([200, 40, 10])))
}

#[sqlx::test(migrations = "../migrations")]
async fn images_go_with_the_message_to_everyone_in_the_channel(db: PgPool) {
    let s = setup(db).await;
    let (conn, mut hers) = s.state.hub.register(UserId(s.bia.id.parse().unwrap()), None);
    s.state.hub.subscribe(conn, GuildId(s.guild.parse().unwrap()));
    while hers.try_recv().is_ok() {}
    let first = s.upload(&s.ana, &s.text, noisy(900, 700)).await;
    let second = s.upload(&s.ana, &s.text, small()).await;
    assert_eq!((first.width, first.height), (900, 700));
    // A ordem é a da mensagem, e não a do envio.
    let sent = s.post(&s.ana, &s.text, "olha", &[second, first]).await;
    assert_eq!(sent.status, StatusCode::CREATED, "{}", sent.body);
    let sent: Message = serde_json::from_value(sent.body).unwrap();
    assert_eq!((sent.text(), &sent.images[..]), ("olha", &[second, first][..]));

    let event: Value = serde_json::from_str(&hers.try_recv().unwrap()).unwrap();
    assert_eq!(event["t"], "MESSAGE_CREATE");
    let arrived: Message = serde_json::from_value(event["d"].clone()).unwrap();
    assert_eq!(arrived.images, sent.images);

    s.post(&s.bia, &s.text, "bonito", &[]).await;
    let history = s.history(&s.bia, &s.text).await;
    assert_eq!(history[1].images, []);
    assert_eq!(history[0].images, sent.images);

    let uri = format!("/images/{}", first.id);
    let (status, headers, whole) = s.raw(Some(&s.bia), "GET", &uri, vec![]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(whole.len() > 600_000, "mais de dois pedaços: {}", whole.len());
    assert_eq!(headers[header::CONTENT_LENGTH], whole.len().to_string());
    let (status, thumb_headers, thumb) =
        s.raw(Some(&s.bia), "GET", &format!("{uri}/thumb"), vec![]).await;
    assert_eq!(status, StatusCode::OK);
    for headers in [headers, thumb_headers] {
        assert_eq!(headers[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(headers[header::CONTENT_DISPOSITION], "attachment");
        assert_eq!(headers[header::CONTENT_SECURITY_POLICY], "sandbox");
    }
    let size = |jpeg: &[u8]| {
        let image = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg).unwrap();
        (image.width(), image.height())
    };
    assert_eq!(size(&whole), (900, 700));
    assert_eq!(size(&thumb), (640, 497));
}

#[sqlx::test(migrations = "../migrations")]
async fn a_message_can_be_only_images(db: PgPool) {
    let s = setup(db).await;
    let image = s.upload(&s.ana, &s.text, small()).await;
    let r = s.post(&s.ana, &s.text, "  ", &[image]).await;
    assert_eq!(r.status, StatusCode::CREATED);
    // O app antigo, que não conhece as imagens, mostra isto.
    assert_eq!(r.body["content"], IMAGE_ONLY);
    let sent: Message = serde_json::from_value(r.body).unwrap();
    assert_eq!(sent.text(), "");
    assert_eq!(s.post(&s.ana, &s.text, "  ", &[]).await.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrations = "../migrations")]
async fn only_who_reads_the_conversation_sees_the_image(db: PgPool) {
    let s = setup(db).await;
    let image = s.upload(&s.ana, &s.text, small()).await;
    // Antes da mensagem, só quem enviou.
    assert_eq!(s.sees(&s.ana, image).await, SEES);
    assert_eq!(s.sees(&s.bia, image).await, BLIND);
    s.post(&s.ana, &s.text, "", &[image]).await;
    assert_eq!(s.sees(&s.bia, image).await, SEES);
    assert_eq!(s.sees(&s.caio, image).await, BLIND);
    let uri = format!("/images/{}", image.id);
    for (method, uri) in [
        ("GET", uri.clone()),
        ("GET", format!("{uri}/thumb")),
        ("POST", format!("/channels/{}/images", s.text)),
    ] {
        assert_eq!(s.raw(None, method, &uri, vec![]).await.0, StatusCode::UNAUTHORIZED, "{uri}");
    }

    let dm = s.dm().await;
    let private = s.upload(&s.caio, &dm, small()).await;
    s.post(&s.caio, &dm, "", &[private]).await;
    assert_eq!(s.sees(&s.ana, private).await, SEES);
    assert_eq!(s.sees(&s.bia, private).await, BLIND);

    // Quem sai do grupo deixa de ver.
    let leave = format!("/guilds/{}/members/@me", s.guild);
    assert_eq!(send(&s.app, &s.bia, "DELETE", &leave, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(s.sees(&s.bia, image).await, BLIND);
}

#[sqlx::test(migrations = "../migrations")]
async fn who_cannot_write_cannot_upload(db: PgPool) {
    let s = setup(db).await;
    assert_eq!(s.upload_status(&s.caio, &s.text, small()).await, StatusCode::NOT_FOUND);
    // A conversa da sala é como a de um canal de texto.
    s.upload(&s.ana, &s.voice, small()).await;

    // A amizade acabou: a conversa fica para ler.
    let dm = s.dm().await;
    let before = s.upload(&s.ana, &dm, small()).await;
    let unfriend = format!("/friends/{}", s.caio.id);
    send(&s.app, &s.ana, "DELETE", &unfriend, None).await;
    assert_eq!(s.upload_status(&s.ana, &dm, small()).await, StatusCode::FORBIDDEN);
    assert_eq!(s.post(&s.ana, &dm, "", &[before]).await.status, StatusCode::FORBIDDEN);

    let timeout = format!("/guilds/{}/members/{}/timeout", s.guild, s.bia.id);
    let r = send(&s.app, &s.ana, "PUT", &timeout, Some(json!({"duration": "5m"}))).await;
    assert!(r.status.is_success(), "{}", r.body);
    assert_eq!(s.upload_status(&s.bia, &s.text, small()).await, StatusCode::FORBIDDEN);
    assert_eq!(s.count("message_images").await, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_message_takes_only_the_free_images_of_its_author(db: PgPool) {
    let s = setup(db).await;
    let dm = s.dm().await;
    let mine = s.upload(&s.ana, &s.text, small()).await;
    let hers = s.upload(&s.bia, &s.text, small()).await;
    let elsewhere = s.upload(&s.ana, &dm, small()).await;
    let unknown = MessageImage { id: proto::ImageId(uuid::Uuid::now_v7()), ..mine };
    for (images, why) in [
        (vec![mine, hers], "de outra pessoa"),
        (vec![mine, elsewhere], "de outra conversa"),
        (vec![mine, mine], "repetida"),
        (vec![unknown], "que não existe"),
        (vec![mine; 5], "mais de quatro"),
    ] {
        let r = s.post(&s.ana, &s.text, "oi", &images).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{why}: {}", r.body);
    }
    // Nenhuma mensagem saiu pela metade, e a imagem continua livre.
    assert!(s.history(&s.ana, &s.text).await.is_empty());
    assert_eq!(s.post(&s.ana, &s.text, "oi", &[mine]).await.status, StatusCode::CREATED);
    let again = s.post(&s.ana, &s.text, "de novo", &[mine]).await;
    assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY, "já usada");
}

#[sqlx::test(migrations = "../migrations")]
async fn only_a_picture_that_fits_is_kept(db: PgPool) {
    let s = setup(db).await;
    let refused = StatusCode::UNPROCESSABLE_ENTITY;
    let too_wide = encode(&RgbImage::new(4097, 8));
    let zip = [small(), b"PK\x03\x04".to_vec()].concat();
    for body in [vec![], b"<svg onload=alert(1)>".to_vec(), vec![0; MAX_BYTES + 1], too_wide, zip] {
        let size = body.len();
        assert_eq!(s.upload_status(&s.ana, &s.text, body).await, refused, "{size} bytes");
    }
    assert_eq!(s.count("message_images").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_space_has_a_ceiling_for_all_and_for_each(db: PgPool) {
    let mut s = setup(db).await;
    // Sobra para uma imagem do maior tamanho em cada quinto, e nada mais.
    s.state.caps.images_mb = 27;
    s.app = router(s.state.clone());
    s.upload(&s.ana, &s.text, small()).await;
    let grow = async |who: &User, stored: i32| {
        sqlx::query("UPDATE message_images SET stored = $1 WHERE uploader_id = $2::uuid")
            .bind(stored)
            .bind(&who.id)
            .execute(&s.db)
            .await
            .unwrap();
    };
    // Quanto pode estar ocupado para ainda caber uma imagem do maior tamanho.
    let room = |cap: i32| cap - i32::try_from(MAX_BYTES).unwrap();
    grow(&s.ana, room(5_400_000) + 1).await;
    assert_eq!(s.upload_status(&s.ana, &s.text, small()).await, StatusCode::CONFLICT);
    grow(&s.ana, room(5_400_000)).await;
    s.upload(&s.ana, &s.text, small()).await;

    // A ana tem duas, e a bia, uma.
    s.upload(&s.bia, &s.text, small()).await;
    let dm = s.dm().await;
    grow(&s.ana, room(27_000_000) / 2).await;
    grow(&s.bia, 1).await;
    assert_eq!(s.upload_status(&s.caio, &dm, small()).await, StatusCode::CONFLICT, "acabou");
    grow(&s.bia, 0).await;
    s.upload(&s.caio, &dm, small()).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn an_image_counts_with_its_thumb(db: PgPool) {
    let s = setup(db).await;
    s.upload(&s.ana, &s.text, noisy(900, 700)).await;
    let counted: (i32, i32, i32, i32) = sqlx::query_as(
        "SELECT bytes, stored, octet_length(jpeg), octet_length(thumb)
         FROM message_images JOIN message_image_files ON image_id = id",
    )
    .fetch_one(&s.db)
    .await
    .unwrap();
    let (bytes, stored, jpeg, thumb) = counted;
    assert_eq!((bytes, stored), (jpeg, jpeg + thumb));
}

#[sqlx::test(migrations = "../migrations")]
async fn no_byte_is_lost_between_the_chunks(db: PgPool) {
    let s = setup(db).await;
    let image = s.upload(&s.ana, &s.text, small()).await;
    // Em volta de dois pedaços exatos de 256 KB. O conteúdo não importa para quem entrega.
    for size in [524_287, 524_288, 524_289] {
        let file: Vec<u8> = (0..size).map(|i: u32| u8::try_from(i % 251).unwrap()).collect();
        for sql in [
            "UPDATE message_image_files SET jpeg = $1",
            "UPDATE message_images SET bytes = octet_length($1)",
        ] {
            sqlx::query(sql).bind(&file).execute(&s.db).await.unwrap();
        }
        let uri = format!("/images/{}", image.id);
        let (status, _, got) = s.raw(Some(&s.ana), "GET", &uri, vec![]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(got == file, "{size} bytes viraram {}", got.len());
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn uploads_and_downloads_are_rate_limited(db: PgPool) {
    let s = setup(db).await;
    let image = s.upload(&s.ana, &s.text, small()).await;
    let user = UserId(s.ana.id.parse().unwrap());
    while s.state.limits.image.check(user).is_ok() {}
    while s.state.limits.image_download.check(user).is_ok() {}
    while s.state.limits.image_thumb.check(user).is_ok() {}
    let busy = StatusCode::TOO_MANY_REQUESTS;
    assert_eq!(s.upload_status(&s.ana, &s.text, small()).await, busy);
    assert_eq!(s.sees(&s.ana, image).await, (busy, busy));
}

#[sqlx::test(migrations = "../migrations")]
async fn an_upload_waits_for_a_free_slot(db: PgPool) {
    let s = setup(db).await;
    for slots in [s.state.image_uploads.clone(), s.state.image_turn.clone()] {
        let all = u32::try_from(slots.available_permits()).unwrap();
        let busy = slots.acquire_many(all).await.unwrap();
        let mut upload = std::pin::pin!(s.upload(&s.ana, &s.text, small()));
        let soon = std::time::Duration::from_millis(300);
        assert!(tokio::time::timeout(soon, &mut upload).await.is_err(), "sem vaga, espera");
        drop(busy);
        upload.await;
        assert_eq!(slots.available_permits(), all as usize, "a vaga volta");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn images_leave_with_the_message_or_when_nobody_sends_them(db: PgPool) {
    let s = setup(db).await;
    let [old, sent, waiting] = [
        s.upload(&s.ana, &s.text, small()).await,
        s.upload(&s.ana, &s.text, small()).await,
        s.upload(&s.ana, &s.text, small()).await,
    ];
    s.post(&s.ana, &s.text, "", &[sent]).await;
    for image in [old, sent] {
        sqlx::query(
            "UPDATE message_images SET created_at = now() - interval '61 minutes' WHERE id = $1",
        )
        .bind(image.id.0)
        .execute(&s.db)
        .await
        .unwrap();
    }
    assert_eq!(purge_images(&s.db).await.unwrap(), 1);
    assert_eq!(s.sees(&s.ana, old).await, BLIND);
    assert_eq!(s.sees(&s.ana, sent).await, SEES);
    assert_eq!(s.sees(&s.ana, waiting).await, SEES);

    // A mensagem vence, e a imagem e o arquivo vão com ela.
    let later = Utc::now() + chrono::TimeDelta::days(31);
    assert_eq!(purge(&s.db, 30, later).await.unwrap(), 1);
    assert_eq!(s.sees(&s.ana, sent).await, BLIND);
    assert_eq!(s.count("message_image_files").await, 1, "só a que espera");
}

#[sqlx::test(migrations = "../migrations")]
async fn the_history_survives_a_restore_without_the_files(db: PgPool) {
    let s = setup(db).await;
    let image = s.upload(&s.ana, &s.text, small()).await;
    s.post(&s.ana, &s.text, "", &[image]).await;
    sqlx::query("DELETE FROM message_image_files").execute(&s.db).await.unwrap();
    assert_eq!(s.history(&s.bia, &s.text).await[0].images, [image]);
    assert_eq!(s.sees(&s.bia, image).await, BLIND);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_read_only_channel_takes_no_image(db: PgPool) {
    let s = setup(db).await;
    let image = s.upload(&s.bia, &s.text, small()).await;
    s.post(&s.bia, &s.text, "", &[image]).await;
    let uri = format!("/channels/{}/restrictions", s.text);
    let muted = json!([{"target": {"user": s.bia.id}, "deny_send": true}]);
    let r = send(&s.app, &s.ana, "PUT", &uri, Some(muted)).await;
    assert!(r.status.is_success(), "{}", r.body);
    assert_eq!(s.upload_status(&s.bia, &s.text, small()).await, StatusCode::FORBIDDEN);
    assert_eq!(s.sees(&s.bia, image).await, SEES);
}

#[sqlx::test(migrations = "../migrations")]
async fn deleting_the_message_deletes_its_images_and_editing_keeps_them(db: PgPool) {
    let s = setup(db).await;
    let image = s.upload(&s.ana, &s.text, small()).await;
    let sent = s.post(&s.ana, &s.text, "olha", &[image]).await.body;
    let uri = format!("/channels/{}/messages/{}", s.text, sent["id"].as_str().unwrap());

    // Com imagem, o texto pode sair; a imagem fica.
    let edited = send(&s.app, &s.ana, "PATCH", &uri, Some(json!({"content": " "}))).await;
    assert_eq!(edited.status, StatusCode::OK, "{}", edited.body);
    let edited: Message = serde_json::from_value(edited.body).unwrap();
    assert_eq!((edited.content.as_str(), edited.text()), (IMAGE_ONLY, ""));
    assert_eq!(edited.images, [image]);
    assert_eq!(s.history(&s.bia, &s.text).await, [edited]);
    assert_eq!(s.sees(&s.bia, image).await, SEES);

    assert_eq!(send(&s.app, &s.ana, "DELETE", &uri, None).await.status, StatusCode::NO_CONTENT);
    let gone = (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND);
    assert_eq!(s.sees(&s.ana, image).await, gone);
    assert_eq!((s.count("message_images").await, s.count("message_image_files").await), (0, 0));
}
