//! A aba Perfil das Configurações, com o recorte da foto e do banner.

use std::path::PathBuf;

use call_core::crop::{Area, Crop, ZOOM_MAX};
use iced::{
    mouse::{Interaction, ScrollDelta},
    widget::{column, image},
};
use proto::{
    AvatarId, Profile,
    profile::{
        ABOUT_MAX, ABOUT_MAX_LINES, AVATAR_SIDE, BANNER_HEIGHT, BANNER_WIDTH, GAMES_MAX,
        ProfileDetails, clean_about, clean_games, clean_steam,
    },
};

use super::{
    card::{BANNER_RATIO, banner},
    *,
};
use crate::photos::{self, Faces, Picture};

/// O que se escolhe de um arquivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Photo,
    Banner,
}

impl Shape {
    /// O tamanho em pixels que vai para o servidor.
    fn pixels(self) -> (u32, u32) {
        match self {
            Self::Photo => (AVATAR_SIDE, AVATAR_SIDE),
            Self::Banner => (BANNER_WIDTH, BANNER_HEIGHT),
        }
    }

    fn ratio(self) -> f32 {
        match self {
            Self::Photo => 1.0,
            Self::Banner => BANNER_RATIO,
        }
    }

    /// A largura do quadro do recorte na tela.
    fn frame(self) -> f32 {
        match self {
            Self::Photo => 280.0,
            Self::Banner => 480.0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ProfileMsg {
    /// O seu perfil, para a aba.
    Mine(Res<Profile>),
    Pick(Shape),
    Picked(Shape, Option<PathBuf>),
    Opened(Shape, Result<Arc<Picture>, String>),
    Zoom(f32),
    /// Segurou (`true`) ou soltou a foto no quadro.
    Hold(bool),
    /// O mouse andou, no diálogo do recorte.
    Moved(Point),
    CancelCrop,
    UseCrop,
    RemovePhoto,
    PhotoSaved(Res<User>),
    RemoveBanner,
    BannerSaved(Res<Profile>),
    Edit(text_editor::Action),
    Games(String),
    Steam(String),
    Save,
    Saved(Res<Profile>),
    /// Alguma tela desenhou alguém com uma foto que ainda não desceu.
    PhotosWanted,
    PhotoFetched(AvatarId, Option<Faces>),
}

/// A imagem escolhida, no diálogo do recorte.
struct Cropping {
    shape: Shape,
    picture: Arc<Picture>,
    crop: Crop,
    held: bool,
    mouse: Point,
    error: Option<String>,
}

#[derive(Default)]
pub(super) struct ProfilePage {
    /// O que está guardado no servidor; `None`: ainda não chegou.
    saved: Option<Result<Profile, String>>,
    about: text_editor::Content,
    /// Os jogos, separados por vírgulas.
    games: String,
    steam: String,
    cropping: Option<Cropping>,
    busy: bool,
    said: Option<Result<&'static str, String>>,
}

impl ProfilePage {
    pub(super) fn cropping(&self) -> bool {
        self.cropping.is_some()
    }

    /// As Configurações abriram, fecharam ou mudaram de aba: o que não foi salvo some.
    pub(super) fn close_edit(&mut self) {
        *self = Self { busy: self.busy, ..Self::default() };
    }

    fn load(&mut self, profile: Profile) {
        self.about = text_editor::Content::with_text(&profile.details.about);
        self.games = profile.details.games.join(", ");
        self.steam.clone_from(&profile.details.steam);
        self.saved = Some(Ok(profile));
    }

    fn typed(&self) -> ProfileDetails {
        ProfileDetails {
            about: self.about.text(),
            games: self.games.split(',').map(str::to_owned).collect(),
            steam: self.steam.clone(),
        }
    }

    /// Os textos a salvar, se algum mudou e todos cabem.
    fn changed(&self) -> Option<ProfileDetails> {
        let saved = self.saved.as_ref()?.as_ref().ok()?;
        self.typed().clean().ok().filter(|details| *details != saved.details)
    }

    /// Algo saiu errado: no recorte aberto, a frase aparece nele.
    fn failed(&mut self, why: String) {
        self.busy = false;
        match &mut self.cropping {
            Some(cropping) => cropping.error = Some(why),
            None => self.said = Some(Err(why)),
        }
    }
}

impl Chat {
    pub(super) fn on_profile(&mut self, msg: ProfileMsg) -> Task<Msg> {
        let page = &mut self.profile;
        match msg {
            ProfileMsg::Mine(Ok(profile)) => {
                page.load(profile.clone());
                return self.learn_profile(profile);
            }
            ProfileMsg::Mine(Err(err)) => {
                page.saved = Some(Err(err.to_string()));
                self.expired |= err.is_unauthorized();
            }
            ProfileMsg::Pick(shape) => {
                page.said = None;
                let title = match shape {
                    Shape::Photo => "Escolha a sua foto",
                    Shape::Banner => "Escolha o seu banner",
                };
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_title(title)
                            .add_filter("Imagem", &flash::EXTENSIONS)
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    move |path| Msg::Profile(ProfileMsg::Picked(shape, path)),
                );
            }
            ProfileMsg::Picked(_, None) => {}
            ProfileMsg::Picked(shape, Some(path)) => {
                page.busy = true;
                let back = theme::person(self.me.id);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || photos::open(&path, back).map(Arc::new))
                            .await
                            .unwrap_or_else(|err| Err(err.to_string()))
                    },
                    move |res| Msg::Profile(ProfileMsg::Opened(shape, res)),
                );
            }
            ProfileMsg::Opened(shape, res) => {
                page.busy = false;
                // A aba fechou enquanto a imagem abria.
                if self.audio_dialog.is_none() || self.section != Section::Profile {
                    return Task::none();
                }
                match res {
                    Ok(picture) => {
                        let (width, height) = picture.size();
                        page.cropping = Some(Cropping {
                            shape,
                            picture,
                            crop: Crop::new(width, height, shape.ratio()),
                            held: false,
                            mouse: Point::ORIGIN,
                            error: None,
                        });
                    }
                    Err(why) => page.said = Some(Err(why)),
                }
            }
            ProfileMsg::Zoom(zoom) => {
                if let Some(cropping) = &mut page.cropping {
                    cropping.crop.set_zoom(zoom);
                }
            }
            ProfileMsg::Hold(held) => {
                if let Some(cropping) = &mut page.cropping {
                    cropping.held = held;
                }
            }
            ProfileMsg::Moved(to) => {
                if let Some(cropping) = &mut page.cropping {
                    let moved = to - cropping.mouse;
                    cropping.mouse = to;
                    if cropping.held {
                        cropping.crop.drag(moved.x, moved.y, cropping.shape.frame());
                    }
                }
            }
            // Enviando, já não dá para voltar atrás: o Esc espera, como o botão.
            ProfileMsg::CancelCrop if page.busy => {}
            ProfileMsg::CancelCrop => page.cropping = None,
            ProfileMsg::UseCrop => {
                let Some(cropping) = page.cropping.as_mut().filter(|_| !page.busy) else {
                    return Task::none();
                };
                cropping.error = None;
                page.busy = true;
                let (picture, area) = (cropping.picture.clone(), cropping.crop.area());
                let (width, height) = cropping.shape.pixels();
                let cut = async move {
                    // Sem os pixels (nunca acontece), o servidor recusa e o erro aparece.
                    let pixels = move || picture.cut(area, width, height);
                    tokio::task::spawn_blocking(pixels).await.unwrap_or_default()
                };
                return match cropping.shape {
                    Shape::Photo => self.call(
                        |api| async move { api.set_avatar(cut.await).await },
                        |res| Msg::Profile(ProfileMsg::PhotoSaved(res)),
                    ),
                    Shape::Banner => self.call(
                        |api| async move { api.set_banner(cut.await).await },
                        |res| Msg::Profile(ProfileMsg::BannerSaved(res)),
                    ),
                };
            }
            ProfileMsg::RemovePhoto => {
                page.busy = true;
                page.said = None;
                return self.call(
                    |api| async move { api.remove_avatar().await },
                    |res| Msg::Profile(ProfileMsg::PhotoSaved(res)),
                );
            }
            ProfileMsg::PhotoSaved(Ok(me)) => {
                page.busy = false;
                page.cropping = None;
                let words = if me.avatar.is_some() { "Foto trocada." } else { "Foto removida." };
                page.said = Some(Ok(words));
                self.update_user(&me);
            }
            ProfileMsg::RemoveBanner => {
                page.busy = true;
                page.said = None;
                return self.call(
                    |api| async move { api.remove_banner().await },
                    |res| Msg::Profile(ProfileMsg::BannerSaved(res)),
                );
            }
            ProfileMsg::BannerSaved(Ok(profile)) => {
                page.busy = false;
                page.cropping = None;
                let changed = profile.banner.is_some();
                page.said = Some(Ok(if changed { "Banner trocado." } else { "Banner removido." }));
                page.saved = Some(Ok(profile.clone()));
                return self.learn_profile(profile);
            }
            ProfileMsg::PhotoSaved(Err(err))
            | ProfileMsg::BannerSaved(Err(err))
            | ProfileMsg::Saved(Err(err)) => {
                page.failed(err.to_string());
                self.expired |= err.is_unauthorized();
            }
            ProfileMsg::Edit(action) => {
                if action.is_edit() {
                    page.said = None;
                }
                page.about.perform(action);
            }
            ProfileMsg::Games(typed) => {
                page.said = None;
                page.games = typed;
            }
            ProfileMsg::Steam(typed) => {
                page.said = None;
                page.steam = typed;
            }
            ProfileMsg::Save => {
                let Some(details) = page.changed().filter(|_| !page.busy) else {
                    return Task::none();
                };
                page.busy = true;
                return self.call(
                    |api| async move { api.update_profile(&details).await },
                    |res| Msg::Profile(ProfileMsg::Saved(res)),
                );
            }
            // O que foi digitado enquanto salvava continua nas caixas.
            ProfileMsg::Saved(Ok(profile)) => {
                page.busy = false;
                page.said = Some(Ok("Perfil salvo."));
                page.saved = Some(Ok(profile.clone()));
                return self.learn_profile(profile);
            }
            ProfileMsg::PhotosWanted => return self.fetch_photos(),
            ProfileMsg::PhotoFetched(id, faces) => {
                photos::loaded(id, faces);
                return self.fetch_photos();
            }
        }
        Task::none()
    }

    /// Busca o que está guardado, para a aba Perfil.
    pub(super) fn load_my_profile(&self) -> Task<Msg> {
        self.load_profile(self.me.id, |res| Msg::Profile(ProfileMsg::Mine(res)))
    }

    fn fetch_photos(&self) -> Task<Msg> {
        Task::batch(photos::take().into_iter().map(|id| {
            let api = self.api.clone();
            let fetch = async move {
                let jpeg = api.avatar(id).await.map_err(|err| err.to_string())?;
                tokio::task::spawn_blocking(move || Faces::decode(&jpeg))
                    .await
                    .unwrap_or_else(|err| Err(err.to_string()))
            };
            Task::perform(fetch, move |res| {
                let faces = res.inspect_err(|err| log::warn!("perfil: foto não veio ({err})")).ok();
                Msg::Profile(ProfileMsg::PhotoFetched(id, faces))
            })
        }))
    }

    pub(super) fn profile_settings(&self) -> Element<'_, Msg> {
        let muted = theme::c().muted;
        let page = &self.profile;
        let press = |msg| (!page.busy).then_some(Msg::Profile(msg));
        let has_photo = self.me.avatar.is_some();
        let pick = if has_photo { "Trocar foto" } else { "Escolher foto" };
        let remove = has_photo.then(|| small_button("Remover", press(ProfileMsg::RemovePhoto)));
        let photo = row![
            avatar(self.me.id, &self.me.display_name, 96.0, false),
            column![
                text(&self.me.display_name).size(18).font(bold()),
                text!("@{}", self.me.username).size(13).color(muted),
                space().height(4),
                row![small_button(pick, press(ProfileMsg::Pick(Shape::Photo)))]
                    .push(remove)
                    .spacing(8),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .spacing(16)
        .align_y(iced::Alignment::Center);

        let rest: Element<'_, Msg> = match &page.saved {
            None => text("Carregando…").color(muted).into(),
            Some(Err(why)) => {
                let again = Msg::Settings(Some(Section::Profile));
                let again = small_button("Tentar de novo", Some(again));
                setting("Não consegui carregar o perfil", why.clone(), again)
            }
            Some(Ok(profile)) => {
                column![self.banner_setting(profile), page.texts()].spacing(8).into()
            }
        };
        let body = column![
            container(photo).padding([12, 0]),
            settings_title("Status"),
            self.status_picker(true),
            rest,
            text(
                "O perfil aparece para os seus amigos, para quem está num grupo ou já conversou \
                 com você e para quem recebe um pedido de amizade seu."
            )
            .size(12)
            .color(muted),
        ]
        .spacing(8);
        // O aviso fica fora do que rola: ele fala tanto da foto, no topo, quanto dos textos.
        column![scroll(body).spacing(8).height(Length::Fill)]
            .push(said(page.said.as_ref()))
            .spacing(8)
            .into()
    }

    fn banner_setting<'a>(&'a self, profile: &'a Profile) -> Element<'a, Msg> {
        let press = |msg| (!self.profile.busy).then_some(Msg::Profile(msg));
        let has = profile.banner.is_some();
        let pick = if has { "Trocar banner" } else { "Escolher banner" };
        let shown = banner(self.me.id, self.cards.banner(Some(profile)), 192.0);
        let words = column![
            text("A imagem no topo do seu perfil.").size(12).color(theme::c().muted),
            row![small_button(pick, press(ProfileMsg::Pick(Shape::Banner)))]
                .push(has.then(|| small_button("Remover", press(ProfileMsg::RemoveBanner))))
                .spacing(8),
        ]
        .spacing(8);
        let line = row![shown, words].spacing(16).align_y(iced::Alignment::Center);
        column![settings_title("Banner"), line].into()
    }

    /// O recorte da imagem, por cima das Configurações. A camada inteira segue o mouse, para o
    /// arrasto continuar fora do quadro.
    pub(super) fn crop_layer(&self) -> Option<Element<'_, Msg>> {
        let cropping = self.profile.cropping.as_ref()?;
        let layer = mouse_area(modal(cropping.view(self.profile.busy)))
            .on_move(|to| Msg::Profile(ProfileMsg::Moved(to)))
            .on_release(Msg::Profile(ProfileMsg::Hold(false)));
        Some(layer.into())
    }
}

