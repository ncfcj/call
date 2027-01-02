//! Testes de integração de editar e apagar as próprias mensagens: quem pode, o que muda e quem fica
//! sabendo.

mod common;

use axum::{Router, http::StatusCode};
use call_server::{state::AppState, ws::hub::Outbound};
use common::{Reply, call, invite_path, register, router, state};
use proto::{ChannelId, GuildId, Message, ServerEvent, UserId};
use serde_json::{Value, json};
use sqlx::PgPool;

struct User {
    token: String,
    id: String,
}

/// O grupo da ana, com a bia e o caio dentro; a ana e a duda, que está fora, são amigas.
struct Setup {
    app: Router,
    state: AppState,
    db: PgPool,
    ana: User,
    bia: User,
    caio: User,
    duda: User,
    guild: String,
    geral: String,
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
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    let (caio, duda) = (user(&app, "caio").await, user(&app, "duda").await);
    let guild = send(&app, &ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await.body;
    let invite = invite_path(&app, &ana.token, &guild).await;
    for u in [&bia, &caio] {
        assert_eq!(send(&app, u, "POST", &invite, None).await.status, StatusCode::OK);
    }
    send(&app, &ana, "POST", "/friends/requests", Some(json!({"username": "duda"}))).await;
    let accept = format!("/friends/requests/{}/accept", ana.id);
    assert_eq!(send(&app, &duda, "POST", &accept, None).await.status, StatusCode::OK);
    let guild = guild["id"].as_str().unwrap().to_owned();
    let channels = send(&app, &ana, "GET", &format!("/guilds/{guild}/channels"), None).await.body;
    let id_of = |kind: &str| {
        let found = channels.as_array().unwrap().iter().find(|c| c["kind"] == kind);
        found.unwrap()["id"].as_str().unwrap().to_owned()
    };
    let (geral, voice) = (id_of("text"), id_of("voice"));
    Setup { app, state, db, ana, bia, caio, duda, guild, geral, voice }
}

impl Setup {
    /// Uma mensagem de `u`.
    async fn write(&self, u: &User, channel: &str, text: &str) -> Message {
        let uri = format!("/channels/{channel}/messages");
        let r = send(&self.app, u, "POST", &uri, Some(json!({"content": text}))).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
        serde_json::from_value(r.body).unwrap()
    }

    async fn edit(&self, u: &User, m: &Message, text: &str) -> Reply {
        let uri = format!("/channels/{}/messages/{}", m.channel_id, m.id);
        send(&self.app, u, "PATCH", &uri, Some(json!({"content": text}))).await
    }

    async fn delete(&self, u: &User, m: &Message) -> StatusCode {
        let uri = format!("/channels/{}/messages/{}", m.channel_id, m.id);
        send(&self.app, u, "DELETE", &uri, None).await.status
    }

    async fn history(&self, u: &User, channel: &str) -> Vec<Message> {
        let uri = format!("/channels/{channel}/messages");
        serde_json::from_value(send(&self.app, u, "GET", &uri, None).await.body).unwrap()
    }

    /// A conversa privada da ana com a duda.
    async fn dm(&self) -> String {
        let body = Some(json!({"user_id": self.duda.id}));
        let dm = send(&self.app, &self.ana, "POST", "/dms", body).await.body;
        dm["channel_id"].as_str().unwrap_or_else(|| panic!("{dm}")).to_owned()
    }

    async fn restrict(&self, u: &User, deny_send: bool, deny_modify: bool) {
        let uri = format!("/channels/{}/restrictions", self.geral);
        let restriction = json!({
            "target": {"user": u.id}, "deny_send": deny_send, "deny_modify": deny_modify,
        });
        let r = send(&self.app, &self.ana, "PUT", &uri, Some(json!([restriction]))).await;
        assert!(r.status.is_success(), "{}", r.body);
    }

