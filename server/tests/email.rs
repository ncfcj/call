//! O e-mail na conta: cadastro e entrada com código, trocar o e-mail e a senha, e as sessões.

mod common;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use call_server::{
    auth::{
        code::{self, Purpose},
        refresh::{self, Ending},
    },
    error::AppError,
    mail::Mail,
    retention::purge_codes,
    state::AppState,
};
use common::{Inbox, Reply, call, register, router, state, state_with_mail};
use proto::UserId;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const PASSWORD: &str = "senha-forte-1";

async fn post(app: &Router, uri: &str, body: Value) -> Reply {
    call(app, "POST", uri, Some(body), None, None).await
}

fn signup_body(name: &str, email: &str) -> Value {
    json!({
        "login": format!("login_{name}"), "username": name, "display_name": name,
        "password": PASSWORD, "email": email,
    })
}

/// Cadastra `name` até o fim, com o e-mail `{name}@exemplo.com`.
async fn signed_up(app: &Router, inbox: &Inbox, name: &str) -> Reply {
    let email = format!("{name}@exemplo.com");
    let r = post(app, "/auth/register", signup_body(name, &email)).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.body);
    let r = verify(app, &r.body["challenge"], &inbox.code(&email).await).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r
}

async fn verify(app: &Router, challenge: &Value, code: &str) -> Reply {
    post(app, "/auth/verify", json!({"challenge": challenge, "code": code})).await
}

/// `typed` é a senha digitada. Um parâmetro chamado `password` faz o CodeQL tomar as senhas de
/// mentira daqui por segredos no código.
async fn enter(app: &Router, login: &str, typed: &str) -> Reply {
    let body = json!({"login": login, "password": typed, "two_factor": true});
    post(app, "/auth/login", body).await
}

fn token(r: &Reply) -> &str {
    r.body["access_token"].as_str().unwrap()
}

/// Um código com o mesmo tamanho, mas errado.
fn wrong(code: &str) -> String {
    let last = if code.ends_with('0') { "1" } else { "0" };
    format!("{}{last}", &code[..code.len() - 1])
}

fn assert_invalid_code(r: &Reply) {
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.body["code"], "invalid_code");
    assert!(r.set_cookie.is_none());
}

async fn users(db: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(db).await.unwrap()
}

/// Como se o último envio de cada desafio tivesse sido há `secs` segundos.
async fn sent_ago(db: &PgPool, secs: f64) {
    sqlx::query("UPDATE email_codes SET sent_at = now() - make_interval(secs => $1)")
        .bind(secs)
        .execute(db)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn the_account_only_exists_after_the_code(db: PgPool) {
    let (state, inbox) = state_with_mail(db.clone());
    let app = router(state);
    let r = post(&app, "/auth/register", signup_body("ana", " Ana@Exemplo.com ")).await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    assert_eq!(r.body["email_hint"], "An***@Ex***.com");
    assert!(r.set_cookie.is_none());
    assert_eq!(users(&db).await, 0);

    let code = inbox.code("Ana@Exemplo.com").await;
    let challenge = r.body["challenge"].clone();
    assert_invalid_code(&verify(&app, &challenge, &wrong(&code)).await);
    assert_eq!(users(&db).await, 0);

    let r = verify(&app, &challenge, &code).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.refresh_cookie.is_some());
    assert_eq!(r.body["user"]["username"], "ana");
    assert_eq!(r.body["email_required"], false);
    let account = call(&app, "GET", "/users/@me/account", None, Some(token(&r)), None).await;
    assert_eq!(account.body, json!({"login": "login_ana", "email": "Ana@Exemplo.com"}));
    // Ninguém mais o vê.
    let me = call(&app, "GET", "/users/@me", None, Some(token(&r)), None).await;
    assert!(!me.body.to_string().contains("Exemplo"), "{}", me.body);

    assert_invalid_code(&verify(&app, &challenge, &code).await);
    assert_eq!(users(&db).await, 1, "o código vale uma vez");
}

