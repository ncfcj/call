//! Testes de integração da autenticação, contra um Postgres de verdade.
//!
//! `#[sqlx::test]` cria um banco novo por teste (a partir de `DATABASE_URL`) e aplica as
//! migrations. Rode com o `docker compose up -d` ligado.

mod common;

use axum::{Router, http::StatusCode};
use common::{Reply, app, call, register};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrations = "../migrations")]
async fn register_opens_a_session(db: PgPool) {
    let app = app(db);
    let r = register(&app, "  Fulano ").await;

    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.body["user"]["username"], "fulano", "username normalizado");
    assert_eq!(r.body["expires_in"], 900);
    assert!(r.body.get("password_hash").is_none());

    let cookie = r.set_cookie.unwrap();
    for attr in ["HttpOnly", "Secure", "SameSite=Lax", "Path=/auth", "Max-Age="] {
        assert!(cookie.contains(attr), "cookie sem {attr}: {cookie}");
    }

    let token = r.body["access_token"].as_str().unwrap();
    let me = call(&app, "GET", "/users/@me", None, Some(token), None).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["username"], "fulano");
}

#[sqlx::test(migrations = "../migrations")]
async fn duplicate_username_is_rejected_case_insensitively(db: PgPool) {
    let app = app(db);
    assert_eq!(register(&app, "fulano").await.status, StatusCode::CREATED);
    let r = register(&app, "FULANO").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["code"], "username_taken");
}

