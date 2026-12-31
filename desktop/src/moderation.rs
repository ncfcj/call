//! O que o app oferece de moderação: a mesma regra do `GuildAccess::can` do servidor, com o cargo
//! e os interruptores que o app recebeu. O servidor confere de novo; isto só esconde o que daria
//! 403.

use chrono::{DateTime, Utc};
use proto::{ChannelRestriction, Guild, Member, RestrictionTarget, Role, UserId};

/// Ações de moderação, cada uma com o seu interruptor para os moderadores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Kick,
    Timeout,
    RemoveFromVoice,
    RestrictChannels,
}

/// Um item do menu do botão direito num membro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Kick,
    Timeout,
    ClearTimeout,
    Promote,
    Demote,
}

/// Quem vê (`me`, com o cargo dele) pode fazer `action` sobre `target`? Ninguém age sobre si
/// mesmo nem sobre o dono; o dono age sobre todos os outros; um moderador age só sobre membros
/// comuns, e só com o interruptor daquela ação ligado.
pub fn can(guild: &Guild, me: UserId, my_role: Role, action: Action, target: &Member) -> bool {
    let id = target.user.id;
    if id == me || id == guild.owner_id {
        return false;
    }
    if me == guild.owner_id {
        return true;
    }
    let allowed = match action {
        Action::Kick => guild.moderation.kick,
        Action::Timeout => guild.moderation.timeout,
        Action::RemoveFromVoice => guild.moderation.remove_from_voice,
        Action::RestrictChannels => guild.moderation.restrict_channels,
    };
    my_role == Role::Moderator && target.role == Role::Member && allowed
}

/// Quem vê pode mudar a linha de `target` nas restrições de um canal? O cargo de moderador é só
/// do dono; o de membro, também do moderador com o interruptor; uma pessoa segue o [`can`].
/// `members` acha o cargo de uma pessoa; quem não está nela (já saiu) não se muda.
pub fn can_restrict(
    guild: &Guild,
    me: UserId,
    my_role: Role,
    target: RestrictionTarget,
    members: &[Member],
) -> bool {
    let owner = me == guild.owner_id;
    match target {
        RestrictionTarget::Role(Role::Moderator) => owner,
        RestrictionTarget::Role(Role::Member) => {
            owner || (my_role == Role::Moderator && guild.moderation.restrict_channels)
        }
        RestrictionTarget::User(user) => members
            .iter()
            .find(|m| m.user.id == user)
            .is_some_and(|m| can(guild, me, my_role, Action::RestrictChannels, m)),
    }
}

/// Quem vê pode renomear e apagar o som que `created_by` pôs no quadro de áudios? O seu, sempre; o
/// dos outros, o dono e o moderador com o interruptor.
pub fn can_manage_sound(
    guild: &Guild,
    me: UserId,
    my_role: Role,
    created_by: Option<UserId>,
) -> bool {
    me == guild.owner_id
        || created_by == Some(me)
        || (my_role == Role::Moderator && guild.moderation.manage_sounds)
}

/// Marca ou desmarca o que `target` não pode fazer no canal (`send`: escrever; senão,
/// modificar), criando a linha dele se faltar.
pub fn set_deny(
    list: &mut Vec<ChannelRestriction>,
    target: RestrictionTarget,
    send: bool,
    value: bool,
) {
    let row = match list.iter().position(|r| r.target == target) {
        Some(i) => &mut list[i],
        None => {
            list.push(ChannelRestriction { target, deny_send: false, deny_modify: false });
            list.last_mut().expect("acabou de entrar")
        }
    };
    if send {
        row.deny_send = value;
    } else {
        row.deny_modify = value;
    }
}

/// O timeout de `member` ainda vale em `now`.
pub fn timed_out(member: &Member, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    member.timeout_until.filter(|until| *until > now)
}

/// O nome bate com a busca: sem diferença de maiúsculas, em qualquer parte; busca vazia mostra
/// todos.
pub fn name_matches(name: &str, query: &str) -> bool {
    name.to_lowercase().contains(&query.trim().to_lowercase())
}

