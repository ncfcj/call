//! A sala: os blocos das pessoas, a tela assistida, a página de quem ainda não entrou e o painel
//! ao lado (a conversa da sala ou os membros). A chamada privada usa os mesmos blocos.

use iced::widget::column;

use super::{bar::leave_button, list::VoiceRow, messages::Fit, *};

/// O espaço entre os blocos.
const GAP: f32 = 12.0;
/// O bloco de quem está só com a voz, no maior tamanho.
const TILE: iced::Size = iced::Size { width: 312.0, height: 196.0 };
/// Com uma câmera ligada, os blocos podem crescer até aqui.
const TILE_FILMING: iced::Size = iced::Size { width: 764.0, height: 480.0 };
/// O bloco na fila embaixo de uma tela assistida.
const THUMB: iced::Size = iced::Size { width: 132.0, height: 92.0 };
/// A largura do painel ao lado.
const SIDE_PANEL: f32 = 280.0;
/// Quantos avatares aparecem na página de quem ainda não entrou.
const LOBBY_FACES: usize = 6;

/// Uma pessoa na área dos blocos.
#[derive(Clone)]
struct Seat {
    user: UserId,
    name: String,
    identity: String,
    me: bool,
    /// Já entrou: na chamada privada, o outro ainda pode não ter atendido.
    here: bool,
    /// "ausente há 5 min", se está.
    away: Option<String>,
}

/// O tamanho de `count` blocos em `area`, sem passar de `largest`: a grade que deixa o bloco
/// maior, com quantos por linha.
#[allow(clippy::cast_precision_loss)] // contagens pequenas
fn tile_grid(area: iced::Size, count: usize, largest: iced::Size) -> (usize, iced::Size) {
    let ratio = largest.width / largest.height;
    let mut best = (1, iced::Size::ZERO);
    for cols in 1..=count.max(1) {
        let rows = count.max(1).div_ceil(cols);
        let width = (area.width - GAP * (cols - 1) as f32) / cols as f32;
        let height = (area.height - GAP * (rows - 1) as f32) / rows as f32;
        let height = height.min(width / ratio).min(largest.height).max(0.0);
        // Do mesmo tamanho, ganha a grade com menos linhas.
        if height >= best.1.height {
            best = (cols, iced::Size::new(height * ratio, height));
        }
    }
    best
}

/// O que se passa na sala, para quem ainda não entrou.
fn lobby_words(rows: &[VoiceRow]) -> (String, String) {
    let first = |name: &str| name.split_whitespace().next().unwrap_or(name).to_owned();
    let title = match rows.len() {
        0 => "Ninguém na sala ainda".to_owned(),
        1 => "1 pessoa na sala".to_owned(),
        n => format!("{n} pessoas na sala"),
    };
    let sharing: Vec<_> =
        rows.iter().filter(|r| r.screen.is_some()).map(|r| first(&r.name)).collect();
    let line = match sharing.as_slice() {
        _ if rows.is_empty() => "Entre, e o grupo vê que você está aqui.".to_owned(),
        [] => String::new(),
        [one] => format!("{one} está transmitindo a tela."),
        many => format!("{} estão transmitindo a tela.", join_names(many)),
    };
    (title, line)
}

/// "Ana, Bia e Caio".
fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [start @ .., last] => format!("{} e {last}", start.join(", ")),
    }
}

