use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use axum_extra::extract::cookie::CookieJar;
use proto::{
    AuthResponse, CodeSent, ForgotPasswordRequest, LoginRequest, RegisterRequest,
    ResendCodeRequest, ResetPasswordRequest, Status, User, UserId, VerifyCodeRequest,
    auth::{
        EMAIL_MAX_LEN, mask_email, normalize_username, validate_email, validate_login,
        validate_password, validate_username,
    },
    profile::clean_display_name,
};
use sqlx::{PgExecutor, PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::users::{Account, UserRow, find_account};
use crate::{
    auth::{
        code::{self, PendingSignup, Purpose, Target},
        cookie,
        device::Device,
        jwt::ACCESS_TTL_SECS,
        password,
        refresh::{self, Ending, Issued, Rotation},
    },
    error::{AppError, AppResult},
    limit::ClientIp,
    mail::{self, Mail},
    state::AppState,
};

type AuthReply = (CookieJar, Json<AuthResponse>);

/// Abre a sessão: refresh token no cookie, access token no corpo.
async fn open_session(
    state: &AppState,
    jar: CookieJar,
    account: Account,
    device: Device,
) -> AppResult<AuthReply> {
    let Issued { session, token } =
        refresh::start_session(&state.db, account.user.id, device.0.as_deref()).await?;
    let body = response(state, account, session)?;
    Ok((cookie::set_refresh(jar, token, state.cookie_secure), Json(body)))
}

fn response(state: &AppState, account: Account, session: Uuid) -> AppResult<AuthResponse> {
    Ok(AuthResponse {
        access_token: state.jwt.issue(account.user.id, session)?,
        expires_in: ACCESS_TTL_SECS,
        email_required: state.mailer.is_some() && account.email.is_none(),
        user: account.user,
    })
}

fn code_sent(challenge: Uuid, email_hint: Option<String>) -> Response {
    (StatusCode::ACCEPTED, Json(CodeSent { challenge, email_hint })).into_response()
}

/// `POST /auth/register`: com o envio de e-mail ligado, só guarda o cadastro e manda o código
/// (202); a conta nasce no [`verify`]. Sem ele, cria a conta na hora (201).
pub async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    device: Device,
    jar: CookieJar,
    Json(req): Json<RegisterRequest>,
) -> AppResult<Response> {
    state.limits.register.check(ip)?;
    let login = normalize_username(&req.login);
    let username = normalize_username(&req.username);
    let email = req.email.trim();
    validate_username(&username).map_err(AppError::Validation)?;
    validate_login(&login, &username).map_err(AppError::Validation)?;
    // Os apps de antes da 0.37.0 ainda o pedem no cadastro.
    let display_name = match req.display_name.trim() {
        "" => username.clone(),
        typed => clean_display_name(typed).map_err(AppError::Validation)?,
    };
    validate_password(&req.password).map_err(AppError::Validation)?;
    if state.mailer.is_some() {
        if email.is_empty() {
            return Err(AppError::UpdateRequired);
        }
        validate_email(email).map_err(AppError::Validation)?;
    }

    refuse_taken_names(&state.db, &login, &username).await?;
    if state.mailer.is_some() {
        state.limits.code_ip.check(ip)?;
    }
    let password_hash = password::hash(req.password).await?;
    let signup = PendingSignup { login, username, display_name, password_hash };

    let Some(mailer) = &state.mailer else {
        let mut tx = state.db.begin().await?;
        let user = insert_user(&mut tx, signup, None).await?;
        tx.commit().await?;
        let account = Account { user, email: None };
        let session = open_session(&state, jar, account, device).await?;
        return Ok((StatusCode::CREATED, session).into_response());
    };
    // Quem não é dono do e-mail não descobre que ele tem conta: a resposta é a mesma, e quem é
    // avisado é o dono.
    let target = if email_taken(&state.db, email).await? {
        Target::Taken(email)
    } else {
        Target::Code(email)
    };
    let request = code::Request {
        purpose: Purpose::Signup,
        user: None,
        target,
        limit_key: &email.to_lowercase(),
        signup: Some(&signup),
    };
    let challenge = code::start(&state, mailer, request).await?;
    Ok(code_sent(challenge, Some(mask_email(email))))
}

/// Avisa já no formulário que um nome não está livre. Quem garante é o índice único, no
/// [`insert_user`].
async fn refuse_taken_names(db: &PgPool, login: &str, username: &str) -> AppResult<()> {
    if username_taken(db, username, None).await? {
        return Err(AppError::UsernameTaken);
    }
    let login_taken: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE login = $1)")
            .bind(login)
            .fetch_one(db)
            .await?;
    if login_taken { Err(LOGIN_TAKEN) } else { Ok(()) }
}

/// O `@` é de alguém, ou está guardado para quem o usava, que não é `me`.
pub(super) async fn username_taken(
    db: impl PgExecutor<'_>,
    username: &str,
    me: Option<UserId>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE username = $1)
             OR EXISTS (SELECT 1 FROM retired_usernames WHERE username = $1
                 AND user_id IS DISTINCT FROM $2 AND (free_at IS NULL OR free_at > now()))",
    )
    .bind(username)
    .bind(me.map(|me| me.0))
    .fetch_one(db)
    .await
}

