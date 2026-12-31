//! O perfil de cada pessoa (`proto::profile`): a foto e o "sobre", de quem é dono e de quem o vê.

use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    response::Response,
};
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};
use proto::{
    Profile, ServerEvent, UpdateProfileRequest, User, UserId,
    profile::{AVATAR_BYTES, AVATAR_SIDE, clean_about},
};
use uuid::Uuid;

use super::{
    sounds::file_response,
    users::{UserRow, find_user},
};
use crate::{
    access::{require_visible, who_sees},
    auth::AuthUser,
    error::{AppError, AppResult},
    state::AppState,
};

/// Acima disto o arquivo cresce e ninguém vê a diferença em 256 px.
const JPEG_QUALITY: u8 = 88;

/// `PUT /users/@me/avatar`: o corpo são os pixels (ver `proto::profile`). Troca a foto anterior,
/// com um id novo.
pub async fn set_avatar(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    body: Bytes,
) -> AppResult<Json<User>> {
    state.limits.avatar.check(me)?;
    if body.len() != AVATAR_BYTES {
        return Err(AppError::Validation("a foto precisa ter 256 por 256 pixels"));
    }
    let jpeg = tokio::task::spawn_blocking(move || encode(&body))
        .await
        .map_err(|err| AppError::Internal(err.into()))?
        .map_err(|err| AppError::Internal(err.into()))?;
    sqlx::query("UPDATE users SET avatar_id = $2, avatar = $3 WHERE id = $1")
        .bind(me.0)
        .bind(Uuid::now_v7())
        .bind(jpeg)
        .execute(&state.db)
        .await?;
    announce(&state, me).await
}

/// `DELETE /users/@me/avatar`: volta às iniciais.
pub async fn remove_avatar(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
) -> AppResult<Json<User>> {
    state.limits.avatar.check(me)?;
    sqlx::query("UPDATE users SET avatar_id = NULL, avatar = NULL WHERE id = $1")
        .bind(me.0)
        .execute(&state.db)
        .await?;
    announce(&state, me).await
}

/// O JPEG dos pixels de `rgb`, que já tem o tamanho certo.
fn encode(rgb: &[u8]) -> image::ImageResult<Vec<u8>> {
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode(
        rgb,
        AVATAR_SIDE,
        AVATAR_SIDE,
        ExtendedColorType::Rgb8,
    )?;
    Ok(jpeg)
}

/// Manda a foto nova a quem vê a pessoa, em todos os aparelhos dela também.
async fn announce(state: &AppState, me: UserId) -> AppResult<Json<User>> {
    let user = find_user(&state.db, me).await?.ok_or(AppError::Unauthorized)?;
    let audience = who_sees(&state.db, me).await?;
    state.hub.send_to(&audience, &ServerEvent::UserUpdate(user.clone()));
    Ok(Json(user))
}

/// `GET /avatars/{id}`: a foto, só para quem vê a pessoa. O id muda a cada troca, então a resposta
/// não muda nunca.
pub async fn avatar(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    state.limits.avatar_download.check(me)?;
    let row: Option<(Uuid, Vec<u8>)> =
        sqlx::query_as("SELECT id, avatar FROM users WHERE avatar_id = $1")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
    let (owner, jpeg) = row.ok_or(AppError::NotFound)?;
    require_visible(&state.db, UserId(owner), me).await?;
    Ok(file_response("image/jpeg", jpeg))
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    #[sqlx(flatten)]
    user: UserRow,
    about: String,
}

/// `GET /users/{id}/profile`: o perfil de alguém que você vê, ou o seu.
pub async fn get(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(id): Path<UserId>,
) -> AppResult<Json<Profile>> {
    require_visible(&state.db, id, me).await?;
    let row: Option<ProfileRow> = sqlx::query_as(
        "SELECT id, username, display_name, avatar_id, about FROM users WHERE id = $1",
    )
    .bind(id.0)
    .fetch_optional(&state.db)
    .await?;
    let row = row.ok_or(AppError::NotFound)?;
    Ok(Json(Profile { user: row.user.into(), about: row.about }))
}

/// `PATCH /users/@me/profile`
pub async fn update(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Json(req): Json<UpdateProfileRequest>,
) -> AppResult<Json<Profile>> {
    state.limits.profile.check(me)?;
    let about = clean_about(&req.about).map_err(AppError::Validation)?;
    sqlx::query("UPDATE users SET about = $2 WHERE id = $1")
        .bind(me.0)
        .bind(&about)
        .execute(&state.db)
        .await?;
    let user = find_user(&state.db, me).await?.ok_or(AppError::Unauthorized)?;
    Ok(Json(Profile { user, about }))
}
