//! As conversas privadas: os amigos, os pedidos de amizade e a conversa com cada um.

use iced::widget::column;

use super::{messages::Fit, *};

/// Quanto a coluna de amigos cresce numa janela larga.
const PEOPLE_WIDTH: f32 = 760.0;

impl Chat {
    /// Os pedidos de amizade e os amigos, os online primeiro; ou a conversa aberta.
    pub(super) fn conversations_page(&self) -> Element<'_, Msg> {
        if let Some(page) = self.dm_open.and_then(|user| self.dm_page(user)) {
            return page;
        }
        let lists = friends::groups(&self.friends);
        let empty = lists.friends.is_empty();
        let mut col = Column::new().spacing(2);
        for request in &lists.incoming {
            col = col.push(request_card(request));
        }
        let (on, off): (Vec<&Relationship>, Vec<&Relationship>) =
            friends::by_recent(lists.friends, &self.dms).into_iter().partition(|r| r.online);
        for (label, people) in [("Online", on), ("Offline", off)] {
            if people.is_empty() {
                continue;
            }
            col = col.push(small_title(format!("{label}, {}", people.len())));
            for friend in people {
                col = col.push(self.friend_row(friend));
            }
        }
        if !lists.outgoing.is_empty() {
            col = col.push(small_title("Pedidos enviados".to_owned()));
            for request in &lists.outgoing {
                col = col.push(sent_row(request));
            }
        }
        let body: Element<'_, Msg> = if empty && lists.incoming.is_empty() {
            let words = column![
                text("Nenhum amigo ainda").size(20).font(theme::TITLE),
                text("Peça amizade pelo nome de usuário para conversar e ligar.")
                    .color(theme::c().muted),
            ]
            .spacing(4)
            .align_x(iced::Alignment::Center);
            // Os pedidos enviados continuam à vista.
            column![container(words).center_x(Length::Fill).padding(48), col].into()
        } else {
            col.into()
        };
        let body = container(body).padding([8, 24]).max_width(PEOPLE_WIDTH);
        let add =
            action(PERSON_PLUS, "Adicionar amigo", Some(Msg::FriendDialog(true)), Tone::Primary);
        column![
            page_header(CHAT, "Conversas", add),
            scroll(container(body).center_x(Length::Fill)).height(Length::Fill),
        ]
        .into()
    }

    fn friend_row<'a>(&'a self, friend: &'a Relationship) -> Element<'a, Msg> {
        let user = &friend.user;
        let c = theme::c();
        let dm = self.dms.iter().find(|d| d.user.id == user.id);
        let unread = dm.map_or(0, |d| self.dm_unread(d.channel_id));
        let name = user.display_name.as_str();
        let color = if friend.online { c.text } else { c.muted };
        let about = self.about(user, dm, unread > 0);
        let words = column![
            one_line(name.to_owned(), name, theme::TEXT_SIZE, bold(), Some(color)),
            one_line(about.clone(), about, 13.0, theme::BODY, Some(c.muted)),
        ]
        .spacing(2)
        .width(Length::Fill);
        let call = (friend.online && self.can_call(user.id))
            .then(|| icon_button(PHONE, "Ligar", Some(Msg::CallUser(user.id)), Tone::Neutral));
        let line = row![avatar(user.id, name, 36.0, false), words]
            .push((unread > 0).then(|| count_badge(unread)))
            .push(call)
            .spacing(12)
            .height(Length::Fill)
            .align_y(iced::Alignment::Center);
        let line = button(line)
            .width(Length::Fill)
            .height(56)
            .padding([0, 12])
            .on_press(Msg::OpenDm(user.id))
            .style(theme::ghost_button);
        mouse_area(line).on_right_press(Msg::FriendMenu(user.id)).into()
    }

    /// Embaixo do nome: a mensagem nova, a sala em que a pessoa está, a última mensagem já
    /// carregada ou, sem nada disso, o @.
    fn about(&self, user: &User, dm: Option<&Dm>, unread: bool) -> String {
        let last = dm
            .and_then(|d| self.logs.get(&d.channel_id))
            .and_then(|log| log.messages().iter().rev().find(|m| m.kind == MessageKind::Text))
            .map(|m| {
                let mine = m.author.as_ref().is_some_and(|a| a.id == self.me.id);
                let line = m.content.lines().next().unwrap_or_default();
                if mine { format!("Você: {line}") } else { line.to_owned() }
            });
        match (unread, last, self.room_of(user.id)) {
            (true, Some(last), _) | (false, Some(last), None) => last,
            (_, _, Some(room)) => format!("Em {room}"),
            (_, None, None) => format!("@{}", user.username),
        }
    }

    /// O nome da sala em que alguém está, num grupo que vocês dois têm.
    fn room_of(&self, user: UserId) -> Option<&str> {
        let (guild, channel) = self
            .voice_states
            .iter()
            .find_map(|(guild, states)| Some((guild, states.get(&user)?.channel_id?)))?;
        let room = self.channels.get(guild)?.iter().find(|c| c.id == channel)?;
        Some(&room.name)
    }

    /// A conversa com `user`. Em chamada (ou chamando), os blocos dos dois tomam o miolo e a
    /// conversa vai para o lado. Desfeita a amizade, o histórico fica e a caixa de texto desliga.
    fn dm_page(&self, user: UserId) -> Option<Element<'_, Msg>> {
        let dm = self.dms.iter().find(|d| d.user.id == user);
        let friend = self.friends.iter().find(|r| r.user.id == user);
        let person = dm.map(|d| &d.user).or(friend.map(|r| &r.user))?;
        let Some(dm) = dm else {
            let wait = center(text("Abrindo a conversa…").color(theme::c().muted));
            return Some(column![page_header(CHAT, &person.display_name, space()), wait].into());
        };
        let friends = friend.is_some_and(|r| r.relation == Relation::Friend);
        let blocked = (!friends).then_some("Vocês não são mais amigos");
        let name = person.display_name.clone();
        let call = self
            .dm_call
            .as_ref()
            .filter(|c| c.channel == dm.channel_id && (c.active() || c.i_called()));
        let fit = if call.is_some() { Fit::Side } else { Fit::Page };
        let placeholder = format!("Mensagem para {name}");
        let chat =
            self.conversation(dm.channel_id, move |_| name.clone(), blocked, &placeholder, fit);
        if let Some(call) = call {
            return Some(self.dm_call_page(call, chat));
        }
        // Tocando para você nesta conversa, ligar atende.
        let free =
            self.dm_call.as_ref().is_none_or(|c| c.channel == dm.channel_id && c.ringing_me());
        let place = (friends && free).then_some(Msg::PlaceCall(dm.channel_id));
        let profile = row![
            avatar(user, &person.display_name, 24.0, false),
            text!("@{}", person.username).size(12).color(theme::c().muted),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        let actions =
            row![opens_card(user, profile), action(PHONE, "Ligar", place, Tone::Neutral),]
                .spacing(12)
                .align_y(iced::Alignment::Center);
        Some(column![page_header(CHAT, &person.display_name, actions), chat].into())
    }

    /// Não faz sentido ligar de novo para quem já está em chamada (ou chamando) com você.
    pub(super) fn can_call(&self, user: UserId) -> bool {
        self.dm_call.as_ref().is_none_or(|c| c.peer.id != user)
    }
}

