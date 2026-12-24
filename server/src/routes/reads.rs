//! Até onde você leu cada canal e cada conversa privada. Ler num aparelho vale em todos.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use proto::{ChannelId, MarkReadRequest, MessageId, ReadState, ServerEvent};
use uuid::Uuid;

use crate::{access::message_place, auth::AuthUser, error::AppResult, state::AppState};

/// `GET /users/@me/reads`: um item por canal dos seus servidores e por conversa privada.
///
/// Num canal de servidor sem marca (você acabou de entrar, ou ele é novo), o que já existe conta
/// como lido, e a marca nasce aqui. Numa conversa privada sem marca, quem decide é o app, que
/// pode ter a dele de antes de o servidor guardar isto.
pub async fn list(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
) -> AppResult<Json<Vec<ReadState>>> {
    sqlx::query(
        "INSERT INTO channel_reads (user_id, channel_id, message_id)
         SELECT $1, c.id, COALESCE(
             (SELECT m.id FROM messages m WHERE m.channel_id = c.id ORDER BY m.id DESC LIMIT 1),
             $2)
         FROM channels c JOIN guild_members g ON g.guild_id = c.guild_id AND g.user_id = $1
         WHERE NOT EXISTS (SELECT 1 FROM channel_reads r
                           WHERE r.user_id = $1 AND r.channel_id = c.id)
         ON CONFLICT DO NOTHING",
    )
    .bind(me.0)
    .bind(Uuid::nil())
    .execute(&state.db)
    .await?;

    let rows: Vec<(Uuid, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT mine.id, r.message_id,
             (SELECT m.id FROM messages m
              WHERE m.channel_id = mine.id AND m.author_id IS DISTINCT FROM $1
                AND (r.message_id IS NULL OR m.id > r.message_id)
              ORDER BY m.id DESC LIMIT 1)
         FROM (
             SELECT c.id FROM channels c
             JOIN guild_members g ON g.guild_id = c.guild_id AND g.user_id = $1
             UNION ALL
             SELECT channel_id FROM dm_channels WHERE $1 IN (user_low, user_high)
         ) mine
         LEFT JOIN channel_reads r ON r.user_id = $1 AND r.channel_id = mine.id",
    )
    .bind(me.0)
    .fetch_all(&state.db)
    .await?;
    let reads = rows.into_iter().map(|(channel, read, unread)| ReadState {
        channel_id: ChannelId(channel),
        read: read.map(MessageId),
        unread: unread.map(MessageId),
    });
    Ok(Json(reads.collect()))
}

/// `PUT /channels/{id}/read`: você leu até esta mensagem. A marca só anda para a frente, e nunca
/// passa da última que existe. Quando anda, os seus outros aparelhos recebem `READ_UPDATE`.
pub async fn mark(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(channel): Path<ChannelId>,
    Json(req): Json<MarkReadRequest>,
) -> AppResult<StatusCode> {
    message_place(&state.db, channel, me).await?;
    let moved: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO channel_reads (user_id, channel_id, message_id)
         SELECT $1, $2, LEAST($3, last.id)
         FROM (SELECT id FROM messages WHERE channel_id = $2 ORDER BY id DESC LIMIT 1) last
         ON CONFLICT (user_id, channel_id) DO UPDATE SET message_id = EXCLUDED.message_id
             WHERE channel_reads.message_id < EXCLUDED.message_id
         RETURNING message_id",
    )
    .bind(me.0)
    .bind(channel.0)
    .bind(req.message_id.0)
    .fetch_optional(&state.db)
    .await?;
    if let Some(message) = moved {
        let event = ServerEvent::ReadUpdate { channel_id: channel, message_id: MessageId(message) };
        state.hub.send_to(&[me], &event);
    }
    Ok(StatusCode::NO_CONTENT)
}
