//! Quem pode ver e mexer em um servidor ou canal.
//!
//! Toda rota de servidor, canal ou mensagem passa por aqui; o WebSocket (`SUBSCRIBE`) e o token
//! de voz da Fase 2 também vão passar. Quem não é membro recebe `NotFound`, e não `Forbidden`,
//! para não revelar que o servidor ou canal existe.

use chrono::{DateTime, Utc};
use proto::{
    Channel, ChannelId, ChannelKind, ChannelRestriction, GuildId, Moderation, RestrictionTarget,
    Role, UserId,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

/// Prova de que o usuário é membro do servidor, com o cargo dele e os interruptores do dono.
#[derive(Debug, Clone, Copy)]
pub struct GuildAccess {
    pub guild_id: GuildId,
    pub owner_id: UserId,
    pub user_id: UserId,
    pub role: Role,
    pub moderation: Moderation,
    /// Fim do timeout do usuário, só enquanto ele vale (conferido com o `now()` do Postgres).
    pub timeout_until: Option<DateTime<Utc>>,
}

/// Ações de moderação, cada uma com o seu interruptor para os moderadores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Kick,
    Timeout,
    RemoveFromVoice,
    RestrictChannels,
}

/// Sobre quem a ação recai: uma pessoa (com o cargo dela) ou um cargo inteiro (restrições de
/// canal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    User(UserId, Role),
    Role(Role),
}

impl GuildAccess {
    pub fn is_owner(&self) -> bool {
        self.owner_id == self.user_id
    }

    /// Só o dono passa; os outros membros recebem `Forbidden`.
    pub fn require_owner(&self) -> AppResult<()> {
        if self.is_owner() {
            Ok(())
        } else {
            Err(AppError::Forbidden("só o dono do servidor pode fazer isso"))
        }
    }

    /// Só o dono e os moderadores geram convites.
    pub fn require_inviter(&self) -> AppResult<()> {
        if self.is_owner() || self.role == Role::Moderator {
            Ok(())
        } else {
            Err(AppError::Forbidden("só o dono e os moderadores geram convites"))
        }
    }

    /// Renomeia e apaga um som do quadro de áudios quem o adicionou, o dono e, com o interruptor
    /// ligado, os moderadores.
    pub fn require_sound_manager(&self, created_by: Option<UserId>) -> AppResult<()> {
        let moderator = self.role == Role::Moderator && self.moderation.manage_sounds;
        if self.is_owner() || moderator || created_by == Some(self.user_id) {
            Ok(())
        } else {
            Err(AppError::Forbidden("só quem adicionou o som ou quem modera pode mudá-lo"))
        }
    }

    /// Quem pode fazer o quê, num lugar só. Ninguém age sobre si mesmo nem sobre o dono; o dono
    /// age sobre todos os outros; um moderador age só sobre membros comuns (ou o cargo de
    /// membro), e só se o dono ligou o interruptor daquela ação.
    pub fn can(&self, action: Action, target: Target) -> bool {
        if let Target::User(user, _) = target
            && (user == self.user_id || user == self.owner_id)
        {
            return false;
        }
        if self.is_owner() {
            return true;
        }
        let target_role = match target {
            Target::User(_, role) | Target::Role(role) => role,
        };
        let allowed = match action {
            Action::Kick => self.moderation.kick,
            Action::Timeout => self.moderation.timeout,
            Action::RemoveFromVoice => self.moderation.remove_from_voice,
            Action::RestrictChannels => self.moderation.restrict_channels,
        };
        self.role == Role::Moderator && target_role == Role::Member && allowed
    }

    /// Recusa quem está de timeout: ele lê, mas não escreve nem entra na voz.
    pub fn require_not_timed_out(&self) -> AppResult<()> {
        match self.timeout_until {
            Some(until) => Err(AppError::TimedOut(until)),
            None => Ok(()),
        }
    }

