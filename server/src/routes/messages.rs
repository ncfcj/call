use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use proto::{
    AvatarId, ChannelId, CreateMessageRequest, Message, MessageId, MessageKind, MessagesQuery,
    ServerEvent, Status, UpdateMessageRequest, User, UserId,
    message::{MESSAGES_PAGE_DEFAULT, MESSAGES_PAGE_MAX, message_content},
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    access::{MessagePlace, channel_rights, message_place},
    auth::AuthUser,
    error::{AppError, AppResult},
    routes::{friends::are_friends, images},
    state::AppState,
};

#[derive(sqlx::FromRow)]
struct MessageRow {
    id: Uuid,
    channel_id: Uuid,
    content: String,
    created_at: DateTime<Utc>,
    edited_at: Option<DateTime<Utc>>,
    kind: String,
    // LEFT JOIN users: tudo nulo quando o autor foi apagado.
    author_id: Option<Uuid>,
    username: Option<String>,
    display_name: Option<String>,
    avatar_id: Option<Uuid>,
}

impl From<MessageRow> for Message {
    fn from(row: MessageRow) -> Self {
        let author = match (row.author_id, row.username, row.display_name) {
            (Some(id), Some(username), Some(display_name)) => {
                let avatar = row.avatar_id.map(AvatarId);
                Some(User {
                    id: UserId(id),
                    username,
                    display_name,
                    avatar,
                    status: Status::default(),
                })
            }
            _ => None,
        };
        Self {
            id: MessageId(row.id),
            channel_id: ChannelId(row.channel_id),
            author,
            content: row.content,
            created_at: row.created_at,
            edited_at: row.edited_at,
            kind: match row.kind.as_str() {
                "call_missed" => MessageKind::CallMissed,
                "call_ended" => MessageKind::CallEnded,
                _ => MessageKind::Text,
            },
            images: Vec::new(),
        }
    }
}

/// De onde a página do histórico começa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cursor {
    Latest,
    Before(MessageId),
    After(MessageId),
}

/// Valida a query do histórico: `limit` de 1 a 100 (padrão 50) e no máximo um cursor.
fn page(q: &MessagesQuery) -> AppResult<(u32, Cursor)> {
    let limit = q.limit.unwrap_or(MESSAGES_PAGE_DEFAULT);
    if !(1..=MESSAGES_PAGE_MAX).contains(&limit) {
        return Err(AppError::Validation("limit precisa ficar entre 1 e 100"));
    }
    let cursor = match (q.before, q.after) {
        (Some(_), Some(_)) => return Err(AppError::Validation("use before ou after, não os dois")),
        (Some(before), None) => Cursor::Before(before),
        (None, Some(after)) => Cursor::After(after),
        (None, None) => Cursor::Latest,
    };
    Ok((limit, cursor))
}

const SELECT_MESSAGE: &str = "SELECT m.id, m.channel_id, m.content, m.created_at, m.edited_at,
        m.kind, u.id AS author_id, u.username, u.display_name, u.avatar_id
    FROM messages m LEFT JOIN users u ON u.id = m.author_id";

/// O mesmo, da linha `m` que um `INSERT` ou `UPDATE ... RETURNING *` acabou de gravar.
const SELECT_WRITTEN: &str = "SELECT m.id, m.channel_id, m.content, m.created_at, m.edited_at,
        m.kind, u.id AS author_id, u.username, u.display_name, u.avatar_id
    FROM m LEFT JOIN users u ON u.id = m.author_id";

/// Canal (de texto, ou o chat de um canal de voz) em que o usuário é membro, ou conversa privada
/// em que ele participa.
async fn text_channel(
    state: &AppState,
    channel: ChannelId,
    user: UserId,
) -> AppResult<MessagePlace> {
    message_place(&state.db, channel, user).await
}