impl Chat {
    /// A página de uma sala: os blocos na chamada, ou quem está lá e o botão de entrar. A conversa
    /// da sala e os membros abrem ao lado.
    pub(super) fn room_page<'a>(&'a self, guild: GuildId, room: &'a Channel) -> Element<'a, Msg> {
        let call = self.call.as_ref().filter(|c| c.channel == room.id);
        let invite = self
            .can_invite(guild)
            .then(|| action(PERSON_PLUS, "Convidar", Some(Msg::OpenInvite(guild)), Tone::Ghost));
        let actions = row![]
            .push(invite)
            .push(self.side_chat_button("Conversa da sala", room.id, false))
            .push(self.members_button(guild))
            .spacing(4);
        let body = match call {
            Some(call) => {
                let seats = call.participants.iter().filter_map(|p| {
                    let user = UserId(p.identity.parse().ok()?);
                    Some(Seat {
                        user,
                        name: p.name.clone(),
                        identity: p.identity.clone(),
                        me: p.local,
                        here: true,
                        away: self.away_text(user),
                    })
                });
                self.stage(seats.collect(), Some(call))
            }
            None => self.lobby(guild, room),
        };
        let side = if self.members_open {
            Some(self.member_list(guild))
        } else if self.side_chat_open(false) {
            let blocked = self.blocked(guild, room);
            let chat = self.conversation(
                room.id,
                move |u| self.display_name(guild, u),
                blocked.as_deref(),
                "Mensagem na sala",
                Fit::Side,
            );
            Some(container(chat).width(SIDE_PANEL).into())
        } else {
            None
        };
        with_side(page_header(ROOM, &room.name, actions), body, side)
    }

