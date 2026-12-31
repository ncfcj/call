//! O perfil: a aba das Configurações, o recorte da foto e o cartão que abre ao clicar em alguém.

use std::path::PathBuf;

use call_core::crop::{Crop, Square, ZOOM_MAX};
use iced::{
    mouse::{Interaction, ScrollDelta},
    widget::{column, image},
};
use proto::{
    AvatarId, Profile,
    profile::{ABOUT_MAX, ABOUT_MAX_LINES, clean_about},
};

use super::*;
use crate::photos::{self, Faces, Picture};

/// O lado do quadro do recorte na tela.
const FRAME: f32 = 280.0;
const CARD_WIDTH: f32 = 288.0;

#[derive(Debug, Clone)]
pub enum ProfileMsg {
    /// O seu perfil, para a aba.
    Mine(Res<Profile>),
    Pick,
    Picked(Option<PathBuf>),
    Opened(Result<Arc<Picture>, String>),
    Zoom(f32),
    /// Segurou (`true`) ou soltou a foto no quadro.
    Hold(bool),
    /// O mouse andou, no diálogo do recorte.
    Moved(Point),
    CancelCrop,
    UseCrop,
    RemovePhoto,
    PhotoSaved(Res<User>),
    Edit(text_editor::Action),
    SaveAbout,
    AboutSaved(Res<Profile>),
    /// Abre o cartão de alguém onde está o mouse.
    Card(UserId),
    CardLoaded(UserId, Res<Profile>),
    /// Alguma tela desenhou alguém com uma foto que ainda não desceu.
    PhotosWanted,
    PhotoFetched(AvatarId, Option<Faces>),
}

/// A foto escolhida, no diálogo do recorte.
struct Cropping {
    picture: Arc<Picture>,
    crop: Crop,
    held: bool,
    mouse: Point,
    error: Option<String>,
}

#[derive(Default)]
pub(super) struct ProfilePage {
    /// O "sobre" guardado no servidor; `None`: ainda não chegou.
    about: Option<Result<String, String>>,
    draft: text_editor::Content,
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

    fn load(&mut self, profile: &Profile) {
        self.draft = text_editor::Content::with_text(&profile.about);
        self.about = Some(Ok(profile.about.clone()));
    }

    /// O texto a salvar, se ele mudou e cabe.
    fn changed(&self) -> Option<String> {
        let saved = self.about.as_ref()?.as_ref().ok()?;
        clean_about(&self.draft.text()).ok().filter(|about| about != saved)
    }
}

/// O cartão de perfil aberto em alguém.
pub(super) struct Card {
    user: User,
    at: Point,
    /// `None`: ainda não chegou.
    about: Option<Result<String, &'static str>>,
}