impl ProfilePage {
    fn texts(&self) -> Element<'_, Msg> {
        let c = theme::c();
        let about = self.about.text();
        let count = about.trim().chars().count();
        let hint = match clean_about(&about) {
            Err(_) if count <= ABOUT_MAX => text!("Até {ABOUT_MAX_LINES} linhas").color(c.danger),
            Err(_) => text!("{count}/{ABOUT_MAX}").color(c.danger),
            Ok(_) => text!("{count}/{ABOUT_MAX}").color(c.muted),
        };
        let typed = self.typed();
        let games = match clean_games(&typed.games) {
            Ok(_) => text!("Até {GAMES_MAX}, separados por vírgulas").color(c.muted),
            Err(why) => text(sentence(why)).color(c.danger),
        };
        let steam = match clean_steam(&typed.steam) {
            Ok(_) => text("O nome que os outros procuram para achar você lá").color(c.muted),
            Err(why) => text(sentence(why)).color(c.danger),
        };
        let field = |hint, value, typed: fn(String) -> ProfileMsg| {
            text_input(hint, value)
                .on_input(move |value| Msg::Profile(typed(value)))
                .on_submit(Msg::Profile(ProfileMsg::Save))
                .padding([8, 12])
                .style(field_style)
        };
        let save = self.changed().filter(|_| !self.busy);
        column![
            settings_title("Sobre você"),
            text_editor(&self.about)
                .placeholder("Conte algo sobre você")
                .on_action(|action| Msg::Profile(ProfileMsg::Edit(action)))
                .padding([8, 12])
                .height(128)
                .line_height(iced::Pixels(20.0))
                .wrapping(text::Wrapping::WordOrGlyph)
                .style(editor_style),
            hint.size(12),
            settings_title("Jogos favoritos"),
            field("Counter-Strike 2, Minecraft", &self.games, ProfileMsg::Games),
            games.size(12),
            settings_title("Nome na Steam"),
            field("", &self.steam, ProfileMsg::Steam),
            steam.size(12),
            row![
                space().width(Length::Fill),
                button(text("Salvar").font(bold()))
                    .padding([8, 14])
                    .on_press_maybe(save.map(|_| Msg::Profile(ProfileMsg::Save)))
                    .style(theme::primary_button),
            ],
        ]
        .spacing(8)
        .into()
    }
}

