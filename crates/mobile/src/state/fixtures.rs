//! Pessoas, servidores e mensagens de mentira. Tudo sai de números, para os testes lerem fácil.

use chrono::{DateTime, Utc};
use proto::{
    Channel, ChannelId, ChannelKind, Dm, Guild, GuildId, ImageId, Member, Message, MessageId,
    MessageImage, MessageKind, Relation, Relationship, Role, User, UserId,
};
use uuid::Uuid;

use super::State;

pub const ME: u128 = 1;
pub const ANA: u128 = 2;
pub const BIA: u128 = 3;

pub fn uid(n: u128) -> UserId {
    UserId(Uuid::from_u128(n))
}

pub fn gid(n: u128) -> GuildId {
    GuildId(Uuid::from_u128(n))
}

pub fn cid(n: u128) -> ChannelId {
    ChannelId(Uuid::from_u128(n))
}

pub fn mid(n: u128) -> MessageId {
    MessageId(Uuid::from_u128(n))
}

/// `secs` segundos depois de um instante fixo.
pub fn at(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + secs, 0).unwrap()
}

pub fn user(n: u128) -> User {
    let name = match n {
        ME => "Eu Mesmo",
        ANA => "Ana",
        BIA => "bia",
        _ => "Outra",
    };
    User {
        id: uid(n),
        username: name.to_lowercase(),
        display_name: name.to_owned(),
        avatar: None,
        status: Default::default(),
    }
}

pub fn signed_in() -> State {
    State { me: Some(user(ME)), synced: true, ..State::default() }
}

pub fn guild(n: u128, owner: u128) -> Guild {
    Guild {
        id: gid(n),
        name: format!("Turma {n}"),
        owner_id: uid(owner),
        invite_code: String::new(),
        moderation: Default::default(),
    }
}

pub fn text(n: u128, guild: u128) -> Channel {
    Channel {
        id: cid(n),
        guild_id: gid(guild),
        name: format!("canal-{n}"),
        kind: ChannelKind::Text,
        position: i32::try_from(n).unwrap(),
        can_send: true,
        can_modify: true,
    }
}

pub fn voice(n: u128, guild: u128) -> Channel {
    Channel { kind: ChannelKind::Voice, ..text(n, guild) }
}

pub fn member(n: u128) -> Member {
    Member { user: user(n), is_owner: false, role: Role::Member, timeout_until: None }
}

pub fn friend(n: u128, online: bool) -> Relationship {
    Relationship { user: user(n), relation: Relation::Friend, online }
}

pub fn dm(channel: u128, person: u128, last: Option<u128>) -> Dm {
    Dm { channel_id: cid(channel), user: user(person), last_message_id: last.map(mid) }
}

/// A imagem `n`, com `n` pixels de altura.
pub fn picture(n: u32) -> MessageImage {
    MessageImage { id: ImageId(Uuid::from_u128(n.into())), width: 40, height: n }
}

/// A mensagem `n`, escrita no segundo `n`.
pub fn msg(n: u128, channel: u128, author: u128) -> Message {
    Message {
        id: mid(n),
        channel_id: cid(channel),
        author: Some(user(author)),
        content: format!("msg {n}"),
        created_at: at(i64::try_from(n).unwrap()),
        edited_at: None,
        kind: MessageKind::Text,
        images: Vec::new(),
    }
}
