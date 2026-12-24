//! A subida do servidor num banco que uma versão mais nova já mudou.

use call_server::migrations;
use sqlx::{PgPool, migrate::MigrateError};

#[sqlx::test(migrations = false)]
async fn the_previous_version_starts_after_a_newer_one_changed_the_database(db: PgPool) {
    migrations::run(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99990101000000, 'da versao nova', true, '', 1)",
    )
    .execute(&db)
    .await
    .unwrap();
    migrations::run(&db).await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_known_migration_that_changed_is_refused(db: PgPool) {
    migrations::run(&db).await.unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET checksum = ''").execute(&db).await.unwrap();
    let err = migrations::run(&db).await.unwrap_err();
    assert!(matches!(err, MigrateError::VersionMismatch(_)), "{err}");
}
