//! A música na sala (`proto::music`): a biblioteca do servidor e os comandos do player. O áudio não
//! passa pela voz: cada app baixa a faixa em pedaços e toca a sua cópia no ponto que o
//! [`crate::music`] conta.

use std::time::{Duration, Instant};

use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use proto::{
    GuildId, MusicCommand, MusicTrack, ServerEvent, TrackId, UserId, Video,
    music::{
        CHUNK_PACKETS, MAX_BYTES, MAX_PACKETS, MAX_QUEUE, MAX_TRACKS, PACKET_BYTES, PACKET_MS,
        check_track, clean_title, is_video_id,
    },
};
use serde::Deserialize;
use uuid::Uuid;

use super::{guilds::log_action, sounds::audio_response};
use crate::{
    access::guild_member,
    auth::AuthUser,
    error::{AppError, AppResult},
    music::{NewItem, Outcome},
    state::AppState,
};

/// O prazo de um envio. Sem ele, uma conexão parada prenderia uma das vagas de envio.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(240);

#[derive(sqlx::FromRow)]
struct TrackRow {
    id: Uuid,
    title: String,
    artist: Option<String>,
    packets: i32,
    created_by: Option<Uuid>,
}

impl From<TrackRow> for MusicTrack {
    fn from(row: TrackRow) -> Self {
        Self {
            id: TrackId(row.id),
            title: row.title,
            artist: row.artist,
            duration_ms: duration_ms(row.packets),
            created_by: row.created_by.map(UserId),
        }
    }
}

fn duration_ms(packets: i32) -> u32 {
    u32::try_from(packets).unwrap_or(0) * PACKET_MS
}

fn changed(state: &AppState, guild: GuildId) {
    state.hub.publish(guild, &ServerEvent::GuildMusicUpdate { guild_id: guild }, None);
}

/// `GET /guilds/{id}/music`: em ordem alfabética.
pub async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild): Path<GuildId>,
) -> AppResult<Json<Vec<MusicTrack>>> {
    guild_member(&state.db, guild, user).await?;
    let rows: Vec<TrackRow> = sqlx::query_as(
        "SELECT id, title, artist, packets, created_by FROM music_tracks
         WHERE guild_id = $1 ORDER BY lower(title), id",
    )
    .bind(guild.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(MusicTrack::from).collect()))
}

#[derive(Deserialize)]
pub struct AddQuery {
    title: String,
    artist: Option<String>,
}

