//! Testes de integração dos convites gerados: quem gera, uso único, limite de entradas, prazo e
//! o código fixo, que foi aposentado.

mod common;

use axum::{Router, http::StatusCode};
use common::{Reply, app, call, invite_path, register};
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

/// O servidor da ana (dona) com a bia (moderadora) e o caio (membro), por um convite gerado.
async fn setup(app: &Router) -> (User, User, User, String) {
    let (ana, bia, caio) =
        (user(app, "ana").await, user(app, "bia").await, user(app, "caio").await);
    let guild = send(app, &ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await.body;
    let g = guild["id"].as_str().unwrap().to_owned();
    let open = invite_path(app, &ana.token, &guild).await;
    for u in [&bia, &caio] {
        assert_eq!(send(app, u, "POST", &open, None).await.status, StatusCode::OK);
    }
    let role = format!("/guilds/{g}/members/{}/role", bia.id);
    let r = send(app, &ana, "PUT", &role, Some(json!({"role": "moderator"}))).await;
    assert_eq!(r.status, StatusCode::OK);
    (ana, bia, caio, g)
}

async fn invite(app: &Router, u: &User, g: &str, body: Value) -> Reply {
    send(app, u, "POST", &format!("/guilds/{g}/invites"), Some(body)).await
}

async fn join(app: &Router, u: &User, code: &str) -> StatusCode {
    send(app, u, "POST", &format!("/invites/{code}"), None).await.status
}

#[sqlx::test(migrations = "../migrations")]
async fn only_owner_and_moderators_generate_valid_invites(db: PgPool) {
    let app = app(db);
    let (ana, bia, caio, g) = setup(&app).await;
    let single = json!({"expires_in": "7d", "max_uses": 1});

    let r = invite(&app, &caio, &g, single.clone()).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "membro comum não gera");
    for bad in
        [json!({"expires_in": "1h", "max_uses": 0}), json!({"expires_in": "1h", "max_uses": 101})]
    {
        assert_eq!(invite(&app, &ana, &g, bad).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let r = invite(&app, &ana, &g, json!({"expires_in": "2h"})).await;
    assert!(r.status.is_client_error(), "prazo fora da lista");

    let r = invite(&app, &bia, &g, single).await;
    assert_eq!(r.status, StatusCode::CREATED, "moderador gera");
    assert_eq!(r.body["guild_id"], g.as_str());
    assert_eq!(r.body["max_uses"], 1);
    assert_eq!(r.body["uses"], 0);
    assert_eq!(r.body["code"].as_str().unwrap().len(), 8);
    assert!(r.body["expires_at"].is_string());

    let r = invite(&app, &ana, &g, json!({"expires_in": "30m"})).await;
    assert_eq!(r.status, StatusCode::CREATED, "dono gera, sem limite de entradas");
    assert_eq!(r.body["max_uses"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn single_use_lets_one_person_in_and_members_do_not_spend_it(db: PgPool) {
    let app = app(db.clone());
    let (ana, _, caio, g) = setup(&app).await;
    let code =
        invite(&app, &ana, &g, json!({"expires_in": "7d", "max_uses": 1})).await.body["code"]
            .as_str()
            .unwrap()
            .to_owned();

    assert_eq!(join(&app, &caio, &code).await, StatusCode::OK, "quem já é membro passa");
    let uses: i32 = sqlx::query_scalar("SELECT uses FROM guild_invites WHERE code = $1")
        .bind(&code)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(uses, 0, "e não gasta a entrada");

    let (dani, edu) = (user(&app, "dani").await, user(&app, "edu").await);
    // Os dois ao mesmo tempo: só um entra.
    let (a, b) = tokio::join!(join(&app, &dani, &code), join(&app, &edu, &code));
    let mut got = [a, b];
    got.sort();
    assert_eq!(got, [StatusCode::OK, StatusCode::NOT_FOUND]);

    let members = send(&app, &ana, "GET", &format!("/guilds/{g}/members"), None).await.body;
    let ids: Vec<&str> =
        members.as_array().unwrap().iter().map(|m| m["user"]["id"].as_str().unwrap()).collect();
    assert_eq!(ids.contains(&dani.id.as_str()) as u8 + ids.contains(&edu.id.as_str()) as u8, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn limited_invite_stops_at_the_last_use_and_at_the_deadline(db: PgPool) {
    let app = app(db.clone());
    let (ana, _, _, g) = setup(&app).await;
    let code =
        invite(&app, &ana, &g, json!({"expires_in": "1h", "max_uses": 2})).await.body["code"]
            .as_str()
            .unwrap()
            .to_owned();
    let (dani, edu, fabi) =
        (user(&app, "dani").await, user(&app, "edu").await, user(&app, "fabi").await);
    assert_eq!(join(&app, &dani, &code).await, StatusCode::OK);
    assert_eq!(join(&app, &edu, &code).await, StatusCode::OK);
    assert_eq!(join(&app, &fabi, &code).await, StatusCode::NOT_FOUND, "esgotado");

    let open = invite(&app, &ana, &g, json!({"expires_in": "30m"})).await.body["code"]
        .as_str()
        .unwrap()
        .to_owned();
    sqlx::query(
        "UPDATE guild_invites SET expires_at = now() - interval '1 second' WHERE code = $1",
    )
    .bind(&open)
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(join(&app, &fabi, &open).await, StatusCode::NOT_FOUND, "vencido");
    assert_eq!(join(&app, &fabi, "inventado").await, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn owner_and_moderators_see_the_history_and_revoke(db: PgPool) {
    let app = app(db.clone());
    let (ana, bia, caio, g) = setup(&app).await;
    let list = format!("/guilds/{g}/invites");
    let code = |r: Reply| r.body["code"].as_str().unwrap().to_owned();
    let r = invite(&app, &bia, &g, json!({"expires_in": "7d", "max_uses": 1, "note": "  Primo  "}))
        .await;
    assert_eq!(r.body["note"], "Primo", "a observação volta sem os espaços");
    let week = code(r);
    let hour = code(invite(&app, &ana, &g, json!({"expires_in": "1h"})).await);
    let used = code(invite(&app, &ana, &g, json!({"expires_in": "1d", "max_uses": 1})).await);
    let dani = user(&app, "dani").await;
    assert_eq!(join(&app, &dani, &used).await, StatusCode::OK);
    let long = json!({"expires_in": "1h", "note": "a".repeat(101)});
    assert_eq!(invite(&app, &ana, &g, long).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    assert_eq!(send(&app, &caio, "GET", &list, None).await.status, StatusCode::FORBIDDEN);
    let r = send(&app, &bia, "GET", &list, None).await;
    assert_eq!(r.status, StatusCode::OK, "moderador vê o histórico");
    let codes: Vec<&str> =
        r.body.as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap()).collect();
    // O segundo é o convite aberto do `setup`, de 7 dias, gerado antes do `week`.
    assert_eq!(codes.len(), 4);
    assert_eq!(
        (codes[0], codes[2], codes[3]),
        (hour.as_str(), week.as_str(), used.as_str()),
        "os ativos do que vence antes, e o esgotado depois deles"
    );

    let revoke = format!("{list}/{week}");
    assert_eq!(send(&app, &caio, "DELETE", &revoke, None).await.status, StatusCode::FORBIDDEN);
    let r = send(&app, &ana, "DELETE", &revoke, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "o dono revoga o convite da moderadora");
    assert_eq!(send(&app, &ana, "DELETE", &revoke, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(join(&app, &user(&app, "edu").await, &week).await, StatusCode::NOT_FOUND);
    let history = send(&app, &ana, "GET", &list, None).await.body;
    let revoked = history.as_array().unwrap().iter().find(|i| i["code"] == week.as_str()).unwrap();
    assert_eq!(revoked["revoked"], true, "o revogado fica no histórico");
    assert_eq!(revoked["note"], "Primo");

    // O código de outro servidor não é revogado por aqui.
    let outro = send(&app, &caio, "POST", "/guilds", Some(json!({"name": "Outro"}))).await.body;
    let og = outro["id"].as_str().unwrap();
    let other = code(invite(&app, &caio, og, json!({"expires_in": "1h"})).await);
    let r = send(&app, &ana, "DELETE", &format!("{list}/{other}"), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(join(&app, &user(&app, "fabi").await, &other).await, StatusCode::OK);

    // O expurgo só apaga o que venceu há mais de 30 dias.
    sqlx::query("UPDATE guild_invites SET expires_at = now() - interval '31 days' WHERE code = $1")
        .bind(&hour)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(call_server::retention::purge_invites(&db).await.unwrap(), 1);
    let left: Vec<String> =
        sqlx::query_scalar("SELECT code FROM guild_invites").fetch_all(&db).await.unwrap();
    assert!(!left.contains(&hour) && left.contains(&used) && left.contains(&week));
}
