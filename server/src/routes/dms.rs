//! Conversas privadas (ADR 0001): canais sem servidor entre dois amigos. As mensagens passam
//! pelas rotas de `messages`, que entregam o `MESSAGE_CREATE` só aos dois.

use axum::{Json, extract::State};
use proto::{ChannelId, Dm, MessageId, OpenDmRequest, User, UserId};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    routes::{friends::are_friends, users::UserRow},
    state::AppState,
};

#[derive(sqlx::FromRow)]
struct DmRow {
    channel_id: Uuid,
    id: Uuid,
    username: String,
    display_name: String,
    avatar_id: Option<Uuid>,
    last_message_id: Option<Uuid>,
}

impl From<DmRow> for Dm {
    fn from(row: DmRow) -> Self {
        let user = User::from(UserRow {
            id: row.id,
            username: row.username,
            display_name: row.display_name,
            avatar_id: row.avatar_id,
        });
        Self {
            channel_id: ChannelId(row.channel_id),
            user,
            last_message_id: row.last_message_id.map(MessageId),
        }
    }
}

/// As conversas de `$1` (ou só a do canal `$2`), com a outra pessoa e a última mensagem.
/// O id da conversa e o das mensagens são UUIDv7: a mais recente tem o maior.
const SELECT_DMS: &str = "SELECT * FROM (
        SELECT d.channel_id, u.id, u.username, u.display_name, u.avatar_id,
            (SELECT m.id FROM messages m WHERE m.channel_id = d.channel_id
             ORDER BY m.id DESC LIMIT 1) AS last_message_id
        FROM dm_channels d
        JOIN users u ON u.id = CASE WHEN d.user_low = $1 THEN d.user_high ELSE d.user_low END
        WHERE $1 IN (d.user_low, d.user_high) AND ($2::uuid IS NULL OR d.channel_id = $2)
    ) t
    ORDER BY COALESCE(last_message_id, channel_id) DESC";

async fn dms(db: &PgPool, me: UserId, channel: Option<Uuid>) -> sqlx::Result<Vec<Dm>> {
    let rows: Vec<DmRow> =
        sqlx::query_as(SELECT_DMS).bind(me.0).bind(channel).fetch_all(db).await?;
    Ok(rows.into_iter().map(Dm::from).collect())
}

/// `GET /dms`: as suas conversas, da última mensagem mais recente para a mais antiga.
pub async fn list(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
) -> AppResult<Json<Vec<Dm>>> {
    Ok(Json(dms(&state.db, me, None).await?))
}

/// `POST /dms {user_id}`: abre a conversa com um amigo, ou devolve a que já existe. Quem não é
/// amigo recebe 403.
pub async fn open(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Json(req): Json<OpenDmRequest>,
) -> AppResult<Json<Dm>> {
    let them = req.user_id;
    if them == me {
        return Err(AppError::Validation("você não conversa consigo mesmo"));
    }
    if !are_friends(&state.db, me, them).await? {
        return Err(AppError::Forbidden("Só amigos conversam em particular"));
    }
    let (low, high) = (me.0.min(them.0), me.0.max(them.0));
    let mut tx = state.db.begin().await?;
    let channel = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO channels (id, guild_id, name, kind) VALUES ($1, NULL, 'conversa', 'dm')",
    )
    .bind(channel)
    .execute(&mut *tx)
    .await?;
    let created = sqlx::query(
        "INSERT INTO dm_channels (channel_id, user_low, user_high) VALUES ($1, $2, $3)
         ON CONFLICT (user_low, user_high) DO NOTHING",
    )
    .bind(channel)
    .bind(low)
    .bind(high)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    // Já havia uma conversa: desfaz o canal novo e devolve a antiga.
    if created == 1 {
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    let existing: Uuid = sqlx::query_scalar(
        "SELECT channel_id FROM dm_channels WHERE user_low = $1 AND user_high = $2",
    )
    .bind(low)
    .bind(high)
    .fetch_one(&state.db)
    .await?;
    let dm = dms(&state.db, me, Some(existing)).await?.into_iter().next();
    Ok(Json(dm.ok_or(AppError::NotFound)?))
}