/// `POST /guilds/{id}/music?title=&artist=`: o corpo é a faixa (ver `proto::music`).
pub async fn add(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild): Path<GuildId>,
    Query(query): Query<AddQuery>,
    body: Body,
) -> AppResult<(StatusCode, Json<MusicTrack>)> {
    guild_member(&state.db, guild, user).await?.require_not_timed_out()?;
    let title = clean_title(&query.title).map_err(AppError::Validation)?;
    let artist =
        query.artist.as_deref().map(clean_title).transpose().map_err(AppError::Validation)?;
    state.limits.music_track.check(user)?;

    // Cada envio ocupa até 9,6 MB de memória: só alguns são lidos por vez, e os outros esperam.
    let _slot = state.music_uploads.acquire().await.map_err(anyhow::Error::from)?;
    let audio = tokio::time::timeout(UPLOAD_TIMEOUT, to_bytes(body, MAX_BYTES))
        .await
        .map_err(|_| AppError::Validation("o envio demorou demais; tente de novo"))?
        .map_err(|_| AppError::Validation("a música não chegou inteira, ou passa de 10 minutos"))?;
    let packets = check_track(&audio).map_err(AppError::Validation)?;
    let packets = i32::try_from(packets).map_err(anyhow::Error::from)?;

    let mut tx = state.db.begin().await?;
    // Trava o servidor: dois envios ao mesmo tempo contam um de cada vez, e não passam do limite.
    sqlx::query("SELECT 1 FROM guilds WHERE id = $1 FOR UPDATE")
        .bind(guild.0)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM music_tracks WHERE guild_id = $1")
        .bind(guild.0)
        .fetch_one(&mut *tx)
        .await?;
    if usize::try_from(count).is_ok_and(|n| n >= MAX_TRACKS) {
        return Err(AppError::Conflict("a biblioteca já tem 100 músicas; apague uma antes"));
    }
    // Sem trava entre servidores: envios simultâneos passam do teto em poucas faixas, no máximo.
    let stored: i64 = sqlx::query_scalar("SELECT coalesce(sum(packets), 0) FROM music_tracks")
        .fetch_one(&mut *tx)
        .await?;
    let stored = u64::try_from(stored).unwrap_or(0) * PACKET_BYTES as u64;
    if stored + audio.len() as u64 > u64::from(state.caps.music_mb) * 1_000_000 {
        return Err(AppError::Conflict("o espaço para músicas do Call acabou"));
    }
    let id = TrackId(Uuid::now_v7());
    sqlx::query(
        "INSERT INTO music_tracks (id, guild_id, title, artist, packets, audio, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id.0)
    .bind(guild.0)
    .bind(&title)
    .bind(&artist)
    .bind(packets)
    .bind(&audio[..])
    .bind(user.0)
    .execute(&mut *tx)
    .await?;
    log_action(&mut tx, guild, user, None, "music_add", Some(&title)).await?;
    tx.commit().await?;
    changed(&state, guild);
    let duration_ms = duration_ms(packets);
    let track = MusicTrack { id, title, artist, duration_ms, created_by: Some(user) };
    Ok((StatusCode::CREATED, Json(track)))
}

/// `DELETE /guilds/{id}/music/{faixa}`: apaga quem enviou, o dono e os moderadores com "Gerenciar os
/// áudios". A faixa sai também das filas.
pub async fn remove(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((guild, track)): Path<(GuildId, TrackId)>,
) -> AppResult<StatusCode> {
    let access = guild_member(&state.db, guild, user).await?;
    let row: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT title, created_by FROM music_tracks WHERE id = $1 AND guild_id = $2",
    )
    .bind(track.0)
    .bind(guild.0)
    .fetch_optional(&state.db)
    .await?;
    let (title, created_by) = row.ok_or(AppError::NotFound)?;
    let created_by = created_by.map(UserId);
    access.require_sound_manager(created_by)?;
    access.require_not_timed_out()?;

    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM music_tracks WHERE id = $1").bind(track.0).execute(&mut *tx).await?;
    log_action(&mut tx, guild, user, created_by, "music_remove", Some(&title)).await?;
    tx.commit().await?;
    state.players.forget_track(&state.hub, guild, track);
    changed(&state, guild);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ChunkQuery {
    /// O primeiro pacote do pedaço.
    #[serde(default)]
    from: u32,
}

/// `GET /guilds/{id}/music/{faixa}?from=`: até [`CHUNK_PACKETS`] pacotes. Depois do fim, vazio.
pub async fn get(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((guild, track)): Path<(GuildId, TrackId)>,
    Query(query): Query<ChunkQuery>,
) -> AppResult<Response> {
    guild_member(&state.db, guild, user).await?;
    state.limits.download.check(user)?;
    let bytes = |packets: u32| packets as usize * PACKET_BYTES;
    let first =
        i32::try_from(bytes(query.from.min(MAX_PACKETS)) + 1).map_err(anyhow::Error::from)?;
    let length = i32::try_from(bytes(CHUNK_PACKETS)).map_err(anyhow::Error::from)?;
    let audio: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT substring(audio FROM $3 FOR $4) FROM music_tracks WHERE id = $1 AND guild_id = $2",
    )
    .bind(track.0)
    .bind(guild.0)
    .bind(first)
    .bind(length)
    .fetch_optional(&state.db)
    .await?;
    Ok(audio_response(audio.ok_or(AppError::NotFound)?))
}

