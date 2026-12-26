use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use std::collections::HashSet;

use proto::{
    Channel, ChannelId, ChannelKind, ChannelRestriction, CreateChannelRequest, GuildId,
    RestrictionTarget, Role, ServerEvent, UpdateChannelRequest, UserId,
    guild::validate_channel_name,
};
use sqlx::PgPool;
use uuid::Uuid;

use super::guilds::log_action;
use crate::{
    access::{
        Action, ChannelAccess, ChannelRow, Target, channel_member, guild_member, restrictions,
    },
    auth::AuthUser,
    error::{AppError, AppResult},
    state::AppState,
};

fn clean_name(raw: &str) -> AppResult<String> {
    let name = raw.trim().to_owned();
    validate_channel_name(&name).map_err(AppError::Validation)?;
    Ok(name)
}

/// `GET /guilds/{id}/channels`: canais na ordem da barra lateral, com o que quem pede pode fazer
/// em cada um (`can_send` e `can_modify`).
pub async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild): Path<GuildId>,
) -> AppResult<Json<Vec<Channel>>> {
    let access = guild_member(&state.db, guild, user).await?;
    let all = restrictions(&state.db, guild, None).await?;
    let rows: Vec<ChannelRow> = sqlx::query_as(
        "SELECT id, guild_id, name, kind, position FROM channels
         WHERE guild_id = $1 ORDER BY position, id",
    )
    .bind(guild.0)
    .fetch_all(&state.db)
    .await?;
    let mut channels = rows.into_iter().map(Channel::try_from).collect::<AppResult<Vec<_>>>()?;
    for channel in &mut channels {
        let here: Vec<ChannelRestriction> =
            all.iter().filter(|(c, _)| *c == channel.id).map(|(_, r)| *r).collect();
        let rights = access.rights(&here);
        (channel.can_send, channel.can_modify) = (rights.can_send, rights.can_modify);
    }
    Ok(Json(channels))
}

/// Canal de texto cujas restrições `user` pode ver e mudar: o dono, ou um moderador com o
/// interruptor de restringir canais.
async fn restrictable(
    state: &AppState,
    channel: ChannelId,
    user: UserId,
) -> AppResult<ChannelAccess> {
    let access = channel_member(&state.db, channel, user).await?;
    if access.channel.kind != ChannelKind::Text {
        return Err(AppError::Validation("só canais de texto têm restrições"));
    }
    access.guild.require(Action::RestrictChannels, Target::Role(Role::Member))?;
    Ok(access)
}

/// `GET /channels/{id}/restrictions`
pub async fn get_restrictions(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(channel): Path<ChannelId>,
) -> AppResult<Json<Vec<ChannelRestriction>>> {
    let access = restrictable(&state, channel, user).await?;
    let list = restrictions(&state.db, access.guild.guild_id, Some(channel)).await?;
    Ok(Json(list.into_iter().map(|(_, r)| r).collect()))
}