/// Os itens do menu de `target`, na ordem em que aparecem.
pub fn menu(
    guild: &Guild,
    me: UserId,
    my_role: Role,
    target: &Member,
    now: DateTime<Utc>,
) -> Vec<Item> {
    let mut items = Vec::new();
    if can(guild, me, my_role, Action::Timeout, target) {
        items.push(if timed_out(target, now).is_some() {
            Item::ClearTimeout
        } else {
            Item::Timeout
        });
    }
    // Cargo é coisa só do dono, e o dono não tem cargo.
    if me == guild.owner_id && target.user.id != me {
        items.push(match target.role {
            Role::Member => Item::Promote,
            Role::Moderator => Item::Demote,
        });
    }
    // Expulsar, a mais drástica, fica por último.
    if can(guild, me, my_role, Action::Kick, target) {
        items.push(Item::Kick);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::{GuildId, Moderation, User};
    use uuid::Uuid;

    const OWNER: u128 = 1;
    const MOD: u128 = 2;
    const OTHER_MOD: u128 = 3;
    const MEMBER: u128 = 4;
    const OTHER_MEMBER: u128 = 5;

    fn id(n: u128) -> UserId {
        UserId(Uuid::from_u128(n))
    }

    fn guild(moderation: Moderation) -> Guild {
        Guild {
            id: GuildId(Uuid::nil()),
            name: "Amigos".into(),
            owner_id: id(OWNER),
            invite_code: "x".into(),
            moderation,
        }
    }

    fn member(n: u128, role: Role) -> Member {
        let user = User {
            id: id(n),
            username: format!("u{n}"),
            display_name: format!("U{n}"),
            avatar: None,
            status: Default::default(),
        };
        Member { user, is_owner: n == OWNER, role, timeout_until: None }
    }

    #[test]
    fn search_ignores_case_and_spaces_and_matches_any_part() {
        assert!(name_matches("Ana Clara", ""));
        assert!(name_matches("Ana Clara", "  clara "));
        assert!(name_matches("Ana Clara", "NA C"));
        assert!(!name_matches("Ana Clara", "bia"));
    }

    const ALL: Moderation = Moderation {
        kick: true,
        timeout: true,
        remove_from_voice: true,
        restrict_channels: true,
        manage_sounds: true,
    };

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_780_000_000, 0).unwrap()
    }

    #[test]
    fn sounds_are_managed_by_who_added_them_the_owner_and_the_allowed_moderators() {
        let mut g = guild(Moderation::default());
        let theirs = Some(id(OTHER_MEMBER));
        assert!(can_manage_sound(&g, id(MEMBER), Role::Member, Some(id(MEMBER))), "o seu");
        assert!(!can_manage_sound(&g, id(MEMBER), Role::Member, theirs));
        assert!(!can_manage_sound(&g, id(MEMBER), Role::Member, None), "de conta apagada");
        assert!(can_manage_sound(&g, id(OWNER), Role::Member, None));
        assert!(!can_manage_sound(&g, id(MOD), Role::Moderator, theirs), "sem o interruptor");
        g.moderation.manage_sounds = true;
        assert!(can_manage_sound(&g, id(MOD), Role::Moderator, theirs));
        assert!(!can_manage_sound(&g, id(MEMBER), Role::Member, theirs));
    }

    #[test]
    fn owner_gets_everything_on_others_and_nothing_on_himself() {
        let g = guild(Moderation::default());
        let m = menu(&g, id(OWNER), Role::Member, &member(MEMBER, Role::Member), now());
        assert_eq!(m, [Item::Timeout, Item::Promote, Item::Kick]);
        let m = menu(&g, id(OWNER), Role::Member, &member(MOD, Role::Moderator), now());
        assert_eq!(m, [Item::Timeout, Item::Demote, Item::Kick]);
        assert!(menu(&g, id(OWNER), Role::Member, &member(OWNER, Role::Member), now()).is_empty());
        assert!(can(
            &g,
            id(OWNER),
            Role::Member,
            Action::RemoveFromVoice,
            &member(MOD, Role::Moderator)
        ));
    }

    #[test]
    fn moderator_needs_the_switch_and_a_plain_member() {
        let target = member(MEMBER, Role::Member);
        let off = guild(Moderation::default());
        assert!(menu(&off, id(MOD), Role::Moderator, &target, now()).is_empty());
        assert!(!can(&off, id(MOD), Role::Moderator, Action::RemoveFromVoice, &target));

        let kick = guild(Moderation { kick: true, ..Moderation::default() });
        assert_eq!(menu(&kick, id(MOD), Role::Moderator, &target, now()), [Item::Kick]);
        let timeout = guild(Moderation { timeout: true, ..Moderation::default() });
        assert_eq!(menu(&timeout, id(MOD), Role::Moderator, &target, now()), [Item::Timeout]);
        let voice = guild(Moderation { remove_from_voice: true, ..Moderation::default() });
        assert!(can(&voice, id(MOD), Role::Moderator, Action::RemoveFromVoice, &target));
        assert!(!can(&voice, id(MOD), Role::Moderator, Action::Kick, &target));

        let all = guild(ALL);
        for other in [
            member(OWNER, Role::Member),
            member(OTHER_MOD, Role::Moderator),
            member(MOD, Role::Moderator),
        ] {
            assert!(menu(&all, id(MOD), Role::Moderator, &other, now()).is_empty(), "{other:?}");
            assert!(!can(&all, id(MOD), Role::Moderator, Action::RemoveFromVoice, &other));
        }
    }

    #[test]
    fn who_restricts_what() {
        let members = [member(MOD, Role::Moderator), member(MEMBER, Role::Member)];
        let role = RestrictionTarget::Role;
        let person = |n| RestrictionTarget::User(id(n));
        let off = guild(Moderation::default());
        for target in [role(Role::Member), role(Role::Moderator), person(MOD), person(MEMBER)] {
            assert!(can_restrict(&off, id(OWNER), Role::Member, target, &members), "{target:?}");
            assert!(!can_restrict(&off, id(MOD), Role::Moderator, target, &members), "{target:?}");
        }
        let on = guild(Moderation { restrict_channels: true, ..Moderation::default() });
        assert!(can_restrict(&on, id(MOD), Role::Moderator, role(Role::Member), &members));
        assert!(can_restrict(&on, id(MOD), Role::Moderator, person(MEMBER), &members));
        assert!(!can_restrict(&on, id(MOD), Role::Moderator, role(Role::Moderator), &members));
        assert!(!can_restrict(&on, id(MOD), Role::Moderator, person(MOD), &members));
        assert!(!can_restrict(&on, id(MEMBER), Role::Member, role(Role::Member), &members));
        // Quem já saiu do servidor não aparece para mudar.
        assert!(!can_restrict(&on, id(OWNER), Role::Member, person(OTHER_MEMBER), &members));
    }

    #[test]
    fn set_deny_creates_and_updates_the_row() {
        let mut list = Vec::new();
        let target = RestrictionTarget::User(id(MEMBER));
        set_deny(&mut list, target, true, true);
        set_deny(&mut list, target, false, true);
        set_deny(&mut list, RestrictionTarget::Role(Role::Member), false, true);
        set_deny(&mut list, target, true, false);
        let row = |deny_send, deny_modify| ChannelRestriction { target, deny_send, deny_modify };
        assert_eq!(list[0], row(false, true));
        assert_eq!(list.len(), 2);
        assert!(!list[1].deny_send && list[1].deny_modify);
    }

    #[test]
    fn members_never_moderate() {
        let all = guild(ALL);
        let target = member(OTHER_MEMBER, Role::Member);
        assert!(menu(&all, id(MEMBER), Role::Member, &target, now()).is_empty());
        assert!(!can(&all, id(MEMBER), Role::Member, Action::RemoveFromVoice, &target));
    }

    #[test]
    fn timed_out_member_offers_clear_until_the_deadline() {
        let g = guild(Moderation::default());
        let until = now() + chrono::Duration::minutes(5);
        let target = Member { timeout_until: Some(until), ..member(MEMBER, Role::Member) };
        let m = menu(&g, id(OWNER), Role::Member, &target, now());
        assert_eq!(m, [Item::ClearTimeout, Item::Promote, Item::Kick]);
        assert_eq!(timed_out(&target, now()), Some(until));
        // Venceu: some o "Tirar timeout" e volta o "Dar timeout".
        assert_eq!(timed_out(&target, until), None);
        assert_eq!(menu(&g, id(OWNER), Role::Member, &target, until)[0], Item::Timeout);
    }
}
