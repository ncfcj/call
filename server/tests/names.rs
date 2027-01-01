//! Trocar o nome exibido, o `@` e o login da conta.

mod common;

use axum::{Router, http::StatusCode};
use call_server::{mail::Mail, state::AppState};
use common::{Inbox, Reply, call, register, router, state, state_with_mail};
use proto::UserId;
use serde_json::{Value, json};
use sqlx::PgPool;

const PASSWORD: &str = "senha-forte-1";

struct User {
    token: String,
    id: Value,
}

/// Uma conta com o login `login_{name}`.
async fn user(app: &Router, name: &str) -> User {
    let r = register(app, name).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].clone(),
    }
}

async fn send(app: &Router, u: &User, method: &str, uri: &str, body: Value) -> Reply {
    call(app, method, uri, Some(body), Some(&u.token), None).await
}

async fn rename(app: &Router, u: &User, name: &str) -> Reply {
    send(app, u, "PUT", "/users/@me/display-name", json!({"display_name": name})).await
}

async fn change_username(app: &Router, u: &User, username: &str) -> Reply {
    let body = json!({"username": username, "password": PASSWORD});
    send(app, u, "PUT", "/users/@me/username", body).await
}

async fn change_login(app: &Router, u: &User, login: &str) -> Reply {
    let body = json!({"login": login, "password": PASSWORD});
    send(app, u, "PUT", "/users/@me/login", body).await
}

async fn enters(app: &Router, login: &str) -> StatusCode {
    let body = json!({"login": login, "password": PASSWORD});
    call(app, "POST", "/auth/login", Some(body), None, None).await.status
}

fn listen(
    state: &AppState,
    u: &User,
) -> tokio::sync::mpsc::Receiver<call_server::ws::hub::Outbound> {
    let id: UserId = serde_json::from_value(u.id.clone()).unwrap();
    state.hub.register(id, None).1
}

