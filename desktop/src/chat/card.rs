//! O cartão de perfil: o que abre com um clique em alguém, o mini perfil ao parar o mouse e o
//! status de cada pessoa.

use chrono::{DateTime, Datelike, Local, Utc};
use iced::{
    border,
    mouse::Interaction,
    widget::{column, image, stack},
};
use proto::{
    AvatarId, Profile,
    profile::{BANNER_HEIGHT, BANNER_WIDTH, ProfileDetails, Status},
};

use super::*;
use crate::photos;

const CARD_WIDTH: f32 = 288.0;
const PEEK_WIDTH: f32 = 248.0;
const BANNER_GAP: f32 = 8.0;
/// Quanto o mouse fica parado em alguém até o mini perfil aparecer. Só passar por cima não abre
/// nada nem pede nada ao servidor.
const PEEK_DELAY: Duration = Duration::from_millis(400);
/// A distância do mini perfil até o mouse, para não cobrir quem está embaixo.
const PEEK_GAP: f32 = 16.0;
/// Quantos caracteres do "sobre" cabem no mini perfil.
const PEEK_ABOUT: usize = 90;
const PEEK_GAMES: usize = 3;
/// Quantos perfis e banners ficam na memória; um banner aberto tem uns 800 KB.
const PROFILES_KEPT: usize = 64;
const BANNERS_KEPT: usize = 16;

#[derive(Debug, Clone)]
pub enum CardMsg {
    /// Abre o cartão de alguém onde está o mouse.
    Open(UserId),
    Loaded(UserId, Res<Profile>),
    /// O mouse está em cima de alguém.
    Over(UserId),
    /// O mouse saiu da janela, ou algo passou por cima dela.
    Left,
    /// Passou o [`PEEK_DELAY`] desta parada do mouse.
    Peek(u64),
    BannerFetched(AvatarId, Option<image::Handle>),
    SetStatus(Status),
    StatusSet(Res<User>),
    CopySteam(String),
}

struct Card {
    user: User,
    at: Point,
    /// O perfil não veio.
    failed: bool,
}

/// O mouse parado em alguém.
struct Hover {
    user: UserId,
    id: u64,
    /// A pessoa disse que o mouse está nela desde o último [`Msg::Cursor`].
    fresh: bool,
    card: Option<Card>,
}

#[derive(Default)]
pub(super) struct Cards {
    open: Option<Card>,
    hover: Option<Hover>,
    hovers: u64,
    /// O que já foi visto: o cartão abre com isto e se atualiza quando a resposta chega.
    profiles: HashMap<UserId, Profile>,
    banners: HashMap<AvatarId, image::Handle>,
}

impl Cards {
    pub(super) fn close(&mut self) {
        self.open = None;
    }

    /// O mouse andou. A mensagem de quem está embaixo dele chega antes desta: sem ela, não há
    /// ninguém.
    pub(super) fn moved(&mut self) {
        if self.hover.as_mut().is_some_and(|hover| !std::mem::take(&mut hover.fresh)) {
            self.hover = None;
        }
    }

    /// O mouse está em `user`; devolve o número da parada, se ela começou agora.
    fn over(&mut self, user: UserId) -> Option<u64> {
        if let Some(hover) = self.hover.as_mut().filter(|hover| hover.user == user) {
            hover.fresh = true;
            return None;
        }
        self.hovers += 1;
        self.hover = Some(Hover { user, id: self.hovers, fresh: true, card: None });
        Some(self.hovers)
    }

    /// Os cartões à vista de `user`.
    fn of(&mut self, user: UserId) -> impl Iterator<Item = &mut Card> {
        let peek = self.hover.as_mut().and_then(|hover| hover.card.as_mut());
        self.open.iter_mut().chain(peek).filter(move |card| card.user.id == user)
    }

    pub(super) fn banner(&self, profile: Option<&Profile>) -> Option<&image::Handle> {
        self.banners.get(&profile?.banner?)
    }
}

