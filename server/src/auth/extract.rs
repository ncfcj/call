use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use proto::UserId;

use super::jwt::Access;
use crate::{error::AppError, state::AppState};

/// Usuário autenticado pelo header `Authorization: Bearer <access_token>`.
/// Colocar `AuthUser` nos argumentos de um handler torna a rota protegida.
#[derive(Debug, Clone, Copy)]
pub struct AuthUser(pub UserId);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        Access::from_request_parts(parts, state).await.map(|access| Self(access.user))
    }
}

/// Como o [`AuthUser`], para a rota que também precisa saber de qual sessão é o token.
impl FromRequestParts<AppState> for Access {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized)?;
        let access = state.jwt.verify(token).ok_or(AppError::Unauthorized)?;
        tracing::Span::current().record("user", tracing::field::display(access.user));
        Ok(access)
    }
}
