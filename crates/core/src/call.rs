//! A chamada privada entre dois amigos: tocando, em chamada e encerrada (ADR 0001). O servidor
//! guarda uma por conversa e decide as transições; o desktop usa a mesma para saber o que mostrar.

use proto::{CallEndReason, UserId};

/// Sem resposta nesse tempo, a chamada acaba como `missed`.
pub const RING_TIMEOUT_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallPhase {
    Ringing,
    Active,
}

/// Uma transição que não vale no estado atual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallError {
    /// Só quem recebe a ligação atende ou recusa, e só enquanto toca.
    NotRingingYou,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallState {
    pub caller: UserId,
    pub callee: UserId,
    pub phase: CallPhase,
    /// Desde quando está na fase atual, em ms.
    pub since_ms: u64,
}

impl CallState {
    pub fn ring(caller: UserId, callee: UserId, now_ms: u64) -> Self {
        Self { caller, callee, phase: CallPhase::Ringing, since_ms: now_ms }
    }

    pub fn has(&self, user: UserId) -> bool {
        user == self.caller || user == self.callee
    }

    /// Está tocando para `user`.
    pub fn rings_for(&self, user: UserId) -> bool {
        self.phase == CallPhase::Ringing && user == self.callee
    }

    /// `by` atende. Ligar de volta enquanto toca para você também atende.
    pub fn accept(&mut self, by: UserId, now_ms: u64) -> Result<(), CallError> {
        if !self.rings_for(by) {
            return Err(CallError::NotRingingYou);
        }
        self.phase = CallPhase::Active;
        self.since_ms = now_ms;
        Ok(())
    }

    /// `by` recusa: só quem recebe, enquanto toca.
    pub fn decline(&self, by: UserId) -> Result<CallEndReason, CallError> {
        if self.rings_for(by) { Ok(CallEndReason::Declined) } else { Err(CallError::NotRingingYou) }
    }

    /// Por que a chamada acaba quando `by` desliga: antes de atender, quem ligou cancela e quem
    /// recebe recusa; em chamada, é desligar.
    pub fn end_reason(&self, by: UserId) -> CallEndReason {
        match self.phase {
            CallPhase::Active => CallEndReason::HungUp,
            CallPhase::Ringing if by == self.caller => CallEndReason::Cancelled,
            CallPhase::Ringing => CallEndReason::Declined,
        }
    }

    /// Tocou `timeout_ms` sem resposta (no app, [`RING_TIMEOUT_MS`]).
    pub fn is_unanswered(&self, now_ms: u64, timeout_ms: u64) -> bool {
        self.phase == CallPhase::Ringing && now_ms.saturating_sub(self.since_ms) >= timeout_ms
    }
}

/// O aviso quando a chamada acaba. Quando é você quem acaba, o app já esqueceu a chamada e não
/// avisa; os casos "Você ..." vêm de outra janela sua. A perdida e a finalizada não têm aviso:
/// elas ficam na conversa, como mensagem.
pub fn ended_notice(reason: CallEndReason, i_called: bool, peer: &str) -> Option<String> {
    Some(match (reason, i_called) {
        (CallEndReason::Declined, true) => format!("{peer} recusou a chamada."),
        (CallEndReason::Declined, false) => "Você recusou a chamada.".to_owned(),
        (CallEndReason::Missed, true) => format!("{peer} não atendeu."),
        (CallEndReason::Missed | CallEndReason::Cancelled, false) => return None,
        (CallEndReason::Cancelled, true) => "Você cancelou a chamada.".to_owned(),
        (CallEndReason::HungUp, _) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn users() -> (UserId, UserId, UserId) {
        (UserId(Uuid::from_u128(1)), UserId(Uuid::from_u128(2)), UserId(Uuid::from_u128(3)))
    }

    #[test]
    fn has_is_only_the_two() {
        let (ana, bia, teo) = users();
        let call = CallState::ring(ana, bia, 0);
        assert!(call.has(ana) && call.has(bia) && !call.has(teo));
    }

    #[test]
    fn only_the_callee_accepts_and_only_while_ringing() {
        let (ana, bia, teo) = users();
        let mut call = CallState::ring(ana, bia, 0);
        assert!(call.rings_for(bia) && !call.rings_for(ana));
        assert_eq!(call.accept(ana, 5), Err(CallError::NotRingingYou));
        assert_eq!(call.accept(teo, 5), Err(CallError::NotRingingYou));
        assert_eq!(call.accept(bia, 5), Ok(()));
        assert_eq!((call.phase, call.since_ms), (CallPhase::Active, 5));
        assert_eq!(call.accept(bia, 6), Err(CallError::NotRingingYou), "já atendida");
    }

    #[test]
    fn decline_is_for_the_callee_while_ringing() {
        let (ana, bia, _) = users();
        let mut call = CallState::ring(ana, bia, 0);
        assert_eq!(call.decline(ana), Err(CallError::NotRingingYou));
        assert_eq!(call.decline(bia), Ok(CallEndReason::Declined));
        call.accept(bia, 1).unwrap();
        assert_eq!(call.decline(bia), Err(CallError::NotRingingYou));
    }

    #[test]
    fn ending_cancels_declines_or_hangs_up() {
        let (ana, bia, _) = users();
        let mut call = CallState::ring(ana, bia, 0);
        assert_eq!(call.end_reason(ana), CallEndReason::Cancelled);
        assert_eq!(call.end_reason(bia), CallEndReason::Declined);
        call.accept(bia, 1).unwrap();
        assert_eq!(call.end_reason(ana), CallEndReason::HungUp);
        assert_eq!(call.end_reason(bia), CallEndReason::HungUp);
    }

    #[test]
    fn rings_unanswered_after_the_timeout_only() {
        let (ana, bia, _) = users();
        let mut call = CallState::ring(ana, bia, 1_000);
        let t = RING_TIMEOUT_MS;
        assert!(!call.is_unanswered(1_000 + t - 1, t));
        assert!(call.is_unanswered(1_000 + t, t));
        assert!(!call.is_unanswered(0, t), "relógio para trás não estoura");
        call.accept(bia, 2_000).unwrap();
        assert!(!call.is_unanswered(1_000_000, t), "em chamada não expira");
    }

    #[test]
    fn each_end_has_its_notice() {
        use CallEndReason::*;
        let notice = |r, i| ended_notice(r, i, "Bia");
        assert_eq!(notice(Declined, true).unwrap(), "Bia recusou a chamada.");
        assert_eq!(notice(Missed, true).unwrap(), "Bia não atendeu.");
        assert_eq!(notice(Missed, false), None, "a perdida fica na conversa");
        assert_eq!(notice(Cancelled, false), None, "a perdida fica na conversa");
        assert_eq!(notice(HungUp, false), None, "a finalizada fica na conversa");
        assert_eq!(notice(HungUp, true), None, "a finalizada fica na conversa");
        assert_eq!(notice(Declined, false).unwrap(), "Você recusou a chamada.");
        assert_eq!(notice(Cancelled, true).unwrap(), "Você cancelou a chamada.");
    }
}