impl Chat {
    pub(super) fn on_profile(&mut self, msg: ProfileMsg) -> Task<Msg> {
        let page = &mut self.profile;
        match msg {
            ProfileMsg::Mine(Ok(profile)) => page.load(&profile),
            ProfileMsg::Mine(Err(err)) => {
                page.about = Some(Err(err.to_string()));
                self.expired |= err.is_unauthorized();
            }
            ProfileMsg::Pick => {
                page.said = None;
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Escolha a sua foto")
                            .add_filter("Imagem", &flash::EXTENSIONS)
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    |path| Msg::Profile(ProfileMsg::Picked(path)),
                );
            }
            ProfileMsg::Picked(None) => {}
            ProfileMsg::Picked(Some(path)) => {
                page.busy = true;
                let back = theme::person(self.me.id);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || photos::open(&path, back).map(Arc::new))
                            .await
                            .unwrap_or_else(|err| Err(err.to_string()))
                    },
                    |res| Msg::Profile(ProfileMsg::Opened(res)),
                );
            }
            ProfileMsg::Opened(res) => {
                page.busy = false;
                // A aba fechou enquanto a imagem abria.
                if self.audio_dialog.is_none() || self.section != Section::Profile {
                    return Task::none();
                }
                match res {
                    Ok(picture) => {
                        let (width, height) = picture.size();
                        page.cropping = Some(Cropping {
                            picture,
                            crop: Crop::new(width, height),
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
                        cropping.crop.drag(moved.x, moved.y, FRAME);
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
                let (picture, square) = (cropping.picture.clone(), cropping.crop.square());
                return self.call(
                    move |api| async move {
                        // Sem os pixels (nunca acontece), o servidor recusa e o erro aparece.
                        let pixels = tokio::task::spawn_blocking(move || picture.cut(square));
                        api.set_avatar(pixels.await.unwrap_or_default()).await
                    },
                    |res| Msg::Profile(ProfileMsg::PhotoSaved(res)),
                );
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
                self.me = me;
            }
            ProfileMsg::PhotoSaved(Err(err)) => {
                page.busy = false;
                self.expired |= err.is_unauthorized();
                match &mut page.cropping {
                    Some(cropping) => cropping.error = Some(err.to_string()),
                    None => page.said = Some(Err(err.to_string())),
                }
            }
            ProfileMsg::Edit(action) => {
                if action.is_edit() {
                    page.said = None;
                }
                page.draft.perform(action);
            }
            ProfileMsg::SaveAbout => {
                let Some(about) = page.changed().filter(|_| !page.busy) else {
                    return Task::none();
                };
                page.busy = true;
                return self.call(
                    |api| async move { api.update_profile(about).await },
                    |res| Msg::Profile(ProfileMsg::AboutSaved(res)),
                );
            }
            ProfileMsg::AboutSaved(res) => {
                page.busy = false;
                match res {
                    // O que foi digitado enquanto salvava continua na caixa.
                    Ok(profile) => {
                        page.about = Some(Ok(profile.about));
                        page.said = Some(Ok("Texto salvo."));
                    }
                    Err(err) => {
                        page.said = Some(Err(err.to_string()));
                        self.expired |= err.is_unauthorized();
                    }
                }
            }
            ProfileMsg::Card(id) => {
                let Some(user) = self.find_user(id).cloned() else { return Task::none() };
                let at = self.cursor;
                let _ = self.handle(Msg::CloseMenu);
                self.card = Some(Card { user, at, about: None });
                return self.load_profile(id, move |res| ProfileMsg::CardLoaded(id, res));
            }
            ProfileMsg::CardLoaded(id, res) => {
                self.expired |= res.as_ref().is_err_and(|err| err.is_unauthorized());
                if let Some(card) = self.card.as_mut().filter(|card| card.user.id == id) {
                    card.about = Some(match res {
                        Ok(profile) => {
                            card.user = profile.user;
                            Ok(profile.about)
                        }
                        Err(_) => Err("Não consegui carregar o perfil."),
                    });
                }
            }
            ProfileMsg::PhotosWanted => return self.fetch_photos(),
            ProfileMsg::PhotoFetched(id, faces) => {
                photos::loaded(id, faces);
                return self.fetch_photos();
            }
        }
        Task::none()
    }

    /// Busca o "sobre" para a aba Perfil.
    pub(super) fn load_my_profile(&self) -> Task<Msg> {
        self.load_profile(self.me.id, ProfileMsg::Mine)
    }

    fn load_profile(
        &self,
        id: UserId,
        done: impl Fn(Res<Profile>) -> ProfileMsg + Send + 'static,
    ) -> Task<Msg> {
        self.call(
            move |api| async move { api.profile(id).await },
            move |res| Msg::Profile(done(res)),
        )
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

    /// Alguém que já apareceu em alguma lista ou conversa.
    fn find_user(&self, id: UserId) -> Option<&User> {
        std::iter::once(&self.me)
            .chain(self.members.values().flatten().map(|m| &m.user))
            .chain(self.friends.iter().map(|r| &r.user))
            .chain(self.dms.iter().map(|d| &d.user))
            .chain(self.logs.values().flat_map(|l| l.messages()).filter_map(|m| m.author.as_ref()))
            .find(|user| user.id == id)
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
                row![small_button(pick, press(ProfileMsg::Pick))].push(remove).spacing(8),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .spacing(16)
        .align_y(iced::Alignment::Center);

        let about: Element<'_, Msg> = match &page.about {
            None => text("Carregando…").color(muted).into(),
            Some(Err(why)) => {
                let again = Msg::Settings(Some(Section::Profile));
                let again = small_button("Tentar de novo", Some(again));
                setting("Não consegui carregar o texto", why.clone(), again)
            }
            Some(Ok(_)) => page.about_editor(),
        };
        let body = column![
            container(photo).padding([12, 0]),
            settings_title("Sobre você"),
            about,
            text(
                "A foto e este texto aparecem para os seus amigos, para quem está num \
                  grupo ou já conversou com você e para quem recebe um pedido de amizade seu."
            )
            .size(12)
            .color(muted),
        ]
        // No fim: entrando no meio, ele empurraria a caixa de texto, que perderia o foco.
        .push(said(page.said.as_ref()))
        .spacing(8);
        scroll(body).spacing(8).height(Length::Fill).into()
    }

    /// O recorte da foto, por cima das Configurações. A camada inteira segue o mouse, para o
    /// arrasto continuar fora do quadro.
    pub(super) fn crop_layer(&self) -> Option<Element<'_, Msg>> {
        let cropping = self.profile.cropping.as_ref()?;
        let layer = mouse_area(modal(cropping.view(self.profile.busy)))
            .on_move(|to| Msg::Profile(ProfileMsg::Moved(to)))
            .on_release(Msg::Profile(ProfileMsg::Hold(false)));
        Some(layer.into())
    }

    /// O cartão de quem foi clicado, no lugar do mouse.
    pub(super) fn card_view(&self) -> Option<Element<'_, Msg>> {
        let card = self.card.as_ref()?;
        // Na letra mais larga cabem 21 por linha.
        let lines = match &card.about {
            Some(Ok(about)) => about.lines().map(|line| 1 + line.chars().count() / 21).sum(),
            _ => 1,
        };
        #[allow(clippy::cast_precision_loss)] // até 250 caracteres
        let height = 206.0 + 20.0 * lines as f32;
        Some(float_at(card.at, iced::Size::new(CARD_WIDTH, height), 16, move || self.card(card)))
    }

    fn card<'a>(&'a self, card: &'a Card) -> Element<'a, Msg> {
        let muted = theme::c().muted;
        let user = &card.user;
        let member = self
            .selected_guild
            .filter(|_| !self.friends_open)
            .and_then(|guild| self.member(guild, user.id));
        let name = user.display_name.as_str();
        let who = column![
            text(name).size(18).font(theme::TITLE).wrapping(text::Wrapping::WordOrGlyph),
            text!("@{}", user.username).size(13).color(muted),
        ]
        .push(member.and_then(role_name).map(pill))
        .spacing(4)
        .width(Length::Fill);
        let about = match &card.about {
            None => Some(text("Carregando…").size(13).color(muted)),
            Some(Err(why)) => Some(text(*why).size(13).color(muted)),
            Some(Ok(about)) if about.is_empty() => None,
            Some(Ok(about)) => Some(text(about).line_height(iced::Pixels(20.0))),
        };
        // Uma palavra enorme quebra no meio em vez de sair do cartão.
        let about = about.map(|about| about.wrapping(text::Wrapping::WordOrGlyph));
        column![
            row![avatar(user.id, name, 72.0, false), who]
                .spacing(12)
                .align_y(iced::Alignment::Center)
        ]
        .push(about)
        .push(self.card_actions(user))
        .spacing(12)
        .into()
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

impl ProfilePage {
    fn about_editor(&self) -> Element<'_, Msg> {
        let c = theme::c();
        let typed = self.draft.text();
        let count = typed.trim().chars().count();
        let hint = match clean_about(&typed) {
            Err(_) if count <= ABOUT_MAX => text!("Até {ABOUT_MAX_LINES} linhas").color(c.danger),
            Err(_) => text!("{count}/{ABOUT_MAX}").color(c.danger),
            Ok(_) => text!("{count}/{ABOUT_MAX}").color(c.muted),
        };
        let save = self.changed().filter(|_| !self.busy);
        column![
            text_editor(&self.draft)
                .placeholder("Conte algo sobre você")
                .on_action(|action| Msg::Profile(ProfileMsg::Edit(action)))
                .padding([8, 12])
                .height(128)
                .line_height(iced::Pixels(20.0))
                .wrapping(text::Wrapping::WordOrGlyph)
                .style(editor_style),
            row![
                hint.size(12).width(Length::Fill),
                button(text("Salvar").font(bold()))
                    .padding([8, 14])
                    .on_press_maybe(save.map(|_| Msg::Profile(ProfileMsg::SaveAbout)))
                    .style(theme::primary_button),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(8)
        .into()
    }
}

impl Cropping {
    fn view(&self, busy: bool) -> Element<'_, Msg> {
        let Square { x, y, side } = self.crop.square();
        let region = iced::Rectangle { x, y, width: side, height: side };
        let photo = image(self.picture.handle.clone())
            .crop(region)
            .content_fit(iced::ContentFit::Fill)
            .width(FRAME)
            .height(FRAME)
            .border_radius(theme::RADIUS_BIG);
        let zoom = self.crop.zoom();
        let frame = mouse_area(photo)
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
            button(text(if busy { "Enviando…" } else { "Usar esta foto" }).font(bold()))
                .padding([8, 14])
                .on_press_maybe(press(ProfileMsg::UseCrop))
                .style(theme::primary_button),
        ]
        .spacing(8);
        let content = column![
            text("Ajustar a foto").size(20).font(theme::TITLE),
            text("Arraste para posicionar e use a roda do mouse para aproximar.")
                .size(13)
                .color(c.muted),
            frame,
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
        .width(FRAME);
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

/// O que abre o cartão de `user` com um clique.
pub(super) fn opens_card<'a>(
    user: UserId,
    content: impl Into<Element<'a, Msg>>,
) -> iced::widget::MouseArea<'a, Msg> {
    mouse_area(content)
        .on_press(Msg::Profile(ProfileMsg::Card(user)))
        .interaction(Interaction::Pointer)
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
        Msg::Profile(ProfileMsg::Mine(Ok(p)) | ProfileMsg::CardLoaded(_, Ok(p))) => {
            photos::learn([&p.user]);
        }
        Msg::Gateway(gateway::Event::Server(event)) => match event {
            ServerEvent::UserUpdate(user) | ServerEvent::CallRing { caller: user, .. } => {
                photos::learn([user]);
            }
            ServerEvent::MessageCreate(message) => photos::learn(&message.author),
            ServerEvent::GuildMemberAdd { member, .. } => photos::learn([&member.user]),
            ServerEvent::FriendUpdate(rel) => photos::learn([&rel.user]),
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn user(id: u128, name: &str) -> User {
        let (username, display_name) = (name.to_lowercase(), name.to_owned());
        User { id: UserId(Uuid::from_u128(id)), username, display_name, avatar: None }
    }

    fn profile(user: User, about: &str) -> Profile {
        Profile { user, about: about.into() }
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

    fn api_error() -> Arc<ApiError> {
        Arc::new(ApiError::Status(500))
    }

    fn picture() -> Arc<Picture> {
        Arc::new(Picture::new(::image::RgbaImage::new(400, 200).into(), iced::Color::BLACK))
    }

    #[test]
    fn about_is_saved_only_when_it_changed_and_fits() {
        let mut chat = chat();
        assert_eq!(chat.profile.changed(), None);
        type_text(&mut chat, "  ");
        assert_eq!(chat.profile.changed(), None, "só um espaço no fim");
        type_text(&mut chat, "tudo bem?");
        assert_eq!(chat.profile.changed().as_deref(), Some("oi  tudo bem?"));
        let _ = chat.on_profile(ProfileMsg::SaveAbout);
        assert!(chat.profile.busy);
        let _ = chat.on_profile(ProfileMsg::AboutSaved(Err(api_error())));
        assert!(!chat.profile.busy && chat.profile.changed().is_some(), "dá para tentar de novo");
        let saved = profile(user(9, "Ana"), "oi  tudo bem?");
        let _ = chat.on_profile(ProfileMsg::AboutSaved(Ok(saved)));
        assert_eq!(chat.profile.changed(), None);

        type_text(&mut chat, &"a".repeat(ABOUT_MAX));
        assert_eq!(chat.profile.changed(), None, "comprido demais");
        drop(chat.profile_settings());
    }

    #[test]
    fn the_photo_goes_through_the_crop() {
        let mut chat = chat();
        let _ = chat.on_profile(ProfileMsg::Opened(Ok(picture())));
        let square = |chat: &Chat| chat.profile.cropping.as_ref().unwrap().crop.square();
        assert_eq!(square(&chat).x, 100);
        // O mouse só arrasta com o botão apertado em cima da foto.
        let _ = chat.on_profile(ProfileMsg::Moved(Point::new(50.0, 50.0)));
        assert_eq!(square(&chat).x, 100);
        let _ = chat.on_profile(ProfileMsg::Hold(true));
        let _ = chat.on_profile(ProfileMsg::Moved(Point::new(50.0 + FRAME / 4.0, 50.0)));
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
        let _ = chat.on_profile(ProfileMsg::Opened(Ok(picture())));
        let _ = chat.escape();
        assert!(!chat.profile.cropping() && chat.audio_dialog.is_some());
        let _ = chat.escape();
        assert!(chat.audio_dialog.is_none());
        // Uma imagem que termina de abrir depois não volta para a tela.
        let _ = chat.on_profile(ProfileMsg::Opened(Ok(picture())));
        assert!(!chat.profile.cropping());
    }

    #[test]
    fn the_card_shows_who_was_clicked_and_ignores_late_answers() {
        let mut chat = chat();
        let (bia, caio) = (user(2, "Bia"), user(3, "Caio"));
        for user in [&bia, &caio] {
            let user = user.clone();
            let relation = Relation::Friend;
            friends::upsert(&mut chat.friends, Relationship { user, relation, online: true });
        }
        let _ = chat.on_profile(ProfileMsg::Card(UserId(Uuid::from_u128(77))));
        assert!(chat.card.is_none(), "ninguém que o app conheça");

        let _ = chat.on_profile(ProfileMsg::Card(bia.id));
        let _ = chat.on_profile(ProfileMsg::Card(caio.id));
        let _ = chat.on_profile(ProfileMsg::CardLoaded(bia.id, Ok(profile(bia, "bia"))));
        assert!(chat.card.as_ref().is_some_and(|c| c.user.id == caio.id && c.about.is_none()));
        let _ = chat.on_profile(ProfileMsg::CardLoaded(caio.id, Ok(profile(caio, "sou o caio"))));
        assert!(
            matches!(&chat.card.as_ref().unwrap().about, Some(Ok(about)) if about == "sou o caio")
        );
        assert!(chat.card_view().is_some());
        let _ = chat.handle(Msg::CloseMenu);
        assert!(chat.card.is_none());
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
