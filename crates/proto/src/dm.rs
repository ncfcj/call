//! Conversas privadas (ADR 0001): um canal sem servidor entre dois amigos. As mensagens usam as
//! rotas de sempre (`GET`/`POST /channels/{id}/messages`).

use serde::{Deserialize, Serialize};

use crate::{ChannelId, MessageId, User, UserId};

/// Uma conversa sua (`GET /dms` e `POST /dms`): o canal e a outra pessoa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dm {
    pub channel_id: ChannelId,
    pub user: User,
    /// A última mensagem, enviada ou recebida; `None` numa conversa ainda vazia.
    #[serde(default)]
    pub last_message_id: Option<MessageId>,
}

/// Por que a chamada privada acabou (`CALL_ENDED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallEndReason {
    /// Quem recebeu recusou.
    Declined,
    /// Quem ligou desligou antes de atenderem.
    Cancelled,
    /// Tocou 30 s sem resposta.
    Missed,
    /// Um dos dois desligou a chamada atendida, a sala esvaziou ou a amizade acabou.
    HungUp,
}

/// `POST /dms`: abre (ou devolve) a conversa com um amigo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenDmRequest {
    pub user_id: UserId,
}
