//! As telas do quadro de áudios: o painel da chamada, que toca para todos no canal, e a seção em
//! Configurações > Servidor, que adiciona, renomeia e apaga.

use iced::widget::column;
use proto::{
    GuildSound,
    soundboard::{MAX_SECS, MAX_SOUNDS, NAME_MAX, PLAY_EVERY_SECS, clean_name},
};

use super::*;
use crate::{
    soundboard::{self, Samples},
    voice::BOARD_VOLUME_KEY,
};

/// Quanto o nome de quem tocou fica na chamada.
const PLAYED_TTL: Duration = Duration::from_secs(3);
/// Um som pedido que não chegou até aqui já perdeu a graça.
const PLAY_WITHIN: Duration = Duration::from_secs(2);
const PANEL_WIDTH: f32 = 440.0;
const COLUMNS: usize = 3;
/// O campo do nome: só existe um por vez.
const NAME_FIELD: &str = "nome-do-audio";

#[derive(Debug, Clone)]
pub enum BoardMsg {
    /// Pede a lista de novo, depois de um erro.
    Load(GuildId),
    Listed(GuildId, Res<Vec<GuildSound>>),
    /// Abre o painel da chamada onde está o mouse.
    Open,
    Play(GuildId, SoundId),
    PlaySent(Res<()>),
    /// Passou o intervalo: dá para tocar outro.
    Rested,
    /// O som que alguém tocou na chamada `session`, pronto; `None` se não chegou a tempo.
    Ready(u64, Option<Samples>),
    /// "Ouvir": toca só aqui.
    Listen(GuildId, SoundId),
    Heard(Result<Samples, String>),
    Pick(GuildId),
    Picked(GuildId, Option<std::path::PathBuf>),
    /// O arquivo escolhido, já no formato do servidor, com o nome sugerido.
    Prepared(GuildId, String, Result<Vec<u8>, String>),
    DraftName(String),
    DraftListen,
    DraftSend,
    Added(Res<GuildSound>),
    StartRename(SoundId, String),
    RenameText(String),
    Rename(GuildId),
    Renamed(Res<GuildSound>),
    /// Desiste do som novo ou de renomear.
    Cancel,
    Deleted(Res<()>),
}

/// O quadro de um servidor, segundo o servidor.
enum List {
    Loading,
    Ready(Vec<GuildSound>),
    Failed(String),
}

/// O que está sendo editado na seção das Configurações: uma coisa por vez.
enum Edit {
    /// Um som novo, ainda não enviado.
    Add {
        guild: GuildId,
        name: String,
        pcm: Vec<u8>,
    },
    Rename(SoundId, String),
}

#[derive(Default)]
pub(super) struct Board {
    /// Os quadros já pedidos: o do canal de voz e os abertos nas Configurações.
    lists: HashMap<GuildId, List>,
    /// Onde o painel da chamada abriu.
    pub(super) panel: Option<Point>,
    /// Acabou de tocar um: os botões esperam o intervalo.
    resting: bool,
    /// Quem tocou o quê, e quando.
    played: Option<(String, Instant)>,
    edit: Option<Edit>,
    /// Lendo um arquivo ou esperando o servidor.
    busy: bool,
    /// As cópias que estão descendo; uma lista mais nova recomeça.
    sync: Option<iced::task::Handle>,
}

impl Board {
    /// Quem tocou o último som, por uns segundos.
    pub(super) fn played(&self) -> Option<&str> {
        let (text, at) = self.played.as_ref()?;
        (at.elapsed() < PLAYED_TTL).then_some(text.as_str())
    }

    /// As Configurações abriram, fecharam ou mudaram de aba.
    pub(super) fn close_edit(&mut self) {
        self.edit = None;
    }

    fn name_of(&self, guild: GuildId, sound: SoundId) -> Option<&str> {
        let Some(List::Ready(sounds)) = self.lists.get(&guild) else { return None };
        sounds.iter().find(|s| s.id == sound).map(|s| s.name.as_str())
    }
}