impl Chat {
    pub(super) fn on_card(&mut self, msg: CardMsg) -> Task<Msg> {
        match msg {
            CardMsg::Open(id) => {
                let Some(user) = self.find_user(id).cloned() else { return Task::none() };
                let at = self.cursor;
                let _ = self.handle(Msg::CloseMenu);
                self.cards.hover = None;
                self.cards.open = Some(Card { user, at, failed: false });
                return self.load_card(id);
            }
            CardMsg::Over(user) => {
                if let Some(id) = self.cards.over(user) {
                    return Task::perform(
                        async { tokio::time::sleep(PEEK_DELAY).await },
                        move |()| Msg::Card(CardMsg::Peek(id)),
                    );
                }
            }
            CardMsg::Left => self.cards.hover = None,
            CardMsg::Peek(id) => {
                let at = self.peek_at();
                let hover = self.cards.hover.as_ref().filter(|hover| hover.id == id);
                let Some(user) = hover.and_then(|hover| self.find_user(hover.user)).cloned() else {
                    return Task::none();
                };
                let load = self.load_card(user.id);
                if let Some(hover) = &mut self.cards.hover {
                    hover.card = Some(Card { user, at, failed: false });
                }
                return load;
            }
            CardMsg::Loaded(id, Ok(profile)) => {
                for card in self.cards.of(id) {
                    card.user = profile.user.clone();
                }
                return self.learn_profile(profile);
            }
            CardMsg::Loaded(id, Err(err)) => {
                self.expired |= err.is_unauthorized();
                self.cards.of(id).for_each(|card| card.failed = true);
            }
            CardMsg::BannerFetched(id, Some(banner)) => {
                if self.cards.banners.len() >= BANNERS_KEPT {
                    self.cards.banners.clear();
                }
                self.cards.banners.insert(id, banner);
            }
            CardMsg::BannerFetched(_, None) => {}
            CardMsg::SetStatus(status) => {
                if status != self.me.status {
                    return self.call(
                        move |api| async move { api.set_status(status).await },
                        |res| Msg::Card(CardMsg::StatusSet(res)),
                    );
                }
            }
            CardMsg::StatusSet(Ok(me)) => self.update_user(&me),
            CardMsg::StatusSet(Err(err)) => self.report(&err),
            CardMsg::CopySteam(name) => {
                self.toast = Some(("Nome copiado".to_owned(), Instant::now() + TOAST_TTL));
                return iced::clipboard::write(name);
            }
        }
        Task::none()
    }

    fn load_card(&self, id: UserId) -> Task<Msg> {
        self.load_profile(id, move |res| Msg::Card(CardMsg::Loaded(id, res)))
    }

    pub(super) fn load_profile(
        &self,
        id: UserId,
        done: impl Fn(Res<Profile>) -> Msg + Send + 'static,
    ) -> Task<Msg> {
        self.call(move |api| async move { api.profile(id).await }, done)
    }

    /// Guarda o perfil para os cartões e busca o banner dele, se ainda não veio.
    pub(super) fn learn_profile(&mut self, profile: Profile) -> Task<Msg> {
        let banner = profile.banner.filter(|id| !self.cards.banners.contains_key(id));
        if self.cards.profiles.len() >= PROFILES_KEPT {
            self.cards.profiles.clear();
        }
        self.cards.profiles.insert(profile.user.id, profile);
        let Some(id) = banner else { return Task::none() };
        let api = self.api.clone();
        let fetch = async move {
            let jpeg = api.banner(id).await.map_err(|err| err.to_string())?;
            tokio::task::spawn_blocking(move || photos::banner(&jpeg))
                .await
                .unwrap_or_else(|err| Err(err.to_string()))
        };
        Task::perform(fetch, move |res| {
            let banner = res.inspect_err(|err| log::warn!("perfil: banner não veio ({err})")).ok();
            Msg::Card(CardMsg::BannerFetched(id, banner))
        })
    }

    /// Alguém mudou de nome, foto ou status: vale em todas as listas.
    pub(super) fn update_user(&mut self, user: &User) {
        let lists = std::iter::once(&mut self.me)
            .chain(self.members.values_mut().flatten().map(|m| &mut m.user))
            .chain(self.friends.iter_mut().map(|r| &mut r.user))
            .chain(self.dms.iter_mut().map(|d| &mut d.user))
            .chain(self.dm_call.iter_mut().map(|call| &mut call.peer));
        for known in lists.filter(|known| known.id == user.id) {
            known.clone_from(user);
        }
        for log in self.logs.values_mut() {
            log.update_author(user);
        }
        for card in self.cards.of(user.id) {
            card.user.clone_from(user);
        }
    }