/// `GET /channels/{id}/messages?before=<id>|after=<id>&limit=50`
///
/// Sempre em ordem cronológica. Os cursores funcionam porque o UUIDv7 é ordenável por tempo.
pub async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(channel): Path<ChannelId>,
    Query(q): Query<MessagesQuery>,
) -> AppResult<Json<Vec<Message>>> {
    text_channel(&state, channel, user).await?;
    let (limit, cursor) = page(&q)?;

    let rows: Vec<MessageRow> = match cursor {
        Cursor::After(after) => {
            let sql = format!(
                "{SELECT_MESSAGE} WHERE m.channel_id = $1 AND m.id > $2 ORDER BY m.id LIMIT $3"
            );
            sqlx::query_as(&sql)
                .bind(channel.0)
                .bind(after.0)
                .bind(i64::from(limit))
                .fetch_all(&state.db)
                .await?
        }
        Cursor::Latest | Cursor::Before(_) => {
            let before = match cursor {
                Cursor::Before(id) => Some(id),
                _ => None,
            };
            // As mais novas primeiro para o LIMIT cortar as antigas; depois inverte.
            let sql = format!(
                "{SELECT_MESSAGE} WHERE m.channel_id = $1 AND ($2::uuid IS NULL OR m.id < $2)
                 ORDER BY m.id DESC LIMIT $3"
            );
            let mut rows: Vec<MessageRow> = sqlx::query_as(&sql)
                .bind(channel.0)
                .bind(before.map(|id| id.0))
                .bind(i64::from(limit))
                .fetch_all(&state.db)
                .await?;
            rows.reverse();
            rows
        }
    };
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let mut images = images::of_messages(&state.db, &ids).await?;
    let with_images = |row: MessageRow| {
        let images = images.remove(&row.id).unwrap_or_default();
        Message { images, ..Message::from(row) }
    };
    Ok(Json(rows.into_iter().map(with_images).collect()))
}

/// Exige que `user` possa escrever em `channel` agora.
pub(super) async fn writable_place(
    state: &AppState,
    channel: ChannelId,
    user: UserId,
) -> AppResult<MessagePlace> {
    let place = text_channel(state, channel, user).await?;
    match &place {
        MessagePlace::Guild(access) => {
            access.guild.require_not_timed_out()?;
            if !channel_rights(&state.db, access).await?.can_send {
                return Err(AppError::Forbidden("Você não pode escrever neste canal"));
            }
        }
        MessagePlace::Dm { other } => require_friends(state, user, *other).await?,
    }
    Ok(place)
}

async fn require_friends(state: &AppState, user: UserId, other: UserId) -> AppResult<()> {
    if are_friends(&state.db, user, other).await? {
        Ok(())
    } else {
        Err(AppError::Forbidden("Vocês não são mais amigos"))
    }
}

/// `POST /channels/{id}/messages`: grava a mensagem e depois a envia, como `MESSAGE_CREATE`,
/// a quem está inscrito no servidor pelo WebSocket (numa conversa privada, aos dois). Gravar antes garante que um client que
/// reconecta acha no histórico tudo o que já foi difundido.
pub async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(channel): Path<ChannelId>,
    Json(req): Json<CreateMessageRequest>,
) -> AppResult<(StatusCode, Json<Message>)> {
    state.limits.message.check(user)?;
    let place = writable_place(&state, channel, user).await?;
    let content = message_content(&req.content, req.images.len()).map_err(AppError::Validation)?;

    let mut tx = state.db.begin().await?;
    let mut message = insert(&mut tx, channel, user, content, "text").await?;
    if !req.images.is_empty() {
        message.images = images::attach(&mut tx, message.id, channel, user, &req.images).await?;
    }
    tx.commit().await?;
    let event = ServerEvent::MessageCreate(message.clone());
    publish(&state, &place, user, &event);
    Ok((StatusCode::CREATED, Json(message)))
}

