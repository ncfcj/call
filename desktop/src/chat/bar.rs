//! A barra de cima: o "Ir para…" e, em chamada, onde você está, quem fala e os controles.

use iced::widget::column;

use super::*;

/// Abaixo disto, a barra encurta os textos para tudo caber.
const NARROW: f32 = 1200.0;
/// O campo do "Ir para…".
pub(super) const JUMP_FIELD: &str = "ir-para";
const JUMP_RESULTS: usize = 8;

/// Aonde o "Ir para…" leva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Channel(GuildId, ChannelId),
    Person(UserId),
}

/// Um destino do "Ir para…".
struct Destination {
    place: Place,
    glyph: &'static [u8],
    name: String,
    /// O grupo do canal ou o @ da pessoa.
    context: String,
    unread: bool,
}

/// Os que combinam com o que foi digitado: primeiro os que começam assim, depois os que contêm;
/// sem nada digitado, os que têm mensagem nova na frente.
fn matching(mut all: Vec<Destination>, query: &str) -> Vec<Destination> {
    let query = query.trim().to_lowercase();
    all.retain(|d| d.name.to_lowercase().contains(&query));
    all.sort_by_key(|d| {
        let starts = !query.is_empty() && d.name.to_lowercase().starts_with(&query);
        (!starts, !d.unread)
    });
    all.truncate(JUMP_RESULTS);
    all
}

/// "Bruno falando" ou "Bruno e mais 1 falando"; sem ninguém falando, nada.
fn speaking_label(names: &[&str], narrow: bool) -> Option<String> {
    let short = |name| ellipsize(name, 110.0, |s| text_width(s, theme::TEXT_SIZE, bold())).0;
    match (names, narrow) {
        ([], _) => None,
        ([one], true) => Some(short(one)),
        ([one, rest @ ..], true) => Some(format!("{} +{}", short(one), rest.len())),
        ([one], false) => Some(format!("{} falando", short(one))),
        ([one, rest @ ..], false) => Some(format!("{} e mais {} falando", short(one), rest.len())),
    }
}