    /// A chamada privada, com a conversa ao lado.
    pub(super) fn dm_call_page<'a>(
        &'a self,
        call: &'a DmCall,
        chat: Element<'a, Msg>,
    ) -> Element<'a, Msg> {
        let voice = self.call.as_ref().filter(|c| c.guild.is_none() && c.channel == call.channel);
        let seat = |user: &User, me, here| Seat {
            user: user.id,
            name: user.display_name.clone(),
            identity: user.id.to_string(),
            me,
            here,
            away: None,
        };
        let seats = vec![seat(&self.me, true, true), seat(&call.peer, false, call.active())];
        let side = self.side_chat_open(true).then(|| container(chat).width(SIDE_PANEL).into());
        let header = page_header(
            PHONE,
            &call.peer.display_name,
            self.side_chat_button("Conversa", call.channel, true),
        );
        with_side(header, self.stage(seats, voice), side)
    }

    /// Abre e fecha a conversa ao lado. Fechada e com mensagem nova, avisa. Na chamada privada
    /// (`private`) ela começa aberta; na sala, fechada.
    fn side_chat_button(
        &self,
        label: &'static str,
        channel: ChannelId,
        private: bool,
    ) -> Element<'_, Msg> {
        let open = self.side_chat_open(private) && !(self.members_open && !private);
        let unread = !open && self.marks.is_unread(channel);
        let label = if unread { format!("{label}: mensagem nova") } else { label.to_owned() };
        let tone = if open || unread { Tone::Neutral } else { Tone::Ghost };
        action(CHAT, label, Some(Msg::SideChat(!open)), tone)
    }

    pub(super) fn side_chat_open(&self, private: bool) -> bool {
        self.side_chat.unwrap_or(private)
    }

    /// A sala de fora: quem está lá, o que está acontecendo e os dois jeitos de entrar.
    fn lobby(&self, guild: GuildId, room: &Channel) -> Element<'_, Msg> {
        let rows = self.voice_rows(guild, room.id);
        let (title, line) = lobby_words(&rows);
        let timeout = self.my_timeout(guild);
        let line = match timeout {
            Some(until) => format!("Você está de timeout até {}.", until_label(until)),
            None => line,
        };
        let extra = rows.len().saturating_sub(LOBBY_FACES);
        let faces = rows.into_iter().take(LOBBY_FACES).map(|person| {
            let mark = match person.away {
                Some(_) => Some(icon(MUG, 14.0, theme::c().warning).into()),
                None => quiet_icon(person.muted, person.deafened),
            };
            let (name, _) =
                ellipsize(&person.name, 84.0, |s| text_width(s, theme::TEXT_SIZE, theme::BODY));
            column![
                avatar(person.user, &person.name, 64.0, false),
                row![].push(mark).push(text(name)).spacing(5).align_y(iced::Alignment::Center),
            ]
            .width(104)
            .spacing(8)
            .align_x(iced::Alignment::Center)
            .into()
        });
        let faces = iced::widget::Row::with_children(faces)
            .push((extra > 0).then(|| text!("+{extra}").color(theme::c().muted)))
            .spacing(12)
            .align_y(iced::Alignment::Center)
            .wrap()
            .align_x(iced::alignment::Horizontal::Center);
        let words = column![text(title).size(28).font(theme::TITLE)]
            .push((!line.is_empty()).then(|| text(line).color(theme::c().muted)))
            .spacing(4)
            .align_x(iced::Alignment::Center);
        let free = timeout.is_none();
        let enter = |glyph, label, msg, tone: Tone, ink| {
            button(
                row![icon(glyph, 18.0, ink), text(label).size(15).font(bold())]
                    .spacing(8)
                    .height(Length::Fill)
                    .align_y(iced::Alignment::Center),
            )
            .height(44)
            .padding([0, 18])
            .on_press_maybe(free.then_some(msg))
            .style(tone.style())
        };
        let (gid, id, c) = (guild, room.id, theme::c());
        let buttons = row![
            enter(ROOM, "Entrar na sala", Msg::JoinVoice(gid, id), Tone::Primary, c.on_accent),
            enter(MIC_OFF, "Entrar mudo", Msg::JoinMuted(gid, id), Tone::Neutral, c.text),
        ]
        .spacing(8);
        center(column![faces, words, buttons].spacing(24).align_x(iced::Alignment::Center))
            .padding(16)
            .into()
    }

    /// O meio da chamada: a tela assistida (ou a câmera ampliada) com a fila de blocos embaixo, ou
    /// só os blocos.
    fn stage<'a>(&'a self, seats: Vec<Seat>, call: Option<&'a Call>) -> Element<'a, Msg> {
        if let Some((picture, strip)) = self.watched_screen().or_else(|| self.zoomed_camera_view())
        {
            let thumbs = seats.into_iter().map(|seat| self.tile(seat, call, THUMB));
            let thumbs = scrollable(iced::widget::Row::with_children(thumbs).spacing(8))
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(6).scroller_width(6).spacing(4),
                ))
                .style(theme::scroll_style);
            return column![picture, strip, thumbs].spacing(GAP).padding(16).into();
        }
        let filming = seats.iter().any(|s| self.tile_picture(s, call).is_some());
        let largest = if filming { TILE_FILMING } else { TILE };
        let grid = responsive(move |area| {
            let (cols, size) = tile_grid(area, seats.len(), largest);
            let rows = seats.chunks(cols).map(|line| {
                let tiles = line.iter().map(|seat| self.tile(seat.clone(), call, size));
                iced::widget::Row::with_children(tiles).spacing(GAP).into()
            });
            let rows = Column::with_children(rows).spacing(GAP).align_x(iced::Alignment::Center);
            center(rows).into()
        });
        container(grid).padding(16).into()
    }

    /// A sua tela no ar aparece no seu bloco, como prévia; senão, a câmera da pessoa.
    fn tile_picture(&self, seat: &Seat, call: Option<&Call>) -> Option<&Arc<crate::video::Slot>> {
        self.own_frames
            .shown()
            .filter(|_| seat.me && call.is_some_and(|c| c.share().is_some()))
            .or_else(|| self.camera_frames.get(&seat.identity).and_then(Frames::shown))
    }

    /// O bloco de uma pessoa: a imagem ou o avatar e, embaixo à esquerda, o nome com o que importa
    /// agora. Quem fala ganha o contorno verde.
    fn tile<'a>(
        &'a self,
        seat: Seat,
        call: Option<&'a Call>,
        size: iced::Size,
    ) -> Element<'a, Msg> {
        let c = theme::c();
        let small = size.width < 200.0;
        let lit = call.is_some_and(|call| call.speaking.contains(&seat.identity));
        let person = call.and_then(|call| {
            Some((call, call.participants.iter().find(|p| p.identity == seat.identity)?))
        });
        let picture = self.tile_picture(&seat, call);
        let inner: Element<'a, Msg> = match picture {
            Some(slot) => container(screen_picture(slot)).padding(2).into(),
            None => {
                let side = (size.height * 0.37).clamp(32.0, 96.0);
                let face = center(avatar(seat.user, &seat.name, side, false));
                // Nos blocos pequenos, o nome ocupa a parte de baixo.
                face.padding(iced::Padding::ZERO.bottom(if small { 24 } else { 0 })).into()
            }
        };
        // Ausente diz mais que o mudo, que vem junto; e quem fala não está mudo.
        let mark: Option<Element<'a, Msg>> = if seat.away.is_some() {
            Some(icon(MUG, 14.0, c.warning).into())
        } else if lit {
            Some(icon(WAVE, 14.0, c.speaking).into())
        } else {
            person.and_then(|(call, p)| {
                let (muted, deafened) = self.quiet(call.guild, p);
                quiet_icon(muted, deafened)
            })
        };
        let badge = person
            .filter(|(_, p)| p.screen)
            .map(|_| live((!seat.me).then(|| Msg::Watch(Some(seat.identity.clone())))));
        let away = seat.away.clone().filter(|_| !small && badge.is_none());
        let taken = 24.0
            + if mark.is_some() { 20.0 } else { 0.0 }
            + if badge.is_some() { 60.0 } else { 0.0 }
            + if away.is_some() { 110.0 } else { 0.0 };
        let room = (size.width - 16.0 - taken).max(24.0);
        let font = if lit { bold() } else { theme::BODY };
        let (name, _) = ellipsize(&seat.name, room, |s| text_width(s, 13.0, font));
        let color = if seat.here { c.text } else { c.muted };
        let line =
            |label: String, color| text(label).size(13).color(color).wrapping(text::Wrapping::None);
        let label = row![]
            .push(mark)
            .push(line(name, color).font(font))
            .push(away.map(|away| line(away.to_lowercase(), c.warning)))
            .push(badge)
            .spacing(6)
            .align_y(iced::Alignment::Center);
        let label = container(label).padding([2, 8]).style(|_| container::Style {
            border: Border::default().rounded(theme::RADIUS_SMALL),
            ..panel(theme::c().float)
        });
        let label = container(label)
            .padding(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(iced::alignment::Vertical::Bottom);
        let block = container(Stack::with_children([inner, label.into()]))
            .width(size.width)
            .height(size.height)
            .style(move |_| container::Style {
                border: Border {
                    color: if lit { theme::c().speaking } else { iced::Color::TRANSPARENT },
                    width: 2.0,
                    radius: theme::RADIUS_BIG.into(),
                },
                ..panel(theme::c().panel)
            });
        // Clicar na câmera de alguém a amplia; no bloco de quem só transmite a tela, assiste.
        let filming = self.camera_frames.get(&seat.identity).is_some_and(|f| f.shown().is_some());
        let click = if filming {
            Some(Msg::ZoomCamera(Some(seat.identity.clone())))
        } else {
            person
                .filter(|(_, p)| p.screen && !seat.me)
                .map(|_| Msg::Watch(Some(seat.identity.clone())))
        };
        let mut area = mouse_area(block);
        if let Some(click) = click {
            area = area.on_press(click).interaction(iced::mouse::Interaction::Pointer);
        }
        // Botão direito em outra pessoa na sala: o volume dela (e assistir).
        if person.is_some() && !seat.me {
            area = area.on_right_press(Msg::VolumeOpen(seat.identity));
        }
        area.into()
    }

    /// A câmera ampliada no lugar dos blocos, e a faixa com o nome e o X. Clicar nela também volta.
    fn zoomed_camera_view(&self) -> Option<(Element<'_, Msg>, Element<'_, Msg>)> {
        let who = self.zoomed_camera.as_deref()?;
        let slot = self.camera_frames.get(who)?.shown()?;
        let call = self.call.as_ref()?;
        let name = call.participants.iter().find(|p| p.identity == who).map_or("", |p| &p.name);
        let picture = mouse_area(screen_picture(slot))
            .on_press(Msg::ZoomCamera(None))
            .interaction(iced::mouse::Interaction::Pointer);
        let strip = strip(row![
            icon(CAMERA, 16.0, theme::c().text),
            text!("Câmera de {name}").font(bold()).width(Length::Fill),
            icon_button(X, "Voltar aos blocos", Some(Msg::ZoomCamera(None)), Tone::Neutral),
        ]);
        Some((picture.into(), strip))
    }

    /// A imagem da tela assistida. Controlando, a borda diz para onde vão as teclas.
    fn watched_picture(&self) -> Option<Element<'_, Msg>> {
        let call = self.call.as_ref()?;
        let who = call.watching.as_deref()?;
        let frames = &self.watched_frames;
        let guest = call.guest();
        let controlling = guest.is_some();
        let typing = guest.as_ref().is_some_and(|g| g.typing());
        let picture: Element<'_, Msg> =
            match frames.slot.as_ref().filter(|_| frames.received.is_some()) {
                Some(slot) => {
                    let control = guest.zip(frames.received);
                    screen_widget(slot, control.map(|(guest, size)| Control { guest, size }))
                }
                None => center(text("Carregando a tela…").color(theme::c().muted)).into(),
            };
        // O botão direito na transmissão abre o volume dela (e o da voz de quem transmite).
        let picture = mouse_area(picture).on_right_press(Msg::VolumeOpen(who.to_owned()));
        if !controlling {
            return Some(picture.into());
        }
        let framed = container(picture).padding(2).style(move |_| container::Style {
            border: Border {
                color: if typing { theme::c().accent_text } else { theme::c().divider },
                width: 2.0,
                ..Border::default()
            },
            ..container::Style::default()
        });
        Some(framed.into())
    }

    /// "48 ms de atraso" e, controlando o outro computador, para onde vão as teclas.
    fn watched_notes(&self) -> Vec<String> {
        let Some(call) = &self.call else { return Vec::new() };
        let latency = call.nexus_room().and_then(|room| room.watched_latency_ms());
        let hint = call.guest().map(|guest| match guest.typing() {
            false => "você controla; clique na imagem para usar o teclado".to_owned(),
            true => format!("você controla, com o teclado; {} o solta", remote::RELEASE_KEYS),
        });
        latency.map(|ms| format!("{ms} ms de atraso")).into_iter().chain(hint).collect()
    }

    /// O nome de quem transmite a tela que você assiste.
    fn watched_name(&self) -> &str {
        self.call.as_ref().and_then(Call::watched).map_or("", |p| p.name.as_str())
    }

    /// A tela que você assiste e a faixa embaixo dela, com o que dá para fazer.
    fn watched_screen(&self) -> Option<(Element<'_, Msg>, Element<'_, Msg>)> {
        let call = self.call.as_ref()?;
        let picture = self.watched_picture()?;
        let title = format!("Tela de {}", self.watched_name());
        let mut words = row![live(None), text(title).font(bold()).wrapping(text::Wrapping::None)]
            .spacing(8)
            .align_y(iced::Alignment::Center);
        for note in self.watched_notes() {
            words = words
                .push(text(note).size(12).color(theme::c().muted).wrapping(text::Wrapping::None));
        }
        let strip = strip(row![
            container(words).width(Length::Fill).clip(true),
            self.watch_buttons(call, Msg::FullScreen(true)),
        ]);
        Some((picture, strip))
    }

    /// O que dá para fazer com a tela assistida: controlar, volume, tela cheia (ou sair dela, com
    /// `full`) e parar.
    fn watch_buttons(&self, call: &Call, full: Msg) -> iced::widget::Row<'_, Msg> {
        let mut buttons = row![].spacing(6);
        if let Some(ask) = call.watched().and_then(|p| Some(call.control.ask(p.id?))) {
            let toggle = Some(Msg::ToggleControl);
            buttons = buttons.push(match ask {
                Ask::Unavailable => icon_button(
                    POINTER,
                    "Para dar o controle, a pessoa precisa transmitir a tela inteira",
                    None,
                    Tone::Neutral,
                ),
                Ask::Request => action(POINTER, "Pedir controle", toggle, Tone::Neutral),
                Ask::Cancel => action(POINTER, "Cancelar o pedido", toggle, Tone::On),
                Ask::Release => action(POINTER, "Parar de controlar", toggle, Tone::Danger),
            });
            if ask == Ask::Release {
                let label = "Enviar um atalho, como Ctrl+Shift+Esc";
                buttons = buttons.push(icon_button(
                    KEYBOARD,
                    label,
                    Some(Msg::ShortcutMenu),
                    Tone::Neutral,
                ));
            }
        }
        if let Some(watched) = call.watched().filter(|p| p.screen_audio) {
            let volume = Msg::VolumeOpen(watched.identity.clone());
            buttons =
                buttons.push(icon_button(ROOM, "Volume da tela", Some(volume), Tone::Neutral));
        }
        let (glyph, label) = match full {
            Msg::FullScreen(true) => (FULLSCREEN, "Tela cheia"),
            _ => (FULLSCREEN_EXIT, "Sair da tela cheia"),
        };
        buttons.push(icon_button(glyph, label, Some(full), Tone::Neutral)).push(icon_button(
            X,
            "Parar de assistir",
            Some(Msg::Watch(None)),
            Tone::Neutral,
        ))
    }

    /// A tela cheia: só a imagem, e os controles da chamada embaixo, que somem sozinhos e voltam
    /// quando o mouse chega perto.
    pub(super) fn full_screen_view(&self) -> Option<Element<'_, Msg>> {
        let call = self.call.as_ref()?;
        let picture = container(self.watched_picture()?)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| panel(iced::Color::BLACK));
        let controlling = call.guest().is_some();
        let shown = self.hud_hover || Instant::now() < self.hud_until;
        let controls: Element<'_, Msg> = if shown {
            let mut words = vec![format!("Tela de {}", self.watched_name())];
            words.extend(self.watched_notes());
            if !controlling {
                words.push("Esc sai da tela cheia".to_owned());
            }
            let bar = column![
                text(words.join("  ·  ")).size(12).color(theme::c().muted),
                self.call_buttons(call)
                    .push(space().width(10))
                    .push(self.watch_buttons(call, Msg::FullScreen(false)))
                    .push(leave_button(call)),
            ]
            .spacing(8)
            .align_x(iced::Alignment::Center);
            opaque(container(bar).padding(12).style(|_| float_style()))
        } else {
            space().into()
        };
        let zone = container(controls).width(Length::Fill).center_x(Length::Fill);
        // Controlando, eles vão para o alto e só aparecem com o mouse encostado na borda: embaixo
        // fica a barra de tarefas do outro computador.
        let zone = match (controlling, shown) {
            (true, true) => zone.padding(16).height(HUD_ZONE).align_top(HUD_ZONE),
            (true, false) => zone.height(HUD_EDGE),
            (false, _) => zone.padding(16).height(HUD_ZONE).align_bottom(HUD_ZONE),
        };
        let zone = mouse_area(zone).on_enter(Msg::Hud(true)).on_exit(Msg::Hud(false));
        let hud = match controlling {
            true => column![zone, space().height(Length::Fill)],
            false => column![space().height(Length::Fill), zone],
        };
        Some(Stack::with_children([picture.into(), hud.into()]).into())
    }

    /// Quem está na sua chamada está mudo? E sem som? Na privada (sem `guild`), o servidor não
    /// conta o "sem som" do outro.
    pub(super) fn quiet(&self, guild: Option<GuildId>, p: &voice::Participant) -> (bool, bool) {
        if p.local {
            return (!self.mic_live(), self.controls.deafened);
        }
        let state = guild.and_then(|guild| {
            let user = p.identity.parse().ok().map(UserId)?;
            self.voice_states.get(&guild)?.get(&user)
        });
        let (muted, deafened) = state.map_or((false, false), |s| (s.muted, s.deafened));
        (muted || !p.mic, deafened)
    }
}

