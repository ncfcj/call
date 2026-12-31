//! O painel da música na sala: o que toca, a fila e a biblioteca do grupo. O estado do player vem do
//! servidor; quem toca o som aqui é o [`crate::music`].

use std::{collections::VecDeque, path::PathBuf};

use call_voice::Sound;
use iced::widget::column;
use proto::{
    MusicCommand, MusicPlayer, MusicTrack, QueueItem, RoomMusic, TrackId, Video,
    music::{MAX_MINUTES, MAX_QUEUE, MAX_TRACKS, VIDEO_MAX_MS, video_id},
};
use tokio::sync::watch;

use super::{board::List, *};
use crate::{
    music::{self, Now},
    voice::MUSIC_VOLUME_KEY,
    youtube::{self, Show, Viewer},
};

const PANEL_WIDTH: f32 = 440.0;
/// O vídeo no painel: o menor tamanho que o YouTube recomenda.
const VIDEO: iced::Size = iced::Size::new(480.0, 270.0);
/// O menor lado que o YouTube aceita.
const VIDEO_MIN: f32 = 200.0;
/// O cartão do que toca, com o vídeo.
const VIDEO_CARD_WIDTH: f32 = VIDEO.width + 24.0;
/// O que o painel ocupa fora da lista, para o rodapé caber na janela menor: o que está sempre lá, o
/// que toca, o andamento do envio e os envios que falharam.
const PANEL_REST: f32 = 290.0;
const NOW_PLAYING_HEIGHT: f32 = 178.0;
/// A menor altura da lista.
const LIST_MIN: f32 = 72.0;
const UPLOADS_HEIGHT: f32 = 38.0;
const FAILED_HEIGHT: f32 = 64.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Queue,
    Library,
}

#[derive(Debug, Clone)]
pub enum MusicMsg {
    /// Pede a biblioteca de novo, depois de um erro.
    Load(GuildId),
    Listed(GuildId, Res<Vec<MusicTrack>>),
    /// Abre o painel da chamada onde está o mouse.
    Open,
    Tab(Tab),
    Search(String),
    Command(MusicCommand),
    CommandSent(Res<()>),
    /// A barra de progresso está sendo arrastada, e foi solta.
    Dragged(u32),
    Dropped,
    Pick(GuildId),
    Picked(GuildId, Vec<PathBuf>),
    Uploaded(Result<(), UploadError>),
    StopUploads,
    HideUploads,
    Deleted(Res<()>),
    /// O campo do link do YouTube.
    Link(String),
    AddLink,
    /// O YouTube disse o título do vídeo, ou por que ele não serve.
    Titled(Result<Video, String>),
    /// O que aconteceu no player do YouTube.
    Video(youtube::Event),
    /// Esconde o vídeo, e o som dele, só para quem pediu; ou mostra de novo.
    HideVideo,
    ShowVideo,
}

/// Por que uma música não foi para a biblioteca.
#[derive(Debug, Clone)]
pub enum UploadError {
    /// O arquivo não serve: as outras seguem.
    File(String),
    /// O servidor não recebeu: as outras teriam a mesma resposta.
    Server(String),
}

/// As músicas escolhidas, enviadas uma por vez.
struct Uploads {
    guild: GuildId,
    /// O arquivo que está indo. `None`: acabou.
    current: Option<String>,
    waiting: VecDeque<PathBuf>,
    total: usize,
    sent: usize,
    /// Os que não foram, e por quê.
    failed: Vec<(String, String)>,
    task: Option<iced::task::Handle>,
}

/// A música tocando na mistura de uma sala. Ao soltar, para.
struct Playing {
    sound: Arc<Sound>,
    now: watch::Sender<Now>,
    _task: iced::task::Handle,
}

impl Drop for Playing {
    fn drop(&mut self) {
        music::silence(&self.sound);
    }
}

/// O player do vídeo atual.
struct Watching {
    viewer: Viewer,
    _events: iced::task::Handle,
}

pub(super) struct Music {
    /// As bibliotecas já pedidas.
    lists: HashMap<GuildId, List<MusicTrack>>,
    /// O player de cada sala, e quando o aviso dele chegou.
    rooms: HashMap<ChannelId, (GuildId, MusicPlayer, Instant)>,
    playing: Option<Playing>,
    watching: Option<Watching>,
    /// A pessoa escondeu o vídeo: os próximos não aparecem sozinhos, até a fila acabar.
    video_hidden: bool,
    link: String,
    /// Esperando o YouTube dizer o título do link.
    asking_title: bool,
    pub(super) panel: Option<Point>,
    tab: Tab,
    search: String,
    /// Aonde a barra de progresso foi levada, até o servidor responder.
    dragged: Option<u32>,
    uploads: Option<Uploads>,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            lists: HashMap::new(),
            rooms: HashMap::new(),
            playing: None,
            watching: None,
            video_hidden: false,
            link: String::new(),
            asking_title: false,
            panel: None,
            tab: Tab::Queue,
            search: String::new(),
            dragged: None,
            uploads: None,
        }
    }
}

impl Music {
    fn track(&self, guild: GuildId, track: TrackId) -> Option<&MusicTrack> {
        let Some(List::Ready(tracks)) = self.lists.get(&guild) else { return None };
        tracks.iter().find(|t| t.id == track)
    }

    fn title(&self, guild: GuildId, track: TrackId) -> &str {
        self.track(guild, track).map_or("Música", |t| t.title.as_str())
    }

    fn item_title<'a>(&'a self, guild: GuildId, item: &'a QueueItem) -> &'a str {
        match &item.video {
            Some(video) => &video.title,
            None => self.title(guild, item.track_id),
        }
    }

    /// O player da sala `channel` e o item atual dele.
    fn current(&self, channel: ChannelId) -> Option<(&MusicPlayer, &QueueItem)> {
        let (_, player, _) = self.rooms.get(&channel)?;
        Some((player, player.items.iter().find(|item| item.id == player.current)?))
    }

