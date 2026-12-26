use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use proto::{
    ChannelId, ChannelKind, CreateGuildRequest, CreateInviteRequest, Guild, GuildId, Invite,
    Member, Moderation, Role, ServerEvent, SetRoleRequest, TimeoutDuration, TimeoutRequest,
    TransferOwnershipRequest, UpdateGuildRequest, UpdateModerationRequest, User, UserId,
    guild::{clean_invite_note, validate_guild_name, validate_max_uses},
};
use rand::RngExt;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    access::{Action, Target, guild_member},
    auth::AuthUser,
    error::{AppError, AppResult},
    state::AppState,
};

/// Canais criados junto com todo servidor novo.
const DEFAULT_CHANNELS: [(&str, ChannelKind); 2] =
    [("geral", ChannelKind::Text), ("Geral", ChannelKind::Voice)];

const INVITE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
const INVITE_LEN: usize = 8;

/// Código de convite aleatório, sem caracteres fáceis de confundir (0/O, 1/l/I).
fn invite_code() -> String {
    let mut rng = rand::rng();
    (0..INVITE_LEN)
        .map(|_| INVITE_ALPHABET[rng.random_range(0..INVITE_ALPHABET.len())] as char)
        .collect()
}

#[derive(sqlx::FromRow)]
pub struct GuildRow {
    pub id: Uuid,
    pub name: String,
    pub owner_id: Uuid,
    pub mods_can_kick: bool,
    pub mods_can_timeout: bool,
    pub mods_can_remove_from_voice: bool,
    pub mods_can_restrict_channels: bool,
    pub mods_can_manage_sounds: bool,
}

/// As colunas de [`GuildRow`], para os `SELECT` e `RETURNING`.
const GUILD_COLUMNS: &str = "id, name, owner_id, mods_can_kick, mods_can_timeout, \
     mods_can_remove_from_voice, mods_can_restrict_channels, mods_can_manage_sounds";

impl From<GuildRow> for Guild {
    fn from(row: GuildRow) -> Self {
        Self {
            id: GuildId(row.id),
            name: row.name,
            owner_id: UserId(row.owner_id),
            invite_code: String::new(),
            moderation: Moderation {
                kick: row.mods_can_kick,
                timeout: row.mods_can_timeout,
                remove_from_voice: row.mods_can_remove_from_voice,
                restrict_channels: row.mods_can_restrict_channels,
                manage_sounds: row.mods_can_manage_sounds,
            },
        }
    }
}

async fn fetch_guild(db: &PgPool, id: GuildId) -> AppResult<Guild> {
    let row: Option<GuildRow> =
        sqlx::query_as(&format!("SELECT {GUILD_COLUMNS} FROM guilds WHERE id = $1"))
            .bind(id.0)
            .fetch_optional(db)
            .await?;
    row.map(Guild::from).ok_or(AppError::NotFound)
}

fn clean_name(raw: &str) -> AppResult<String> {
    let name = raw.trim().to_owned();
    validate_guild_name(&name).map_err(AppError::Validation)?;
    Ok(name)
}

/// Se `user` já é dono do máximo de servidores. Trava a conta até o fim da transação: dois pedidos
/// ao mesmo tempo contam um de cada vez, e não passam do teto.
async fn owns_max_guilds(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: UserId,
    max: u32,
) -> AppResult<bool> {
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR NO KEY UPDATE")
        .bind(user.0)
        .execute(&mut **tx)
        .await?;
    let owned: i64 = sqlx::query_scalar("SELECT count(*) FROM guilds WHERE owner_id = $1")
        .bind(user.0)
        .fetch_one(&mut **tx)
        .await?;
    Ok(owned >= i64::from(max))
}