impl Chat {
    pub(super) fn on_board(&mut self, msg: BoardMsg) -> Task<Msg> {
        match msg {
            BoardMsg::Load(guild) => return self.load_board(guild),
            BoardMsg::Listed(guild, Ok(sounds)) => {
                let ids = sounds.iter().map(|s| s.id).collect();
                self.board.lists.insert(guild, List::Ready(sounds));
                // Só quem está na voz vai ouvir: as cópias descem para quem precisa delas.
                if self.call.as_ref().is_some_and(|c| c.guild == Some(guild)) {
                    let sync = soundboard::sync(self.api.clone(), guild, ids);
                    let (sync, handle) = Task::perform(sync, |()| Msg::Done).abortable();
                    self.board.sync = Some(handle.abort_on_drop());
                    return sync;
                }
            }
            BoardMsg::Listed(guild, Err(err)) => {
                log::warn!("quadro de áudios: a lista não veio ({err})");
                self.expired |= err.is_unauthorized();
                if !matches!(self.board.lists.get(&guild), Some(List::Ready(_))) {
                    self.board.lists.insert(guild, List::Failed(err.to_string()));
                }
            }
            BoardMsg::Open => {
                let _ = self.handle(Msg::CloseMenu);
                self.board.panel = Some(self.cursor);
            }
            BoardMsg::Play(guild, sound) => {
                self.board.resting = true;
                let play = self.call(
                    move |api| async move { api.play_guild_sound(guild, sound).await },
                    |res| Msg::Board(BoardMsg::PlaySent(res)),
                );
                // Uma folga: o servidor conta a partir da chegada do pedido, que varia.
                let rest = Duration::from_millis(PLAY_EVERY_SECS * 1000 + 200);
                let rest = Task::perform(async move { tokio::time::sleep(rest).await }, |()| {
                    Msg::Board(BoardMsg::Rested)
                });
                return Task::batch([play, rest]);
            }
            BoardMsg::Rested => self.board.resting = false,
            BoardMsg::PlaySent(Ok(())) | BoardMsg::Ready(_, None) => {}
            BoardMsg::Ready(session, Some(samples)) => {
                if let Some(call) = self.call.as_ref().filter(|c| c.session == session) {
                    call.play_sound(samples);
                }
            }
            BoardMsg::Listen(guild, sound) => {
                return Task::perform(soundboard::fetch(self.api.clone(), guild, sound), |res| {
                    Msg::Board(BoardMsg::Heard(res))
                });
            }
            BoardMsg::Heard(Ok(samples)) => self.preview_sound(samples),
            BoardMsg::Heard(Err(err)) => self.notify(format!("O áudio não abriu ({err}).")),
            BoardMsg::Pick(guild) => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title(format!("Áudio de até {MAX_SECS} segundos"))
                            .add_filter("Áudio", &ringtone::EXTENSIONS)
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    move |path| Msg::Board(BoardMsg::Picked(guild, path)),
                );
            }
            BoardMsg::Picked(_, None) => {}
            BoardMsg::Picked(guild, Some(path)) => {
                self.board.busy = true;
                let name = soundboard::suggested_name(&path);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || chime::prepare(&path, MAX_SECS))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    move |res| Msg::Board(BoardMsg::Prepared(guild, name, res)),
                );
            }
            BoardMsg::Prepared(guild, name, res) => {
                self.board.busy = false;
                match res {
                    Ok(pcm) => {
                        self.board.edit = Some(Edit::Add { guild, name, pcm });
                        return iced::widget::operation::focus(NAME_FIELD);
                    }
                    Err(err) => self.notify(format!("Esse arquivo não serve: {err}.")),
                }
            }
            BoardMsg::DraftName(text) => {
                if let Some(Edit::Add { name, .. }) = &mut self.board.edit {
                    *name = text.chars().take(NAME_MAX).collect();
                }
            }
            BoardMsg::DraftListen => {
                if let Some(Edit::Add { pcm, .. }) = &self.board.edit {
                    let heard = soundboard::convert(pcm);
                    return self.on_board(BoardMsg::Heard(heard));
                }
            }
            BoardMsg::DraftSend => {
                if let Some(Edit::Add { guild, name, pcm }) = &self.board.edit {
                    let (guild, name, pcm) = (*guild, name.clone(), pcm.clone());
                    self.board.busy = true;
                    return self.call(
                        move |api| async move { api.add_guild_sound(guild, &name, pcm).await },
                        |res| Msg::Board(BoardMsg::Added(res)),
                    );
                }
            }
            // A lista muda pelo `GUILD_SOUNDS_UPDATE`, que chega a quem mudou também.
            BoardMsg::Added(Ok(sound)) => {
                self.board.busy = false;
                self.board.edit = None;
                let added = format!("{} está no quadro de áudios", sound.name);
                self.toast = Some((added, Instant::now() + TOAST_TTL));
            }
            BoardMsg::StartRename(sound, name) => {
                self.board.edit = Some(Edit::Rename(sound, name));
                return iced::widget::operation::focus(NAME_FIELD);
            }
            BoardMsg::RenameText(text) => {
                if let Some(Edit::Rename(_, name)) = &mut self.board.edit {
                    *name = text.chars().take(NAME_MAX).collect();
                }
            }
            BoardMsg::Rename(guild) => {
                if let Some(Edit::Rename(sound, name)) = &self.board.edit {
                    let (sound, name) = (*sound, name.clone());
                    self.board.busy = true;
                    return self.call(
                        move |api| async move { api.rename_guild_sound(guild, sound, name).await },
                        |res| Msg::Board(BoardMsg::Renamed(res)),
                    );
                }
            }
            BoardMsg::Renamed(Ok(_)) => {
                self.board.busy = false;
                self.board.edit = None;
            }
            BoardMsg::Cancel => self.board.edit = None,
            BoardMsg::Deleted(Ok(())) => {}
            BoardMsg::Added(Err(err)) | BoardMsg::Renamed(Err(err)) => {
                self.board.busy = false;
                self.report(&err);
            }
            BoardMsg::PlaySent(Err(err)) | BoardMsg::Deleted(Err(err)) => self.report(&err),
        }
        Task::none()
    }

    /// Pede o quadro de `guild`. O que já está na tela fica até a resposta.
    pub(super) fn load_board(&mut self, guild: GuildId) -> Task<Msg> {
        if !matches!(self.board.lists.get(&guild), Some(List::Ready(_))) {
            self.board.lists.insert(guild, List::Loading);
        }
        self.call(
            move |api| async move { api.guild_sounds(guild).await },
            move |res| Msg::Board(BoardMsg::Listed(guild, res)),
        )
    }

    /// O quadro de `guild` mudou: só interessa se ele já foi pedido.
    pub(super) fn board_changed(&mut self, guild: GuildId) -> Task<Msg> {
        if self.board.lists.contains_key(&guild) { self.load_board(guild) } else { Task::none() }
    }

    /// A conexão voltou: os quadros podem ter mudado enquanto ela estava caída.
    pub(super) fn reload_boards(&mut self) -> Task<Msg> {
        let guilds: Vec<GuildId> = self.board.lists.keys().copied().collect();
        Task::batch(guilds.into_iter().map(|guild| self.load_board(guild)))
    }

    /// Você não está mais em `guild`.
    pub(super) fn forget_board(&mut self, guild: GuildId) -> Task<Msg> {
        self.board.lists.remove(&guild);
        self.board.sync = None;
        Task::perform(soundboard::forget(guild), |()| Msg::Done)
    }

    /// `user` tocou `sound` para o canal `channel`. Só toca aqui se este aparelho está nele.
    pub(super) fn sound_played(
        &mut self,
        guild: GuildId,
        channel: ChannelId,
        sound: SoundId,
        user: UserId,
    ) -> Task<Msg> {
        let Some(call) =
            self.call.as_ref().filter(|c| c.guild == Some(guild) && c.channel == channel)
        else {
            return Task::none();
        };
        let session = call.session;
        let who = self.display_name(guild, user);
        let what = self.board.name_of(guild, sound).unwrap_or("um áudio");
        self.board.played = Some((format!("{who} tocou {what}"), Instant::now()));
        let fetch = soundboard::fetch(self.api.clone(), guild, sound);
        let fetch = async move { tokio::time::timeout(PLAY_WITHIN, fetch).await };
        Task::perform(fetch, move |res| {
            let samples = match res {
                Ok(Ok(samples)) => Some(samples),
                Ok(Err(err)) => {
                    log::warn!("quadro de áudios: o som {sound} não tocou ({err})");
                    None
                }
                Err(_) => {
                    log::warn!("quadro de áudios: o som {sound} não chegou a tempo");
                    None
                }
            };
            Msg::Board(BoardMsg::Ready(session, samples))
        })
    }

    /// "Ouvir". Na chamada, vai pela mistura, para a caixa de som não o devolver aos outros.
    fn preview_sound(&self, samples: Samples) {
        match &self.call {
            Some(call) => call.play_sound(samples),
            None => {
                #[allow(clippy::cast_possible_truncation)] // de 0 a 1
                let gain = voice::gain(&self.volumes, BOARD_VOLUME_KEY) as f32;
                let clip = Clip { samples: samples.to_vec(), rate: call_voice::RATE };
                ringtone::play_once(self.prefs.output.clone(), Arc::new(clip), gain);
            }
        }
    }

    pub(super) fn board_volume(&self) -> Element<'_, Msg> {
        let volume = self.volumes.get(BOARD_VOLUME_KEY).copied().unwrap_or(100).min(100);
        row![
            slider(0..=100u16, volume, |v| Msg::Volume(BOARD_VOLUME_KEY.to_owned(), v))
                .step(5u16)
                .on_release(Msg::VolumeSaved),
            text!("{volume}%").size(12).width(40),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into()
    }

    /// O painel da chamada, logo acima do botão que o abriu.
    pub(super) fn board_panel(&self) -> Option<Element<'_, Msg>> {
        let at = self.board.panel?;
        let guild = self.call.as_ref()?.guild?;
        let left =
            (at.x - PANEL_WIDTH / 2.0).clamp(8.0, (self.window.width - PANEL_WIDTH).max(8.0));
        let bottom = (self.window.height - at.y + 32.0).max(8.0);
        let card = container(self.board_body(guild))
            .padding(12)
            .width(PANEL_WIDTH)
            .style(|_| float_style());
        Some(
            container(opaque(card))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(iced::Alignment::End)
                .padding(iced::Padding { top: 8.0, left, bottom, right: 0.0 })
                .into(),
        )
    }

    fn board_body(&self, guild: GuildId) -> Element<'_, Msg> {
        let header = row![
            text("Quadro de áudios").size(14).font(bold()).width(Length::Fill),
            tip(
                button(center(icon(X, 12.0, Some(theme::TEXT))))
                    .width(28)
                    .height(28)
                    .padding(0)
                    .on_press(Msg::CloseMenu)
                    .style(button::text),
                "Fechar",
                tooltip::Position::Top,
            ),
        ]
        .align_y(iced::Alignment::Center);
        let timeout = self.my_timeout(guild);
        let blocked = if let Some(until) = timeout {
            Some(format!("Você está de timeout até {}", until_label(until)))
        } else if self.controls.deafened {
            Some("Ative o som para usar o quadro".to_owned())
        } else if !self.call.as_ref().is_some_and(Call::can_share) {
            Some("Conectando à voz...".to_owned())
        } else {
            None
        };
        let ready = blocked.is_none() && !self.board.resting;
        let mut col = column![header].spacing(8);
        if let Some(why) = blocked {
            col = col.push(text(why).size(12).color(theme::MUTED));
        }
        col = col.push(match self.board_list(guild) {
            Ok([]) => text("Nenhum áudio ainda.").size(13).color(theme::MUTED).into(),
            Ok(sounds) => sound_grid(guild, sounds, ready),
            Err(state) => state,
        });
        col = col.push(
            row![text("Volume para mim").size(12).color(theme::MUTED), self.board_volume()]
                .spacing(12)
                .align_y(iced::Alignment::Center),
        );
        if timeout.is_none() {
            let full = self.board_list(guild).is_ok_and(|s| s.len() >= MAX_SOUNDS);
            col = col.push(
                button(text("Adicionar áudio…").size(13))
                    .padding([6, 12])
                    .on_press_maybe((!full).then_some(Msg::ServerSettings(guild)))
                    .style(theme::secondary_button),
            );
            if full {
                col = col.push(full_notice());
            }
        }
        col.into()
    }

    /// Os sons de `guild` ou, no lugar deles, o que mostrar enquanto não há lista.
    fn board_list(&self, guild: GuildId) -> Result<&[GuildSound], Element<'_, Msg>> {
        match self.board.lists.get(&guild) {
            Some(List::Ready(sounds)) => Ok(sounds),
            Some(List::Loading) | None => {
                Err(text("Carregando os áudios…").size(13).color(theme::MUTED).into())
            }
            Some(List::Failed(err)) => Err(row![
                text!("A lista não carregou: {err}").size(13).width(Length::Fill),
                small_button("Tentar de novo", Some(Msg::Board(BoardMsg::Load(guild)))),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into()),
        }
    }

    /// A seção em Configurações > Servidor.
    pub(super) fn board_settings<'a>(&'a self, guild: &'a Guild) -> Element<'a, Msg> {
        let id = guild.id;
        let sounds = match self.board_list(id) {
            Ok(sounds) => sounds,
            Err(state) => return column![heading("Quadro de áudios"), state].spacing(8).into(),
        };
        let allowed = self.my_timeout(id).is_none();
        let full = sounds.len() >= MAX_SOUNDS;
        let free = allowed && !self.board.busy;
        let mut col = column![
            heading("Quadro de áudios"),
            text!(
                "Sons curtos que qualquer membro toca para todos no canal de voz. De até {MAX_SECS} \
                 segundos, em mp3, wav, ogg, opus ou flac."
            )
            .size(12)
            .color(theme::MUTED),
            row![
                text!("{} de {MAX_SOUNDS}", sounds.len()).size(13).width(Length::Fill),
                button(text("Adicionar áudio…").size(13)).padding([6, 12]).on_press_maybe(
                    (free && !full).then_some(Msg::Board(BoardMsg::Pick(id)))
                ),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(8);
        if full {
            col = col.push(full_notice());
        }
        if let Some(Edit::Add { guild, name, .. }) = &self.board.edit
            && *guild == id
        {
            col = col.push(self.new_sound(name));
        }
        let me = self.me.id;
        let role = self.my_role(id);
        for sound in sounds {
            if let Some(Edit::Rename(renaming, name)) = &self.board.edit
                && *renaming == sound.id
            {
                let save = Msg::Board(BoardMsg::Rename(id));
                col = col.push(
                    row![
                        name_field(name, BoardMsg::RenameText, save.clone()),
                        small_button("Salvar", self.savable(name).then_some(save)),
                        small_button("Cancelar", Some(Msg::Board(BoardMsg::Cancel))),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                );
                continue;
            }
            let by = sound.created_by.map_or_else(
                || "de alguém que saiu".to_owned(),
                |user| format!("de {}", self.display_name(id, user)),
            );
            let mut line = row![
                column![
                    one_line(sound.name.clone(), &sound.name, 14.0, Font::DEFAULT, None),
                    text(by).size(12).color(theme::MUTED).wrapping(text::Wrapping::None),
                ]
                .width(Length::Fill)
                .clip(true),
                small_button("Ouvir", Some(Msg::Board(BoardMsg::Listen(id, sound.id)))),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center);
            if moderation::can_manage_sound(guild, me, role, sound.created_by) {
                let rename = Msg::Board(BoardMsg::StartRename(sound.id, sound.name.clone()));
                let delete = Msg::Ask(Confirm::DeleteSound(id, sound.id));
                line = line
                    .push(small_button("Renomear", free.then_some(rename)))
                    .push(small_button("Apagar", free.then_some(delete)));
            }
            col = col.push(line);
        }
        if sounds.is_empty() {
            col = col.push(text("Nenhum áudio ainda.").size(13).color(theme::MUTED));
        }
        col.into()
    }

    /// O som escolhido, antes de enviar: o nome e como ele soa.
    fn new_sound<'a>(&self, name: &'a str) -> Element<'a, Msg> {
        let send = Msg::Board(BoardMsg::DraftSend);
        container(
            column![
                name_field(name, BoardMsg::DraftName, send.clone()),
                row![
                    small_button("Ouvir", Some(Msg::Board(BoardMsg::DraftListen))),
                    space().width(Length::Fill),
                    small_button("Cancelar", Some(Msg::Board(BoardMsg::Cancel))),
                    button(
                        text(if self.board.busy { "Enviando..." } else { "Adicionar" }).size(13)
                    )
                    .padding([6, 12])
                    .on_press_maybe(self.savable(name).then_some(send)),
                ]
                .spacing(8),
            ]
            .spacing(8),
        )
        .padding(12)
        .style(|_| section_style())
        .into()
    }

    fn savable(&self, name: &str) -> bool {
        !self.board.busy && clean_name(name).is_ok()
    }

    /// O título e o texto da confirmação de apagar `sound`.
    pub(super) fn delete_sound_text(&self, guild: GuildId, sound: SoundId) -> (String, String) {
        let name = self.board.name_of(guild, sound).unwrap_or("este áudio");
        (
            format!("Apagar {name}?"),
            "O áudio sai do quadro para todos. Não dá para desfazer.".to_owned(),
        )
    }

    pub(super) fn delete_sound(&self, guild: GuildId, sound: SoundId) -> Task<Msg> {
        self.call(
            move |api| async move { api.delete_guild_sound(guild, sound).await },
            |res| Msg::Board(BoardMsg::Deleted(res)),
        )
    }
}

