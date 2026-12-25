//! Servidores (guilds), membros, canais e convites: corpos de REST e regras de validação.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{ChannelId, GuildId, User, UserId};

/// Servidor como os membros o veem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guild {
    pub id: GuildId,
    pub name: String,
    pub owner_id: UserId,
    /// Aposentado na 0.9.0 e sempre vazio: para entrar, só um convite gerado
    /// (`POST /guilds/{id}/invites`). Fica no JSON porque os apps antigos exigem o campo.
    #[serde(default)]
    pub invite_code: String,
    /// O que os moderadores deste servidor podem fazer. Ausente num servidor antigo: nada.
    #[serde(default)]
    pub moderation: Moderation,
}

/// Os interruptores do dono: cada ação de moderação que os moderadores podem fazer. Todos
/// começam desligados.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moderation {
    pub kick: bool,
    pub timeout: bool,
    pub remove_from_voice: bool,
    pub restrict_channels: bool,
    /// Renomear e apagar os sons dos outros no quadro de áudios. Ausente num servidor antigo: não.
    #[serde(default)]
    pub manage_sounds: bool,
}

/// `PATCH /guilds/{id}/moderation`: só os interruptores enviados mudam.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateModerationRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kick: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_from_voice: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restrict_channels: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manage_sounds: Option<bool>,
}

/// Cargo de um membro. O dono não é um cargo: é o `owner_id` do servidor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Member,
    Moderator,
}

impl Role {
    /// Valor da coluna `guild_members.role`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Moderator => "moderator",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "member" => Some(Self::Member),
            "moderator" => Some(Self::Moderator),
            _ => None,
        }
    }
}

/// `PUT /guilds/{id}/members/{user}/role`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetRoleRequest {
    pub role: Role,
}

/// `PUT /guilds/{id}/owner`: passa o servidor para outro membro.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferOwnershipRequest {
    pub user_id: UserId,
}

/// Prazos de timeout que o app oferece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeoutDuration {
    #[serde(rename = "5m")]
    FiveMinutes,
    #[serde(rename = "1h")]
    OneHour,
    #[serde(rename = "1d")]
    OneDay,
    #[serde(rename = "1w")]
    OneWeek,
}

impl TimeoutDuration {
    pub fn seconds(self) -> u32 {
        match self {
            Self::FiveMinutes => 5 * 60,
            Self::OneHour => 60 * 60,
            Self::OneDay => 24 * 60 * 60,
            Self::OneWeek => 7 * 24 * 60 * 60,
        }
    }

    /// Valor no JSON e no registro de moderação.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FiveMinutes => "5m",
            Self::OneHour => "1h",
            Self::OneDay => "1d",
            Self::OneWeek => "1w",
        }
    }
}

/// `PUT /guilds/{id}/members/{user}/timeout`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeoutRequest {
    pub duration: TimeoutDuration,
}

/// Por quanto tempo vale um convite gerado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InviteDuration {
    #[serde(rename = "30m")]
    ThirtyMinutes,
    #[serde(rename = "1h")]
    OneHour,
    #[serde(rename = "1d")]
    OneDay,
    #[serde(rename = "7d")]
    SevenDays,
}

impl InviteDuration {
    pub const ALL: [Self; 4] = [Self::ThirtyMinutes, Self::OneHour, Self::OneDay, Self::SevenDays];

    pub fn seconds(self) -> u32 {
        match self {
            Self::ThirtyMinutes => 30 * 60,
            Self::OneHour => 60 * 60,
            Self::OneDay => 24 * 60 * 60,
            Self::SevenDays => 7 * 24 * 60 * 60,
        }
    }
}

/// O máximo de entradas de um convite gerado.
pub const INVITE_MAX_USES: u32 = 100;

/// O máximo de caracteres da observação de um convite.
pub const INVITE_NOTE_MAX: usize = 100;

/// `POST /guilds/{id}/invites`. `max_uses` nulo é sem limite de entradas; `note` é o contexto que
/// quem gera escreve (para quem é, por exemplo).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateInviteRequest {
    pub expires_in: InviteDuration,
    #[serde(default)]
    pub max_uses: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl CreateInviteRequest {
    /// Uso único: uma entrada, e vence em 7 dias se ninguém usar.
    pub fn single_use() -> Self {
        Self { expires_in: InviteDuration::SevenDays, max_uses: Some(1), note: None }
    }
}

/// A observação sem espaços nas pontas; vazia vira `None`.
pub fn clean_invite_note(note: Option<&str>) -> Result<Option<String>, &'static str> {
    let note = note.map(str::trim).filter(|n| !n.is_empty());
    match note {
        Some(n) if n.chars().count() > INVITE_NOTE_MAX => {
            Err("a observação do convite pode ter no máximo 100 caracteres")
        }
        _ => Ok(note.map(str::to_owned)),
    }
}

