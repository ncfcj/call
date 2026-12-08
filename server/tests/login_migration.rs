//! A migration do login separado nas contas que já existiam: o nome público vira o login, e o
//! público novo é o antigo com 4 algarismos.

mod common;

use axum::http::StatusCode;
use common::{app, call};
use serde_json::json;
use sqlx::PgPool;

const LOGIN_MIGRATION: &str = "20261212000000_nome_de_login.sql";

/// Aplica, em ordem, as migrations de `../migrations` até antes (`before = true`) ou só a do
/// login.
async fn migrate(db: &PgPool, before: bool) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../migrations");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    for file in files {
        let name = file.file_name().unwrap().to_str().unwrap().to_owned();
        let run = if before { name.as_str() < LOGIN_MIGRATION } else { name == LOGIN_MIGRATION };
        if run {
            sqlx::raw_sql(&std::fs::read_to_string(&file).unwrap()).execute(db).await.unwrap();
        }
    }
}

#[sqlx::test(migrations = false)]
async fn old_accounts_keep_logging_in_and_get_a_new_public_name(db: PgPool) {
    migrate(&db, true).await;
    // Contas de antes, com o hash de "senha-forte-1" de uma conta criada pelo app.
    let hash = call_server::auth::password::hash("senha-forte-1".to_owned()).await.unwrap();
    let long = "a".repeat(32);
    for name in ["ana", "bia", long.as_str()] {
        sqlx::query(
            "INSERT INTO users (id, username, display_name, password_hash)
             VALUES (gen_random_uuid(), $1, 'X', $2)",
        )
        .bind(name)
        .bind(&hash)
        .execute(&db)
        .await
        .unwrap();
    }
    migrate(&db, false).await;

    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT login, username FROM users ORDER BY login")
            .fetch_all(&db)
            .await
            .unwrap();
    for (login, username) in &rows {
        let prefix: String = login.chars().take(28).collect();
        let digits = username.strip_prefix(&prefix).unwrap_or_default();
        assert!(digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()), "{username}");
        assert!(username.chars().count() <= 32);
    }

    let app = app(db);
    // Entra igual, pelo nome de antes, que agora é o login.
    let body = json!({"login": "ana", "password": "senha-forte-1"});
    let r = call(&app, "POST", "/auth/login", Some(body), None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_ne!(r.body["user"]["username"], "ana");

    // O nome antigo fica reservado: ninguém novo se passa pela ana.
    let body = json!({
        "login": "outro_login", "username": "ana", "display_name": "X",
        "password": "senha-forte-1",
    });
    let r = call(&app, "POST", "/auth/register", Some(body), None, None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["code"], "username_taken");
}