    /// A música que toca na sala `channel`, para a barra de cima.
    pub(super) fn now_playing(&self, channel: ChannelId) -> Option<&str> {
        let (guild, ..) = self.rooms.get(&channel)?;
        let (player, item) = self.current(channel)?;
        player.playing.then(|| self.item_title(*guild, item))
    }

    pub(super) fn has_player(&self, channel: ChannelId) -> bool {
        self.rooms.contains_key(&channel)
    }

    /// Há um vídeo aberto neste aparelho?
    pub(super) fn watching(&self) -> bool {
        self.watching.is_some()
    }

    pub(super) fn cover_video(&self, covered: bool) {
        if let Some(watching) = &self.watching {
            watching.viewer.cover(covered);
        }
    }
}

impl Chat {
    pub(super) fn on_music(&mut self, msg: MusicMsg) -> Task<Msg> {
        match msg {
            MusicMsg::Load(guild) => return self.load_music(guild),
            MusicMsg::Listed(guild, Ok(tracks)) => {
                self.music.lists.insert(guild, List::Ready(tracks));
            }
            MusicMsg::Listed(guild, Err(err)) => {
                log::warn!("música: a biblioteca não veio ({err})");
                self.expired |= err.is_unauthorized();
                if !matches!(self.music.lists.get(&guild), Some(List::Ready(_))) {
                    self.music.lists.insert(guild, List::Failed(err.to_string()));
                }
            }
            MusicMsg::Open => {
                let _ = self.handle(Msg::CloseMenu);
                let playing = self.call.as_ref().is_some_and(|c| self.music.has_player(c.channel));
                self.music.tab = if playing { Tab::Queue } else { Tab::Library };
                self.music.panel = Some(self.cursor);
            }
            MusicMsg::Tab(tab) => self.music.tab = tab,
            MusicMsg::Search(text) => self.music.search = text,
            MusicMsg::Command(command) => return self.music_command(command),
            // O player muda pelo `MUSIC_UPDATE`, que chega a quem mandou também.
            MusicMsg::CommandSent(Ok(())) | MusicMsg::Deleted(Ok(())) => {}
            MusicMsg::CommandSent(Err(err)) => {
                self.music.dragged = None;
                self.report(&err);
            }
            MusicMsg::Deleted(Err(err)) => self.report(&err),
            MusicMsg::Dragged(position) => self.music.dragged = Some(position),
            MusicMsg::Dropped => {
                if let Some(position_ms) = self.music.dragged {
                    return self.music_command(MusicCommand::Seek { position_ms });
                }
            }
            MusicMsg::Pick(guild) => {
                return Task::perform(
                    async {
                        let files = rfd::AsyncFileDialog::new()
                            .set_title("Músicas para o grupo")
                            .add_filter("Áudio", &ringtone::EXTENSIONS)
                            .pick_files()
                            .await;
                        files.unwrap_or_default().iter().map(|f| f.path().to_owned()).collect()
                    },
                    move |paths| Msg::Music(MusicMsg::Picked(guild, paths)),
                );
            }
            MusicMsg::Picked(_, paths) if paths.is_empty() => {}
            MusicMsg::Picked(guild, paths) => {
                self.music.uploads = Some(Uploads {
                    guild,
                    current: None,
                    total: paths.len(),
                    waiting: paths.into(),
                    sent: 0,
                    failed: Vec::new(),
                    task: None,
                });
                return self.next_upload();
            }
            MusicMsg::Uploaded(res) => {
                let Some(uploads) = &mut self.music.uploads else { return Task::none() };
                let name = uploads.current.take().unwrap_or_default();
                match res {
                    Ok(()) => uploads.sent += 1,
                    Err(UploadError::File(why)) => uploads.failed.push((name, why)),
                    Err(UploadError::Server(why)) => {
                        uploads.failed.push((name, why));
                        uploads.waiting.clear();
                    }
                }
                return self.next_upload();
            }
            MusicMsg::StopUploads => {
                if let Some(uploads) = &mut self.music.uploads {
                    uploads.waiting.clear();
                    uploads.current = None;
                    uploads.task = None;
                }
            }
            MusicMsg::HideUploads => self.music.uploads = None,
            MusicMsg::Link(link) => self.music.link = link,
            MusicMsg::AddLink => {
                let Some(id) = video_id(&self.music.link).map(str::to_owned) else {
                    return Task::none();
                };
                self.music.asking_title = true;
                return Task::perform(video(id), |res| Msg::Music(MusicMsg::Titled(res)));
            }
            MusicMsg::Titled(res) => {
                self.music.asking_title = false;
                match res {
                    Ok(video) => {
                        self.music.link.clear();
                        self.music.tab = Tab::Queue;
                        return self.music_command(MusicCommand::AddVideo { video });
                    }
                    Err(why) => self.notify(why),
                }
            }
            MusicMsg::Video(event) => match event {
                youtube::Event::Length { item, duration_ms } => {
                    return self.music_command(MusicCommand::VideoLength { item, duration_ms });
                }
                youtube::Event::Pause => return self.music_command(MusicCommand::Pause),
                youtube::Event::Play => return self.music_command(MusicCommand::Play),
                youtube::Event::Failed(why) => {
                    self.hide_video();
                    self.notify(why);
                }
            },
            MusicMsg::HideVideo => self.hide_video(),
            MusicMsg::ShowVideo => {
                self.music.video_hidden = false;
                return self.sync_music();
            }
        }
        Task::none()
    }

    /// O YouTube não deixa tocar com o player fora da tela: escondido, ele fecha.
    fn hide_video(&mut self) {
        self.music.watching = None;
        self.music.video_hidden = true;
    }

    fn music_command(&self, command: MusicCommand) -> Task<Msg> {
        let Some(guild) = self.call.as_ref().and_then(|c| c.guild) else { return Task::none() };
        self.call(
            move |api| async move { api.music_command(guild, &command).await },
            |res| Msg::Music(MusicMsg::CommandSent(res)),
        )
    }