pub fn validate_max_uses(max_uses: Option<u32>) -> Result<(), &'static str> {
    match max_uses {
        Some(n) if !(1..=INVITE_MAX_USES).contains(&n) => {
            Err("um convite vale de 1 a 100 entradas, ou sem limite")
        }
        _ => Ok(()),
    }
}

/// Um convite gerado pelo dono ou por um moderador.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub code: String,
    pub guild_id: GuildId,
    pub expires_at: DateTime<Utc>,
    /// Nulo: sem limite de entradas até vencer.
    pub max_uses: Option<u32>,
    pub uses: u32,
    #[serde(default)]
    pub note: Option<String>,
    /// Revogado antes de vencer; o `expires_at` é a hora em que foi revogado.
    #[serde(default)]
    pub revoked: bool,
}

impl Invite {
    /// Ainda dá entrada em `now`.
    pub fn active(&self, now: DateTime<Utc>) -> bool {
        self.expires_at > now && self.max_uses.is_none_or(|max| self.uses < max)
    }

    /// Quantas entradas sobram; `None` é sem limite.
    pub fn remaining(&self) -> Option<u32> {
        self.max_uses.map(|max| max.saturating_sub(self.uses))
    }
}

/// `POST /guilds`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGuildRequest {
    pub name: String,
}

/// `PATCH /guilds/{id}`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGuildRequest {
    pub name: String,
}

/// Item de `GET /guilds/{id}/members`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub user: User,
    pub is_owner: bool,
    /// Ausente num servidor antigo: membro comum.
    #[serde(default)]
    pub role: Role,
    /// Até quando a pessoa está de timeout; `None` sem timeout.
    #[serde(default)]
    pub timeout_until: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChannelKind {
    Text,
    Voice,
}

impl ChannelKind {
    /// Valor da coluna `channels.kind`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Voice => "voice",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "text" => Some(Self::Text),
            "voice" => Some(Self::Voice),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    pub id: ChannelId,
    pub guild_id: GuildId,
    pub name: String,
    pub kind: ChannelKind,
    /// Ordem na barra lateral, crescente.
    pub position: i32,
    /// Se quem pediu pode escrever neste canal. Ausente num servidor antigo: pode.
    #[serde(default = "yes")]
    pub can_send: bool,
    /// Se quem pediu pode editar e apagar as próprias mensagens aqui (quando isso existir).
    #[serde(default = "yes")]
    pub can_modify: bool,
}

fn yes() -> bool {
    true
}

/// Sobre quem vale uma restrição de canal: um cargo inteiro ou uma pessoa.
/// No JSON: `{"role": "member"}` ou `{"user": "<id>"}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RestrictionTarget {
    Role(Role),
    User(UserId),
}

/// Uma linha de `GET` e `PUT /channels/{id}/restrictions`. O `PUT` troca a lista inteira.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelRestriction {
    pub target: RestrictionTarget,
    /// Não envia mensagens no canal.
    #[serde(default)]
    pub deny_send: bool,
    /// Não edita nem apaga as próprias mensagens no canal.
    #[serde(default)]
    pub deny_modify: bool,
}

/// `POST /guilds/{id}/channels`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateChannelRequest {
    pub name: String,
    pub kind: ChannelKind,
}

/// `PATCH /channels/{id}`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateChannelRequest {
    pub name: String,
}

pub const GUILD_NAME_LEN: std::ops::RangeInclusive<usize> = 1..=100;
pub const CHANNEL_NAME_LEN: std::ops::RangeInclusive<usize> = 1..=100;

/// Valida um nome de servidor já sem espaços nas pontas.
pub fn validate_guild_name(name: &str) -> Result<(), &'static str> {
    if !GUILD_NAME_LEN.contains(&name.chars().count()) {
        return Err("o nome do servidor precisa ter de 1 a 100 caracteres");
    }
    Ok(())
}

