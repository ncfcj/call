//! O quadro de áudios do servidor (`proto::soundboard`): a lista, adicionar, renomear, apagar,
//! baixar e tocar. O áudio não passa pela voz: tocar difunde um aviso, e cada app toca a sua cópia.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use proto::{
    GuildId, GuildSound, RenameSoundRequest, ServerEvent, SoundId, UserId,
    sound::check_pcm,
    soundboard::{MAX_BYTES, MAX_SOUNDS, clean_name},
};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    guilds::log_action,
    sounds::{audio_response, normalize},
};
use crate::{
    access::guild_member,
    auth::AuthUser,
    error::{AppError, AppResult},
    state::AppState,
    upload::Upload,
};

#[derive(sqlx::FromRow)]
struct SoundRow {
    id: Uuid,
    name: String,
    created_by: Option<Uuid>,
}

impl From<SoundRow> for GuildSound {
    fn from(row: SoundRow) -> Self {
        Self { id: SoundId(row.id), name: row.name, created_by: row.created_by.map(UserId) }
    }
}

async fn fetch(db: &PgPool, guild: GuildId, sound: SoundId) -> AppResult<GuildSound> {
    let row: Option<SoundRow> = sqlx::query_as(
        "SELECT id, name, created_by FROM guild_sounds WHERE id = $1 AND guild_id = $2",
    )
    .bind(sound.0)
    .bind(guild.0)
    .fetch_optional(db)
    .await?;
    row.map(GuildSound::from).ok_or(AppError::NotFound)
}

/// O som, se `user` puder renomeá-lo e apagá-lo.
async fn managed(
    db: &PgPool,
    guild: GuildId,
    sound: SoundId,
    user: UserId,
) -> AppResult<GuildSound> {
    let access = guild_member(db, guild, user).await?;
    let sound = fetch(db, guild, sound).await?;
    access.require_sound_manager(sound.created_by)?;
    access.require_not_timed_out()?;
    Ok(sound)
}

fn changed(state: &AppState, guild: GuildId) {
    state.hub.publish(guild, &ServerEvent::GuildSoundsUpdate { guild_id: guild }, None);
}

/// `GET /guilds/{id}/sounds`: em ordem alfabética.
pub async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild): Path<GuildId>,
) -> AppResult<Json<Vec<GuildSound>>> {
    guild_member(&state.db, guild, user).await?;
    let rows: Vec<SoundRow> = sqlx::query_as(
        "SELECT id, name, created_by FROM guild_sounds WHERE guild_id = $1 ORDER BY lower(name), id",
    )
    .bind(guild.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(GuildSound::from).collect()))
}

#[derive(Deserialize)]
pub struct AddQuery {
    name: String,
}

/// `POST /guilds/{id}/sounds?name=`: o corpo é o PCM (ver `proto::sound`).
pub async fn add(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild): Path<GuildId>,
    Query(query): Query<AddQuery>,
    body: Upload,
) -> AppResult<(StatusCode, Json<GuildSound>)> {
    let body = body.bytes;
    guild_member(&state.db, guild, user).await?.require_not_timed_out()?;
    let name = clean_name(&query.name).map_err(AppError::Validation)?;
    check_pcm(&body, MAX_BYTES).map_err(AppError::Validation)?;
    state.limits.guild_sound.check(user)?;

    let mut tx = state.db.begin().await?;
    // Trava o servidor: dois envios ao mesmo tempo contam um de cada vez, e não passam do limite.
    sqlx::query("SELECT 1 FROM guilds WHERE id = $1 FOR UPDATE")
        .bind(guild.0)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM guild_sounds WHERE guild_id = $1")
        .bind(guild.0)
        .fetch_one(&mut *tx)
        .await?;
    if usize::try_from(count).is_ok_and(|n| n >= MAX_SOUNDS) {
        return Err(AppError::Conflict("o quadro já tem 24 sons; apague um para adicionar outro"));
    }
    let id = SoundId(Uuid::now_v7());
    sqlx::query(
        "INSERT INTO guild_sounds (id, guild_id, name, pcm, created_by) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id.0)
    .bind(guild.0)
    .bind(&name)
    .bind(normalize(&body))
    .bind(user.0)
    .execute(&mut *tx)
    .await?;
    log_action(&mut tx, guild, user, None, "sound_add", Some(&name)).await?;
    tx.commit().await?;
    changed(&state, guild);
    Ok((StatusCode::CREATED, Json(GuildSound { id, name, created_by: Some(user) })))
}

/// `PATCH /guilds/{id}/sounds/{som}`
pub async fn rename(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((guild, sound)): Path<(GuildId, SoundId)>,
    Json(req): Json<RenameSoundRequest>,
) -> AppResult<Json<GuildSound>> {
    let mut sound = managed(&state.db, guild, sound, user).await?;
    sound.name = clean_name(&req.name).map_err(AppError::Validation)?;
    sqlx::query("UPDATE guild_sounds SET name = $2 WHERE id = $1")
        .bind(sound.id.0)
        .bind(&sound.name)
        .execute(&state.db)
        .await?;
    changed(&state, guild);
    Ok(Json(sound))
}

/// `DELETE /guilds/{id}/sounds/{som}`
pub async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((guild, sound)): Path<(GuildId, SoundId)>,
) -> AppResult<StatusCode> {
    let sound = managed(&state.db, guild, sound, user).await?;
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM guild_sounds WHERE id = $1")
        .bind(sound.id.0)
        .execute(&mut *tx)
        .await?;
    log_action(&mut tx, guild, user, sound.created_by, "sound_remove", Some(&sound.name)).await?;
    tx.commit().await?;
    changed(&state, guild);
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /guilds/{id}/sounds/{som}`: o PCM.
pub async fn get(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((guild, sound)): Path<(GuildId, SoundId)>,
) -> AppResult<Response> {
    guild_member(&state.db, guild, user).await?;
    state.limits.download.check(user)?;
    let pcm: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT pcm FROM guild_sounds WHERE id = $1 AND guild_id = $2")
            .bind(sound.0)
            .bind(guild.0)
            .fetch_optional(&state.db)
            .await?;
    Ok(audio_response(pcm.ok_or(AppError::NotFound)?))
}

/// `POST /guilds/{id}/sounds/{som}/play`: toca para todos no canal de voz em que a pessoa está. O
/// canal vem da presença, e não do pedido: ninguém toca onde não está.
pub async fn play(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((guild, sound)): Path<(GuildId, SoundId)>,
) -> AppResult<StatusCode> {
    guild_member(&state.db, guild, user).await?.require_not_timed_out()?;
    let sound = fetch(&state.db, guild, sound).await?;
    let channel = state
        .voice_states
        .channel_of(guild, user)
        .ok_or(AppError::Forbidden("entre num canal de voz do servidor para tocar um som"))?;
    if state.voice_states.deafened(user) {
        return Err(AppError::Forbidden("ative o som para tocar no quadro de áudios"));
    }
    state.limits.sound_play.check(user)?;
    let event = ServerEvent::SoundPlay {
        guild_id: guild,
        channel_id: channel,
        sound_id: sound.id,
        user_id: user,
    };
    state.hub.publish(guild, &event, None);
    Ok(StatusCode::NO_CONTENT)
}
