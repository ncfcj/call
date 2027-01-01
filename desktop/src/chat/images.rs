//! As imagens das mensagens: anexar (pelo botão, colando ou arrastando), enviar, ver na conversa,
//! abrir inteira e salvar.

use std::path::PathBuf;

use call_core::picture::shown_size;
use iced::widget::{column, image, image::Handle, sensor};
use proto::{ImageId, MessageImage, image::MAX_IMAGES};

use super::{messages::Fit, *};
use crate::pictures::{self, Pasted, Prepared};

/// A caixa de mensagem, para o teclado voltar a ela depois de anexar.
pub(super) const FIELD: &str = "mensagem";
/// Quantas miniaturas ficam na memória, a até 1,6 MB cada: muito mais do que cabe à vista.
const KEPT: usize = 48;
/// O lado de uma imagem anexada, na caixa de mensagem.
const TRAY: f32 = 72.0;
/// O menor lado clicável de uma imagem na conversa.
const MIN_SIDE: f32 = 32.0;

/// O que vai numa mensagem, guardado até o servidor aceitar.
#[derive(Debug, Clone)]
pub struct Outgoing {
    pub(super) text: String,
    channel: ChannelId,
    pictures: Vec<Arc<Prepared>>,
}

#[derive(Debug, Clone)]
pub enum ImageMsg {
    Pick,
    Picked(Vec<PathBuf>),
    /// Ctrl+V: cola a imagem copiada. O texto, a caixa cola sozinha.
    Paste,
    Pasted(Option<Pasted>),
    Dragging(bool),
    Dropped(PathBuf),
    /// As escolhidas abriram. O número diz para qual conversa elas eram.
    Ready(u64, Vec<Result<Arc<Prepared>, String>>),
    Remove(usize),
    /// A miniatura entrou (`true`) ou saiu da vista.
    Seen(ImageId, bool),
    Thumb(ImageId, Option<Handle>),
    /// Abre a imagem inteira; a data é a da mensagem, para o nome do arquivo salvo.
    Open(MessageImage, chrono::DateTime<chrono::Utc>),
    Full(ImageId, Option<Arc<Full>>),
    Close,
    Save,
    Saved(Option<Result<(), String>>),
}

/// A imagem inteira: os pixels para mostrar e o arquivo para salvar.
#[derive(Debug)]
pub struct Full {
    handle: Handle,
    jpeg: Vec<u8>,
}

enum Load<T> {
    Waiting,
    Failed,
    Ready(T),
}

struct Viewer {
    image: MessageImage,
    sent_at: chrono::DateTime<chrono::Utc>,
    full: Load<Arc<Full>>,
}

#[derive(Default)]
pub(super) struct Images {
    /// As que vão na próxima mensagem.
    attached: Vec<Arc<Prepared>>,
    /// Quantas ainda estão abrindo.
    opening: usize,
    /// Muda quando a caixa é esvaziada: o que abrir depois já não é para ela.
    tray_id: u64,
    /// Quantas estão subindo.
    sending: usize,
    dragging: bool,
    /// As miniaturas, da vista há mais tempo à mais recente.
    thumbs: Vec<(ImageId, Load<Handle>)>,
    viewer: Option<Viewer>,
}

/// Sobe as imagens, uma de cada vez, e depois a mensagem.
pub(super) async fn send(api: ApiClient, out: Outgoing) -> Result<Message, ApiError> {
    let mut ids = Vec::with_capacity(out.pictures.len());
    for picture in &out.pictures {
        ids.push(api.upload_image(out.channel, picture.jpeg.clone()).await?.id);
    }
    api.send_with_images(out.channel, &out.text, ids).await
}

/// Roda um trabalho pesado fora da interface; `None` se ele quebrar.
async fn heavy<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work)
        .await
        .inspect_err(|err| log::error!("imagem: o trabalho parou ({err})"))
        .ok()
}

