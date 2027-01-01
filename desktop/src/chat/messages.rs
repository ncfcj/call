//! A conversa por texto, num canal, numa sala ou privada, e os membros do grupo ao lado.

use iced::widget::column;

use super::{room::with_side, *};

/// A largura da lista de membros.
const MEMBERS_WIDTH: f32 = 240.0;

/// O lugar que a conversa ocupa.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fit {
    /// O miolo inteiro.
    Page,
    /// O painel estreito ao lado da sala.
    Side,
}

/// O texto de uma mensagem: parece texto comum, mas dá para selecionar e copiar.
fn message_text_style(theme: &iced::Theme, status: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: iced::Color::TRANSPARENT.into(),
        border: Border::default(),
        ..text_editor::default(theme, status)
    }
}

/// Onde começam as mensagens novas: a posição da primeira e quantas são.
fn first_new(messages: &[Message], from: Option<MessageId>, me: UserId) -> Option<(usize, usize)> {
    let count = call_core::unread_count(messages, from, me);
    let first = messages.iter().position(|m| {
        Some(m.id) > from
            && m.author.as_ref().is_none_or(|a| a.id != me)
            && m.kind != MessageKind::CallEnded
    })?;
    Some((first, count))
}

impl Chat {
    /// O miolo de um grupo: a sala ou o canal aberto.
    pub(super) fn group_page(&self, guild: GuildId) -> Element<'_, Msg> {
        let channel = self.selected_channel.and_then(|id| {
            self.channels.get(&guild).and_then(|list| list.iter().find(|c| c.id == id))
        });
        let Some(channel) = channel else {
            let empty = text("Escolha uma sala ou um canal na lista.").color(theme::c().muted);
            return center(empty).into();
        };
        if channel.kind == ChannelKind::Voice {
            return self.room_page(guild, channel);
        }
        let chat = self.conversation(
            channel.id,
            move |u| self.display_name(guild, u),
            self.blocked(guild, channel).as_deref(),
            &format!("Mensagem em #{}", channel.name),
            Fit::Page,
        );
        let actions =
            row![].push(self.invite_button(guild)).push(self.members_button(guild)).spacing(4);
        let header = page_header(HASH, &channel.name, actions);
        with_side(header, chat, self.members_open.then(|| self.member_list(guild)))
    }

    /// Por que você não pode escrever neste canal agora.
    pub(super) fn blocked(&self, guild: GuildId, channel: &Channel) -> Option<String> {
        match self.my_timeout(guild) {
            Some(until) => Some(format!("Você está de timeout até {}", until_label(until))),
            None if !channel.can_send => Some("Você não pode escrever neste canal".to_owned()),
            None => None,
        }
    }

    /// Dá para escrever na conversa aberta, e ela está à vista?
    pub(super) fn can_write_here(&self) -> bool {
        let Some(channel) = self.selected_channel.filter(|c| self.chat_visible(*c)) else {
            return false;
        };
        if self.friends_open {
            return self.dm_open.is_some_and(|user| self.is_friend(user));
        }
        let open = self.selected_guild.and_then(|guild| {
            Some((guild, self.channels.get(&guild)?.iter().find(|c| c.id == channel)?))
        });
        open.is_some_and(|(guild, channel)| self.blocked(guild, channel).is_none())
    }

    pub(super) fn is_friend(&self, user: UserId) -> bool {
        friends::relation_with(&self.friends, user) == Relation::Friend
    }

    /// O histórico, o "digitando" e a caixa de texto. `blocked` é o aviso na caixa desligada.
    pub(super) fn conversation<'a>(
        &'a self,
        channel_id: ChannelId,
        name_of: impl Fn(UserId) -> String,
        blocked: Option<&str>,
        placeholder: &str,
        fit: Fit,
    ) -> Element<'a, Msg> {
        let muted = theme::c().muted;
        let (margin, face) = match fit {
            Fit::Page => (16.0, 32.0),
            Fit::Side => (12.0, 28.0),
        };
        // O texto começa depois do avatar (com o anel) e do espaço.
        let indent = face + 4.0 + 10.0;
        let log = self.logs.get(&channel_id);

        let mut list = Column::new().spacing(2).padding(iced::Padding::new(margin).bottom(4));
        if log.is_some_and(|l| l.has_older) {
            list = list.push(
                button("Carregar mensagens antigas")
                    .padding([6, 12])
                    .on_press_maybe((!self.loading_older).then_some(Msg::LoadOlder))
                    .style(theme::secondary_button),
            );
        } else if let Some(days) = self.message_ttl_days.filter(|_| log.is_some()) {
            // Só no começo do histórico: antes disso, ainda há o que carregar.
            let unit = if days == 1 { "dia" } else { "dias" };
            list = list.push(
                text!("Mensagens com mais de {days} {unit} são apagadas.").size(12).color(muted),
            );
        }
        let messages = log.map(MessageLog::messages).unwrap_or_default();
        let may_change = self.may_change(channel_id);
        let new = self
            .new_from
            .filter(|(channel, _)| *channel == channel_id)
            .and_then(|(_, from)| first_new(messages, from, self.me.id));
        for (i, message) in messages.iter().enumerate() {
            let first_of_new = new.is_some_and(|(first, _)| first == i);
            if let Some((_, count)) = new.filter(|_| first_of_new) {
                list = list.push(new_line(count));
            }
            let time = message.created_at.with_timezone(&chrono::Local).format("%H:%M");
            if message.kind != MessageKind::Text {
                // Na conversa privada, `name_of` dá sempre o nome da outra pessoa.
                let (glyph, color, line) = match message.kind {
                    MessageKind::CallEnded => {
                        (PHONE, muted, format!("Chamada com {}", name_of(self.me.id)))
                    }
                    _ => (HANGUP, theme::c().danger, message.content.clone()),
                };
                list = list.push(
                    container(
                        row![
                            icon(glyph, 14.0, color),
                            text(line).size(13).color(muted),
                            text(time.to_string()).size(12).color(muted),
                        ]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                    )
                    .center_x(Length::Fill)
                    .padding([8, 0]),
                );
                continue;
            }
            let id = message.id;
            let words = (!message.text().is_empty()).then(|| -> Element<'a, Msg> {
                match self.texts.get(&id) {
                    Some(content) => text_editor(content)
                        .on_action(move |action| Msg::Select(id, action))
                        .padding(0)
                        .size(15)
                        .line_height(iced::Pixels(22.0))
                        .style(message_text_style)
                        .into(),
                    None => text(message.text()).size(15).line_height(iced::Pixels(22.0)).into(),
                }
            });
            let editor = self.editing.as_ref().filter(|e| e.message == id);
            let words = editor.map(edit::Editing::view).or(words);
            let edited = message.edited_at.is_some() && editor.is_none();
            let body = column![]
                .push(words)
                .push(self.images.of(message, fit))
                .push(edited.then(|| text("editada").size(12).color(muted)))
                .spacing(4);
            let may = may_change.of(message, self.me.id);
            let body =
                if editor.is_some() { body.into() } else { edit::with_actions(body, id, may) };
            let prev = i.checked_sub(1).map(|p| &messages[p]);
            // Depois de um registro de chamada, o nome do autor volta.
            let starts = first_of_new
                || prev.is_some_and(|p| p.kind != MessageKind::Text)
                || starts_group(prev, message);
            if !starts {
                list = list.push(container(body).padding(iced::Padding::ZERO.left(indent)));
                continue;
            }
            // Quem apagou a conta fica sem cor própria: a do id zero, igual para todos.
            let (user, author) = message
                .author
                .as_ref()
                .map_or((UserId(Default::default()), "conta apagada"), |a| (a.id, &a.display_name));
            let face = avatar(user, author, face, false);
            let name = text(author).font(bold());
            let (face, name): (Element<'a, Msg>, Element<'a, Msg>) = match &message.author {
                Some(_) => (opens_card(user, face).into(), opens_card(user, name).into()),
                None => (face, name.into()),
            };
            let head = row![name, text(time.to_string()).size(12).color(muted),]
                .spacing(8)
                .align_y(iced::Alignment::Center);
            list = list.push(
                row![face, column![head, body].width(Length::Fill)]
                    .spacing(10)
                    .padding(iced::Padding::ZERO.top(12)),
            );
        }
        if log.is_some_and(|l| l.messages().is_empty()) {
            list = list.push(text("Ninguém escreveu nada ainda.").color(muted));
        }

        let typing: Vec<String> = self
            .typing
            .active(channel_id, self.now_ms())
            .into_iter()
            .filter(|u| *u != self.me.id)
            .map(&name_of)
            .collect();
        let field = match blocked {
            // Sem `on_input`, a caixa fica desligada.
            Some(why) => text_input(why, &self.draft),
            None => text_input(placeholder, &self.draft).on_input(Msg::Draft).on_submit(Msg::Send),
        };
        let field = field.id(images::FIELD).size(15).padding([11, 14]).style(field_style);
        let attach = blocked.is_none().then(images::pick_button);
        let tray = blocked.is_none().then(|| self.images.tray()).flatten();
        column![
            // Ancorado embaixo: mensagem nova aparece, e carregar as antigas não pula a leitura.
            scroll(list).anchor_bottom().height(Length::Fill).width(Length::Fill),
            container(text(typing_label(&typing).unwrap_or_default()).size(12).color(muted))
                .padding([0.0, margin])
                .height(18),
            container(
                column![]
                    .push(tray)
                    .push(row![].push(attach).push(field).spacing(8).align_y(iced::Center))
                    .spacing(8),
            )
            .padding(iced::Padding::new(margin).top(4)),
        ]
        .width(Length::Fill)
        .into()
    }

    /// "6 no grupo": abre e fecha a lista de membros.
    pub(super) fn members_button(&self, guild: GuildId) -> Element<'_, Msg> {
        let label = match self.members.get(&guild).map_or(0, Vec::len) {
            0 => "Membros".to_owned(),
            count => format!("{count} no grupo"),
        };
        let tone = if self.members_open { Tone::Neutral } else { Tone::Ghost };
        action(PEOPLE, label, Some(Msg::ToggleMembers), tone)
    }

    pub(super) fn member_list(&self, guild: GuildId) -> Element<'_, Msg> {
        let online = self.online.get(&guild);
        let (on, off): (Vec<&Member>, Vec<&Member>) = self
            .members
            .get(&guild)
            .map(|list| list.iter().partition(|m| online.is_some_and(|o| o.contains(&m.user.id))))
            .unwrap_or_default();
        let mut col = Column::new().spacing(2).padding(iced::Padding::new(12.0).top(4));
        for (label, members, is_online) in [("Online", on, true), ("Offline", off, false)] {
            if members.is_empty() {
                continue;
            }
            col = col.push(heading_count(label, members.len()));
            for member in members {
                col = col.push(self.member_row(guild, member, is_online));
            }
        }
        container(scroll(col))
            .width(MEMBERS_WIDTH)
            .height(Length::Fill)
            .style(|_| panel(theme::c().panel))
            .into()
    }

    fn member_row<'a>(
        &'a self,
        guild: GuildId,
        member: &'a Member,
        online: bool,
    ) -> Element<'a, Msg> {
        let muted = theme::c().muted;
        let user = &member.user;
        let timeout = moderation::timed_out(member, chrono::Utc::now());
        let color = if timeout.is_some() || !online { muted } else { theme::c().text };
        let name = user.display_name.as_str();
        let role = role_name(member);
        let name = one_line(name.to_owned(), name, theme::TEXT_SIZE, theme::BODY, Some(color));
        // Embaixo do nome, o cargo e o timeout não roubam o espaço dele.
        let under = match (role, timeout) {
            (_, Some(until)) => Some(format!("timeout até {}", until_label(until))),
            (Some(role), None) => Some(role.to_owned()),
            (None, None) => None,
        };
        let words = column![name].push(under.map(|under| text(under).size(12).color(muted)));
        let line = row![self.face(user, 28.0), words]
            .spacing(8)
            .height(40)
            .align_y(iced::Alignment::Center);
        // Só abre menu quem tem o que fazer com essa pessoa.
        let relation = friends::relation_with(&self.friends, user.id);
        if self.menu_items(guild, user.id).is_empty()
            && !self.streaming(guild, user.id)
            && !friends::can_add(&self.friends, self.me.id, user.id)
            && !matches!(relation, Relation::Outgoing | Relation::Friend)
        {
            opens_card(user.id, line).into()
        } else {
            opens_card(user.id, line).on_right_press(Msg::MemberMenu(guild, user.id)).into()
        }
    }
}

