//! Amizades (ADR 0001): pedidos, a lista de amigos e a presença deles. Só amigos conversam em
//! particular.

use serde::{Deserialize, Serialize};

use crate::User;

/// A sua relação com outra pessoa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// Amigos: veem a presença um do outro.
    Friend,
    /// Pedido recebido, esperando a sua resposta.
    Incoming,
    /// Pedido enviado, esperando a outra pessoa.
    Outgoing,
    /// Nenhuma: o pedido foi recusado ou cancelado, ou a amizade desfeita.
    None,
}

impl Relation {
    /// A mesma relação vista pela outra pessoa.
    pub fn flipped(self) -> Self {
        match self {
            Self::Incoming => Self::Outgoing,
            Self::Outgoing => Self::Incoming,
            other => other,
        }
    }
}

/// Uma pessoa da sua lista de amigos ou de pedidos (`GET /friends` e o evento `FRIEND_UPDATE`).
/// `online` só é verdadeiro entre amigos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relationship {
    pub user: User,
    pub relation: Relation,
    #[serde(default)]
    pub online: bool,
}

/// `POST /friends/requests`: pede amizade pelo nome de usuário.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FriendRequest {
    pub username: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relation_wire_format_and_the_other_side() {
        assert_eq!(serde_json::to_string(&Relation::Incoming).unwrap(), r#""incoming""#);
        assert_eq!(Relation::Incoming.flipped(), Relation::Outgoing);
        assert_eq!(Relation::Outgoing.flipped(), Relation::Incoming);
        assert_eq!(Relation::Friend.flipped(), Relation::Friend);
        assert_eq!(Relation::None.flipped(), Relation::None);
    }
}
