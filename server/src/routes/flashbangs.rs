//! A flashbang (`proto::flash`): só o administrador do Call (`ADMIN_LOGIN`) manda, e só quem a
//! recebeu baixa a imagem.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use proto::{FlashId, ServerEvent, UserId, flash::check_image};
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    state::AppState,
};

/// Quanto a imagem espera o app da pessoa baixar.
const KEEP_FOR: Duration = Duration::from_secs(60);

struct Pending {
    target: UserId,
    image: Bytes,
    expires: Instant,
}

/// As imagens esperando o download. Nada vai para o banco.
#[derive(Default)]
pub struct Flashbangs {
    inner: Mutex<HashMap<FlashId, Pending>>,
}

impl Flashbangs {
    fn put_at(&self, target: UserId, image: Bytes, now: Instant) -> FlashId {
        let id = FlashId(Uuid::now_v7());
        let mut inner = self.inner.lock().unwrap();
        inner.retain(|_, p| p.expires > now);
        inner.insert(id, Pending { target, image, expires: now + KEEP_FOR });
        id
    }

    /// A imagem, só para quem ela foi. Continua lá: a pessoa pode ter o app aberto em dois lugares.
    fn get_at(&self, id: FlashId, user: UserId, now: Instant) -> Option<Bytes> {
        let inner = self.inner.lock().unwrap();
        inner.get(&id).filter(|p| p.target == user && p.expires > now).map(|p| p.image.clone())
    }
}

/// `user` é o administrador do Call? Sem o `ADMIN_LOGIN`, ninguém é.
pub async fn is_admin(state: &AppState, user: UserId) -> AppResult<bool> {
    let Some(login) = &state.admin_login else { return Ok(false) };
    let admin =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND login = $2)")
            .bind(user.0)
            .bind(login)
            .fetch_one(&state.db)
            .await?;
    Ok(admin)
}

/// `POST /flashbangs/{user}`: o corpo é a imagem. A pessoa precisa estar com o app aberto.
pub async fn throw(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(target): Path<UserId>,
    image: Bytes,
) -> AppResult<(StatusCode, Json<FlashId>)> {
    if !is_admin(&state, user).await? {
        return Err(AppError::Forbidden("só o administrador do Call pode fazer isso"));
    }
    check_image(&image).map_err(AppError::Validation)?;
    if !state.hub.is_online(target) {
        return Err(AppError::Conflict("essa pessoa não está com o Call aberto"));
    }
    // Um clarão por vez: em sequência, viraria luz piscando, um risco para quem tem epilepsia.
    state.limits.flashbang.check(target)?;
    let id = state.flashbangs.put_at(target, image, Instant::now());
    state.hub.send_to(&[target], &ServerEvent::Flashbang { id });
    tracing::info!(%user, %target, "flashbang");
    Ok((StatusCode::CREATED, Json(id)))
}

/// `GET /flashbangs/{id}`: a imagem, só para quem ela foi.
pub async fn image(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<FlashId>,
) -> AppResult<Response> {
    let image = state.flashbangs.get_at(id, user, Instant::now()).ok_or(AppError::NotFound)?;
    let headers = [
        (header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream")),
        (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
        (header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment")),
        (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
    ];
    Ok((headers, image).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_is_only_for_the_target_and_expires() {
        let (ana, bia) = (UserId(Uuid::from_u128(1)), UserId(Uuid::from_u128(2)));
        let flashbangs = Flashbangs::default();
        let now = Instant::now();
        let id = flashbangs.put_at(ana, Bytes::from_static(b"img"), now);
        assert_eq!(flashbangs.get_at(id, ana, now).as_deref(), Some(&b"img"[..]));
        assert!(flashbangs.get_at(id, bia, now).is_none(), "outra pessoa");
        assert!(flashbangs.get_at(id, ana, now + KEEP_FOR).is_none(), "vencida");

        // A próxima limpa as vencidas.
        flashbangs.put_at(bia, Bytes::new(), now + KEEP_FOR);
        assert_eq!(flashbangs.inner.lock().unwrap().len(), 1);
        flashbangs.put_at(ana, Bytes::new(), now + KEEP_FOR);
        assert_eq!(flashbangs.inner.lock().unwrap().len(), 2, "a que ainda vale fica");
    }
}
