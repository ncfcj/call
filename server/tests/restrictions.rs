//! Testes de integração da governança 04: restringir quem escreve ou modifica num canal de texto.

mod common;

use axum::{Router, http::StatusCode};
use common::{Reply, app, call, register};
use serde_json::{Value, json};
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

/// O servidor da ana (dona) com a bia (moderadora), o caio e a duda (membros), e dois canais de
/// texto: o `geral` e o `avisos`.
struct Setup {
    app: Router,
    db: PgPool,
    ana: User,
    bia: User,
    caio: User,
    duda: User,
    guild: String,
    geral: String,
    avisos: String,
    voice: String,
}

async fn setup(db: PgPool) -> Setup {
    let app = app(db.clone());
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    let (caio, duda) = (user(&app, "caio").await, user(&app, "duda").await);
    let guild = send(&app, &ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await.body;
    let g = guild["id"].as_str().unwrap().to_owned();
    let invite = format!("/invites/{}", guild["invite_code"].as_str().unwrap());
    for u in [&bia, &caio, &duda] {
        assert_eq!(send(&app, u, "POST", &invite, None).await.status, StatusCode::OK);
    }
    let role = format!("/guilds/{g}/members/{}/role", bia.id);
    let r = send(&app, &ana, "PUT", &role, Some(json!({"role": "moderator"}))).await;
    assert_eq!(r.status, StatusCode::OK);
    let body = json!({"name": "avisos", "kind": "text"});
    let avisos = send(&app, &ana, "POST", &format!("/guilds/{g}/channels"), Some(body)).await;
    let avisos = avisos.body["id"].as_str().unwrap().to_owned();
    let channels = send(&app, &ana, "GET", &format!("/guilds/{g}/channels"), None).await.body;
    let id_of = |name: &str| {
        channels.as_array().unwrap().iter().find(|c| c["name"] == name).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (geral, voice) = (id_of("geral"), id_of("Geral"));
    Setup { app, db, ana, bia, caio, duda, guild: g, geral, avisos, voice }
}

fn role(role: &str, send: bool, modify: bool) -> Value {
    json!({"target": {"role": role}, "deny_send": send, "deny_modify": modify})
}

fn person(u: &User, send: bool, modify: bool) -> Value {
    json!({"target": {"user": u.id}, "deny_send": send, "deny_modify": modify})
}

impl Setup {
    async fn restrict(&self, by: &User, channel: &str, list: Value) -> Reply {
        send(&self.app, by, "PUT", &format!("/channels/{channel}/restrictions"), Some(list)).await
    }

    async fn write(&self, u: &User, channel: &str) -> Reply {
        let uri = format!("/channels/{channel}/messages");
        send(&self.app, u, "POST", &uri, Some(json!({"content": "oi"}))).await
    }

    /// `can_send` e `can_modify` de um canal, como `u` os vê.
    async fn rights(&self, u: &User, channel: &str) -> (bool, bool) {
        let uri = format!("/guilds/{}/channels", self.guild);
        let channels = send(&self.app, u, "GET", &uri, None).await.body;
        let c = channels.as_array().unwrap().iter().find(|c| c["id"] == channel).unwrap();
        (c["can_send"].as_bool().unwrap(), c["can_modify"].as_bool().unwrap())
    }

    async fn moderation(&self, on: bool) {
        let uri = format!("/guilds/{}/moderation", self.guild);
        let body = Some(json!({"restrict_channels": on}));
        assert_eq!(send(&self.app, &self.ana, "PATCH", &uri, body).await.status, StatusCode::OK);
    }

    async fn set_role(&self, u: &User, role: &str) {
        let uri = format!("/guilds/{}/members/{}/role", self.guild, u.id);
        let r = send(&self.app, &self.ana, "PUT", &uri, Some(json!({"role": role}))).await;
        assert_eq!(r.status, StatusCode::OK);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn restricted_role_or_person_cannot_write_and_the_owner_always_can(db: PgPool) {
    let s = setup(db).await;
    let list = json!([
        role("member", true, false),
        role("moderator", true, true),
        person(&s.ana, true, true),
    ]);
    // O dono não restringe a si mesmo.
    assert_eq!(s.restrict(&s.ana, &s.geral, list).await.status, StatusCode::FORBIDDEN);

    let list = json!([role("member", true, false), role("moderator", true, false)]);
    let r = s.restrict(&s.ana, &s.geral, list).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);

    for u in [&s.caio, &s.bia] {
        let r = s.write(u, &s.geral).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN);
        assert_eq!(r.body["message"], "Você não pode escrever neste canal");
        assert_eq!(s.rights(u, &s.geral).await, (false, true), "can_send bate com a recusa");
        assert_eq!(s.write(u, &s.avisos).await.status, StatusCode::CREATED, "outro canal");
        assert_eq!(s.rights(u, &s.avisos).await, (true, true));
    }
    assert_eq!(s.write(&s.ana, &s.geral).await.status, StatusCode::CREATED, "o dono escreve");
    assert_eq!(s.rights(&s.ana, &s.geral).await, (true, true));

    // Só a duda, como pessoa, no `avisos`.
    let r = s.restrict(&s.ana, &s.avisos, json!([person(&s.duda, true, true)])).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(s.write(&s.duda, &s.avisos).await.status, StatusCode::FORBIDDEN);
    assert_eq!(s.rights(&s.duda, &s.avisos).await, (false, false));
    assert_eq!(s.write(&s.caio, &s.avisos).await.status, StatusCode::CREATED);

    // Ler continua liberado.
    let history = format!("/channels/{}/messages", s.avisos);
    assert_eq!(send(&s.app, &s.duda, "GET", &history, None).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn promoting_and_demoting_swaps_the_role_restrictions(db: PgPool) {
    let s = setup(db).await;
    let list = json!([role("member", true, false), person(&s.caio, false, true)]);
    assert_eq!(s.restrict(&s.ana, &s.geral, list).await.status, StatusCode::OK);
    assert_eq!(s.rights(&s.caio, &s.geral).await, (false, false));

    // Moderador: sai da restrição do cargo de membro, mas a dele como pessoa fica.
    s.set_role(&s.caio, "moderator").await;
    assert_eq!(s.rights(&s.caio, &s.geral).await, (true, false));
    assert_eq!(s.write(&s.caio, &s.geral).await.status, StatusCode::CREATED);

    s.set_role(&s.caio, "member").await;
    assert_eq!(s.write(&s.caio, &s.geral).await.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../migrations")]
async fn moderator_restricts_only_members_and_only_with_the_switch(db: PgPool) {
    let s = setup(db).await;
    let uri = format!("/channels/{}/restrictions", s.geral);
    let list = json!([role("member", true, false)]);
    assert_eq!(s.restrict(&s.bia, &s.geral, list.clone()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(send(&s.app, &s.bia, "GET", &uri, None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(s.restrict(&s.caio, &s.geral, list.clone()).await.status, StatusCode::FORBIDDEN);

    s.moderation(true).await;
    for forbidden in
        [role("moderator", true, false), person(&s.ana, true, false), person(&s.bia, true, false)]
    {
        let r = s.restrict(&s.bia, &s.geral, json!([forbidden])).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{forbidden}");
    }
    let r = s
        .restrict(
            &s.bia,
            &s.geral,
            json!([role("member", true, false), person(&s.duda, false, true)]),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);

    // O dono restringe os moderadores; a moderadora não consegue desfazer, nem trocando a lista.
    let all = json!([
        role("member", true, false),
        person(&s.duda, false, true),
        role("moderator", true, false)
    ]);
    assert_eq!(s.restrict(&s.ana, &s.geral, all.clone()).await.status, StatusCode::OK);
    let without_mods = json!([role("member", true, false), person(&s.duda, false, true)]);
    assert_eq!(s.restrict(&s.bia, &s.geral, without_mods).await.status, StatusCode::FORBIDDEN);
    // Mexer só no que ela pode, mantendo a linha do dono, passa.
    let keep = json!([
        role("member", false, true),
        person(&s.duda, false, true),
        role("moderator", true, false)
    ]);
    assert_eq!(s.restrict(&s.bia, &s.geral, keep).await.status, StatusCode::OK);

    let seen = send(&s.app, &s.bia, "GET", &uri, None).await;
    assert_eq!(seen.status, StatusCode::OK);
    assert_eq!(seen.body.as_array().unwrap().len(), 3);
    assert!(seen.body.as_array().unwrap().contains(&role("moderator", true, false)));

    let log: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT action, detail FROM moderation_log
         WHERE guild_id = $1::uuid AND action = 'restrictions' ORDER BY id",
    )
    .bind(&s.guild)
    .fetch_all(&s.db)
    .await
    .unwrap();
    assert_eq!(log.len(), 3);
    assert!(log.iter().all(|(_, detail)| detail.as_deref() == Some(s.geral.as_str())));
}

#[sqlx::test(migrations = "../migrations")]
async fn restriction_list_is_validated(db: PgPool) {
    let s = setup(db).await;
    let twice = json!([role("member", true, false), role("member", false, true)]);
    let r = s.restrict(&s.ana, &s.geral, twice).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "alvo repetido");

    let eve = user(&s.app, "eve").await;
    let r = s.restrict(&s.ana, &s.geral, json!([person(&eve, true, false)])).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "quem não é membro");

    let r = s.restrict(&s.ana, &s.voice, json!([])).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "canal de voz");

    let r = s.restrict(&eve, &s.geral, json!([])).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "de fora não vê o canal");

    // A linha de quem já saiu do servidor pode sair da lista.
    let r = s.restrict(&s.ana, &s.geral, json!([person(&s.duda, true, false)])).await;
    assert_eq!(r.status, StatusCode::OK);
    let leave = format!("/guilds/{}/members/@me", s.guild);
    assert_eq!(send(&s.app, &s.duda, "DELETE", &leave, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(s.restrict(&s.ana, &s.geral, json!([])).await.status, StatusCode::OK);

    // Linhas sem restrição nenhuma não ficam guardadas.
    let r = s.restrict(&s.ana, &s.geral, json!([role("member", false, false)])).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body, json!([]));
}