    /// O que o usuário pode num canal com estas restrições. Vale a soma: basta o cargo ou a
    /// própria pessoa estar restrita. O dono nunca é restringido.
    pub fn rights(&self, restrictions: &[ChannelRestriction]) -> ChannelRights {
        let mine = || {
            restrictions.iter().filter(|r| {
                !self.is_owner()
                    && match r.target {
                        RestrictionTarget::Role(role) => role == self.role,
                        RestrictionTarget::User(user) => user == self.user_id,
                    }
            })
        };
        ChannelRights {
            can_send: !mine().any(|r| r.deny_send),
            can_modify: !mine().any(|r| r.deny_modify),
        }
    }

    /// Como [`Self::can`], com o `Forbidden` para a rota devolver.
    pub fn require(&self, action: Action, target: Target) -> AppResult<()> {
        if self.can(action, target) {
            Ok(())
        } else {
            Err(AppError::Forbidden("você não tem permissão para isso"))
        }
    }
}

/// O que alguém pode fazer num canal de texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelRights {
    pub can_send: bool,
    /// Editar e apagar as próprias mensagens. Nenhuma rota usa ainda: a edição é spec própria.
    pub can_modify: bool,
}

/// As colunas de `guilds` e `guild_members` que viram um [`GuildAccess`].
#[derive(sqlx::FromRow)]
struct AccessRow {
    owner_id: Uuid,
    role: String,
    mods_can_kick: bool,
    mods_can_timeout: bool,
    mods_can_remove_from_voice: bool,
    mods_can_restrict_channels: bool,
    mods_can_manage_sounds: bool,
    timeout_until: Option<DateTime<Utc>>,
}

/// O `SELECT` dessas colunas nas consultas de acesso (`g` é `guilds`, `m` é `guild_members`).
const ACCESS_COLUMNS: &str = "g.owner_id, m.role, g.mods_can_kick, g.mods_can_timeout, \
     g.mods_can_remove_from_voice, g.mods_can_restrict_channels, g.mods_can_manage_sounds, \
     CASE WHEN m.timeout_until > now() THEN m.timeout_until END AS timeout_until";

impl AccessRow {
    fn into_access(self, guild: GuildId, user: UserId) -> AppResult<GuildAccess> {
        let role = Role::parse(&self.role)
            .ok_or_else(|| anyhow::anyhow!("guild_members.role desconhecido: {}", self.role))?;
        Ok(GuildAccess {
            guild_id: guild,
            owner_id: UserId(self.owner_id),
            user_id: user,
            role,
            moderation: Moderation {
                kick: self.mods_can_kick,
                timeout: self.mods_can_timeout,
                remove_from_voice: self.mods_can_remove_from_voice,
                restrict_channels: self.mods_can_restrict_channels,
                manage_sounds: self.mods_can_manage_sounds,
            },
            timeout_until: self.timeout_until,
        })
    }
}

/// Prova de que o usuário é membro do servidor dono do canal.
#[derive(Debug, Clone)]
pub struct ChannelAccess {
    pub channel: Channel,
    pub guild: GuildAccess,
}

/// Exige que `user` seja membro de `guild`.
pub async fn guild_member(db: &PgPool, guild: GuildId, user: UserId) -> AppResult<GuildAccess> {
    let row: Option<AccessRow> = sqlx::query_as(&format!(
        "SELECT {ACCESS_COLUMNS} FROM guilds g
         JOIN guild_members m ON m.guild_id = g.id AND m.user_id = $2
         WHERE g.id = $1"
    ))
    .bind(guild.0)
    .bind(user.0)
    .fetch_optional(db)
    .await?;
    let row = row.ok_or(AppError::NotFound)?;
    tracing::Span::current().record("guild", tracing::field::display(guild));
    row.into_access(guild, user)
}

#[derive(sqlx::FromRow)]
pub struct ChannelRow {
    pub id: Uuid,
    pub guild_id: Uuid,
    pub name: String,
    pub kind: String,
    pub position: i32,
}

impl TryFrom<ChannelRow> for Channel {
    type Error = AppError;