/// A recusa do banco a um nome repetido, como a pessoa a lê.
pub(super) fn name_taken(err: sqlx::Error) -> AppError {
    match err.as_database_error().and_then(|err| err.constraint()) {
        Some("users_username_key") => AppError::UsernameTaken,
        Some("users_login_key") => LOGIN_TAKEN,
        // Outro cadastro confirmou o mesmo e-mail antes.
        Some("users_email_key") => AppError::InvalidCode,
        _ => err.into(),
    }
}

const LOGIN_TAKEN: AppError = AppError::Conflict("esse login já está em uso");

pub(super) async fn email_taken(db: &PgPool, email: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE lower(email) = lower($1))")
        .bind(email)
        .fetch_one(db)
        .await
}

async fn insert_user(
    tx: &mut Transaction<'_, Postgres>,
    signup: PendingSignup,
    email: Option<&str>,
) -> AppResult<User> {
    let PendingSignup { login, username, display_name, password_hash } = signup;
    let id = UserId(Uuid::now_v7());
    sqlx::query(
        "INSERT INTO users (id, login, username, display_name, password_hash, email)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id.0)
    .bind(login)
    .bind(&username)
    .bind(&display_name)
    .bind(password_hash)
    .bind(email)
    .execute(&mut **tx)
    .await
    .map_err(name_taken)?;
    Ok(User { id, username, display_name, avatar: None, status: Status::default() })
}

#[derive(sqlx::FromRow)]
struct LoginRow {
    #[sqlx(flatten)]
    user: UserRow,
    email: Option<String>,
    password_hash: String,
}

/// A conta do login ou do e-mail digitado: o login não aceita `@`.
async fn find_by_login(db: &PgPool, login: &str) -> sqlx::Result<Option<LoginRow>> {
    sqlx::query_as(if login.contains('@') {
        "SELECT id, username, display_name, avatar_id, status, email, password_hash FROM users
         WHERE lower(email) = lower($1)"
    } else {
        "SELECT id, username, display_name, avatar_id, status, email, password_hash FROM users WHERE login = $1"
    })
    .bind(login)
    .fetch_optional(db)
    .await
}

/// `POST /auth/login`: a senha certa manda o código para o e-mail da conta (202), e a sessão se
/// abre no [`verify`]. Uma conta sem e-mail entra só com a senha (200).
pub async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    device: Device,
    jar: CookieJar,
    Json(req): Json<LoginRequest>,
) -> AppResult<Response> {
    state.limits.login.check(ip)?;
    let login = normalize_username(&req.login);
    if login.len() > EMAIL_MAX_LEN {
        // Não é de ninguém, e o limite por conta guardaria o texto inteiro na memória.
        return Err(AppError::InvalidCredentials);
    }
    let row = find_by_login(&state.db, &login).await?;
    // Por conta também: quem tem muitos IPs não testa senhas de uma conta sem travar. A chave é a
    // conta, para o login e o e-mail somarem no mesmo limite.
    let key = row.as_ref().map_or(login, |row| row.user.id.to_string());
    state.limits.login_account.check(key.clone())?;

    // Mesmo sem usuário, roda o Argon2 (contra um hash fictício) para não vazar pelo tempo.
    let stored = row.as_ref().map(|r| r.password_hash.clone());
    if !password::verify(req.password, stored).await? {
        // Sem o nome: às vezes a pessoa digita a senha no campo errado.
        tracing::warn!(%ip, "login recusado");
        return Err(AppError::InvalidCredentials);
    }
    // Acertou: zera o limite da conta, para erros anteriores não travarem quem sabe a senha.
    state.limits.login_account.clear(&key);
    let LoginRow { user, email, .. } = row.ok_or(AppError::InvalidCredentials)?;
    let user = user.own();

    if let (Some(mailer), Some(email)) = (&state.mailer, &email) {
        if !req.two_factor {
            return Err(AppError::UpdateRequired);
        }
        let request = code::Request {
            purpose: Purpose::Login,
            user: Some(user.id),
            target: Target::Code(email),
            limit_key: &key,
            signup: None,
        };
        let challenge = code::start(&state, mailer, request).await?;
        return Ok(code_sent(challenge, Some(mask_email(email))));
    }
    Ok(open_session(&state, jar, Account { user, email }, device).await?.into_response())
}

