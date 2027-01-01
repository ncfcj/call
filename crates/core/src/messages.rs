use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use proto::{Message, MessageId, MessageKind, User, UserId};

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
    /// As apagadas: uma página pedida antes do apagamento pode chegar depois dele.
    deleted: BTreeSet<MessageId>,
}

impl MessageLog {
    /// Log a partir da primeira página. `page_full` diz se ela veio com o `limit` inteiro.
    pub fn from_latest(page: Vec<Message>, page_full: bool) -> Self {
        let mut log = Self { has_older: page_full, ..Self::default() };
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

    pub fn get(&self, id: MessageId) -> Option<&Message> {
        self.position(id).ok().map(|pos| &self.messages[pos])
    }

    fn position(&self, id: MessageId) -> Result<usize, usize> {
        self.messages.binary_search_by_key(&id, |m| m.id)
    }

    /// Junta mensagens novas ou antigas. Devolve quantas eram inéditas.
    ///
    /// As respostas e os eventos podem chegar fora de ordem: a edição mais nova vence, e uma
    /// mensagem apagada não volta.
    pub fn merge(&mut self, incoming: impl IntoIterator<Item = Message>) -> usize {
        let mut added = 0;
        for message in incoming {
            match self.position(message.id) {
                Ok(pos) if message.edited_at >= self.messages[pos].edited_at => {
                    self.messages[pos] = message;
                }
                Err(pos) if !self.deleted.contains(&message.id) => {
                    self.messages.insert(pos, message);
                    added += 1;
                }
                _ => {}
            }
        }
        added
    }

    /// O texto de uma mensagem mudou. Uma que não está carregada é ignorada: entrar sozinha, antes
    /// das vizinhas, abriria um buraco no histórico.
    pub fn update(&mut self, message: Message) {
        if self.get(message.id).is_some() {
            self.merge([message]);
        }
    }

    /// Tira uma mensagem apagada.
    pub fn remove(&mut self, id: MessageId) -> Option<Message> {
        self.deleted.insert(id);
        self.position(id).ok().map(|pos| self.messages.remove(pos))
    }

    /// Troca as mensagens mais novas pela página recente do servidor, que já traz o que foi editado
    /// ou apagado sem este aparelho saber. `newest` é a última que havia quando ela foi pedida: o
    /// que veio depois fica.
    pub fn refresh(&mut self, page: Vec<Message>, page_full: bool, newest: Option<MessageId>) {
        // Numa página incompleta, não há nada mais antigo no servidor.
        let oldest = page.first().map(|m| m.id).filter(|_| page_full);
        // Entre o que havia e a página pode faltar um pedaço: recomeça dela.
        let gap = oldest > newest;
        self.messages.retain(|m| {
            Some(m.id) > newest
                || page.iter().any(|new| new.id == m.id)
                || ((..oldest).contains(&Some(m.id)) && !gap)
        });
        if gap || !page_full {
            self.has_older = page_full;
        }
        self.merge(page);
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

/// O que você pode fazer agora com as suas próprias mensagens de uma conversa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MayChange {
    pub edit: bool,
    pub delete: bool,
}

impl MayChange {
    /// Num canal de grupo. Um texto novo fala com os outros, e o timeout o barra; apagar só tira o
    /// que é seu.
    pub fn in_guild(can_modify: bool, timed_out: bool) -> Self {
        Self { edit: can_modify && !timed_out, delete: can_modify }
    }

    /// Numa conversa privada, com quem ainda é amigo ou não.
    pub fn in_private(friends: bool) -> Self {
        Self { edit: friends, delete: true }
    }

    /// O mesmo para `message`: de outra pessoa, ou o registro de uma chamada, não se muda nada.
    pub fn of(self, message: &Message, me: UserId) -> Self {
        let mine = message.author.as_ref().is_some_and(|a| a.id == me);
        let allowed = mine && message.kind == MessageKind::Text;
        Self { edit: self.edit && allowed, delete: self.delete && allowed }
    }
}

/// As não lidas de uma conversa: as mensagens de outra pessoa depois de `last_read` (sem nada
/// lido, todas). Só conta o que está em `messages`, a página carregada.
pub fn unread_count(messages: &[Message], last_read: Option<MessageId>, me: UserId) -> usize {
    messages
        .iter()
        .filter(|m| Some(m.id) > last_read && m.author.as_ref().is_none_or(|a| a.id != me))
        // A chamada atendida não é novidade para quem estava nela.
        .filter(|m| m.kind != MessageKind::CallEnded)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::ChannelId;
    use uuid::Uuid;

    #[test]
    fn a_finished_call_is_not_unread() {
        let ended = Message { kind: MessageKind::CallEnded, ..msg(1) };
        let missed = Message { kind: MessageKind::CallMissed, ..msg(2) };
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

    fn by(n: u128, author: u128) -> Message {
        Message {
            author: Some(proto::User {
                id: UserId(Uuid::from_u128(author)),
                username: "u".into(),
                display_name: "U".into(),
                avatar: None,
                status: Default::default(),
            }),
            ..msg(n)
        }
    }

    fn contents(log: &MessageLog) -> Vec<&str> {
        log.messages().iter().map(|m| m.content.as_str()).collect()
    }

    #[test]
    fn unread_counts_only_others_after_the_last_read() {
        let me = UserId(Uuid::from_u128(7));
        let page = [by(1, 8), by(2, 7), by(3, 8), by(4, 8)];
        assert_eq!(unread_count(&page, None, me), 3);
        assert_eq!(unread_count(&page, Some(MessageId(Uuid::from_u128(2))), me), 2);
        assert_eq!(unread_count(&page, Some(MessageId(Uuid::from_u128(4))), me), 0);
        // As suas próprias não contam, nem depois da última lida.
        assert_eq!(unread_count(&[by(5, 7)], Some(MessageId(Uuid::from_u128(4))), me), 0);
    }

    #[test]
    fn only_your_own_texts_change_and_only_while_you_may() {
        let may = |edit, delete| MayChange { edit, delete };
        assert_eq!(MayChange::in_guild(true, false), may(true, true));
        assert_eq!(MayChange::in_guild(true, true), may(false, true), "de timeout");
        assert_eq!(MayChange::in_guild(false, false), may(false, false));
        assert_eq!(MayChange::in_private(true), may(true, true));
        assert_eq!(MayChange::in_private(false), may(false, true), "não são mais amigos");

        let me = UserId(Uuid::from_u128(7));
        for rights in [may(true, true), may(false, true), may(true, false)] {
            assert_eq!(rights.of(&by(1, 7), me), rights);
            let call = Message { kind: MessageKind::CallMissed, ..by(1, 7) };
            for not_mine in [by(1, 8), msg(1), call] {
                assert_eq!(rights.of(&not_mine, me), may(false, false));
            }
        }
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

    fn id(n: u128) -> MessageId {
        MessageId(Uuid::from_u128(n))
    }

    /// A mensagem `n` editada no segundo `secs`.
    fn edited(n: u128, secs: i64) -> Message {
        let edited_at = DateTime::from_timestamp(secs, 0);
        Message { edited_at, content: format!("edit {n} {secs}"), ..msg(n) }
    }

    #[test]
    fn the_newest_edit_wins_whatever_the_order() {
        let mut log = MessageLog::from_latest(vec![msg(1), msg(2)], true);
        log.update(edited(1, 20));
        log.update(edited(1, 10));
        log.merge([msg(1), msg(2)]);
        assert_eq!(contents(&log), ["edit 1 20", "msg 2"]);
        log.update(edited(1, 30));
        assert_eq!(log.get(id(1)).unwrap().content, "edit 1 30");
        // Uma que não está carregada não entra sozinha.
        log.update(edited(9, 30));
        assert_eq!((log.messages().len(), log.get(id(9))), (2, None));
    }

    #[test]
    fn a_deleted_message_does_not_come_back_in_a_late_page() {
        let mut log = MessageLog::from_latest(vec![msg(2), msg(3)], true);
        assert_eq!(log.remove(id(2)).unwrap().content, "msg 2");
        assert_eq!(log.remove(id(1)), None, "ainda não carregada");
        assert_eq!(log.merge([msg(1), msg(2), msg(4)]), 1);
        log.update(edited(2, 10));
        log.refresh(vec![msg(1), msg(2), msg(3)], false, Some(id(4)));
        assert_eq!(contents(&log), ["msg 3"]);
    }

    #[test]
    fn a_refresh_takes_what_was_deleted_and_keeps_what_it_does_not_cover() {
        let log = MessageLog::from_latest((1..=5).map(msg).collect(), true);
        // A 4 foi apagada e a 3, editada, sem este aparelho saber. A 7 chegou durante a busca, que
        // não a trouxe, e a 5 foi editada de novo depois dela.
        let mut seen = log.clone();
        seen.merge([msg(7)]);
        seen.update(edited(5, 20));
        seen.refresh(vec![edited(3, 10), edited(5, 10), msg(6)], true, Some(id(5)));
        let expected = ["msg 1", "msg 2", "edit 3 10", "edit 5 20", "msg 6", "msg 7"];
        assert_eq!(contents(&seen), expected);
        assert!(seen.has_older);

        // Página incompleta: é tudo o que existe.
        let mut short = log.clone();
        short.refresh(vec![msg(3)], false, Some(id(5)));
        assert_eq!((contents(&short), short.has_older), (vec!["msg 3"], false));
        short.refresh(Vec::new(), false, Some(id(3)));
        assert!(short.messages().is_empty(), "apagaram todas");

        // Todo o histórico carregado continua assim.
        let mut whole = MessageLog { has_older: false, ..log };
        whole.refresh(vec![msg(5), msg(6)], true, Some(id(5)));
        assert_eq!((whole.messages().len(), whole.has_older), (6, false));
    }

    #[test]
    fn a_refresh_far_ahead_starts_over_instead_of_hiding_a_gap() {
        let mut log = MessageLog::from_latest(vec![msg(1), msg(2)], false);
        log.refresh(vec![msg(8), msg(9)], true, Some(id(2)));
        assert_eq!((contents(&log), log.has_older), (vec!["msg 8", "msg 9"], true));
        let mut empty = MessageLog::default();
        empty.refresh(vec![msg(1)], true, None);
        assert_eq!((contents(&empty), empty.has_older), (vec!["msg 1"], true));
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
