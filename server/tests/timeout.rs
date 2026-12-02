//! Testes de integração da governança 03: timeout com prazo e remover da chamada, com o LiveKit
//! de mentira no lugar da API.

mod common;

use std::sync::Arc;

use axum::{Router, http::StatusCode};
use base64::{Engine, engine::general_purpose::STANDARD};
use common::{FakeRooms, LIVEKIT_KEY, LIVEKIT_SECRET, Reply, call, register, router};
use livekit_api::access_token::AccessToken;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

struct User {
    token: String,
    id: String,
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

/// O servidor da ana com a bia e o caio dentro, e os ids do servidor, do texto e da voz.
struct Setup {
    app: Router,
    rooms: Arc<FakeRooms>,
    db: PgPool,
    ana: User,
    bia: User,
    caio: User,
    guild: String,
    text: String,
    voice: String,
}

async fn setup(db: PgPool) -> Setup {
    let (state, rooms) = common::state_with_rooms(db.clone());
    let app = router(state);
    let (ana, bia, caio) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);
    let guild = send(&app, &ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await.body;
    let invite = format!("/invites/{}", guild["invite_code"].as_str().unwrap());
    for u in [&bia, &caio] {
        assert_eq!(send(&app, u, "POST", &invite, None).await.status, StatusCode::OK);
    }
    let g = guild["id"].as_str().unwrap().to_owned();
    let channels = send(&app, &ana, "GET", &format!("/guilds/{g}/channels"), None).await.body;
    let id_of = |kind: &str| {
        channels.as_array().unwrap().iter().find(|c| c["kind"] == kind).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (text, voice) = (id_of("text"), id_of("voice"));
    Setup { app, rooms, db, ana, bia, caio, guild: g, text, voice }
}

impl Setup {
    fn timeout_uri(&self, u: &User) -> String {
        format!("/guilds/{}/members/{}/timeout", self.guild, u.id)
    }

    async fn timeout(&self, by: &User, target: &User, duration: &str) -> Reply {
        let body = Some(json!({"duration": duration}));
        send(&self.app, by, "PUT", &self.timeout_uri(target), body).await
    }

    async fn message(&self, u: &User) -> Reply {
        let uri = format!("/channels/{}/messages", self.text);
        send(&self.app, u, "POST", &uri, Some(json!({"content": "oi"}))).await
    }

    async fn voice_token(&self, u: &User) -> Reply {
        send(&self.app, u, "POST", &format!("/channels/{}/voice/token", self.voice), None).await
    }

    async fn remove_from_call(&self, by: &User, target: &User, channel: &str) -> StatusCode {
        let uri = format!("/channels/{channel}/voice/participants/{}", target.id);
        send(&self.app, by, "DELETE", &uri, None).await.status
    }

    async fn moderation(&self, switches: Value) {
        let uri = format!("/guilds/{}/moderation", self.guild);
        assert_eq!(
            send(&self.app, &self.ana, "PATCH", &uri, Some(switches)).await.status,
            StatusCode::OK
        );
    }

    async fn make_moderator(&self, u: &User) {
        let uri = format!("/guilds/{}/members/{}/role", self.guild, u.id);
        let body = Some(json!({"role": "moderator"}));
        assert_eq!(send(&self.app, &self.ana, "PUT", &uri, body).await.status, StatusCode::OK);
    }

    /// Webhook como o LiveKit manda: corpo JSON e um JWT com o SHA-256 do corpo.
    async fn joined(&self, u: &User) {
        let body = json!({
            "event": "participant_joined",
            "id": format!("EV_{}", u.id),
            "room": {"name": self.voice, "sid": "RM_1"},
            "participant": {"sid": format!("PA_{}", u.id), "identity": u.id},
        });
        let hash = STANDARD.encode(Sha256::digest(body.to_string().as_bytes()));
        let jwt = AccessToken::with_api_key(LIVEKIT_KEY, LIVEKIT_SECRET)
            .with_sha256(&hash)
            .to_jwt()
            .unwrap();
        let r = call(&self.app, "POST", "/livekit/webhook", Some(body), Some(&jwt), None).await;
        assert_eq!(r.status, StatusCode::OK);
    }

    fn removed(&self, u: &User) -> (String, String) {
        (self.voice.clone(), u.id.clone())
    }

    async fn log(&self) -> Vec<(String, Option<String>)> {
        sqlx::query_as(
            "SELECT action, detail FROM moderation_log WHERE guild_id = $1::uuid ORDER BY id",
        )
        .bind(&self.guild)
        .fetch_all(&self.db)
        .await
        .unwrap()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn timeout_blocks_messages_and_voice_until_it_ends(db: PgPool) {
    let s = setup(db).await;
    let r = s.timeout(&s.ana, &s.bia, "5m").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body["timeout_until"].is_string(), "{}", r.body);

    for r in [s.message(&s.bia).await, s.voice_token(&s.bia).await] {
        assert_eq!(r.status, StatusCode::FORBIDDEN);
        assert_eq!(r.body["code"], "forbidden");
        assert!(r.body["message"].as_str().unwrap().contains("timeout até"), "{}", r.body);
    }
    assert_eq!(s.message(&s.caio).await.status, StatusCode::CREATED, "os outros seguem");
    let history =
        send(&s.app, &s.bia, "GET", &format!("/channels/{}/messages", s.text), None).await;
    assert_eq!(history.status, StatusCode::OK, "de timeout, ainda lê");

    // O relógio do banco passa do prazo.
    sqlx::query(
        "UPDATE guild_members SET timeout_until = now() - interval '1 second'
         WHERE user_id = $1::uuid",
    )
    .bind(&s.bia.id)
    .execute(&s.db)
    .await
    .unwrap();
    assert_eq!(s.message(&s.bia).await.status, StatusCode::CREATED);
    assert_eq!(s.voice_token(&s.bia).await.status, StatusCode::OK);
    let members = send(&s.app, &s.ana, "GET", &format!("/guilds/{}/members", s.guild), None).await;
    let bia =
        members.body.as_array().unwrap().iter().find(|m| m["user"]["id"] == s.bia.id.as_str());
    assert_eq!(bia.unwrap()["timeout_until"], Value::Null, "prazo vencido não aparece");
}

#[sqlx::test(migrations = "../migrations")]
async fn timeout_can_be_lifted_before_its_end(db: PgPool) {
    let s = setup(db).await;
    assert_eq!(s.timeout(&s.ana, &s.bia, "1w").await.status, StatusCode::OK);
    let r = send(&s.app, &s.ana, "DELETE", &s.timeout_uri(&s.bia), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["timeout_until"], Value::Null);
    assert_eq!(s.message(&s.bia).await.status, StatusCode::CREATED);
    assert_eq!(
        s.log().await,
        [("timeout".to_owned(), Some("1w".to_owned())), ("timeout_clear".to_owned(), None)]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn timeout_follows_the_permission_matrix(db: PgPool) {
    let s = setup(db).await;
    assert_eq!(s.timeout(&s.caio, &s.bia, "5m").await.status, StatusCode::FORBIDDEN, "membro");
    s.make_moderator(&s.bia).await;
    assert_eq!(
        s.timeout(&s.bia, &s.caio, "5m").await.status,
        StatusCode::FORBIDDEN,
        "sem o interruptor"
    );
    s.moderation(json!({"timeout": true})).await;
    assert_eq!(s.timeout(&s.bia, &s.ana, "5m").await.status, StatusCode::FORBIDDEN, "o dono");
    assert_eq!(s.timeout(&s.bia, &s.bia, "5m").await.status, StatusCode::FORBIDDEN, "si mesma");
    assert_eq!(s.timeout(&s.ana, &s.ana, "5m").await.status, StatusCode::FORBIDDEN, "dono em si");
    let r = s.timeout(&s.bia, &s.caio, "2h").await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "prazo fora da lista");
    assert_eq!(s.timeout(&s.bia, &s.caio, "1h").await.status, StatusCode::OK);
    let eve = user(&s.app, "eve").await;
    assert_eq!(s.timeout(&s.ana, &eve, "5m").await.status, StatusCode::NOT_FOUND, "de fora");
}

#[sqlx::test(migrations = "../migrations")]
async fn timeout_takes_the_person_out_of_the_call(db: PgPool) {
    let s = setup(db).await;
    s.joined(&s.bia).await;
    assert!(s.rooms.removed().is_empty(), "membro sem timeout entra");
    assert_eq!(s.timeout(&s.ana, &s.bia, "5m").await.status, StatusCode::OK);
    assert_eq!(s.rooms.removed(), [s.removed(&s.bia)]);
}

#[sqlx::test(migrations = "../migrations")]
async fn remove_from_call_calls_livekit_with_room_and_identity(db: PgPool) {
    let s = setup(db).await;
    assert_eq!(
        s.remove_from_call(&s.caio, &s.bia, &s.voice).await,
        StatusCode::FORBIDDEN,
        "membro"
    );
    s.make_moderator(&s.caio).await;
    assert_eq!(
        s.remove_from_call(&s.caio, &s.bia, &s.voice).await,
        StatusCode::FORBIDDEN,
        "sem o interruptor"
    );
    s.moderation(json!({"remove_from_voice": true})).await;
    assert_eq!(
        s.remove_from_call(&s.caio, &s.ana, &s.voice).await,
        StatusCode::FORBIDDEN,
        "o dono"
    );
    assert_eq!(
        s.remove_from_call(&s.ana, &s.bia, &s.text).await,
        StatusCode::UNPROCESSABLE_ENTITY,
        "canal de texto"
    );
    assert!(s.rooms.removed().is_empty());

    assert_eq!(s.remove_from_call(&s.caio, &s.bia, &s.voice).await, StatusCode::NO_CONTENT);
    assert_eq!(s.rooms.removed(), [s.removed(&s.bia)]);
    assert_eq!(
        s.log().await,
        [("role".to_owned(), Some("moderator".to_owned())), ("remove_from_voice".to_owned(), None)]
    );
    // Remover da chamada não impede de voltar.
    assert_eq!(s.voice_token(&s.bia).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn joining_without_permission_is_removed_again(db: PgPool) {
    let s = setup(db).await;
    // De timeout, com um token emitido antes.
    assert_eq!(s.timeout(&s.ana, &s.bia, "5m").await.status, StatusCode::OK);
    s.joined(&s.bia).await;
    assert_eq!(s.rooms.removed(), [s.removed(&s.bia)]);

    // Expulso, também com um token antigo.
    let kick = format!("/guilds/{}/members/{}", s.guild, s.caio.id);
    assert_eq!(send(&s.app, &s.ana, "DELETE", &kick, None).await.status, StatusCode::NO_CONTENT);
    s.joined(&s.caio).await;
    assert_eq!(s.rooms.removed(), [s.removed(&s.bia), s.removed(&s.caio)]);

    // O dono entra normalmente.
    s.joined(&s.ana).await;
    assert_eq!(s.rooms.removed().len(), 2);
}