/// `POST /guilds`: cria o servidor, põe o dono como membro e cria os canais padrão.
pub async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateGuildRequest>,
) -> AppResult<(StatusCode, Json<Guild>)> {
    let name = clean_name(&req.name)?;
    state.limits.guild_create.check(user)?;
    let id = GuildId(Uuid::now_v7());

    let mut tx = state.db.begin().await?;
    let max = state.caps.guilds_per_owner;
    if owns_max_guilds(&mut tx, user, max).await? {
        return Err(AppError::CapReached(format!(
            "você chegou ao limite de servidores por pessoa ({max}); apague um para criar outro"
        )));
    }
    sqlx::query("INSERT INTO guilds (id, name, owner_id) VALUES ($1, $2, $3)")
        .bind(id.0)
        .bind(&name)
        .bind(user.0)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO guild_members (guild_id, user_id) VALUES ($1, $2)")
        .bind(id.0)
        .bind(user.0)
        .execute(&mut *tx)
        .await?;
    for (position, (channel, kind)) in (0_i32..).zip(DEFAULT_CHANNELS.iter()) {
        sqlx::query(
            "INSERT INTO channels (id, guild_id, name, kind, position)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(id.0)
        .bind(channel)
        .bind(kind.as_str())
        .bind(position)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let guild = Guild {
        id,
        name,
        owner_id: user,
        invite_code: String::new(),
        moderation: Moderation::default(),
    };
    Ok((StatusCode::CREATED, Json(guild)))
}

/// `GET /users/@me/guilds`: servidores do usuário, na ordem em que entrou.
pub async fn list_mine(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> AppResult<Json<Vec<Guild>>> {
    let rows: Vec<GuildRow> = sqlx::query_as(&format!(
        "SELECT {GUILD_COLUMNS} FROM guilds g
         JOIN guild_members m ON m.guild_id = g.id
         WHERE m.user_id = $1
         ORDER BY m.joined_at, g.id"
    ))
    .bind(user.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(Guild::from).collect()))
}

/// `GET /guilds/{id}`
pub async fn get(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
) -> AppResult<Json<Guild>> {
    guild_member(&state.db, id, user).await?;
    Ok(Json(fetch_guild(&state.db, id).await?))
}

/// `PATCH /guilds/{id}`: renomeia. Só o dono.
pub async fn update(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
    Json(req): Json<UpdateGuildRequest>,
) -> AppResult<Json<Guild>> {
    guild_member(&state.db, id, user).await?.require_owner()?;
    let name = clean_name(&req.name)?;
    let row: GuildRow = sqlx::query_as(&format!(
        "UPDATE guilds SET name = $2 WHERE id = $1 RETURNING {GUILD_COLUMNS}"
    ))
    .bind(id.0)
    .bind(name)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(guild_updated(&state, row)))
}

/// Avisa o servidor da mudança e devolve o servidor novo.
fn guild_updated(state: &AppState, row: GuildRow) -> Guild {
    let guild = Guild::from(row);
    state.hub.publish(guild.id, &ServerEvent::GuildUpdate(guild.clone()), None);
    guild
}

/// `DELETE /guilds/{id}`: apaga o servidor, com canais e mensagens. Só o dono.
pub async fn delete(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
) -> AppResult<StatusCode> {
    guild_member(&state.db, id, user).await?.require_owner()?;
    // Quem está nas salas de voz deste servidor, pela verdade do Nexus, antes de apagar os canais.
    let voice: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM channels WHERE guild_id = $1 AND kind = 'voice'")
            .bind(id.0)
            .fetch_all(&state.db)
            .await?;
    sqlx::query("DELETE FROM guilds WHERE id = $1").bind(id.0).execute(&state.db).await?;
    // O aviso sai antes de o hub esquecer o servidor, para chegar a quem está nele.
    state.hub.publish(id, &ServerEvent::GuildDelete { guild_id: id }, None);
    state.hub.remove_guild(id);
    state.voice_states.clear_guild(id);
    state.players.clear_guild(id);
    for channel in voice.into_iter().map(ChannelId) {
        for target in state.rooms_presence.users_in(channel) {
            super::voice::remove_from_room(&state, channel, target);
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow)]
struct MemberRow {
    id: Uuid,
    username: String,
    display_name: String,
    is_owner: bool,
    role: String,
    timeout_until: Option<DateTime<Utc>>,
}

impl TryFrom<MemberRow> for Member {
    type Error = AppError;

    fn try_from(r: MemberRow) -> AppResult<Self> {
        let role = Role::parse(&r.role)
            .ok_or_else(|| anyhow::anyhow!("guild_members.role desconhecido: {}", r.role))?;
        Ok(Self {
            user: User { id: UserId(r.id), username: r.username, display_name: r.display_name },
            is_owner: r.is_owner,
            role,
            timeout_until: r.timeout_until,
        })
    }
}

/// O `SELECT` de um [`MemberRow`] (`m` é `guild_members`, `u` é `users`, `g` é `guilds`).
const MEMBER_COLUMNS: &str = "u.id, u.username, u.display_name, (u.id = g.owner_id) AS is_owner, m.role, \
     CASE WHEN m.timeout_until > now() THEN m.timeout_until END AS timeout_until";

/// `GET /guilds/{id}/members`
pub async fn members(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
) -> AppResult<Json<Vec<Member>>> {
    guild_member(&state.db, id, user).await?;
    let rows: Vec<MemberRow> = sqlx::query_as(&format!(
        "SELECT {MEMBER_COLUMNS}
         FROM guild_members m
         JOIN users u ON u.id = m.user_id
         JOIN guilds g ON g.id = m.guild_id
         WHERE m.guild_id = $1
         ORDER BY m.joined_at, u.id"
    ))
    .bind(id.0)
    .fetch_all(&state.db)
    .await?;
    let members = rows.into_iter().map(Member::try_from).collect::<AppResult<_>>()?;
    Ok(Json(members))
}

/// `PUT /guilds/{id}/members/{user}/role`: nomeia ou destitui um moderador. Só o dono, e nunca
/// sobre si mesmo. O cargo novo vale na próxima requisição da pessoa.
pub async fn set_role(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((id, target)): Path<(GuildId, UserId)>,
    Json(req): Json<SetRoleRequest>,
) -> AppResult<Json<Member>> {
    let access = guild_member(&state.db, id, user).await?;
    access.require_owner()?;
    if target == access.owner_id {
        return Err(AppError::Forbidden("o dono não tem cargo"));
    }
    let mut tx = state.db.begin().await?;
    let row: Option<MemberRow> = sqlx::query_as(&format!(
        "UPDATE guild_members m SET role = $3
         FROM users u, guilds g
         WHERE m.guild_id = $1 AND m.user_id = $2 AND u.id = m.user_id AND g.id = m.guild_id
         RETURNING {MEMBER_COLUMNS}"
    ))
    .bind(id.0)
    .bind(target.0)
    .bind(req.role.as_str())
    .fetch_optional(&mut *tx)
    .await?;
    let member = Member::try_from(row.ok_or(AppError::NotFound)?)?;
    log_action(&mut tx, id, user, Some(target), "role", Some(req.role.as_str())).await?;
    tx.commit().await?;
    let event = ServerEvent::GuildMemberUpdate {
        guild_id: id,
        user_id: target,
        role: member.role,
        timeout_until: member.timeout_until,
    };
    state.hub.publish(id, &event, None);
    Ok(Json(member))
}

/// `PATCH /guilds/{id}/moderation`: liga e desliga o que os moderadores podem fazer. Só o dono.
pub async fn update_moderation(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
    Json(req): Json<UpdateModerationRequest>,
) -> AppResult<Json<Guild>> {
    guild_member(&state.db, id, user).await?.require_owner()?;
    let row: GuildRow = sqlx::query_as(&format!(
        "UPDATE guilds SET
           mods_can_kick = COALESCE($2, mods_can_kick),
           mods_can_timeout = COALESCE($3, mods_can_timeout),
           mods_can_remove_from_voice = COALESCE($4, mods_can_remove_from_voice),
           mods_can_restrict_channels = COALESCE($5, mods_can_restrict_channels),
           mods_can_manage_sounds = COALESCE($6, mods_can_manage_sounds)
         WHERE id = $1
         RETURNING {GUILD_COLUMNS}"
    ))
    .bind(id.0)
    .bind(req.kick)
    .bind(req.timeout)
    .bind(req.remove_from_voice)
    .bind(req.restrict_channels)
    .bind(req.manage_sounds)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(guild_updated(&state, row)))
}

/// `PUT /guilds/{id}/owner`: passa o servidor para outro membro. Só o dono. Quem era dono fica
/// como membro comum, e o novo dono deixa o cargo e o timeout que tinha. O teto de servidores vale
/// para quem recebe: sem isso, bastaria transferir para passar dele.
pub async fn transfer(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
    Json(req): Json<TransferOwnershipRequest>,
) -> AppResult<Json<Guild>> {
    guild_member(&state.db, id, user).await?.require_owner()?;
    let target = req.user_id;
    if target == user {
        return Err(AppError::Validation("o servidor já é seu"));
    }
    let mut tx = state.db.begin().await?;
    let moved = sqlx::query(
        "UPDATE guild_members SET role = 'member', timeout_until = NULL
         WHERE guild_id = $1 AND user_id = $2",
    )
    .bind(id.0)
    .bind(target.0)
    .execute(&mut *tx)
    .await?;
    if moved.rows_affected() == 0 {
        return Err(AppError::Validation("só um membro do servidor pode virar dono"));
    }
    let max = state.caps.guilds_per_owner;
    if owns_max_guilds(&mut tx, target, max).await? {
        return Err(AppError::CapReached(format!(
            "essa pessoa chegou ao limite de servidores por pessoa ({max})"
        )));
    }
    let row: GuildRow = sqlx::query_as(&format!(
        "UPDATE guilds SET owner_id = $2 WHERE id = $1 RETURNING {GUILD_COLUMNS}"
    ))
    .bind(id.0)
    .bind(target.0)
    .fetch_one(&mut *tx)
    .await?;
    log_action(&mut tx, id, user, Some(target), "transfer", None).await?;
    tx.commit().await?;
    Ok(Json(guild_updated(&state, row)))
}

/// `PUT /guilds/{id}/members/{user}/timeout`: timeout com prazo, contado do `now()` do banco.
/// Quem estiver na voz do servidor sai da chamada.
pub async fn set_timeout(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((id, target)): Path<(GuildId, UserId)>,
    Json(req): Json<TimeoutRequest>,
) -> AppResult<Json<Member>> {
    let member = timeout(&state, user, id, target, Some(req.duration)).await?;
    super::voice::remove_from_guild_rooms(&state, id, target).await;
    super::voice::publish_voice(&state, state.voice_states.remove_member(id, target));
    Ok(Json(member))
}

/// `DELETE /guilds/{id}/members/{user}/timeout`: tira o timeout antes do prazo.
pub async fn clear_timeout(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((id, target)): Path<(GuildId, UserId)>,
) -> AppResult<Json<Member>> {
    Ok(Json(timeout(&state, user, id, target, None).await?))
}

/// Grava o prazo (ou o tira, com `None`), registra e avisa o servidor.
async fn timeout(
    state: &AppState,
    user: UserId,
    id: GuildId,
    target: UserId,
    duration: Option<TimeoutDuration>,
) -> AppResult<Member> {
    let access = guild_member(&state.db, id, user).await?;
    let target_role = guild_member(&state.db, id, target).await?.role;
    access.require(Action::Timeout, Target::User(target, target_role))?;
    let mut tx = state.db.begin().await?;
    // Sem prazo, `now() + NULL` grava nulo.
    let row: Option<MemberRow> = sqlx::query_as(&format!(
        "UPDATE guild_members m SET timeout_until = now() + make_interval(secs => $3)
         FROM users u, guilds g
         WHERE m.guild_id = $1 AND m.user_id = $2 AND u.id = m.user_id AND g.id = m.guild_id
         RETURNING {MEMBER_COLUMNS}"
    ))
    .bind(id.0)
    .bind(target.0)
    .bind(duration.map(|d| f64::from(d.seconds())))
    .fetch_optional(&mut *tx)
    .await?;
    let member = Member::try_from(row.ok_or(AppError::NotFound)?)?;
    let (action, detail) = match duration {
        Some(d) => ("timeout", Some(d.as_str())),
        None => ("timeout_clear", None),
    };
    log_action(&mut tx, id, user, Some(target), action, detail).await?;
    tx.commit().await?;
    let event = ServerEvent::GuildMemberUpdate {
        guild_id: id,
        user_id: target,
        role: member.role,
        timeout_until: member.timeout_until,
    };
    state.hub.publish(id, &event, None);
    Ok(member)
}

/// Uma linha no registro de moderação, na mesma transação da ação.
pub(super) async fn log_action(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    guild: GuildId,
    actor: UserId,
    target: Option<UserId>,
    action: &str,
    detail: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO moderation_log (id, guild_id, actor_id, target_id, action, detail)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(guild.0)
    .bind(actor.0)
    .bind(target.map(|t| t.0))
    .bind(action)
    .bind(detail)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// `DELETE /guilds/{id}/members/@me`: sai do servidor. O dono não sai; ele apaga o servidor.
pub async fn leave(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
) -> AppResult<StatusCode> {
    if guild_member(&state.db, id, user).await?.is_owner() {
        return Err(AppError::Forbidden("o dono não pode sair do servidor; apague-o"));
    }
    sqlx::query("DELETE FROM guild_members WHERE guild_id = $1 AND user_id = $2")
        .bind(id.0)
        .bind(user.0)
        .execute(&state.db)
        .await?;
    member_removed(&state, id, user, false).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /guilds/{id}/members/{user}`: expulsa. Passa por `can(Kick)`; um convite novo traz a
/// pessoa de volta como membro comum.
pub async fn kick(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((id, target)): Path<(GuildId, UserId)>,
) -> AppResult<StatusCode> {
    let access = guild_member(&state.db, id, user).await?;
    let target_role = guild_member(&state.db, id, target).await?.role;
    access.require(Action::Kick, Target::User(target, target_role))?;
    let mut tx = state.db.begin().await?;
    let gone = sqlx::query("DELETE FROM guild_members WHERE guild_id = $1 AND user_id = $2")
        .bind(id.0)
        .bind(target.0)
        .execute(&mut *tx)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    log_action(&mut tx, id, user, Some(target), "kick", None).await?;
    tx.commit().await?;
    member_removed(&state, id, target, true).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Tira a pessoa do hub e da voz e avisa o servidor. Quem foi expulso recebe o aviso antes de
/// sair do hub, para o app dele tirar o servidor da lista; quem saiu pelo botão, não.
///
/// Tira da sala do Nexus em toda saída (botão ou expulsão): sem isso, quem sai pelo botão continua
/// na sala, ouvindo e falando, invisível e sem ninguém poder removê-lo.
async fn member_removed(state: &AppState, guild: GuildId, user: UserId, kicked: bool) {
    let event = ServerEvent::GuildMemberRemove { guild_id: guild, user_id: user };
    if kicked {
        state.hub.publish(guild, &event, None);
        state.hub.remove_member(guild, user);
    } else {
        state.hub.remove_member(guild, user);
        state.hub.publish(guild, &event, None);
    }
    super::voice::remove_from_guild_rooms(state, guild, user).await;
    super::voice::publish_voice(state, state.voice_states.remove_member(guild, user));
}

#[derive(sqlx::FromRow)]
struct InviteRow {
    code: String,
    guild_id: Uuid,
    expires_at: DateTime<Utc>,
    max_uses: Option<i32>,
    uses: i32,
    note: Option<String>,
    revoked: bool,
}

const INVITE_COLUMNS: &str =
    "code, guild_id, expires_at, max_uses, uses, note, revoked_at IS NOT NULL AS revoked";

impl From<InviteRow> for Invite {
    fn from(row: InviteRow) -> Self {
        Self {
            code: row.code,
            guild_id: GuildId(row.guild_id),
            expires_at: row.expires_at,
            max_uses: row.max_uses.and_then(|n| u32::try_from(n).ok()),
            uses: u32::try_from(row.uses).unwrap_or(0),
            note: row.note,
            revoked: row.revoked,
        }
    }
}

/// `POST /guilds/{id}/invites`: gera um convite com prazo e, se pedir, limite de entradas. Só o
/// dono e os moderadores.
pub async fn create_invite(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
    Json(req): Json<CreateInviteRequest>,
) -> AppResult<(StatusCode, Json<Invite>)> {
    guild_member(&state.db, id, user).await?.require_inviter()?;
    validate_max_uses(req.max_uses).map_err(AppError::Validation)?;
    let note = clean_invite_note(req.note.as_deref()).map_err(AppError::Validation)?;
    state.limits.invite_create.check(user)?;
    // Já validado: no máximo 100.
    let max_uses = req.max_uses.map(|n| i32::try_from(n).unwrap_or(i32::MAX));
    for _ in 0..3 {
        // Sem linha de volta: o código colidiu com outro convite; tenta de novo.
        let inserted: Option<InviteRow> = sqlx::query_as(&format!(
            "INSERT INTO guild_invites (code, guild_id, created_by, expires_at, max_uses, note)
             VALUES ($1, $2, $3, now() + make_interval(secs => $4), $5, $6)
             ON CONFLICT DO NOTHING
             RETURNING {INVITE_COLUMNS}",
        ))
        .bind(invite_code())
        .bind(id.0)
        .bind(user.0)
        .bind(f64::from(req.expires_in.seconds()))
        .bind(max_uses)
        .bind(&note)
        .fetch_optional(&state.db)
        .await?;
        if let Some(row) = inserted {
            return Ok((StatusCode::CREATED, Json(row.into())));
        }
    }
    Err(anyhow::anyhow!("não consegui gerar um código de convite único").into())
}

/// `GET /guilds/{id}/invites`: o histórico dos convites do servidor, com os que venceram há menos
/// de 30 dias (o expurgo apaga os mais velhos). Primeiro os que ainda dão entrada, do que vence
/// antes ao último; depois os outros, do que venceu por último ao mais antigo. Só o dono e os
/// moderadores.
pub async fn list_invites(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<GuildId>,
) -> AppResult<Json<Vec<Invite>>> {
    guild_member(&state.db, id, user).await?.require_inviter()?;
    let rows: Vec<InviteRow> = sqlx::query_as(&format!(
        "SELECT {INVITE_COLUMNS} FROM (
             SELECT *, expires_at > now() AND (max_uses IS NULL OR uses < max_uses) AS active
             FROM guild_invites WHERE guild_id = $1
         ) i
         ORDER BY active DESC,
                  CASE WHEN active THEN expires_at END,
                  expires_at DESC
         LIMIT 200",
    ))
    .bind(id.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(Invite::from).collect()))
}

/// `DELETE /guilds/{id}/invites/{code}`: revoga um convite deste servidor, de quem quer que o tenha
/// gerado. Ele vence na hora e fica no histórico. Só o dono e os moderadores; código de outro
/// servidor, inexistente ou já revogado: 404.
pub async fn revoke_invite(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((id, code)): Path<(GuildId, String)>,
) -> AppResult<StatusCode> {
    guild_member(&state.db, id, user).await?.require_inviter()?;
    let revoked = sqlx::query(
        "UPDATE guild_invites SET revoked_at = now(), expires_at = LEAST(expires_at, now())
         WHERE guild_id = $1 AND code = $2 AND revoked_at IS NULL",
    )
    .bind(id.0)
    .bind(&code)
    .execute(&state.db)
    .await?
    .rows_affected();
    if revoked == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /invites/{code}`: entra no servidor de um convite gerado. Quem já é
/// membro recebe o mesmo 200 e não gasta entrada. Convite gerado vencido, esgotado ou inexistente:
/// 404.
pub async fn join(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(code): Path<String>,
) -> AppResult<Json<Guild>> {
    let mut tx = state.db.begin().await?;
    // Trava o convite até o fim da transação: duas entradas ao mesmo tempo num convite de uso
    // único não passam as duas (a segunda relê a linha e já não acha entrada sobrando).
    let guild_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT guild_id FROM guild_invites
         WHERE code = $1 AND expires_at > now() AND (max_uses IS NULL OR uses < max_uses)
         FOR UPDATE",
    )
    .bind(&code)
    .fetch_optional(&mut *tx)
    .await?;
    let guild_id = guild_id.ok_or(AppError::NotFound)?;
    let row: GuildRow =
        sqlx::query_as(&format!("SELECT {GUILD_COLUMNS} FROM guilds WHERE id = $1"))
            .bind(guild_id)
            .fetch_one(&mut *tx)
            .await?;
    let guild = Guild::from(row);
    let added = sqlx::query(
        "INSERT INTO guild_members (guild_id, user_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(guild.id.0)
    .bind(user.0)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if added {
        sqlx::query("UPDATE guild_invites SET uses = uses + 1 WHERE code = $1")
            .bind(&code)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    // Quem já era membro não aparece de novo na lista dos outros.
    if added && let Some(me) = super::users::find_user(&state.db, user).await? {
        let member = Member { user: me, is_owner: false, role: Role::Member, timeout_until: None };
        state.hub.publish(
            guild.id,
            &ServerEvent::GuildMemberAdd { guild_id: guild.id, member },
            None,
        );
    }
    Ok(Json(guild))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_codes_use_the_unambiguous_alphabet() {
        let code = invite_code();
        assert_eq!(code.len(), INVITE_LEN);
        assert!(code.bytes().all(|b| INVITE_ALPHABET.contains(&b)));
        assert_ne!(invite_code(), code, "dois códigos seguidos iguais é improvável");
    }

    #[test]
    fn guild_name_is_trimmed_and_validated() {
        assert_eq!(clean_name("  Amigos  ").unwrap(), "Amigos");
        assert!(matches!(clean_name("   "), Err(AppError::Validation(_))));
    }

    #[test]
    fn guild_row_becomes_a_guild() {
        let row = GuildRow {
            id: Uuid::from_u128(1),
            name: "Amigos".into(),
            owner_id: Uuid::from_u128(2),
            mods_can_kick: true,
            mods_can_timeout: false,
            mods_can_remove_from_voice: false,
            mods_can_restrict_channels: true,
            mods_can_manage_sounds: false,
        };
        let guild = Guild::from(row);
        assert_eq!(guild.id, GuildId(Uuid::from_u128(1)));
        assert_eq!(guild.owner_id, UserId(Uuid::from_u128(2)));
        assert_eq!((guild.name.as_str(), guild.invite_code.as_str()), ("Amigos", ""));
        assert!(guild.moderation.kick && guild.moderation.restrict_channels);
        assert!(!guild.moderation.timeout && !guild.moderation.remove_from_voice);
    }

    #[test]
    fn default_channels_are_one_text_and_one_voice() {
        let kinds: Vec<_> = DEFAULT_CHANNELS.iter().map(|(_, k)| *k).collect();
        assert_eq!(kinds, [ChannelKind::Text, ChannelKind::Voice]);
    }
}
