use axum::{Json, extract::State};
use proto::{AvatarId, Status, User, UserId};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    state::AppState,
};

#[derive(sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub avatar_id: Option<Uuid>,
    pub status: String,
}

impl UserRow {
    /// Como a própria pessoa se vê, com o status que escolheu. Para mandar só a ela.
    pub fn own(self) -> User {
        let status = self.chosen();
        User { status, ..self.into() }
    }

    fn chosen(&self) -> Status {
        Status::parse(&self.status).unwrap_or_default()
    }
}

/// Como os outros a veem.
impl From<UserRow> for User {
    fn from(row: UserRow) -> Self {
        Self {
            status: row.chosen().for_others(),
            id: UserId(row.id),
            username: row.username,
            display_name: row.display_name,
            avatar: row.avatar_id.map(AvatarId),
        }
    }
}

async fn find_row(db: &PgPool, id: UserId) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as("SELECT id, username, display_name, avatar_id, status FROM users WHERE id = $1")
        .bind(id.0)
        .fetch_optional(db)
        .await
}

/// Alguém como os outros o veem.
pub async fn find_user(db: &PgPool, id: UserId) -> AppResult<Option<User>> {
    Ok(find_row(db, id).await?.map(User::from))
}

/// A própria pessoa ([`UserRow::own`]).
pub async fn find_me(db: &PgPool, id: UserId) -> AppResult<Option<User>> {
    Ok(find_row(db, id).await?.map(UserRow::own))
}

/// O usuário e o que só ele vê.
pub struct Account {
    pub user: User,
    pub email: Option<String>,
}

pub async fn find_account(db: &PgPool, id: UserId) -> AppResult<Option<Account>> {
    let Some(user) = find_me(db, id).await? else { return Ok(None) };
    let email = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(id.0)
        .fetch_one(db)
        .await?;
    Ok(Some(Account { user, email }))
}

/// `GET /users/@me`
pub async fn me(State(state): State<AppState>, AuthUser(id): AuthUser) -> AppResult<Json<User>> {
    // Token válido de um usuário que não existe mais: a sessão acabou.
    find_me(&state.db, id).await?.map(Json).ok_or(AppError::Unauthorized)
}