/// Um botão por som. Muitos rolam dentro do painel.
fn sound_grid(guild: GuildId, sounds: &[GuildSound], ready: bool) -> Element<'_, Msg> {
    let rows = sounds.chunks(COLUMNS).map(|line| {
        let mut cells = row![].spacing(8);
        for sound in line {
            cells = cells.push(
                button(one_line(sound.name.clone(), &sound.name, 13.0, Font::DEFAULT, None))
                    .width(Length::FillPortion(1))
                    .padding([8, 10])
                    .on_press_maybe(ready.then_some(Msg::Board(BoardMsg::Play(guild, sound.id))))
                    .style(theme::secondary_button),
            );
        }
        for _ in line.len()..COLUMNS {
            cells = cells.push(space().width(Length::FillPortion(1)));
        }
        cells.into()
    });
    container(scrollable(Column::with_children(rows).spacing(8)).spacing(8)).max_height(280).into()
}

fn full_notice<'a>() -> Element<'a, Msg> {
    text!("{MAX_SOUNDS} de {MAX_SOUNDS}: apague um para adicionar outro")
        .size(12)
        .color(theme::MUTED)
        .into()
}

fn name_field<'a>(name: &'a str, edit: fn(String) -> BoardMsg, done: Msg) -> Element<'a, Msg> {
    text_input("Nome do áudio", name)
        .id(NAME_FIELD)
        .on_input(move |text| Msg::Board(edit(text)))
        .on_submit_maybe(clean_name(name).is_ok().then_some(done))
        .padding([8, 12])
        .style(field_style)
        .into()
}

