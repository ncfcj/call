//! As migrations do banco, embutidas no binário.

use sqlx::{
    PgPool,
    migrate::{MigrateError, Migrator},
};

/// Aplica as que faltam. Uma migration que está no banco e não neste binário passa: é o que a
/// versão anterior encontra quando o `atualizar.sh` volta para ela, depois de a nova já ter
/// mudado o banco. Uma migration conhecida que mudou de conteúdo continua sendo erro.
///
/// # Errors
/// Se uma migration falhar, ou se uma já aplicada tiver mudado.
pub async fn run(db: &PgPool) -> Result<(), MigrateError> {
    let mut migrator: Migrator = sqlx::migrate!("../migrations");
    migrator.set_ignore_missing(true).run(db).await
}