/// `POST /guilds/{id}/music/player`: manda no player da sala em que a pessoa está. O canal vem da
/// presença, e não do pedido: ninguém mexe na música de onde não está.
pub async fn command(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild): Path<GuildId>,
    Json(command): Json<MusicCommand>,
) -> AppResult<StatusCode> {
    guild_member(&state.db, guild, user).await?.require_not_timed_out()?;
    let channel = state
        .voice_states
        .channel_of(guild, user)
        .ok_or(AppError::Forbidden("entre numa sala de voz do grupo para tocar música"))?;
    state.limits.music_command.check(user)?;

    let now = Instant::now();
    let (players, hub) = (&state.players, &state.hub);
    match command {
        MusicCommand::Add { tracks } => {
            let new = new_items(&state, guild, &tracks).await?;
            if !players.add(hub, guild, channel, user, &new) {
                return Err(AppError::Conflict("a fila já tem 100 músicas"));
            }
        }
        MusicCommand::AddVideo { video } => {
            let new = [NewItem::video(checked(&video)?)];
            if !players.add(hub, guild, channel, user, &new) {
                return Err(AppError::Conflict("a fila já tem 100 músicas"));
            }
        }
        MusicCommand::VideoLength { item, duration_ms } => {
            players.change(hub, channel, |p| p.video_length(item, duration_ms));
        }
        MusicCommand::Play => players.change(hub, channel, |p| p.play(now)),
        MusicCommand::Pause => players.change(hub, channel, |p| p.pause(now)),
        MusicCommand::Stop => players.change(hub, channel, |_| Outcome::Ended),
        MusicCommand::Next { item } => players.change(hub, channel, |p| p.next(item, now)),
        MusicCommand::Previous { item } => players.change(hub, channel, |p| p.previous(item, now)),
        MusicCommand::Jump { item } => players.change(hub, channel, |p| p.jump(item, now)),
        MusicCommand::Seek { position_ms } => {
            players.change(hub, channel, |p| p.seek(position_ms, now));
        }
        MusicCommand::Remove { item } => players.change(hub, channel, |p| p.remove(item, now)),
        MusicCommand::Shuffle => players.change(hub, channel, crate::music::Player::shuffle),
        MusicCommand::Repeat { on } => players.change(hub, channel, |p| p.set_repeat(on)),
    }
    Ok(StatusCode::NO_CONTENT)
}

/// O vídeo pedido, se o id e o título têm a forma certa. Se ele existe, só o YouTube sabe.
fn checked(video: &Video) -> AppResult<Video> {
    if !is_video_id(&video.id) {
        return Err(AppError::Validation("o link não é de um vídeo do YouTube"));
    }
    let title = clean_title(&video.title).map_err(AppError::Validation)?;
    Ok(Video { id: video.id.clone(), title })
}

/// As faixas pedidas que existem na biblioteca de `guild`, na ordem do pedido.
async fn new_items(
    state: &AppState,
    guild: GuildId,
    tracks: &[TrackId],
) -> AppResult<Vec<NewItem>> {
    let ids: Vec<Uuid> = tracks.iter().take(MAX_QUEUE).map(|t| t.0).collect();
    let found: Vec<(Uuid, i32)> =
        sqlx::query_as("SELECT id, packets FROM music_tracks WHERE guild_id = $1 AND id = ANY($2)")
            .bind(guild.0)
            .bind(&ids)
            .fetch_all(&state.db)
            .await?;
    let items: Vec<NewItem> = ids
        .iter()
        .filter_map(|id| found.iter().find(|(track, _)| track == id))
        .map(|(id, packets)| NewItem {
            track_id: TrackId(*id),
            duration_ms: duration_ms(*packets),
            video: None,
        })
        .collect();
    if items.is_empty() { Err(AppError::NotFound) } else { Ok(items) }
}
