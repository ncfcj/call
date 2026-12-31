//! WebSocket do chat: `POST /ws/ticket` e `GET /ws?ticket=...`.
//!
//! Cada conexão roda um loop que espera, ao mesmo tempo, mensagens do client, eventos da fila
//! do [`hub::Hub`] e o prazo do heartbeat.

pub mod hub;
pub mod ticket;

use std::time::Duration;

use axum::{
    Json,
    extract::{
        Query, State, WebSocketUpgrade,
        ws::{Message as WsMessage, WebSocket},
    },
    response::Response,
};
use proto::{
    ClientEvent, ErrorCode, PresenceStatus, ServerEvent, Status, User, UserId, WsQuery,
    WsTicketResponse,
};
use tokio::time::Instant;

use crate::voice_state::VoiceFlags;
use crate::{
    access::{MessagePlace, channel_member, channel_rights, guild_member, message_place},
    auth::{jwt::Access, refresh},
    calls,
    error::{AppError, AppResult},
    routes::{MAX_BODY, flashbangs, friends, users::find_me},
    state::AppState,
};
use hub::ConnId;

const HEARTBEAT_INTERVAL_MS: u64 = 30_000;
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(HEARTBEAT_INTERVAL_MS);
/// Sem nenhuma mensagem do client nesse prazo, a conexão é considerada morta.
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(60);
/// O maior tempo de ausência aceito de um client: mais que isso só pode ser inventado.
const MAX_AWAY: Duration = Duration::from_secs(24 * 60 * 60);

/// `POST /ws/ticket`
pub async fn ticket(
    State(state): State<AppState>,
    access: Access,
) -> AppResult<Json<WsTicketResponse>> {
    state.limits.ws_ticket.check(access.user)?;
    // O access token vale por mais uns minutos depois do logout; uma conexão nova, não.
    if !session_active(&state, access).await? {
        return Err(AppError::Unauthorized);
    }
    Ok(Json(WsTicketResponse {
        ticket: state.tickets.issue(access),
        expires_in: ticket::TICKET_TTL.as_secs(),
    }))
}

async fn session_active(state: &AppState, access: Access) -> AppResult<bool> {
    match access.session {
        Some(session) => refresh::is_active(&state.db, session).await,
        None => Ok(true),
    }
}

/// `GET /ws?ticket=...`: faz o upgrade.
///
/// O `Origin` é conferido antes, para toda a API (`refuse_browsers` em `routes`): os apps não
/// mandam `Origin` e passam só pelo ticket.
pub async fn upgrade(
    State(state): State<AppState>,
    Query(q): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    let access = state.tickets.redeem(&q.ticket).ok_or(AppError::Unauthorized)?;
    // O padrão do axum aceita mensagens de 64 MB.
    let ws = ws.max_message_size(MAX_BODY).max_frame_size(MAX_BODY);
    Ok(ws.on_upgrade(move |socket| run(state, access, socket)))
}

