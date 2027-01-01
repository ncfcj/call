//! A conta de quem está logado: o e-mail, a senha e as sessões abertas. Os nomes ficam em
//! [`super::names`].

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use proto::{
    Account, ChangeEmailRequest, ChangePasswordRequest, CodeSent, Session, UserId,
    VerifyCodeRequest,
    auth::{mask_email, validate_email, validate_password},
};
use sqlx::PgPool;
use uuid::Uuid;

use super::auth::{email_taken, password_changed, set_password};
use crate::{
    auth::{
        AuthUser,
        code::{self, Purpose, Target},
        jwt::Access,
        password,
        refresh::{self, Ending},
    },
    error::{AppError, AppResult},
    mail::{self, Mail},
    state::AppState,
};

#[derive(sqlx::FromRow)]
pub(super) struct Secrets {
    pub login: String,
    pub email: Option<String>,
    pub password_hash: String,
}

pub(super) async fn secrets(db: &PgPool, user: UserId) -> AppResult<Secrets> {
    sqlx::query_as("SELECT login, email, password_hash FROM users WHERE id = $1")
        .bind(user.0)
        .fetch_optional(db)
        .await?
        .ok_or(AppError::Unauthorized)
}

/// Pede a senha de novo antes de algo grave, com o mesmo limite por conta da entrada. Não é um
/// `401`: ele faria o app achar que a sessão acabou.
pub(super) async fn confirm(
    state: &AppState,
    user: UserId,
    password: String,
    hash: String,
) -> AppResult<()> {
    let key = user.to_string();
    state.limits.login_account.check(key.clone())?;
    if !password::verify(password, Some(hash)).await? {
        return Err(AppError::Validation("a senha atual não confere"));
    }
    state.limits.login_account.clear(&key);
    Ok(())
}

/// `GET /users/@me/account`
pub async fn get(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> AppResult<Json<Account>> {
    let Secrets { login, email, .. } = secrets(&state.db, user).await?;
    Ok(Json(Account { login, email }))
}

/// `PUT /users/@me/email`: manda o código para o endereço novo, que só passa a valer no
/// [`verify_email`]. Trocar pede a senha; adicionar o primeiro, não.
pub async fn change_email(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<ChangeEmailRequest>,
) -> AppResult<(StatusCode, Json<CodeSent>)> {
    let mailer = state.mailer()?;
    let email = req.email.trim();
    validate_email(email).map_err(AppError::Validation)?;
    let Secrets { email: current, password_hash, .. } = secrets(&state.db, user).await?;
    let mut mine = false;
    if let Some(current) = current {
        confirm(&state, user, req.password, password_hash).await?;
        if current == email {
            return Err(AppError::Validation("esse já é o e-mail da sua conta"));
        }
        // Só mudaram maiúsculas e minúsculas.
        mine = current.eq_ignore_ascii_case(email);
    }
    let taken = !mine && email_taken(&state.db, email).await?;
    let request = code::Request {
        purpose: Purpose::Email,
        user: Some(user),
        target: if taken { Target::Taken(email) } else { Target::Code(email) },
        limit_key: &user.to_string(),
        signup: None,
    };
    let challenge = code::start(&state, mailer, request).await?;
    let sent = CodeSent { challenge, email_hint: Some(mask_email(email)) };
    Ok((StatusCode::ACCEPTED, Json(sent)))
}

/// `POST /users/@me/email/verify`
pub async fn verify_email(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<VerifyCodeRequest>,
) -> AppResult<Json<Account>> {
    let checked = code::check(&state, &[Purpose::Email], req.challenge, &req.code).await?;
    if checked.user != Some(user) {
        return Err(AppError::InvalidCode);
    }
    let Secrets { login, email: old, .. } = secrets(&state.db, user).await?;
    let mut tx = state.db.begin().await?;
    code::consume(&mut tx, checked.id).await?;
    let updated = sqlx::query("UPDATE users SET email = $2 WHERE id = $1")
        .bind(user.0)
        .bind(&checked.email)
        .execute(&mut *tx)
        .await;
    if let Err(sqlx::Error::Database(err)) = &updated
        && err.constraint() == Some("users_email_key")
    {
        // Outra conta confirmou o mesmo e-mail antes.
        return Err(AppError::InvalidCode);
    }
    updated?;
    // O que foi pedido pelo endereço antigo não vale mais: ele pode ter sido trocado por isso.
    code::forget_all(&mut tx, user).await?;
    tx.commit().await?;
    state.limits.code_account.clear(&user.to_string());
    if let (Some(mailer), Some(old)) = (&state.mailer, old) {
        mail::deliver(mailer.clone(), old, Mail::EmailChanged);
    }
    Ok(Json(Account { login, email: Some(checked.email) }))
}

/// `PUT /users/@me/password`: as outras sessões acabam, e a de quem trocou continua.
pub async fn change_password(
    State(state): State<AppState>,
    access: Access,
    Json(req): Json<ChangePasswordRequest>,
) -> AppResult<StatusCode> {
    validate_password(&req.new_password).map_err(AppError::Validation)?;
    let Secrets { email, password_hash, .. } = secrets(&state.db, access.user).await?;
    confirm(&state, access.user, req.password, password_hash).await?;
    let hash = password::hash(req.new_password).await?;
    let mut tx = state.db.begin().await?;
    let ended = set_password(&mut tx, access.user, hash, others(access)).await?;
    tx.commit().await?;
    password_changed(&state, access.user, &ended, email);
    Ok(StatusCode::NO_CONTENT)
}

fn others(access: Access) -> Ending {
    access.session.map_or(Ending::All, Ending::Others)
}

/// `GET /users/@me/sessions`
pub async fn sessions(
    State(state): State<AppState>,
    access: Access,
) -> AppResult<Json<Vec<Session>>> {
    Ok(Json(refresh::sessions(&state.db, access.user, access.session).await?))
}

/// `DELETE /users/@me/sessions`: todas, menos a de quem pede.
pub async fn end_other_sessions(
    State(state): State<AppState>,
    access: Access,
) -> AppResult<StatusCode> {
    end(&state, access.user, others(access)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /users/@me/sessions/{id}`
pub async fn end_session(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(session): Path<Uuid>,
) -> AppResult<StatusCode> {
    if end(&state, user, Ending::One(session)).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

/// Encerra e fecha as conexões. `false` se nada havia para encerrar.
async fn end(state: &AppState, user: UserId, which: Ending) -> AppResult<bool> {
    let mut tx = state.db.begin().await?;
    let ended = refresh::end(&mut tx, user, which).await?;
    tx.commit().await?;
    for session in &ended {
        state.hub.close_session(*session);
    }
    Ok(!ended.is_empty())
}
