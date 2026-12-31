//! A lista da esquerda: as conversas privadas, os grupos com as salas e os canais, e, embaixo,
//! você e as Configurações.

use iced::widget::column;

use super::*;

/// A largura de sempre da lista e o mínimo do arrasto.
pub(super) const SIDE_WIDTH: f32 = 260.0;
pub(super) const SIDE_MIN: f32 = 240.0;

/// Entre `SIDE_MIN` e 35% da janela.
pub(super) fn side_clamp(width: f32, window: f32) -> f32 {
    width.clamp(SIDE_MIN, (window * 0.35).max(SIDE_MIN))
}

/// Uma pessoa numa sala.
pub(super) struct VoiceRow {
    pub user: UserId,
    pub name: String,
    pub speaking: bool,
    pub muted: bool,
    pub deafened: bool,
    /// Outra pessoa na sua chamada, pela identidade: dá para mudar o volume dela.
    pub remote: Option<String>,
    /// Outra pessoa numa sala em que você não está: o botão direito abre o menu dela.
    pub member: Option<UserId>,
    /// Está compartilhando a tela: o que o "Ao vivo" faz (nada, no seu).
    pub screen: Option<Option<Msg>>,
    /// Está com a câmera ligada.
    pub camera: bool,
    /// "Ausente há 5 min", se está.
    pub away: Option<String>,
}

/// Como uma linha da lista aparece.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// A que está aberta no miolo.
    Open,
    /// Tem mensagem não lida.
    Unread,
    Plain,
}

impl VoiceRow {
    /// Alguém na sala, sem nada de especial.
    pub(super) fn new(user: UserId, name: String) -> Self {
        Self {
            user,
            name,
            speaking: false,
            muted: false,
            deafened: false,
            remote: None,
            member: None,
            screen: None,
            camera: false,
            away: None,
        }
    }
}

impl Chat {
    pub(super) fn side_list(&self) -> Element<'_, Msg> {
        let mut list = Column::new().padding(8).push(self.conversations_row());
        for guild in &self.guilds {
            list = list.push(self.guild_section(guild));
        }
        list = list.push(space().height(8)).push(
            button(
                row![
                    icon(PLUS, 16.0, theme::c().muted),
                    text("Criar ou entrar num grupo").color(theme::c().muted),
                ]
                .spacing(8)
                .height(Length::Fill)
                .align_y(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .height(32)
            .padding([0, 8])
            .on_press(Msg::Dialog(true))
            .style(theme::ghost_button),
        );
        let foot = column![divider(), self.me_row()];
        container(column![scroll(list).height(Length::Fill)].push(self.small_video()).push(foot))
            .width(self.side_width)
            .height(Length::Fill)
            .style(|_| panel(theme::c().panel))
            .into()
    }

    /// As conversas privadas, com o número de mensagens não lidas e de pedidos recebidos.
    fn conversations_row(&self) -> Element<'_, Msg> {
        let requests = self.friends.iter().filter(|r| r.relation == Relation::Incoming).count();
        let count = if self.alerts.friends { self.dm_unread_total() + requests } else { 0 };
        let content = row![
            icon(CHAT, 16.0, theme::c().text),
            text("Conversas").font(bold()).width(Length::Fill)
        ]
        .push((count > 0).then(|| count_badge(count)))
        .spacing(8)
        .padding(iced::Padding::ZERO.left(5).right(8));
        list_row(content, 36.0, self.friends_open, Msg::OpenFriends)
    }