async fn run(state: AppState, access: Access, mut socket: WebSocket) {
    let user = access.user;
    let (conn, mut queue) = state.hub.register(user, access.session);
    // Depois do `register`: um logout que chega agora fecha a conexão pelo hub, e um que chegou
    // antes aparece aqui.
    match who_connects(&state, access).await {
        // Antes de se inscrever em qualquer servidor: ninguém chega a ver o invisível.
        Ok(Some(me)) => {
            state.hub.set_hidden(user, me.status == Status::Invisible);
        }
        result => {
            if let Err(err) = result {
                tracing::error!(error = ?err, "não conferi a sessão do WS");
            }
            state.hub.unregister(conn);
            return;
        }
    }
    tracing::info!(conn, %user, "WS conectado");
    // A primeira conexão deixa o usuário online para os amigos.
    if state.hub.connections(user) == 1 && state.hub.seems_online(user) {
        friends::announce(&state, user, PresenceStatus::Online).await;
    }

    let admin = flashbangs::is_admin(&state, user).await.unwrap_or_else(|err| {
        tracing::warn!(error = %err, "não conferi o administrador");
        false
    });
    let hello = ServerEvent::Hello {
        heartbeat_interval_ms: HEARTBEAT_INTERVAL_MS,
        user_id: user,
        message_ttl_days: Some(state.message_ttl_days),
        admin,
    };
    let mut deadline = Instant::now() + HEARTBEAT_TIMEOUT;

    if send(&mut socket, &hello).await && send_rings(&state, user, &mut socket).await {
        loop {
            tokio::select! {
                incoming = socket.recv() => {
                    let text = match incoming {
                        Some(Ok(WsMessage::Text(text))) => text,
                        Some(Ok(WsMessage::Binary(_))) => {
                            let err = error_event(ErrorCode::Validation, "o servidor só aceita texto");
                            if !send(&mut socket, &err).await { break }
                            continue;
                        }
                        Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
                        Some(Ok(WsMessage::Close(_)) | Err(_)) | None => break,
                    };
                    deadline = Instant::now() + HEARTBEAT_TIMEOUT;
                    if let Some(reply) = handle(&state, conn, user, &text).await
                        && !send(&mut socket, &reply).await
                    {
                        break;
                    }
                }
                outgoing = queue.recv() => match outgoing {
                    Some(json) => {
                        if socket.send(WsMessage::Text(json.as_ref().into())).await.is_err() { break }
                    }
                    // O hub desligou esta conexão: estava lenta demais, ou a sessão acabou.
                    None => break,
                },
                () = tokio::time::sleep_until(deadline) => {
                    tracing::debug!(conn, "WS sem heartbeat; fechando");
                    break;
                }
            }
        }
    }

    state.hub.unregister(conn);
    state.voice_states.disconnected(user, conn);
    if !state.hub.is_online(user) && !invisible(&state, user).await {
        friends::announce(&state, user, PresenceStatus::Offline).await;
    }
    let _ = socket.send(WsMessage::Close(None)).await;
    tracing::info!(conn, %user, "WS desconectado");
}

/// Quem abriu a conexão, se a sessão ainda vale.
async fn who_connects(state: &AppState, access: Access) -> AppResult<Option<User>> {
    if session_active(state, access).await? {
        find_me(&state.db, access.user).await
    } else {
        Ok(None)
    }
}

/// Os amigos já viam a pessoa offline. Lido do banco: o hub só sabe de quem está conectado.
async fn invisible(state: &AppState, user: UserId) -> bool {
    let me = find_me(&state.db, user).await;
    me.is_ok_and(|me| me.is_some_and(|me| me.status == Status::Invisible))
}

/// Quem conecta enquanto uma chamada toca para ele recebe o `CALL_RING` logo depois do `HELLO`.
/// Devolve `false` se o socket caiu.
async fn send_rings(state: &AppState, user: UserId, socket: &mut WebSocket) -> bool {
    for (channel, caller) in state.calls.ringing_for(user) {
        match calls::ring_event(state, channel, caller).await {
            Ok(ring) => {
                if !send(socket, &ring).await {
                    return false;
                }
            }
            Err(err) => tracing::warn!(error = %err, %channel, "CALL_RING pendente não saiu"),
        }
    }
    true
}

