//! O player de música de cada canal de voz, em memória: a fila, o que toca e em que ponto.
//!
//! O áudio não passa por aqui. O servidor conta o tempo e avisa os apps, que tocam cada um a sua
//! cópia da faixa ([`proto::music`]). Reiniciou, as filas se perdem; a biblioteca está no banco.
//!
//! Como o hub do WebSocket, só funciona com uma instância do servidor.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use proto::{
    ChannelId, GuildId, MusicPlayer, QueueItem, RoomMusic, ServerEvent, TrackId, UserId, Video,
    music::{MAX_QUEUE, VIDEO_MAX_MS},
};
use rand::seq::SliceRandom;
use tokio::sync::Notify;
use uuid::Uuid;

use crate::{state::AppState, ws::hub::Hub};

/// Quanto uma faixa espera para começar: o tempo de os apps saberem dela e baixarem o começo.
const LEAD_MS: i64 = 500;
/// Até este ponto da faixa, "anterior" vai à de antes; depois dele, volta ao começo da mesma.
const RESTART_AFTER_MS: i64 = 3000;

/// Uma faixa ou um vídeo a pôr na fila.
#[derive(Debug, Clone)]
pub struct NewItem {
    pub track_id: TrackId,
    pub duration_ms: u32,
    pub video: Option<Video>,
}

impl NewItem {
    /// Um vídeo, que dura o máximo até um app contar quanto.
    pub fn video(video: Video) -> Self {
        Self { track_id: TrackId(Uuid::nil()), duration_ms: VIDEO_MAX_MS, video: Some(video) }
    }
}

/// O que um comando fez com o player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Changed,
    /// Nada mudou: ninguém precisa saber.
    Same,
    /// O player acabou.
    Ended,
}

#[derive(Debug)]
pub struct Player {
    items: Vec<QueueItem>,
    /// A posição do item atual em `items`, sempre válida.
    current: usize,
    repeat: bool,
    /// O ponto da faixa em `running_since` ou, pausado, o ponto em que parou.
    base_ms: i64,
    running_since: Option<Instant>,
    next_id: u32,
}

impl Player {
    /// Um player novo, tocando o começo de `new`. `None` se `new` estiver vazia.
    pub fn new(new: &[NewItem], user: UserId, now: Instant) -> Option<Self> {
        let mut player = Self {
            items: Vec::new(),
            current: 0,
            repeat: false,
            base_ms: 0,
            running_since: None,
            next_id: 1,
        };
        player.push(new, user);
        (!player.items.is_empty()).then(|| {
            player.start(0, now);
            player
        })
    }

    fn push(&mut self, new: &[NewItem], user: UserId) {
        for item in new.iter().take(MAX_QUEUE.saturating_sub(self.items.len())) {
            self.items.push(QueueItem {
                id: self.next_id,
                track_id: item.track_id,
                duration_ms: item.duration_ms,
                user_id: user,
                video: item.video.clone(),
            });
            self.next_id += 1;
        }
    }

    /// Põe `new` no fim da fila, até ela encher. Sem o repetir, o que já tocou sai para dar lugar.
    pub fn add(&mut self, new: &[NewItem], user: UserId) -> Outcome {
        if !self.repeat {
            let excess = (self.items.len() + new.len()).saturating_sub(MAX_QUEUE);
            let played = excess.min(self.current);
            self.items.drain(..played);
            self.current -= played;
        }
        let before = self.next_id;
        self.push(new, user);
        if self.next_id == before { Outcome::Same } else { Outcome::Changed }
    }

    /// Toca o item da posição `index`, do começo.
    fn start(&mut self, index: usize, now: Instant) {
        self.current = index;
        self.base_ms = -LEAD_MS;
        self.running_since = Some(now);
    }

    fn duration_ms(&self) -> i64 {
        i64::from(self.items[self.current].duration_ms)
    }