impl Chat {
    pub(super) fn on_image(&mut self, msg: ImageMsg) -> Task<Msg> {
        match msg {
            ImageMsg::Pick => {
                let pick = async {
                    let files = rfd::AsyncFileDialog::new()
                        .set_title("Enviar imagens")
                        .add_filter("Imagem", &flash::EXTENSIONS)
                        .pick_files()
                        .await;
                    files.unwrap_or_default().iter().map(|f| f.path().to_owned()).collect()
                };
                return Task::perform(pick, |files| Msg::Image(ImageMsg::Picked(files)));
            }
            ImageMsg::Picked(files) => return self.attach_files(files),
            ImageMsg::Paste => {
                // Editando uma mensagem, o Ctrl+V é do texto dela.
                if self.dialog_open() || self.editing.is_some() || !self.can_write_here() {
                    return Task::none();
                }
                return Task::perform(heavy(pictures::from_clipboard), |found| {
                    Msg::Image(ImageMsg::Pasted(found.flatten()))
                });
            }
            ImageMsg::Pasted(found) => {
                match found {
                    // Trocou de conversa ou abriu algo enquanto a imagem era lida.
                    _ if self.dialog_open() || !self.can_write_here() => {}
                    Some(Pasted::Files(files)) => return self.attach_files(files),
                    Some(Pasted::Picture(picture)) if self.room_for(1) == 1 => {
                        self.images.opening += 1;
                        let ready = ImageMsg::Ready(self.images.tray_id, vec![picture]);
                        return self.on_image(ready);
                    }
                    Some(Pasted::Picture(_)) | None => {}
                }
            }
            ImageMsg::Dragging(over) => {
                self.images.dragging = over && !self.dialog_open() && self.can_write_here();
            }
            ImageMsg::Dropped(file) => {
                self.images.dragging = false;
                if !self.dialog_open() && self.can_write_here() {
                    return self.attach_files(vec![file]);
                }
            }
            ImageMsg::Ready(tray, pictures) => {
                if tray != self.images.tray_id {
                    return Task::none();
                }
                self.images.opening = self.images.opening.saturating_sub(pictures.len());
                for picture in pictures {
                    match picture {
                        Ok(picture) => self.images.attached.push(picture),
                        Err(why) => self.notify(why),
                    }
                }
                return iced::widget::operation::focus(FIELD);
            }
            ImageMsg::Remove(index) => {
                if index < self.images.attached.len() {
                    self.images.attached.remove(index);
                }
            }
            ImageMsg::Seen(id, visible) => {
                if self.images.touch(id, visible) {
                    return self.fetch_thumb(id);
                }
            }
            ImageMsg::Thumb(id, thumb) => self.images.thumb_came(id, thumb),
            ImageMsg::Open(image, sent_at) => {
                self.images.viewer = Some(Viewer { image, sent_at, full: Load::Waiting });
                return self.fetch_full(image);
            }
            ImageMsg::Full(id, full) => {
                if let Some(viewer) = self.images.viewer.as_mut().filter(|v| v.image.id == id) {
                    viewer.full = full.map_or(Load::Failed, Load::Ready);
                }
            }
            ImageMsg::Close => self.images.viewer = None,
            ImageMsg::Save => {
                let Some(Viewer { sent_at, full: Load::Ready(full), .. }) = &self.images.viewer
                else {
                    return Task::none();
                };
                let name = sent_at.with_timezone(&chrono::Local).format("imagem-%Y-%m-%d-%H%M.jpg");
                let (name, full) = (name.to_string(), full.clone());
                let save = async move {
                    let file = rfd::AsyncFileDialog::new()
                        .set_title("Salvar imagem")
                        .set_file_name(name)
                        .add_filter("Imagem JPEG", &["jpg"])
                        .save_file()
                        .await?;
                    Some(file.write(&full.jpeg).await.map_err(|err| err.to_string()))
                };
                return Task::perform(save, |saved| Msg::Image(ImageMsg::Saved(saved)));
            }
            ImageMsg::Saved(None) => {}
            ImageMsg::Saved(Some(Ok(()))) => {
                self.toast = Some(("Imagem salva".to_owned(), Instant::now() + TOAST_TTL));
            }
            ImageMsg::Saved(Some(Err(err))) => {
                self.notify(format!("Não consegui salvar a imagem: {err}."));
            }
        }
        Task::none()
    }