    /// Uma conexão de `u`, já inscrita no grupo se ele for membro.
    fn connect(&self, u: &User, member: bool) -> tokio::sync::mpsc::Receiver<Outbound> {
        let (conn, mut events) = self.state.hub.register(UserId(u.id.parse().unwrap()), None);
        if member {
            self.state.hub.subscribe(conn, GuildId(self.guild.parse().unwrap()));
        }
        while events.try_recv().is_ok() {}
        events
    }
}

fn next(events: &mut tokio::sync::mpsc::Receiver<Outbound>) -> ServerEvent {
    serde_json::from_str(&events.try_recv().expect("nenhum evento")).unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn editing_changes_only_the_text_and_tells_the_group(db: PgPool) {
    let s = setup(db).await;
    for channel in [&s.geral, &s.voice] {
        let first = s.write(&s.bia, channel, "bom dai").await;
        let second = s.write(&s.caio, channel, "oi").await;
        let (mut hers, mut outsider) = (s.connect(&s.ana, true), s.connect(&s.duda, false));

        let r = s.edit(&s.bia, &first, "bom dia").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        let edited: Message = serde_json::from_value(r.body).unwrap();
        assert!(edited.edited_at > Some(first.created_at));
        let expected =
            Message { content: "bom dia".into(), edited_at: edited.edited_at, ..first.clone() };
        assert_eq!(edited, expected, "a data, o autor e o id são os mesmos");

        assert_eq!(next(&mut hers), ServerEvent::MessageUpdate(edited.clone()));
        assert!(outsider.try_recv().is_err(), "quem está fora do grupo não recebe");
        assert_eq!(s.history(&s.caio, channel).await, [edited.clone(), second]);

        let again = s.edit(&s.bia, &first, "bom dia!").await.body;
        let again: Message = serde_json::from_value(again).unwrap();
        assert!(again.edited_at > edited.edited_at);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn a_deleted_message_is_gone_for_everyone(db: PgPool) {
    let s = setup(db).await;
    let first = s.write(&s.bia, &s.geral, "ops").await;
    let second = s.write(&s.caio, &s.geral, "oi").await;
    let (mut hers, mut outsider) = (s.connect(&s.ana, true), s.connect(&s.duda, false));

    assert_eq!(s.delete(&s.bia, &first).await, StatusCode::NO_CONTENT);
    let gone = ServerEvent::MessageDelete { channel_id: first.channel_id, message_id: first.id };
    assert_eq!(next(&mut hers), gone);
    assert!(outsider.try_recv().is_err());
    assert_eq!(s.history(&s.caio, &s.geral).await, [second]);

    assert_eq!(s.delete(&s.bia, &first).await, StatusCode::NOT_FOUND, "já foi");
    assert_eq!(s.edit(&s.bia, &first, "volta").await.status, StatusCode::NOT_FOUND);
    assert!(hers.try_recv().is_err(), "nada mudou, nada a avisar");
}

#[sqlx::test(migrations = "../migrations")]
async fn a_private_message_changes_for_the_two_people_and_nobody_else(db: PgPool) {
    let s = setup(db).await;
    let dm = s.dm().await;
    let m = s.write(&s.ana, &dm, "oi").await;
    let (mut mine, mut hers) = (s.connect(&s.ana, false), s.connect(&s.duda, false));
    let mut others = s.connect(&s.bia, true);

    assert_eq!(s.edit(&s.ana, &m, "oi, duda").await.status, StatusCode::OK);
    assert_eq!(s.delete(&s.ana, &m).await, StatusCode::NO_CONTENT);
    for events in [&mut mine, &mut hers] {
        assert!(matches!(next(events), ServerEvent::MessageUpdate(e) if e.content == "oi, duda"));
        assert!(
            matches!(next(events), ServerEvent::MessageDelete { message_id, .. } if message_id == m.id)
        );
    }
    assert!(others.try_recv().is_err());
    assert_eq!(
        send(&s.app, &s.ana, "GET", "/dms", None).await.body[0]["last_message_id"],
        Value::Null
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_author_changes_a_message(db: PgPool) {
    let s = setup(db).await;
    let m = s.write(&s.bia, &s.geral, "oi").await;
    // Nem a dona do grupo, nem outro membro.
    for other in [&s.ana, &s.caio] {
        assert_eq!(s.edit(other, &m, "eu não disse isso").await.status, StatusCode::FORBIDDEN);
        assert_eq!(s.delete(other, &m).await, StatusCode::FORBIDDEN);
    }
    // Quem está fora não fica sabendo que ela existe.
    assert_eq!(s.edit(&s.duda, &m, "oi").await.status, StatusCode::NOT_FOUND);
    assert_eq!(s.delete(&s.duda, &m).await, StatusCode::NOT_FOUND);

    // A mensagem é procurada no canal do endereço, que é onde a permissão foi conferida.
    let elsewhere = Message { channel_id: ChannelId(s.voice.parse().unwrap()), ..m.clone() };
    assert_eq!(s.edit(&s.bia, &elsewhere, "oi").await.status, StatusCode::NOT_FOUND);
    assert_eq!(s.delete(&s.bia, &elsewhere).await, StatusCode::NOT_FOUND);
    assert_eq!(s.history(&s.bia, &s.geral).await, std::slice::from_ref(&m));

    // De uma conta apagada, a mensagem não é de ninguém.
    sqlx::query("UPDATE messages SET author_id = NULL").execute(&s.db).await.unwrap();
    assert_eq!(s.delete(&s.bia, &m).await, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_record_of_a_call_cannot_be_changed(db: PgPool) {
    let s = setup(db).await;
    let m = s.write(&s.ana, &s.dm().await, "Chamada perdida de ana").await;
    for kind in ["call_missed", "call_ended"] {
        sqlx::query("UPDATE messages SET kind = $1").bind(kind).execute(&s.db).await.unwrap();
        assert_eq!(s.edit(&s.ana, &m, "não liguei").await.status, StatusCode::FORBIDDEN);
        assert_eq!(s.delete(&s.ana, &m).await, StatusCode::FORBIDDEN, "{kind}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn the_restriction_to_modify_is_apart_from_the_one_to_write(db: PgPool) {
    let s = setup(db).await;
    let m = s.write(&s.bia, &s.geral, "oi").await;
    s.restrict(&s.bia, false, true).await;
    assert_eq!(s.edit(&s.bia, &m, "olá").await.status, StatusCode::FORBIDDEN);
    assert_eq!(s.delete(&s.bia, &m).await, StatusCode::FORBIDDEN);

    s.restrict(&s.bia, true, false).await;
    assert_eq!(s.edit(&s.bia, &m, "olá").await.status, StatusCode::OK);
    assert_eq!(s.delete(&s.bia, &m).await, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn who_cannot_talk_to_the_others_still_deletes_but_does_not_edit(db: PgPool) {
    let s = setup(db).await;
    let m = s.write(&s.bia, &s.geral, "oi").await;
    sqlx::query("UPDATE guild_members SET timeout_until = now() + interval '1 hour' WHERE user_id = $1::uuid")
        .bind(&s.bia.id)
        .execute(&s.db)
        .await
        .unwrap();
    assert_eq!(s.edit(&s.bia, &m, "olá").await.status, StatusCode::FORBIDDEN);
    assert_eq!(s.delete(&s.bia, &m).await, StatusCode::NO_CONTENT);

    let m = s.write(&s.duda, &s.dm().await, "oi").await;
    let friend = format!("/friends/{}", s.ana.id);
    assert!(send(&s.app, &s.duda, "DELETE", &friend, None).await.status.is_success());
    assert_eq!(s.edit(&s.duda, &m, "olá").await.status, StatusCode::FORBIDDEN);
    assert_eq!(s.delete(&s.duda, &m).await, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn an_edit_follows_the_rules_of_a_new_message(db: PgPool) {
    let s = setup(db).await;
    let m = s.write(&s.bia, &s.geral, "oi").await;
    for bad in [" \n".to_owned(), "a".repeat(4001)] {
        assert_eq!(s.edit(&s.bia, &m, &bad).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(s.edit(&s.bia, &m, &"a".repeat(4000)).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn edits_count_in_the_limit_of_messages(db: PgPool) {
    let s = setup(db).await;
    let m = s.write(&s.bia, &s.geral, "oi").await;
    let mut last = StatusCode::OK;
    for n in 0..15 {
        last = s.edit(&s.bia, &m, &format!("oi {n}")).await.status;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}
