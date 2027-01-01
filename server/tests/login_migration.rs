//! A migration do login separado nas contas que já existiam: o nome público vira o login, e o
//! público novo é o antigo com 4 algarismos.

mod common;

use axum::http::StatusCode;
use common::{app, call, register};
use serde_json::json;
use sqlx::PgPool;

const LOGIN_MIGRATION: &str = "20261212000000_nome_de_login.sql";

/// Aplica, em ordem, as migrations de `../migrations` com o nome aceito por `run`.
async fn migrate(db: &PgPool, run: impl Fn(&str) -> bool) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../migrations");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    for file in files {
        if run(file.file_name().unwrap().to_str().unwrap()) {
            sqlx::raw_sql(&std::fs::read_to_string(&file).unwrap()).execute(db).await.unwrap();
        }
    }
}

#[sqlx::test(migrations = false)]
async fn old_accounts_keep_logging_in_and_get_a_new_public_name(db: PgPool) {
    migrate(&db, |name| name < LOGIN_MIGRATION).await;
    // Contas de antes, ainda sem senha que sirva; a da ana vem depois, de uma conta nova.
    let long = "a".repeat(32);
    for name in ["ana", "bia", long.as_str()] {
        sqlx::query(
            "INSERT INTO users (id, username, display_name, password_hash)
             VALUES (gen_random_uuid(), $1, 'X', 'sem-hash')",
        )
        .bind(name)
        .execute(&db)
        .await
        .unwrap();
    }
    migrate(&db, |name| name == LOGIN_MIGRATION).await;

    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT login, username FROM users ORDER BY login")
            .fetch_all(&db)
            .await
            .unwrap();
    for (login, username) in &rows {
        let prefix: String = login.chars().take(28).collect();
        let digits = username.strip_prefix(&prefix).unwrap_or_default();
        assert!(digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()));
        assert!(username.chars().count() <= 32);
    }

    // O app de hoje precisa das que vieram depois.
    migrate(&db, |name| name > LOGIN_MIGRATION).await;
    let app = app(db.clone());
    // A ana fica com a senha de uma conta criada pelo app.
    assert_eq!(register(&app, "nova").await.status, StatusCode::CREATED);
    sqlx::query(
        "UPDATE users SET password_hash = (SELECT password_hash FROM users WHERE login = 'login_nova')
         WHERE login = 'ana'",
    )
    .execute(&db)
    .await
    .unwrap();

    // Entra igual, pelo nome de antes, que agora é o login.
    let body = json!({"login": "ana", "password": "senha-forte-1"});
    let r = call(&app, "POST", "/auth/login", Some(body), None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_ne!(r.body["user"]["username"], "ana");
    let token = r.body["access_token"].as_str().unwrap().to_owned();

    // O nome antigo fica reservado: ninguém novo se passa pela ana.
    let body = json!({
        "login": "outro_login", "username": "ana", "display_name": "X",
        "password": "senha-forte-1",
    });
    let r = call(&app, "POST", "/auth/register", Some(body), None, None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["code"], "username_taken");

    // Mas a própria ana o tem de volta, depois de trocar o login.
    let put = async |what: &str, body: serde_json::Value| {
        let uri = format!("/users/@me/{what}");
        call(&app, "PUT", &uri, Some(body), Some(&token), None).await
    };
    let back = json!({"username": "ana", "password": "senha-forte-1"});
    let r = put("username", back.clone()).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "ainda é o login dela");
    assert!(r.body["message"].as_str().unwrap().contains("troque o login antes"));
    let login = json!({"login": "ana.entra", "password": "senha-forte-1"});
    assert_eq!(put("login", login).await.status, StatusCode::OK);
    let r = put("username", back).await;
    assert_eq!((r.status, &r.body["username"]), (StatusCode::OK, &json!("ana")));

    // Se ela o largar de novo, ele continua só dela, sem prazo.
    sqlx::query("UPDATE users SET username_changed_at = NULL").execute(&db).await.unwrap();
    let other = json!({"username": "ana.nova", "password": "senha-forte-1"});
    assert_eq!(put("username", other).await.status, StatusCode::OK);
    let free_at: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT free_at FROM retired_usernames WHERE username = 'ana'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(free_at, None);
}