    /// Quantas de `wanted` ainda cabem na mensagem; avisa se alguma fica de fora.
    fn room_for(&mut self, wanted: usize) -> usize {
        let used = self.images.attached.len() + self.images.opening;
        let room = MAX_IMAGES.saturating_sub(used);
        if wanted > room {
            self.notify(format!("Cada mensagem leva até {MAX_IMAGES} imagens."));
        }
        wanted.min(room)
    }

    /// Abre os arquivos, um de cada vez, e os põe na caixa.
    fn attach_files(&mut self, mut files: Vec<PathBuf>) -> Task<Msg> {
        files.truncate(self.room_for(files.len()));
        if files.is_empty() {
            return Task::none();
        }
        let (tray, count) = (self.images.tray_id, files.len());
        self.images.opening += count;
        let open = heavy(move || {
            files.iter().map(|file| pictures::from_file(file).map(Arc::new)).collect()
        });
        Task::perform(open, move |ready| {
            let broken = || vec![Err("Não consegui abrir essa imagem.".to_owned()); count];
            Msg::Image(ImageMsg::Ready(tray, ready.unwrap_or_else(broken)))
        })
    }

    fn fetch_thumb(&self, id: ImageId) -> Task<Msg> {
        let api = self.api.clone();
        let fetch = async move {
            let jpeg = api.image_thumb(id).await.map_err(|err| err.to_string())?;
            heavy(move || pictures::open_thumb(&jpeg)).await.unwrap_or_else(|| Err("parou".into()))
        };
        Task::perform(fetch, move |res| {
            let thumb = res.inspect_err(|err| log::warn!("imagem: sem miniatura ({err})")).ok();
            Msg::Image(ImageMsg::Thumb(id, thumb))
        })
    }

    fn fetch_full(&self, image: MessageImage) -> Task<Msg> {
        let api = self.api.clone();
        let fetch = async move {
            let jpeg = api.image(image.id).await.map_err(|err| err.to_string())?;
            let open = move || {
                pictures::open_full(&jpeg, image).map(|handle| Arc::new(Full { handle, jpeg }))
            };
            heavy(open).await.unwrap_or_else(|| Err("parou".into()))
        };
        Task::perform(fetch, move |res| {
            let full = res.inspect_err(|err| log::warn!("imagem: não abriu ({err})")).ok();
            Msg::Image(ImageMsg::Full(image.id, full))
        })
    }
}

impl Images {
    pub(super) fn attached(&self) -> usize {
        self.attached.len()
    }

    pub(super) fn preparing(&self) -> bool {
        self.opening > 0
    }

    pub(super) fn viewing(&self) -> bool {
        self.viewer.is_some()
    }

    /// Fecha a imagem aberta, se ela era de uma mensagem que não existe mais.
    pub(super) fn close_if_of(&mut self, gone: &Message) {
        self.viewer.take_if(|viewer| gone.images.contains(&viewer.image));
    }

    /// Tira da caixa o que vai com `text`.
    pub(super) fn take(&mut self, channel: ChannelId, text: String) -> Outgoing {
        let pictures = std::mem::take(&mut self.attached);
        self.sending += pictures.len();
        Outgoing { text, channel, pictures }
    }

    pub(super) fn sent(&mut self, out: &Outgoing) {
        self.sending = self.sending.saturating_sub(out.pictures.len());
    }

    /// O envio falhou: as imagens voltam para a caixa, se ela ainda é da mesma conversa.
    pub(super) fn failed(&mut self, out: &Outgoing, open: Option<ChannelId>) {
        self.sent(out);
        if open == Some(out.channel) && self.attached.is_empty() && self.opening == 0 {
            self.attached.clone_from(&out.pictures);
        }
    }