    /// Alguém que já apareceu em alguma lista ou conversa.
    fn find_user(&self, id: UserId) -> Option<&User> {
        std::iter::once(&self.me)
            .chain(self.members.values().flatten().map(|m| &m.user))
            .chain(self.friends.iter().map(|r| &r.user))
            .chain(self.dms.iter().map(|d| &d.user))
            .chain(self.logs.values().flat_map(|l| l.messages()).filter_map(|m| m.author.as_ref()))
            .find(|user| user.id == id)
    }

    /// O status de alguém, com `Invisible` para quem está offline. `None` para quem não é seu amigo
    /// nem está num grupo seu: o app não sabe se a pessoa está online.
    pub(super) fn status_of(&self, id: UserId) -> Option<Status> {
        if id == self.me.id {
            return Some(self.me.status);
        }
        let friend =
            self.friends.iter().find(|r| r.user.id == id && r.relation == Relation::Friend);
        let member = self.members.values().flatten().find(|m| m.user.id == id);
        let user = friend.map(|r| &r.user).or(member.map(|m| &m.user))?;
        let online = friend.is_some_and(|r| r.online)
            || self.online.values().any(|people| people.contains(&id));
        Some(if online { user.status } else { Status::Invisible })
    }

    /// O avatar com o status no canto.
    pub(super) fn face(&self, user: &User, side: f32) -> Element<'static, Msg> {
        let face = avatar(user.id, &user.display_name, side, false);
        let Some(status) = self.status_of(user.id) else { return face };
        let dot = (side * 0.22).max(10.0);
        // O contorno da cor do fundo separa o ponto da foto.
        let dot = container(status_icon(status, dot))
            .padding(2)
            .style(|_| container::Style { border: border::rounded(99), ..panel(theme::c().panel) });
        let corner = container(dot)
            .width(side + 4.0)
            .height(side + 4.0)
            .align_right(Length::Fill)
            .align_bottom(Length::Fill);
        stack![face, corner].width(side + 4.0).height(side + 4.0).into()
    }

    /// Onde o mini perfil abre: ao lado do mouse, do lado em que ele cabe. Na coluna da esquerda, ele
    /// fica fora dela: o vídeo pequeno da música, no pé da coluna, passaria por cima dele.
    fn peek_at(&self) -> Point {
        let Point { x, y } = self.cursor;
        let right = if x < self.side_width { self.side_width + EDGE } else { x + PEEK_GAP };
        let fits = right + PEEK_WIDTH + EDGE <= self.window.width;
        Point::new(if fits { right } else { (x - PEEK_GAP - PEEK_WIDTH).max(0.0) }, y)
    }

    /// O mini perfil. Não tem botões nem segura o mouse, que continua valendo para o que está
    /// embaixo.
    pub(super) fn peek_view(&self) -> Option<Element<'_, Msg>> {
        let card = self.cards.hover.as_ref()?.card.as_ref()?;
        let size = iced::Size::new(PEEK_WIDTH, 290.0);
        Some(place_at(card.at, size, move |_| float_card(self.peek(card), 0, PEEK_WIDTH)))
    }

    fn peek<'a>(&'a self, card: &'a Card) -> Element<'a, Msg> {
        let muted = theme::c().muted;
        let profile = self.cards.profiles.get(&card.user.id);
        let details = profile.map(|profile| &profile.details);
        let about = details.filter(|d| !d.about.is_empty()).map(|d| {
            text(shorten(&d.about, PEEK_ABOUT)).size(13).wrapping(text::Wrapping::WordOrGlyph)
        });
        let games = details.filter(|d| !d.games.is_empty()).map(|d| {
            let games = d.games.iter().take(PEEK_GAMES).cloned().collect::<Vec<_>>().join(", ");
            let more = if d.games.len() > PEEK_GAMES { " e mais" } else { "" };
            text(format!("Joga {games}{more}"))
                .size(12)
                .color(muted)
                .wrapping(text::Wrapping::WordOrGlyph)
        });
        let body = column![self.who(&card.user, 48.0, 16.0)].push(about).push(games).spacing(8);
        let banner = card_banner(card.user.id, self.cards.banner(profile), PEEK_WIDTH);
        column![banner, container(body).padding(12).width(Length::Fill)].into()
    }

    /// O cartão de quem foi clicado, no lugar do mouse.
    pub(super) fn card_view(&self) -> Option<Element<'_, Msg>> {
        let card = self.cards.open.as_ref()?;
        let size = iced::Size::new(CARD_WIDTH, self.card_height(card));
        Some(place_at(card.at, size, move |area| {
            // Numa janela baixa, um perfil comprido rola por dentro.
            let content = scroll(self.card(card));
            let card = container(float_card(content, 0, CARD_WIDTH));
            opaque(card.max_height(area.height - 2.0 * EDGE))
        }))
    }

    /// Estimada para mais: só decide se o cartão abre para baixo.
    #[allow(clippy::cast_precision_loss)] // poucas linhas
    fn card_height(&self, card: &Card) -> f32 {
        let details = self.cards.profiles.get(&card.user.id).map(|profile| &profile.details);
        // Na letra mais larga cabem 21 por linha.
        let lines = |about: &str| about.lines().map(|l| 1 + l.chars().count() / 21).sum::<usize>();
        let about = details.map_or(1, |d| lines(&d.about)) as f32 * 20.0;
        let games = details.map_or(0, |d| d.games.len()) as f32 * 26.0;
        let statuses = if card.user.id == self.me.id { 4.0 * 32.0 } else { 0.0 };
        CARD_WIDTH / BANNER_RATIO + 280.0 + about + games + statuses
    }

    fn card<'a>(&'a self, card: &'a Card) -> Element<'a, Msg> {
        let muted = theme::c().muted;
        let user = &card.user;
        let profile = self.cards.profiles.get(&user.id);
        let rest: Element<'_, Msg> = match profile {
            Some(profile) => profile_details(profile),
            None if card.failed => {
                text("Não consegui carregar o perfil.").size(13).color(muted).into()
            }
            None => text("Carregando…").size(13).color(muted).into(),
        };
        let mine = user.id == self.me.id;
        let body = column![self.who(user, 64.0, 18.0), rest]
            .push(mine.then(|| self.status_picker(false)))
            .push(self.card_actions(user))
            .spacing(12);
        let banner = card_banner(user.id, self.cards.banner(profile), CARD_WIDTH);
        column![banner, container(body).padding(16).width(Length::Fill)].into()
    }

    /// A foto, o nome, o @, o status e o cargo no grupo aberto.
    fn who<'a>(&'a self, user: &'a User, side: f32, size: f32) -> Element<'a, Msg> {
        let muted = theme::c().muted;
        let member = self
            .selected_guild
            .filter(|_| !self.friends_open)
            .and_then(|guild| self.member(guild, user.id));
        let status = self.status_of(user.id).map(|status| {
            let label = if user.id == self.me.id { status_name(status) } else { seen_as(status) };
            row![status_icon(status, 10.0), text(label).size(12).color(muted)]
                .spacing(6)
                .align_y(iced::Alignment::Center)
        });
        // Uma palavra enorme quebra no meio em vez de sair do cartão.
        let name = text(&user.display_name)
            .size(size)
            .font(theme::TITLE)
            .wrapping(text::Wrapping::WordOrGlyph);
        let words = column![name, text!("@{}", user.username).size(13).color(muted)]
            .push(status)
            .push(member.and_then(role_name).map(pill))
            .spacing(4)
            .width(Length::Fill);
        row![avatar(user.id, &user.display_name, side, false), words]
            .spacing(12)
            .align_y(iced::Alignment::Center)
            .into()
    }

    /// Os status para escolher, com o de agora marcado. `hints` explica cada um.
    pub(super) fn status_picker(&self, hints: bool) -> Element<'_, Msg> {
        let c = theme::c();
        let options = Status::ALL.map(|status| {
            let hint = hints.then(|| text(status_hint(status)).size(12).color(c.muted));
            let words = column![text(status_name(status))].push(hint).width(Length::Fill);
            let line = row![status_icon(status, 12.0), words]
                .push((status == self.me.status).then(|| icon(CHECK, 16.0, c.accent_text)))
                .spacing(10)
                .align_y(iced::Alignment::Center);
            button(line)
                .width(Length::Fill)
                .padding([6, 8])
                .on_press(Msg::Card(CardMsg::SetStatus(status)))
                .style(theme::ghost_button)
                .into()
        });
        Column::with_children(options).into()
    }

    fn card_actions(&self, user: &User) -> Element<'_, Msg> {
        let id = user.id;
        let buttons = row![].spacing(8);
        if id == self.me.id {
            let edit = Msg::Settings(Some(Section::Profile));
            return buttons
                .push(action(SETTINGS, "Editar perfil", Some(edit), Tone::Neutral))
                .into();
        }
        match friends::relation_with(&self.friends, id) {
            Relation::Friend => buttons
                .push(action(CHAT, "Enviar mensagem", Some(Msg::MessageUser(id)), Tone::Primary))
                .push(
                    self.can_call(id)
                        .then(|| action(PHONE, "Ligar", Some(Msg::CallUser(id)), Tone::Neutral)),
                ),
            Relation::Incoming => buttons
                .push(action(CHECK, "Aceitar amizade", Some(Msg::AcceptFriend(id)), Tone::Primary))
                .push(action(X, "Recusar", Some(Msg::CancelFriend(id)), Tone::Neutral)),
            Relation::Outgoing => buttons.push(action(
                X,
                "Cancelar pedido de amizade",
                Some(Msg::CancelFriend(id)),
                Tone::Neutral,
            )),
            Relation::None => buttons.push(action(
                PERSON_PLUS,
                "Adicionar amigo",
                Some(Msg::AddFriend(user.username.clone())),
                Tone::Neutral,
            )),
        }
        .into()
    }
}