    fn try_from(row: ChannelRow) -> AppResult<Self> {
        let kind = ChannelKind::parse(&row.kind)
            .ok_or_else(|| anyhow::anyhow!("channels.kind desconhecido: {}", row.kind))?;
        Ok(Self {
            id: ChannelId(row.id),
            guild_id: GuildId(row.guild_id),
            name: row.name,
            kind,
            position: row.position,
            can_send: true,
            can_modify: true,
        })
    }
}

#[derive(sqlx::FromRow)]
struct ChannelAccessRow {
    #[sqlx(flatten)]
    channel: ChannelRow,
    #[sqlx(flatten)]
    access: AccessRow,
}

/// Exige que `user` seja membro do servidor do canal.
pub async fn channel_member(
    db: &PgPool,
    channel: ChannelId,
    user: UserId,
) -> AppResult<ChannelAccess> {
    let row: Option<ChannelAccessRow> = sqlx::query_as(&format!(
        "SELECT c.id, c.guild_id, c.name, c.kind, c.position, {ACCESS_COLUMNS}
         FROM channels c
         JOIN guilds g ON g.id = c.guild_id
         JOIN guild_members m ON m.guild_id = c.guild_id AND m.user_id = $2
         WHERE c.id = $1"
    ))
    .bind(channel.0)
    .bind(user.0)
    .fetch_optional(db)
    .await?;
    let row = row.ok_or(AppError::NotFound)?;
    tracing::Span::current()
        .record("guild", tracing::field::display(row.channel.guild_id))
        .record("channel", tracing::field::display(channel));
    let guild = row.access.into_access(GuildId(row.channel.guild_id), user)?;
    Ok(ChannelAccess { channel: row.channel.try_into()?, guild })
}

/// Onde fica um canal de mensagens: num servidor (com o acesso do membro) ou numa conversa
/// privada (com a outra pessoa).
#[derive(Debug, Clone)]
pub enum MessagePlace {
    Guild(ChannelAccess),
    Dm { other: UserId },
}

/// Exige que `user` seja membro do servidor do canal ou participante da conversa privada.
/// O tipo do canal (texto ou voz) fica com quem chama.
pub async fn message_place(
    db: &PgPool,
    channel: ChannelId,
    user: UserId,
) -> AppResult<MessagePlace> {
    match channel_member(db, channel, user).await {
        Ok(access) => Ok(MessagePlace::Guild(access)),
        Err(AppError::NotFound) => {
            let other: Option<Uuid> = sqlx::query_scalar(
                "SELECT CASE WHEN user_low = $2 THEN user_high ELSE user_low END
                 FROM dm_channels WHERE channel_id = $1 AND $2 IN (user_low, user_high)",
            )
            .bind(channel.0)
            .bind(user.0)
            .fetch_optional(db)
            .await?;
            let other = other.ok_or(AppError::NotFound)?;
            tracing::Span::current().record("channel", tracing::field::display(channel));
            Ok(MessagePlace::Dm { other: UserId(other) })
        }
        Err(err) => Err(err),
    }
}

/// Quem vê o perfil de `$1`: a própria pessoa, quem tem um servidor em comum, os amigos, quem
/// recebeu um pedido de amizade dela (o contrário não vale, senão um pedido abriria o perfil de
/// qualquer um) e quem já conversou com ela em particular.
const WHO_SEES: &str = "SELECT $1::uuid AS id
    UNION SELECT b.user_id FROM guild_members a JOIN guild_members b ON b.guild_id = a.guild_id
        WHERE a.user_id = $1
    UNION SELECT addressee_id FROM friendships WHERE requester_id = $1
    UNION SELECT requester_id FROM friendships WHERE addressee_id = $1 AND accepted
    UNION SELECT CASE WHEN user_low = $1 THEN user_high ELSE user_low END
        FROM dm_channels WHERE $1 IN (user_low, user_high)";

/// Todos que veem o perfil de `user`, inclusive ele.
pub async fn who_sees(db: &PgPool, user: UserId) -> sqlx::Result<Vec<UserId>> {
    let ids: Vec<Uuid> = sqlx::query_scalar(WHO_SEES).bind(user.0).fetch_all(db).await?;
    Ok(ids.into_iter().map(UserId).collect())
}

