//! Editar e apagar as suas mensagens: os botões que aparecem com o mouse em cima e a caixa que toma
//! o lugar do texto.

use iced::widget::column;

use super::*;

const FIELD: &str = "editar-mensagem";

/// A mensagem que você está mudando.
pub(super) struct Editing {
    pub(super) channel: ChannelId,
    pub(super) message: MessageId,
    content: text_editor::Content,
    /// O texto de antes: salvar sem mudar nada só fecha a caixa.
    before: String,
    saving: bool,
}

#[derive(Debug, Clone)]
pub enum EditMsg {
    Start(MessageId),
    Typed(text_editor::Action),
    Save,
    Saved(MessageId, Res<Message>),
    Cancel,
    /// Pergunta antes de apagar.
    Delete(MessageId),
    Deleted(ChannelId, MessageId, Res<()>),
}

impl Chat {
    pub(super) fn on_edit(&mut self, msg: EditMsg) -> Task<Msg> {
        match msg {
            EditMsg::Start(message) => {
                let Some((channel, text)) = self.open_message(message) else {
                    return Task::none();
                };
                let mut content = text_editor::Content::with_text(text);
                content.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                let before = content.text();
                self.editing = Some(Editing { channel, message, content, before, saving: false });
                return iced::widget::operation::focus(FIELD);
            }
            EditMsg::Typed(action) => {
                if let Some(editing) = &mut self.editing {
                    editing.content.perform(action);
                }
            }
            EditMsg::Save => return self.save_edit(),
            EditMsg::Saved(id, Ok(message)) => {
                let closed = self.editing.take_if(|e| e.message == id).is_some();
                self.message_edited(message);
                if closed {
                    return to_composer();
                }
            }
            EditMsg::Saved(id, Err(err)) => {
                // O que foi digitado continua na caixa.
                if let Some(editing) = self.editing.as_mut().filter(|e| e.message == id) {
                    editing.saving = false;
                }
                self.report(&err);
            }
            EditMsg::Cancel => {
                self.editing = None;
                return to_composer();
            }
            EditMsg::Delete(message) => {
                if let Some((channel, _)) = self.open_message(message) {
                    self.confirm = Some(Confirm::DeleteMessage(channel, message));
                }
            }
            EditMsg::Deleted(channel, message, Ok(())) => {
                return self.message_deleted(channel, message);
            }
            EditMsg::Deleted(_, _, Err(err)) => self.report(&err),
        }
        Task::none()
    }

    /// O canal e o texto de uma mensagem da conversa aberta.
    fn open_message(&self, id: MessageId) -> Option<(ChannelId, &str)> {
        let channel = self.selected_channel?;
        Some((channel, self.logs.get(&channel)?.get(id)?.text()))
    }

    fn save_edit(&mut self) -> Task<Msg> {
        let Some(editing) = self.editing.as_mut().filter(|e| !e.saving) else {
            return Task::none();
        };
        let text = editing.content.text();
        if text == editing.before {
            self.editing = None;
            return to_composer();
        }
        let (channel, message) = (editing.channel, editing.message);
        let images = self.logs.get(&channel).and_then(|log| log.get(message));
        let images = images.map_or(0, |m| m.images.len());
        // O Enter da caixa vira "\r\n" no Windows.
        let text = text.replace("\r\n", "\n");
        if let Err(why) = message_content(&text, images) {
            self.notify(why);
            return Task::none();
        }
        editing.saving = true;
        self.call(
            move |api| async move { api.edit_message(channel, message, &text).await },
            move |res| Msg::Edit(EditMsg::Saved(message, res)),
        )
    }

    pub(super) fn delete_message(&self, channel: ChannelId, message: MessageId) -> Task<Msg> {
        self.call(
            move |api| async move { api.delete_message(channel, message).await },
            move |res| Msg::Edit(EditMsg::Deleted(channel, message, res)),
        )
    }

    /// O texto de uma mensagem mudou, aqui ou em outro lugar.
    pub(super) fn message_edited(&mut self, message: Message) {
        let channel = message.channel_id;
        if let Some(log) = self.logs.get_mut(&channel) {
            log.update(message);
        }
        self.renew_texts(channel);
    }