    /// Um grupo: o nome, que abre e fecha, e, aberto, as salas (com quem está nelas) e os canais.
    fn guild_section<'a>(&'a self, guild: &'a Guild) -> Element<'a, Msg> {
        let open = self.open_guilds.contains(&guild.id);
        let channels = self.channels.get(&guild.id).map(Vec::as_slice).unwrap_or_default();
        let unread = self.alerts.servers && channels.iter().any(|c| self.marks.is_unread(c.id));
        // Aberto, a marca aparece no canal; fechado, só aqui.
        let marked = unread && !open;
        let color = if open || marked { theme::c().text } else { theme::c().muted };
        let font = if open || marked { bold() } else { theme::BODY };
        let invites = self.can_invite(guild.id);
        let header = row![
            icon(if open { DOWN } else { RIGHT }, 16.0, color),
            one_line(guild.name.clone(), &guild.name, theme::TEXT_SIZE, font, Some(color)),
        ]
        .push(marked.then(unread_dot))
        .push(invites.then(|| add_button("Convidar", Msg::OpenInvite(guild.id))))
        .spacing(6)
        .padding(iced::Padding::ZERO.left(5).right(if invites { 4 } else { 8 }));
        let header = list_row(header, 36.0, false, Msg::ToggleGuild(guild.id));
        let header = mouse_area(header).on_right_press(Msg::GuildMenu(guild.id));
        let mut col = column![header];
        if !open {
            return col.into();
        }
        let owner = guild.owner_id == self.me.id;
        let of = |kind| channels.iter().filter(move |c| c.kind == kind);
        if owner || of(ChannelKind::Voice).next().is_some() {
            col = col.push(section_title(
                "Salas",
                "Criar uma sala",
                owner.then_some(Msg::NewChannel(Some((guild.id, ChannelKind::Voice)))),
            ));
        }
        for channel in of(ChannelKind::Voice) {
            let time = self.call_time(channel.id);
            col = col.push(self.channel_row(guild.id, channel, ROOM, time));
            for person in self.voice_rows(guild.id, channel.id) {
                col = col.push(voice_member(guild.id, person));
            }
        }
        if owner || of(ChannelKind::Text).next().is_some() {
            col = col.push(section_title(
                "Canais",
                "Criar um canal de texto",
                owner.then_some(Msg::NewChannel(Some((guild.id, ChannelKind::Text)))),
            ));
        }
        let restricts = self.restrict_allowed(guild.id, RestrictionTarget::Role(Role::Member));
        for channel in of(ChannelKind::Text) {
            let line = self.channel_row(guild.id, channel, HASH, None);
            // O menu do canal só tem "Restrições": abre para quem restringe membros.
            col = col.push(if restricts {
                mouse_area(line).on_right_press(Msg::ChannelMenu(channel.id)).into()
            } else {
                line
            });
        }
        col.push(space().height(8)).into()
    }

