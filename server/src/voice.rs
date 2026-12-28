//! Quem tira as pessoas das salas de voz, e quem está em cada sala segundo o Nexus.

use std::{collections::HashMap, future::Future, pin::Pin, sync::Mutex};

use proto::{ChannelId, UserId};

/// Máximo de pessoas numa sala de voz (premissa do MVP: grupos pequenos).
pub const VOICE_MAX_PARTICIPANTS: usize = 10;

/// Tira pessoas das salas. O Nexus de verdade, ou um de mentira nos testes.
pub trait RoomAdmin: Send + Sync {
    /// Tira `user` da sala de `channel`. Quem já não estava lá conta como removido.
    fn remove(
        &self,
        channel: ChannelId,
        user: UserId,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>;
}

/// Sem o Nexus configurado não há sala nenhuma: ninguém para tirar.
pub struct NoRooms;

impl RoomAdmin for NoRooms {
    fn remove(
        &self,
        _channel: ChannelId,
        _user: UserId,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> {
        Box::pin(async { Ok(()) })
    }
}

/// Quem está em cada sala do Nexus, pelos avisos de entrou e saiu: os canais de voz e as chamadas
/// privadas. Cada pessoa com o id da conexão dela (`participante`): a saída de uma conexão antiga
/// não tira quem já entrou de novo.
#[derive(Default)]
pub struct Rooms {
    inner: Mutex<HashMap<ChannelId, HashMap<UserId, u64>>>,
}

impl Rooms {
    /// A conexão `participante` de `user` entrou na sala de `channel`.
    pub fn joined(&self, channel: ChannelId, user: UserId, participante: u64) {
        self.inner.lock().unwrap().entry(channel).or_default().insert(user, participante);
    }

    /// A conexão `participante` de `user` saiu. Devolve se tirou alguém (a conexão era a atual).
    /// O `participante` zero (as versões do Nexus sem o id) vale para qualquer conexão.
    pub fn left(&self, channel: ChannelId, user: UserId, participante: u64) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let Some(room) = inner.get_mut(&channel) else { return false };
        let current = room.get(&user).is_some_and(|p| participante == 0 || *p == participante);
        if current {
            room.remove(&user);
            if room.is_empty() {
                inner.remove(&channel);
            }
        }
        current
    }

    /// Quantas pessoas estão na sala de `channel`, sem contar `except`.
    pub fn count_without(&self, channel: ChannelId, except: UserId) -> usize {
        let inner = self.inner.lock().unwrap();
        inner.get(&channel).map_or(0, |room| room.keys().filter(|u| **u != except).count())
    }

    /// `user` está na sala de `channel`, segundo o Nexus?
    pub fn contains(&self, channel: ChannelId, user: UserId) -> bool {
        self.inner.lock().unwrap().get(&channel).is_some_and(|room| room.contains_key(&user))
    }

    pub fn is_empty(&self, channel: ChannelId) -> bool {
        !self.inner.lock().unwrap().contains_key(&channel)
    }

    /// As salas em que `user` está, segundo o Nexus. É por elas, e não pela lista visível, que se
    /// tira quem saiu do servidor: a lista visível pode ter perdido o lugar (outro aparelho ou um
    /// canal declarado de outro servidor), mas a sala do Nexus é onde a pessoa ainda ouve e fala.
    pub fn channels_of(&self, user: UserId) -> Vec<ChannelId> {
        let inner = self.inner.lock().unwrap();
        inner.iter().filter(|(_, room)| room.contains_key(&user)).map(|(c, _)| *c).collect()
    }

    /// Quem está na sala de `channel`, segundo o Nexus.
    pub fn users_in(&self, channel: ChannelId) -> Vec<UserId> {
        let inner = self.inner.lock().unwrap();
        inner.get(&channel).map_or_else(Vec::new, |room| room.keys().copied().collect())
    }

    /// Todas as conexões, para comparar com a lista do Nexus.
    pub fn snapshot(&self) -> Vec<(ChannelId, UserId, u64)> {
        let inner = self.inner.lock().unwrap();
        let mut all: Vec<_> =
            inner.iter().flat_map(|(c, room)| room.iter().map(|(u, p)| (*c, *u, *p))).collect();
        all.sort_unstable();
        all
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn leaving_by_an_old_connection_keeps_the_new_one() {
        let (c, u) = (ChannelId(Uuid::from_u128(1)), UserId(Uuid::from_u128(2)));
        let rooms = Rooms::default();
        rooms.joined(c, u, 1);
        rooms.joined(c, u, 2);
        assert!(!rooms.left(c, u, 1), "a conexão antiga");
        assert!(!rooms.is_empty(c));
        assert!(rooms.contains(c, u) && !rooms.contains(c, UserId(Uuid::nil())));
        assert!(rooms.left(c, u, 2));
        assert!(rooms.is_empty(c));
        assert!(!rooms.left(c, u, 2), "já tinha saído");
    }

    #[test]
    fn counts_and_snapshot() {
        let c = ChannelId(Uuid::from_u128(1));
        let (a, b) = (UserId(Uuid::from_u128(2)), UserId(Uuid::from_u128(3)));
        let rooms = Rooms::default();
        rooms.joined(c, a, 1);
        rooms.joined(c, b, 2);
        assert_eq!(rooms.count_without(c, a), 1);
        assert_eq!(rooms.count_without(ChannelId(Uuid::nil()), a), 0);
        assert_eq!(rooms.snapshot(), vec![(c, a, 1), (c, b, 2)]);
        assert!(rooms.left(c, a, 0), "o id zero vale para qualquer conexão");
        assert_eq!(rooms.snapshot(), vec![(c, b, 2)]);
    }
}