    /// Uma mensagem foi apagada. Se era a última, só o servidor sabe qual passou a ser.
    pub(super) fn message_deleted(&mut self, channel: ChannelId, message: MessageId) -> Task<Msg> {
        let gone = self.logs.get_mut(&channel).and_then(|log| log.remove(message));
        if let Some(gone) = gone {
            self.images.close_if_of(&gone);
        }
        self.confirm.take_if(|c| *c == Confirm::DeleteMessage(channel, message));
        let unread = self.marks.retract(channel, message);
        if self.dms.iter().any(|d| d.last_message_id == Some(message)) {
            // As conversas trazem junto até onde você leu.
            self.load_dms()
        } else if unread {
            self.load_reads()
        } else {
            Task::none()
        }
    }

    /// Solta os textos da conversa aberta que mudaram; o [`sync_texts`] os refaz.
    pub(super) fn renew_texts(&mut self, channel: ChannelId) {
        if self.selected_channel == Some(channel)
            && let Some(log) = self.logs.get(&channel)
        {
            self.texts.retain(|id, old| log.get(*id).is_some_and(|m| m.text() == old.text()));
        }
    }

    /// A edição acaba quando a conversa muda, a mensagem some ou você não pode mais mudá-la.
    pub(super) fn check_editing(&mut self) {
        let Some(Editing { channel, message, .. }) = self.editing else { return };
        let message = self.logs.get(&channel).and_then(|log| log.get(message));
        let may = message.is_some_and(|m| self.may_change(channel).of(m, self.me.id).edit);
        if !may || self.selected_channel != Some(channel) {
            self.editing = None;
        }
    }

    /// O que você pode fazer agora com as suas mensagens de `channel`.
    pub(super) fn may_change(&self, channel: ChannelId) -> MayChange {
        if let Some(dm) = self.dms.iter().find(|d| d.channel_id == channel) {
            return MayChange::in_private(self.is_friend(dm.user.id));
        }
        let found = self.channels.values().flatten().find(|c| c.id == channel);
        found.map_or(MayChange { edit: false, delete: false }, |c| {
            MayChange::in_guild(c.can_modify, self.my_timeout(c.guild_id).is_some())
        })
    }
}

impl Editing {
    /// A caixa no lugar do texto: o Enter salva, o Shift+Enter quebra a linha e o Esc cancela.
    pub(super) fn view(&self) -> Element<'_, Msg> {
        let send = |msg| (!self.saving).then_some(Msg::Edit(msg));
        let field = text_editor(&self.content)
            .id(FIELD)
            .on_action(|action| Msg::Edit(EditMsg::Typed(action)))
            .key_binding(binding)
            .padding([8, 10])
            .size(15)
            .line_height(iced::Pixels(22.0))
            .max_height(240)
            .wrapping(text::Wrapping::WordOrGlyph)
            .style(editor_style);
        let save = button(text("Salvar").size(13))
            .padding([6, 12])
            .on_press_maybe(send(EditMsg::Save))
            .style(theme::primary_button);
        let hint = text("Enter salva, Shift+Enter quebra a linha, Esc cancela.")
            .size(12)
            .color(theme::c().muted);
        let actions = row![save, small_button("Cancelar", send(EditMsg::Cancel)), hint]
            .spacing(8)
            .align_y(iced::Center);
        column![field, actions.wrap()].spacing(6).into()
    }
}

/// Fechada a caixa, o próximo texto é uma mensagem nova.
fn to_composer() -> Task<Msg> {
    iced::widget::operation::focus(images::FIELD)
}

fn binding(press: text_editor::KeyPress) -> Option<text_editor::Binding<Msg>> {
    use iced::keyboard::{Key, key::Named};
    let enter = press.key == Key::Named(Named::Enter) && !press.modifiers.shift();
    if enter && matches!(press.status, text_editor::Status::Focused { .. }) {
        return Some(text_editor::Binding::Custom(Msg::Edit(EditMsg::Save)));
    }
    text_editor::Binding::from_key_press(press)
}

