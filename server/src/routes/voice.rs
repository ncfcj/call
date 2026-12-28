use std::time::{Duration, Instant};

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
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
    limit::ClientIp,
    nexus::{Aviso, CABECALHO_ASSINATURA, NEXUS_TOKEN_TTL, Presente},
    state::AppState,
    voice::VOICE_MAX_PARTICIPANTS,
};

/// De quanto em quanto tempo o servidor confere a lista de voz com a do Nexus: acerta o que um
/// aviso perdido (o Call reiniciando, por exemplo) deixou para trás.
pub const PRESENCE_CHECK: Duration = Duration::from_secs(30);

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
    if state.rooms_presence.count_without(channel, user) >= VOICE_MAX_PARTICIPANTS {
        return Err(AppError::Conflict("a chamada está cheia"));
    }
    find_user(&state.db, user).await?.ok_or(AppError::Unauthorized)
}

/// `POST /channels/{id}/voice/nexus-token`: confere que o usuário é membro do servidor, ou que está
/// na chamada atendida da conversa privada, e emite o token do Nexus para a sala do canal. O token
/// é assinado aqui, sem chamar o Nexus. Sem o Nexus configurado, 404.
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
    ClientIp(ip): ClientIp,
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
    state.limits.nexus_rtc.check(ip)?;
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
pub async fn nexus_avisos(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> AppResult<StatusCode> {
    let nexus = state.nexus.as_ref().ok_or(AppError::NotFound)?;
    let assinatura = headers.get(CABECALHO_ASSINATURA).and_then(|v| v.to_str().ok()).unwrap_or("");
    let aviso = nexus.receber_aviso(&body, assinatura).ok_or(AppError::Unauthorized)?;
    handle_notice(&state, aviso).await?;
    Ok(StatusCode::OK)
}

/// Um aviso do Nexus (ou um que a conferência com a lista dele montou).
///
/// A sala tem o id do canal, e a identidade é o id do usuário. Num canal de voz, a entrada e a
/// saída atualizam a lista de voz e avisam os membros pelo WebSocket. A sala de uma conversa
/// privada não entra na lista de voz: quando ela fica vazia (e continua vazia por
/// [`AppState::empty_room_grace`]), a chamada acaba.
pub async fn handle_notice(state: &AppState, aviso: Aviso) -> AppResult<()> {
    let (Aviso::Entrou { sala, identidade, participante, .. }
    | Aviso::Saiu { sala, identidade, participante, .. }) = &aviso;
    let (Ok(channel), Ok(user)) = (Uuid::parse_str(sala), Uuid::parse_str(identidade)) else {
        return Ok(());
    };
    let (channel, user, participante) = (ChannelId(channel), UserId(user), *participante);
    let events = match aviso {
        Aviso::Entrou { .. } => {
            tracing::info!(%channel, %user, participante, "entrou na voz");
            state.rooms_presence.joined(channel, user, participante);
            match voice_channel_guild(state, channel).await? {
                // Um token emitido antes da expulsão ou do timeout ainda entra: sai de novo.
                Some(guild) if !may_join(state, guild, user).await? => {
                    remove_from_room(state, channel, user);
                    Vec::new()
                }
                Some(guild) => {
                    // Os sons vão no evento de entrada; o aviso só chega uma vez por conexão.
                    let sounds = super::sounds::load(&state.db, user).await?;
                    state.voice_states.set_sounds(user, sounds);
                    state.voice_states.join(guild, channel, user, Some(participante.to_string()))
                }
                None => Vec::new(),
            }
        }
        Aviso::Saiu { .. } => {
            tracing::info!(%channel, %user, participante, "saiu da voz");
            if state.rooms_presence.left(channel, user, participante)
                && state.rooms_presence.is_empty(channel)
            {
                end_call_if_still_empty(state, channel);
            }
            let sid = participante.to_string();
            let sid = if participante == 0 { None } else { Some(sid.as_str()) };
            state.voice_states.leave(channel, user, sid).into_iter().collect()
        }
    };
    publish_voice(state, events);
    Ok(())
}

/// A sala da conversa privada ficou vazia: se continuar assim pelo tempo de tolerância (alguém
/// pode estar entrando de novo depois de a internet piscar), a chamada atendida acaba.
fn end_call_if_still_empty(state: &AppState, channel: ChannelId) {
    if !state.calls.is_active(channel) {
        return;
    }
    let state = state.clone();
    tokio::spawn(async move {
        tokio::time::sleep(state.empty_room_grace).await;
        if state.rooms_presence.is_empty(channel)
            && let Some(call) = state.calls.remove_active(channel)
        {
            finish(&state, channel, &call, CallEndReason::HungUp);
        }
    });
}

/// Confere a lista de voz com a do Nexus: quem está lá e não aqui entra, quem está aqui e não lá
/// sai. Quem só o app declarou, e o Nexus não confirma há tempo demais, também sai. Se o Nexus não
/// responder, não mexe em nada.
pub async fn sync_presence(state: &AppState) -> anyhow::Result<()> {
    let Some(nexus) = state.nexus.clone() else { return Ok(()) };
    let theirs = nexus.presenca().await?;
    for notice in presence_diff(&theirs, &state.rooms_presence.snapshot()) {
        tracing::info!(?notice, "a lista de voz não batia com a do Nexus");
        handle_notice(state, notice).await?;
    }
    expire_unconfirmed(state, Instant::now());
    remove_non_members(state).await?;
    Ok(())
}

/// Tira da lista de voz quem só o app declarou e o Nexus não confirma há tempo demais em `now`. Não
/// mexe na sala do Nexus: quem está nela continua na lista.
pub fn expire_unconfirmed(state: &AppState, now: Instant) {
    let in_room = |channel, user| state.rooms_presence.contains(channel, user);
    let expired = state.voice_states.expire(now, in_room);
    for left in &expired {
        tracing::info!(user = %left.user_id, "na lista de voz sem estar na sala do Nexus: tirando");
    }
    publish_voice(state, expired);
}

/// Reconfere a adesão: quem o Nexus e nós temos na mesma sala, mas que já não é membro do servidor
/// ou está de timeout, sai da sala do Nexus. O `presence_diff` nunca pega este caso (as duas listas
/// batem), e sem isto um lugar que escapou da remoção na saída ficaria para sempre.
pub async fn remove_non_members(state: &AppState) -> anyhow::Result<()> {
    for (channel, user, _) in state.rooms_presence.snapshot() {
        if let Some(guild) = voice_channel_guild(state, channel).await?
            && !may_join(state, guild, user).await?
        {
            tracing::info!(%channel, %user, "na sala do Nexus sem ser membro: tirando");
            if let Err(err) = state.rooms.remove(channel, user).await {
                tracing::warn!(error = %err, %channel, %user, "não tirou da sala do Nexus");
            }
        }
    }
    Ok(())
}

/// Os avisos que levam a nossa lista (`ours`: canal, usuário e conexão) até a do Nexus.
fn presence_diff(theirs: &[Presente], ours: &[(ChannelId, UserId, u64)]) -> Vec<Aviso> {
    let mut notices = Vec::new();
    for p in theirs {
        let known = ours.iter().any(|(c, u, id)| {
            c.to_string() == p.sala && u.to_string() == p.identidade && *id == p.participante
        });
        if !known {
            notices.push(Aviso::Entrou {
                sala: p.sala.clone(),
                identidade: p.identidade.clone(),
                participante: p.participante,
                quando: 0,
            });
        }
    }
    for &(channel, user, participante) in ours {
        let (sala, identidade) = (channel.to_string(), user.to_string());
        let there = theirs.iter().any(|p| p.sala == sala && p.identidade == identidade);
        if !there {
            notices.push(Aviso::Saiu { sala, identidade, participante, quando: 0 });
        }
    }
    notices
}

/// Repõe as chamadas privadas que já estavam em andamento no Nexus quando o servidor subiu: sem
/// isso, quem está nelas não consegue desligar para os dois nem entrar de novo.
///
/// Só ao subir. Depois, alguém na sala sem chamada é quem acabou de desligar e ainda está saindo.
pub async fn restore_calls(state: &AppState) -> anyhow::Result<()> {
    let Some(nexus) = state.nexus.clone() else { return Ok(()) };
    for p in nexus.presenca().await? {
        let (Ok(channel), Ok(user)) = (Uuid::parse_str(&p.sala), Uuid::parse_str(&p.identidade))
        else {
            continue;
        };
        let (channel, user) = (ChannelId(channel), UserId(user));
        match message_place(&state.db, channel, user).await {
            Ok(MessagePlace::Dm { other }) => state.calls.restore(channel, user, other),
            Ok(MessagePlace::Guild(_)) | Err(AppError::NotFound) => {}
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}

/// Confere a lista de voz com a do Nexus ao subir e a cada [`PRESENCE_CHECK`].
pub fn spawn_presence_sync(state: AppState) {
    if state.nexus.is_none() {
        return;
    }
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(PRESENCE_CHECK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut restored = false;
        loop {
            tick.tick().await;
            if !restored {
                match restore_calls(&state).await {
                    Ok(()) => restored = true,
                    Err(err) => tracing::warn!("não repôs as chamadas privadas: {err:#}"),
                }
            }
            if let Err(err) = sync_presence(&state).await {
                tracing::warn!("não conferiu a lista de voz com o Nexus: {err:#}");
            }
        }
    });
}

/// `DELETE /channels/{id}/voice/participants/{user}`: tira alguém da chamada. A pessoa pode entrar
/// de novo; o `VoiceStates` atualiza pelo aviso de saída do Nexus.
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

/// Tira `user` da sala de `channel` no Nexus sem esperar a resposta. Uma falha fica no log.
pub fn remove_from_room(state: &AppState, channel: ChannelId, user: UserId) {
    let removal = state.rooms.remove(channel, user);
    tokio::spawn(async move {
        if let Err(err) = removal.await {
            tracing::warn!(error = %err, %channel, %user, "não tirou da sala do Nexus");
        }
    });
}

/// Tira `user` de toda sala de voz de `guild` em que o Nexus ainda o mostra, e espera a remoção.
///
/// Use em qualquer saída do servidor (botão, expulsão, timeout), não só na expulsão: a remoção se
/// guia pela sala do Nexus ([`Rooms`]), não pela lista visível, porque a pessoa pode ter sumido da
/// lista (outro aparelho, ou um canal declarado de outro servidor) e continuar ouvindo na sala.
pub async fn remove_from_guild_rooms(state: &AppState, guild: GuildId, user: UserId) {
    let channels = state.rooms_presence.channels_of(user);
    if channels.is_empty() {
        return;
    }
    let voice: Vec<Uuid> = match sqlx::query_scalar(
        "SELECT id FROM channels WHERE guild_id = $1 AND kind = 'voice'",
    )
    .bind(guild.0)
    .fetch_all(&state.db)
    .await
    {
        Ok(ids) => ids,
        Err(err) => {
            tracing::warn!(%err, %guild, %user, "não listou os canais de voz para tirar da sala");
            return;
        }
    };
    for channel in channels.into_iter().filter(|c| voice.contains(&c.0)) {
        if let Err(err) = state.rooms.remove(channel, user).await {
            tracing::warn!(error = %err, %channel, %user, "não tirou da sala do Nexus");
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn presente(sala: ChannelId, identidade: UserId, participante: u64) -> Presente {
        Presente { sala: sala.to_string(), identidade: identidade.to_string(), participante }
    }

    fn entrou(sala: ChannelId, identidade: UserId, participante: u64) -> Aviso {
        let (sala, identidade) = (sala.to_string(), identidade.to_string());
        Aviso::Entrou { sala, identidade, participante, quando: 0 }
    }

    #[test]
    fn presence_diff_only_sends_what_differs() {
        let (voz, outra) = (ChannelId(Uuid::from_u128(1)), ChannelId(Uuid::from_u128(2)));
        let (ana, bia) = (UserId(Uuid::from_u128(3)), UserId(Uuid::from_u128(4)));
        let iguais = [presente(voz, ana, 7)];
        assert!(presence_diff(&iguais, &[(voz, ana, 7)]).is_empty(), "as listas batem");

        // Só o canal, só a pessoa ou só a conexão diferente já é outra entrada.
        let lado = [(voz, ana, 7)];
        assert_eq!(presence_diff(&[presente(voz, ana, 8)], &lado), [entrou(voz, ana, 8)]);
        let (na_outra, da_bia) = ([presente(outra, ana, 7)], [presente(voz, bia, 7)]);
        assert_eq!(presence_diff(&na_outra, &lado)[0], entrou(outra, ana, 7));
        assert_eq!(presence_diff(&da_bia, &lado)[0], entrou(voz, bia, 7));

        // A conexão nova da ana não tira a antiga daqui: a saída dela vem por aviso.
        assert_eq!(presence_diff(&[presente(voz, ana, 8)], &lado).len(), 1);
        let saiu = Aviso::Saiu {
            sala: voz.to_string(),
            identidade: ana.to_string(),
            participante: 7,
            quando: 0,
        };
        assert_eq!(presence_diff(&[], &lado), [saiu]);
    }
}