    /// Esvazia a caixa: ela passou a ser de outra pessoa.
    pub(super) fn detach(&mut self) {
        self.attached.clear();
        self.opening = 0;
        self.tray_id += 1;
    }

    /// A miniatura apareceu ou sumiu: passa a ser a mais recente. Diz se é preciso baixá-la.
    fn touch(&mut self, id: ImageId, visible: bool) -> bool {
        let known = self.thumbs.iter().position(|(have, _)| *have == id);
        let entry = known.map(|at| self.thumbs.remove(at));
        let fetch = visible && !matches!(entry, Some((_, Load::Waiting | Load::Ready(_))));
        if fetch {
            self.thumbs.push((id, Load::Waiting));
        } else {
            self.thumbs.extend(entry);
        }
        let extra = self.thumbs.len().saturating_sub(KEPT);
        self.thumbs.drain(..extra);
        fetch
    }

    fn thumb_came(&mut self, id: ImageId, thumb: Option<Handle>) {
        if let Some((_, load)) = self.thumbs.iter_mut().find(|(have, _)| *have == id) {
            *load = thumb.map_or(Load::Failed, Load::Ready);
        }
    }

    fn thumb(&self, id: ImageId) -> &Load<Handle> {
        self.thumbs.iter().find(|(have, _)| *have == id).map_or(&Load::Waiting, |(_, load)| load)
    }

    /// As imagens de uma mensagem, na conversa.
    pub(super) fn of<'a>(&'a self, message: &'a Message, fit: Fit) -> Option<Element<'a, Msg>> {
        let count = message.images.len();
        if count == 0 {
            return None;
        }
        let room = match (fit, count) {
            (Fit::Page, 1) => (420.0, 320.0),
            (Fit::Page, _) => (240.0, 180.0),
            (Fit::Side, _) => (208.0, 208.0),
        };
        let images = message.images.iter().map(|i| self.piece(*i, message.created_at, room));
        Some(container(row(images).spacing(8).wrap()).padding([4, 0]).into())
    }