/// `POST /auth/verify`: o código do cadastro cria a conta, o da entrada abre a sessão.
pub async fn verify(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    device: Device,
    jar: CookieJar,
    Json(req): Json<VerifyCodeRequest>,
) -> AppResult<AuthReply> {
    state.limits.code.check(ip)?;
    let purposes = [Purpose::Signup, Purpose::Login];
    let checked = code::check(&state, &purposes, req.challenge, &req.code).await?;
    let mut tx = state.db.begin().await?;
    let account = if let Some(user) = checked.user {
        code::consume(&mut tx, checked.id).await?;
        tx.commit().await?;
        state.limits.code_account.clear(&user.to_string());
        find_account(&state.db, user).await?.ok_or(AppError::InvalidCode)?
    } else {
        let signup: Option<PendingSignup> = sqlx::query_as(
            "SELECT login, username, display_name, password_hash FROM pending_signups
             WHERE code_id = $1",
        )
        .bind(checked.id)
        .fetch_optional(&mut *tx)
        .await?;
        code::consume(&mut tx, checked.id).await?;
        let signup = signup.ok_or(AppError::InvalidCode)?;
        let user = insert_user(&mut tx, signup, Some(&checked.email)).await?;
        tx.commit().await?;
        Account { user, email: Some(checked.email) }
    };
    open_session(&state, jar, account, device).await
}

/// `POST /auth/resend`: outro código para o mesmo desafio.
pub async fn resend(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(req): Json<ResendCodeRequest>,
) -> AppResult<StatusCode> {
    state.limits.code.check(ip)?;
    let mailer = state.mailer()?;
    code::resend(&state, mailer, req.challenge).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /auth/password/forgot`: responde igual, exista a conta ou não.
pub async fn forgot_password(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(req): Json<ForgotPasswordRequest>,
) -> AppResult<Response> {
    let mailer = state.mailer()?;
    let login = normalize_username(&req.login);
    if login.is_empty() || login.len() > EMAIL_MAX_LEN {
        return Err(AppError::Validation("digite o seu login ou o seu e-mail"));
    }
    state.limits.code_ip.check(ip)?;
    let row = find_by_login(&state.db, &login).await?;
    let (user, target) = match &row {
        Some(LoginRow { user, email: Some(email), .. }) => {
            (Some(UserId(user.id)), Target::Code(email))
        }
        _ => (None, Target::Nobody),
    };
    let request =
        code::Request { purpose: Purpose::Reset, user, target, limit_key: &login, signup: None };
    let challenge = code::start(&state, mailer, request).await?;
    Ok(code_sent(challenge, None))
}

/// `POST /auth/password/reset`: troca a senha, encerra todas as sessões e abre uma nova.
pub async fn reset_password(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    device: Device,
    jar: CookieJar,
    Json(req): Json<ResetPasswordRequest>,
) -> AppResult<AuthReply> {
    state.limits.code.check(ip)?;
    // Antes do código, para uma senha curta não gastar uma tentativa.
    validate_password(&req.password).map_err(AppError::Validation)?;
    let checked = code::check(&state, &[Purpose::Reset], req.challenge, &req.code).await?;
    let user = checked.user.ok_or(AppError::InvalidCode)?;
    let hash = password::hash(req.password).await?;
    let mut tx = state.db.begin().await?;
    code::consume(&mut tx, checked.id).await?;
    let ended = set_password(&mut tx, user, hash, Ending::All).await?;
    tx.commit().await?;
    password_changed(&state, user, &ended, Some(checked.email));
    let account = find_account(&state.db, user).await?.ok_or(AppError::InvalidCode)?;
    open_session(&state, jar, account, device).await
}

/// Grava a senha nova. Os códigos pedidos com a antiga e as sessões de `ending` acabam.
pub(super) async fn set_password(
    tx: &mut Transaction<'_, Postgres>,
    user: UserId,
    hash: String,
    ending: Ending,
) -> AppResult<Vec<Uuid>> {
    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1")
        .bind(user.0)
        .bind(hash)
        .execute(&mut **tx)
        .await?;
    code::forget_all(tx, user).await?;
    Ok(refresh::end(tx, user, ending).await?)
}

/// Depois do [`set_password`] gravado: fecha as conexões das sessões encerradas e avisa por
/// e-mail.
pub(super) fn password_changed(
    state: &AppState,
    user: UserId,
    ended: &[Uuid],
    email: Option<String>,
) {
    state.limits.login_account.clear(&user.to_string());
    for session in ended {
        state.hub.close_session(*session);
    }
    if let (Some(mailer), Some(email)) = (&state.mailer, email) {
        mail::deliver(mailer.clone(), email, Mail::PasswordChanged);
    }
}

/// `POST /auth/refresh`: troca o cookie de refresh por um novo e emite um access token.
pub async fn refresh(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    device: Device,
    jar: CookieJar,
) -> AppResult<AuthReply> {
    state.limits.refresh.check(ip)?;
    let token = cookie::read_refresh(&jar).ok_or(AppError::Unauthorized)?;
    // Em caso de 401 o cookie não é apagado: outra aba pode já ter gravado um mais novo.
    let rotation =
        refresh::rotate(&state.db, &state.refresh_key, &token, device.0.as_deref()).await?;
    let (user_id, Issued { session, token: next }) = match rotation {
        Rotation::Next(user, issued) => (user, issued),
        Rotation::Revoked(session) => {
            state.hub.close_session(session);
            return Err(AppError::Unauthorized);
        }
    };
    let account = find_account(&state.db, user_id).await?.ok_or(AppError::Unauthorized)?;
    let body = response(&state, account, session)?;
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