    /// Prepara e envia a próxima música escolhida.
    fn next_upload(&mut self) -> Task<Msg> {
        let Some(uploads) = &mut self.music.uploads else { return Task::none() };
        let Some(path) = uploads.waiting.pop_front() else {
            uploads.task = None;
            return Task::none();
        };
        uploads.current = path.file_name().map(|name| name.to_string_lossy().into_owned());
        let (api, guild) = (self.api.clone(), uploads.guild);
        let send = async move {
            let upload = tokio::task::spawn_blocking(move || music::prepare(&path))
                .await
                .unwrap_or_else(|err| Err(err.to_string()))
                .map_err(UploadError::File)?;
            api.add_music(guild, &upload.title, upload.artist.as_deref(), upload.track)
                .await
                .map(drop)
                .map_err(|err| UploadError::Server(err.to_string()))
        };
        let (task, handle) =
            Task::perform(send, |res| Msg::Music(MusicMsg::Uploaded(res))).abortable();
        uploads.task = Some(handle.abort_on_drop());
        task
    }

    /// Pede a biblioteca de `guild`. O que já está na tela fica até a resposta.
    pub(super) fn load_music(&mut self, guild: GuildId) -> Task<Msg> {
        if !matches!(self.music.lists.get(&guild), Some(List::Ready(_))) {
            self.music.lists.insert(guild, List::Loading);
        }
        self.call(
            move |api| async move { api.music(guild).await },
            move |res| Msg::Music(MusicMsg::Listed(guild, res)),
        )
    }

    /// A biblioteca de `guild` mudou: só interessa se ela já foi pedida.
    pub(super) fn library_changed(&mut self, guild: GuildId) -> Task<Msg> {
        match self.music.lists.contains_key(&guild) {
            true => self.load_music(guild),
            false => Task::none(),
        }
    }

    /// A conexão voltou: as bibliotecas podem ter mudado enquanto ela estava caída.
    pub(super) fn reload_music(&mut self) -> Task<Msg> {
        let guilds: Vec<GuildId> = self.music.lists.keys().copied().collect();
        Task::batch(guilds.into_iter().map(|guild| self.load_music(guild)))
    }

    /// Todos os players de `guild`, de quem acabou de se inscrever nele.
    pub(super) fn players_listed(&mut self, guild: GuildId, rooms: Vec<RoomMusic>) -> Task<Msg> {
        self.music.rooms.retain(|_, (of, ..)| *of != guild);
        for room in rooms {
            self.store_player(guild, room);
        }
        self.sync_music()
    }

    /// O player de uma sala de `guild` mudou, ou acabou.
    pub(super) fn player_changed(&mut self, guild: GuildId, room: RoomMusic) -> Task<Msg> {
        if self.call.as_ref().is_some_and(|c| c.channel == room.channel_id) {
            self.music.dragged = None;
        }
        self.store_player(guild, room);
        self.sync_music()
    }

    fn store_player(&mut self, guild: GuildId, room: RoomMusic) {
        match room.player {
            Some(player) => {
                self.music.rooms.insert(room.channel_id, (guild, player, Instant::now()));
            }
            None => {
                self.music.rooms.remove(&room.channel_id);
            }
        }
    }

    /// Você não está mais em `guild`.
    pub(super) fn forget_music(&mut self, guild: GuildId) {
        self.music.lists.remove(&guild);
        self.music.rooms.retain(|_, (of, ..)| *of != guild);
        self.music.uploads.take_if(|uploads| uploads.guild == guild);
    }

    /// Toca, na chamada deste aparelho, o que o player da sala dela diz. Chame quando a chamada
    /// conecta ou acaba, e quando o player muda.
    pub(super) fn sync_music(&mut self) -> Task<Msg> {
        let wanted = self.call.as_ref().and_then(|call| {
            let sound = call.nexus_room()?.sound();
            let (guild, player, heard) = self.music.rooms.get(&call.channel)?;
            Some((sound, *guild, Now::new(player, *heard)?))
        });
        let Some((sound, guild, now)) = wanted else {
            self.music.playing = None;
            self.music.watching = None;
            self.music.video_hidden = false;
            return Task::none();
        };
        if now.video.is_some() {
            self.music.playing = None;
            return self.sync_video(now);
        }
        self.music.watching = None;
        if let Some(playing) = &self.music.playing
            && Arc::ptr_eq(&playing.sound, &sound)
        {
            playing.now.send_replace(now);
            return Task::none();
        }
        let (sender, receiver) = watch::channel(now);
        let api = self.api.clone();
        let run = music::run(sound.clone(), receiver, move |track, from| {
            let api = api.clone();
            async move { api.music_chunk(guild, track, from).await.map_err(|err| err.to_string()) }
        });
        let (task, handle) = Task::perform(run, |()| Msg::Done).abortable();
        self.music.playing = Some(Playing { sound, now: sender, _task: handle.abort_on_drop() });
        task
    }

    /// Mostra o vídeo de `now`, abrindo o player se preciso.
    fn sync_video(&mut self, now: Now) -> Task<Msg> {
        if self.music.video_hidden {
            return Task::none();
        }
        if let Some(watching) = &self.music.watching {
            watching.viewer.update(|show| show.now = now);
            return Task::none();
        }
        let (viewer, events) = Viewer::open(Show { now, volume: self.video_volume() });
        let (task, handle) = events.map(|event| Msg::Music(MusicMsg::Video(event))).abortable();
        self.music.watching = Some(Watching { viewer, _events: handle.abort_on_drop() });
        task
    }

    fn video_volume(&self) -> u8 {
        let volume = self.volumes.get(MUSIC_VOLUME_KEY).copied().unwrap_or(100);
        if self.controls.deafened { 0 } else { u8::try_from(volume).unwrap_or(100).min(100) }
    }

