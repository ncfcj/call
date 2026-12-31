//! As imagens das mensagens (`proto::image`): o envio, que vem antes da mensagem, e as duas versões
//! que os outros baixam.

use std::{collections::HashMap, time::Duration};

use axum::{
    Json,
    body::{Body, Bytes, to_bytes},
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use futures_util::stream;
use proto::{ChannelId, ImageId, MessageId, MessageImage, UserId, image::MAX_BYTES};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{messages::writable_place, sounds::file_response};
use crate::{
    access::message_place,
    auth::AuthUser,
    error::{AppError, AppResult},
    picture::{self, Picture},
    state::AppState,
};

/// Quem envia mais devagar que isto (5 MB) solta a vaga.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(120);
/// Cada pessoa ocupa no máximo esta parte do espaço de todos.
const PERSON_SHARE: u64 = 5;
/// O pedaço da imagem inteira que fica na memória enquanto ela desce.
const CHUNK: i32 = 256 * 1024;

/// `POST /channels/{id}/images`: o corpo é um JPEG (ver `proto::image`). A imagem fica à espera da
/// mensagem que a leva; até lá, só quem a enviou a vê.
pub async fn upload(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(channel): Path<ChannelId>,
    body: Body,
) -> AppResult<(StatusCode, Json<MessageImage>)> {
    writable_place(&state, channel, me).await?;
    state.limits.image.check(me)?;
    require_room(&state, me).await?;

    // A vaga vem antes de ler o corpo: a memória dos envios juntos tem um teto.
    let _slot = state.image_uploads.acquire().await.map_err(anyhow::Error::from)?;
    let sent = tokio::time::timeout(UPLOAD_TIMEOUT, to_bytes(body, MAX_BYTES))
        .await
        .map_err(|_| AppError::Validation("o envio demorou demais; tente de novo"))?
        .map_err(|_| AppError::Validation("a imagem não chegou inteira, ou passa de 5 MB"))?;
    let picture = remake(&state, sent).await?;

    let size = |n: usize| i32::try_from(n).map_err(anyhow::Error::from);
    let side = |n: u32| i32::try_from(n).map_err(anyhow::Error::from);
    let id = Uuid::now_v7();
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO message_images (id, channel_id, uploader_id, width, height, bytes, stored)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(channel.0)
    .bind(me.0)
    .bind(side(picture.width)?)
    .bind(side(picture.height)?)
    .bind(size(picture.jpeg.len())?)
    .bind(size(picture.jpeg.len() + picture.thumb.len())?)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO message_image_files (image_id, jpeg, thumb) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(&picture.jpeg)
        .bind(&picture.thumb)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let image = MessageImage { id: ImageId(id), width: picture.width, height: picture.height };
    Ok((StatusCode::CREATED, Json(image)))
}

/// Refaz a imagem fora das threads do servidor, uma de cada vez: cada uma ocupa dezenas de MB. A vez
/// vai junto com o trabalho, que não para se quem enviou desistir.
async fn remake(state: &AppState, sent: Bytes) -> AppResult<Picture> {
    let turn = state.image_turn.clone().acquire_owned().await.map_err(anyhow::Error::from)?;
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        picture::remake(&sent)
    })
    .await
    .map_err(|err| AppError::Internal(err.into()))?
    .map_err(AppError::Validation)
}

/// Ainda há espaço para uma imagem desta pessoa? Sem trava: envios simultâneos passam do teto em
/// poucas imagens, no máximo.
async fn require_room(state: &AppState, me: UserId) -> AppResult<()> {
    let (all, mine): (i64, i64) = sqlx::query_as(
        "SELECT coalesce(sum(stored), 0), coalesce(sum(stored) FILTER (WHERE uploader_id = $1), 0)
         FROM message_images",
    )
    .bind(me.0)
    .fetch_one(&state.db)
    .await?;
    let cap = u64::from(state.caps.images_mb) * 1_000_000;
    let used = |stored: i64| u64::try_from(stored).unwrap_or(0) + MAX_BYTES as u64;
    if used(all) > cap {
        return Err(AppError::Conflict("o espaço para imagens do Call acabou"));
    }
    if used(mine) > cap / PERSON_SHARE {
        return Err(AppError::Conflict(
            "você já ocupou o seu espaço para imagens; ele volta conforme as antigas vencem",
        ));
    }
    Ok(())
}