/// O banner no topo de um cartão com `width` pontos, com uma margem fina em volta.
fn card_banner<'a>(user: UserId, shown: Option<&image::Handle>, width: f32) -> Element<'a, Msg> {
    let banner = banner(user, shown, width - 2.0 * BANNER_GAP);
    container(banner).padding(iced::Padding::new(BANNER_GAP).bottom(0)).into()
}

#[allow(clippy::cast_precision_loss)] // 768 por 256
pub(super) const BANNER_RATIO: f32 = BANNER_WIDTH as f32 / BANNER_HEIGHT as f32;

/// O banner ou, sem ele, uma faixa na cor da pessoa.
pub(super) fn banner<'a>(
    user: UserId,
    shown: Option<&image::Handle>,
    width: f32,
) -> Element<'a, Msg> {
    let height = width / BANNER_RATIO;
    match shown {
        Some(banner) => {
            image(banner.clone()).width(width).height(height).border_radius(theme::RADIUS).into()
        }
        None => container(space())
            .width(width)
            .height(height)
            .style(move |_| container::Style {
                border: border::rounded(theme::RADIUS),
                ..panel(theme::person(user))
            })
            .into(),
    }
}

/// O que a pessoa escreveu, e desde quando ela está no Call.
fn profile_details(profile: &Profile) -> Element<'_, Msg> {
    let muted = theme::c().muted;
    let ProfileDetails { about, games, steam } = &profile.details;
    let title = |label: String| text(label).size(12).color(muted);
    let about = (!about.is_empty())
        .then(|| text(about).line_height(iced::Pixels(20.0)).wrapping(text::Wrapping::WordOrGlyph));
    let games = (!games.is_empty()).then(|| {
        let games = games.iter().map(|game| pill(game));
        let games = iced::widget::Row::with_children(games).spacing(6).wrap().vertical_spacing(6);
        column![title("Jogos favoritos".to_owned()), games].spacing(6)
    });
    let steam = (!steam.is_empty()).then(|| {
        let copy = Msg::Card(CardMsg::CopySteam(steam.clone()));
        let name = mouse_area(text(steam).wrapping(text::Wrapping::WordOrGlyph))
            .on_press(copy)
            .interaction(Interaction::Pointer);
        column![title("Na Steam".to_owned()), tip(name, "Copiar", tooltip::Position::Top)]
            .spacing(2)
    });
    column![]
        .push(about)
        .push(games)
        .push(steam)
        .push(title(member_since(profile.since)))
        .spacing(12)
        .into()
}