    /// O ponto da faixa em `now`. Negativo: ela ainda não começou.
    fn position_ms(&self, now: Instant) -> i64 {
        let elapsed = self.running_since.map_or(Duration::ZERO, |since| now.duration_since(since));
        let elapsed = i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX);
        self.base_ms.saturating_add(elapsed).min(self.duration_ms())
    }

    /// Quando a faixa atual acaba. `None`: pausado.
    fn ends_at(&self) -> Option<Instant> {
        let left = u64::try_from(self.duration_ms() - self.base_ms).unwrap_or(0);
        Some(self.running_since? + Duration::from_millis(left))
    }

    pub fn play(&mut self, now: Instant) -> Outcome {
        if self.running_since.is_some() {
            return Outcome::Same;
        }
        self.running_since = Some(now);
        Outcome::Changed
    }

    pub fn pause(&mut self, now: Instant) -> Outcome {
        if self.running_since.is_none() {
            return Outcome::Same;
        }
        self.base_ms = self.position_ms(now).max(0);
        self.running_since = None;
        Outcome::Changed
    }

    /// A faixa atual acabou, ou alguém a pulou.
    fn advance(&mut self, now: Instant) -> Outcome {
        if self.current + 1 < self.items.len() {
            self.start(self.current + 1, now);
        } else if self.repeat {
            self.start(0, now);
        } else {
            return Outcome::Ended;
        }
        Outcome::Changed
    }

    fn is_current(&self, item: u32) -> bool {
        self.items[self.current].id == item
    }

    pub fn next(&mut self, item: u32, now: Instant) -> Outcome {
        if self.is_current(item) { self.advance(now) } else { Outcome::Same }
    }

    pub fn previous(&mut self, item: u32, now: Instant) -> Outcome {
        if !self.is_current(item) {
            return Outcome::Same;
        }
        let back = usize::from(self.position_ms(now) <= RESTART_AFTER_MS);
        self.start(self.current.saturating_sub(back), now);
        Outcome::Changed
    }

    fn index_of(&self, item: u32) -> Option<usize> {
        self.items.iter().position(|i| i.id == item)
    }

    pub fn jump(&mut self, item: u32, now: Instant) -> Outcome {
        let Some(index) = self.index_of(item) else { return Outcome::Same };
        self.start(index, now);
        Outcome::Changed
    }

    /// Vai para `position_ms`, sem mudar se toca ou está pausado.
    pub fn seek(&mut self, position_ms: u32, now: Instant) -> Outcome {
        self.base_ms = i64::from(position_ms).min(self.duration_ms());
        self.running_since = self.running_since.map(|_| now);
        Outcome::Changed
    }

    /// Um app contou quanto dura o vídeo `item`. Vale só para o atual, e a maior duração contada:
    /// durante um anúncio, o player pode contar a dele.
    pub fn video_length(&mut self, item: u32, duration_ms: u32) -> Outcome {
        let current = &mut self.items[self.current];
        let known = if current.duration_ms == VIDEO_MAX_MS { 0 } else { current.duration_ms };
        if current.id != item || current.video.is_none() || duration_ms <= known {
            return Outcome::Same;
        }
        current.duration_ms = duration_ms.min(VIDEO_MAX_MS);
        Outcome::Changed
    }

    pub fn remove(&mut self, item: u32, now: Instant) -> Outcome {
        match self.index_of(item) {
            Some(index) => self.remove_at(index, now),
            None => Outcome::Same,
        }
    }

    fn remove_at(&mut self, index: usize, now: Instant) -> Outcome {
        self.items.remove(index);
        if index < self.current {
            self.current -= 1;
            return Outcome::Changed;
        }
        if index > self.current {
            return Outcome::Changed;
        }
        // Era o atual. O seguinte já está no lugar dele, a não ser que fosse o último.
        let next = match index < self.items.len() {
            true => index,
            false if self.repeat && !self.items.is_empty() => 0,
            false => return Outcome::Ended,
        };
        let playing = self.running_since.is_some();
        self.start(next, now);
        if !playing {
            self.pause(now);
        }
        Outcome::Changed
    }

    /// Tira a faixa da fila, todas as vezes em que ela aparece: foi apagada da biblioteca.
    fn remove_track(&mut self, track: TrackId, now: Instant) -> Outcome {
        let mut outcome = Outcome::Same;
        while let Some(index) = self.items.iter().position(|i| i.track_id == track) {
            outcome = self.remove_at(index, now);
            if outcome == Outcome::Ended {
                break;
            }
        }
        outcome
    }

    pub fn shuffle(&mut self) -> Outcome {
        let upcoming = &mut self.items[self.current + 1..];
        if upcoming.len() < 2 {
            return Outcome::Same;
        }
        upcoming.shuffle(&mut rand::rng());
        Outcome::Changed
    }

    pub fn set_repeat(&mut self, on: bool) -> Outcome {
        if std::mem::replace(&mut self.repeat, on) == on { Outcome::Same } else { Outcome::Changed }
    }

    fn snapshot(&self, now: Instant) -> MusicPlayer {
        MusicPlayer {
            items: self.items.clone(),
            current: self.items[self.current].id,
            playing: self.running_since.is_some(),
            position_ms: self.position_ms(now),
            repeat: self.repeat,
        }
    }
}

struct Room {
    guild: GuildId,
    player: Player,
}

/// Os players de todas as salas. Os avisos saem com a trava na mão, para chegarem na ordem em que
/// as mudanças aconteceram.
#[derive(Default)]
pub struct Players {
    rooms: Mutex<HashMap<ChannelId, Room>>,
    /// Acorda o [`run`] quando o fim de alguma faixa pode ter mudado.
    changed: Notify,
}