#[sqlx::test(migrations = "../migrations")]
async fn signup_checks_the_form_before_sending_anything(db: PgPool) {
    let (state, inbox) = state_with_mail(db);
    let app = router(state);
    signed_up(&app, &inbox, "ana").await;

    let r = post(&app, "/auth/register", signup_body("bia", "sem-arroba")).await;
    assert_eq!(
        (r.status, &r.body["code"]),
        (StatusCode::UNPROCESSABLE_ENTITY, &json!("validation"))
    );
    // O app de antes do e-mail.
    let mut old = signup_body("bia", "");
    old.as_object_mut().unwrap().remove("email");
    let r = post(&app, "/auth/register", old).await;
    assert_eq!(r.status, StatusCode::UPGRADE_REQUIRED);
    assert!(r.body["message"].as_str().unwrap().contains("atualize"), "{}", r.body);

    let r = post(&app, "/auth/register", signup_body("ana", "outra@exemplo.com")).await;
    assert_eq!((r.status, &r.body["code"]), (StatusCode::CONFLICT, &json!("username_taken")));
    let mut same_login = signup_body("bia", "bia@exemplo.com");
    same_login["login"] = json!("login_ana");
    let r = post(&app, "/auth/register", same_login).await;
    assert_eq!((r.status, &r.body["code"]), (StatusCode::CONFLICT, &json!("conflict")));
    inbox.assert_empty().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn signup_with_an_email_in_use_answers_the_same_and_warns_the_owner(db: PgPool) {
    let (state, inbox) = state_with_mail(db.clone());
    let app = router(state);
    signed_up(&app, &inbox, "ana").await;

    let r = post(&app, "/auth/register", signup_body("bia", "ANA@exemplo.com")).await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    assert_eq!(r.body["email_hint"], "AN***@ex***.com");
    assert_eq!(inbox.next().await, ("ANA@exemplo.com".to_owned(), Mail::AlreadyInUse));
    let challenge = &r.body["challenge"];
    assert_invalid_code(&verify(&app, challenge, "000000").await);

    // Pedir outro também não entrega nada.
    sent_ago(&db, 61.0).await;
    let r = post(&app, "/auth/resend", json!({"challenge": challenge})).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(inbox.next().await.1, Mail::AlreadyInUse);
    assert_eq!(users(&db).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn of_two_pending_signups_the_first_to_confirm_wins(db: PgPool) {
    let (state, inbox) = state_with_mail(db.clone());
    let app = router(state);
    let pending = async |name: &str, email: &str| {
        let r = post(&app, "/auth/register", signup_body(name, email)).await;
        (r.body["challenge"].clone(), inbox.code(email).await)
    };
    let first = pending("ana", "ana@exemplo.com").await;
    let same_name = pending("ana", "bia@exemplo.com").await;
    let mut form = signup_body("bia", "lia@exemplo.com");
    form["login"] = json!("login_ana");
    let same_login = post(&app, "/auth/register", form).await.body["challenge"].clone();
    let same_login = (same_login, inbox.code("lia@exemplo.com").await);
    let same_email = pending("caio", "Ana@exemplo.com").await;

    assert_eq!(verify(&app, &first.0, &first.1).await.status, StatusCode::OK);
    let r = verify(&app, &same_name.0, &same_name.1).await;
    assert_eq!((r.status, &r.body["code"]), (StatusCode::CONFLICT, &json!("username_taken")));
    let r = verify(&app, &same_login.0, &same_login.1).await;
    assert_eq!((r.status, &r.body["code"]), (StatusCode::CONFLICT, &json!("conflict")));
    assert_invalid_code(&verify(&app, &same_email.0, &same_email.1).await);
    assert_eq!(users(&db).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn entering_takes_the_password_and_the_code(db: PgPool) {
    let (state, inbox) = state_with_mail(db);
    let app = router(state);
    signed_up(&app, &inbox, "ana").await;

    for login in ["Login_Ana", " ANA@exemplo.com "] {
        let r = enter(&app, login, PASSWORD).await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{login}: {}", r.body);
        assert_eq!(r.body["email_hint"], "an***@ex***.com");
        assert!(r.set_cookie.is_none() && r.body.get("access_token").is_none());
        let code = inbox.code("ana@exemplo.com").await;
        let challenge = &r.body["challenge"];
        // Só serve para entrar.
        let reset = json!({"challenge": challenge, "code": code, "password": "outra-senha-1"});
        assert_invalid_code(&post(&app, "/auth/password/reset", reset).await);
        assert_invalid_code(&verify(&app, challenge, &wrong(&code)).await);
        let r = verify(&app, challenge, &code).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        assert_eq!(r.body["user"]["username"], "ana");
        assert!(r.refresh_cookie.is_some());
        assert_invalid_code(&verify(&app, challenge, &code).await);
    }

    // O nome público, a senha errada e a conta que não existe não mandam nada.
    for (login, password) in [
        ("ana", PASSWORD),
        ("login_ana", "senha-errada"),
        ("ana@exemplo.com", "senha-errada"),
        ("bia@exemplo.com", PASSWORD),
    ] {
        let r = enter(&app, login, password).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{login}");
        assert_eq!(r.body["code"], "invalid_credentials");
    }
    // O app antigo, que não sabe pedir o código.
    let old = json!({"username": "login_ana", "password": PASSWORD});
    let r = post(&app, "/auth/login", old).await;
    assert_eq!(r.status, StatusCode::UPGRADE_REQUIRED);
    assert_eq!(r.body["code"], "update_required");
    inbox.assert_empty().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_code_dies_after_five_wrong_tries_or_ten_minutes(db: PgPool) {
    let (state, inbox) = state_with_mail(db.clone());
    let app = router(state);
    signed_up(&app, &inbox, "ana").await;

    let r = enter(&app, "login_ana", PASSWORD).await;
    let code = inbox.code("ana@exemplo.com").await;
    let challenge = &r.body["challenge"];
    for _ in 0..5 {
        assert_invalid_code(&verify(&app, challenge, &wrong(&code)).await);
    }
    assert_invalid_code(&verify(&app, challenge, &code).await);

    // Outro código do mesmo desafio: o velho não vale mais, e as tentativas voltam.
    let resend = json!({"challenge": challenge});
    let r = post(&app, "/auth/resend", resend.clone()).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "antes de 60 s");
    sent_ago(&db, 61.0).await;
    assert_eq!(post(&app, "/auth/resend", resend.clone()).await.status, StatusCode::NO_CONTENT);
    let newer = inbox.code("ana@exemplo.com").await;
    if newer != code {
        assert_invalid_code(&verify(&app, challenge, &code).await);
    }
    let r = post(&app, "/auth/resend", resend.clone()).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "a espera recomeça");

    let minutes: f64 = sqlx::query_scalar(
        "SELECT (EXTRACT(EPOCH FROM expires_at - now()) / 60)::float8 FROM email_codes",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!((9.5..=10.0).contains(&minutes), "{minutes}");
    sqlx::query("UPDATE email_codes SET expires_at = now()").execute(&db).await.unwrap();
    assert_invalid_code(&verify(&app, challenge, &newer).await);

    // Vencido ainda dá para pedir outro; uma hora depois do pedido, não.
    sent_ago(&db, 61.0).await;
    assert_eq!(post(&app, "/auth/resend", resend.clone()).await.status, StatusCode::NO_CONTENT);
    let last = inbox.code("ana@exemplo.com").await;
    assert_eq!(purge_codes(&db).await.unwrap(), 0);
    sqlx::query("UPDATE email_codes SET created_at = now() - interval '1 hour'")
        .execute(&db)
        .await
        .unwrap();
    sent_ago(&db, 61.0).await;
    assert_invalid_code(&post(&app, "/auth/resend", resend).await);
    assert_eq!(purge_codes(&db).await.unwrap(), 1);
    assert_invalid_code(&verify(&app, challenge, &last).await);
}

/// Dois pedidos juntos com o código certo: os dois o conferem, e só um o gasta.
#[sqlx::test(migrations = "../migrations")]
async fn a_code_is_spent_only_once(db: PgPool) {
    let (state, inbox) = state_with_mail(db.clone());
    let app = router(state.clone());
    let r = post(&app, "/auth/register", signup_body("ana", "ana@exemplo.com")).await;
    let challenge = r.body["challenge"].as_str().unwrap().parse().unwrap();
    let code = inbox.code("ana@exemplo.com").await;
    for _ in 0..2 {
        assert!(code::check(&state, &[Purpose::Signup], challenge, &code).await.is_ok());
    }
    let mut tx = db.begin().await.unwrap();
    assert!(code::consume(&mut tx, challenge).await.is_ok());
    assert!(matches!(code::consume(&mut tx, challenge).await, Err(AppError::InvalidCode)));
}

#[sqlx::test(migrations = "../migrations")]
async fn an_old_account_enters_with_the_password_and_adds_an_email(db: PgPool) {
    // A conta é de antes: o servidor ainda não mandava e-mail.
    let before = register(&router(state(db.clone())), "ana").await;
    assert_eq!(before.status, StatusCode::CREATED);
    assert_eq!(before.body["email_required"], false);
    register(&router(state(db.clone())), "bia").await;

    let (state, inbox) = state_with_mail(db);
    let app = router(state);
    // A sessão aberta continua, e o app fica sabendo que falta o e-mail.
    let refreshed =
        call(&app, "POST", "/auth/refresh", None, None, before.refresh_cookie.as_deref()).await;
    assert_eq!(refreshed.status, StatusCode::OK);
    assert_eq!(refreshed.body["email_required"], true);
    // Até o app antigo entra: não há para onde mandar o código.
    let old = json!({"username": "login_ana", "password": PASSWORD});
    let r = post(&app, "/auth/login", old).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["email_required"], true);

    let ana = Some(token(&r));
    let body = json!({"login": "login_ana", "email": "ana@exemplo.com"});
    let sent = call(&app, "PUT", "/users/@me/email", Some(body), ana, None).await;
    assert_eq!(sent.status, StatusCode::ACCEPTED, "{}", sent.body);
    assert_eq!(sent.body["email_hint"], "an***@ex***.com");
    let code = inbox.code("ana@exemplo.com").await;
    let confirm = json!({"challenge": sent.body["challenge"], "code": code});

    // Só na conta que pediu, e só por esta rota.
    let bia = enter(&app, "login_bia", PASSWORD).await;
    let uri = "/users/@me/email/verify";
    let r = call(&app, "POST", uri, Some(confirm.clone()), Some(token(&bia)), None).await;
    assert_invalid_code(&r);
    assert_invalid_code(&post(&app, "/auth/verify", confirm.clone()).await);

    let r = call(&app, "POST", uri, Some(confirm), ana, None).await;
    assert_eq!(
        (r.status, &r.body),
        (StatusCode::OK, &json!({"login": "login_ana", "email": "ana@exemplo.com"}))
    );
    let next = refreshed.refresh_cookie.as_deref();
    let r = call(&app, "POST", "/auth/refresh", None, None, next).await;
    assert_eq!(r.body["email_required"], false);
    assert_eq!(enter(&app, "ana@exemplo.com", PASSWORD).await.status, StatusCode::ACCEPTED);
}

/// Sem o envio de e-mail, tudo segue só com a senha, até para quem já tem e-mail.
#[sqlx::test(migrations = "../migrations")]
async fn without_a_mailer_the_password_is_enough(db: PgPool) {
    let (with_mail, inbox) = state_with_mail(db.clone());
    signed_up(&router(with_mail), &inbox, "ana").await;

    let app = router(state(db));
    let r = enter(&app, "ana@exemplo.com", PASSWORD).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["email_required"], false);
    let r2 = post(&app, "/auth/register", signup_body("bia", "bia@exemplo.com")).await;
    assert_eq!(r2.status, StatusCode::CREATED);
    let forgot = post(&app, "/auth/password/forgot", json!({"login": "login_ana"})).await;
    assert_eq!(forgot.status, StatusCode::UNPROCESSABLE_ENTITY);
    let body = json!({"email": "x@exemplo.com", "password": PASSWORD});
    let change = call(&app, "PUT", "/users/@me/email", Some(body), Some(token(&r)), None).await;
    assert_eq!(change.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrations = "../migrations")]
async fn changing_the_email_takes_the_password_and_warns_the_old_address(db: PgPool) {
    let (state, inbox) = state_with_mail(db);
    let app = router(state);
    let ana = signed_up(&app, &inbox, "ana").await;
    signed_up(&app, &inbox, "bia").await;
    let change = async |email: &str, password: &str| {
        let body = json!({"email": email, "password": password});
        call(&app, "PUT", "/users/@me/email", Some(body), Some(token(&ana)), None).await
    };

    for (email, password, message) in [
        ("nova@exemplo.com", "", "a senha atual não confere"),
        ("nova@exemplo.com", "senha-errada", "a senha atual não confere"),
        ("ana@exemplo.com", PASSWORD, "esse já é o e-mail da sua conta"),
        ("nova", PASSWORD, "esse e-mail não parece certo; confira se está completo"),
    ] {
        let r = change(email, password).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{email}");
        assert_eq!(r.body["message"], message);
    }
    inbox.assert_empty().await;

    // O da bia responde igual, e quem é avisada é ela.
    let r = change("bia@exemplo.com", PASSWORD).await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    assert_eq!(inbox.next().await, ("bia@exemplo.com".to_owned(), Mail::AlreadyInUse));

    let forgot = post(&app, "/auth/password/forgot", json!({"login": "login_ana"})).await;
    let forgot_code = inbox.code("ana@exemplo.com").await;

    // O endereço antigo vale até o novo ser confirmado.
    for (new, old) in
        [("Ana@Exemplo.com", "ana@exemplo.com"), ("nova@exemplo.com", "Ana@Exemplo.com")]
    {
        let r = change(new, PASSWORD).await;
        assert_eq!(r.status, StatusCode::ACCEPTED);
        let code = inbox.code(new).await;
        let account = call(&app, "GET", "/users/@me/account", None, Some(token(&ana)), None).await;
        assert_eq!(account.body["email"], old);
        let body = json!({"challenge": r.body["challenge"], "code": code});
        let uri = "/users/@me/email/verify";
        let r = call(&app, "POST", uri, Some(body), Some(token(&ana)), None).await;
        assert_eq!(r.body["email"], new);
        assert_eq!(inbox.next().await, (old.to_owned(), Mail::EmailChanged));
    }

    // Quem tem a caixa antiga não troca a senha com o que chegou nela antes.
    let body = json!({
        "challenge": forgot.body["challenge"], "code": forgot_code, "password": "senha-nova-1",
    });
    assert_invalid_code(&post(&app, "/auth/password/reset", body).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn of_two_accounts_asking_for_the_same_email_the_first_to_confirm_keeps_it(db: PgPool) {
    let (state, inbox) = state_with_mail(db);
    let app = router(state);
    let mut asked = Vec::new();
    for name in ["ana", "bia"] {
        let session = signed_up(&app, &inbox, name).await;
        let body = json!({"email": "novo@exemplo.com", "password": PASSWORD});
        let r = call(&app, "PUT", "/users/@me/email", Some(body), Some(token(&session)), None);
        let challenge = r.await.body["challenge"].clone();
        let code = inbox.code("novo@exemplo.com").await;
        asked.push((session, json!({"challenge": challenge, "code": code})));
    }
    let confirm = async |(session, body): &(Reply, Value)| {
        let uri = "/users/@me/email/verify";
        call(&app, "POST", uri, Some(body.clone()), Some(token(session)), None).await
    };
    assert_eq!(confirm(&asked[0]).await.status, StatusCode::OK);
    assert_invalid_code(&confirm(&asked[1]).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_longest_email_enters(db: PgPool) {
    let (state, inbox) = state_with_mail(db);
    let app = router(state);
    let email = format!("{}@exemplo.com", "a".repeat(242));
    let r = post(&app, "/auth/register", signup_body("ana", &email)).await;
    verify(&app, &r.body["challenge"], &inbox.code(&email).await).await;
    assert_eq!(enter(&app, &email, PASSWORD).await.status, StatusCode::ACCEPTED);
    let forgot = post(&app, "/auth/password/forgot", json!({"login": email})).await;
    assert_eq!(forgot.status, StatusCode::ACCEPTED);
}

/// O app com o e-mail ligado, uma conta e duas sessões dela.
async fn two_sessions(db: PgPool) -> (AppState, Router, Arc<Inbox>, Reply, Reply) {
    let (state, inbox) = state_with_mail(db);
    let app = router(state.clone());
    let here = signed_up(&app, &inbox, "ana").await;
    let r = enter(&app, "login_ana", PASSWORD).await;
    let there = verify(&app, &r.body["challenge"], &inbox.code("ana@exemplo.com").await).await;
    (state, app, inbox, here, there)
}

async fn is_alive(app: &Router, session: &Reply) -> bool {
    let cookie = session.refresh_cookie.as_deref();
    call(app, "POST", "/auth/refresh", None, None, cookie).await.status == StatusCode::OK
}

#[sqlx::test(migrations = "../migrations")]
async fn a_forgotten_password_is_replaced_and_every_session_ends(db: PgPool) {
    let (_, app, inbox, here, there) = two_sessions(db).await;
    // Uma entrada pela metade, com a senha antiga.
    let half = enter(&app, "login_ana", PASSWORD).await;
    let half_code = inbox.code("ana@exemplo.com").await;

    let r = post(&app, "/auth/password/forgot", json!({"login": "ANA@exemplo.com"})).await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    assert_eq!(r.body["email_hint"], Value::Null, "não diz se a conta existe");
    let code = inbox.code("ana@exemplo.com").await;
    assert_eq!(code.len(), 8);
    let challenge = &r.body["challenge"];
    let reset = async |code: &str, password: &str| {
        let body = json!({"challenge": challenge, "code": code, "password": password});
        post(&app, "/auth/password/reset", body).await
    };
    assert_invalid_code(&verify(&app, challenge, &code).await);
    for _ in 0..6 {
        let r = reset(&code, "curta").await;
        assert_eq!(r.body["code"], "validation", "a senha curta não gasta tentativa");
    }
    assert_invalid_code(&reset(&wrong(&code), "senha-nova-1").await);
    let r = reset(&code, "senha-nova-1").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(inbox.next().await, ("ana@exemplo.com".to_owned(), Mail::PasswordChanged));
    assert_invalid_code(&reset(&code, "senha-nova-2").await);

    assert!(is_alive(&app, &r).await, "a sessão nova");
    assert!(!is_alive(&app, &here).await && !is_alive(&app, &there).await);
    assert_invalid_code(&verify(&app, &half.body["challenge"], &half_code).await);
    assert_eq!(enter(&app, "login_ana", PASSWORD).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(enter(&app, "login_ana", "senha-nova-1").await.status, StatusCode::ACCEPTED);
}

/// Quem não tem conta, ou tem mas sem e-mail, vê exatamente o que vê quem tem.
#[sqlx::test(migrations = "../migrations")]
async fn forgot_password_does_not_tell_who_has_an_account(db: PgPool) {
    register(&router(state(db.clone())), "caio").await;
    let (state, inbox) = state_with_mail(db.clone());
    let app = router(state);
    signed_up(&app, &inbox, "ana").await;

    let mut answers = Vec::new();
    for login in ["login_ana", "ninguem", "login_caio"] {
        let mut seen = Vec::new();
        let r = post(&app, "/auth/password/forgot", json!({"login": login})).await;
        seen.push((r.status, r.body["email_hint"].clone()));
        let challenge = r.body["challenge"].clone();
        let body = json!({"challenge": challenge, "code": "0", "password": "senha-nova-1"});
        let r = post(&app, "/auth/password/reset", body).await;
        seen.push((r.status, r.body.clone()));
        // Os reenvios, até o limite do endereço.
        for _ in 0..3 {
            sent_ago(&db, 61.0).await;
            let r = post(&app, "/auth/resend", json!({"challenge": challenge})).await;
            seen.push((r.status, r.body["code"].clone()));
        }
        assert_eq!(seen[4].0, StatusCode::TOO_MANY_REQUESTS);
        answers.push(seen);
    }
    assert_eq!(answers[0], answers[1]);
    assert_eq!(answers[0], answers[2]);
    for _ in 0..3 {
        inbox.code("ana@exemplo.com").await;
    }
    inbox.assert_empty().await;

    let r = post(&app, "/auth/password/forgot", json!({"login": " "})).await;
    assert_eq!(r.body["code"], "validation");
    let long = json!({"login": "a".repeat(255)});
    let r = post(&app, "/auth/password/forgot", long).await;
    assert_eq!(r.body["code"], "validation");
}

#[sqlx::test(migrations = "../migrations")]
async fn changing_the_password_ends_the_other_sessions(db: PgPool) {
    let (_, app, inbox, here, there) = two_sessions(db).await;
    let change = async |password: &str, new: &str| {
        let body = json!({"password": password, "new_password": new});
        call(&app, "PUT", "/users/@me/password", Some(body), Some(token(&here)), None).await
    };
    for (password, new) in [("senha-errada", "senha-nova-1"), (PASSWORD, "curta")] {
        let r = change(password, new).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(r.body["code"], "validation");
    }
    inbox.assert_empty().await;
    assert_eq!(change(PASSWORD, "senha-nova-1").await.status, StatusCode::NO_CONTENT);
    assert_eq!(inbox.next().await.1, Mail::PasswordChanged);
    assert!(is_alive(&app, &here).await);
    assert!(!is_alive(&app, &there).await);
    assert_eq!(enter(&app, "login_ana", "senha-nova-1").await.status, StatusCode::ACCEPTED);
}

/// Sem a espera, o token que a renovação está criando escaparia do encerramento.
#[sqlx::test(migrations = "../migrations")]
async fn ending_a_session_waits_for_a_renewal_in_progress(db: PgPool) {
    let app = router(state(db.clone()));
    register(&app, "ana").await;
    let (user, session): (uuid::Uuid, uuid::Uuid) =
        sqlx::query_as("SELECT user_id, family_id FROM refresh_tokens")
            .fetch_one(&db)
            .await
            .unwrap();
    let mut renewal = db.begin().await.unwrap();
    // A mesma tranca do `refresh::rotate`.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
        .bind(session)
        .execute(&mut *renewal)
        .await
        .unwrap();
    let mut tx = db.begin().await.unwrap();
    let mut ending = Box::pin(refresh::end(&mut tx, UserId(user), Ending::All));
    let waited = tokio::time::timeout(Duration::from_millis(300), &mut ending).await;
    assert!(waited.is_err(), "encerrou no meio da renovação");
    renewal.commit().await.unwrap();
    assert_eq!(ending.await.unwrap(), [session]);
}

#[sqlx::test(migrations = "../migrations")]
async fn guessing_the_current_password_is_limited(db: PgPool) {
    let (state, inbox) = state_with_mail(db);
    let app = router(state);
    let ana = signed_up(&app, &inbox, "ana").await;
    let body = json!({"password": "senha-errada", "new_password": "senha-nova-1"});
    let mut last = StatusCode::OK;
    for _ in 0..12 {
        let body = Some(body.clone());
        last = call(&app, "PUT", "/users/@me/password", body, Some(token(&ana)), None).await.status;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrations = "../migrations")]
async fn sessions_are_listed_with_their_device_and_can_be_ended(db: PgPool) {
    let app = router(state(db));
    let ana = register(&app, "ana").await;
    let bia = register(&app, "bia").await;
    let from = async |device: &str, uri: &str, body: Value, cookie: &str| {
        let req = Request::post(uri)
            .header("x-call-device", device)
            .header(header::COOKIE, format!("refresh_token={cookie}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let cookie = res.headers()[header::SET_COOKIE].to_str().unwrap();
        cookie["refresh_token=".len()..].split(';').next().unwrap().to_owned()
    };
    let login = json!({"login": "login_ana", "password": PASSWORD});
    let pc = from("PC-SALA", "/auth/login", login.clone(), "").await;
    from("Celular", "/auth/login", login, "").await;
    // Renovar sem dizer o nome o mantém; dizendo outro, troca.
    let pc = call(&app, "POST", "/auth/refresh", None, None, Some(&pc)).await;
    let pc = pc.refresh_cookie.unwrap();

    let list = async |who: &Reply| {
        call(&app, "GET", "/users/@me/sessions", None, Some(token(who)), None).await.body
    };
    let names = |list: &Value| -> Vec<(Value, Value)> {
        let list = list.as_array().unwrap();
        list.iter().map(|s| (s["device"].clone(), s["current"].clone())).collect()
    };
    let sessions = list(&ana).await;
    let expected = [
        (Value::Null, json!(true)),
        (json!("PC-SALA"), json!(false)),
        (json!("Celular"), json!(false)),
    ];
    assert_eq!(names(&sessions), expected, "a de quem pede, e da usada há menos tempo em diante");
    let pc = from("PC-QUARTO", "/auth/refresh", Value::Null, &pc).await;
    assert_eq!(list(&ana).await[1]["device"], "PC-QUARTO");

    let end = async |who: &Reply, path: &str| {
        let uri = format!("/users/@me/sessions{path}");
        call(&app, "DELETE", &uri, None, Some(token(who)), None).await.status
    };
    let phone = format!("/{}", sessions[2]["id"].as_str().unwrap());
    assert_eq!(end(&bia, &phone).await, StatusCode::NOT_FOUND, "não é dela");
    assert_eq!(end(&ana, &phone).await, StatusCode::NO_CONTENT);
    assert_eq!(end(&ana, &phone).await, StatusCode::NOT_FOUND, "já acabou");
    assert_eq!(names(&list(&ana).await).len(), 2);

    assert_eq!(end(&ana, "").await, StatusCode::NO_CONTENT);
    assert_eq!(names(&list(&ana).await), [(Value::Null, json!(true))]);
    let r = call(&app, "POST", "/auth/refresh", None, None, Some(&pc)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(is_alive(&app, &ana).await && is_alive(&app, &bia).await);
}

/// Pede `count` vezes, cada uma de um IP, e devolve quantas passaram.
async fn accepted(app: &Router, count: u32, uri: &str, body: impl Fn(u32) -> Value) -> u32 {
    let mut accepted = 0;
    for n in 0..count {
        let req = Request::post(uri)
            .header("X-Forwarded-For", format!("203.0.113.{n}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body(n).to_string()))
            .unwrap();
        let status = app.clone().oneshot(req).await.unwrap().status();
        accepted += u32::from(status == StatusCode::ACCEPTED);
    }
    accepted
}

#[sqlx::test(migrations = "../migrations")]
async fn mails_are_limited_per_address_per_ip_and_in_total(db: PgPool) {
    let uri = "/auth/password/forgot";
    let forgot = |login: String| json!({"login": login});
    let app = || router(state_with_mail(db.clone()).0);

    let same_address = accepted(&app(), 5, uri, |_| forgot("ana@exemplo.com".into())).await;
    assert_eq!(same_address, 3, "um endereço, de vários IPs");
    let everyone = accepted(&app(), 40, uri, |n| forgot(format!("pessoa{n}"))).await;
    assert_eq!(everyone, 30, "o dia inteiro, somando todo mundo");

    let one_ip = app();
    let mut passed = 0;
    for n in 0..12 {
        let r = post(&one_ip, uri, forgot(format!("pessoa{n}"))).await;
        passed += u32::from(r.status == StatusCode::ACCEPTED);
    }
    assert_eq!(passed, 8, "um IP, com vários endereços");
}

/// Esgotar o cadastro e o "Esqueci a senha" não impede ninguém de entrar.
#[sqlx::test(migrations = "../migrations")]
async fn login_codes_have_their_own_limit(db: PgPool) {
    let (state, inbox) = state_with_mail(db);
    let app = router(state);
    signed_up(&app, &inbox, "ana").await;
    accepted(&app, 40, "/auth/password/forgot", |n| json!({"login": format!("p{n}")})).await;

    let mut sent = 0;
    for _ in 0..7 {
        sent += u32::from(enter(&app, "login_ana", PASSWORD).await.status == StatusCode::ACCEPTED);
    }
    assert_eq!(sent, 5, "por conta");
}
