//! Trocar os nomes da conta: o exibido, o `@` e o login. As regras de cada um estão no `proto`.

use axum::{Json, extract::State};
use chrono::{DateTime, Utc};
use proto::{
    Account, ChangeDisplayNameRequest, ChangeLoginRequest, ChangeUsernameRequest, User,
    auth::{USERNAME_EVERY_DAYS, normalize_username, validate_login, validate_username},
    profile::clean_display_name,
};

use super::{
    account::{Secrets, confirm, secrets},
    auth::{name_taken, username_taken},
    profile::announce,
};
use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    mail::{self, Mail},
    state::AppState,
};

/// `PUT /users/@me/display-name`
pub async fn change_display_name(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Json(req): Json<ChangeDisplayNameRequest>,
) -> AppResult<Json<User>> {
    state.limits.names.check(me)?;
    let name = clean_display_name(&req.display_name).map_err(AppError::Validation)?;
    sqlx::query("UPDATE users SET display_name = $2 WHERE id = $1")
        .bind(me.0)
        .bind(name)
        .execute(&state.db)
        .await?;
    announce(&state, me).await
}

/// `PUT /users/@me/username`: uma vez a cada [`USERNAME_EVERY_DAYS`], o mesmo tempo em que o `@`
/// antigo fica guardado para ninguém se passar pela pessoa.
pub async fn change_username(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Json(req): Json<ChangeUsernameRequest>,
) -> AppResult<Json<User>> {
    state.limits.names.check(me)?;
    let username = normalize_username(&req.username);
    validate_username(&username).map_err(AppError::Validation)?;
    let Secrets { login, password_hash, .. } = secrets(&state.db, me).await?;
    confirm(&state, me, req.password, password_hash).await?;
    if username == login {
        return Err(AppError::Validation(
            "esse é o seu login, que só você vê; para usá-lo como @, troque o login antes",
        ));
    }

    let mut tx = state.db.begin().await?;
    // O prazo só vem enquanto vale, pelo relógio do Postgres.
    let (old, wait): (String, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT username, CASE WHEN username_changed_at + make_interval(days => $2) > now()
             THEN username_changed_at + make_interval(days => $2) END
         FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(me.0)
    .bind(USERNAME_EVERY_DAYS)
    .fetch_one(&mut *tx)
    .await?;
    if username == old {
        return Err(AppError::Validation("esse já é o seu @"));
    }
    if let Some(at) = wait {
        return Err(AppError::UsernameChangedRecently(at));
    }
    if username_taken(&mut *tx, &username, Some(me)).await? {
        return Err(AppError::UsernameTaken);
    }
    sqlx::query("UPDATE users SET username = $2, username_changed_at = now() WHERE id = $1")
        .bind(me.0)
        .bind(&username)
        .execute(&mut *tx)
        .await
        .map_err(name_taken)?;
    // Um nome guardado para sempre continua assim quando o dono o larga de novo.
    sqlx::query(
        "INSERT INTO retired_usernames AS r (username, user_id, free_at)
         VALUES ($1, $2, now() + make_interval(days => $3))
         ON CONFLICT (username) DO UPDATE SET user_id = EXCLUDED.user_id,
             free_at = CASE WHEN r.free_at IS NOT NULL THEN EXCLUDED.free_at END",
    )
    .bind(old)
    .bind(me.0)
    .bind(USERNAME_EVERY_DAYS)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    announce(&state, me).await
}

/// `PUT /users/@me/login`: as sessões continuam abertas.
pub async fn change_login(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Json(req): Json<ChangeLoginRequest>,
) -> AppResult<Json<Account>> {
    state.limits.names.check(me)?;
    let new = normalize_username(&req.login);
    let Secrets { login, email, password_hash } = secrets(&state.db, me).await?;
    confirm(&state, me, req.password, password_hash).await?;
    if new == login {
        return Err(AppError::Validation("esse já é o seu login"));
    }

    let mut tx = state.db.begin().await?;
    // Presa até o fim: o `@` não pode virar este login no meio.
    let username: String =
        sqlx::query_scalar("SELECT username FROM users WHERE id = $1 FOR UPDATE")
            .bind(me.0)
            .fetch_one(&mut *tx)
            .await?;
    validate_login(&new, &username).map_err(AppError::Validation)?;
    sqlx::query("UPDATE users SET login = $2 WHERE id = $1")
        .bind(me.0)
        .bind(&new)
        .execute(&mut *tx)
        .await
        .map_err(name_taken)?;
    tx.commit().await?;
    if let (Some(mailer), Some(email)) = (&state.mailer, email.clone()) {
        mail::deliver(mailer.clone(), email, Mail::LoginChanged);
    }
    Ok(Json(Account { login: new, email }))
}