impl Players {
    /// Aplica `change` ao player de `channel` e avisa o servidor. Sem player, nada acontece.
    pub fn change(
        &self,
        hub: &Hub,
        channel: ChannelId,
        change: impl FnOnce(&mut Player) -> Outcome,
    ) {
        let mut rooms = self.rooms.lock().unwrap();
        let Some(room) = rooms.get_mut(&channel) else { return };
        let outcome = change(&mut room.player);
        settle(&mut rooms, hub, channel, outcome);
        drop(rooms);
        self.changed.notify_one();
    }

    /// Põe `new` na fila de `channel`, criando o player se não há. `false`: a fila está cheia.
    pub fn add(
        &self,
        hub: &Hub,
        guild: GuildId,
        channel: ChannelId,
        user: UserId,
        new: &[NewItem],
    ) -> bool {
        let mut rooms = self.rooms.lock().unwrap();
        let outcome = match rooms.get_mut(&channel) {
            Some(room) => room.player.add(new, user),
            None => match Player::new(new, user, Instant::now()) {
                Some(player) => {
                    rooms.insert(channel, Room { guild, player });
                    Outcome::Changed
                }
                None => Outcome::Same,
            },
        };
        settle(&mut rooms, hub, channel, outcome);
        drop(rooms);
        self.changed.notify_one();
        outcome == Outcome::Changed
    }

    /// `track` foi apagada da biblioteca de `guild`.
    pub fn forget_track(&self, hub: &Hub, guild: GuildId, track: TrackId) {
        let mut rooms = self.rooms.lock().unwrap();
        let channels: Vec<ChannelId> =
            rooms.iter().filter(|(_, r)| r.guild == guild).map(|(id, _)| *id).collect();
        for channel in channels {
            let Some(room) = rooms.get_mut(&channel) else { continue };
            let outcome = room.player.remove_track(track, Instant::now());
            settle(&mut rooms, hub, channel, outcome);
        }
        drop(rooms);
        self.changed.notify_one();
    }

    /// O canal foi apagado.
    pub fn clear_channel(&self, channel: ChannelId) {
        self.rooms.lock().unwrap().remove(&channel);
    }

    /// O servidor foi apagado.
    pub fn clear_guild(&self, guild: GuildId) {
        self.rooms.lock().unwrap().retain(|_, room| room.guild != guild);
    }

    /// Os players de `guild`, para quem acabou de chegar.
    pub fn guild(&self, guild: GuildId) -> Vec<RoomMusic> {
        let now = Instant::now();
        let rooms = self.rooms.lock().unwrap();
        rooms
            .iter()
            .filter(|(_, room)| room.guild == guild)
            .map(|(id, room)| RoomMusic {
                channel_id: *id,
                player: Some(room.player.snapshot(now)),
            })
            .collect()
    }

    /// Passa à próxima faixa nas salas em que a atual acabou até `now`. Numa sala vazia, o player
    /// acaba. Devolve quando a próxima faixa acaba.
    fn tick(
        &self,
        hub: &Hub,
        now: Instant,
        occupied: impl Fn(ChannelId) -> bool,
    ) -> Option<Instant> {
        let mut rooms = self.rooms.lock().unwrap();
        let due: Vec<ChannelId> = rooms
            .iter()
            .filter(|(_, room)| room.player.ends_at().is_some_and(|at| at <= now))
            .map(|(id, _)| *id)
            .collect();
        for channel in due {
            let Some(room) = rooms.get_mut(&channel) else { continue };
            let outcome = if occupied(channel) { room.player.advance(now) } else { Outcome::Ended };
            settle(&mut rooms, hub, channel, outcome);
        }
        rooms.values().filter_map(|room| room.player.ends_at()).min()
    }
}

/// Tira o player que acabou e conta aos apps o que mudou.
fn settle(rooms: &mut HashMap<ChannelId, Room>, hub: &Hub, channel: ChannelId, outcome: Outcome) {
    let (guild, player) = match outcome {
        Outcome::Same => return,
        Outcome::Changed => match rooms.get(&channel) {
            Some(room) => (room.guild, Some(room.player.snapshot(Instant::now()))),
            None => return,
        },
        Outcome::Ended => match rooms.remove(&channel) {
            Some(room) => (room.guild, None),
            None => return,
        },
    };
    let room = RoomMusic { channel_id: channel, player };
    hub.publish(guild, &ServerEvent::MusicUpdate { guild_id: guild, room }, None);
}

/// Faz as filas andarem, enquanto o servidor estiver no ar.
pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        loop {
            // Antes de olhar o relógio: uma mudança que chegue no meio não se perde.
            let changed = state.players.changed.notified();
            let next = state
                .players
                .tick(&state.hub, Instant::now(), |channel| state.voice_states.occupied(channel));
            let next = async {
                match next {
                    Some(at) => tokio::time::sleep_until(at.into()).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! { () = changed => {}, () = next => {} }
        }
    });
}

#[cfg(test)]
#[path = "music_tests.rs"]
mod tests;
