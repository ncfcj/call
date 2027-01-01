//! O perfil de cada pessoa (`proto::profile`), para quem é dono e para quem o vê.

use std::time::Duration;

use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{Path, State},
    response::Response,
};
use chrono::{DateTime, Utc};
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};
use proto::{
    AvatarId, PresenceStatus, Profile, ProfileDetails, ServerEvent, SetStatusRequest, Status, User,
    UserId,
    profile::{AVATAR_SIDE, BANNER_HEIGHT, BANNER_WIDTH},
};
use uuid::Uuid;

use super::{
    friends,
    sounds::file_response,
    users::{UserRow, find_me},
};
use crate::{
    access::{require_visible, who_sees},
    auth::AuthUser,
    error::{AppError, AppResult},
    state::AppState,
};

/// Acima disto o arquivo cresce e ninguém vê a diferença nesses tamanhos.
const JPEG_QUALITY: u8 = 88;

/// Quem envia mais devagar que isto (192 KB na foto, 576 KB no banner) solta a vaga.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(30);

/// `PUT /users/@me/avatar`: o corpo são os pixels (ver `proto::profile`). Troca a foto anterior,
/// com um id novo.
pub async fn set_avatar(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    body: Body,
) -> AppResult<Json<User>> {
    state.limits.avatar.check(me)?;
    let wrong = AppError::Validation("a foto precisa ter 256 por 256 pixels");
    let jpeg = receive(&state, body, (AVATAR_SIDE, AVATAR_SIDE), wrong).await?;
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

/// `PUT /users/@me/banner`: como a foto, no tamanho do banner.
pub async fn set_banner(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    body: Body,
) -> AppResult<Json<Profile>> {
    state.limits.avatar.check(me)?;
    let wrong = AppError::Validation("o banner precisa ter 768 por 256 pixels");
    let jpeg = receive(&state, body, (BANNER_WIDTH, BANNER_HEIGHT), wrong).await?;
    sqlx::query("UPDATE users SET banner_id = $2, banner = $3 WHERE id = $1")
        .bind(me.0)
        .bind(Uuid::now_v7())
        .bind(jpeg)
        .execute(&state.db)
        .await?;
    Ok(Json(load(&state, me, me).await?))
}

/// `DELETE /users/@me/banner`: volta à faixa com a cor da pessoa.
pub async fn remove_banner(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
) -> AppResult<Json<Profile>> {
    state.limits.avatar.check(me)?;
    sqlx::query("UPDATE users SET banner_id = NULL, banner = NULL WHERE id = $1")
        .bind(me.0)
        .execute(&state.db)
        .await?;
    Ok(Json(load(&state, me, me).await?))
}

/// Lê os pixels de uma imagem de `size` e devolve o JPEG dela. `wrong` é a recusa de outro tamanho.
async fn receive(
    state: &AppState,
    body: Body,
    size: (u32, u32),
    wrong: AppError,
) -> AppResult<Vec<u8>> {
    let bytes = (size.0 * size.1 * 3) as usize;
    // A vaga vem antes de ler o corpo: a memória dos envios juntos tem um teto.
    let _slot = state.picture_uploads.acquire().await.map_err(anyhow::Error::from)?;
    let read = tokio::time::timeout(UPLOAD_TIMEOUT, to_bytes(body, bytes))
        .await
        .map_err(|_| AppError::Validation("o envio demorou demais; tente de novo"))?;
    let Some(pixels) = read.ok().filter(|pixels| pixels.len() == bytes) else {
        return Err(wrong);
    };
    let jpeg = tokio::task::spawn_blocking(move || encode(&pixels, size))
        .await
        .map_err(|err| AppError::Internal(err.into()))?;
    jpeg.map_err(|err| AppError::Internal(err.into()))
}

/// O JPEG dos pixels de `rgb`, que já tem o tamanho certo.
fn encode(rgb: &[u8], (width, height): (u32, u32)) -> image::ImageResult<Vec<u8>> {
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode(
        rgb,
        width,
        height,
        ExtendedColorType::Rgb8,
    )?;
    Ok(jpeg)
}

/// `PUT /users/@me/status`
pub async fn set_status(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Json(req): Json<SetStatusRequest>,
) -> AppResult<Json<User>> {
    state.limits.status.check(me)?;
    sqlx::query("UPDATE users SET status = $2 WHERE id = $1")
        .bind(me.0)
        .bind(req.status.as_str())
        .execute(&state.db)
        .await?;
    if req.status == Status::Invisible {
        // Os outros só veem a pessoa sair, como em qualquer saída: o status mudando junto a
        // entregaria.
        if state.hub.set_hidden(me, true) {
            friends::announce(&state, me, PresenceStatus::Offline).await;
        }
        let own = find_me(&state.db, me).await?.ok_or(AppError::Unauthorized)?;
        state.hub.send_to(&[me], &ServerEvent::UserUpdate(own.clone()));
        return Ok(Json(own));
    }
    let own = announce(&state, me).await?;
    // Depois do status novo, para ninguém ver o antigo na volta.
    if state.hub.set_hidden(me, false) {
        friends::announce(&state, me, PresenceStatus::Online).await;
    }
    Ok(own)
}

/// Manda os nomes, a foto e o status novos a quem vê a pessoa. Aos aparelhos dela vai o status
/// que ela escolheu, que os outros podem não saber.
pub(super) async fn announce(state: &AppState, me: UserId) -> AppResult<Json<User>> {
    let own = find_me(&state.db, me).await?.ok_or(AppError::Unauthorized)?;
    let mut audience = who_sees(&state.db, me).await?;
    audience.retain(|user| *user != me);
    let seen = User { status: own.status.for_others(), ..own.clone() };
    state.hub.send_to(&audience, &ServerEvent::UserUpdate(seen));
    state.hub.send_to(&[me], &ServerEvent::UserUpdate(own.clone()));
    Ok(Json(own))
}

/// `GET /avatars/{id}`: a foto, só para quem vê a pessoa. O id muda a cada troca, então a resposta
/// não muda nunca.
pub async fn avatar(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    picture(&state, me, id, "SELECT id, avatar FROM users WHERE avatar_id = $1").await
}

/// `GET /banners/{id}`: como a foto.
pub async fn banner(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    picture(&state, me, id, "SELECT id, banner FROM users WHERE banner_id = $1").await
}

/// `query` traz, pelo id da imagem, de quem ela é e o JPEG.
async fn picture(
    state: &AppState,
    me: UserId,
    id: Uuid,
    query: &'static str,
) -> AppResult<Response> {
    state.limits.avatar_download.check(me)?;
    let row: Option<(Uuid, Vec<u8>)> =
        sqlx::query_as(query).bind(id).fetch_optional(&state.db).await?;
    let (owner, jpeg) = row.ok_or(AppError::NotFound)?;
    require_visible(&state.db, UserId(owner), me).await?;
    Ok(file_response("image/jpeg", jpeg))
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    #[sqlx(flatten)]
    user: UserRow,
    about: String,
    games: Vec<String>,
    steam: String,
    banner_id: Option<Uuid>,
    created_at: DateTime<Utc>,
}

/// O perfil de `of`, para `viewer`. Quem chama confere se ele pode ver.
async fn load(state: &AppState, of: UserId, viewer: UserId) -> AppResult<Profile> {
    let row: Option<ProfileRow> = sqlx::query_as(
        "SELECT id, username, display_name, avatar_id, status, about, games, steam, banner_id,
             created_at
         FROM users WHERE id = $1",
    )
    .bind(of.0)
    .fetch_optional(&state.db)
    .await?;
    let row = row.ok_or(AppError::NotFound)?;
    Ok(Profile {
        user: if of == viewer { row.user.own() } else { row.user.into() },
        details: ProfileDetails { about: row.about, games: row.games, steam: row.steam },
        banner: row.banner_id.map(AvatarId),
        since: row.created_at,
    })
}

/// `GET /users/{id}/profile`: o perfil de alguém que você vê, ou o seu.
pub async fn get(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(id): Path<UserId>,
) -> AppResult<Json<Profile>> {
    require_visible(&state.db, id, me).await?;
    Ok(Json(load(&state, id, me).await?))
}

/// `PATCH /users/@me/profile`
pub async fn update(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Json(req): Json<ProfileDetails>,
) -> AppResult<Json<Profile>> {
    state.limits.profile.check(me)?;
    let details = req.clean().map_err(AppError::Validation)?;
    sqlx::query("UPDATE users SET about = $2, games = $3, steam = $4 WHERE id = $1")
        .bind(me.0)
        .bind(&details.about)
        .bind(&details.games)
        .bind(&details.steam)
        .execute(&state.db)
        .await?;
    Ok(Json(load(&state, me, me).await?))
}