/// Como se os dias tivessem passado.
async fn days_pass(db: &PgPool, days: i32) {
    for sql in [
        "UPDATE users SET username_changed_at = username_changed_at - make_interval(days => $1)",
        "UPDATE retired_usernames SET free_at = free_at - make_interval(days => $1)",
    ] {
        sqlx::query(sql).bind(days).execute(db).await.unwrap();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn a_new_account_starts_with_the_username_as_its_name(db: PgPool) {
    let app = router(state(db));
    let signup = |name: &str, shown: Option<&str>| {
        let mut body =
            json!({"login": format!("login_{name}"), "username": name, "password": PASSWORD});
        if let Some(shown) = shown {
            body["display_name"] = json!(shown);
        }
        call(&app, "POST", "/auth/register", Some(body), None, None)
    };
    let r = signup("Ana.1", None).await;
    assert_eq!((r.status, &r.body["user"]["display_name"]), (StatusCode::CREATED, &json!("ana.1")));
    assert_eq!(signup("bia", Some(" ")).await.body["user"]["display_name"], "bia");
    let old_app = signup("caio", Some(" Caio  Lima\u{202e} ")).await;
    assert_eq!(old_app.body["user"]["display_name"], "Caio Lima");
}

#[sqlx::test(migrations = "../migrations")]
async fn the_new_names_reach_only_who_sees_the_person(db: PgPool) {
    let state = state(db);
    let app = router(state.clone());
    let (ana, bia, caio) =
        (user(&app, "ana").await, user(&app, "bia").await, user(&app, "caio").await);
    send(&app, &ana, "POST", "/friends/requests", json!({"username": "bia"})).await;
    let (mut mine, mut hers, mut his) =
        (listen(&state, &ana), listen(&state, &bia), listen(&state, &caio));

    let r = rename(&app, &ana, "  Ana  Maria ").await;
    assert_eq!((r.status, &r.body["display_name"]), (StatusCode::OK, &json!("Ana Maria")));
    let r = change_username(&app, &ana, " Ana.Maria ").await;
    assert_eq!((r.status, &r.body["username"]), (StatusCode::OK, &json!("ana.maria")));
    for queue in [&mut mine, &mut hers] {
        for username in ["ana", "ana.maria"] {
            let event: Value = serde_json::from_str(&queue.try_recv().unwrap()).unwrap();
            assert_eq!(event["t"], "USER_UPDATE");
            assert_eq!(
                (&event["d"]["id"], &event["d"]["username"], &event["d"]["display_name"]),
                (&ana.id, &json!(username), &json!("Ana Maria"))
            );
            assert!(!event.to_string().contains("login"), "{event}");
        }
    }
    assert!(his.try_recv().is_err());

    // Dois podem ter o mesmo nome.
    assert_eq!(rename(&app, &bia, "Ana Maria").await.status, StatusCode::OK);
    for wrong in ["", "@ana", &"x".repeat(33)] {
        let r = rename(&app, &ana, wrong).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{wrong:?}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn the_username_changes_once_a_month_and_the_old_one_is_kept(db: PgPool) {
    let app = router(state(db.clone()));
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    for (wrong, status) in [
        ("a", StatusCode::UNPROCESSABLE_ENTITY),
        ("ana", StatusCode::UNPROCESSABLE_ENTITY),
        ("login_ana", StatusCode::UNPROCESSABLE_ENTITY),
        ("BIA", StatusCode::CONFLICT),
    ] {
        assert_eq!(change_username(&app, &ana, wrong).await.status, status, "{wrong}");
    }
    assert_eq!(change_username(&app, &ana, "ana.2").await.status, StatusCode::OK);

    let r = change_username(&app, &ana, "ana.3").await;
    assert_eq!((r.status, &r.body["code"]), (StatusCode::CONFLICT, &json!("conflict")));
    let when = (chrono::Utc::now() + chrono::Days::new(30)).format("%d/%m/%Y").to_string();
    assert!(r.body["message"].as_str().unwrap().contains(&when), "{}", r.body);

    // Ninguém se passa pela ana, nem na conta nova nem trocando.
    assert_eq!(change_username(&app, &bia, "ana").await.body["code"], "username_taken");
    assert_eq!(register(&app, "ana").await.status, StatusCode::CONFLICT);
    days_pass(&db, 29).await;
    assert_eq!(change_username(&app, &bia, "ana").await.status, StatusCode::CONFLICT);
    assert_eq!(change_username(&app, &ana, "ana.3").await.status, StatusCode::CONFLICT);

    days_pass(&db, 1).await;
    assert_eq!(change_username(&app, &bia, "ana").await.status, StatusCode::OK);
    // Agora o nome guardado é da bia.
    days_pass(&db, 30).await;
    assert_eq!(change_username(&app, &bia, "bia").await.status, StatusCode::OK);
    assert_eq!(change_username(&app, &ana, "ana").await.status, StatusCode::CONFLICT);
    assert_eq!(change_username(&app, &ana, "ana.3").await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_new_login_enters_and_the_old_one_does_not(db: PgPool) {
    let app = router(state(db));
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    let account = call(&app, "GET", "/users/@me/account", None, Some(&ana.token), None).await.body;
    assert_eq!(account, json!({"login": "login_ana", "email": null}));

    for (wrong, status) in [
        ("a", StatusCode::UNPROCESSABLE_ENTITY),
        ("login_ana", StatusCode::UNPROCESSABLE_ENTITY),
        ("Ana", StatusCode::UNPROCESSABLE_ENTITY),
        ("login_bia", StatusCode::CONFLICT),
    ] {
        assert_eq!(change_login(&app, &ana, wrong).await.status, status, "{wrong}");
    }
    let r = change_login(&app, &ana, " Segredo.1 ").await;
    assert_eq!((r.status, &r.body["login"]), (StatusCode::OK, &json!("segredo.1")));
    assert_eq!(enters(&app, "login_ana").await, StatusCode::UNAUTHORIZED);
    assert_eq!(enters(&app, "segredo.1").await, StatusCode::OK);

    // A sessão continua, e os outros não ficam sabendo.
    let me = call(&app, "GET", "/users/@me", None, Some(&ana.token), None).await;
    assert_eq!(me.status, StatusCode::OK);
    send(&app, &bia, "POST", "/friends/requests", json!({"username": "ana"})).await;
    let friends = call(&app, "GET", "/friends", None, Some(&bia.token), None).await.body;
    assert!(friends[0]["user"]["username"] == "ana" && !friends.to_string().contains("segredo"));
}

#[sqlx::test(migrations = "../migrations")]
async fn the_username_and_the_login_ask_for_the_password(db: PgPool) {
    let app = router(state(db));
    let ana = user(&app, "ana").await;
    for (what, field) in [("username", "username"), ("login", "login")] {
        let uri = format!("/users/@me/{what}");
        let r = send(&app, &ana, "PUT", &uri, json!({field: "nova", "password": "errada"})).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(r.body["message"].as_str().unwrap().contains("senha"), "{}", r.body);
    }
    assert_eq!(enters(&app, "login_ana").await, StatusCode::OK);
    for uri in ["/users/@me/display-name", "/users/@me/username", "/users/@me/login"] {
        let body =
            json!({"display_name": "x", "username": "nova", "login": "nova", "password": PASSWORD});
        let r = call(&app, "PUT", uri, Some(body), None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn ten_changes_an_hour(db: PgPool) {
    let app = router(state(db));
    let ana = user(&app, "ana").await;
    for n in 0..10 {
        assert_eq!(rename(&app, &ana, &format!("Ana {n}")).await.status, StatusCode::OK);
    }
    assert_eq!(rename(&app, &ana, "Ana").await.status, StatusCode::TOO_MANY_REQUESTS);
    for r in [change_username(&app, &ana, "nova").await, change_login(&app, &ana, "nova").await] {
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "somam no mesmo limite");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn the_owner_hears_about_a_new_login(db: PgPool) {
    let (state, inbox): (_, std::sync::Arc<Inbox>) = state_with_mail(db.clone());
    let app = router(state);
    let signup = json!({
        "login": "login_ana", "username": "ana", "password": PASSWORD, "email": "ana@exemplo.com",
    });
    let r = call(&app, "POST", "/auth/register", Some(signup), None, None).await;
    let code = inbox.code("ana@exemplo.com").await;
    let body = json!({"challenge": r.body["challenge"], "code": code});
    let r = call(&app, "POST", "/auth/verify", Some(body), None, None).await;
    assert_eq!(r.body["user"]["display_name"], "ana", "{}", r.body);
    let ana = User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].clone(),
    };
    assert_eq!(change_username(&app, &ana, "ana.2").await.status, StatusCode::OK);
    inbox.assert_empty().await;
    let r = change_login(&app, &ana, "segredo").await;
    assert_eq!(r.body, json!({"login": "segredo", "email": "ana@exemplo.com"}));
    assert_eq!(inbox.next().await, ("ana@exemplo.com".to_owned(), Mail::LoginChanged));
}