/// A frase do `proto` com cara de frase.
fn sentence(why: &str) -> String {
    let mut chars = why.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

impl Cropping {
    fn view(&self, busy: bool) -> Element<'_, Msg> {
        let Area { x, y, width, height } = self.crop.area();
        let region = iced::Rectangle { x, y, width, height };
        let frame = self.shape.frame();
        let (title, using) = match self.shape {
            Shape::Photo => ("Ajustar a foto", "Usar esta foto"),
            Shape::Banner => ("Ajustar o banner", "Usar este banner"),
        };
        let photo = image(self.picture.handle.clone())
            .crop(region)
            .content_fit(iced::ContentFit::Fill)
            .width(frame)
            .height(frame / self.shape.ratio())
            .border_radius(theme::RADIUS_BIG);
        let zoom = self.crop.zoom();
        let photo = mouse_area(photo)
            .on_press(Msg::Profile(ProfileMsg::Hold(true)))
            .on_scroll(move |delta| {
                let up = match delta {
                    ScrollDelta::Lines { y, .. } => y,
                    ScrollDelta::Pixels { y, .. } => y / 60.0,
                };
                Msg::Profile(ProfileMsg::Zoom(zoom + up * 0.2))
            })
            .interaction(if self.held { Interaction::Grabbing } else { Interaction::Grab });
        let c = theme::c();
        let error = self
            .error
            .as_ref()
            .map(|why| row![icon(ALERT, 18.0, c.danger), text(why).color(c.danger)].spacing(8));
        let press = |msg| (!busy).then_some(Msg::Profile(msg));
        let buttons = row![
            space().width(Length::Fill),
            button("Cancelar")
                .padding([8, 14])
                .on_press_maybe(press(ProfileMsg::CancelCrop))
                .style(theme::ghost_button),
            button(text(if busy { "Enviando…" } else { using }).font(bold()))
                .padding([8, 14])
                .on_press_maybe(press(ProfileMsg::UseCrop))
                .style(theme::primary_button),
        ]
        .spacing(8);
        let content = column![
            text(title).size(20).font(theme::TITLE),
            text("Arraste para posicionar e use a roda do mouse para aproximar.")
                .size(13)
                .color(c.muted),
            photo,
            row![
                text("Zoom").size(13),
                slider(1.0..=ZOOM_MAX, zoom, |zoom| Msg::Profile(ProfileMsg::Zoom(zoom)))
                    .step(0.05_f32),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center),
        ]
        .push(error)
        .push(buttons)
        .spacing(12)
        .width(frame);
        container(content).padding(24).style(|_| card_style()).into()
    }
}

