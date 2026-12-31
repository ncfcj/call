//! Amizades (ADR 0001): pedidos, a lista de amigos e a amizade desfeita. Cada mudança chega a
//! todas as conexões dos dois pelo WebSocket, como `FRIEND_UPDATE`.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use proto::{
    FriendRequest, PresenceStatus, Relation, Relationship, ServerEvent, User, UserId,
    auth::normalize_username,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    routes::users::{UserRow, find_user},
    state::AppState,
};

/// A relação de `me` numa linha de `friendships` pedida por `requester`.
fn relation(me: UserId, requester: Uuid, accepted: bool) -> Relation {
    match (accepted, requester == me.0) {
        (true, _) => Relation::Friend,
        (false, true) => Relation::Outgoing,
        (false, false) => Relation::Incoming,
    }
}

#[derive(sqlx::FromRow)]
struct RelationRow {
    id: Uuid,
    username: String,
    display_name: String,
    avatar_id: Option<Uuid>,
    requester_id: Uuid,
    accepted: bool,
}

/// `GET /friends`: os amigos (com quem está online) e os pedidos recebidos e enviados.
pub async fn list(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
) -> AppResult<Json<Vec<Relationship>>> {
    let rows: Vec<RelationRow> = sqlx::query_as(
        "SELECT u.id, u.username, u.display_name, u.avatar_id, f.requester_id, f.accepted
         FROM friendships f
         JOIN users u ON u.id = CASE WHEN f.requester_id = $1 THEN f.addressee_id
                                     ELSE f.requester_id END
         WHERE f.requester_id = $1 OR f.addressee_id = $1
         ORDER BY u.display_name, u.id",
    )
    .bind(me.0)
    .fetch_all(&state.db)
    .await?;
    let list = rows
        .into_iter()
        .map(|row| {
            let relation = relation(me, row.requester_id, row.accepted);
            let user = User::from(UserRow {
                id: row.id,
                username: row.username,
                display_name: row.display_name,
                avatar_id: row.avatar_id,
            });
            let online = shows_online(relation, state.hub.is_online(user.id));
            Relationship { user, relation, online }
        })
        .collect();
    Ok(Json(list))
}

/// `POST /friends/requests`: pede amizade pelo nome de usuário. Se a outra pessoa já tinha
/// pedido, os dois viram amigos na hora (`200`); senão, o pedido fica pendente (`201`).
pub async fn request(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Json(req): Json<FriendRequest>,
) -> AppResult<(StatusCode, Json<Relationship>)> {
    state.limits.friend_request.check(me)?;
    let row: Option<UserRow> = sqlx::query_as(
        "SELECT id, username, display_name, avatar_id FROM users WHERE username = $1",
    )
    .bind(normalize_username(&req.username))
    .fetch_optional(&state.db)
    .await?;
    let them = User::from(row.ok_or(AppError::NotFound)?);
    if them.id == me {
        return Err(AppError::Validation("você não pode pedir amizade a si mesmo"));
    }

    let mut tx = state.db.begin().await?;
    let existing: Option<(Uuid, bool)> = sqlx::query_as(
        "SELECT requester_id, accepted FROM friendships
         WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)
         FOR UPDATE",
    )
    .bind(me.0)
    .bind(them.id.0)
    .fetch_optional(&mut *tx)
    .await?;
    let mine = match existing {
        Some((_, true)) => return Err(AppError::Conflict("vocês já são amigos")),
        Some((requester, false)) if requester == me.0 => {
            return Err(AppError::Conflict("você já pediu amizade a essa pessoa"));
        }
        // Ela tinha pedido antes: o pedido cruzado vale como aceite.
        Some(_) => {
            sqlx::query(
                "UPDATE friendships SET accepted = true
                 WHERE requester_id = $1 AND addressee_id = $2",
            )
            .bind(them.id.0)
            .bind(me.0)
            .execute(&mut *tx)
            .await?;
            Relation::Friend
        }
        None => {
            // Dois pedidos cruzados ao mesmo tempo: o índice da dupla segura o segundo.
            let inserted = sqlx::query(
                "INSERT INTO friendships (requester_id, addressee_id) VALUES ($1, $2)
                 ON CONFLICT DO NOTHING",
            )
            .bind(me.0)
            .bind(them.id.0)
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if inserted == 0 {
                return Err(AppError::Conflict("já existe um pedido entre vocês; tente de novo"));
            }
            Relation::Outgoing
        }
    };
    tx.commit().await?;

    let me_user = find_user(&state.db, me).await?.ok_or(AppError::Unauthorized)?;
    let status = if mine == Relation::Friend { StatusCode::OK } else { StatusCode::CREATED };
    Ok((status, Json(tell(&state, &me_user, &them, mine))))
}

