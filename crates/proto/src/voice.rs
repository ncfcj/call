//! Voz: o token para entrar numa sala do Nexus.
//!
//! A mídia nunca passa pelo call-server. O app pede um token (`POST
//! /channels/{id}/voice/nexus-token`) e abre a sinalização com ele (o server a repassa ao Nexus);
//! a mídia vai direto ao Nexus. A sala tem o nome do id do canal de voz, e a identidade do
//! participante é o id do usuário.

use serde::{Deserialize, Serialize};

use crate::{ChannelId, GuildId, SoundId, UserId};

/// Resposta de `POST /channels/{id}/voice/nexus-token`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceTokenResponse {
    /// URL WebSocket da sinalização (`ws://` em desenvolvimento, `wss://` em produção).
    pub url: String,
    /// JWT do Nexus. Vale só para entrar: a sala não pede de novo depois de conectado.
    pub token: String,
    /// Segundos até o token deixar de servir para entrar.
    pub expires_in: u64,
}

/// Onde alguém está na voz, e com que microfone e som. Vai no `SUBSCRIBED` (todos os de um
/// servidor) e em cada `VOICE_STATE_UPDATE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceState {
    pub guild_id: GuildId,
    pub user_id: UserId,
    /// Canal de voz em que a pessoa está; `None` quando acabou de sair.
    pub channel_id: Option<ChannelId>,
    pub muted: bool,
    pub deafened: bool,
    /// Está compartilhando a tela. Ausente num servidor antigo: não.
    #[serde(default)]
    pub screen: bool,
    /// Está com a câmera ligada. Ausente num servidor antigo: não.
    #[serde(default)]
    pub camera: bool,
    /// O som de entrada e o de saída que a pessoa escolheu; `None` é o padrão do app.
    #[serde(default)]
    pub join_sound: Option<SoundId>,
    #[serde(default)]
    pub leave_sound: Option<SoundId>,
    /// Há quantos milissegundos a chamada do canal está em andamento, na hora do envio. É uma
    /// duração, e não uma data, para o relógio errado de um PC não mudar o contador. `None` fora
    /// de um canal e num servidor antigo.
    #[serde(default)]
    pub call_ms: Option<u64>,
    /// Há quantos milissegundos a pessoa está ausente, na hora do envio (duração, como o
    /// `call_ms`). `None`: presente, ou um servidor antigo.
    #[serde(default)]
    pub away_ms: Option<u64>,
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn voice_state_wire_format() {
        let state = VoiceState {
            guild_id: GuildId(Uuid::nil()),
            user_id: UserId(Uuid::nil()),
            channel_id: None,
            muted: true,
            deafened: false,
            screen: true,
            camera: true,
            join_sound: None,
            leave_sound: Some(SoundId(Uuid::nil())),
            call_ms: Some(61_000),
            away_ms: Some(5_000),
        };
        let json = serde_json::to_value(state).unwrap();
        assert_eq!(json["channel_id"], serde_json::Value::Null, "saída = canal nulo");
        assert_eq!(json["muted"], true);
        assert_eq!(json["camera"], true);
        assert_eq!(serde_json::from_value::<VoiceState>(json.clone()).unwrap(), state);
        assert_eq!(json["call_ms"], 61_000);
        assert_eq!(json["away_ms"], 5_000);
        // De um servidor antigo, sem `camera` (desligada), o tempo da chamada e a ausência.
        let mut old = json;
        old.as_object_mut().unwrap().remove("camera");
        old.as_object_mut().unwrap().remove("call_ms");
        old.as_object_mut().unwrap().remove("away_ms");
        let old = serde_json::from_value::<VoiceState>(old).unwrap();
        assert!(!old.camera && old.call_ms.is_none() && old.away_ms.is_none());
    }
}
