use chrono::{DateTime, Utc};
use proto::{Message, MessageId, User, UserId};

/// Histórico carregado de um canal, em ordem cronológica e sem duplicatas.
///
/// As mensagens chegam por três caminhos que se sobrepõem: a página inicial do histórico, o
/// `MESSAGE_CREATE` do WebSocket e a recarga `?after=` depois de uma reconexão. Como o UUIDv7 é
/// ordenável por tempo, ordenar por id basta.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MessageLog {
    messages: Vec<Message>,
    /// Ainda há mensagens mais antigas no servidor (vale até uma página voltar incompleta).
    pub has_older: bool,
}

impl MessageLog {
    /// Log a partir da primeira página. `page_full` diz se ela veio com o `limit` inteiro.
    pub fn from_latest(page: Vec<Message>, page_full: bool) -> Self {
        let mut log = Self { messages: Vec::new(), has_older: page_full };
        log.merge(page);
        log
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn oldest_id(&self) -> Option<MessageId> {
        self.messages.first().map(|m| m.id)
    }

    pub fn newest_id(&self) -> Option<MessageId> {
        self.messages.last().map(|m| m.id)
    }

    /// Junta mensagens novas ou antigas. Devolve quantas eram inéditas.
    pub fn merge(&mut self, incoming: impl IntoIterator<Item = Message>) -> usize {
        let mut added = 0;
        for message in incoming {
            match self.messages.binary_search_by_key(&message.id, |m| m.id) {
                Ok(existing) => self.messages[existing] = message,
                Err(pos) => {
                    self.messages.insert(pos, message);
                    added += 1;
                }
            }
        }
        added
    }

    /// Alguém mudou de nome ou de foto: vale também no que já está carregado.
    pub fn update_author(&mut self, user: &User) {
        let authors = self.messages.iter_mut().filter_map(|m| m.author.as_mut());
        for author in authors.filter(|author| author.id == user.id) {
            author.clone_from(user);
        }
    }

    /// Esquece as mensagens de antes de `limit`: o prazo delas acabou, e o servidor já as apagou.
    pub fn forget_before(&mut self, limit: DateTime<Utc>) {
        self.messages.retain(|m| m.created_at >= limit);
    }

    /// Junta uma página `before=` e anota se ainda há mais antigas.
    pub fn merge_older(&mut self, page: Vec<Message>, page_full: bool) {
        self.has_older = page_full;
        self.merge(page);
    }
}

/// As não lidas de uma conversa: as mensagens de outra pessoa depois de `last_read` (sem nada
/// lido, todas). Só conta o que está em `messages`, a página carregada.
pub fn unread_count(messages: &[Message], last_read: Option<MessageId>, me: UserId) -> usize {
    messages
        .iter()
        .filter(|m| Some(m.id) > last_read && m.author.as_ref().is_none_or(|a| a.id != me))
        // A chamada atendida não é novidade para quem estava nela.
        .filter(|m| m.kind != proto::MessageKind::CallEnded)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::ChannelId;
    use uuid::Uuid;

    #[test]
    fn a_finished_call_is_not_unread() {
        let ended = Message { kind: proto::MessageKind::CallEnded, ..msg(1) };
        let missed = Message { kind: proto::MessageKind::CallMissed, ..msg(2) };
        assert_eq!(unread_count(&[ended, missed], None, UserId(Uuid::from_u128(9))), 1);
    }

    fn msg(n: u128) -> Message {
        Message {
            id: MessageId(Uuid::from_u128(n)),
            channel_id: ChannelId(Uuid::nil()),
            author: None,
            content: format!("msg {n}"),
            created_at: Utc::now(),
            edited_at: None,
            kind: Default::default(),
            images: Vec::new(),
        }
    }

    #[test]
    fn a_new_name_reaches_the_loaded_messages_of_that_person() {
        let user = |id, name: &str| User {
            id: UserId(Uuid::from_u128(id)),
            username: "u".into(),
            display_name: name.into(),
            avatar: None,
            status: Default::default(),
        };
        let from = |n, author| Message { author, ..msg(n) };
        let page =
            vec![from(1, Some(user(1, "Ana"))), from(2, Some(user(2, "Bia"))), from(3, None)];
        let mut log = MessageLog::from_latest(page, false);
        log.update_author(&user(1, "Ana Maria"));
        let names: Vec<_> = log
            .messages()
            .iter()
            .map(|m| m.author.as_ref().map(|a| a.display_name.as_str()))
            .collect();
        assert_eq!(names, [Some("Ana Maria"), Some("Bia"), None]);
    }

    fn contents(log: &MessageLog) -> Vec<&str> {
        log.messages().iter().map(|m| m.content.as_str()).collect()
    }

    #[test]
    fn unread_counts_only_others_after_the_last_read() {
        let me = UserId(Uuid::from_u128(7));
        let by = |n, author: u128| Message {
            author: Some(proto::User {
                id: UserId(Uuid::from_u128(author)),
                username: "u".into(),
                display_name: "U".into(),
                avatar: None,
                status: Default::default(),
            }),
            ..msg(n)
        };
        let page = [by(1, 8), by(2, 7), by(3, 8), by(4, 8)];
        assert_eq!(unread_count(&page, None, me), 3);
        assert_eq!(unread_count(&page, Some(MessageId(Uuid::from_u128(2))), me), 2);
        assert_eq!(unread_count(&page, Some(MessageId(Uuid::from_u128(4))), me), 0);
        // As suas próprias não contam, nem depois da última lida.
        assert_eq!(unread_count(&[by(5, 7)], Some(MessageId(Uuid::from_u128(4))), me), 0);
    }

    #[test]
    fn expired_messages_are_forgotten_and_the_limit_itself_stays() {
        let limit = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let at =
            |n, secs| Message { created_at: limit + chrono::Duration::seconds(secs), ..msg(n) };
        let mut log = MessageLog::from_latest(vec![at(1, -1), at(2, 0), at(3, 1)], false);
        log.forget_before(limit);
        assert_eq!(contents(&log), ["msg 2", "msg 3"]);
    }

    #[test]
    fn merges_out_of_order_without_duplicates() {
        let mut log = MessageLog::from_latest(vec![msg(3), msg(4)], true);
        // O MESSAGE_CREATE da 5 chega, e a recarga de reconexão traz a 4 e a 5 de novo.
        assert_eq!(log.merge([msg(5)]), 1);
        assert_eq!(log.merge([msg(4), msg(5), msg(6)]), 1);
        log.merge_older(vec![msg(1), msg(2)], false);
        assert_eq!(contents(&log), ["msg 1", "msg 2", "msg 3", "msg 4", "msg 5", "msg 6"]);
        assert!(!log.has_older);
        assert_eq!(log.oldest_id(), Some(MessageId(Uuid::from_u128(1))));
        assert_eq!(log.newest_id(), Some(MessageId(Uuid::from_u128(6))));
    }
}
