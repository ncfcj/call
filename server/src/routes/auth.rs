use axum::{Json, extract::State, http::StatusCode};
use axum_extra::extract::cookie::CookieJar;
use proto::{
    AuthResponse, LoginRequest, RegisterRequest, User, UserId,
    auth::{
        normalize_username, validate_display_name, validate_login, validate_password,
        validate_username,
    },
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::users::find_user;
use crate::{
    auth::{
        cookie,
        jwt::ACCESS_TTL_SECS,
        password,
        refresh::{self, Issued, Rotation},
    },
    error::{AppError, AppResult},
    limit::ClientIp,
    state::AppState,
};

type AuthReply = (CookieJar, Json<AuthResponse>);

/// Abre a sessão: refresh token no cookie, access token no corpo.
async fn open_session(state: &AppState, jar: CookieJar, user: User) -> AppResult<AuthReply> {
    let Issued { session, token } = refresh::start_session(&state.db, user.id).await?;
    let body = response(state, user, session)?;
    Ok((cookie::set_refresh(jar, token, state.cookie_secure), Json(body)))
}

fn response(state: &AppState, user: User, session: Uuid) -> AppResult<AuthResponse> {
    let access_token = state.jwt.issue(user.id, session)?;
    Ok(AuthResponse { access_token, expires_in: ACCESS_TTL_SECS, user })
}

/// `POST /auth/register`
pub async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
    Json(req): Json<RegisterRequest>,
) -> AppResult<(StatusCode, CookieJar, Json<AuthResponse>)> {
    state.limits.register.check(ip)?;
    if let Some(code) = &state.signup_code {
        let sent = req.invite_code.as_deref().unwrap_or_default().trim();
        // Compara os hashes: o tempo não revela quantos caracteres batem.
        if Sha256::digest(sent) != Sha256::digest(code) {
            return Err(AppError::Forbidden("código de convite inválido"));
        }
    }
    let login = normalize_username(&req.login);
    let username = normalize_username(&req.username);
    let display_name = req.display_name.trim().to_owned();
    validate_username(&username).map_err(AppError::Validation)?;
    validate_login(&login, &username).map_err(AppError::Validation)?;
    validate_display_name(&display_name).map_err(AppError::Validation)?;
    validate_password(&req.password).map_err(AppError::Validation)?;

    // O nome público antigo de uma conta virou o login dela: ninguém novo o usa como `@`.
    let retired: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM retired_usernames WHERE username = $1)")
            .bind(&username)
            .fetch_one(&state.db)
            .await?;
    if retired {
        return Err(AppError::UsernameTaken);
    }

    let password_hash = password::hash(req.password).await?;
    let id = UserId(Uuid::now_v7());
    // O id é novo, então os conflitos possíveis são o do nome público e o do login.
    let inserted = sqlx::query(
        "INSERT INTO users (id, login, username, display_name, password_hash)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id.0)
    .bind(&login)
    .bind(&username)
    .bind(&display_name)
    .bind(password_hash)
    .execute(&state.db)
    .await;
    if let Err(sqlx::Error::Database(err)) = &inserted {
        match err.constraint() {
            Some("users_username_key") => return Err(AppError::UsernameTaken),
            Some("users_login_key") => return Err(AppError::Conflict("esse login já está em uso")),
            _ => {}
        }
    }
    inserted?;

    let (jar, body) = open_session(&state, jar, User { id, username, display_name }).await?;
    Ok((StatusCode::CREATED, jar, body))
}

#[derive(sqlx::FromRow)]
struct LoginRow {
    id: Uuid,
    username: String,
    display_name: String,
    password_hash: String,
}

/// `POST /auth/login`
pub async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
    Json(req): Json<LoginRequest>,
) -> AppResult<AuthReply> {
    state.limits.login.check(ip)?;
    let row: Option<LoginRow> = sqlx::query_as(
        "SELECT id, username, display_name, password_hash FROM users WHERE login = $1",
    )
    .bind(normalize_username(&req.login))
    .fetch_optional(&state.db)
    .await?;

    // Mesmo sem usuário, roda o Argon2 (contra um hash fictício) para não vazar pelo tempo.
    let stored = row.as_ref().map(|r| r.password_hash.clone());
    if !password::verify(req.password, stored).await? {
        // Sem o nome: às vezes a pessoa digita a senha no campo errado.
        tracing::warn!(%ip, "login recusado");
        return Err(AppError::InvalidCredentials);
    }
    let row = row.ok_or(AppError::InvalidCredentials)?;
    let user = User { id: UserId(row.id), username: row.username, display_name: row.display_name };
    open_session(&state, jar, user).await
}

/// `POST /auth/refresh`: troca o cookie de refresh por um novo e emite um access token.
pub async fn refresh(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
) -> AppResult<AuthReply> {
    state.limits.refresh.check(ip)?;
    let token = cookie::read_refresh(&jar).ok_or(AppError::Unauthorized)?;
    // Em caso de 401 o cookie não é apagado: outra aba pode já ter gravado um mais novo.
    let rotation = refresh::rotate(&state.db, &state.refresh_key, &token).await?;
    let (user_id, Issued { session, token: next }) = match rotation {
        Rotation::Next(user, issued) => (user, issued),
        Rotation::Revoked(session) => {
            state.hub.close_session(session);
            return Err(AppError::Unauthorized);
        }
    };
    let user = find_user(&state.db, user_id).await?.ok_or(AppError::Unauthorized)?;
    let body = response(&state, user, session)?;
    Ok((cookie::set_refresh(jar, next, state.cookie_secure), Json(body)))
}

/// `POST /auth/logout`: revoga a sessão do cookie, fecha os WebSockets dela e apaga o cookie.
/// Sempre responde 204.
pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> AppResult<(StatusCode, CookieJar)> {
    if let Some(token) = cookie::read_refresh(&jar)
        && let Some(session) = refresh::end_session(&state.db, &token).await?
    {
        state.hub.close_session(session);
    }
    Ok((StatusCode::NO_CONTENT, cookie::clear_refresh(jar)))
}
