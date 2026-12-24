use std::collections::BTreeMap;

use proto::{ChannelId, MessageId, ReadState};

/// Até onde você leu cada conversa, igual em todos os seus aparelhos.
///
/// As marcas só andam para a frente. Por isso a ordem em que chegam a lista do servidor, os
/// eventos e o que você lê neste aparelho não muda o resultado.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadMarks {
    read: BTreeMap<ChannelId, MessageId>,
    /// A mensagem mais nova de outra pessoa, de que se sabe.
    newest: BTreeMap<ChannelId, MessageId>,
    /// O que o servidor já sabe. `None` até a primeira lista dele chegar: um servidor antigo não
    /// guarda as marcas, e não há a quem contar.
    told: Option<BTreeMap<ChannelId, MessageId>>,
}

fn advance(marks: &mut BTreeMap<ChannelId, MessageId>, channel: ChannelId, message: MessageId) {
    let mark = marks.entry(channel).or_insert(message);
    *mark = message.max(*mark);
}

impl ReadMarks {
    /// O que ficou guardado neste aparelho.
    pub fn restore(
        read: BTreeMap<ChannelId, MessageId>,
        newest: BTreeMap<ChannelId, MessageId>,
    ) -> Self {
        Self { read, newest, told: None }
    }

    pub fn read(&self) -> &BTreeMap<ChannelId, MessageId> {
        &self.read
    }

    pub fn newest(&self) -> &BTreeMap<ChannelId, MessageId> {
        &self.newest
    }

    pub fn last_read(&self, channel: ChannelId) -> Option<MessageId> {
        self.read.get(&channel).copied()
    }

    /// Há mensagem de outra pessoa depois da última lida?
    pub fn is_unread(&self, channel: ChannelId) -> bool {
        self.newest.get(&channel) > self.read.get(&channel)
    }

    /// Chegou uma mensagem de outra pessoa.
    pub fn arrived(&mut self, channel: ChannelId, message: MessageId) {
        advance(&mut self.newest, channel, message);
    }

    /// Você leu a conversa toda, que vai até `last`.
    pub fn saw(&mut self, channel: ChannelId, last: Option<MessageId>) {
        if let Some(message) = last.max(self.newest.get(&channel).copied()) {
            advance(&mut self.read, channel, message);
        }
    }

    /// `READ_UPDATE`: você leu em outro aparelho (ou é o eco deste).
    pub fn told_elsewhere(&mut self, channel: ChannelId, message: MessageId) {
        advance(&mut self.read, channel, message);
        if let Some(told) = &mut self.told {
            advance(told, channel, message);
        }
    }

    /// A lista do servidor, a cada conexão. O que ela não sabe volta a ser devido: um aviso
    /// anterior pode ter se perdido.
    pub fn sync(&mut self, states: &[ReadState]) {
        let mut told = BTreeMap::new();
        for state in states {
            if let Some(read) = state.read {
                advance(&mut self.read, state.channel_id, read);
                told.insert(state.channel_id, read);
            }
            if let Some(unread) = state.unread {
                self.arrived(state.channel_id, unread);
            }
        }
        // Um canal que saiu da lista (você deixou o servidor) não tem mais o que contar.
        self.read.retain(|channel, _| states.iter().any(|s| s.channel_id == *channel));
        self.newest.retain(|channel, _| states.iter().any(|s| s.channel_id == *channel));
        self.told = Some(told);
    }

    /// O que falta contar ao servidor. Cada marca sai uma vez; se o aviso se perder, a próxima
    /// [`Self::sync`] a traz de volta.
    pub fn take_untold(&mut self) -> Vec<(ChannelId, MessageId)> {
        let Some(told) = &mut self.told else { return Vec::new() };
        let untold: Vec<_> = self
            .read
            .iter()
            .filter(|(channel, read)| told.get(channel) < Some(read))
            .map(|(&channel, &read)| (channel, read))
            .collect();
        told.extend(untold.iter().copied());
        untold
    }

    pub fn forget(&mut self, channel: ChannelId) {
        self.read.remove(&channel);
        self.newest.remove(&channel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn c(n: u128) -> ChannelId {
        ChannelId(Uuid::from_u128(n))
    }

    fn m(n: u128) -> MessageId {
        MessageId(Uuid::from_u128(n))
    }

    fn state(channel: u128, read: Option<u128>, unread: Option<u128>) -> ReadState {
        ReadState { channel_id: c(channel), read: read.map(m), unread: unread.map(m) }
    }

    #[test]
    fn a_message_is_unread_until_seen_here_or_elsewhere() {
        let mut marks = ReadMarks::default();
        assert!(!marks.is_unread(c(1)));
        marks.arrived(c(1), m(5));
        assert!(marks.is_unread(c(1)));
        marks.saw(c(1), None);
        assert_eq!((marks.is_unread(c(1)), marks.last_read(c(1))), (false, Some(m(5))));

        marks.arrived(c(1), m(8));
        marks.told_elsewhere(c(1), m(7));
        assert!(marks.is_unread(c(1)), "leu só até a 7");
        marks.told_elsewhere(c(1), m(8));
        assert!(!marks.is_unread(c(1)));
        // A sua própria mensagem, mais nova que a dos outros, também conta como lida.
        marks.saw(c(1), Some(m(9)));
        assert_eq!(marks.last_read(c(1)), Some(m(9)));
        marks.saw(c(2), None);
        assert_eq!(marks.last_read(c(2)), None, "nada a ler");
    }

    #[test]
    fn nothing_goes_back() {
        let mut marks = ReadMarks::default();
        marks.arrived(c(1), m(5));
        marks.arrived(c(1), m(4));
        marks.saw(c(1), Some(m(3)));
        assert_eq!(marks.last_read(c(1)), Some(m(5)));
        marks.told_elsewhere(c(1), m(2));
        marks.sync(&[state(1, Some(1), None)]);
        assert_eq!(marks.last_read(c(1)), Some(m(5)));
        assert_eq!(marks.newest().get(&c(1)), Some(&m(5)));
    }

    #[test]
    fn the_server_is_told_once_and_again_after_a_lost_notice() {
        let mut marks = ReadMarks::restore([(c(1), m(5))].into(), BTreeMap::new());
        assert_eq!(marks.take_untold(), [], "servidor antigo: não há a quem contar");
        marks.sync(&[state(1, Some(3), None), state(2, Some(4), Some(6)), state(3, None, None)]);
        assert!(marks.is_unread(c(2)));
        assert_eq!(marks.take_untold(), [(c(1), m(5))]);
        assert_eq!(marks.take_untold(), []);

        marks.sync(&[state(1, Some(3), None), state(2, Some(4), Some(6)), state(3, None, None)]);
        assert_eq!(marks.take_untold(), [(c(1), m(5))], "o aviso se perdeu");
        marks.told_elsewhere(c(2), m(6));
        assert_eq!(marks.take_untold(), [], "o servidor já sabe");
        marks.saw(c(3), Some(m(1)));
        assert_eq!(marks.take_untold(), [(c(3), m(1))]);
    }

    #[test]
    fn channels_you_left_are_forgotten() {
        let mut marks =
            ReadMarks::restore([(c(1), m(5)), (c(2), m(5))].into(), [(c(1), m(6))].into());
        marks.sync(&[state(2, Some(5), None)]);
        assert_eq!(marks.read(), &[(c(2), m(5))].into());
        assert!(marks.newest().is_empty());
        marks.arrived(c(2), m(6));
        marks.forget(c(2));
        assert!(marks.read().is_empty() && marks.newest().is_empty());
    }
}