/// Trata um evento do client. Devolve a resposta direta, se houver.
async fn handle(state: &AppState, conn: ConnId, user: UserId, text: &str) -> Option<ServerEvent> {
    let Ok(event) = serde_json::from_str::<ClientEvent>(text) else {
        return Some(error_event(ErrorCode::Validation, "evento desconhecido ou malformado"));
    };
    let result: AppResult<Option<ServerEvent>> = async {
        // O heartbeat não consulta o banco; os outros eventos, sim.
        if event != ClientEvent::Heartbeat {
            state.limits.ws_event.check(user)?;
        }
        match event {
            ClientEvent::Heartbeat => Ok(Some(ServerEvent::HeartbeatAck)),
            ClientEvent::Subscribe { guild_id } => {
                guild_member(&state.db, guild_id, user).await?;
                let online = state.hub.subscribe(conn, guild_id);
                let voice = state.voice_states.guild(guild_id);
                let music = state.players.guild(guild_id);
                Ok(Some(ServerEvent::Subscribed { guild_id, online, voice, music }))
            }
            ClientEvent::TypingStart { channel_id } => {
                let access = match message_place(&state.db, channel_id, user).await? {
                    MessagePlace::Guild(access) => access,
                    // Na conversa privada, o aviso vai só à outra pessoa, se ainda é amiga.
                    MessagePlace::Dm { other } => {
                        if friends::are_friends(&state.db, user, other).await? {
                            let typing = ServerEvent::DmTyping { channel_id, user_id: user };
                            state.hub.send_to(&[other], &typing);
                        }
                        return Ok(None);
                    }
                };
                // Quem não pode escrever no canal também não aparece digitando.
                if !channel_rights(&state.db, &access).await?.can_send {
                    return Ok(None);
                }
                let guild_id = access.guild.guild_id;
                let typing = ServerEvent::TypingStart { guild_id, channel_id, user_id: user };
                state.hub.publish(guild_id, &typing, Some(conn));
                Ok(None)
            }
            ClientEvent::VoiceStateUpdate {
                channel_id,
                muted,
                deafened,
                screen,
                camera,
                away_ms,
            } => {
                let voice = &state.voice_states;
                if !voice.speaks_for(user, conn, channel_id.is_some()) {
                    return Ok(None);
                }
                let away = away_ms.map(|ms| {
                    let now = std::time::Instant::now();
                    now.checked_sub(Duration::from_millis(ms).min(MAX_AWAY)).unwrap_or(now)
                });
                let flags = VoiceFlags { muted, deafened, screen, camera, away };
                let mut events: Vec<_> = voice.set_flags(user, flags).into_iter().collect();
                match channel_id {
                    Some(channel_id) => {
                        let access = channel_member(&state.db, channel_id, user).await?;
                        if access.channel.kind != proto::ChannelKind::Voice {
                            return Err(AppError::Validation("só canais de voz têm chamada"));
                        }
                        if voice.channel_of(access.guild.guild_id, user) != Some(channel_id) {
                            // Entrar ou mudar de canal: quem está de timeout não entra na voz (quem
                            // já está só ajustando o mudo, passa). Senão, o castigo não tira da voz.
                            access.guild.require_not_timed_out()?;
                            let sounds = crate::routes::sounds::load(&state.db, user).await?;
                            voice.set_sounds(user, sounds);
                        }
                        events.extend(voice.join(access.guild.guild_id, channel_id, user, None));
                    }
                    None => events.extend(voice.leave_declared(user)),
                }
                crate::routes::voice::publish_voice(state, events);
                Ok(None)
            }
        }
    }
    .await;
    result.unwrap_or_else(|err| Some(app_error_event(&err)))
}

fn error_event(code: ErrorCode, message: &str) -> ServerEvent {
    ServerEvent::Error { code, message: message.to_owned() }
}

fn app_error_event(err: &AppError) -> ServerEvent {
    let code = err.code();
    let message = match err {
        AppError::Internal(inner) => {
            tracing::error!(error = ?inner, "erro interno no WS");
            "erro interno do servidor".to_owned()
        }
        other => other.to_string(),
    };
    ServerEvent::Error { code, message }
}

/// Envia um evento. Devolve `false` se a conexão caiu.
async fn send(socket: &mut WebSocket, event: &ServerEvent) -> bool {
    match serde_json::to_string(event) {
        Ok(json) => socket.send(WsMessage::Text(json.into())).await.is_ok(),
        Err(err) => {
            tracing::error!(?err, "evento WS não serializou");
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_errors_become_error_events_without_internal_detail() {
        let ServerEvent::Error { code, message } = app_error_event(&AppError::NotFound) else {
            panic!("esperava ERROR");
        };
        assert_eq!((code, message.as_str()), (ErrorCode::NotFound, "não encontrado"));

        let internal = AppError::Internal(anyhow::anyhow!("detalhe secreto"));
        let ServerEvent::Error { code, message } = app_error_event(&internal) else {
            panic!("esperava ERROR");
        };
        assert_eq!(code, ErrorCode::Internal);
        assert!(!message.contains("secreto"));
    }

    #[test]
    fn heartbeat_timeout_is_two_intervals() {
        assert_eq!(HEARTBEAT_TIMEOUT, HEARTBEAT_INTERVAL * 2);
        let ServerEvent::Error { code, message } = error_event(ErrorCode::Validation, "x") else {
            panic!("esperava ERROR");
        };
        assert_eq!((code, message.as_str()), (ErrorCode::Validation, "x"));
    }
}