    /// Uma sala ou um canal, com o contador da chamada na sala que tem gente.
    fn channel_row<'a>(
        &self,
        guild: GuildId,
        channel: &'a Channel,
        glyph: &'static [u8],
        time: Option<String>,
    ) -> Element<'a, Msg> {
        let mark = if self.selected_channel == Some(channel.id) {
            Mark::Open
        } else if self.marks.is_unread(channel.id) {
            Mark::Unread
        } else {
            Mark::Plain
        };
        let color = if mark == Mark::Plain { theme::c().muted } else { theme::c().text };
        let font = if mark == Mark::Plain { theme::BODY } else { bold() };
        let name =
            one_line(channel.name.clone(), &channel.name, theme::TEXT_SIZE, font, Some(color));
        let line = row![icon(glyph, 16.0, color), name]
            .push(time.map(time_text))
            .spacing(8)
            .padding(iced::Padding::ZERO.left(19).right(8));
        list_row(line, 32.0, mark == Mark::Open, Msg::OpenChannel(guild, channel.id))
    }

    /// Você, com o que precisa ser visto agora embaixo do nome, e as Configurações.
    fn me_row(&self) -> Element<'_, Msg> {
        let name = self.me.display_name.as_str();
        let name = one_line(name.to_owned(), name, theme::TEXT_SIZE, bold(), None);
        let status = match self.conn {
            ConnState::Connected => None,
            ConnState::Connecting => Some("Conectando…".to_owned()),
            ConnState::Reconnecting { in_secs } => {
                Some(format!("Sem conexão, tenta em {in_secs} s"))
            }
        };
        let status = status
            .map(|s| text(s).size(12).color(theme::c().warning).wrapping(text::Wrapping::None));
        let me = row![
            avatar(self.me.id, &self.me.display_name, 28.0, false),
            column![name].push(status).width(Length::Fill).clip(true),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        container(
            row![
                opens_card(self.me.id, me),
                icon_button(
                    SETTINGS,
                    "Configurações",
                    Some(Msg::Settings(Some(Section::Audio))),
                    Tone::Ghost,
                ),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        )
        .padding(iced::Padding::ZERO.left(12).right(8))
        .center_y(52)
        .into()
    }

    /// Quem está numa sala: na chamada, a sala do Nexus (com quem está falando); fora dela, o que
    /// o servidor sabe.
    pub(super) fn voice_rows(&self, guild: GuildId, channel: ChannelId) -> Vec<VoiceRow> {
        if let Some(call) = self.call.as_ref().filter(|c| c.channel == channel) {
            return call
                .participants
                .iter()
                .filter_map(|p| {
                    let user = UserId(p.identity.parse().ok()?);
                    let (muted, deafened) = self.quiet(call.guild, p);
                    Some(VoiceRow {
                        user,
                        name: p.name.clone(),
                        speaking: call.speaking.contains(&p.identity),
                        muted,
                        deafened,
                        remote: (!p.local).then(|| p.identity.clone()),
                        member: None,
                        screen: p
                            .screen
                            .then(|| (!p.local).then(|| Msg::Watch(Some(p.identity.clone())))),
                        camera: p.camera,
                        away: self.away_text(user),
                    })
                })
                .collect();
        }
        let mut rows: Vec<VoiceRow> = self
            .voice_states
            .get(&guild)
            .into_iter()
            .flat_map(HashMap::values)
            .filter(|s| s.channel_id == Some(channel))
            .map(|s| {
                let other = s.user_id != self.me.id;
                VoiceRow {
                    muted: s.muted,
                    deafened: s.deafened,
                    member: other.then_some(s.user_id),
                    // Fora da chamada, assistir entra na sala antes.
                    screen: s.screen.then(|| other.then_some(Msg::WatchUser(guild, s.user_id))),
                    camera: s.camera,
                    away: self.away_text(s.user_id),
                    ..VoiceRow::new(s.user_id, self.display_name(guild, s.user_id))
                }
            })
            .collect();
        rows.sort_by(|a, b| a.name.cmp(&b.name));
        rows
    }

    /// O diálogo do "+" ao lado de Salas ou de Canais.
    pub(super) fn new_channel_dialog(&self, guild: GuildId, kind: ChannelKind) -> Element<'_, Msg> {
        let group = self.guilds.iter().find(|g| g.id == guild).map_or("", |g| g.name.as_str());
        let (title, hint, placeholder) = match kind {
            ChannelKind::Voice => (
                "Nova sala",
                "Uma sala é onde o grupo conversa por voz, vê a tela e a câmera.",
                "Nome da sala",
            ),
            ChannelKind::Text => {
                ("Novo canal", "Um canal é uma conversa por texto do grupo.", "Nome do canal")
            }
        };
        let ready = !self.forms.channel_name.trim().is_empty();
        container(
            column![
                text(title).size(20).font(theme::TITLE),
                text!("Em {group}. {hint}").color(theme::c().muted),
                text_input(placeholder, &self.forms.channel_name)
                    .id(CHANNEL_FIELD)
                    .on_input(Msg::ChannelName)
                    .on_submit(Msg::CreateChannel)
                    .padding([10, 12])
                    .style(field_style),
                row![
                    space().width(Length::Fill),
                    button("Cancelar")
                        .padding([8, 14])
                        .on_press(Msg::NewChannel(None))
                        .style(theme::secondary_button),
                    button("Criar")
                        .padding([8, 14])
                        .on_press_maybe(ready.then_some(Msg::CreateChannel))
                        .style(theme::primary_button),
                ]
                .spacing(8),
            ]
            .spacing(12),
        )
        .padding(24)
        .width(440)
        .style(|_| card_style())
        .into()
    }
}

/// O campo do diálogo de criar sala ou canal.
pub(super) const CHANNEL_FIELD: &str = "nome-do-canal";

/// Uma seção das Configurações.
pub(super) fn nav_row(label: &str, open: bool, msg: Msg) -> Element<'_, Msg> {
    let color = if open { theme::c().text } else { theme::c().muted };
    let font = if open { bold() } else { theme::BODY };
    let label = row![text(label).font(font).color(color)].padding(iced::Padding::ZERO.left(11));
    list_row(label, 36.0, open, msg)
}