    /// Leva para o player do vídeo o volume da música, que muda por vários caminhos.
    pub(super) fn sync_video_volume(&self) {
        if let Some(watching) = &self.music.watching {
            let volume = self.video_volume();
            watching.viewer.update(|show| show.volume = volume);
        }
    }

    pub(super) fn music_volume(&self) -> Element<'_, Msg> {
        let volume = self.volumes.get(MUSIC_VOLUME_KEY).copied().unwrap_or(100);
        volume_slider(MUSIC_VOLUME_KEY.to_owned(), volume)
    }

    /// O painel da chamada, no lugar do quadro de áudios.
    pub(super) fn music_panel(&self) -> Option<Element<'_, Msg>> {
        let at = self.music.panel?;
        let call = self.call.as_ref()?;
        let body = self.music_body(call.guild?, call);
        let width = match (self.music.watching(), self.beside_video()) {
            (false, _) => PANEL_WIDTH,
            (true, false) => VIDEO_CARD_WIDTH + 24.0,
            (true, true) => VIDEO_CARD_WIDTH + PANEL_WIDTH - 12.0,
        };
        Some(call_panel(at, self.window, width, body))
    }

    /// Numa janela baixa, a fila fica ao lado do vídeo: embaixo dele, não caberia.
    fn beside_video(&self) -> bool {
        let below = PANEL_REST + NOW_PLAYING_HEIGHT + VIDEO.height + LIST_MIN;
        self.music.watching() && self.window.height < below
    }

    /// O vídeo com o painel fechado: pequeno, no pé da lista, para continuar à vista.
    pub(super) fn small_video(&self) -> Option<Element<'_, Msg>> {
        let call = self.call.as_ref().filter(|_| self.music.panel.is_none())?;
        let watching = self.music.watching.as_ref()?;
        let (guild, ..) = self.music.rooms.get(&call.channel)?;
        let title = self.music.item_title(*guild, self.music.current(call.channel)?.1);
        let width = self.side_width - 16.0;
        let size = iced::Size::new(width, (width * 9.0 / 16.0).max(VIDEO_MIN));
        let words = row![
            container(one_line(title.to_owned(), title, 13.0, theme::BODY, None))
                .width(Length::Fill),
            small_button("Esconder", Some(Msg::Music(MusicMsg::HideVideo))),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let video = watching.viewer.slot(size);
        Some(column![divider(), column![video, words].spacing(8).padding(8)].into())
    }

    fn music_body(&self, guild: GuildId, call: &Call) -> Element<'_, Msg> {
        let muted = theme::c().muted;
        let blocked = if let Some(until) = self.my_timeout(guild) {
            Some(format!("Você está de timeout até {}", until_label(until)))
        } else if !call.can_share() {
            Some("Conectando à voz…".to_owned())
        } else {
            None
        };
        let free = blocked.is_none();
        let header = row![
            text("Música").size(14).font(bold()).width(Length::Fill),
            icon_button(X, "Fechar", Some(Msg::CloseMenu), Tone::Ghost),
        ]
        .align_y(iced::Alignment::Center);
        let mut col = column![].spacing(10);
        if let Some(why) = blocked {
            col = col.push(text(why).size(12).color(muted));
        } else if self.controls.deafened {
            col = col.push(text("Você está sem som: só os outros ouvem.").size(12).color(muted));
        }
        let mut video = None;
        let queue = self.music.rooms.get(&call.channel).map(|(_, player, at)| (player, *at));
        if let Some((player, heard)) = queue
            && let Some(now) = Now::new(player, heard)
        {
            let card = self.now_playing_card(guild, player, &now, free);
            if self.beside_video() {
                video = Some(container(card).width(VIDEO_CARD_WIDTH));
            } else {
                col = col.push(card);
            }
        }
        col = col.push(self.link_field(free));
        let count = queue.map_or(0, |(player, _)| player.items.len());
        let tracks = match self.music.lists.get(&guild) {
            Some(List::Ready(tracks)) => tracks.len(),
            _ => 0,
        };
        let tab = |tab, label: String| {
            let selected = self.music.tab == tab;
            button(text(label).size(13).width(Length::Fill).center())
                .width(Length::Fill)
                .padding([6, 8])
                .on_press(Msg::Music(MusicMsg::Tab(tab)))
                .style(move |theme, status| choice_button(theme, status, selected))
        };
        col = col.push(
            row![
                tab(Tab::Queue, format!("Fila ({count})")),
                tab(Tab::Library, format!("Músicas do grupo ({tracks})")),
            ]
            .spacing(8),
        );
        col = match self.music.tab {
            Tab::Queue => col.push(self.queue_list(guild, queue.map(|(player, _)| player), free)),
            Tab::Library => col.push(self.library(guild, queue.is_some(), free)),
        };
        let col = col.push(self.uploads_line(guild)).width(Length::Fill);
        column![header, row![].push(video).push(col).spacing(12)].spacing(10).into()
    }

    /// Onde se cola um link do YouTube.
    fn link_field(&self, free: bool) -> Element<'_, Msg> {
        let ready = free && !self.music.asking_title && video_id(&self.music.link).is_some();
        let add = ready.then_some(Msg::Music(MusicMsg::AddLink));
        let label = if self.music.asking_title { "Procurando…" } else { "Adicionar" };
        row![
            text_input("Cole o link de um vídeo do YouTube", &self.music.link)
                .on_input(|link| Msg::Music(MusicMsg::Link(link)))
                .on_submit_maybe(add.clone())
                .padding([8, 12])
                .style(field_style),
            small_button(label, add),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into()
    }

    /// O que toca: o nome, a barra de progresso, os controles e o seu volume.
    fn now_playing_card<'a>(
        &'a self,
        guild: GuildId,
        player: &MusicPlayer,
        now: &Now,
        free: bool,
    ) -> Element<'a, Msg> {
        let muted = theme::c().muted;
        let title = match &now.video {
            Some(video) => video.title.clone(),
            None => self.music.title(guild, now.track).to_owned(),
        };
        let artist = self.music.track(guild, now.track).and_then(|t| t.artist.as_deref());
        let duration = u32::try_from(now.duration_ms).unwrap_or(0);
        let position = self
            .music
            .dragged
            .unwrap_or_else(|| u32::try_from(now.position_ms(Instant::now())).unwrap_or(0));
        let command = |command| free.then_some(Msg::Music(MusicMsg::Command(command)));
        let item = player.current;
        let (glyph, label, toggle) = match player.playing {
            true => (PAUSE, "Pausar", MusicCommand::Pause),
            false => (PLAY, "Tocar", MusicCommand::Play),
        };
        let more = player.items.last().is_some_and(|last| last.id != item) || player.repeat;
        let controls = row![
            icon_button(
                SHUFFLE,
                "Embaralhar o que falta",
                command(MusicCommand::Shuffle),
                Tone::Neutral
            ),
            icon_button(
                PREVIOUS,
                "Anterior",
                command(MusicCommand::Previous { item }),
                Tone::Neutral
            ),
            icon_button(glyph, label, command(toggle), Tone::Primary),
            icon_button(
                NEXT,
                "Próxima",
                command(MusicCommand::Next { item }).filter(|_| more),
                Tone::Neutral
            ),
            icon_button(
                REPEAT,
                if player.repeat { "Parar de repetir a fila" } else { "Repetir a fila" },
                command(MusicCommand::Repeat { on: !player.repeat }),
                if player.repeat { Tone::On } else { Tone::Neutral },
            ),
            icon_button(STOP, "Parar e esvaziar a fila", command(MusicCommand::Stop), Tone::Off),
        ]
        .spacing(6);
        // Quanto o vídeo dura, só o player dele sabe, depois de abrir.
        let opening = duration == VIDEO_MAX_MS;
        let end = if opening { "…".to_owned() } else { clock(duration) };
        let time = |label: String| text(label).size(12).color(muted).width(36);
        // Sem poder mandar, a barra só mostra.
        let progress: Element<'_, Msg> = match free && !opening {
            true => slider(0..=duration, position, |v| Msg::Music(MusicMsg::Dragged(v)))
                .on_release(Msg::Music(MusicMsg::Dropped))
                .step(1000_u32)
                .into(),
            #[allow(clippy::cast_precision_loss)] // até 10 min
            false => container(progress_bar(0.0..=duration as f32, position as f32).girth(4))
                .center_y(16)
                .into(),
        };
        let hidden = now.video.is_some() && self.music.video_hidden;
        let video = self.music.watching.as_ref().map(|watching| watching.viewer.slot(VIDEO));
        let hide = match (&video, hidden) {
            (Some(_), _) => Some(("Esconder", MusicMsg::HideVideo)),
            (None, true) => Some(("Mostrar o vídeo", MusicMsg::ShowVideo)),
            (None, false) => None,
        };
        let title =
            row![container(one_line(title.clone(), title, 16.0, bold(), None)).width(Length::Fill)]
                .push(hide.map(|(label, msg)| small_button(label, Some(Msg::Music(msg)))))
                .spacing(8)
                .align_y(iced::Alignment::Center);
        let silent = "Escondido, o vídeo não toca para você. Os outros continuam ouvindo.";
        container(
            column![]
                .push(video)
                .push(title)
                .push(hidden.then(|| text(silent).size(12).color(muted)))
                .push(
                    artist.map(|name| {
                        one_line(name.to_owned(), name, 13.0, theme::BODY, Some(muted))
                    }),
                )
                .push(
                    row![time(clock(position)), progress, time(end)]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                )
                .push(container(controls).center_x(Length::Fill))
                .push(
                    row![text("Volume para mim").size(12).color(muted), self.music_volume()]
                        .spacing(12)
                        .align_y(iced::Alignment::Center),
                )
                .spacing(8),
        )
        .padding(12)
        .style(|_| section_style())
        .into()
    }

    fn queue_list<'a>(
        &'a self,
        guild: GuildId,
        player: Option<&'a MusicPlayer>,
        free: bool,
    ) -> Element<'a, Msg> {
        let muted = theme::c().muted;
        let Some(player) = player else {
            return text("Nada tocando. Cole um link acima ou escolha em Músicas do grupo, e todos na sala ouvem.")
                .size(13)
                .color(muted)
                .into();
        };
        let current = player.items.iter().position(|item| item.id == player.current).unwrap_or(0);
        let rows = player.items.iter().enumerate().map(|(n, item)| {
            let title = self.music.item_title(guild, item);
            let color = if n < current { muted } else { theme::c().text };
            let length = match (&item.video, item.duration_ms) {
                (Some(_), VIDEO_MAX_MS) => "YouTube".to_owned(),
                (Some(_), ms) => format!("YouTube · {}", clock(ms)),
                (None, ms) => clock(ms),
            };
            let who = format!("{length} · pedida por {}", self.display_name(guild, item.user_id));
            let words = song(title, color, who);
            let jump = MusicCommand::Jump { item: item.id };
            let entry = button(words)
                .width(Length::Fill)
                .padding([4, 8])
                .on_press_maybe(free.then_some(Msg::Music(MusicMsg::Command(jump))))
                .style(move |theme, status| row_button(theme, status, n == current));
            let remove = Msg::Music(MusicMsg::Command(MusicCommand::Remove { item: item.id }));
            row![entry, icon_button(X, "Tirar da fila", free.then_some(remove), Tone::Ghost)]
                .spacing(4)
                .align_y(iced::Alignment::Center)
                .into()
        });
        self.song_list(rows)
    }

    /// As linhas de uma lista de músicas, que rola quando não cabe.
    fn song_list<'a>(&self, rows: impl Iterator<Item = Element<'a, Msg>>) -> Element<'a, Msg> {
        let playing = self.call.as_ref().is_some_and(|c| self.music.has_player(c.channel));
        let uploads = self.music.uploads.as_ref();
        let playing = match (playing, self.music.watching()) {
            (true, true) if self.beside_video() => 0.0,
            (true, true) => NOW_PLAYING_HEIGHT + VIDEO.height + 8.0,
            (true, false) => NOW_PLAYING_HEIGHT,
            (false, _) => 0.0,
        };
        let rest = PANEL_REST
            + playing
            + if uploads.is_some() { UPLOADS_HEIGHT } else { 0.0 }
            + if uploads.is_some_and(|u| !u.failed.is_empty()) { FAILED_HEIGHT } else { 0.0 };
        let height = (self.window.height - rest).clamp(LIST_MIN, 320.0);
        container(scroll(Column::with_children(rows).spacing(4)).spacing(8))
            .max_height(height)
            .into()
    }

    /// A biblioteca do grupo, com a busca e o envio. `queue`: já há uma fila.
    fn library(&self, guild: GuildId, queue: bool, free: bool) -> Element<'_, Msg> {
        let muted = theme::c().muted;
        let tracks = match self.music.lists.get(&guild) {
            Some(List::Ready(tracks)) => tracks,
            Some(List::Loading) | None => {
                return text("Carregando as músicas…").size(13).color(muted).into();
            }
            Some(List::Failed(err)) => {
                return row![
                    text!("A lista não carregou: {err}").size(13).width(Length::Fill),
                    small_button("Tentar de novo", Some(Msg::Music(MusicMsg::Load(guild)))),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center)
                .into();
            }
        };
        let full = tracks.len() >= MAX_TRACKS;
        let sending = self.music.uploads.as_ref().is_some_and(|u| u.current.is_some());
        let may_send = self.my_timeout(guild).is_none() && !full && !sending;
        let add_files = button(text("Adicionar músicas…").size(13))
            .padding([6, 12])
            .on_press_maybe(may_send.then_some(Msg::Music(MusicMsg::Pick(guild))))
            .style(if tracks.is_empty() { theme::primary_button } else { theme::secondary_button });
        let mut col = column![].spacing(8);
        if tracks.is_empty() {
            return col
                .push(
                    text!(
                        "Nenhuma música ainda. Adicione arquivos seus, em mp3, wav, ogg, opus ou \
                         flac, de até {MAX_MINUTES} minutos. Eles ficam para todos do grupo."
                    )
                    .size(13)
                    .color(muted),
                )
                .push(add_files)
                .into();
        }
        let shown = found(tracks, &self.music.search);
        let all: Vec<TrackId> = shown.iter().take(MAX_QUEUE).map(|t| t.id).collect();
        let add = |tracks| Msg::Music(MusicMsg::Command(MusicCommand::Add { tracks }));
        let play_all = if queue { "Pôr todas na fila" } else { "Tocar todas" };
        col = col.push(
            text_input("Buscar por título ou artista", &self.music.search)
                .on_input(|text| Msg::Music(MusicMsg::Search(text)))
                .padding([8, 12])
                .style(field_style),
        );
        if shown.is_empty() {
            col = col.push(text("Nenhuma música com esse nome.").size(13).color(muted));
        } else {
            let rows = shown.into_iter().map(|track| self.library_row(guild, track, queue, free));
            col = col.push(self.song_list(rows));
        }
        let ready = free && !all.is_empty();
        col = col.push(
            row![add_files, small_button(play_all, ready.then(|| add(all)))]
                .spacing(8)
                .align_y(iced::Alignment::Center),
        );
        if full {
            let notice = text!("{MAX_TRACKS} de {MAX_TRACKS}: apague uma para adicionar outra");
            col = col.push(notice.size(12).color(muted));
        }
        col.into()
    }

    fn library_row<'a>(
        &self,
        guild: GuildId,
        track: &'a MusicTrack,
        queue: bool,
        free: bool,
    ) -> Element<'a, Msg> {
        let duration = clock(track.duration_ms);
        let details = match &track.artist {
            Some(artist) => format!("{duration} · {artist}"),
            None => duration,
        };
        let add = Msg::Music(MusicMsg::Command(MusicCommand::Add { tracks: vec![track.id] }));
        let (glyph, label) = if queue { (PLUS, "Pôr na fila") } else { (PLAY, "Tocar") };
        let mine = self.guilds.iter().find(|g| g.id == guild).is_some_and(|g| {
            moderation::can_manage_sound(g, self.me.id, self.my_role(guild), track.created_by)
        });
        let words = container(song(&track.title, theme::c().text, details)).padding([4, 8]);
        let delete = Msg::Ask(Confirm::DeleteTrack(guild, track.id));
        row![words.width(Length::Fill)]
            .push(mine.then(|| {
                icon_button(TRASH, "Apagar da biblioteca", free.then_some(delete), Tone::Ghost)
            }))
            .push(icon_button(glyph, label, free.then_some(add), Tone::Neutral))
            .spacing(4)
            .align_y(iced::Alignment::Center)
            .into()
    }

    /// O envio em andamento, ou como o último terminou.
    fn uploads_line(&self, guild: GuildId) -> Option<Element<'_, Msg>> {
        let uploads = self.music.uploads.as_ref().filter(|u| u.guild == guild)?;
        let (label, stop, msg) = match &uploads.current {
            Some(name) => {
                let n = uploads.total - uploads.waiting.len();
                (
                    format!("Enviando {n} de {}: {name}", uploads.total),
                    "Parar",
                    MusicMsg::StopUploads,
                )
            }
            None => {
                let (sent, total) = (uploads.sent, uploads.total);
                (format!("Enviadas {sent} de {total}"), "Fechar", MusicMsg::HideUploads)
            }
        };
        let line = row![
            container(one_line(label.clone(), label, 13.0, theme::BODY, None)).width(Length::Fill),
            small_button(stop, Some(Msg::Music(msg))),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let failed = uploads.failed.iter().map(|(name, why)| {
            text!("{name} não foi: {why}.").size(12).color(theme::c().warning).into()
        });
        let failed = scroll(Column::with_children(failed).spacing(4));
        Some(
            column![line]
                .push(
                    (!uploads.failed.is_empty())
                        .then(|| container(failed).max_height(FAILED_HEIGHT)),
                )
                .spacing(4)
                .into(),
        )
    }

    /// O título e o texto da confirmação de apagar `track`.
    pub(super) fn delete_track_text(&self, guild: GuildId, track: TrackId) -> (String, String) {
        (
            format!("Apagar {}?", self.music.title(guild, track)),
            "A música sai da biblioteca e das filas, para todos. Não dá para desfazer.".to_owned(),
        )
    }

    pub(super) fn delete_track(&self, guild: GuildId, track: TrackId) -> Task<Msg> {
        self.call(
            move |api| async move { api.delete_music(guild, track).await },
            |res| Msg::Music(MusicMsg::Deleted(res)),
        )
    }
}