/// Valida um nome de canal já sem espaços nas pontas.
pub fn validate_channel_name(name: &str) -> Result<(), &'static str> {
    if !CHANNEL_NAME_LEN.contains(&name.chars().count()) {
        return Err("o nome do canal precisa ter de 1 a 100 caracteres");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_kind_wire_format_matches_db_column() {
        for kind in [ChannelKind::Text, ChannelKind::Voice] {
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!("\"{}\"", kind.as_str()));
            assert_eq!(ChannelKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(ChannelKind::parse("video"), None);
    }

    #[test]
    fn role_wire_format_matches_db_column() {
        for role in [Role::Member, Role::Moderator] {
            assert_eq!(serde_json::to_string(&role).unwrap(), format!("\"{}\"", role.as_str()));
            assert_eq!(Role::parse(role.as_str()), Some(role));
        }
        assert_eq!(Role::parse("owner"), None);
    }

    #[test]
    fn restriction_wire_format() {
        let r = ChannelRestriction {
            target: RestrictionTarget::Role(Role::Member),
            deny_send: true,
            deny_modify: false,
        };
        let json = serde_json::to_value(r).unwrap();
        assert_eq!(json["target"], serde_json::json!({"role": "member"}));
        let user: ChannelRestriction = serde_json::from_str(
            r#"{"target":{"user":"00000000-0000-0000-0000-000000000007"},"deny_modify":true}"#,
        )
        .unwrap();
        assert_eq!(user.target, RestrictionTarget::User(UserId(uuid::Uuid::from_u128(7))));
        assert!(!user.deny_send && user.deny_modify);
    }

    #[test]
    fn channel_from_an_old_server_can_send_and_modify() {
        let channel: Channel = serde_json::from_str(
            r#"{"id":"00000000-0000-0000-0000-000000000000","guild_id":"00000000-0000-0000-0000-000000000000","name":"geral","kind":"text","position":0}"#,
        )
        .unwrap();
        assert!(channel.can_send && channel.can_modify);
    }

    #[test]
    fn invite_request_wire_format_and_limits() {
        let single = serde_json::to_value(CreateInviteRequest::single_use()).unwrap();
        assert_eq!(single, serde_json::json!({"expires_in": "7d", "max_uses": 1}));
        let open: CreateInviteRequest = serde_json::from_str(r#"{"expires_in": "30m"}"#).unwrap();
        assert_eq!(open.max_uses, None);
        let seconds = InviteDuration::ALL.map(InviteDuration::seconds);
        assert_eq!(seconds, [1_800, 3_600, 86_400, 604_800]);
        assert!(serde_json::from_str::<InviteDuration>("\"1w\"").is_err());
        for ok in [None, Some(1), Some(100)] {
            assert!(validate_max_uses(ok).is_ok(), "{ok:?}");
        }
        for bad in [Some(0), Some(101)] {
            assert!(validate_max_uses(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn invite_note_is_trimmed_and_limited() {
        assert_eq!(clean_invite_note(None), Ok(None));
        assert_eq!(clean_invite_note(Some("   ")), Ok(None));
        assert_eq!(clean_invite_note(Some(" Primo ")), Ok(Some("Primo".to_owned())));
        assert!(clean_invite_note(Some(&"é".repeat(100))).is_ok());
        assert!(clean_invite_note(Some(&"é".repeat(101))).is_err());
    }

    #[test]
    fn invite_is_active_until_it_expires_or_runs_out() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let invite = |secs: i64, max_uses, uses| Invite {
            code: "abc".into(),
            guild_id: GuildId(uuid::Uuid::nil()),
            expires_at: now + chrono::TimeDelta::seconds(secs),
            max_uses,
            uses,
            note: None,
            revoked: false,
        };
        assert!(invite(1, None, 50).active(now));
        assert!(invite(1, Some(2), 1).active(now));
        assert!(!invite(1, Some(2), 2).active(now), "esgotado");
        assert!(!invite(0, None, 0).active(now), "vencido");
        assert_eq!(invite(1, Some(5), 2).remaining(), Some(3));
        assert_eq!(invite(1, None, 2).remaining(), None);
    }

    #[test]
    fn timeout_duration_wire_format() {
        for d in [
            TimeoutDuration::FiveMinutes,
            TimeoutDuration::OneHour,
            TimeoutDuration::OneDay,
            TimeoutDuration::OneWeek,
        ] {
            assert_eq!(serde_json::to_string(&d).unwrap(), format!("\"{}\"", d.as_str()));
        }
        let seconds = [
            TimeoutDuration::FiveMinutes,
            TimeoutDuration::OneHour,
            TimeoutDuration::OneDay,
            TimeoutDuration::OneWeek,
        ]
        .map(TimeoutDuration::seconds);
        assert_eq!(seconds, [300, 3_600, 86_400, 604_800]);
        assert!(serde_json::from_str::<TimeoutDuration>("\"2h\"").is_err());
    }

    #[test]
    fn old_server_replies_still_parse() {
        let member: Member = serde_json::from_str(
            r#"{"user":{"id":"00000000-0000-0000-0000-000000000000","username":"ana","display_name":"Ana"},"is_owner":false}"#,
        )
        .unwrap();
        assert_eq!((member.role, member.timeout_until), (Role::Member, None));
        let guild: Guild = serde_json::from_str(
            r#"{"id":"00000000-0000-0000-0000-000000000000","name":"A","owner_id":"00000000-0000-0000-0000-000000000000","invite_code":"x"}"#,
        )
        .unwrap();
        assert_eq!(guild.moderation, Moderation::default());
    }

    #[test]
    fn name_rules() {
        assert!(validate_guild_name("Amigos").is_ok());
        assert!(validate_guild_name("").is_err());
        assert!(validate_guild_name(&"a".repeat(101)).is_err());
        assert!(validate_channel_name("geral").is_ok());
        assert!(validate_channel_name("").is_err());
    }

    #[test]
    fn a_server_without_the_soundboard_switch_reads_as_off() {
        let old =
            r#"{"kick":true,"timeout":false,"remove_from_voice":false,"restrict_channels":false}"#;
        let read: Moderation = serde_json::from_str(old).unwrap();
        assert!(read.kick && !read.manage_sounds);
    }
}