/// "3 novas" e a linha até a borda, antes da primeira que você não tinha visto.
fn new_line<'a>(count: usize) -> Element<'a, Msg> {
    let color = theme::c().accent_text;
    let label = if count == 1 { "1 nova".to_owned() } else { format!("{count} novas") };
    container(
        row![
            text(label).size(12).font(bold()).color(color),
            container(space()).width(Length::Fill).height(1).style(move |_| panel(color)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
    )
    .padding(iced::Padding::ZERO.top(12))
    .into()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    const ME: UserId = UserId(Uuid::from_u128(7));

    fn by(n: u128, author: UserId) -> Message {
        Message {
            id: MessageId(Uuid::from_u128(n)),
            channel_id: ChannelId(Uuid::nil()),
            author: Some(User {
                id: author,
                username: "u".into(),
                display_name: "U".into(),
                avatar: None,
                status: Default::default(),
            }),
            content: "oi".into(),
            created_at: chrono::Utc::now(),
            edited_at: None,
            kind: MessageKind::Text,
            images: Vec::new(),
        }
    }

    #[test]
    fn the_new_line_goes_before_the_first_unread_of_someone_else() {
        let other = UserId(Uuid::from_u128(8));
        let page = [by(1, other), by(2, ME), by(3, other), by(4, other)];
        let read = |n| Some(MessageId(Uuid::from_u128(n)));
        assert_eq!(first_new(&page, read(1), ME), Some((2, 2)));
        assert_eq!(first_new(&page, read(3), ME), Some((3, 1)));
        assert_eq!(first_new(&page, read(4), ME), None);
        // Nunca leu nada: tudo é novo.
        assert_eq!(first_new(&page, None, ME), Some((0, 3)));
    }
}
