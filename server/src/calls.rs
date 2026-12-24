//! Chamadas privadas em andamento, em memória (como o [`crate::voice_state::VoiceStates`]): uma
//! por conversa, e cada pessoa em uma só. Depois de um restart do servidor, as atendidas voltam da
//! lista de quem está nas salas do Nexus; as que ainda tocavam se perdem.
//!
//! As transições vêm do `call_core::CallState`; aqui ficam o mapa, o tempo limite e os avisos
//! pelo WebSocket aos dois participantes.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use call_core::{CallPhase, CallState, RING_TIMEOUT_MS};
use proto::{CallEndReason, ChannelId, ServerEvent, UserId};

use crate::{
    error::{AppError, AppResult},
    routes::{messages::record_call, users::find_user, voice::remove_from_room},
    state::AppState,
};

/// O que `place` fez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    /// Começou a tocar: `id` identifica esta chamada para o tempo limite.
    Ringing { id: u64 },
    /// A outra pessoa já estava ligando para você: as duas ligações viraram uma, atendida.
    Accepted,
    /// Você já estava ligando nesta conversa: nada muda.
    AlreadyRinging,
}

struct Entry {
    id: u64,
    state: CallState,
}

pub struct Calls {
    inner: Mutex<HashMap<ChannelId, Entry>>,
    start: Instant,
    next_id: AtomicU64,
    /// Sem resposta nesse tempo, a chamada acaba como `missed`. Os testes usam um menor.
    pub ring_timeout: Duration,
}

impl Default for Calls {
    fn default() -> Self {
        Self::new(Duration::from_millis(RING_TIMEOUT_MS))
    }
}

