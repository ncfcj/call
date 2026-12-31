//! Retenção: apaga de vez as mensagens mais velhas que `MESSAGE_TTL_DAYS`, os convites que não
//! dão mais entrada, os refresh tokens que não valem mais, os códigos de e-mail vencidos e as imagens
//! que nenhuma mensagem levou.

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::code::CHALLENGE_MINUTES;

/// Cada rodada acorda o compute do Neon por uns 5 min; de hora em hora gastaria a cota à toa.
const INTERVAL: Duration = Duration::from_secs(21_600); // 6 h
/// Mensagens por `DELETE`, para não segurar muitas linhas numa transação só.
const BATCH: i64 = 1000;

/// Roda para sempre: um expurgo na subida e outro a cada [`INTERVAL`].
pub async fn run(db: PgPool, ttl_days: u32) {
    let mut interval = tokio::time::interval(INTERVAL);
    loop {
        interval.tick().await;
        match purge(&db, ttl_days, Utc::now()).await {
            Ok(deleted) => tracing::info!(deleted, ttl_days, "expurgo de mensagens"),
            Err(err) => tracing::error!(error = ?err, "falha no expurgo de mensagens"),
        }
        match purge_invites(&db).await {
            Ok(deleted) => tracing::info!(deleted, "expurgo de convites"),
            Err(err) => tracing::error!(error = ?err, "falha no expurgo de convites"),
        }
        match purge_refresh_tokens(&db).await {
            Ok(deleted) => tracing::info!(deleted, "expurgo de refresh tokens"),
            Err(err) => tracing::error!(error = ?err, "falha no expurgo de refresh tokens"),
        }
        match purge_codes(&db).await {
            Ok(deleted) => tracing::info!(deleted, "expurgo de códigos de e-mail"),
            Err(err) => tracing::error!(error = ?err, "falha no expurgo de códigos de e-mail"),
        }
        match purge_images(&db).await {
            Ok(deleted) => tracing::info!(deleted, "expurgo de imagens sem mensagem"),
            Err(err) => tracing::error!(error = ?err, "falha no expurgo de imagens sem mensagem"),
        }
    }
}

/// Apaga as mensagens vencidas em `now`. Devolve quantas apagou.
pub async fn purge(db: &PgPool, ttl_days: u32, now: DateTime<Utc>) -> sqlx::Result<u64> {
    let cutoff = first_id_at(now - TimeDelta::days(ttl_days.into()));
    let mut deleted = 0;
    loop {
        let batch = sqlx::query(
            "DELETE FROM messages
             WHERE id IN (SELECT id FROM messages WHERE id < $1 ORDER BY id LIMIT $2)",
        )
        .bind(cutoff)
        .bind(BATCH)
        .execute(db)
        .await?
        .rows_affected();
        if batch == 0 {
            return Ok(deleted);
        }
        deleted += batch;
    }
}

/// Apaga os convites vencidos há mais de 30 dias: até lá, ficam no histórico do diálogo de
/// convite. Devolve quantos apagou.
pub async fn purge_invites(db: &PgPool) -> sqlx::Result<u64> {
    sqlx::query("DELETE FROM guild_invites WHERE expires_at <= now() - interval '30 days'")
        .execute(db)
        .await
        .map(|r| r.rows_affected())
}

/// Apaga os refresh tokens que há mais de 30 dias não servem para nada. Devolve quantos apagou.
///
/// Ficam os que ainda decidem algo quando voltam (ver `auth::refresh`): o último usado da família,
/// que pode não ter recebido o sucessor, e o revogado de uma família viva, que denuncia o roubo.
pub async fn purge_refresh_tokens(db: &PgPool) -> sqlx::Result<u64> {
    sqlx::query(
        "DELETE FROM refresh_tokens t
         WHERE t.expires_at <= now() - interval '30 days'
            OR (t.revoked_at IS NULL AND EXISTS (
                    SELECT 1 FROM refresh_tokens later
                    WHERE later.family_id = t.family_id AND later.used_at > t.used_at
                      AND later.used_at <= now() - interval '30 days'))
            OR (t.revoked_at <= now() - interval '30 days' AND NOT EXISTS (
                    SELECT 1 FROM refresh_tokens live
                    WHERE live.family_id = t.family_id AND live.revoked_at IS NULL))",
    )
    .execute(db)
    .await
    .map(|r| r.rows_affected())
}

/// Apaga os códigos de e-mail que não dá mais para usar nem reenviar, com os cadastros à espera
/// deles. Devolve quantos apagou.
pub async fn purge_codes(db: &PgPool) -> sqlx::Result<u64> {
    sqlx::query("DELETE FROM email_codes WHERE created_at <= $1")
        .bind(Utc::now() - TimeDelta::minutes(CHALLENGE_MINUTES))
        .execute(db)
        .await
        .map(|r| r.rows_affected())
}

/// Apaga as imagens enviadas há mais de 1 hora que nenhuma mensagem levou. As outras vão junto com a
/// mensagem delas. Devolve quantas apagou.
pub async fn purge_images(db: &PgPool) -> sqlx::Result<u64> {
    sqlx::query(
        "DELETE FROM message_images
         WHERE message_id IS NULL AND created_at <= now() - interval '1 hour'",
    )
    .execute(db)
    .await
    .map(|r| r.rows_affected())
}

/// Menor UUIDv7 possível em `at`: os 48 bits mais altos são o tempo em milissegundos.
fn first_id_at(at: DateTime<Utc>) -> Uuid {
    let ms = u64::try_from(at.timestamp_millis()).unwrap_or(0);
    Uuid::from_u128(u128::from(ms) << 80)
}

#[cfg(test)]
mod tests {
    use uuid::{NoContext, Timestamp};

    use super::*;

    #[test]
    fn cutoff_splits_ids_by_their_millisecond() {
        let at = DateTime::from_timestamp_millis(1_800_000_000_123).unwrap();
        let id =
            |ms: u32| Uuid::new_v7(Timestamp::from_unix(NoContext, 1_800_000_000, ms * 1_000_000));
        assert!(id(122) < first_id_at(at));
        assert!(id(123) >= first_id_at(at));
    }

    #[test]
    fn a_ttl_before_1970_deletes_nothing() {
        assert_eq!(first_id_at(DateTime::from_timestamp_millis(-1).unwrap()), Uuid::nil());
    }
}