    /// Uma imagem da conversa. O lugar dela tem o tamanho certo antes de a miniatura chegar: nada
    /// pula enquanto a pessoa lê.
    fn piece(
        &self,
        picture: MessageImage,
        sent_at: chrono::DateTime<chrono::Utc>,
        room: (f32, f32),
    ) -> Element<'_, Msg> {
        let id = picture.id;
        let (width, height) = shown_size(picture.width, picture.height, room);
        let muted = theme::c().muted;
        let inside: Element<'_, Msg> = match self.thumb(id) {
            Load::Ready(thumb) => {
                image(thumb).width(width).height(height).border_radius(theme::RADIUS).into()
            }
            Load::Waiting => icon(IMAGE, 20.0, muted).into(),
            Load::Failed if width >= 160.0 => column![
                icon(IMAGE, 20.0, muted),
                text("Imagem indisponível").size(12).color(muted),
            ]
            .spacing(4)
            .align_x(iced::Center)
            .into(),
            Load::Failed => {
                tip(icon(IMAGE, 20.0, muted), "Imagem indisponível", tooltip::Position::Bottom)
            }
        };
        let place = container(inside)
            .center_x(width.max(MIN_SIDE))
            .center_y(height.max(MIN_SIDE))
            .clip(true)
            .style(|_| container::Style {
                border: Border::default().rounded(theme::RADIUS),
                ..panel(theme::c().raised)
            });
        let place = mouse_area(place)
            .interaction(iced::mouse::Interaction::Pointer)
            .on_press(Msg::Image(ImageMsg::Open(picture, sent_at)));
        // Um pouco antes de aparecer ela já desce; uma rolada rápida não baixa o caminho todo.
        sensor(place)
            .key(id)
            .on_show(move |_| Msg::Image(ImageMsg::Seen(id, true)))
            .on_hide(Msg::Image(ImageMsg::Seen(id, false)))
            .anticipate(200)
            .delay(Duration::from_millis(80))
            .into()
    }

    /// As imagens anexadas, em cima da caixa de texto.
    pub(super) fn tray(&self) -> Option<Element<'_, Msg>> {
        let c = theme::c();
        if self.dragging {
            let hint = row![icon(IMAGE, 18.0, c.accent_text), text("Solte para anexar à mensagem")]
                .spacing(8)
                .align_y(iced::Center);
            let hint = container(hint).center_x(Length::Fill).center_y(TRAY).style(|_| {
                let color = theme::c().accent_text;
                container::Style {
                    border: Border { color, width: 1.5, radius: theme::RADIUS.into() },
                    ..panel(theme::c().raised)
                }
            });
            return Some(hint.into());
        }
        let busy = match (self.opening, self.sending) {
            (0, 0) => None,
            (0, 1) => Some("Enviando a imagem…".to_owned()),
            (0, count) => Some(format!("Enviando {count} imagens…")),
            (1, _) => Some("Abrindo a imagem…".to_owned()),
            (count, _) => Some(format!("Abrindo {count} imagens…")),
        };
        if self.attached.is_empty() {
            return busy.map(|busy| text(busy).size(12).color(c.muted).into());
        }
        let pieces = self.attached.iter().enumerate().map(|(index, picture)| {
            let shown = image(&picture.preview)
                .width(TRAY)
                .height(TRAY)
                .content_fit(iced::ContentFit::Cover)
                .border_radius(theme::RADIUS);
            let remove = button(center(icon(X, 14.0, c.text)))
                .width(24)
                .height(24)
                .padding(0)
                .on_press(Msg::Image(ImageMsg::Remove(index)))
                .style(theme::secondary_button);
            let remove = tip(remove, "Tirar da mensagem", tooltip::Position::Top);
            let corner = container(remove).align_right(TRAY).align_top(TRAY).padding(4);
            Stack::with_children([shown.into(), corner.into()]).width(TRAY).height(TRAY).into()
        });
        let send = (self.opening == 0).then(|| small_button("Enviar", Some(Msg::Send)));
        let line = row(pieces)
            .spacing(8)
            .push(
                column![].push(busy.map(|b| text(b).size(12).color(c.muted))).push(send).spacing(4),
            )
            .align_y(iced::Alignment::End);
        Some(line.wrap().into())
    }

    /// A imagem inteira, por cima do app. A roda do mouse aproxima, e arrastar move.
    pub(super) fn viewer(&self) -> Option<Element<'_, Msg>> {
        let viewer = self.viewer.as_ref()?;
        let on_dark = iced::Color::WHITE;
        let shown: Element<'_, Msg> = match (&viewer.full, self.thumb(viewer.image.id)) {
            (Load::Ready(full), _) => image::viewer(full.handle.clone())
                .content_fit(iced::ContentFit::ScaleDown)
                .min_scale(1.0)
                .max_scale(8.0)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            (Load::Failed, _) => center(
                column![
                    text("Não consegui abrir essa imagem.").color(on_dark),
                    small_button(
                        "Tentar de novo",
                        Some(Msg::Image(ImageMsg::Open(viewer.image, viewer.sent_at)))
                    ),
                ]
                .spacing(12)
                .align_x(iced::Center),
            )
            .into(),
            (Load::Waiting, Load::Ready(thumb)) => {
                #[allow(clippy::cast_precision_loss, reason = "até MAX_SIDE")]
                let size = (viewer.image.width as f32, viewer.image.height as f32);
                // Do tamanho da inteira, para a troca não pular.
                let thumb = image(thumb).content_fit(iced::ContentFit::Contain);
                let thumb = thumb.width(Length::Fill).height(Length::Fill);
                center(container(thumb).max_width(size.0).max_height(size.1)).into()
            }
            (Load::Waiting, _) => center(text("Abrindo…").color(on_dark)).into(),
        };
        let ready = matches!(viewer.full, Load::Ready(_));
        let save = ready.then_some(Msg::Image(ImageMsg::Save));
        let close = Some(Msg::Image(ImageMsg::Close));
        let bar = row![
            space().width(Length::Fill),
            action(DOWNLOAD, "Salvar imagem", save, Tone::Neutral),
            icon_button(X, "Fechar (Esc)", close, Tone::Neutral),
        ]
        .spacing(8);
        let page = column![bar, shown].spacing(16).padding(16);
        // O clique nas beiradas fecha. Na área da imagem, ele arrasta a que está ampliada.
        let page = mouse_area(page).on_press(Msg::Image(ImageMsg::Close));
        Some(opaque(
            container(page)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| panel(iced::Color { a: 0.88, ..iced::Color::BLACK })),
        ))
    }
}