/// Põe em `message` as imagens que `me` enviou para este canal, na ordem de `ids`. Uma que não seja
/// dele, seja de outro canal ou já esteja numa mensagem recusa todas.
pub(super) async fn attach(
    tx: &mut PgConnection,
    message: MessageId,
    channel: ChannelId,
    me: UserId,
    ids: &[ImageId],
) -> AppResult<Vec<MessageImage>> {
    let ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    let rows: Vec<ImageRow> = sqlx::query_as(
        "UPDATE message_images i SET message_id = $1, position = wanted.position
         FROM unnest($2::uuid[]) WITH ORDINALITY AS wanted (id, position)
         WHERE i.id = wanted.id AND i.uploader_id = $3 AND i.channel_id = $4
             AND i.message_id IS NULL
         RETURNING i.id, i.message_id, i.width, i.height",
    )
    .bind(message.0)
    .bind(&ids)
    .bind(me.0)
    .bind(channel.0)
    .fetch_all(tx)
    .await?;
    let images: Vec<MessageImage> = ids
        .iter()
        .filter_map(|id| rows.iter().find(|row| row.id == *id))
        .map(ImageRow::image)
        .collect();
    if rows.len() != ids.len() {
        return Err(AppError::Validation("essa imagem não está mais aqui; envie de novo"));
    }
    Ok(images)
}

#[derive(sqlx::FromRow)]
struct ImageRow {
    id: Uuid,
    message_id: Uuid,
    width: i32,
    height: i32,
}

impl ImageRow {
    fn image(&self) -> MessageImage {
        let side = |v: i32| u32::try_from(v).unwrap_or(0);
        MessageImage { id: ImageId(self.id), width: side(self.width), height: side(self.height) }
    }
}

/// As imagens de cada uma destas mensagens, na ordem.
pub(super) async fn of_messages(
    db: &PgPool,
    messages: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Vec<MessageImage>>> {
    let rows: Vec<ImageRow> = sqlx::query_as(
        "SELECT id, message_id, width, height FROM message_images
         WHERE message_id = ANY($1) ORDER BY message_id, position",
    )
    .bind(messages)
    .fetch_all(db)
    .await?;
    let mut images: HashMap<Uuid, Vec<MessageImage>> = HashMap::new();
    for row in rows {
        images.entry(row.message_id).or_default().push(row.image());
    }
    Ok(images)
}

/// Exige que `me` veja a imagem: quem está no canal da mensagem ou, antes dela, quem a enviou.
/// Devolve o tamanho do arquivo.
async fn require_visible(state: &AppState, image: ImageId, me: UserId) -> AppResult<i32> {
    let row: Option<(Uuid, Option<Uuid>, Option<Uuid>, i32)> = sqlx::query_as(
        "SELECT channel_id, uploader_id, message_id, bytes FROM message_images WHERE id = $1",
    )
    .bind(image.0)
    .fetch_optional(&state.db)
    .await?;
    let (channel, uploader, message, bytes) = row.ok_or(AppError::NotFound)?;
    if message.is_none() && uploader != Some(me.0) {
        return Err(AppError::NotFound);
    }
    message_place(&state.db, ChannelId(channel), me).await?;
    Ok(bytes)
}

/// `GET /images/{id}/thumb`: a miniatura, para a conversa.
pub async fn thumb(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(id): Path<ImageId>,
) -> AppResult<Response> {
    state.limits.image_thumb.check(me)?;
    require_visible(&state, id, me).await?;
    let thumb: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT thumb FROM message_image_files WHERE image_id = $1")
            .bind(id.0)
            .fetch_optional(&state.db)
            .await?;
    Ok(file_response("image/jpeg", thumb.ok_or(AppError::NotFound)?))
}

/// `GET /images/{id}`: a imagem inteira. Ela sai do banco em pedaços, no ritmo de quem baixa: muita
/// gente baixando devagar não enche a memória.
pub async fn get(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(id): Path<ImageId>,
) -> AppResult<Response> {
    state.limits.image_download.check(me)?;
    let bytes = require_visible(&state, id, me).await?;
    // O primeiro pedaço já aqui: sem o arquivo, a resposta ainda pode ser um 404.
    let first = chunk(&state.db, id, 0).await?.ok_or(AppError::NotFound)?;
    let db = state.db.clone();
    let chunks = stream::try_unfold((Some(first), 0), move |(ready, from)| {
        let db = db.clone();
        async move {
            if from >= bytes {
                return Ok(None);
            }
            let part = match ready {
                Some(part) => part,
                None => chunk(&db, id, from).await?.ok_or(sqlx::Error::RowNotFound)?,
            };
            Ok::<_, sqlx::Error>(Some((Bytes::from(part), (None, from + CHUNK))))
        }
    });
    let mut response = file_response("image/jpeg", Vec::new()).map(|_| Body::from_stream(chunks));
    response.headers_mut().insert(header::CONTENT_LENGTH, HeaderValue::from(bytes));
    Ok(response)
}

/// Até [`CHUNK`] bytes da imagem, a partir do byte `from`.
async fn chunk(db: &PgPool, image: ImageId, from: i32) -> sqlx::Result<Option<Vec<u8>>> {
    sqlx::query_scalar(
        "SELECT substring(jpeg FROM $2 FOR $3) FROM message_image_files WHERE image_id = $1",
    )
    .bind(image.0)
    .bind(from + 1)
    .bind(CHUNK)
    .fetch_optional(db)
    .await
}
