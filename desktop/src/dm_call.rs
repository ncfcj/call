//! A chamada privada vista do app: com quem, em que conversa e em que fase (a máquina do
//! `call_core`). O áudio é a mesma `voice::Call` dos canais de voz.

use call_core::{CallPhase, CallState};
use proto::{ChannelId, User, UserId};

use crate::{ptt::Ptt, ringtone::Ringer};

pub struct DmCall {
    pub channel: ChannelId,
    /// A outra pessoa.
    pub peer: User,
    pub state: CallState,
    /// Este app ligou ou atendeu (e não outra janela sua): só ele entra na sala.
    pub mine: bool,
    /// O toque, enquanto chega uma ligação.
    pub ringer: Option<Ringer>,
    /// As teclas de atender (`true`) e recusar, registradas só enquanto toca para você.
    pub keys: Vec<(Ptt, bool)>,
}

impl DmCall {
    /// Você liga para `peer`.
    pub fn outgoing(me: UserId, channel: ChannelId, peer: User) -> Self {
        let state = CallState::ring(me, peer.id, 0);
        Self { channel, peer, state, mine: true, ringer: None, keys: Vec::new() }
    }

    /// `peer` liga para você.
    pub fn incoming(me: UserId, channel: ChannelId, peer: User) -> Self {
        let state = CallState::ring(peer.id, me, 0);
        Self { channel, peer, state, mine: false, ringer: None, keys: Vec::new() }
    }

    /// Parou de tocar aqui: o toque cala e as teclas de atender e recusar voltam aos outros apps.
    pub fn stop_ringing(&mut self) {
        self.ringer = None;
        self.keys.clear();
    }

    pub fn i_called(&self) -> bool {
        self.state.caller != self.peer.id
    }

    /// Tocando para você: o diálogo de atender aparece.
    pub fn ringing_me(&self) -> bool {
        self.state.phase == CallPhase::Ringing && !self.i_called()
    }

    pub fn active(&self) -> bool {
        self.state.phase == CallPhase::Active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn bia() -> User {
        User {
            id: UserId(Uuid::from_u128(2)),
            username: "bia".into(),
            display_name: "Bia".into(),
            avatar: None,
            status: Default::default(),
        }
    }

    #[test]
    fn who_called_decides_the_dialog() {
        let (me, dm) = (UserId(Uuid::from_u128(1)), ChannelId(Uuid::from_u128(9)));
        let out = DmCall::outgoing(me, dm, bia());
        assert!(out.i_called() && !out.ringing_me() && out.mine);
        let mut inc = DmCall::incoming(me, dm, bia());
        assert!(!inc.i_called() && inc.ringing_me() && !inc.mine);
        inc.state.accept(me, 0).unwrap();
        assert!(inc.active() && !inc.ringing_me());
    }
}