/// Uma linha clicável da lista; aberta, tem fundo e a faixa de destaque à esquerda.
fn list_row<'a>(
    content: iced::widget::Row<'a, Msg>,
    height: f32,
    open: bool,
    msg: Msg,
) -> Element<'a, Msg> {
    let band = container(space()).width(3).height(Length::Fill).style(move |_| {
        let color = if open { theme::c().accent } else { iced::Color::TRANSPARENT };
        container::Style {
            border: Border::default().rounded(iced::border::left(theme::RADIUS)),
            ..panel(color)
        }
    });
    let content = content.height(Length::Fill).align_y(iced::Alignment::Center);
    button(row![band, content])
        .width(Length::Fill)
        .height(height)
        .padding(0)
        .on_press(msg)
        .style(if open { theme::secondary_button } else { theme::ghost_button })
        .into()
}

/// O "+" pequeno no fim de uma linha da lista.
fn add_button<'a>(label: &'a str, msg: Msg) -> Element<'a, Msg> {
    tip(
        button(center(icon(PLUS, 14.0, theme::c().muted)))
            .width(24)
            .height(24)
            .padding(0)
            .on_press(msg)
            .style(theme::ghost_button),
        label,
        tooltip::Position::Right,
    )
}

/// "Salas" ou "Canais", com o "+" para quem pode criar.
fn section_title<'a>(label: &'a str, create: &'a str, msg: Option<Msg>) -> Element<'a, Msg> {
    container(
        row![text(label).size(12).color(theme::c().muted).width(Length::Fill)]
            .push(msg.map(|msg| add_button(create, msg)))
            .align_y(iced::Alignment::Center),
    )
    .padding(iced::Padding::ZERO.left(22).right(4))
    .center_y(28)
    .into()
}

/// A marca de não lida num grupo fechado.
fn unread_dot<'a>() -> Element<'a, Msg> {
    container(space())
        .width(8)
        .height(8)
        .style(|_| container::Style {
            border: Border::default().rounded(4.0),
            ..panel(theme::c().accent)
        })
        .into()
}

/// Uma pessoa embaixo da sala: o avatar, o nome e o que importa agora, à direita.
fn voice_member<'a>(guild: GuildId, person: VoiceRow) -> Element<'a, Msg> {
    // Ausente diz mais que o mudo, que vem junto.
    let quiet = match person.away {
        Some(_) => None,
        None => quiet_icon(person.muted, person.deafened),
    };
    let faded = quiet.is_some() || person.away.is_some();
    let color = if faded { theme::c().muted } else { theme::c().text };
    let font = if person.speaking { bold() } else { theme::BODY };
    let away = person
        .away
        .map(|since| tip(away_line("Ausente".to_owned()), since, tooltip::Position::Top));
    let camera = person.camera.then(|| {
        tip(icon(CAMERA, 14.0, theme::c().muted), "Câmera ligada", tooltip::Position::Top)
    });
    let line = row![
        avatar(person.user, &person.name, 20.0, person.speaking),
        one_line(person.name.clone(), person.name, theme::TEXT_SIZE, font, Some(color)),
    ]
    .push(quiet)
    .push(person.speaking.then(|| icon(WAVE, 14.0, theme::c().speaking)))
    .push(away)
    .push(camera)
    .push(person.screen.map(live))
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let line = container(line).padding(iced::Padding::ZERO.left(42).right(8)).center_y(28);
    let line = opens_card(person.user, line);
    match (person.remote, person.member) {
        (Some(identity), _) => line.on_right_press(Msg::VolumeOpen(identity)).into(),
        (None, Some(user)) => line.on_right_press(Msg::MemberMenu(guild, user)).into(),
        (None, None) => line.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_stays_between_the_minimum_and_35_percent() {
        assert_eq!(side_clamp(100.0, 1100.0), SIDE_MIN);
        assert_eq!(side_clamp(300.0, 1100.0), 300.0);
        assert_eq!(side_clamp(900.0, 1000.0), 350.0);
        // Numa janela estreita, o mínimo ganha dos 35%.
        assert_eq!(side_clamp(300.0, 600.0), SIDE_MIN);
    }
}