/// `PUT /channels/{id}/restrictions`: troca a lista inteira. Linhas sem nenhuma restrição saem.
/// Cada linha que muda (entra, sai ou troca) precisa de poder sobre o alvo: assim um moderador
/// não desfaz o que o dono restringiu para os moderadores.
pub async fn put_restrictions(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(channel): Path<ChannelId>,
    Json(list): Json<Vec<ChannelRestriction>>,
) -> AppResult<Json<Vec<ChannelRestriction>>> {
    let access = restrictable(&state, channel, user).await?;
    let guild = access.guild.guild_id;
    let new: Vec<ChannelRestriction> =
        list.into_iter().filter(|r| r.deny_send || r.deny_modify).collect();
    let mut targets = HashSet::new();
    if !new.iter().all(|r| targets.insert(r.target)) {
        return Err(AppError::Validation("cada cargo ou pessoa aparece uma vez só"));
    }
    let old: Vec<ChannelRestriction> =
        restrictions(&state.db, guild, Some(channel)).await?.into_iter().map(|(_, r)| r).collect();
    let removed = old.iter().filter(|r| !new.contains(r)).map(|r| (r, false));
    let added = new.iter().filter(|r| !old.contains(r)).map(|r| (r, true));
    for (r, is_new) in removed.chain(added) {
        let target = match r.target {
            RestrictionTarget::Role(role) => Target::Role(role),
            RestrictionTarget::User(target) => {
                Target::User(target, role_of(&state.db, guild, target, is_new).await?)
            }
        };
        access.guild.require(Action::RestrictChannels, target)?;
    }

    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM channel_restrictions WHERE channel_id = $1")
        .bind(channel.0)
        .execute(&mut *tx)
        .await?;
    for r in &new {
        let (role, target) = match r.target {
            RestrictionTarget::Role(role) => (Some(role.as_str()), None),
            RestrictionTarget::User(user) => (None, Some(user.0)),
        };
        sqlx::query(
            "INSERT INTO channel_restrictions
               (channel_id, target_role, target_user, deny_send, deny_modify)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(channel.0)
        .bind(role)
        .bind(target)
        .bind(r.deny_send)
        .bind(r.deny_modify)
        .execute(&mut *tx)
        .await?;
    }
    log_action(&mut tx, guild, user, None, "restrictions", Some(&channel.to_string())).await?;
    tx.commit().await?;
    let event = ServerEvent::ChannelPermissionsUpdate { guild_id: guild, channel_id: channel };
    state.hub.publish(guild, &event, None);
    Ok(Json(new))
}

/// Cargo de quem é alvo de uma restrição. Só membros entram na lista; uma linha antiga de quem
/// já saiu do servidor pode sair, valendo como membro comum.
async fn role_of(db: &PgPool, guild: GuildId, user: UserId, is_new: bool) -> AppResult<Role> {
    match guild_member(db, guild, user).await {
        Ok(access) => Ok(access.role),
        Err(AppError::NotFound) if is_new => {
            Err(AppError::Validation("só membros do servidor podem ser restringidos"))
        }
        Err(AppError::NotFound) => Ok(Role::Member),
        Err(err) => Err(err),
    }
}

/// `POST /guilds/{id}/channels`: cria o canal no fim da lista. Só o dono.
pub async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(guild): Path<GuildId>,
    Json(req): Json<CreateChannelRequest>,
) -> AppResult<(StatusCode, Json<Channel>)> {
    guild_member(&state.db, guild, user).await?.require_owner()?;
    let name = clean_name(&req.name)?;
    state.limits.channel_create.check(user)?;

    let mut tx = state.db.begin().await?;
    // Trava o servidor: dois pedidos ao mesmo tempo contam um de cada vez, e não passam do teto.
    sqlx::query("SELECT 1 FROM guilds WHERE id = $1 FOR UPDATE")
        .bind(guild.0)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM channels WHERE guild_id = $1 AND kind = $2")
            .bind(guild.0)
            .bind(req.kind.as_str())
            .fetch_one(&mut *tx)
            .await?;
    let max = state.caps.channels_per_kind;
    if count >= i64::from(max) {
        let kind = match req.kind {
            ChannelKind::Text => "texto",
            ChannelKind::Voice => "voz",
        };
        return Err(AppError::CapReached(format!(
            "o servidor chegou ao limite de canais de {kind} ({max}); apague um para criar outro"
        )));
    }
    let row: ChannelRow = sqlx::query_as(
        "INSERT INTO channels (id, guild_id, name, kind, position)
         SELECT $1, $2, $3, $4, COALESCE(MAX(position) + 1, 0) FROM channels WHERE guild_id = $2
         RETURNING id, guild_id, name, kind, position",
    )
    .bind(Uuid::now_v7())
    .bind(guild.0)
    .bind(name)
    .bind(req.kind.as_str())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row.try_into()?)))
}

/// `PATCH /channels/{id}`: renomeia. Só o dono do servidor.
pub async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(channel): Path<ChannelId>,
    Json(req): Json<UpdateChannelRequest>,
) -> AppResult<Json<Channel>> {
    channel_member(&state.db, channel, user).await?.guild.require_owner()?;
    let name = clean_name(&req.name)?;
    let row: ChannelRow = sqlx::query_as(
        "UPDATE channels SET name = $2 WHERE id = $1
         RETURNING id, guild_id, name, kind, position",
    )
    .bind(channel.0)
    .bind(name)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(row.try_into()?))
}

/// `DELETE /channels/{id}`: apaga o canal e as mensagens dele. Só o dono do servidor.
pub async fn delete(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(channel): Path<ChannelId>,
) -> AppResult<StatusCode> {
    channel_member(&state.db, channel, user).await?.guild.require_owner()?;
    sqlx::query("DELETE FROM channels WHERE id = $1").bind(channel.0).execute(&state.db).await?;
    // Quem estava na voz do canal apagado sai da lista e da sala do Nexus. A sala do Nexus é a
    // fonte de quem tirar: a lista visível pode ter perdido o lugar de alguém que ainda ouve lá.
    for user in state.rooms_presence.users_in(channel) {
        super::voice::remove_from_room(&state, channel, user);
    }
    super::voice::publish_voice(&state, state.voice_states.clear_channel(channel));
    state.players.clear_channel(channel);
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_name_is_trimmed_and_validated() {
        assert_eq!(clean_name(" jogos ").unwrap(), "jogos");
        assert!(matches!(clean_name(""), Err(AppError::Validation(_))));
        assert!(matches!(clean_name(&"a".repeat(101)), Err(AppError::Validation(_))));
    }
}