/// Exige que `viewer` veja o perfil de `user`; para quem não vê, ele não existe.
pub async fn require_visible(db: &PgPool, user: UserId, viewer: UserId) -> AppResult<()> {
    let visible: bool =
        sqlx::query_scalar(&format!("SELECT EXISTS (SELECT 1 FROM ({WHO_SEES}) s WHERE id = $2)"))
            .bind(user.0)
            .bind(viewer.0)
            .fetch_one(db)
            .await?;
    if visible { Ok(()) } else { Err(AppError::NotFound) }
}

#[derive(sqlx::FromRow)]
struct RestrictionRow {
    channel_id: Uuid,
    target_role: Option<String>,
    target_user: Option<Uuid>,
    deny_send: bool,
    deny_modify: bool,
}

impl TryFrom<RestrictionRow> for (ChannelId, ChannelRestriction) {
    type Error = AppError;

    fn try_from(row: RestrictionRow) -> AppResult<Self> {
        let target = match (row.target_role, row.target_user) {
            (Some(role), None) => RestrictionTarget::Role(
                Role::parse(&role)
                    .ok_or_else(|| anyhow::anyhow!("target_role desconhecido: {role}"))?,
            ),
            (None, Some(user)) => RestrictionTarget::User(UserId(user)),
            _ => return Err(anyhow::anyhow!("restrição sem alvo ou com dois").into()),
        };
        let restriction =
            ChannelRestriction { target, deny_send: row.deny_send, deny_modify: row.deny_modify };
        Ok((ChannelId(row.channel_id), restriction))
    }
}

/// As restrições dos canais de `guild`, ou só as de `channel`.
pub async fn restrictions(
    db: &PgPool,
    guild: GuildId,
    channel: Option<ChannelId>,
) -> AppResult<Vec<(ChannelId, ChannelRestriction)>> {
    let rows: Vec<RestrictionRow> = sqlx::query_as(
        "SELECT r.channel_id, r.target_role, r.target_user, r.deny_send, r.deny_modify
         FROM channel_restrictions r JOIN channels c ON c.id = r.channel_id
         WHERE c.guild_id = $1 AND ($2::uuid IS NULL OR r.channel_id = $2)
         ORDER BY r.target_role NULLS LAST, r.target_user",
    )
    .bind(guild.0)
    .bind(channel.map(|c| c.0))
    .fetch_all(db)
    .await?;
    rows.into_iter().map(TryInto::try_into).collect()
}