/// O miolo com o cabeçalho e, ao lado do corpo, o painel aberto.
pub(super) fn with_side<'a>(
    header: Element<'a, Msg>,
    body: Element<'a, Msg>,
    side: Option<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    let body = container(body).width(Length::Fill).height(Length::Fill);
    let line = side.is_some().then(side_line);
    column![header, row![body].push(line).push(side).height(Length::Fill)].into()
}

/// A faixa de 44 px embaixo de uma imagem grande.
fn strip<'a>(content: iced::widget::Row<'a, Msg>) -> Element<'a, Msg> {
    container(content.spacing(8).align_y(iced::Alignment::Center))
        .padding(iced::Padding::ZERO.left(12).right(6))
        .center_y(44)
        .style(|_| container::Style {
            border: Border::default().rounded(theme::RADIUS),
            ..panel(theme::c().panel)
        })
        .into()
}

/// A tela de uma `slot`, desenhada pela GPU, ocupando o bloco sem distorcer.
fn screen_picture<'a>(slot: &Arc<crate::video::Slot>) -> Element<'a, Msg> {
    screen_widget(slot, None)
}

/// A imagem de uma tela; com `control`, o mouse sobre ela vai para o computador de lá.
fn screen_widget<'a>(slot: &Arc<crate::video::Slot>, control: Option<Control>) -> Element<'a, Msg> {
    iced::widget::shader(crate::video::Screen { slot: slot.clone(), control })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn tiles_stop_at_the_largest_size() {
        let (cols, size) = tile_grid(iced::Size::new(2000.0, 1200.0), 2, TILE);
        assert_eq!((cols, size), (2, TILE));
        assert_eq!(tile_grid(iced::Size::new(2000.0, 1200.0), 0, TILE), (1, TILE));
    }

    #[test]
    fn five_people_fit_the_room_page_in_the_design_size() {
        // 1280 menos a lista e as margens; 720 menos a barra, o cabeçalho e as margens.
        let area = iced::Size::new(988.0, 592.0);
        let (cols, size) = tile_grid(area, 5, TILE);
        assert_eq!((cols, size), (3, TILE));
    }

    #[test]
    fn tiles_always_fit_the_area() {
        for (w, h) in [(300.0, 200.0), (640.0, 480.0), (380.0, 900.0), (1600.0, 240.0)] {
            for count in 1..=16 {
                for largest in [TILE, TILE_FILMING] {
                    let (cols, size) = tile_grid(iced::Size::new(w, h), count, largest);
                    #[allow(clippy::cast_precision_loss)]
                    let (c, r) = (cols as f32, count.div_ceil(cols) as f32);
                    assert!(size.width * c + GAP * (c - 1.0) <= w + 0.1, "{count} em {w}×{h}");
                    assert!(size.height * r + GAP * (r - 1.0) <= h + 0.1, "{count} em {w}×{h}");
                    assert!(size.height > 0.0);
                }
            }
        }
    }

    fn person(name: &str, sharing: bool) -> VoiceRow {
        VoiceRow {
            screen: sharing.then_some(None),
            ..VoiceRow::new(UserId(Uuid::nil()), name.to_owned())
        }
    }

    #[test]
    fn the_lobby_counts_people_and_says_who_is_sharing() {
        let words = |rows: &[VoiceRow]| lobby_words(rows);
        assert_eq!(words(&[]).0, "Ninguém na sala ainda");
        let one = words(&[person("Davi Prado", true)]);
        assert_eq!(one, ("1 pessoa na sala".into(), "Davi está transmitindo a tela.".into()));
        let many = words(&[person("Ana", true), person("Bia", false), person("Caio", true)]);
        assert_eq!(many.0, "3 pessoas na sala");
        assert_eq!(many.1, "Ana e Caio estão transmitindo a tela.");
        assert_eq!(words(&[person("Ana", false)]).1, "");
    }
}