/// O botão de escolher imagens, ao lado da caixa de texto.
pub(super) fn pick_button<'a>() -> Element<'a, Msg> {
    icon_button(IMAGE, "Enviar imagens", Some(Msg::Image(ImageMsg::Pick)), Tone::Ghost)
}

#[cfg(test)]
pub(super) mod tests {
    use uuid::Uuid;

    use super::*;

    fn id(n: u128) -> ImageId {
        ImageId(Uuid::from_u128(n))
    }

    fn channel(n: u128) -> ChannelId {
        ChannelId(Uuid::from_u128(n))
    }

    fn pixel() -> Handle {
        Handle::from_rgba(1, 1, vec![0; 4])
    }

    fn prepared() -> Arc<Prepared> {
        Arc::new(Prepared { jpeg: vec![1], preview: pixel() })
    }

    /// Um amigo e a conversa aberta com ele.
    pub fn chat() -> Chat {
        let user = |n: u128| User {
            id: UserId(Uuid::from_u128(n)),
            username: "u".into(),
            display_name: "U".into(),
            avatar: None,
            status: proto::Status::default(),
        };
        let (mut chat, _) = Chat::new(ApiClient::new("http://localhost:1"), user(1));
        chat.friends =
            vec![Relationship { user: user(2), relation: Relation::Friend, online: true }];
        chat.friends_open = true;
        chat.dm_open = Some(UserId(Uuid::from_u128(2)));
        chat.selected_channel = Some(channel(1));
        chat
    }

    fn ready(chat: &mut Chat, tray: u64, pictures: Vec<Result<Arc<Prepared>, String>>) {
        let _ = chat.on_image(ImageMsg::Ready(tray, pictures));
    }

    #[test]
    fn a_thumb_is_asked_once_and_again_after_a_failure() {
        let mut images = Images::default();
        assert!(images.touch(id(1), true));
        assert!(!images.touch(id(1), true), "já está descendo");
        images.thumb_came(id(1), Some(pixel()));
        assert!(!images.touch(id(1), false) && !images.touch(id(1), true), "guardada");
        assert!(matches!(images.thumb(id(1)), Load::Ready(_)));
        assert!(images.touch(id(2), true));
        images.thumb_came(id(2), None);
        assert!(!images.touch(id(2), false), "ao sumir, não");
        assert!(images.touch(id(2), true), "ao voltar à vista, tenta de novo");
    }

    #[test]
    fn the_thumbs_not_seen_for_longest_leave_the_memory() {
        let mut images = Images::default();
        for n in 0..KEPT as u128 {
            images.touch(id(n), true);
            images.thumb_came(id(n), Some(pixel()));
        }
        // A primeira ainda está à vista quando mais uma chega.
        images.touch(id(0), true);
        images.touch(id(1000), true);
        assert_eq!(images.thumbs.len(), KEPT);
        assert!(matches!(images.thumb(id(0)), Load::Ready(_)));
        assert!(matches!(images.thumb(id(1)), Load::Waiting), "saiu");
        images.thumb_came(id(1), Some(pixel()));
        assert_eq!(images.thumbs.len(), KEPT, "a que chegou tarde não volta");
        assert!(images.touch(id(1), true), "de volta à vista, desce de novo");
    }