/// O que o usuário pode no canal, conferido agora no banco.
pub async fn channel_rights(db: &PgPool, access: &ChannelAccess) -> AppResult<ChannelRights> {
    let list = restrictions(db, access.guild.guild_id, Some(access.channel.id)).await?;
    let list: Vec<ChannelRestriction> = list.into_iter().map(|(_, r)| r).collect();
    Ok(access.guild.rights(&list))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn access(owner: u128, user: u128) -> GuildAccess {
        GuildAccess {
            guild_id: GuildId(Uuid::from_u128(1)),
            owner_id: UserId(Uuid::from_u128(owner)),
            user_id: UserId(Uuid::from_u128(user)),
            role: Role::Member,
            moderation: Moderation::default(),
            timeout_until: None,
        }
    }

    #[test]
    fn only_owner_and_moderators_invite() {
        assert!(access(1, 1).require_inviter().is_ok(), "dono");
        let moderator = GuildAccess { role: Role::Moderator, ..access(1, 2) };
        assert!(moderator.require_inviter().is_ok(), "moderador");
        assert!(matches!(access(1, 3).require_inviter(), Err(AppError::Forbidden(_))), "membro");
    }

    const OWNER: u128 = 1;
    const MOD: u128 = 2;
    const OTHER_MOD: u128 = 3;
    const MEMBER: u128 = 4;
    const OTHER_MEMBER: u128 = 5;

    fn who(user: u128, role: Role, moderation: Moderation) -> GuildAccess {
        GuildAccess { role, moderation, ..access(OWNER, user) }
    }

    fn user(id: u128, role: Role) -> Target {
        Target::User(UserId(Uuid::from_u128(id)), role)
    }

    const ACTIONS: [Action; 4] =
        [Action::Kick, Action::Timeout, Action::RemoveFromVoice, Action::RestrictChannels];

    const ALL: Moderation = Moderation {
        kick: true,
        timeout: true,
        remove_from_voice: true,
        restrict_channels: true,
        manage_sounds: true,
    };

    /// Só o interruptor de `action` ligado.
    fn only(action: Action) -> Moderation {
        Moderation {
            kick: action == Action::Kick,
            timeout: action == Action::Timeout,
            remove_from_voice: action == Action::RemoveFromVoice,
            restrict_channels: action == Action::RestrictChannels,
            manage_sounds: false,
        }
    }

    #[test]
    fn owner_acts_on_everyone_but_himself() {
        let owner = who(OWNER, Role::Member, Moderation::default());
        for action in ACTIONS {
            assert!(owner.can(action, user(MOD, Role::Moderator)), "{action:?}");
            assert!(owner.can(action, user(MEMBER, Role::Member)), "{action:?}");
            assert!(owner.can(action, Target::Role(Role::Moderator)), "{action:?}");
            assert!(owner.can(action, Target::Role(Role::Member)), "{action:?}");
            assert!(!owner.can(action, user(OWNER, Role::Member)), "{action:?}");
        }
    }

    #[test]
    fn moderator_needs_the_switch_of_that_action() {
        for action in ACTIONS {
            let off = who(MOD, Role::Moderator, Moderation::default());
            assert!(!off.can(action, user(MEMBER, Role::Member)), "desligado: {action:?}");
            let on = who(MOD, Role::Moderator, only(action));
            assert!(on.can(action, user(MEMBER, Role::Member)), "ligado: {action:?}");
            assert!(on.can(action, Target::Role(Role::Member)), "cargo de membro: {action:?}");
            for other in ACTIONS.into_iter().filter(|a| *a != action) {
                assert!(!on.can(other, user(MEMBER, Role::Member)), "{action:?} liga {other:?}");
            }
        }
    }

    #[test]
    fn moderator_never_acts_on_owner_moderators_or_himself() {
        let moderator = who(MOD, Role::Moderator, ALL);
        for action in ACTIONS {
            assert!(!moderator.can(action, user(OWNER, Role::Member)), "dono: {action:?}");
            assert!(!moderator.can(action, user(OTHER_MOD, Role::Moderator)), "{action:?}");
            assert!(!moderator.can(action, Target::Role(Role::Moderator)), "{action:?}");
            assert!(!moderator.can(action, user(MOD, Role::Moderator)), "si mesmo: {action:?}");
        }
    }

    #[test]
    fn members_never_moderate_even_with_every_switch_on() {
        let member = who(MEMBER, Role::Member, ALL);
        for action in ACTIONS {
            assert!(!member.can(action, user(OTHER_MEMBER, Role::Member)), "{action:?}");
            assert!(!member.can(action, Target::Role(Role::Member)), "{action:?}");
            assert!(member.require(action, Target::Role(Role::Member)).is_err());
        }
    }

    #[test]
    fn only_the_owner_passes_require_owner() {
        assert!(access(7, 7).is_owner());
        assert!(access(7, 7).require_owner().is_ok());
        assert!(!access(7, 8).is_owner());
        let err = access(7, 8).require_owner().unwrap_err();
        assert!(matches!(err, AppError::Forbidden(_)));
    }

    #[test]
    fn timeout_blocks_until_its_end() {
        assert!(access(7, 8).require_not_timed_out().is_ok());
        let until = DateTime::from_timestamp(1_780_000_000, 0).unwrap();
        let err = GuildAccess { timeout_until: Some(until), ..access(7, 8) }
            .require_not_timed_out()
            .unwrap_err();
        assert!(matches!(err, AppError::TimedOut(t) if t == until));
    }

    fn deny(target: RestrictionTarget, send: bool, modify: bool) -> ChannelRestriction {
        ChannelRestriction { target, deny_send: send, deny_modify: modify }
    }

    fn uid(id: u128) -> RestrictionTarget {
        RestrictionTarget::User(UserId(Uuid::from_u128(id)))
    }

    const FREE: ChannelRights = ChannelRights { can_send: true, can_modify: true };

    #[test]
    fn restriction_of_the_role_or_of_the_person_counts() {
        let member = who(MEMBER, Role::Member, Moderation::default());
        let moderator = who(MOD, Role::Moderator, Moderation::default());
        let role = [deny(RestrictionTarget::Role(Role::Member), true, false)];
        assert_eq!(member.rights(&role), ChannelRights { can_send: false, can_modify: true });
        assert_eq!(moderator.rights(&role), FREE, "o cargo de membro não pega o moderador");

        let person = [deny(uid(MEMBER), false, true)];
        assert_eq!(member.rights(&person), ChannelRights { can_send: true, can_modify: false });
        assert_eq!(who(OTHER_MEMBER, Role::Member, ALL).rights(&person), FREE, "outra pessoa");

        // A soma: o cargo tira escrever, a pessoa tira modificar.
        let both = [role[0], person[0]];
        let none = ChannelRights { can_send: false, can_modify: false };
        assert_eq!(member.rights(&both), none);
        let mods = [deny(RestrictionTarget::Role(Role::Moderator), true, true)];
        assert_eq!(moderator.rights(&mods), none);
        assert_eq!(member.rights(&[]), FREE);
    }

    #[test]
    fn the_owner_is_never_restricted() {
        let owner = who(OWNER, Role::Member, Moderation::default());
        let all = [
            deny(RestrictionTarget::Role(Role::Member), true, true),
            deny(RestrictionTarget::Role(Role::Moderator), true, true),
            deny(uid(OWNER), true, true),
        ];
        assert_eq!(owner.rights(&all), FREE);
    }

    #[test]
    fn restriction_rows_need_exactly_one_target() {
        let row = |role: Option<&str>, user: Option<u128>| RestrictionRow {
            channel_id: Uuid::from_u128(10),
            target_role: role.map(Into::into),
            target_user: user.map(Uuid::from_u128),
            deny_send: true,
            deny_modify: false,
        };
        let (channel, r) =
            <(ChannelId, ChannelRestriction)>::try_from(row(Some("moderator"), None)).unwrap();
        assert_eq!(channel, ChannelId(Uuid::from_u128(10)));
        assert_eq!(r, deny(RestrictionTarget::Role(Role::Moderator), true, false));
        let (_, r) = <(ChannelId, ChannelRestriction)>::try_from(row(None, Some(4))).unwrap();
        assert_eq!(r.target, uid(4));
        for bad in [row(None, None), row(Some("member"), Some(4)), row(Some("dono"), None)] {
            assert!(<(ChannelId, ChannelRestriction)>::try_from(bad).is_err());
        }
    }

    fn row(kind: &str) -> ChannelRow {
        ChannelRow {
            id: Uuid::from_u128(10),
            guild_id: Uuid::from_u128(1),
            name: "geral".into(),
            kind: kind.into(),
            position: 3,
        }
    }

    #[test]
    fn channel_row_becomes_a_channel() {
        let channel = Channel::try_from(row("voice")).unwrap();
        assert_eq!(channel.id, ChannelId(Uuid::from_u128(10)));
        assert_eq!(channel.guild_id, GuildId(Uuid::from_u128(1)));
        assert_eq!(channel.name, "geral");
        assert_eq!(channel.kind, ChannelKind::Voice);
        assert_eq!(channel.position, 3);
        assert_eq!(Channel::try_from(row("text")).unwrap().kind, ChannelKind::Text);
    }

    #[test]
    fn unknown_channel_kind_is_an_internal_error() {
        let err = Channel::try_from(row("video")).unwrap_err();
        assert!(matches!(err, AppError::Internal(_)));
    }
}