fn small_title<'a>(label: String) -> Element<'a, Msg> {
    container(text(label).size(12).color(theme::c().muted))
        .padding(iced::Padding::ZERO.top(16).left(12).bottom(4))
        .into()
}

/// Quem é, com o nome e o @ embaixo.
fn who<'a>(user: &'a User, title: String) -> iced::widget::Row<'a, Msg> {
    let words = column![
        one_line(title.clone(), title, theme::TEXT_SIZE, bold(), None),
        text!("@{}", user.username).size(13).color(theme::c().muted),
    ]
    .spacing(2)
    .width(Length::Fill);
    row![avatar(user.id, &user.display_name, 36.0, false), words]
        .spacing(12)
        .align_y(iced::Alignment::Center)
}

/// Um pedido recebido, com as duas respostas à vista.
fn request_card(request: &Relationship) -> Element<'_, Msg> {
    let user = &request.user;
    let plain =
        |label, msg, tone: Tone| button(label).padding([8, 14]).on_press(msg).style(tone.style());
    let line = who(user, format!("{} quer a sua amizade", user.display_name))
        .push(plain("Aceitar", Msg::AcceptFriend(user.id), Tone::Primary))
        .push(plain("Recusar", Msg::CancelFriend(user.id), Tone::Neutral));
    let card = container(line).padding(12).style(|_| container::Style {
        border: Border { color: theme::c().divider, width: 1.0, radius: theme::RADIUS_BIG.into() },
        ..container::Style::default()
    });
    let card = mouse_area(card).on_right_press(Msg::FriendMenu(user.id));
    container(card).padding(iced::Padding::ZERO.top(12)).into()
}

fn sent_row(request: &Relationship) -> Element<'_, Msg> {
    let user = &request.user;
    let line = who(user, user.display_name.clone()).push(icon_button(
        X,
        "Cancelar o pedido",
        Some(Msg::CancelFriend(user.id)),
        Tone::Neutral,
    ));
    let line = container(line).padding([0, 12]).center_y(56);
    mouse_area(line).on_right_press(Msg::FriendMenu(user.id)).into()
}
