//! Expurgo das mensagens vencidas, contra o histórico que a API devolve, e dos refresh tokens.

mod common;

use std::time::Duration;

use call_server::retention::{purge, purge_refresh_tokens, run};
use chrono::{TimeDelta, Utc};
use common::{app, call, register};
use serde_json::json;
use sqlx::PgPool;
use uuid::{NoContext, Timestamp, Uuid};

#[sqlx::test(migrations = "../migrations")]
async fn expired_messages_leave_the_history(db: PgPool) {
    let app = app(db.clone());
    let token = register(&app, "ana").await.body["access_token"].as_str().unwrap().to_owned();
    let token = Some(token.as_str());
    let guild = call(&app, "POST", "/guilds", Some(json!({"name": "G1"})), token, None).await;
    let uri = format!("/guilds/{}/channels", guild.body["id"].as_str().unwrap());
    let channels = call(&app, "GET", &uri, None, token, None).await;
    let text = channels.body.as_array().unwrap().iter().find(|c| c["kind"] == "text").unwrap();
    let channel: Uuid = text["id"].as_str().unwrap().parse().unwrap();
    let uri = format!("/channels/{channel}/messages");

    let now = Utc::now();
    let insert = async |age: TimeDelta, content: &str| {
        let secs = u64::try_from((now - age).timestamp()).unwrap();
        sqlx::query("INSERT INTO messages (id, channel_id, content) VALUES ($1, $2, $3)")
            .bind(Uuid::new_v7(Timestamp::from_unix(NoContext, secs, 0)))
            .bind(channel)
            .bind(content)
            .execute(&db)
            .await
            .unwrap();
    };
    insert(TimeDelta::days(30) + TimeDelta::minutes(1), "vencida").await;
    insert(TimeDelta::days(30) - TimeDelta::minutes(1), "quase").await;
    call(&app, "POST", &uri, Some(json!({"content": "nova"})), token, None).await;

    assert_eq!(purge(&db, 30, now).await.unwrap(), 1);
    let history = call(&app, "GET", &uri, None, token, None).await;
    let contents: Vec<_> =
        history.body.as_array().unwrap().iter().map(|m| m["content"].clone()).collect();
    assert_eq!(contents, ["quase", "nova"]);

    // Mais de um lote (os ids baixos são de 1970).
    sqlx::query(
        "INSERT INTO messages (id, channel_id, content)
         SELECT lpad(to_hex(n), 32, '0')::uuid, $1, 'antiga' FROM generate_series(1, 2500) n",
    )
    .bind(channel)
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(purge(&db, 30, now).await.unwrap(), 2500);
    assert_eq!(purge(&db, 30, now).await.unwrap(), 0);

    // A tarefa do servidor expurga assim que sobe.
    insert(TimeDelta::days(31), "vencida").await;
    let task = tokio::spawn(run(db.clone(), 30));
    let count = async || {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM messages").fetch_one(&db).await.unwrap()
    };
    let purged = async {
        while count().await != 2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), purged).await.expect("não expurgou");
    task.abort();
}

/// Cada caso é uma família: há quantos dias cada token foi usado, há quantos foi revogado, e em
/// quantos vence (negativo, já venceu).
#[sqlx::test(migrations = "../migrations")]
async fn only_useless_refresh_tokens_are_purged(db: PgPool) {
    let app = app(db.clone());
    register(&app, "ana").await;
    let user: Uuid = sqlx::query_scalar("SELECT id FROM users").fetch_one(&db).await.unwrap();
    sqlx::query("DELETE FROM refresh_tokens").execute(&db).await.unwrap();

    let (viva, encerrada, encerrada_ontem, parada) = (1, 2, 3, 4);
    let cases = [
        (viva, "usado, com o sucessor usado há 31 dias", Some(32), None, 300, false),
        (viva, "usado, com o sucessor usado há 29 dias", Some(31), None, 300, true),
        (viva, "o último usado", Some(29), None, 300, true),
        (viva, "revogado de uma família viva", None, Some(40), 300, true),
        (viva, "ativo", None, None, 365, true),
        (viva, "vencido há 31 dias", None, None, -31, false),
        (viva, "vencido há 29 dias", None, None, -29, true),
        (encerrada, "revogado há 31 dias", Some(50), Some(31), 300, false),
        (encerrada_ontem, "revogado ontem", None, Some(1), 300, true),
        (parada, "a resposta se perdeu, e o app ficou 60 dias fechado", Some(60), None, 300, true),
        (parada, "o sucessor que se perdeu", None, None, 305, true),
    ];
    for (family, name, used, revoked, expires, _) in cases {
        sqlx::query(
            "INSERT INTO refresh_tokens
                 (id, user_id, family_id, token_hash, used_at, revoked_at, expires_at)
             VALUES ($1, $2, $3, convert_to($4, 'UTF8'), now() - make_interval(days => $5),
                     now() - make_interval(days => $6), now() + make_interval(days => $7))",
        )
        .bind(Uuid::now_v7())
        .bind(user)
        .bind(Uuid::from_u128(family))
        .bind(name)
        .bind(used)
        .bind(revoked)
        .bind(expires)
        .execute(&db)
        .await
        .unwrap();
    }

    let stays: Vec<&str> = cases.iter().filter(|c| c.5).map(|c| c.1).collect();
    let deleted = (cases.len() - stays.len()) as u64;
    assert_eq!(purge_refresh_tokens(&db).await.unwrap(), deleted);
    let mut left: Vec<String> =
        sqlx::query_scalar("SELECT convert_from(token_hash, 'UTF8') FROM refresh_tokens")
            .fetch_all(&db)
            .await
            .unwrap();
    left.sort_by_key(|name| cases.iter().position(|c| c.1 == name));
    assert_eq!(left, stays);
}