fn member_since(since: DateTime<Utc>) -> String {
    const MONTHS: [&str; 12] = [
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ];
    let since = since.with_timezone(&Local);
    format!("No Call desde {} de {}", MONTHS[since.month0() as usize], since.year())
}

/// O texto numa linha corrida, com reticências se passar de `max` caracteres.
fn shorten(raw: &str, max: usize) -> String {
    let line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(max) {
        Some((cut, _)) => format!("{}…", line[..cut].trim_end()),
        None => line,
    }
}

/// O desenho do status: além da cor, cada um tem a sua forma.
fn status_icon<'a>(status: Status, side: f32) -> svg::Svg<'a> {
    let c = theme::c();
    let (glyph, color) = match status {
        Status::Available => (AVAILABLE, c.speaking),
        Status::Away => (ASLEEP, c.warning),
        Status::Busy => (BUSY, c.danger),
        Status::Invisible => (OFFLINE, c.muted),
    };
    icon(glyph, side, color)
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Available => "Disponível",
        Status::Away => "Ausente",
        Status::Busy => "Ocupado",
        Status::Invisible => "Invisível",
    }
}

/// O status de outra pessoa: ninguém a vê invisível, só offline.
fn seen_as(status: Status) -> &'static str {
    if status == Status::Invisible { "Offline" } else { status_name(status) }
}