/// Manda o evento a quem vê a conversa de `place`, inclusive `user`.
fn publish(state: &AppState, place: &MessagePlace, user: UserId, event: &ServerEvent) {
    match place {
        MessagePlace::Guild(access) => state.hub.publish(access.guild.guild_id, event, None),
        MessagePlace::Dm { other } => state.hub.send_to(&[user, *other], event),
    }
}

/// Exige que `message` seja uma mensagem de texto de `user` em `channel`, num lugar em que ele
/// pode mexer nas próprias mensagens.
async fn own_message(
    state: &AppState,
    channel: ChannelId,
    message: MessageId,
    user: UserId,
) -> AppResult<MessagePlace> {
    let place = text_channel(state, channel, user).await?;
    let (author, kind): (Option<Uuid>, String) =
        sqlx::query_as("SELECT author_id, kind FROM messages WHERE id = $1 AND channel_id = $2")
            .bind(message.0)
            .bind(channel.0)
            .fetch_optional(&state.db)
            .await?
            .ok_or(AppError::NotFound)?;
    // O autor do registro de uma chamada é quem ligou, mas o registro é dos dois.
    if author != Some(user.0) || kind != "text" {
        return Err(AppError::Forbidden("você só pode mudar as suas próprias mensagens"));
    }
    if let MessagePlace::Guild(access) = &place
        && !channel_rights(&state.db, access).await?.can_modify
    {
        return Err(AppError::Forbidden("você não pode mudar mensagens neste canal"));
    }
    Ok(place)
}

/// `PATCH /channels/{id}/messages/{message}`: troca o texto da própria mensagem e avisa com
/// `MESSAGE_UPDATE`. A data, a ordem, as imagens e o prazo dela não mudam.
pub async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((channel, id)): Path<(ChannelId, MessageId)>,
    Json(req): Json<UpdateMessageRequest>,
) -> AppResult<Json<Message>> {
    state.limits.message.check(user)?;
    let place = own_message(&state, channel, id, user).await?;
    // Um texto novo chega aos outros como uma mensagem: quem não pode falar com eles não edita.
    match &place {
        MessagePlace::Guild(access) => access.guild.require_not_timed_out()?,
        MessagePlace::Dm { other } => require_friends(&state, user, *other).await?,
    }
    let images = images::of_messages(&state.db, &[id.0]).await?.remove(&id.0).unwrap_or_default();
    let content = message_content(&req.content, images.len()).map_err(AppError::Validation)?;

    let row: Option<MessageRow> = sqlx::query_as(&format!(
        "WITH m AS (
            UPDATE messages SET content = $2, edited_at = clock_timestamp()
            WHERE id = $1 RETURNING *
        ) {SELECT_WRITTEN}"
    ))
    .bind(id.0)
    .bind(content)
    .fetch_optional(&state.db)
    .await?;
    let message = Message { images, ..Message::from(row.ok_or(AppError::NotFound)?) };
    publish(&state, &place, user, &ServerEvent::MessageUpdate(message.clone()));
    Ok(Json(message))
}