fn small_button(label: &str, msg: Option<Msg>) -> Element<'_, Msg> {
    button(text(label).size(13))
        .padding([6, 12])
        .on_press_maybe(msg)
        .style(theme::secondary_button)
        .into()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    const GUILD: GuildId = GuildId(Uuid::from_u128(1));
    const CHANNEL: ChannelId = ChannelId(Uuid::from_u128(2));
    const HORN: SoundId = SoundId(Uuid::from_u128(3));

    /// Na voz em [`CHANNEL`], com o quadro já lido. As tarefas não rodam: só o estado muda.
    fn chat() -> Chat {
        let me = User {
            id: UserId(Uuid::from_u128(9)),
            username: "ana".into(),
            display_name: "Ana".into(),
        };
        let (mut chat, _) = Chat::new(ApiClient::new("http://localhost:1"), me);
        chat.call = Some(Call::new(Some(GUILD), CHANNEL, 1));
        let _ = chat.on_board(BoardMsg::Listed(GUILD, Ok(vec![horn()])));
        chat
    }

    fn horn() -> GuildSound {
        GuildSound { id: HORN, name: "Buzina".into(), created_by: None }
    }

    #[test]
    fn only_the_channel_of_this_device_plays() {
        let mut chat = chat();
        let ana = chat.me.id;
        let elsewhere = ChannelId(Uuid::from_u128(4));
        assert_eq!(chat.sound_played(GUILD, elsewhere, HORN, ana).units(), 0);
        assert_eq!(chat.board.played(), None, "outro canal");
        assert_eq!(chat.sound_played(GUILD, CHANNEL, HORN, ana).units(), 1);
        assert!(chat.board.played().unwrap().ends_with("tocou Buzina"));
        let _ = chat.sound_played(GUILD, CHANNEL, SoundId(Uuid::from_u128(5)), ana);
        assert!(chat.board.played().unwrap().ends_with("tocou um áudio"), "fora da lista");
        chat.call = None;
        assert_eq!(chat.sound_played(GUILD, CHANNEL, HORN, ana).units(), 0, "fora da voz");
    }

    #[test]
    fn a_failed_reload_keeps_the_list_and_an_unknown_board_is_not_fetched() {
        let mut chat = chat();
        let failed = || Err(Arc::new(ApiError::Status(500)));
        let _ = chat.on_board(BoardMsg::Listed(GUILD, failed()));
        assert_eq!(chat.board_list(GUILD).ok(), Some(&[horn()][..]));

        let other = GuildId(Uuid::from_u128(7));
        assert_eq!(chat.board_changed(other).units(), 0);
        assert_eq!(chat.board_changed(GUILD).units(), 1);
        let _ = chat.on_board(BoardMsg::Listed(other, failed()));
        assert!(matches!(chat.board.lists[&other], List::Failed(_)));
    }

    #[test]
    fn the_buttons_rest_after_a_click_and_a_new_name_stops_at_the_limit() {
        let mut chat = chat();
        let _ = chat.on_board(BoardMsg::Play(GUILD, HORN));
        assert!(chat.board.resting);
        let _ = chat.on_board(BoardMsg::Rested);
        assert!(!chat.board.resting);

        let _ = chat.on_board(BoardMsg::Prepared(GUILD, "Grilo".into(), Ok(vec![0; 4])));
        let _ = chat.on_board(BoardMsg::DraftName("ã".repeat(NAME_MAX + 5)));
        let Some(Edit::Add { name, .. }) = &chat.board.edit else { panic!("sem som novo") };
        assert!(chat.savable(name));
        assert!(!chat.savable("  "));
        let _ = chat.on_board(BoardMsg::DraftSend);
        assert!(chat.board.busy && !chat.savable("Grilo"), "enviando, não envia de novo");
        let _ = chat.on_board(BoardMsg::Added(Err(Arc::new(ApiError::Status(409)))));
        assert!(chat.board.edit.is_some() && !chat.board.busy, "a recusa não perde o arquivo");
    }
}