/// `POST /friends/requests/{user}/accept`: aceita o pedido que `user` mandou.
pub async fn accept(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(them): Path<UserId>,
) -> AppResult<Json<Relationship>> {
    let accepted = sqlx::query(
        "UPDATE friendships SET accepted = true
         WHERE requester_id = $1 AND addressee_id = $2 AND NOT accepted",
    )
    .bind(them.0)
    .bind(me.0)
    .execute(&state.db)
    .await?
    .rows_affected();
    if accepted == 0 {
        return Err(AppError::NotFound);
    }
    let (me_user, them_user) = both(&state.db, me, them).await?;
    Ok(Json(tell(&state, &me_user, &them_user, Relation::Friend)))
}

/// `DELETE /friends/requests/{user}`: recusa o pedido recebido de `user` ou cancela o enviado.
pub async fn cancel(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(them): Path<UserId>,
) -> AppResult<StatusCode> {
    remove(&state, me, them, false).await
}

/// `DELETE /friends/{user}`: desfaz a amizade.
pub async fn unfriend(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(them): Path<UserId>,
) -> AppResult<StatusCode> {
    remove(&state, me, them, true).await
}

async fn remove(
    state: &AppState,
    me: UserId,
    them: UserId,
    accepted: bool,
) -> AppResult<StatusCode> {
    let (me_user, them_user) = both(&state.db, me, them).await?;
    let removed = sqlx::query(
        "DELETE FROM friendships
         WHERE accepted = $3
           AND ((requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1))",
    )
    .bind(me.0)
    .bind(them.0)
    .bind(accepted)
    .execute(&state.db)
    .await?
    .rows_affected();
    if removed == 0 {
        return Err(AppError::NotFound);
    }
    tell(state, &me_user, &them_user, Relation::None);
    if accepted && let Some((channel, call)) = state.calls.remove_between(me, them) {
        crate::calls::finish(state, channel, &call, proto::CallEndReason::HungUp);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn both(db: &PgPool, me: UserId, them: UserId) -> AppResult<(User, User)> {
    let me = find_user(db, me).await?.ok_or(AppError::Unauthorized)?;
    let them = find_user(db, them).await?.ok_or(AppError::NotFound)?;
    Ok((me, them))
}

/// A presença só aparece entre amigos: um pedido pendente não mostra se a pessoa está online.
fn shows_online(relation: Relation, online: bool) -> bool {
    relation == Relation::Friend && online
}

/// Manda a relação nova aos dois (`mine` é a de `me`) e devolve a de `me`.
fn tell(state: &AppState, me: &User, them: &User, mine: Relation) -> Relationship {
    let for_them = Relationship {
        user: me.clone(),
        relation: mine.flipped(),
        online: shows_online(mine, state.hub.is_online(me.id)),
    };
    state.hub.send_to(&[them.id], &ServerEvent::FriendUpdate(for_them));
    let for_me = Relationship {
        user: them.clone(),
        relation: mine,
        online: shows_online(mine, state.hub.is_online(them.id)),
    };
    state.hub.send_to(&[me.id], &ServerEvent::FriendUpdate(for_me.clone()));
    for_me
}

/// Se `a` e `b` são amigos agora (pedido aceito).
pub(crate) async fn are_friends(db: &PgPool, a: UserId, b: UserId) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM friendships WHERE accepted
             AND ((requester_id = $1 AND addressee_id = $2)
               OR (requester_id = $2 AND addressee_id = $1)))",
    )
    .bind(a.0)
    .bind(b.0)
    .fetch_one(db)
    .await
}

/// Os amigos de `user`.
async fn friend_ids(db: &PgPool, user: UserId) -> sqlx::Result<Vec<UserId>> {
    let ids: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT CASE WHEN requester_id = $1 THEN addressee_id ELSE requester_id END
         FROM friendships
         WHERE accepted AND (requester_id = $1 OR addressee_id = $1)",
    )
    .bind(user.0)
    .fetch_all(db)
    .await?;
    Ok(ids.into_iter().map(|(id,)| UserId(id)).collect())
}

/// Avisa os amigos de `user` que ele ficou online ou offline. Uma falha só fica no log: a lista
/// de amigos traz a presença de novo na próxima vez que eles a pedirem.
pub async fn announce(state: &AppState, user: UserId, status: PresenceStatus) {
    match friend_ids(&state.db, user).await {
        Ok(friends) => {
            state.hub.send_to(&friends, &ServerEvent::FriendPresence { user_id: user, status });
        }
        Err(err) => tracing::error!(error = ?err, "presença dos amigos não saiu"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relation_depends_on_who_asked() {
        let me = UserId(Uuid::from_u128(1));
        let other = Uuid::from_u128(2);
        assert_eq!(relation(me, me.0, false), Relation::Outgoing);
        assert_eq!(relation(me, other, false), Relation::Incoming);
        assert_eq!(relation(me, me.0, true), Relation::Friend);
        assert_eq!(relation(me, other, true), Relation::Friend);
    }

    #[test]
    fn only_friends_show_presence() {
        assert!(shows_online(Relation::Friend, true));
        assert!(!shows_online(Relation::Friend, false));
        assert!(!shows_online(Relation::Incoming, true));
        assert!(!shows_online(Relation::Outgoing, true));
    }
}