impl Chat {
    pub(super) fn top_bar(&self) -> Element<'_, Msg> {
        let narrow = self.window.width < NARROW;
        let muted = theme::c().muted;
        let jump = button(
            row![
                icon(SEARCH, 16.0, muted),
                text("Ir para…").color(muted).width(Length::Fill),
                text("Ctrl+K").size(12).color(muted),
            ]
            .spacing(8)
            .height(Length::Fill)
            .align_y(iced::Alignment::Center),
        )
        .width(if narrow { 200 } else { 236 })
        .height(32)
        .padding([0, 10])
        .on_press(Msg::Jump(true))
        .style(|theme, status| button::Style {
            border: Border {
                color: theme::c().field_border,
                width: 1.0,
                radius: theme::RADIUS.into(),
            },
            ..theme::ghost_button(theme, status)
        });
        let bar = row![jump, space().width(Length::Fill)]
            .push(self.call_chip(narrow))
            .push(self.call_in_bar())
            .spacing(6)
            .align_y(iced::Alignment::Center);
        column![container(bar).padding([0, 12]).center_y(47), divider()].into()
    }

    /// Onde você está e o que importa agora: quem fala, ou o problema da voz. O clique leva até lá.
    fn call_chip(&self, narrow: bool) -> Option<Element<'_, Msg>> {
        let c = theme::c();
        let ringing = self.dm_call.as_ref().filter(|d| d.i_called() && !d.active());
        let (glyph, name, channel) = match (&self.call, ringing) {
            (Some(call), _) => (
                if call.guild.is_some() { ROOM } else { PHONE },
                self.call_name(call),
                Some(call.channel),
            ),
            (None, Some(dm)) => (PHONE, format!("Chamando {}…", dm.peer.display_name), None),
            (None, None) => return None,
        };
        let room = if narrow { 100.0 } else { 180.0 };
        let (name, _) = ellipsize(&name, room, |s| text_width(s, theme::TEXT_SIZE, bold()));
        let line = |glyph, label: String, color| {
            row![
                icon(glyph, 16.0, color),
                text(label).font(bold()).color(color).wrapping(text::Wrapping::None)
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center)
        };
        let now = self.call.as_ref().and_then(|call| match call.status {
            voice::Status::Connecting => Some(line(CLOCK, "Conectando…".into(), c.muted)),
            voice::Status::Reconnecting if narrow => {
                Some(line(ALERT, "Voltando…".into(), c.warning))
            }
            voice::Status::Reconnecting => {
                Some(line(ALERT, "A conexão caiu. Voltando…".into(), c.warning))
            }
            voice::Status::NoUplink => Some(line(ALERT, "Seu áudio não sai".into(), c.warning)),
            voice::Status::Connected => match self.board.played() {
                Some(played) => {
                    let room = if narrow { 110.0 } else { 220.0 };
                    let measure = |s: &str| text_width(s, theme::TEXT_SIZE, bold());
                    Some(line(SOUNDBOARD, ellipsize(played, room, measure).0, c.text))
                }
                None => {
                    let names: Vec<&str> = call
                        .participants
                        .iter()
                        .filter(|p| call.speaking.contains(&p.identity))
                        .map(|p| p.name.as_str())
                        .collect();
                    let room = if narrow { 110.0 } else { 220.0 };
                    let measure = |s: &str| text_width(s, theme::TEXT_SIZE, bold());
                    let music = || {
                        let title = self.music.now_playing(call.channel)?;
                        Some(line(MUSIC, ellipsize(title, room, measure).0, c.muted))
                    };
                    speaking_label(&names, narrow)
                        .map(|label| line(WAVE, label, c.speaking))
                        .or_else(music)
                }
            },
        });
        let content =
            row![icon(glyph, 16.0, c.text), text(name).font(bold()).wrapping(text::Wrapping::None)]
                .push(channel.and_then(|channel| self.call_time(channel)).map(time_text))
                .push(now)
                .spacing(8)
                .height(Length::Fill)
                .align_y(iced::Alignment::Center);
        let chip = button(content).height(32).padding([0, 10]).on_press(Msg::GoToVoice).style(
            |theme, status| match status {
                button::Status::Hovered => theme::secondary_button(theme, status),
                _ => button::Style {
                    background: Some(theme::c().panel.into()),
                    ..theme::secondary_button(theme, status)
                },
            },
        );
        Some(tip(chip, "Ir para a chamada", tooltip::Position::Bottom))
    }

    /// O nome da sala ou, na chamada privada, da outra pessoa.
    fn call_name(&self, call: &Call) -> String {
        match call.guild {
            Some(guild) => self
                .channels
                .get(&guild)
                .and_then(|list| list.iter().find(|c| c.id == call.channel))
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            None => self.dm_call.as_ref().map(|d| d.peer.display_name.clone()).unwrap_or_default(),
        }
    }

    /// Os controles na barra: só em chamada ou chamando alguém.
    fn call_in_bar(&self) -> Option<Element<'_, Msg>> {
        let calling = self.dm_call.as_ref().is_some_and(|d| d.i_called() || d.active());
        match &self.call {
            Some(call) => Some(self.call_buttons(call).push(leave_button(call)).into()),
            None if calling => Some(action(HANGUP, "Desligar", Some(Msg::EndCall), Tone::Danger)),
            None => None,
        }
    }

    /// Microfone, som, câmera, tela e, na sala de um grupo, o quadro de áudios, a música e o "Volto
    /// logo".
    /// Os mesmos na barra e na tela cheia.
    pub(super) fn call_buttons(&self, call: &Call) -> iced::widget::Row<'_, Msg> {
        let controls = self.controls;
        let muted = controls.mic_shown_muted();
        let off = |off| if off { Tone::Off } else { Tone::Neutral };
        let on = |on| if on { Tone::On } else { Tone::Neutral };
        let (ready, sharing, filming) = (call.can_share(), call.sharing(), call.camera_on());
        let share = if sharing { Msg::ShareMenu } else { Msg::SharePicker(true) };
        let mut buttons = row![
            icon_button(
                if muted { MIC_OFF } else { MIC },
                if muted { "Ligar o microfone" } else { "Desligar o microfone" },
                Some(Msg::ToggleMute),
                off(muted),
            ),
            icon_button(
                if controls.deafened { HEADSET_OFF } else { HEADSET },
                if controls.deafened { "Ligar o som" } else { "Desligar o som" },
                Some(Msg::ToggleDeaf),
                off(controls.deafened),
            ),
            icon_button(
                if filming { CAMERA } else { CAMERA_OFF },
                if filming { "Desligar a câmera" } else { "Ligar a câmera" },
                call.can_film().then_some(Msg::ToggleCamera),
                on(filming),
            ),
            icon_button(
                SCREEN,
                if sharing { "Opções da transmissão" } else { "Transmitir a tela" },
                ready.then_some(share),
                on(sharing),
            ),
        ]
        .spacing(6);
        // Uma conversa privada não é de grupo nenhum, e a ausência, o quadro e a música são.
        if call.guild.is_some() {
            let board = Msg::Board(BoardMsg::Open);
            let music = Msg::Music(MusicMsg::Open);
            let playing = self.music.has_player(call.channel);
            let away = if controls.away {
                "Voltar"
            } else {
                "Volto logo: fecha o microfone e avisa os outros"
            };
            buttons = buttons
                .push(icon_button(SOUNDBOARD, "Quadro de áudios", Some(board), Tone::Neutral))
                .push(icon_button(MUSIC, "Música", Some(music), on(playing)))
                .push(icon_button(MUG, away, ready.then_some(Msg::ToggleAway), on(controls.away)));
        }
        buttons
    }

    /// Tudo que dá para abrir pelo "Ir para…".
    fn destinations(&self) -> Vec<Destination> {
        let channels = self.guilds.iter().flat_map(|guild| {
            let list = self.channels.get(&guild.id).map(Vec::as_slice).unwrap_or_default();
            list.iter().map(|channel| Destination {
                place: Place::Channel(guild.id, channel.id),
                glyph: if channel.kind == ChannelKind::Voice { ROOM } else { HASH },
                name: channel.name.clone(),
                context: guild.name.clone(),
                unread: self.marks.is_unread(channel.id),
            })
        });
        let friends = self.friends.iter().filter(|r| r.relation == Relation::Friend);
        let people = friends.map(|r| Destination {
            place: Place::Person(r.user.id),
            glyph: CHAT,
            name: r.user.display_name.clone(),
            context: format!("@{}", r.user.username),
            unread: self
                .dms
                .iter()
                .any(|d| d.user.id == r.user.id && self.dm_unread(d.channel_id) > 0),
        });
        people.chain(channels).collect()
    }

    /// Aonde o Enter leva: o primeiro da lista.
    pub(super) fn first_match(&self, query: &str) -> Option<Place> {
        matching(self.destinations(), query).first().map(|d| d.place)
    }

    pub(super) fn jump_dialog<'a>(&'a self, query: &'a str) -> Element<'a, Msg> {
        let found = matching(self.destinations(), query);
        let field = text_input("Ir para uma sala, um canal ou uma pessoa", query)
            .id(JUMP_FIELD)
            .on_input(Msg::JumpText)
            .on_submit(Msg::JumpFirst)
            .padding([10, 12])
            .style(field_style);
        let empty = found.is_empty().then(|| text("Nada com esse nome.").color(theme::c().muted));
        let rows = found.into_iter().enumerate().map(|(i, d)| {
            let c = theme::c();
            let font = if d.unread { bold() } else { theme::BODY };
            button(
                row![
                    icon(d.glyph, 16.0, c.muted),
                    text(d.name).font(font).wrapping(text::Wrapping::None),
                    text(d.context).size(12).color(c.muted).wrapping(text::Wrapping::None),
                ]
                .spacing(8)
                .height(Length::Fill)
                .align_y(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .height(36)
            .padding([0, 12])
            .on_press(Msg::JumpTo(d.place))
            // O primeiro é o do Enter.
            .style(if i == 0 { theme::secondary_button } else { theme::ghost_button })
            .into()
        });
        container(column![field, Column::with_children(rows)].push(empty).spacing(8))
            .padding(12)
            .width(480)
            .clip(true)
            .style(|_| card_style())
            .into()
    }
}

/// "Sair" da sala ou "Desligar" a chamada privada: o único vermelho cheio da barra.
pub(super) fn leave_button<'a>(call: &Call) -> Element<'a, Msg> {
    let (glyph, label, msg) = match call.guild {
        Some(_) => (DOOR, "Sair", Msg::LeaveVoice),
        None => (HANGUP, "Desligar", Msg::EndCall),
    };
    container(action(glyph, label, Some(msg), Tone::Danger))
        .padding(iced::Padding::ZERO.left(10))
        .into()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn to(name: &str, unread: bool) -> Destination {
        Destination {
            place: Place::Person(UserId(Uuid::nil())),
            glyph: CHAT,
            name: name.to_owned(),
            context: String::new(),
            unread,
        }
    }

    fn names(found: &[Destination]) -> Vec<&str> {
        found.iter().map(|d| d.name.as_str()).collect()
    }

    #[test]
    fn jump_puts_who_starts_with_the_query_first() {
        let all = || vec![to("Sala do jogo", true), to("jogos", false), to("geral", true)];
        assert_eq!(names(&matching(all(), "JOG")), ["jogos", "Sala do jogo"]);
        assert_eq!(names(&matching(all(), " geral ")), ["geral"]);
        assert!(matching(all(), "nada").is_empty());
    }

    #[test]
    fn jump_without_a_query_shows_the_unread_first_and_a_few() {
        let found = matching(vec![to("a", false), to("b", true), to("c", false)], "");
        assert_eq!(names(&found), ["b", "a", "c"]);
        let many = (0..20).map(|i| to(&i.to_string(), false)).collect();
        assert_eq!(matching(many, "").len(), JUMP_RESULTS);
    }

    #[test]
    fn escape_closes_the_jump_and_nothing_below_it() {
        let me = User {
            id: UserId(Uuid::nil()),
            username: "ana".into(),
            display_name: "Ana".into(),
            avatar: None,
            status: Default::default(),
        };
        let mut chat = Chat::new(ApiClient::new("http://localhost"), me).0;
        chat.audio_dialog = Some((Vec::new(), Vec::new()));
        let _ = chat.handle(Msg::Jump(true));
        let _ = chat.handle(Msg::JumpText("ger".into()));
        let _ = chat.escape();
        assert!(chat.jump.is_none() && chat.audio_dialog.is_some());
    }

    #[test]
    fn the_bar_says_who_is_speaking() {
        assert_eq!(speaking_label(&[], false), None);
        assert_eq!(speaking_label(&["Bruno"], false).unwrap(), "Bruno falando");
        assert_eq!(speaking_label(&["Bruno"], true).unwrap(), "Bruno");
        assert_eq!(speaking_label(&["Bia", "Davi", "Eva"], false).unwrap(), "Bia e mais 2 falando");
        assert_eq!(speaking_label(&["Bia", "Davi"], true).unwrap(), "Bia +1");
    }
}