/// O cargo de alguém no grupo, para quem não é só membro.
pub(super) fn role_name(member: &Member) -> Option<&'static str> {
    match (member.is_owner, member.role) {
        (true, _) => Some("dono"),
        (false, Role::Moderator) => Some("moderador"),
        (false, Role::Member) => None,
    }
}

/// Aprende as fotos de quem vem nesta mensagem.
pub(super) fn learn_photos(msg: &Msg) {
    match msg {
        Msg::Members(_, Ok(list)) => photos::learn(list.iter().map(|m| &m.user)),
        Msg::Friends(Ok(list)) => photos::learn(list.iter().map(|r| &r.user)),
        Msg::FriendAdded(Ok(rel)) | Msg::FriendAccepted(Ok(rel)) => photos::learn([&rel.user]),
        Msg::Dms(Ok(list)) => photos::learn(list.iter().map(|d| &d.user)),
        Msg::DmOpened(Ok(dm)) => photos::learn([&dm.user]),
        Msg::Page(_, _, Ok(list)) => photos::learn(list.iter().filter_map(|m| m.author.as_ref())),
        Msg::Sent(_, Ok(message)) => photos::learn(&message.author),
        Msg::Profile(ProfileMsg::PhotoSaved(Ok(user))) => photos::learn([user]),
        Msg::Profile(ProfileMsg::Mine(Ok(p))) | Msg::Card(CardMsg::Loaded(_, Ok(p))) => {
            photos::learn([&p.user]);
        }
        Msg::Gateway(gateway::Event::Server(event)) => match event {
            ServerEvent::UserUpdate(user) | ServerEvent::CallRing { caller: user, .. } => {
                photos::learn([user]);
            }
            ServerEvent::MessageCreate(message) | ServerEvent::MessageUpdate(message) => {
                photos::learn(&message.author);
            }
            ServerEvent::GuildMemberAdd { member, .. } => photos::learn([&member.user]),
            ServerEvent::FriendUpdate(rel) => photos::learn([&rel.user]),
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
pub(super) mod tests {
    use uuid::Uuid;

    use super::*;

    pub fn user(id: u128, name: &str) -> User {
        let (username, display_name) = (name.to_lowercase(), name.to_owned());
        User {
            id: UserId(Uuid::from_u128(id)),
            username,
            display_name,
            avatar: None,
            status: Default::default(),
        }
    }

    pub fn profile(user: User, about: &str) -> Profile {
        let details = ProfileDetails { about: about.into(), ..Default::default() };
        Profile { user, details, banner: None, since: chrono::DateTime::UNIX_EPOCH }
    }

    /// Na aba Perfil, com o "sobre" já carregado. As tarefas não rodam: só o estado muda.
    fn chat() -> Chat {
        let mut chat = Chat::new(ApiClient::new("http://localhost:1"), user(9, "Ana")).0;
        chat.audio_dialog = Some((Vec::new(), Vec::new()));
        chat.section = Section::Profile;
        let _ = chat.on_profile(ProfileMsg::Mine(Ok(profile(user(9, "Ana"), "oi"))));
        chat
    }

    fn type_text(chat: &mut Chat, typed: &str) {
        let paste = text_editor::Edit::Paste(Arc::new(typed.to_owned()));
        let _ = chat.on_profile(ProfileMsg::Edit(text_editor::Action::Move(
            text_editor::Motion::DocumentEnd,
        )));
        let _ = chat.on_profile(ProfileMsg::Edit(text_editor::Action::Edit(paste)));
    }

    pub fn api_error() -> Arc<ApiError> {
        Arc::new(ApiError::Status(500))
    }

    fn picture() -> Arc<Picture> {
        Arc::new(Picture::new(::image::RgbaImage::new(400, 200).into(), iced::Color::BLACK))
    }

    #[test]
    fn texts_are_saved_only_when_they_changed_and_fit() {
        let mut chat = chat();
        let changed = |chat: &Chat| chat.profile.changed();
        assert_eq!(changed(&chat), None);
        type_text(&mut chat, "  ");
        let _ = chat.on_profile(ProfileMsg::Games(" , ".into()));
        assert_eq!(changed(&chat), None, "só espaços e vírgulas");
        type_text(&mut chat, "tudo bem?");
        let _ = chat.on_profile(ProfileMsg::Games("Celeste, Hades,".into()));
        let _ = chat.on_profile(ProfileMsg::Steam(" ana ".into()));
        let details = ProfileDetails {
            about: "oi  tudo bem?".into(),
            games: vec!["Celeste".into(), "Hades".into()],
            steam: "ana".into(),
        };
        assert_eq!(changed(&chat), Some(details.clone()));
        let _ = chat.on_profile(ProfileMsg::Save);
        assert!(chat.profile.busy);
        let _ = chat.on_profile(ProfileMsg::Saved(Err(api_error())));
        assert!(!chat.profile.busy && changed(&chat).is_some(), "dá para tentar de novo");
        let saved = Profile { details, ..profile(user(9, "Ana"), "") };
        let _ = chat.on_profile(ProfileMsg::Saved(Ok(saved)));
        assert_eq!(changed(&chat), None);

        let _ = chat.on_profile(ProfileMsg::Games("a,b,c,d,e,f,g".into()));
        assert_eq!(changed(&chat), None, "jogos demais");
        let _ = chat.on_profile(ProfileMsg::Games("a,b".into()));
        assert!(changed(&chat).is_some());
        type_text(&mut chat, &"a".repeat(ABOUT_MAX));
        assert_eq!(changed(&chat), None, "comprido demais");
        drop(chat.profile_settings());
    }

    #[test]
    fn the_banner_has_its_own_crop() {
        let mut chat = chat();
        let _ = chat.on_profile(ProfileMsg::Opened(Shape::Banner, Ok(picture())));
        let area = chat.profile.cropping.as_ref().unwrap().crop.area();
        assert_eq!(area, Area { x: 0, y: 34, width: 400, height: 133 });
        let _ = chat.on_profile(ProfileMsg::UseCrop);
        type_text(&mut chat, " e tchau");
        let banner = Some(AvatarId(Uuid::nil()));
        let saved = Profile { banner, ..profile(user(9, "Ana"), "oi") };
        let _ = chat.on_profile(ProfileMsg::BannerSaved(Ok(saved)));
        assert!(!chat.profile.cropping() && !chat.profile.busy);
        assert!(chat.profile.changed().is_some(), "o texto não salvo continua");
        let _ = chat.on_profile(ProfileMsg::RemoveBanner);
        let _ = chat.on_profile(ProfileMsg::BannerSaved(Err(api_error())));
        assert!(matches!(chat.profile.said, Some(Err(_))));
    }

    #[test]
    fn the_photo_goes_through_the_crop() {
        let mut chat = chat();
        let _ = chat.on_profile(ProfileMsg::Opened(Shape::Photo, Ok(picture())));
        let square = |chat: &Chat| chat.profile.cropping.as_ref().unwrap().crop.area();
        assert_eq!(square(&chat).x, 100);
        // O mouse só arrasta com o botão apertado em cima da foto.
        let _ = chat.on_profile(ProfileMsg::Moved(Point::new(50.0, 50.0)));
        assert_eq!(square(&chat).x, 100);
        let _ = chat.on_profile(ProfileMsg::Hold(true));
        let _ =
            chat.on_profile(ProfileMsg::Moved(Point::new(50.0 + Shape::Photo.frame() / 4.0, 50.0)));
        assert_eq!(square(&chat).x, 50);
        let _ = chat.on_profile(ProfileMsg::Hold(false));
        let _ = chat.on_profile(ProfileMsg::Moved(Point::new(0.0, 0.0)));
        assert_eq!(square(&chat).x, 50);
        assert!(chat.crop_layer().is_some());

        let _ = chat.on_profile(ProfileMsg::UseCrop);
        assert!(chat.profile.busy);
        let _ = chat.escape();
        assert!(chat.profile.cropping(), "enviando, o Esc espera");
        let _ = chat.on_profile(ProfileMsg::PhotoSaved(Err(api_error())));
        assert!(chat.profile.cropping.as_ref().unwrap().error.is_some(), "o recorte continua");
        let me = User { avatar: Some(AvatarId(Uuid::nil())), ..user(9, "Ana") };
        let _ = chat.on_profile(ProfileMsg::PhotoSaved(Ok(me.clone())));
        assert!(!chat.profile.cropping());
        assert_eq!(chat.me, me);
    }

    #[test]
    fn escape_closes_the_crop_before_the_settings() {
        let mut chat = chat();
        let _ = chat.on_profile(ProfileMsg::Opened(Shape::Photo, Ok(picture())));
        let _ = chat.escape();
        assert!(!chat.profile.cropping() && chat.audio_dialog.is_some());
        let _ = chat.escape();
        assert!(chat.audio_dialog.is_none());
        // Uma imagem que termina de abrir depois não volta para a tela.
        let _ = chat.on_profile(ProfileMsg::Opened(Shape::Photo, Ok(picture())));
        assert!(!chat.profile.cropping());
    }

    #[test]
    fn your_photo_changed_in_another_device() {
        let mut chat = chat();
        let me = User { avatar: Some(AvatarId(Uuid::nil())), ..user(9, "Ana") };
        let _ = chat.apply(ServerEvent::UserUpdate(user(2, "Bia")));
        assert_eq!(chat.me.avatar, None);
        let _ = chat.apply(ServerEvent::UserUpdate(me.clone()));
        assert_eq!(chat.me, me);
    }
}
