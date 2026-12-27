//! Rotas da chamada privada (`/dms/{channel}/call`). O estado fica em [`crate::calls`].

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use proto::{ChannelId, ServerEvent, UserId};

use super::{friends::are_friends, voice::remove_from_room};
use crate::{
    access::{MessagePlace, message_place},
    auth::AuthUser,
    calls::{Placed, finish, ring_event, spawn_timeout},
    error::{AppError, AppResult},
    state::AppState,
};

/// A outra pessoa da conversa `channel`, se `me` participa dela (404) e ainda são amigos (403).
async fn friend_in(state: &AppState, channel: ChannelId, me: UserId) -> AppResult<UserId> {
    let MessagePlace::Dm { other } = message_place(&state.db, channel, me).await? else {
        return Err(AppError::NotFound);
    };
    if !are_friends(&state.db, me, other).await? {
        return Err(AppError::Forbidden("só dá para ligar para amigos"));
    }
    Ok(other)
}

/// `POST /dms/{channel}/call`: liga. Toca aos dois (`CALL_RING`) e, sem resposta no tempo
/// limite, acaba como `missed`. Se a outra pessoa já ligava para você, a chamada é atendida.
pub async fn place(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(channel): Path<ChannelId>,
) -> AppResult<StatusCode> {
    state.limits.voice_token.check(me)?;
    let other = friend_in(&state, channel, me).await?;
    match state.calls.place(channel, me, other)? {
        Placed::Ringing { id } => {
            match ring_event(&state, channel, me).await {
                Ok(ring) => state.hub.send_to(&[me, other], &ring),
                Err(err) => {
                    state.calls.end(channel, me).ok();
                    return Err(err);
                }
            }
            spawn_timeout(&state, channel, id);
        }
        Placed::Accepted => accepted(&state, channel, me, other),
        Placed::AlreadyRinging => {}
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /dms/{channel}/call/accept`: atende a chamada que toca para você.
pub async fn accept(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(channel): Path<ChannelId>,
) -> AppResult<StatusCode> {
    let other = friend_in(&state, channel, me).await?;
    state.calls.accept(channel, me)?;
    accepted(&state, channel, me, other);
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /dms/{channel}/call/decline`: recusa a chamada que toca para você.
pub async fn decline(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(channel): Path<ChannelId>,
) -> AppResult<StatusCode> {
    friend_in(&state, channel, me).await?;
    let call = state.calls.decline(channel, me)?;
    finish(&state, channel, &call, proto::CallEndReason::Declined);
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /dms/{channel}/call/end`: desliga. Antes de atender, quem ligou cancela e quem recebe
/// recusa.
pub async fn end(
    State(state): State<AppState>,
    AuthUser(me): AuthUser,
    Path(channel): Path<ChannelId>,
) -> AppResult<StatusCode> {
    friend_in(&state, channel, me).await?;
    let (call, reason) = state.calls.end(channel, me)?;
    finish(&state, channel, &call, reason);
    Ok(StatusCode::NO_CONTENT)
}

/// Avisa os dois que a chamada foi atendida e tira cada um da outra sala em que estiver: uma voz
/// por vez. O app já sai da dele, mas só onde a pessoa ligou ou atendeu; em outra janela ou outro
/// aparelho, ela ficaria nas duas.
fn accepted(state: &AppState, channel: ChannelId, a: UserId, b: UserId) {
    for user in [a, b] {
        for other in state.rooms_presence.channels_of(user).into_iter().filter(|c| *c != channel) {
            remove_from_room(state, other, user);
        }
    }
    state.hub.send_to(&[a, b], &ServerEvent::CallAccepted { channel_id: channel });
}
