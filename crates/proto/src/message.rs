//! Mensagens de canais de texto: corpos de REST, paginação do histórico e regras de validação.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    ChannelId, ImageId, MessageId, MessageImage, User,
    image::{IMAGE_ONLY, MAX_IMAGES},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: MessageId,
    pub channel_id: ChannelId,
    /// `None` quando a conta do autor foi apagada.
    pub author: Option<User>,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub edited_at: Option<DateTime<Utc>>,
    /// Sem o campo (servidor antigo), é texto. Um client que não conhece o tipo mostra o
    /// `content`, que traz a frase pronta.
    #[serde(default)]
    pub kind: MessageKind,
    /// As imagens, na ordem em que aparecem.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<MessageImage>,
}

impl Message {
    /// O texto para mostrar junto das imagens: vazio numa mensagem só com elas.
    pub fn text(&self) -> &str {
        if !self.images.is_empty() && self.content == IMAGE_ONLY { "" } else { &self.content }
    }
}

/// O que a mensagem é.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    #[default]
    Text,
    /// Chamada privada que acabou sem ser atendida; o autor é quem ligou.
    CallMissed,
    /// Chamada privada atendida que acabou; o autor é quem ligou.
    CallEnded,
}

/// `POST /channels/{id}/messages`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateMessageRequest {
    /// Pode ficar vazio se houver imagem.
    pub content: String,
    /// As imagens já enviadas por `POST /channels/{id}/images`, neste canal e por esta pessoa.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageId>,
}

/// `PATCH /channels/{id}/messages/{message}`: o texto novo de uma mensagem sua. As imagens ficam.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateMessageRequest {
    /// Pode ficar vazio se a mensagem tiver imagem.
    pub content: String,
}

/// `PUT /channels/{id}/read`: a última mensagem que você viu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkReadRequest {
    pub message_id: MessageId,
}

/// Até onde você leu um canal ou uma conversa privada (`GET /users/@me/reads`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadState {
    pub channel_id: ChannelId,
    /// `None` numa conversa privada que nenhum aparelho marcou ainda.
    pub read: Option<MessageId>,
    /// A mensagem mais nova de outra pessoa depois de `read`, se houver.
    pub unread: Option<MessageId>,
}

/// Query de `GET /channels/{id}/messages`.
///
/// - Sem cursor: as `limit` mensagens mais recentes.
/// - `before`: as `limit` imediatamente anteriores a esse id (rolar o histórico para cima).
/// - `after`: as `limit` imediatamente posteriores (recuperar o que perdeu ao reconectar).
///
/// A resposta vem sempre em ordem cronológica (da mais antiga para a mais nova).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MessagesQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<MessageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<MessageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

pub const MESSAGE_LEN: std::ops::RangeInclusive<usize> = 1..=4000;
pub const MESSAGES_PAGE_DEFAULT: u32 = 50;
pub const MESSAGES_PAGE_MAX: u32 = 100;

/// Valida o conteúdo de uma mensagem. Espaços nas pontas são mantidos, mas uma mensagem só de
/// espaços é recusada.
pub fn validate_message_content(content: &str) -> Result<(), &'static str> {
    if content.trim().is_empty() {
        return Err("a mensagem não pode ficar vazia");
    }
    if !MESSAGE_LEN.contains(&content.chars().count()) {
        return Err("a mensagem pode ter no máximo 4000 caracteres");
    }
    Ok(())
}

/// O texto que uma mensagem com `images` imagens guarda, ou por que ela não pode ser enviada.
pub fn message_content(content: &str, images: usize) -> Result<&str, &'static str> {
    if images > MAX_IMAGES {
        return Err("cabem até 4 imagens por mensagem");
    }
    if images > 0 && content.trim().is_empty() {
        return Ok(IMAGE_ONLY);
    }
    validate_message_content(content).map(|()| content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_without_kind_is_text() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001",
            "channel_id":"00000000-0000-0000-0000-000000000002","author":null,"content":"oi",
            "created_at":"2026-01-01T00:00:00Z","edited_at":null}"#;
        let m: Message = serde_json::from_str(json).unwrap();
        assert_eq!(m.kind, MessageKind::Text);
        let missed = Message { kind: MessageKind::CallMissed, ..m };
        assert!(serde_json::to_string(&missed).unwrap().contains(r#""kind":"call_missed""#));
    }

    #[test]
    fn only_a_message_with_images_can_have_no_text() {
        assert!(message_content(" ", 0).is_err());
        assert_eq!(message_content("oi", 0), Ok("oi"));
        assert_eq!(message_content(" \n", 1), Ok(IMAGE_ONLY));
        assert_eq!(message_content("olha", MAX_IMAGES), Ok("olha"));
        assert!(message_content("olha", MAX_IMAGES + 1).is_err());
        assert!(message_content(&"a".repeat(4001), 1).is_err());
    }

    #[test]
    fn the_stand_in_text_only_hides_beside_an_image() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001",
            "channel_id":"00000000-0000-0000-0000-000000000002","author":null,"content":"[imagem]",
            "created_at":"2026-01-01T00:00:00Z","edited_at":null}"#;
        let typed: Message = serde_json::from_str(json).unwrap();
        assert_eq!(typed.text(), IMAGE_ONLY, "alguém digitou isso");
        assert!(!serde_json::to_string(&typed).unwrap().contains("images"));
        let image = MessageImage { id: ImageId(uuid::Uuid::nil()), width: 2, height: 1 };
        let sent = Message { images: vec![image], ..typed };
        assert_eq!(sent.text(), "");
        assert_eq!(Message { content: "olha".into(), ..sent }.text(), "olha");
    }

    #[test]
    fn content_rules() {
        assert!(validate_message_content("oi").is_ok());
        assert!(validate_message_content("   ").is_err());
        assert!(validate_message_content(&"a".repeat(4000)).is_ok());
        assert!(validate_message_content(&"a".repeat(4001)).is_err());
    }
}