    #[test]
    fn at_most_four_in_a_message() {
        let mut chat = chat();
        assert_eq!(chat.room_for(3), 3);
        chat.images.opening = 2;
        chat.images.attached = vec![prepared()];
        assert!(chat.notice.is_none());
        assert_eq!(chat.room_for(3), 1);
        assert!(chat.notice.as_ref().unwrap().0.contains('4'));
    }

    #[test]
    fn what_opens_after_leaving_the_conversation_is_dropped() {
        let mut chat = chat();
        let tray = chat.images.tray_id;
        chat.images.opening = 2;
        ready(&mut chat, tray, vec![Ok(prepared()), Err("ruim".into())]);
        assert_eq!((chat.images.attached(), chat.images.preparing()), (1, false));
        assert_eq!(chat.notice.as_ref().unwrap().0, "ruim");

        chat.images.opening = 1;
        let _ = chat.handle(Msg::OpenDm(UserId(Uuid::from_u128(3))));
        assert_eq!((chat.images.attached(), chat.images.preparing()), (0, false));
        ready(&mut chat, tray, vec![Ok(prepared())]);
        assert_eq!(chat.images.attached(), 0);
    }

    #[test]
    fn a_failed_send_gives_the_images_back_only_to_the_same_conversation() {
        let mut chat = chat();
        chat.images.attached = vec![prepared()];
        // Só imagens já é uma mensagem.
        let _ = chat.send_message();
        assert_eq!((chat.images.attached(), chat.images.sending), (0, 1));

        let out = |text: &str| Outgoing {
            text: text.into(),
            channel: channel(1),
            pictures: vec![prepared()],
        };
        chat.images.failed(&out("oi"), Some(channel(2)));
        assert_eq!((chat.images.attached(), chat.images.sending), (0, 0));
        chat.images.sending = 1;
        chat.images.failed(&out("oi"), Some(channel(1)));
        assert_eq!((chat.images.attached(), chat.images.sending), (1, 0));
    }

    #[test]
    fn enter_waits_for_the_images_that_are_opening() {
        let mut chat = chat();
        chat.draft = "olha".into();
        chat.images.opening = 1;
        let _ = chat.send_message();
        assert_eq!(chat.draft, "olha");
        assert!(chat.notice.is_some());
    }

    #[test]
    fn nothing_is_attached_where_you_cannot_write() {
        let mut chat = chat();
        assert!(chat.can_write_here());
        let _ = chat.on_image(ImageMsg::Dragging(true));
        assert!(chat.images.dragging);
        chat.friends[0].relation = Relation::Outgoing;
        assert!(!chat.can_write_here(), "não são mais amigos");
        let _ = chat.on_image(ImageMsg::Dropped("foto.png".into()));
        assert!(!chat.images.dragging && !chat.images.preparing());
        chat.friends[0].relation = Relation::Friend;
        chat.jump = Some(String::new());
        let _ = chat.on_image(ImageMsg::Dropped("foto.png".into()));
        assert!(!chat.images.preparing(), "com um diálogo por cima");
    }

    #[test]
    fn escape_closes_the_image_first() {
        let mut chat = chat();
        chat.fullscreen = true;
        let image = MessageImage { id: id(1), width: 10, height: 10 };
        let _ = chat.on_image(ImageMsg::Open(image, chrono::Utc::now()));
        assert!(chat.images.viewing());
        // A de outra, que chegou tarde, não entra no lugar.
        let full = Arc::new(Full { handle: pixel(), jpeg: vec![1] });
        let _ = chat.on_image(ImageMsg::Full(id(2), Some(full)));
        assert!(matches!(chat.images.viewer.as_ref().unwrap().full, Load::Waiting));
        let _ = chat.escape();
        assert!(!chat.images.viewing() && chat.fullscreen);
    }
}