impl Calls {
    pub fn new(ring_timeout: Duration) -> Self {
        Self {
            inner: Mutex::default(),
            start: Instant::now(),
            next_id: AtomicU64::new(1),
            ring_timeout,
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// `me` liga para `other` na conversa `channel`.
    pub fn place(&self, channel: ChannelId, me: UserId, other: UserId) -> AppResult<Placed> {
        let now = self.now_ms();
        let mut calls = self.inner.lock().unwrap();
        if let Some(entry) = calls.get_mut(&channel) {
            return match entry.state.phase {
                CallPhase::Ringing if entry.state.caller == me => Ok(Placed::AlreadyRinging),
                CallPhase::Ringing => {
                    entry.state.accept(me, now).map_err(|_| not_ringing())?;
                    Ok(Placed::Accepted)
                }
                CallPhase::Active => Err(AppError::Conflict("a chamada já está em andamento")),
            };
        }
        if calls.values().any(|e| e.state.has(me)) {
            return Err(AppError::Conflict("você já está em outra chamada"));
        }
        if calls.values().any(|e| e.state.has(other)) {
            return Err(AppError::Conflict("a pessoa está em outra chamada"));
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        calls.insert(channel, Entry { id, state: CallState::ring(me, other, now) });
        Ok(Placed::Ringing { id })
    }

    /// Repõe a chamada atendida entre `a` e `b`, que o restart do servidor esqueceu. Não mexe em
    /// quem já está numa chamada. Quem ligou se perdeu: vale `a`.
    pub fn restore(&self, channel: ChannelId, a: UserId, b: UserId) {
        let now = self.now_ms();
        let mut calls = self.inner.lock().unwrap();
        if calls.contains_key(&channel) || calls.values().any(|e| e.state.has(a) || e.state.has(b))
        {
            return;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut state = CallState::ring(a, b, now);
        state.phase = CallPhase::Active;
        calls.insert(channel, Entry { id, state });
    }

    pub fn accept(&self, channel: ChannelId, me: UserId) -> AppResult<()> {
        let now = self.now_ms();
        let mut calls = self.inner.lock().unwrap();
        let entry = calls.get_mut(&channel).ok_or(AppError::NotFound)?;
        entry.state.accept(me, now).map_err(|_| not_ringing())
    }

    /// `me` recusa: a chamada sai do mapa.
    pub fn decline(&self, channel: ChannelId, me: UserId) -> AppResult<CallState> {
        let mut calls = self.inner.lock().unwrap();
        let entry = calls.get(&channel).ok_or(AppError::NotFound)?;
        entry.state.decline(me).map_err(|_| not_ringing())?;
        Ok(calls.remove(&channel).map(|e| e.state).expect("a chamada estava no mapa"))
    }

    /// `me` desliga: a chamada sai do mapa, com o motivo (cancelar, recusar ou desligar).
    pub fn end(&self, channel: ChannelId, me: UserId) -> AppResult<(CallState, CallEndReason)> {
        let mut calls = self.inner.lock().unwrap();
        let entry = calls.remove(&channel).ok_or(AppError::NotFound)?;
        let reason = entry.state.end_reason(me);
        Ok((entry.state, reason))
    }

    /// Tira a chamada `id` se ela ainda toca sem resposta.
    pub fn expire(&self, channel: ChannelId, id: u64) -> Option<CallState> {
        let now = self.now_ms();
        let timeout = u64::try_from(self.ring_timeout.as_millis()).unwrap_or(u64::MAX);
        let mut calls = self.inner.lock().unwrap();
        let entry = calls.get(&channel)?;
        (entry.id == id && entry.state.is_unanswered(now, timeout))
            .then(|| calls.remove(&channel).map(|e| e.state))
            .flatten()
    }

    /// A chamada da conversa foi atendida e não acabou.
    pub fn is_active(&self, channel: ChannelId) -> bool {
        let calls = self.inner.lock().unwrap();
        calls.get(&channel).is_some_and(|e| e.state.phase == CallPhase::Active)
    }

    /// Tira a chamada atendida da conversa (a sala esvaziou).
    pub fn remove_active(&self, channel: ChannelId) -> Option<CallState> {
        let mut calls = self.inner.lock().unwrap();
        let active = calls.get(&channel).is_some_and(|e| e.state.phase == CallPhase::Active);
        if active { calls.remove(&channel).map(|e| e.state) } else { None }
    }

    /// Tira a chamada entre `a` e `b`, em qualquer fase (a amizade acabou).
    pub fn remove_between(&self, a: UserId, b: UserId) -> Option<(ChannelId, CallState)> {
        let mut calls = self.inner.lock().unwrap();
        let channel = *calls.iter().find(|(_, e)| e.state.has(a) && e.state.has(b))?.0;
        calls.remove(&channel).map(|e| (channel, e.state))
    }

    /// A chamada da conversa foi atendida e `user` está nela: pode pegar o token da sala.
    pub fn is_active_for(&self, channel: ChannelId, user: UserId) -> bool {
        let calls = self.inner.lock().unwrap();
        calls.get(&channel).is_some_and(|e| e.state.phase == CallPhase::Active && e.state.has(user))
    }

    /// As chamadas tocando para `user`: (conversa, quem liga).
    pub fn ringing_for(&self, user: UserId) -> Vec<(ChannelId, UserId)> {
        let calls = self.inner.lock().unwrap();
        calls
            .iter()
            .filter(|(_, e)| e.state.rings_for(user))
            .map(|(c, e)| (*c, e.state.caller))
            .collect()
    }
}

fn not_ringing() -> AppError {
    AppError::Conflict("a chamada não está tocando para você")
}

/// O evento `CALL_RING` da chamada de `caller` na conversa `channel`.
pub async fn ring_event(
    state: &AppState,
    channel: ChannelId,
    caller: UserId,
) -> AppResult<ServerEvent> {
    let caller = find_user(&state.db, caller).await?.ok_or(AppError::NotFound)?;
    Ok(ServerEvent::CallRing { channel_id: channel, caller })
}

/// Depois do tempo limite, a chamada `id` acaba como `missed` se ainda tocar.
pub fn spawn_timeout(state: &AppState, channel: ChannelId, id: u64) {
    let state = state.clone();
    tokio::spawn(async move {
        tokio::time::sleep(state.calls.ring_timeout).await;
        if let Some(call) = state.calls.expire(channel, id) {
            finish(&state, channel, &call, CallEndReason::Missed);
        }
    });
}

/// Avisa os dois que a chamada acabou e, se estava atendida, tira os dois da sala. Ela fica
/// registrada na conversa: perdida, ou finalizada se foi atendida.
pub fn finish(state: &AppState, channel: ChannelId, call: &CallState, reason: CallEndReason) {
    let both = [call.caller, call.callee];
    state.hub.send_to(&both, &ServerEvent::CallEnded { channel_id: channel, reason });
    let answered = call.phase == CallPhase::Active;
    if answered {
        for user in both {
            remove_from_room(state, channel, user);
        }
    }
    let (state, call) = (state.clone(), call.clone());
    tokio::spawn(async move {
        if let Err(e) = record_call(&state, channel, call.caller, call.callee, answered).await {
            tracing::warn!("chamada sem registro na conversa: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn ids() -> (ChannelId, ChannelId, UserId, UserId, UserId) {
        let u = |n| UserId(Uuid::from_u128(n));
        (ChannelId(Uuid::from_u128(10)), ChannelId(Uuid::from_u128(11)), u(1), u(2), u(3))
    }

    #[test]
    fn cross_calls_merge_and_repeats_change_nothing() {
        let (dm, _, ana, bia, _) = ids();
        let calls = Calls::default();
        assert!(matches!(calls.place(dm, ana, bia), Ok(Placed::Ringing { .. })));
        assert_eq!(calls.place(dm, ana, bia).unwrap(), Placed::AlreadyRinging);
        assert_eq!(calls.place(dm, bia, ana).unwrap(), Placed::Accepted);
        assert!(calls.is_active_for(dm, ana) && calls.is_active_for(dm, bia));
        assert!(matches!(calls.place(dm, ana, bia), Err(AppError::Conflict(_))));
    }

    #[test]
    fn one_call_per_person() {
        let (dm, other_dm, ana, bia, teo) = ids();
        let calls = Calls::default();
        calls.place(dm, ana, bia).unwrap();
        assert!(matches!(calls.place(other_dm, teo, bia), Err(AppError::Conflict(_))));
        assert!(matches!(calls.place(other_dm, ana, teo), Err(AppError::Conflict(_))));
        assert_eq!(calls.ringing_for(bia), vec![(dm, ana)]);
        assert!(calls.ringing_for(ana).is_empty());
    }

    #[test]
    fn only_an_answered_call_is_active() {
        let (dm, other_dm, ana, bia, _) = ids();
        let calls = Calls::default();
        assert!(!calls.is_active(dm), "sem chamada");
        calls.place(dm, ana, bia).unwrap();
        assert!(!calls.is_active(dm), "ainda tocando");
        calls.accept(dm, bia).unwrap();
        assert!(calls.is_active(dm) && !calls.is_active(other_dm));
    }

    #[test]
    fn remove_between_needs_both() {
        let (dm, _, ana, bia, teo) = ids();
        let calls = Calls::default();
        calls.place(dm, ana, bia).unwrap();
        assert!(calls.remove_between(teo, bia).is_none(), "só a bia está nela");
        assert_eq!(calls.remove_between(bia, ana).map(|(c, _)| c), Some(dm));
        assert!(calls.ringing_for(bia).is_empty());
    }

    #[test]
    fn restore_never_takes_who_is_already_in_a_call() {
        let (dm, other_dm, ana, bia, teo) = ids();
        let calls = Calls::default();
        calls.restore(dm, ana, bia);
        assert!(calls.is_active_for(dm, ana) && calls.is_active_for(dm, bia));
        // Um dos dois já está em outra, seja quem for.
        calls.restore(other_dm, ana, teo);
        calls.restore(other_dm, teo, bia);
        assert!(!calls.is_active(other_dm));
        // A chamada que já existe fica como está.
        let calls = Calls::default();
        calls.place(dm, ana, bia).unwrap();
        calls.restore(dm, ana, bia);
        assert_eq!(calls.ringing_for(bia), vec![(dm, ana)]);
    }

    #[test]
    fn expire_only_takes_the_same_unanswered_call() {
        let (dm, _, ana, bia, _) = ids();
        let calls = Calls::new(Duration::ZERO);
        let Placed::Ringing { id } = calls.place(dm, ana, bia).unwrap() else { panic!() };
        assert!(calls.expire(dm, id + 1).is_none(), "outra chamada");
        assert!(calls.expire(dm, id).is_some());
        let Placed::Ringing { id } = calls.place(dm, ana, bia).unwrap() else { panic!() };
        calls.accept(dm, bia).unwrap();
        assert!(calls.expire(dm, id).is_none(), "atendida não expira");
    }
}
