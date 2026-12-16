use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
};
use proto::{
    CallEndReason, ChannelId, ChannelKind, GuildId, ServerEvent, UserId, VoiceState,
    VoiceTokenResponse,
};
use uuid::Uuid;

use super::{guilds::log_action, users::find_user};
use crate::{
    access::{Action, MessagePlace, Target, channel_member, guild_member, message_place},
    auth::AuthUser,
    calls::finish,
    error::{AppError, AppResult},
    nexus::{Aviso, CABECALHO_ASSINATURA, NEXUS_TOKEN_TTL},
    state::AppState,
    voice::VOICE_TOKEN_TTL,
};

/// `POST /channels/{id}/voice/token`: confere que o usuário é membro do servidor, ou que está
/// na chamada atendida da conversa privada, e emite um token do LiveKit para a sala do canal.
/// O token é assinado aqui, sem chamar o LiveKit.
pub async fn token(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(channel): Path<ChannelId>,
) -> AppResult<Json<VoiceTokenResponse>> {
    let me = may_enter_voice(&state, user, channel).await?;
    let token = state.livekit.join_token(&me, channel)?;
    Ok(Json(VoiceTokenResponse {
        url: state.livekit.url.clone(),
        token,
        expires_in: VOICE_TOKEN_TTL.as_secs(),
    }))
}

/// O limite de tokens e quem pode entrar na voz de `channel`: membro do servidor sem timeout, num
/// canal de voz, ou alguém na chamada atendida da conversa privada. Devolve o usuário.
async fn may_enter_voice(
    state: &AppState,
    user: UserId,
    channel: ChannelId,
) -> AppResult<proto::User> {
    state.limits.voice_token.check(user)?;
    match message_place(&state.db, channel, user).await? {
        MessagePlace::Guild(access) => {
            if access.channel.kind != ChannelKind::Voice {
                return Err(AppError::Validation("só canais de voz têm chamada"));
            }
            access.guild.require_not_timed_out()?;
        }
        MessagePlace::Dm { .. } if !state.calls.is_active_for(channel, user) => {
            return Err(AppError::Forbidden("a chamada não está em andamento"));
        }
        MessagePlace::Dm { .. } => {}
    }
    find_user(&state.db, user).await?.ok_or(AppError::Unauthorized)
}

/// `POST /channels/{id}/voice/nexus-token`: o mesmo do token do LiveKit, para o Nexus (a mídia
/// própria, em teste). Sem o Nexus configurado, 404.
pub async fn nexus_token(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(channel): Path<ChannelId>,
) -> AppResult<Json<VoiceTokenResponse>> {
    let nexus = state.nexus.clone().ok_or(AppError::NotFound)?;
    let me = may_enter_voice(&state, user, channel).await?;
    let token = nexus.join_token(&me, channel)?;
    Ok(Json(VoiceTokenResponse {
        url: nexus.url.clone(),
        token,
        expires_in: NEXUS_TOKEN_TTL.as_secs(),
    }))
}

/// `GET /nexus/rtc`: a sinalização do Nexus, repassada para o contêiner dele. Sem login aqui: o
/// app manda o token de `nexus-token` na primeira mensagem e o Nexus confere. Se o Nexus estiver
/// fora do ar, 503 antes do upgrade.
pub async fn nexus_rtc(
    State(state): State<AppState>,
    ws: Result<
        axum::extract::WebSocketUpgrade,
        axum::extract::ws::rejection::WebSocketUpgradeRejection,
    >,
) -> AppResult<axum::response::Response> {
    use axum::response::IntoResponse;

    // Sem o Nexus, 404 antes de olhar se é um upgrade.
    let nexus = state.nexus.clone().ok_or(AppError::NotFound)?;
    let ws = match ws {
        Ok(ws) => ws,
        Err(rejeicao) => return Ok(rejeicao.into_response()),
    };
    let interno = match nexus.conectar().await {
        Ok(interno) => interno,
        Err(err) => {
            tracing::warn!(interno = %nexus.interno, "Nexus fora do ar: {err:#}");
            return Ok(StatusCode::SERVICE_UNAVAILABLE.into_response());
        }
    };
    let ws =
        ws.max_message_size(crate::nexus::MAX_MENSAGEM).max_frame_size(crate::nexus::MAX_MENSAGEM);
    let ping = nexus.ping;
    Ok(ws.on_upgrade(move |app| crate::nexus::repassar(app, interno, ping)))
}