/// O vídeo `id`, com o título que o YouTube conta.
async fn video(id: String) -> Result<Video, String> {
    let title = ApiClient::video_title(api_client::YOUTUBE, &id).await.map_err(|err| {
        log::warn!("youtube: o título não veio ({err})");
        match err {
            ApiError::Status(401 | 403) => "Esse vídeo não pode tocar fora do YouTube.",
            ApiError::Status(400 | 404) => "Esse vídeo não existe ou é privado.",
            _ => "O YouTube não respondeu. Tente de novo.",
        }
    })?;
    let title = music::tag(&title).unwrap_or_else(|| "Vídeo do YouTube".to_owned());
    Ok(Video { id, title })
}

/// O título de uma música e, embaixo, os detalhes dela.
fn song<'a>(title: &'a str, color: iced::Color, details: String) -> Element<'a, Msg> {
    column![
        one_line(title.to_owned(), title, 14.0, theme::BODY, Some(color)),
        one_line(details.clone(), details, 12.0, theme::BODY, Some(theme::c().muted)),
    ]
    .into()
}

/// As músicas em que o título ou o artista contêm `query`.
fn found<'a>(tracks: &'a [MusicTrack], query: &str) -> Vec<&'a MusicTrack> {
    let query = query.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&query);
    tracks.iter().filter(|t| has(&t.title) || t.artist.as_deref().is_some_and(has)).collect()
}