/// `DELETE /channels/{id}/messages/{message}`: apaga a própria mensagem de vez, com as imagens, e
/// avisa com `MESSAGE_DELETE`. Vale também de timeout e depois do fim da amizade: só tira o que é seu.
pub async fn delete(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((channel, id)): Path<(ChannelId, MessageId)>,
) -> AppResult<StatusCode> {
    let place = own_message(&state, channel, id, user).await?;
    let deleted =
        sqlx::query("DELETE FROM messages WHERE id = $1").bind(id.0).execute(&state.db).await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    publish(
        &state,
        &place,
        user,
        &ServerEvent::MessageDelete { channel_id: channel, message_id: id },
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn insert(
    db: &mut PgConnection,
    channel: ChannelId,
    author: UserId,
    content: &str,
    kind: &str,
) -> AppResult<Message> {
    let row: MessageRow = sqlx::query_as(&format!(
        "WITH m AS (
            INSERT INTO messages (id, channel_id, author_id, content, kind)
            VALUES ($1, $2, $3, $4, $5) RETURNING *
        ) {SELECT_WRITTEN}"
    ))
    .bind(Uuid::now_v7())
    .bind(channel.0)
    .bind(author.0)
    .bind(content)
    .bind(kind)
    .fetch_one(db)
    .await?;
    Ok(Message::from(row))
}

/// Grava na conversa privada o fim da chamada de `caller` (perdida ou finalizada) e o manda aos
/// dois, como uma mensagem comum. O `content` é a frase para quem não conhece o tipo.
pub async fn record_call(
    state: &AppState,
    channel: ChannelId,
    caller: UserId,
    callee: UserId,
    answered: bool,
) -> AppResult<()> {
    let name = sqlx::query_scalar::<_, String>("SELECT display_name FROM users WHERE id = $1")
        .bind(caller.0)
        .fetch_one(&state.db)
        .await?;
    let (content, kind) = if answered {
        (format!("Chamada de {name} finalizada"), "call_ended")
    } else {
        (format!("Chamada perdida de {name}"), "call_missed")
    };
    let mut db = state.db.acquire().await?;
    let message = insert(&mut db, channel, caller, &content, kind).await?;
    state.hub.send_to(&[caller, callee], &ServerEvent::MessageCreate(message));
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn id(n: u128) -> MessageId {
        MessageId(Uuid::from_u128(n))
    }

    #[test]
    fn page_defaults_to_the_latest_50() {
        assert_eq!(page(&MessagesQuery::default()).unwrap(), (50, Cursor::Latest));
    }

    #[test]
    fn page_accepts_one_cursor_and_limits_from_1_to_100() {
        let q = MessagesQuery { before: Some(id(1)), after: None, limit: Some(1) };
        assert_eq!(page(&q).unwrap(), (1, Cursor::Before(id(1))));
        let q = MessagesQuery { before: None, after: Some(id(2)), limit: Some(100) };
        assert_eq!(page(&q).unwrap(), (100, Cursor::After(id(2))));
    }

    #[test]
    fn page_rejects_bad_limits_and_two_cursors() {
        for limit in [0, 101, u32::MAX] {
            let q = MessagesQuery { limit: Some(limit), ..Default::default() };
            assert!(matches!(page(&q), Err(AppError::Validation(_))), "limit {limit}");
        }
        let q = MessagesQuery { before: Some(id(1)), after: Some(id(2)), limit: None };
        assert!(matches!(page(&q), Err(AppError::Validation(_))));
    }

    fn row(author: (Option<u128>, Option<&str>, Option<&str>)) -> MessageRow {
        MessageRow {
            id: Uuid::from_u128(5),
            channel_id: Uuid::from_u128(6),
            content: "oi".into(),
            created_at: Utc.timestamp_opt(1_800_000_000, 0).unwrap(),
            edited_at: None,
            kind: "text".into(),
            author_id: author.0.map(Uuid::from_u128),
            username: author.1.map(Into::into),
            display_name: author.2.map(Into::into),
            avatar_id: None,
        }
    }

    #[test]
    fn row_with_author_becomes_a_message() {
        let m = Message::from(row((Some(9), Some("ana"), Some("Ana"))));
        assert_eq!(m.id, id(5));
        assert_eq!(m.channel_id, ChannelId(Uuid::from_u128(6)));
        assert_eq!(m.content, "oi");
        let author = m.author.unwrap();
        assert_eq!(
            (author.id, author.username.as_str(), author.display_name.as_str()),
            (UserId(Uuid::from_u128(9)), "ana", "Ana")
        );
    }

    #[test]
    fn deleted_author_becomes_none() {
        assert!(Message::from(row((None, None, None))).author.is_none());
        // Linha incompleta (não deveria acontecer) também vira "conta apagada".
        assert!(Message::from(row((Some(9), None, Some("Ana")))).author.is_none());
    }
}