/// A mensagem com os botões de mudá-la, que só aparecem com o mouse em cima dela.
pub(super) fn with_actions<'a>(
    body: Column<'a, Msg>,
    id: MessageId,
    may: MayChange,
) -> Element<'a, Msg> {
    if !may.edit && !may.delete {
        return body.into();
    }
    let action = |glyph, label, msg| {
        // Da altura de uma linha de texto: o que passar da mensagem seria cortado.
        let face = button(center(icon(glyph, 14.0, theme::c().text)))
            .width(28)
            .height(22)
            .padding(0)
            .on_press(Msg::Edit(msg))
            .style(theme::secondary_button);
        tip(face, label, tooltip::Position::Top)
    };
    let edit = may.edit.then(|| action(PENCIL, "Editar", EditMsg::Start(id)));
    let delete = may.delete.then(|| action(TRASH, "Apagar", EditMsg::Delete(id)));
    // O fundo tapa o texto comprido: sem ele, pedaços de letra sobram entre os botões.
    let actions = container(row![].push(edit).push(delete).spacing(4))
        .padding(iced::Padding::ZERO.left(8))
        .style(|_| panel(theme::c().background));
    let actions = container(actions).align_right(Length::Fill);
    iced::widget::hover(body.width(Length::Fill), actions)
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{
        super::{images::tests::chat, profile::tests::api_error},
        *,
    };

    fn mid(n: u128) -> MessageId {
        MessageId(Uuid::from_u128(n))
    }

    /// A conversa aberta com um amigo (2), com a mensagem 1 minha, a 2 dele e a 3 minha.
    fn talking() -> Chat {
        let mut chat = chat();
        let channel = chat.selected_channel.unwrap();
        let friend = chat.friends[0].user.clone();
        let message = |n, author: &User| Message {
            id: mid(n),
            channel_id: channel,
            author: Some(author.clone()),
            content: format!("texto {n}"),
            created_at: chrono::Utc::now(),
            edited_at: None,
            kind: MessageKind::Text,
            images: Vec::new(),
        };
        let page = vec![message(1, &chat.me), message(2, &friend), message(3, &chat.me)];
        chat.dms = vec![Dm { channel_id: channel, user: friend, last_message_id: Some(mid(3)) }];
        let _ = chat.update(Msg::Page(channel, Page::Latest, Ok(page)));
        chat
    }

    fn edit(chat: &mut Chat, msg: EditMsg) {
        let _ = chat.update(Msg::Edit(msg));
    }

    fn paste(chat: &mut Chat, typed: &str) {
        let paste = text_editor::Edit::Paste(Arc::new(typed.to_owned()));
        edit(chat, EditMsg::Typed(text_editor::Action::Edit(paste)));
    }

    fn edited(chat: &Chat, n: u128, text: &str) -> Message {
        let log = &chat.logs[&chat.selected_channel.unwrap()];
        let edited_at = Some(chrono::Utc::now());
        Message { content: text.into(), edited_at, ..log.get(mid(n)).unwrap().clone() }
    }

    #[test]
    fn a_saved_edit_changes_the_text_on_screen() {
        let mut chat = talking();
        edit(&mut chat, EditMsg::Start(mid(1)));
        paste(&mut chat, "!");
        assert_eq!(chat.editing.as_ref().unwrap().content.text(), "texto 1!", "no fim do texto");
        edit(&mut chat, EditMsg::Save);
        assert!(chat.editing.as_ref().unwrap().saving);

        edit(&mut chat, EditMsg::Saved(mid(1), Err(api_error())));
        let open = chat.editing.as_ref().unwrap();
        assert_eq!((open.content.text().as_str(), open.saving), ("texto 1!", false));
        assert!(chat.notice.is_some());

        let message = edited(&chat, 1, "texto 1!");
        edit(&mut chat, EditMsg::Saved(mid(1), Ok(message)));
        assert!(chat.editing.is_none());
        assert_eq!(chat.texts[&mid(1)].text(), "texto 1!");
        // De outro aparelho, pelo evento.
        let message = edited(&chat, 3, "outro");
        let _ = chat.apply(ServerEvent::MessageUpdate(message));
        let _ = chat.update(Msg::Tick);
        assert_eq!(chat.texts[&mid(3)].text(), "outro");
    }

    #[test]
    fn saving_without_a_change_or_an_empty_text_sends_nothing() {
        let mut chat = talking();
        edit(&mut chat, EditMsg::Start(mid(1)));
        edit(&mut chat, EditMsg::Typed(text_editor::Action::SelectAll));
        paste(&mut chat, " ");
        edit(&mut chat, EditMsg::Save);
        assert!(!chat.editing.as_ref().unwrap().saving && chat.notice.is_some());
        edit(&mut chat, EditMsg::Typed(text_editor::Action::SelectAll));
        paste(&mut chat, "texto 1");
        edit(&mut chat, EditMsg::Save);
        assert!(chat.editing.is_none());
    }

    #[test]
    fn the_box_closes_when_there_is_nothing_left_to_edit() {
        let channel = talking().selected_channel.unwrap();
        let gone = ServerEvent::MessageDelete { channel_id: channel, message_id: mid(1) };
        let mut chat = talking();
        // A mensagem de outra pessoa nem abre.
        edit(&mut chat, EditMsg::Start(mid(2)));
        assert!(chat.editing.is_none());

        for out in [
            Msg::Escape,
            Msg::OpenDm(UserId(Uuid::from_u128(9))),
            Msg::Gateway(gateway::Event::Server(gone)),
        ] {
            let mut chat = talking();
            edit(&mut chat, EditMsg::Start(mid(1)));
            assert!(chat.editing.is_some());
            let _ = chat.update(out.clone());
            assert!(chat.editing.is_none(), "{out:?}");
        }
        edit(&mut chat, EditMsg::Start(mid(1)));
        chat.friends[0].relation = Relation::None;
        let _ = chat.update(Msg::Tick);
        assert!(chat.editing.is_none(), "não são mais amigos");
    }

    #[test]
    fn a_deleted_message_leaves_with_its_image_and_its_question() {
        let mut chat = talking();
        let channel = chat.selected_channel.unwrap();
        let image =
            proto::MessageImage { id: proto::ImageId(Uuid::from_u128(5)), width: 2, height: 2 };
        let message = Message { images: vec![image], ..edited(&chat, 3, "olha") };
        let _ = chat.apply(ServerEvent::MessageUpdate(message));
        let _ = chat.update(Msg::Image(ImageMsg::Open(image, chrono::Utc::now())));
        edit(&mut chat, EditMsg::Delete(mid(3)));
        assert_eq!(chat.confirm, Some(Confirm::DeleteMessage(channel, mid(3))));

        edit(&mut chat, EditMsg::Deleted(channel, mid(1), Ok(())));
        assert!(chat.images.viewing() && chat.confirm.is_some(), "era outra");
        edit(&mut chat, EditMsg::Deleted(channel, mid(3), Ok(())));
        assert!(!chat.images.viewing() && chat.confirm.is_none());
        assert_eq!(chat.logs[&channel].messages().len(), 1);
    }

    #[test]
    fn back_online_the_newest_page_takes_what_was_deleted_meanwhile() {
        let mut chat = talking();
        let channel = chat.selected_channel.unwrap();
        let page = vec![edited(&chat, 2, "mudou"), edited(&chat, 3, "texto 3")];
        let _ = chat.update(Msg::Page(channel, Page::Refresh(Some(mid(3))), Ok(page)));
        assert_eq!(chat.logs[&channel].messages().len(), 2);
        assert!(!chat.logs[&channel].has_older);
        assert_eq!(chat.texts[&mid(2)].text(), "mudou");
    }

    #[test]
    fn the_rights_come_from_the_channel_the_timeout_and_the_friendship() {
        let mut chat = talking();
        let guild = GuildId(Uuid::from_u128(1));
        let room = ChannelId(Uuid::from_u128(50));
        let channel = |can_modify| Channel {
            id: room,
            guild_id: guild,
            name: "geral".into(),
            kind: ChannelKind::Text,
            position: 0,
            can_send: false,
            can_modify,
        };
        let may = |edit, delete| MayChange { edit, delete };
        assert_eq!(chat.may_change(room), may(false, false), "canal desconhecido");
        chat.channels.insert(guild, vec![channel(true)]);
        assert_eq!(chat.may_change(room), may(true, true));
        let until = Some(chrono::Utc::now() + chrono::Duration::hours(1));
        let (user, role) = (chat.me.clone(), Role::Member);
        let me = Member { user, is_owner: false, role, timeout_until: until };
        chat.members.insert(guild, vec![me]);
        assert_eq!(chat.may_change(room), may(false, true));
        chat.channels.insert(guild, vec![channel(false)]);
        assert_eq!(chat.may_change(room), may(false, false));
        let dm = chat.selected_channel.unwrap();
        chat.friends.clear();
        assert_eq!(chat.may_change(dm), may(false, true));
    }
}