/// Um tempo de música, como `3:07`.
fn clock(ms: u32) -> String {
    let secs = ms / 1000;
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    const GUILD: GuildId = GuildId(Uuid::from_u128(1));
    const CHANNEL: ChannelId = ChannelId(Uuid::from_u128(2));
    const SONG: TrackId = TrackId(Uuid::from_u128(3));

    /// Na voz em [`CHANNEL`], com a biblioteca já lida. As tarefas não rodam: só o estado muda.
    fn chat() -> Chat {
        let me = User {
            id: UserId(Uuid::from_u128(9)),
            username: "ana".into(),
            display_name: "Ana".into(),
            avatar: None,
            status: Default::default(),
        };
        let (mut chat, _) = Chat::new(ApiClient::new("http://localhost:1"), me);
        chat.call = Some(Call::new(Some(GUILD), CHANNEL, 1));
        let _ = chat.on_music(MusicMsg::Listed(GUILD, Ok(vec![song("Aurora", Some("Cor"))])));
        chat
    }

    fn song(title: &str, artist: Option<&str>) -> MusicTrack {
        MusicTrack {
            id: SONG,
            title: title.into(),
            artist: artist.map(Into::into),
            duration_ms: 187_000,
            created_by: None,
        }
    }

    fn room(channel_id: ChannelId, playing: bool) -> RoomMusic {
        let user_id = UserId(Uuid::from_u128(9));
        let item = QueueItem { id: 4, track_id: SONG, duration_ms: 187_000, user_id, video: None };
        let player =
            MusicPlayer { items: vec![item], current: 4, playing, position_ms: 0, repeat: false };
        RoomMusic { channel_id, player: Some(player) }
    }

    #[test]
    fn each_room_has_its_player_until_the_server_ends_it() {
        let mut chat = chat();
        let elsewhere = ChannelId(Uuid::from_u128(5));
        let _ = chat.player_changed(GUILD, room(CHANNEL, true));
        let _ = chat.player_changed(GUILD, room(elsewhere, false));
        assert_eq!(chat.music.now_playing(CHANNEL), Some("Aurora"));
        assert_eq!(chat.music.now_playing(elsewhere), None, "pausado");
        assert!(chat.music.has_player(elsewhere));

        let _ = chat.player_changed(GUILD, RoomMusic { channel_id: CHANNEL, player: None });
        assert!(!chat.music.has_player(CHANNEL));
        // Quem reconecta recebe a lista inteira: o que não está nela acabou.
        let _ = chat.players_listed(GUILD, vec![room(CHANNEL, true)]);
        assert!(chat.music.has_player(CHANNEL) && !chat.music.has_player(elsewhere));
        let _ = chat.players_listed(GuildId(Uuid::from_u128(8)), vec![]);
        assert!(chat.music.has_player(CHANNEL), "a lista de outro grupo não mexe neste");
        chat.forget_music(GUILD);
        assert!(!chat.music.has_player(CHANNEL));
    }

    #[test]
    fn the_progress_bar_stays_where_it_was_left_until_the_server_answers() {
        let mut chat = chat();
        let _ = chat.player_changed(GUILD, room(CHANNEL, true));
        assert_eq!(chat.on_music(MusicMsg::Dropped).units(), 0, "ninguém arrastou");
        let _ = chat.on_music(MusicMsg::Dragged(5000));
        assert_eq!(chat.on_music(MusicMsg::Dropped).units(), 1);
        assert_eq!(chat.music.dragged, Some(5000));
        let _ = chat.player_changed(GUILD, room(ChannelId(Uuid::from_u128(5)), true));
        assert_eq!(chat.music.dragged, Some(5000), "o aviso era de outra sala");
        let _ = chat.player_changed(GUILD, room(CHANNEL, true));
        assert_eq!(chat.music.dragged, None);
        chat.call = None;
        assert_eq!(chat.on_music(MusicMsg::Command(MusicCommand::Pause)).units(), 0);
    }

    #[test]
    fn a_bad_file_does_not_stop_the_others_and_a_refusal_does() {
        let mut chat = chat();
        let paths = ["a.mp3", "b.mp3", "c.mp3", "d.mp3"].map(PathBuf::from).to_vec();
        assert_eq!(chat.on_music(MusicMsg::Picked(GUILD, vec![])).units(), 0);
        assert_eq!(chat.on_music(MusicMsg::Picked(GUILD, paths)).units(), 1);
        let state = |chat: &Chat| {
            let u = chat.music.uploads.as_ref().unwrap();
            (u.current.clone(), u.sent, u.failed.len(), u.waiting.len())
        };
        assert_eq!(state(&chat), (Some("a.mp3".into()), 0, 0, 3));
        let _ = chat.on_music(MusicMsg::Uploaded(Ok(())));
        let bad = Err(UploadError::File("não é áudio".into()));
        let _ = chat.on_music(MusicMsg::Uploaded(bad));
        assert_eq!(state(&chat), (Some("c.mp3".into()), 1, 1, 1));
        let refused = Err(UploadError::Server("a biblioteca encheu".into()));
        assert_eq!(chat.on_music(MusicMsg::Uploaded(refused)).units(), 0);
        assert_eq!(state(&chat), (None, 1, 2, 0));
        let _ = chat.on_music(MusicMsg::HideUploads);
        assert!(chat.music.uploads.is_none());
    }

    #[test]
    fn a_link_becomes_a_video_in_the_queue() {
        let mut chat = chat();
        let _ = chat.on_music(MusicMsg::Link("https://exemplo.net/x".into()));
        assert_eq!(chat.on_music(MusicMsg::AddLink).units(), 0, "não é do YouTube");
        let _ = chat.on_music(MusicMsg::Link("https://youtu.be/aB3-_678901".into()));
        assert_eq!(chat.on_music(MusicMsg::AddLink).units(), 1);
        assert!(chat.music.asking_title);
        let _ = chat.on_music(MusicMsg::Titled(Err("Esse vídeo não existe.".into())));
        assert!(!chat.music.asking_title && !chat.music.link.is_empty(), "dá para corrigir");
        let video = Video { id: "aB3-_678901".into(), title: "Clipe".into() };
        assert_eq!(chat.on_music(MusicMsg::Titled(Ok(video.clone()))).units(), 1);
        assert!(chat.music.link.is_empty());

        let mut state = room(CHANNEL, true);
        state.player.as_mut().unwrap().items[0].video = Some(video);
        let _ = chat.player_changed(GUILD, state);
        assert_eq!(chat.music.now_playing(CHANNEL), Some("Clipe"));
    }

    #[test]
    fn a_hidden_video_stays_hidden_until_asked_or_until_the_queue_ends() {
        let mut chat = chat();
        let _ = chat.on_music(MusicMsg::HideVideo);
        assert!(chat.music.video_hidden);
        let player = room(CHANNEL, true).player.unwrap();
        let now = Now::new(&player, Instant::now()).unwrap();
        assert_eq!(chat.sync_video(now.clone()).units(), 0);
        assert!(chat.music.watching.is_none());
        chat.music.video_hidden = false;
        assert!(chat.sync_video(now.clone()).units() > 0);
        assert!(chat.music.watching.is_some());
        assert_eq!(chat.sync_video(now).units(), 0, "o mesmo player");

        let _ = chat.on_music(MusicMsg::HideVideo);
        assert!(chat.music.watching.is_none());
        let _ = chat.sync_music();
        assert!(!chat.music.video_hidden, "a fila acabou");
    }

    #[test]
    fn the_open_video_is_always_somewhere_on_the_screen() {
        let mut chat = chat();
        let mut state = room(CHANNEL, true);
        let video = Video { id: "aB3-_678901".into(), title: "Clipe".into() };
        state.player.as_mut().unwrap().items[0].video = Some(video);
        let _ = chat.player_changed(GUILD, state);
        assert!(chat.small_video().is_none(), "a voz ainda não conectou");
        let now = Now::new(&chat.music.rooms[&CHANNEL].1, Instant::now()).unwrap();
        let _ = chat.sync_video(now);
        assert!(chat.small_video().is_some(), "com o painel fechado, no pé da lista");
        chat.music.panel = Some(Point::ORIGIN);
        assert!(chat.small_video().is_none() && chat.music_panel().is_some());
        chat.window.height = 600.0;
        assert!(chat.beside_video());
        chat.window.height = 1040.0;
        assert!(!chat.beside_video());
        let _ = chat.on_music(MusicMsg::HideVideo);
        chat.music.panel = None;
        assert!(chat.small_video().is_none());
    }

    #[test]
    fn the_search_looks_at_the_title_and_the_artist() {
        let tracks = [song("Aurora", Some("Cor")), song("Decorado", None), song("Zum", None)];
        let titles = |query| -> Vec<&str> {
            found(&tracks, query).iter().map(|t| t.title.as_str()).collect()
        };
        assert_eq!(titles(" COR "), ["Aurora", "Decorado"]);
        assert_eq!(titles(""), ["Aurora", "Decorado", "Zum"]);
        assert!(titles("nada").is_empty());
        assert_eq!(
            (clock(187_999), clock(0), clock(600_000)),
            ("3:07".into(), "0:00".into(), "10:00".into())
        );
    }
}
