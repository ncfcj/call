//! A lista de amigos e de pedidos do desktop (ADR 0001): o que fazer com cada evento e como a tela
//! a agrupa. Sem UI, para dar para testar.

use proto::{Relation, Relationship, UserId};

/// Põe ou troca a relação com a pessoa; `Relation::None` tira da lista.
pub fn upsert(list: &mut Vec<Relationship>, rel: Relationship) {
    list.retain(|r| r.user.id != rel.user.id);
    if rel.relation != Relation::None {
        list.push(rel);
    }
}

/// Um amigo ficou online ou offline.
pub fn set_online(list: &mut [Relationship], user: UserId, online: bool) {
    if let Some(r) = list.iter_mut().find(|r| r.user.id == user && r.relation == Relation::Friend) {
        r.online = online;
    }
}

/// A sua relação com `user`: `Relation::None` se não há amizade nem pedido.
pub fn relation_with(list: &[Relationship], user: UserId) -> Relation {
    list.iter().find(|r| r.user.id == user).map_or(Relation::None, |r| r.relation)
}

/// Dá para pedir amizade a `user`: não é você, e ainda não há amizade nem pedido entre vocês.
pub fn can_add(list: &[Relationship], me: UserId, user: UserId) -> bool {
    user != me && !list.iter().any(|r| r.user.id == user)
}

/// Os pedidos (recebidos e enviados) e os amigos, cada lista em ordem de nome.
#[derive(Debug, Default, PartialEq)]
pub struct Groups<'a> {
    pub incoming: Vec<&'a Relationship>,
    pub outgoing: Vec<&'a Relationship>,
    // shortcut: os amigos em ordem de nome; com as conversas (issue 02), pela última mensagem.
    pub friends: Vec<&'a Relationship>,
}

pub fn groups(list: &[Relationship]) -> Groups<'_> {
    let mut sorted: Vec<&Relationship> = list.iter().collect();
    sorted.sort_by_key(|r| r.user.display_name.to_lowercase());
    let mut groups = Groups::default();
    for r in sorted {
        match r.relation {
            Relation::Incoming => groups.incoming.push(r),
            Relation::Outgoing => groups.outgoing.push(r),
            Relation::Friend => groups.friends.push(r),
            Relation::None => {}
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use proto::User;
    use uuid::Uuid;

    use super::*;

    fn rel(n: u128, name: &str, relation: Relation, online: bool) -> Relationship {
        let user = User {
            id: UserId(Uuid::from_u128(n)),
            username: name.into(),
            display_name: name.into(),
        };
        Relationship { user, relation, online }
    }

    fn id(n: u128) -> UserId {
        UserId(Uuid::from_u128(n))
    }

    #[test]
    fn upsert_replaces_and_none_removes() {
        let mut list = vec![rel(1, "Ana", Relation::Outgoing, false)];
        upsert(&mut list, rel(1, "Ana", Relation::Friend, true));
        assert_eq!(list, [rel(1, "Ana", Relation::Friend, true)]);
        upsert(&mut list, rel(2, "Bia", Relation::Incoming, false));
        assert_eq!(list.len(), 2);
        upsert(&mut list, rel(1, "Ana", Relation::None, false));
        assert_eq!(list, [rel(2, "Bia", Relation::Incoming, false)]);
    }

    #[test]
    fn presence_changes_only_friends() {
        let mut list =
            vec![rel(1, "Ana", Relation::Friend, false), rel(2, "Bia", Relation::Incoming, false)];
        set_online(&mut list, id(1), true);
        set_online(&mut list, id(2), true);
        assert!(list[0].online);
        assert!(!list[1].online, "pedido não mostra presença");
    }

    #[test]
    fn can_add_only_strangers() {
        let list = vec![rel(2, "Bia", Relation::Outgoing, false)];
        assert!(can_add(&list, id(1), id(3)));
        assert!(!can_add(&list, id(1), id(1)), "você mesmo");
        assert!(!can_add(&list, id(1), id(2)), "já tem pedido");
    }

    #[test]
    fn relation_with_defaults_to_none() {
        let list = vec![rel(2, "Bia", Relation::Outgoing, false)];
        assert_eq!(relation_with(&list, id(2)), Relation::Outgoing);
        assert_eq!(relation_with(&list, id(3)), Relation::None);
    }

    #[test]
    fn groups_split_and_sort_by_name() {
        let list = vec![
            rel(1, "caio", Relation::Friend, true),
            rel(2, "Bia", Relation::Friend, true),
            rel(3, "Duda", Relation::Friend, false),
            rel(4, "Eva", Relation::Incoming, false),
            rel(5, "Fábio", Relation::Outgoing, false),
        ];
        let g = groups(&list);
        let names = |v: &[&Relationship]| -> Vec<String> {
            v.iter().map(|r| r.user.display_name.clone()).collect()
        };
        assert_eq!(names(&g.friends), ["Bia", "caio", "Duda"], "online e offline juntos");
        assert_eq!(names(&g.incoming), ["Eva"]);
        assert_eq!(names(&g.outgoing), ["Fábio"]);
    }
}