/// `POST /nexus/avisos`: entrou e saiu, vindos do servidor do Nexus. Sem a assinatura certa, 401.
/// Por enquanto só vão para o log: o mapa de voz continua vindo do LiveKit até o desktop usar o
/// Nexus.
pub async fn nexus_avisos(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> AppResult<StatusCode> {
    let nexus = state.nexus.as_ref().ok_or(AppError::NotFound)?;
    let assinatura = headers.get(CABECALHO_ASSINATURA).and_then(|v| v.to_str().ok()).unwrap_or("");
    let aviso = nexus.receber_aviso(&body, assinatura).ok_or(AppError::Unauthorized)?;
    match aviso {
        Aviso::Entrou { sala, identidade, .. } => {
            tracing::info!(%sala, %identidade, "Nexus: entrou");
        }
        Aviso::Saiu { sala, identidade, .. } => {
            tracing::info!(%sala, %identidade, "Nexus: saiu");
        }
    }
    Ok(StatusCode::OK)
}

/// `POST /livekit/webhook`: eventos do LiveKit. Sem a assinatura certa, 401.
///
/// Usa `participant_joined`, `participant_left`, `participant_connection_aborted` e
/// `room_finished` para manter o mapa de voz e avisar os membros pelo WebSocket. A sala de uma
/// conversa privada não entra no mapa de voz: o `room_finished` dela encerra a chamada. Responde 200
/// também para eventos que ignora, senão o LiveKit tenta de novo.
pub async fn webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: String,
) -> AppResult<StatusCode> {
    let auth = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("");
    let event = state.livekit.receive_webhook(&body, auth).ok_or(AppError::Unauthorized)?;

    // A sala tem o id do canal de voz, e a identidade é o id do usuário.
    let channel = event.room.as_ref().and_then(|r| Uuid::parse_str(&r.name).ok()).map(ChannelId);
    let participant = event.participant.as_ref();
    let user = participant.and_then(|p| Uuid::parse_str(&p.identity).ok()).map(UserId);
    let sid = participant.map(|p| p.sid.clone()).unwrap_or_default();
    let Some(channel) = channel else { return Ok(StatusCode::OK) };

    let events = match (event.event.as_str(), user) {
        ("participant_joined", Some(user)) => match voice_channel_guild(&state, channel).await? {
            // Um token emitido antes da expulsão ou do timeout ainda entra: sai de novo.
            Some(guild) if !may_join(&state, guild, user).await? => {
                remove_from_room(&state, channel, user);
                Vec::new()
            }
            Some(guild) => {
                // Os sons vão no evento de entrada; o webhook só chega uma vez por conexão.
                let sounds = super::sounds::load(&state.db, user).await?;
                state.voice_states.set_sounds(user, sounds);
                state.voice_states.join(guild, channel, user, Some(sid))
            }
            None => Vec::new(),
        },
        ("participant_left" | "participant_connection_aborted", Some(user)) => {
            state.voice_states.leave(channel, user, &sid).into_iter().collect()
        }
        ("room_finished", _) => {
            if let Some(call) = state.calls.remove_active(channel) {
                finish(&state, channel, &call, CallEndReason::HungUp);
            }
            state.voice_states.clear_channel(channel)
        }
        _ => Vec::new(),
    };
    tracing::debug!(event = %event.event, %channel, "webhook do LiveKit");
    publish_voice(&state, events);
    Ok(StatusCode::OK)
}

/// `DELETE /channels/{id}/voice/participants/{user}`: tira alguém da chamada. A pessoa pode entrar
/// de novo; o `VoiceStates` atualiza pelo webhook de saída.
pub async fn remove_participant(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((channel, target)): Path<(ChannelId, UserId)>,
) -> AppResult<StatusCode> {
    let access = channel_member(&state.db, channel, user).await?;
    if access.channel.kind != ChannelKind::Voice {
        return Err(AppError::Validation("só canais de voz têm chamada"));
    }
    let guild = access.guild.guild_id;
    let target_role = guild_member(&state.db, guild, target).await?.role;
    access.guild.require(Action::RemoveFromVoice, Target::User(target, target_role))?;
    state.rooms.remove(channel, target).await?;
    let mut tx = state.db.begin().await?;
    log_action(&mut tx, guild, user, Some(target), "remove_from_voice", None).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Tira `user` da sala de `channel` no LiveKit sem esperar a resposta. Uma falha fica no log.
pub fn remove_from_room(state: &AppState, channel: ChannelId, user: UserId) {
    let removal = state.rooms.remove(channel, user);
    tokio::spawn(async move {
        if let Err(err) = removal.await {
            tracing::warn!(error = %err, %channel, %user, "não tirou da sala do LiveKit");
        }
    });
}

/// Ainda é membro do servidor e não está de timeout.
async fn may_join(state: &AppState, guild: GuildId, user: UserId) -> AppResult<bool> {
    match guild_member(&state.db, guild, user).await {
        Ok(access) => Ok(access.timeout_until.is_none()),
        Err(AppError::NotFound) => Ok(false),
        Err(err) => Err(err),
    }
}

/// Servidor do canal, se ele existir e for de voz.
async fn voice_channel_guild(state: &AppState, channel: ChannelId) -> AppResult<Option<GuildId>> {
    let guild: Option<Uuid> =
        sqlx::query_scalar("SELECT guild_id FROM channels WHERE id = $1 AND kind = 'voice'")
            .bind(channel.0)
            .fetch_optional(&state.db)
            .await?;
    Ok(guild.map(GuildId))
}

/// Avisa cada servidor das mudanças na voz dele.
pub fn publish_voice(state: &AppState, events: impl IntoIterator<Item = VoiceState>) {
    for update in events {
        state.hub.publish(update.guild_id, &ServerEvent::VoiceStateUpdate(update), None);
    }
}