fn status_hint(status: Status) -> &'static str {
    match status {
        Status::Available => "Pode falar com você",
        Status::Away => "Longe do computador",
        Status::Busy => "Sem som de mensagem nova; as ligações continuam tocando",
        Status::Invisible => "Os outros veem você offline",
    }
}

/// O que abre o cartão de `user` com um clique e o mini perfil com o mouse parado.
pub(super) fn opens_card<'a>(
    user: UserId,
    content: impl Into<Element<'a, Msg>>,
) -> iced::widget::MouseArea<'a, Msg> {
    peeks(user, content).on_press(Msg::Card(CardMsg::Open(user))).interaction(Interaction::Pointer)
}

/// O que mostra o mini perfil de `user` com o mouse parado.
pub(super) fn peeks<'a>(
    user: UserId,
    content: impl Into<Element<'a, Msg>>,
) -> iced::widget::MouseArea<'a, Msg> {
    mouse_area(content).on_move(move |_| Msg::Card(CardMsg::Over(user)))
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{
        super::profile::tests::{api_error, profile, user},
        *,
    };

    /// Ana, com a Bia e o Caio de amigos, os dois online.
    fn chat() -> (Chat, User, User) {
        let mut chat = Chat::new(ApiClient::new("http://localhost:1"), user(9, "Ana")).0;
        let (bia, caio) = (user(2, "Bia"), user(3, "Caio"));
        for user in [bia.clone(), caio.clone()] {
            let relation = Relation::Friend;
            friends::upsert(&mut chat.friends, Relationship { user, relation, online: true });
        }
        (chat, bia, caio)
    }

    #[test]
    fn the_card_shows_who_was_clicked_and_ignores_late_answers() {
        let (mut chat, bia, caio) = chat();
        let _ = chat.on_card(CardMsg::Open(UserId(Uuid::from_u128(77))));
        assert!(chat.cards.open.is_none(), "ninguém que o app conheça");

        let _ = chat.on_card(CardMsg::Open(bia.id));
        let _ = chat.on_card(CardMsg::Open(caio.id));
        let _ = chat.on_card(CardMsg::Loaded(bia.id, Err(api_error())));
        assert!(chat.cards.open.as_ref().is_some_and(|c| c.user.id == caio.id && !c.failed));
        let _ = chat.on_card(CardMsg::Loaded(caio.id, Ok(profile(caio.clone(), "sou o caio"))));
        assert_eq!(chat.cards.profiles[&caio.id].details.about, "sou o caio");
        assert!(chat.card_view().is_some());
        let _ = chat.handle(Msg::CloseMenu);
        assert!(chat.card_view().is_none());
    }

    #[test]
    fn the_mini_profile_waits_for_the_mouse_to_rest_on_someone() {
        let (mut chat, bia, caio) = chat();
        let over = |chat: &mut Chat, user: &User| {
            let _ = chat.on_card(CardMsg::Over(user.id));
            let _ = chat.handle(Msg::Cursor(Point::new(50.0, 50.0)));
            chat.cards.hovers
        };
        let passing = over(&mut chat, &bia);
        let resting = over(&mut chat, &caio);
        assert_eq!(over(&mut chat, &caio), resting, "andar em cima da mesma pessoa não recomeça");
        let _ = chat.on_card(CardMsg::Peek(passing));
        assert!(chat.peek_view().is_none(), "só passou pela Bia");
        let _ = chat.on_card(CardMsg::Peek(resting));
        assert!(chat.peek_view().is_some());

        let _ = chat.handle(Msg::Cursor(Point::new(500.0, 50.0)));
        assert!(chat.peek_view().is_none(), "o mouse saiu de cima");
        let _ = chat.on_card(CardMsg::Peek(resting));
        assert!(chat.peek_view().is_none(), "e o aviso atrasado não o traz de volta");
    }

    #[test]
    fn the_mini_profile_leaves_when_the_card_opens_or_the_mouse_leaves_the_window() {
        let (mut chat, bia, _) = chat();
        for close in [CardMsg::Open(bia.id), CardMsg::Left] {
            let _ = chat.on_card(CardMsg::Over(bia.id));
            let _ = chat.on_card(CardMsg::Peek(chat.cards.hovers));
            assert!(chat.peek_view().is_some());
            let _ = chat.on_card(close);
            assert!(chat.peek_view().is_none());
        }
    }

    #[test]
    fn the_mini_profile_opens_beside_the_mouse_inside_the_window() {
        let (mut chat, ..) = chat();
        chat.window = iced::Size::new(960.0, 600.0);
        chat.side_width = 300.0;
        chat.cursor = Point::new(100.0, 40.0);
        assert_eq!(chat.peek_at(), Point::new(300.0 + EDGE, 40.0), "fora da coluna");
        chat.cursor = Point::new(400.0, 40.0);
        assert_eq!(chat.peek_at(), Point::new(400.0 + PEEK_GAP, 40.0));
        chat.cursor = Point::new(900.0, 40.0);
        assert_eq!(chat.peek_at(), Point::new(900.0 - PEEK_GAP - PEEK_WIDTH, 40.0));
    }

    #[test]
    fn who_is_offline_has_no_other_status() {
        let (mut chat, bia, _) = chat();
        let busy = User { status: Status::Busy, ..bia.clone() };
        let _ = chat.apply(ServerEvent::UserUpdate(busy));
        assert_eq!(chat.status_of(bia.id), Some(Status::Busy));
        friends::set_online(&mut chat.friends, bia.id, false);
        assert_eq!(chat.status_of(bia.id), Some(Status::Invisible));
        assert_eq!(seen_as(Status::Invisible), "Offline");
        assert_eq!(chat.status_of(UserId(Uuid::from_u128(77))), None, "um desconhecido");
    }

    #[test]
    fn your_status_changes_when_the_server_accepts() {
        let (mut chat, ..) = chat();
        let _ = chat.on_card(CardMsg::SetStatus(Status::Invisible));
        let _ = chat.on_card(CardMsg::StatusSet(Err(api_error())));
        assert_eq!(chat.status_of(chat.me.id), Some(Status::Available));
        assert!(chat.notice.is_some());
        let me = User { status: Status::Invisible, ..chat.me.clone() };
        let _ = chat.on_card(CardMsg::StatusSet(Ok(me)));
        assert_eq!(chat.status_of(chat.me.id), Some(Status::Invisible));
    }

    #[test]
    fn what_was_seen_has_a_limit() {
        let (mut chat, ..) = chat();
        let banner = image::Handle::from_rgba(1, 1, vec![0; 4]);
        for id in 0..500 {
            let _ = chat.learn_profile(profile(user(id, "X"), ""));
            let id = AvatarId(Uuid::from_u128(id));
            let _ = chat.on_card(CardMsg::BannerFetched(id, Some(banner.clone())));
            assert!(chat.cards.banners.contains_key(&id), "o que acabou de chegar fica");
        }
        assert!(chat.cards.profiles.len() <= PROFILES_KEPT);
        assert!(chat.cards.banners.len() <= BANNERS_KEPT);
    }

    #[test]
    fn long_texts_are_shortened_for_the_mini_profile() {
        assert_eq!(shorten("oi,\ntudo  bem?", 20), "oi, tudo bem?");
        assert_eq!(shorten("ação é tudo", 5), "ação…");
        assert_eq!(shorten("ação", 4), "ação");
    }

    #[test]
    fn the_account_age_is_written_in_words() {
        let since = "2026-12-15T12:00:00Z".parse().unwrap();
        assert_eq!(member_since(since), "No Call desde dezembro de 2026");
    }
}