#[sqlx::test(migrations = "../migrations")]
async fn invalid_input_is_a_validation_error(db: PgPool) {
    let app = app(db);
    let body = |login: &str, username: &str, display_name: &str, password: &str| json!({"login": login, "username": username, "display_name": display_name, "password": password});
    let cases = [
        body("entra", "a", "X", "senha-forte-1"),
        body("entra", "com espaco", "X", "senha-forte-1"),
        body("entra", "fulano", "  ", "senha-forte-1"),
        body("entra", "fulano", "X", "curta"),
        body("e", "fulano", "X", "senha-forte-1"),
        body("com espaco", "fulano", "X", "senha-forte-1"),
        // Sem o login (o app de antes do login separado).
        json!({"username": "fulano", "display_name": "X", "password": "senha-forte-1"}),
        // O login igual ao nome público seria a credencial à vista de todos.
        body("Fulano", "fulano", "X", "senha-forte-1"),
    ];
    for body in cases {
        let r = call(&app, "POST", "/auth/register", Some(body.clone()), None, None).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(r.body["code"], "validation");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn login_checks_the_password(db: PgPool) {
    let app = app(db);
    register(&app, "fulano").await;

    let ok = json!({"login": "Login_Fulano", "password": "senha-forte-1"});
    let r = call(&app, "POST", "/auth/login", Some(ok), None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.refresh_cookie.is_some());
    assert_eq!(r.body["user"]["username"], "fulano");

    // Senha errada, usuário inexistente e o nome público no lugar do login dão a mesma resposta.
    for body in [
        json!({"login": "login_fulano", "password": "senha-errada"}),
        json!({"login": "ninguem", "password": "senha-forte-1"}),
        json!({"login": "fulano", "password": "senha-forte-1"}),
    ] {
        let r = call(&app, "POST", "/auth/login", Some(body), None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        assert_eq!(r.body["code"], "invalid_credentials");
        assert!(r.set_cookie.is_none());
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn refresh_rotates_the_token(db: PgPool) {
    let app = app(db);
    let first = register(&app, "fulano").await.refresh_cookie.unwrap();

    let r = call(&app, "POST", "/auth/refresh", None, None, Some(&first)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["user"]["username"], "fulano");
    let second = r.refresh_cookie.unwrap();
    assert_ne!(first, second);

    let me = call(&app, "GET", "/users/@me", None, r.body["access_token"].as_str(), None).await;
    assert_eq!(me.status, StatusCode::OK);

    // Depois que o novo foi usado, o velho dá 401, mas na janela não derruba a sessão.
    let third = refresh(&app, &second).await.refresh_cookie.unwrap();
    let stale = refresh(&app, &first).await;
    assert_eq!(stale.status, StatusCode::UNAUTHORIZED);
    assert!(stale.set_cookie.is_none(), "não pode apagar o cookie novo da outra aba");
    assert_eq!(refresh(&app, &third).await.status, StatusCode::OK);
}

async fn refresh(app: &Router, cookie: &str) -> Reply {
    call(app, "POST", "/auth/refresh", None, None, Some(cookie)).await
}

/// Envelhece os usos: a janela de tolerância passou, na mesma ordem.
async fn an_hour_later(db: &PgPool) {
    sqlx::query("UPDATE refresh_tokens SET used_at = used_at - interval '1 hour'")
        .execute(db)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn repeating_a_refresh_gives_the_same_answer(db: PgPool) {
    let app = app(db);
    let first = register(&app, "fulano").await.refresh_cookie.unwrap();

    // Duas abas ao mesmo tempo, e mais um pedido repetido logo depois.
    let (a, b) = tokio::join!(refresh(&app, &first), refresh(&app, &first));
    let next = a.refresh_cookie.unwrap();
    assert_eq!(b.refresh_cookie.as_deref(), Some(next.as_str()));
    let again = refresh(&app, &first).await;
    assert_eq!(again.status, StatusCode::OK);
    assert_eq!(again.refresh_cookie.as_deref(), Some(next.as_str()));

    assert_eq!(refresh(&app, &next).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_lost_answer_does_not_end_the_session(db: PgPool) {
    let app = app(db.clone());
    let first = register(&app, "fulano").await.refresh_cookie.unwrap();

    // Duas respostas seguidas se perdem, com uma hora sem rede depois de cada uma.
    refresh(&app, &first).await;
    an_hour_later(&db).await;
    refresh(&app, &first).await;
    an_hour_later(&db).await;

    let r = refresh(&app, &first).await;
    assert_eq!(r.status, StatusCode::OK);
    // A resposta de agora também pode ser repetida, e a sessão segue dela.
    let next = r.refresh_cookie.unwrap();
    assert_eq!(refresh(&app, &first).await.refresh_cookie.as_deref(), Some(next.as_str()));
    assert_eq!(refresh(&app, &next).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_thief_with_the_old_token_loses_the_session_when_the_owner_returns(db: PgPool) {
    let app = app(db.clone());
    let first = register(&app, "fulano").await.refresh_cookie.unwrap();
    let owner = refresh(&app, &first).await.refresh_cookie.unwrap();
    an_hour_later(&db).await;
    let thief = refresh(&app, &first).await.refresh_cookie.unwrap();
    assert_ne!(owner, thief);

    // O dono volta com o token que o ladrão fez ser trocado: a família inteira cai.
    assert_eq!(refresh(&app, &owner).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(refresh(&app, &thief).await.status, StatusCode::UNAUTHORIZED);
}

/// Um sucessor emitido pela versão anterior do servidor não se calcula de novo.
#[sqlx::test(migrations = "../migrations")]
async fn an_answer_from_the_previous_version_is_replaced_after_the_window(db: PgPool) {
    let app = app(db.clone());
    let first = register(&app, "fulano").await.refresh_cookie.unwrap();
    refresh(&app, &first).await;
    sqlx::query("UPDATE refresh_tokens SET token_hash = 'sorteado' WHERE used_at IS NULL")
        .execute(&db)
        .await
        .unwrap();

    assert_eq!(refresh(&app, &first).await.status, StatusCode::UNAUTHORIZED);
    an_hour_later(&db).await;
    assert_eq!(refresh(&app, &first).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn reusing_an_old_token_revokes_the_whole_family(db: PgPool) {
    let app = app(db.clone());
    let first = register(&app, "fulano").await.refresh_cookie.unwrap();
    let second = refresh(&app, &first).await.refresh_cookie.unwrap();
    let third = refresh(&app, &second).await.refresh_cookie.unwrap();

    // O token velho volta bem depois da janela, com o sucessor já usado (roubo).
    an_hour_later(&db).await;
    assert_eq!(refresh(&app, &first).await.status, StatusCode::UNAUTHORIZED);

    // O token mais novo, que era válido, também morreu.
    assert_eq!(refresh(&app, &third).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../migrations")]
async fn expired_refresh_token_is_rejected(db: PgPool) {
    let app = app(db.clone());
    let token = register(&app, "fulano").await.refresh_cookie.unwrap();
    sqlx::query("UPDATE refresh_tokens SET expires_at = now() - interval '1 second'")
        .execute(&db)
        .await
        .unwrap();
    let r = call(&app, "POST", "/auth/refresh", None, None, Some(&token)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../migrations")]
async fn logout_ends_the_session(db: PgPool) {
    let app = app(db);
    let token = register(&app, "fulano").await.refresh_cookie.unwrap();

    let r = call(&app, "POST", "/auth/logout", None, None, Some(&token)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(r.refresh_cookie.as_deref(), Some(""), "cookie apagado");

    let r = call(&app, "POST", "/auth/refresh", None, None, Some(&token)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // Logout sem cookie também é 204.
    let r = call(&app, "POST", "/auth/logout", None, None, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn protected_route_requires_a_valid_token(db: PgPool) {
    let app = app(db);
    for bearer in [None, Some("lixo"), Some("a.b.c")] {
        let r = call(&app, "GET", "/users/@me", None, bearer, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        assert_eq!(r.body["code"], "unauthorized");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn signup_needs_the_invite_code_when_there_is_one(db: PgPool) {
    let mut state = common::state(db);
    state.signup_code = Some("codigo-com-16-ab".to_owned());
    let app = common::router(state);
    let signup = async |code: Value| {
        let body = json!({
            "login": "login_ana", "username": "ana", "display_name": "Ana",
            "password": "senha-forte-1", "invite_code": code,
        });
        call(&app, "POST", "/auth/register", Some(body), None, None).await
    };

    assert_eq!(register(&app, "ana").await.status, StatusCode::FORBIDDEN, "sem o campo");
    for wrong in [json!(null), json!(""), json!("codigo-com-16-aB")] {
        let reply = signup(wrong).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN);
        assert_eq!(reply.body["message"], "código de convite inválido");
    }
    assert_eq!(signup(json!(" codigo-com-16-ab ")).await.status, StatusCode::CREATED);

    // Quem já tem conta entra sem código.
    let body = json!({"login": "login_ana", "password": "senha-forte-1"});
    let login = call(&app, "POST", "/auth/login", Some(body), None, None).await;
    assert_eq!(login.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn old_apps_log_in_sending_the_login_as_username(db: PgPool) {
    let app = app(db);
    register(&app, "fulano").await;
    let body = json!({"username": "login_fulano", "password": "senha-forte-1"});
    let r = call(&app, "POST", "/auth/login", Some(body), None, None).await;
    assert_eq!(r.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn duplicate_login_is_rejected(db: PgPool) {
    let app = app(db);
    assert_eq!(register(&app, "fulano").await.status, StatusCode::CREATED);
    let body = json!({
        "login": "LOGIN_FULANO", "username": "outro", "display_name": "X",
        "password": "senha-forte-1",
    });
    let r = call(&app, "POST", "/auth/register", Some(body), None, None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["code"], "conflict");
    assert_eq!(r.body["message"], "esse login já está em uso");
}

#[sqlx::test(migrations = "../migrations")]
async fn no_route_shows_the_login(db: PgPool) {
    let app = app(db);
    let ana = register(&app, "ana").await;
    let bia = register(&app, "bia").await;
    let ana_token = ana.body["access_token"].as_str().unwrap();
    let bia_token = bia.body["access_token"].as_str().unwrap();
    assert!(!ana.body.to_string().contains("login_ana"), "{}", ana.body);

    // Amizade pelo nome público; pelo login, a pessoa não é achada.
    let by_login = json!({"username": "login_bia"});
    let r = call(&app, "POST", "/friends/requests", Some(by_login), Some(ana_token), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let by_name = json!({"username": "bia"});
    let r = call(&app, "POST", "/friends/requests", Some(by_name), Some(ana_token), None).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);

    let guild =
        call(&app, "POST", "/guilds", Some(json!({"name": "G"})), Some(ana_token), None).await.body;
    let join = common::invite_path(&app, ana_token, &guild).await;
    call(&app, "POST", &join, None, Some(bia_token), None).await;

    let members = format!("/guilds/{}/members", guild["id"].as_str().unwrap());
    let seen = [
        call(&app, "GET", "/friends", None, Some(bia_token), None).await.body,
        call(&app, "GET", &members, None, Some(bia_token), None).await.body,
        call(&app, "GET", "/users/@me", None, Some(ana_token), None).await.body,
    ];
    for body in seen {
        assert!(!body.to_string().contains("login_ana"), "{body}");
    }
}
