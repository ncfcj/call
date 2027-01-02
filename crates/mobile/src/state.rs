//! O estado do app e as regras dele. Sem rede e sem relógio: quem chama passa a hora, e recebe
//! de volta o que precisa buscar ([`Effect`]).

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

use call_core::{
    CallClocks, MayChange, MessageLog, ReadMarks, Typing, VoiceControls, ui, unread_count,
};
use chrono::{DateTime, Duration, Utc};
use proto::{
    AvatarId, Channel, ChannelId, ChannelKind, ClientEvent, Dm, Guild, GuildId, ImageId, Member,
    Message, MessageId, MessageImage, MessageKind, PresenceStatus, ReadState, Relation,
    Relationship, Role, ServerEvent, User, UserId, VoiceState,
    image::MAX_IMAGES,
    message::{MESSAGES_PAGE_DEFAULT, MESSAGES_PAGE_MAX},
};
use serde::{Deserialize, Serialize};

use crate::{
    call::{Call, Private},
    view::{
        Card, Chat, ChatImage, ChatLink, ChatMessage, Connection, Conversation, Delivery,
        Friendship, GuildItem, GuildMember, GuildPage, Home, Kind, Person, TextChannel,
        VoiceChannel,
    },
};

/// O que uma mudança pede para fazer fora daqui.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Receber os eventos deste servidor.
    Subscribe(GuildId),
    Guilds,
    Channels(GuildId),
    Members(GuildId),
    Friends,
    Dms,
    /// Até onde você leu cada conversa. Depois de [`Effect::Dms`].
    Reads,
    /// Contar aos outros aparelhos que você leu até aqui.
    Read(ChannelId, MessageId),
    /// A página mais recente de uma conversa.
    Latest(ChannelId),
    /// O que chegou depois desta mensagem.
    After(ChannelId, MessageId),
    /// As mais recentes, no lugar das que já estão no celular: traz o que foi editado e apagado. Leva
    /// a última que havia.
    Refresh(ChannelId, Option<MessageId>),
    /// Um aviso curto para a pessoa.
    Notice(String),
    /// Mandar este evento ao servidor.
    Tell(ClientEvent),
    /// Entrar na sala do canal, depois de `wait`, se a tentativa ainda valer.
    Join {
        channel: ChannelId,
        attempt: u64,
        wait: std::time::Duration,
    },
    CloseRoom,
    /// O microfone, o som ou os volumes mudaram ([`State::tuning`]).
    Tune,
    PlaceCall(ChannelId),
    AcceptCall(ChannelId),
    DeclineCall(ChannelId),
    EndCall(ChannelId),
    /// Chamar [`State::ring_out`] depois de [`crate::call::RING_OUT`].
    RingOut {
        ring: u64,
    },
    /// Chamar [`State::give_up`] depois de [`crate::call::GIVE_UP`].
    GiveUp {
        since: DateTime<Utc>,
    },
}

/// Qual página de mensagens chegou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Latest,
    Older,
    After,
    /// A resposta de [`Effect::Refresh`], com a mesma última mensagem.
    Refresh(Option<MessageId>),
}

/// Uma mensagem que ainda não saiu do celular.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outgoing {
    pub id: u64,
    pub channel: ChannelId,
    pub text: String,
    pub at: DateTime<Utc>,
    pub failed: bool,
    /// Guardadas no celular ([`crate::attached`]). Ausente num arquivo da 0.4.1.
    #[serde(default)]
    pub images: Vec<MessageImage>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub me: Option<User>,
    pub connection: Option<Connection>,
    pub guilds: Vec<Guild>,
    pub channels: HashMap<GuildId, Vec<Channel>>,
    pub members: HashMap<GuildId, Vec<Member>>,
    pub friends: Vec<Relationship>,
    pub dms: Vec<Dm>,
    pub logs: HashMap<ChannelId, MessageLog>,
    /// As conversas em que algo pode ter sido editado ou apagado sem conexão. Atualizam ao abrir:
    /// atualizar todas a cada volta ao app gastaria os dados móveis.
    pub(crate) stale: HashSet<ChannelId>,
    /// Até onde você leu cada canal e conversa privada.
    pub marks: ReadMarks,
    pub drafts: HashMap<ChannelId, String>,
    pub outbox: Vec<Outgoing>,
    /// As imagens escolhidas para a próxima mensagem de cada conversa.
    pub attached: HashMap<ChannelId, Vec<MessageImage>>,
    /// Já soube uma vez, neste celular, até onde você leu.
    pub synced: bool,
    pub(crate) online: HashMap<GuildId, HashSet<UserId>>,
    pub(crate) voice: HashMap<GuildId, HashMap<UserId, VoiceState>>,
    pub(crate) typing: Typing,
    /// Em qual conversa, e quando, você avisou que está digitando.
    pub(crate) told_typing: Option<(ChannelId, DateTime<Utc>)>,
    /// A conversa na tela, com o app na frente.
    pub(crate) open: Option<ChannelId>,
    pub(crate) call: Option<Call>,
    pub(crate) private: Option<Private>,
    pub(crate) controls: VoiceControls,
    /// O volume da voz de cada um para você; quem não está aqui, 100.
    pub volumes: HashMap<UserId, u32>,
    /// Idem, o do som da tela de cada um.
    pub screen_volumes: HashMap<UserId, u32>,
    pub(crate) clocks: CallClocks,
    /// Uma ligação da operadora tomou o lugar da chamada.
    pub(crate) held: bool,
    /// Você ligou a sua câmera nesta chamada.
    pub(crate) camera: bool,
    /// O app não está na tela.
    pub(crate) away: bool,
    /// O celular está sem rede nenhuma.
    pub(crate) offline: bool,
    /// O número da última entrada numa sala, ou do último toque.
    pub(crate) attempts: u64,
    /// O eco e o ruído saem pelo Call, e não pelo aparelho.
    pub own_cleaning: bool,
    /// Telas e câmeras abrem nos dados móveis sem perguntar.
    pub video_on_mobile: bool,
}

impl State {
    pub fn my_id(&self) -> Option<UserId> {
        self.me.as_ref().map(|me| me.id)
    }

    fn is_me(&self, user: UserId) -> bool {
        self.my_id() == Some(user)
    }

    // --- Conexão ----------------------------------------------------------------------------

    /// Conectou (ou voltou): o que buscar para recuperar o que passou nesse meio-tempo.
    pub fn connected(&mut self) -> Vec<Effect> {
        self.connection = Some(Connection::Online);
        // O servidor repete o toque que ainda vale logo depois do `HELLO`.
        self.private.take_if(|p| p.waits_answer());
        let mut effects = vec![Effect::Guilds, Effect::Friends, Effect::Dms];
        effects.extend(self.tell_voice());
        effects.extend(self.guilds.iter().map(|g| Effect::Subscribe(g.id)));
        self.stale = self.logs.keys().copied().collect();
        let open = self.open.and_then(|channel| self.refresh(channel));
        effects.extend(self.stale.iter().map(|&channel| match self.logs[&channel].newest_id() {
            Some(newest) => Effect::After(channel, newest),
            None => Effect::Latest(channel),
        }));
        effects.extend(open);
        effects.extend(self.members.keys().map(|&guild| Effect::Members(guild)));
        effects.extend(self.channels.keys().map(|&guild| Effect::Channels(guild)));
        effects
    }

    /// Busca de novo as mensagens que já estão no celular.
    fn refresh(&mut self, channel: ChannelId) -> Option<Effect> {
        self.stale.remove(&channel);
        self.logs.get(&channel).map(|log| Effect::Refresh(channel, log.newest_id()))
    }

    /// Sem conexão, não dá para saber quem está online nem digitando.
    pub fn disconnected(&mut self, connection: Connection) {
        self.connection = Some(connection);
        self.online.clear();
        self.voice.clear();
        self.typing = Typing::default();
        for friend in &mut self.friends {
            friend.online = false;
        }
    }

    pub fn apply(&mut self, event: ServerEvent, now: DateTime<Utc>) -> Vec<Effect> {
        match event {
            ServerEvent::Hello { message_ttl_days, .. } => {
                if let Some(days) = message_ttl_days {
                    let limit = now - Duration::days(days.into());
                    for log in self.logs.values_mut() {
                        log.forget_before(limit);
                    }
                }
            }
            ServerEvent::Subscribed { guild_id, online, voice, .. } => {
                self.online.insert(guild_id, online.into_iter().collect());
                self.voice.insert(guild_id, voice.iter().map(|v| (v.user_id, *v)).collect());
                for state in &voice {
                    self.hear_call_time(state, now);
                }
            }
            ServerEvent::VoiceStateUpdate(state) => {
                let room = self.voice.entry(state.guild_id).or_default();
                match state.channel_id {
                    Some(_) => room.insert(state.user_id, state),
                    None => room.remove(&state.user_id),
                };
                self.hear_call_time(&state, now);
                if state.channel_id.is_some() {
                    return self.ensure_member(state.guild_id, state.user_id);
                }
            }
            ServerEvent::PresenceUpdate { guild_id, user_id, status } => {
                let online = self.online.entry(guild_id).or_default();
                match status {
                    PresenceStatus::Online => online.insert(user_id),
                    PresenceStatus::Offline => online.remove(&user_id),
                };
                return self.ensure_member(guild_id, user_id);
            }
            ServerEvent::MessageCreate(message) => return self.message(message),
            ServerEvent::MessageUpdate(message) => self.edited(message),
            ServerEvent::MessageDelete { channel_id, message_id } => {
                return self.deleted(channel_id, message_id);
            }
            ServerEvent::ReadUpdate { channel_id, message_id } => {
                self.marks.told_elsewhere(channel_id, message_id);
            }
            ServerEvent::TypingStart { channel_id, user_id, .. }
            | ServerEvent::DmTyping { channel_id, user_id } => {
                self.typing.start(channel_id, user_id, millis(now));
            }
            ServerEvent::GuildMemberUpdate { guild_id, user_id, role, timeout_until } => {
                if let Some(member) = self
                    .members
                    .get_mut(&guild_id)
                    .and_then(|list| list.iter_mut().find(|m| m.user.id == user_id))
                {
                    member.role = role;
                    member.timeout_until = timeout_until;
                }
                // O cargo muda o que você pode em cada canal.
                if self.is_me(user_id) {
                    return vec![Effect::Channels(guild_id)];
                }
            }
            ServerEvent::GuildMemberAdd { guild_id, member } => {
                if let Some(list) = self.members.get_mut(&guild_id) {
                    list.retain(|m| m.user.id != member.user.id);
                    list.push(member);
                }
            }
            ServerEvent::GuildMemberRemove { guild_id, user_id } => {
                if self.is_me(user_id) {
                    return self.lost_guild(guild_id, |name| {
                        format!("Você não está mais no grupo {name}.")
                    });
                }
                if let Some(list) = self.members.get_mut(&guild_id) {
                    list.retain(|m| m.user.id != user_id);
                }
            }
            ServerEvent::ChannelPermissionsUpdate { guild_id, .. } => {
                return vec![Effect::Channels(guild_id)];
            }
            ServerEvent::GuildUpdate(guild) => return self.guild_updated(guild),
            ServerEvent::GuildDelete { guild_id } => {
                return self.lost_guild(guild_id, |name| {
                    format!("O grupo {name} foi excluído pelo dono.")
                });
            }
            ServerEvent::FriendUpdate(relationship) => self.relate(relationship),
            ServerEvent::FriendPresence { user_id, status } => {
                if let Some(friend) = self.friends.iter_mut().find(|f| f.user.id == user_id) {
                    friend.online = status == PresenceStatus::Online;
                }
            }
            ServerEvent::CallRing { channel_id, caller } => {
                return self.on_ring(channel_id, caller, now);
            }
            ServerEvent::CallAccepted { channel_id } => return self.on_accepted(channel_id, now),
            ServerEvent::CallEnded { channel_id, reason } => {
                return self.on_ended(channel_id, reason);
            }
            ServerEvent::UserUpdate(user) => self.update_user(&user),
            // O quadro de áudios e a música ainda não têm tela no Android. O servidor recusar um
            // evento não muda a tela.
            ServerEvent::Flashbang { .. }
            | ServerEvent::SoundPlay { .. }
            | ServerEvent::GuildSoundsUpdate { .. }
            | ServerEvent::MusicUpdate { .. }
            | ServerEvent::GuildMusicUpdate { .. }
            | ServerEvent::HeartbeatAck
            | ServerEvent::Error { .. } => {}
        }
        Vec::new()
    }

    /// Mensagem que acabou de ser criada, sua (por qualquer aparelho) ou de outra pessoa.
    fn message(&mut self, message: Message) -> Vec<Effect> {
        let channel = message.channel_id;
        let author = message.author.as_ref().map(|a| a.id);
        let mine = author.is_some_and(|a| self.is_me(a));
        let mut effects = Vec::new();
        if let Some(author) = author {
            self.typing.stop(channel, author);
        }
        if let Some(dm) = self.dms.iter_mut().find(|d| d.channel_id == channel) {
            dm.last_message_id = dm.last_message_id.max(Some(message.id));
            if !self.logs.contains_key(&channel) {
                // A página traz esta e as outras não lidas.
                effects.push(Effect::Latest(channel));
            }
        } else if let Some(guild) = self.guild_of(channel) {
            if let Some(author) = author {
                effects = self.ensure_member(guild, author);
            }
            if self.open == Some(channel) && !self.logs.contains_key(&channel) {
                // A primeira página pode ter saído do servidor antes desta mensagem.
                effects.push(Effect::Latest(channel));
            }
        } else {
            // Uma conversa que o amigo acabou de abrir com você.
            effects.push(Effect::Dms);
        }
        if !mine {
            self.marks.arrived(channel, message.id);
        }
        self.merge(channel, vec![message]);
        self.settle();
        effects
    }

    /// O texto de uma mensagem mudou.
    pub fn edited(&mut self, message: Message) {
        if let Some(log) = self.logs.get_mut(&message.channel_id) {
            log.update(message);
        }
    }

    /// Uma mensagem foi apagada. Se era a última, só o servidor sabe qual passou a ser.
    pub fn deleted(&mut self, channel: ChannelId, message: MessageId) -> Vec<Effect> {
        if let Some(log) = self.logs.get_mut(&channel) {
            log.remove(message);
        }
        let unread = self.marks.retract(channel, message);
        if self.dms.iter().any(|d| d.last_message_id == Some(message)) {
            // As conversas trazem junto até onde você leu.
            vec![Effect::Dms]
        } else if unread {
            vec![Effect::Reads]
        } else {
            Vec::new()
        }
    }

    // --- Pessoas ----------------------------------------------------------------------------

    /// Alguém mudou de foto ou de status: vale em todas as listas.
    pub fn update_user(&mut self, user: &User) {
        let lists = (self.me.iter_mut())
            .chain(self.friends.iter_mut().map(|f| &mut f.user))
            .chain(self.members.values_mut().flatten().map(|m| &mut m.user))
            .chain(self.dms.iter_mut().map(|d| &mut d.user))
            .chain(self.private.iter_mut().map(|p| &mut p.peer));
        for known in lists.filter(|known| known.id == user.id) {
            known.clone_from(user);
        }
        for log in self.logs.values_mut() {
            log.update_author(user);
        }
    }

    /// Alguém como está agora. O autor de uma mensagem fica de fora: ele vem como era quando a
    /// página chegou.
    pub(crate) fn user(&self, id: UserId) -> Option<&User> {
        (self.me.iter())
            .chain(self.friends.iter().map(|f| &f.user))
            .chain(self.members.values().flatten().map(|m| &m.user))
            .chain(self.dms.iter().map(|d| &d.user))
            .find(|user| user.id == id)
    }

    fn connected_now(&self) -> bool {
        self.connection == Some(Connection::Online)
    }

    /// O cartão de alguém que já apareceu em alguma tela, aberto no grupo `guild` ou fora de um.
    pub fn card(&self, id: UserId, guild: Option<GuildId>) -> Option<Card> {
        let author = || {
            let messages = self.logs.values().flat_map(MessageLog::messages);
            messages.filter_map(|m| m.author.as_ref()).find(|a| a.id == id)
        };
        let user = self.user(id).or_else(author)?;
        let friendship = self.friendship(id);
        let in_a_guild = self.members.values().flatten().any(|m| m.user.id == id);
        let online = if friendship == Friendship::Myself {
            self.connected_now()
        } else {
            self.friend_online(id) || self.online.values().any(|people| people.contains(&id))
        };
        Some(Card {
            person: person(user, online),
            seen: in_a_guild || matches!(friendship, Friendship::Myself | Friendship::Friend),
            role: guild.and_then(|g| self.member(g, id)).and_then(role_name),
            friendship,
        })
    }

    fn friendship(&self, user: UserId) -> Friendship {
        if self.is_me(user) {
            return Friendship::Myself;
        }
        match self.relation(user) {
            Relation::Friend => Friendship::Friend,
            Relation::Incoming => Friendship::Incoming,
            Relation::Outgoing => Friendship::Outgoing,
            Relation::None => Friendship::Stranger,
        }
    }

    // --- Mensagens --------------------------------------------------------------------------

    /// Junta mensagens numa conversa já carregada.
    fn merge(&mut self, channel: ChannelId, messages: Vec<Message>) {
        self.confirm_sent(channel, &messages);
        if let Some(log) = self.logs.get_mut(&channel) {
            log.merge(messages);
        }
    }

    /// As suas que ainda constavam como não enviadas saem da fila: a resposta do servidor pode ter
    /// se perdido no caminho.
    fn confirm_sent(&mut self, channel: ChannelId, messages: &[Message]) {
        let Some(log) = self.logs.get(&channel) else { return };
        let me = self.me.as_ref().map(|me| me.id);
        for message in messages {
            let mine = message.author.as_ref().map(|a| a.id) == me;
            if mine
                && Some(message.id) > log.newest_id()
                && let Some(i) = self.outbox.iter().position(|o| {
                    o.channel == channel
                        && o.text == message.text()
                        && o.images.len() == message.images.len()
                })
            {
                self.outbox.remove(i);
            }
        }
    }

    pub fn page(&mut self, channel: ChannelId, page: Page, messages: Vec<Message>) -> Vec<Effect> {
        let count = messages.len();
        let mut effects = Vec::new();
        match page {
            Page::Latest => {
                let loaded = self.logs.contains_key(&channel);
                if loaded {
                    // Uma mensagem nova chegou durante a busca.
                    self.merge(channel, messages);
                } else {
                    let log = MessageLog::from_latest(messages, count == PAGE);
                    self.logs.insert(channel, log);
                }
            }
            Page::Older => {
                if let Some(log) = self.logs.get_mut(&channel) {
                    log.merge_older(messages, count == PAGE);
                }
            }
            Page::Refresh(newest) => {
                self.confirm_sent(channel, &messages);
                if let Some(log) = self.logs.get_mut(&channel) {
                    log.refresh(messages, count == MESSAGES_PAGE_MAX as usize, newest);
                }
            }
            Page::After => {
                let me = self.my_id();
                let others = messages.iter().filter(|m| m.author.as_ref().map(|a| a.id) != me);
                if let Some(newest) = others.map(|m| m.id).max() {
                    self.marks.arrived(channel, newest);
                }
                self.merge(channel, messages);
                if count == MESSAGES_PAGE_MAX as usize
                    && let Some(newest) = self.logs.get(&channel).and_then(MessageLog::newest_id)
                {
                    effects.push(Effect::After(channel, newest));
                }
            }
        }
        self.settle();
        effects
    }

    /// A conversa na tela (`None` ao sair dela, ou com o app atrás de outro).
    pub fn open(&mut self, channel: Option<ChannelId>) -> Vec<Effect> {
        self.open = channel;
        self.settle();
        let Some(channel) = channel else { return Vec::new() };
        if !self.logs.contains_key(&channel) {
            vec![Effect::Latest(channel)]
        } else if self.stale.contains(&channel) {
            self.refresh(channel).into_iter().collect()
        } else {
            Vec::new()
        }
    }

    /// O que está na tela fica lido.
    fn settle(&mut self) {
        let Some(open) = self.open else { return };
        let newest = self.logs.get(&open).and_then(MessageLog::newest_id);
        self.marks.saw(open, newest);
    }

    /// Guarda o rascunho. Devolve se é hora de dizer aos outros que você está digitando.
    pub fn draft(&mut self, channel: ChannelId, text: String, now: DateTime<Utc>) -> bool {
        if text.is_empty() {
            self.drafts.remove(&channel);
            return false;
        }
        self.drafts.insert(channel, text);
        let told = self
            .told_typing
            .is_some_and(|(c, at)| c == channel && millis(now) - millis(at) < Typing::TTL_MS);
        if !told {
            self.told_typing = Some((channel, now));
        }
        !told
    }

    /// Quantas imagens ainda cabem na próxima mensagem.
    pub fn room(&self, channel: ChannelId) -> usize {
        MAX_IMAGES.saturating_sub(self.attached_to(channel).len())
    }

    pub fn attached_to(&self, channel: ChannelId) -> &[MessageImage] {
        self.attached.get(&channel).map(Vec::as_slice).unwrap_or_default()
    }

    /// Põe a imagem na próxima mensagem. `false` se não cabe mais nenhuma.
    pub fn attach(&mut self, channel: ChannelId, image: MessageImage) -> bool {
        let fits = self.room(channel) > 0;
        if fits {
            self.attached.entry(channel).or_default().push(image);
        }
        fits
    }

    pub fn detach(&mut self, channel: ChannelId, image: ImageId) {
        if let Some(images) = self.attached.get_mut(&channel) {
            images.retain(|i| i.id != image);
        }
    }

    /// As imagens que ainda não saíram do celular.
    pub fn unsent_images(&self) -> HashSet<ImageId> {
        let waiting = self.attached.values().flatten();
        waiting.chain(self.outbox.iter().flat_map(|o| &o.images)).map(|i| i.id).collect()
    }

    /// Põe a mensagem na fila de envio, no lugar do rascunho e com as imagens dele.
    pub fn enqueue(&mut self, channel: ChannelId, text: String, now: DateTime<Utc>) -> Outgoing {
        self.drafts.remove(&channel);
        self.told_typing = None;
        let id = self.outbox.iter().map(|o| o.id).max().map_or(1, |id| id + 1);
        let images = self.attached.remove(&channel).unwrap_or_default();
        let outgoing = Outgoing { id, channel, text, at: now, failed: false, images };
        self.outbox.push(outgoing.clone());
        outgoing
    }

    /// Tenta de novo uma que falhou.
    pub fn retry(&mut self, id: u64) -> Option<Outgoing> {
        let outgoing = self.outbox.iter_mut().find(|o| o.id == id && o.failed)?;
        outgoing.failed = false;
        Some(outgoing.clone())
    }

    /// Desiste de uma que falhou.
    pub fn discard(&mut self, id: u64) {
        self.outbox.retain(|o| o.id != id || !o.failed);
    }

    pub fn sent(&mut self, id: u64, message: Message) {
        let channel = message.channel_id;
        // Sai pelo id antes: outra igual na fila é outra mensagem.
        self.outbox.retain(|o| o.id != id);
        if let Some(dm) = self.dms.iter_mut().find(|d| d.channel_id == channel) {
            dm.last_message_id = dm.last_message_id.max(Some(message.id));
        }
        // Enviada antes de a primeira página chegar, ela começa a conversa, e o que vem antes se
        // busca a partir dela.
        self.logs
            .entry(channel)
            .or_insert_with(|| MessageLog::from_latest(Vec::new(), true))
            .merge([message]);
        self.settle();
    }

    pub fn failed(&mut self, id: u64) {
        if let Some(outgoing) = self.outbox.iter_mut().find(|o| o.id == id) {
            outgoing.failed = true;
        }
    }

    // --- Amigos e conversas privadas --------------------------------------------------------

    /// A sua relação com alguém mudou.
    pub fn relate(&mut self, relationship: Relationship) {
        self.friends.retain(|f| f.user.id != relationship.user.id);
        if relationship.relation != Relation::None {
            self.friends.push(relationship);
        }
    }

    fn relation(&self, user: UserId) -> Relation {
        self.friends.iter().find(|f| f.user.id == user).map_or(Relation::None, |f| f.relation)
    }

    /// As conversas do servidor. Busca as mensagens das que ainda não estão no celular, e até
    /// onde você leu cada uma.
    pub fn set_dms(&mut self, dms: Vec<Dm>) -> Vec<Effect> {
        let mut effects = Vec::new();
        for dm in &dms {
            match self.logs.get(&dm.channel_id).map(MessageLog::newest_id) {
                None if dm.last_message_id.is_some() => {
                    effects.push(Effect::Latest(dm.channel_id));
                }
                // A última que o celular tem foi apagada: a lista mostraria ela ainda.
                Some(newest) if newest > dm.last_message_id => {
                    effects.extend(self.refresh(dm.channel_id));
                }
                _ => {}
            }
        }
        self.dms = dms;
        effects.push(Effect::Reads);
        effects
    }

    /// Até onde você leu, segundo o servidor. `None` se ele é antigo e não guarda isso.
    pub fn set_reads(&mut self, reads: Option<&[ReadState]>) {
        if let Some(reads) = reads {
            self.marks.sync(reads);
        }
        if !self.synced {
            // Celular novo na conta: numa conversa que nenhum aparelho marcou, o que já existia
            // não é novidade.
            self.synced = true;
            for dm in &self.dms {
                if let Some(last) = dm.last_message_id
                    && self.marks.last_read(dm.channel_id).is_none()
                {
                    self.marks.saw(dm.channel_id, Some(last));
                }
            }
        }
        self.settle();
    }

    /// Uma conversa que você acabou de abrir.
    pub fn add_dm(&mut self, dm: Dm) {
        if !self.is_dm(dm.channel_id) {
            self.dms.push(dm);
        }
    }

    fn is_dm(&self, channel: ChannelId) -> bool {
        self.dms.iter().any(|d| d.channel_id == channel)
    }

    // --- Servidores -------------------------------------------------------------------------

    pub(crate) fn guild_of(&self, channel: ChannelId) -> Option<GuildId> {
        self.channels
            .iter()
            .find(|(_, list)| list.iter().any(|c| c.id == channel))
            .map(|(guild, _)| *guild)
    }

    pub(crate) fn channel(&self, id: ChannelId) -> Option<&Channel> {
        self.channels.values().flatten().find(|c| c.id == id)
    }

    fn member(&self, guild: GuildId, user: UserId) -> Option<&Member> {
        self.members.get(&guild)?.iter().find(|m| m.user.id == user)
    }

    /// Recarrega os membros se `user` entrou depois que a lista foi carregada.
    fn ensure_member(&self, guild: GuildId, user: UserId) -> Vec<Effect> {
        if self.members.contains_key(&guild) && self.member(guild, user).is_none() {
            vec![Effect::Members(guild)]
        } else {
            Vec::new()
        }
    }

    /// A lista de servidores. Os canais de cada um dizem de onde é cada mensagem que chega.
    pub fn set_guilds(&mut self, guilds: Vec<Guild>) -> Vec<Effect> {
        let gone: Vec<_> = self
            .guilds
            .iter()
            .map(|g| g.id)
            .filter(|id| !guilds.iter().any(|g| g.id == *id))
            .collect();
        for guild in gone {
            self.forget_guild(guild);
        }
        let mut effects: Vec<_> = guilds
            .iter()
            .filter(|new| !self.guilds.iter().any(|g| g.id == new.id))
            .map(|g| Effect::Subscribe(g.id))
            .collect();
        self.guilds = guilds;
        effects.extend(
            self.guilds
                .iter()
                .filter(|g| !self.channels.contains_key(&g.id))
                .map(|g| Effect::Channels(g.id)),
        );
        effects
    }

    fn guild_updated(&mut self, guild: Guild) -> Vec<Effect> {
        let Some(old) = self.guilds.iter_mut().find(|g| g.id == guild.id) else {
            return Vec::new();
        };
        let new_owner = old.owner_id != guild.owner_id;
        let id = guild.id;
        *old = guild;
        // Com dono novo, os cargos e o que cada um pode nos canais mudam também.
        if new_owner { vec![Effect::Members(id), Effect::Channels(id)] } else { Vec::new() }
    }

    /// Avisa só se o servidor ainda estava na lista: quem sai pelo botão já o tirou.
    fn lost_guild(&mut self, id: GuildId, notice: impl Fn(&str) -> String) -> Vec<Effect> {
        let Some(guild) = self.guilds.iter().find(|g| g.id == id) else { return Vec::new() };
        let notice = notice(&guild.name);
        self.forget_guild(id);
        vec![Effect::Notice(notice)]
    }

    pub fn forget_guild(&mut self, guild: GuildId) {
        self.guilds.retain(|g| g.id != guild);
        for channel in self.channels.remove(&guild).unwrap_or_default() {
            self.logs.remove(&channel.id);
            self.marks.forget(channel.id);
            self.drafts.remove(&channel.id);
            self.attached.remove(&channel.id);
            self.outbox.retain(|o| o.channel != channel.id);
        }
        self.members.remove(&guild);
        self.online.remove(&guild);
        self.voice.remove(&guild);
    }

    // --- Retratos ---------------------------------------------------------------------------

    fn unread_in(&self, dm: &Dm) -> u32 {
        let (Some(me), Some(log)) = (self.my_id(), self.logs.get(&dm.channel_id)) else {
            return 0;
        };
        if !self.synced {
            return 0;
        }
        let read = self.marks.last_read(dm.channel_id);
        u32::try_from(unread_count(log.messages(), read, me)).unwrap_or(u32::MAX)
    }

    fn friend_online(&self, user: UserId) -> bool {
        self.friends.iter().any(|f| f.user.id == user && f.online)
    }

    pub fn home(&self) -> Option<Home> {
        let me = self.me.as_ref()?;
        let by = |relation: Relation| {
            let mut people: Vec<_> = self
                .friends
                .iter()
                .filter(|f| f.relation == relation)
                .map(|f| person(&f.user, f.online))
                .collect();
            sort_people(&mut people, |p| p);
            people
        };
        let mut dms: Vec<&Dm> = self
            .dms
            .iter()
            // Uma conversa vazia só aparece depois da primeira mensagem.
            .filter(|d| d.last_message_id.is_some())
            .collect();
        dms.sort_by_key(|d| Reverse(d.last_message_id));
        let conversations: Vec<_> = dms.into_iter().map(|d| self.conversation(d)).collect();
        let incoming = by(Relation::Incoming);
        let pending = conversations.iter().map(|c| c.unread).sum::<u32>()
            + u32::try_from(incoming.len()).unwrap_or(u32::MAX);
        Some(Home {
            me: person(me, self.connected_now()),
            connection: self.connection.unwrap_or(Connection::Connecting),
            conversations,
            friends: by(Relation::Friend),
            incoming,
            outgoing: by(Relation::Outgoing),
            guilds: self
                .guilds
                .iter()
                .map(|g| GuildItem {
                    id: g.id.to_string(),
                    name: g.name.clone(),
                    initials: ui::initials(&g.name),
                    unread: self
                        .channels
                        .get(&g.id)
                        .is_some_and(|list| list.iter().any(|c| self.marks.is_unread(c.id))),
                })
                .collect(),
            pending,
        })
    }

    fn conversation(&self, dm: &Dm) -> Conversation {
        let last = self.logs.get(&dm.channel_id).and_then(|log| log.messages().last());
        Conversation {
            channel: dm.channel_id.to_string(),
            person: person(&dm.user, self.friend_online(dm.user.id)),
            preview: last.map_or_else(String::new, preview),
            preview_mine: last.is_some_and(|m| m.author.as_ref().is_some_and(|a| self.is_me(a.id))),
            at_ms: last.map(|m| m.created_at.timestamp_millis()),
            unread: self.unread_in(dm),
        }
    }

    pub fn guild_page(&self, id: GuildId) -> Option<GuildPage> {
        let guild = self.guilds.iter().find(|g| g.id == id)?;
        let online = self.online.get(&id);
        let mut channels: Vec<&Channel> = self.channels.get(&id).into_iter().flatten().collect();
        channels.sort_by_key(|c| c.position);
        let of = |kind| channels.iter().filter(move |c| c.kind == kind);
        let mut members: Vec<_> = self
            .members
            .get(&id)
            .into_iter()
            .flatten()
            .map(|m| GuildMember {
                // O servidor não conta a ninguém que alguém está invisível, nem a você.
                person: match self.me.as_ref().filter(|me| me.id == m.user.id) {
                    Some(me) => person(me, self.connected_now()),
                    None => person(&m.user, online.is_some_and(|o| o.contains(&m.user.id))),
                },
                role: role_name(m),
                friendship: self.friendship(m.user.id),
            })
            .collect();
        sort_people(&mut members, |m| &m.person);
        Some(GuildPage {
            id: id.to_string(),
            name: guild.name.clone(),
            mine: self.is_me(guild.owner_id),
            text: of(ChannelKind::Text)
                .map(|c| TextChannel {
                    id: c.id.to_string(),
                    name: c.name.clone(),
                    unread: self.marks.is_unread(c.id),
                })
                .collect(),
            voice: of(ChannelKind::Voice)
                .map(|c| VoiceChannel {
                    id: c.id.to_string(),
                    name: c.name.clone(),
                    people: self.people_in(id, c.id),
                })
                .collect(),
            members,
            loaded: self.channels.contains_key(&id),
        })
    }

    fn people_in(&self, guild: GuildId, channel: ChannelId) -> Vec<String> {
        let mut names: Vec<_> = self
            .voice
            .get(&guild)
            .into_iter()
            .flat_map(HashMap::values)
            .filter(|v| v.channel_id == Some(channel))
            .map(|v| self.name_in(guild, v.user_id))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    fn name_in(&self, guild: GuildId, user: UserId) -> String {
        self.member(guild, user)
            .map_or_else(|| "Alguém".to_owned(), |m| m.user.display_name.clone())
    }

    pub fn chat(&self, channel: ChannelId, now: DateTime<Utc>) -> Option<Chat> {
        let typing = self.typing.active(channel, millis(now));
        let (guild, title, person, names, blocked, may);
        if let Some(dm) = self.dms.iter().find(|d| d.channel_id == channel) {
            guild = None;
            title = dm.user.display_name.clone();
            person = Some(self::person(&dm.user, self.friend_online(dm.user.id)));
            names = typing.iter().map(|_| dm.user.display_name.clone()).collect::<Vec<_>>();
            blocked = (self.relation(dm.user.id) != Relation::Friend)
                .then(|| "Vocês precisam ser amigos para conversar.".to_owned());
            may = MayChange::in_private(blocked.is_none());
        } else {
            let c = self.channel(channel)?;
            guild = Some(c.guild_id.to_string());
            title = c.name.clone();
            person = None;
            names = typing.iter().map(|&u| self.name_in(c.guild_id, u)).collect();
            let timeout = self
                .my_id()
                .and_then(|me| self.member(c.guild_id, me))
                .and_then(|m| m.timeout_until)
                .is_some_and(|until| until > now);
            may = MayChange::in_guild(c.can_modify, timeout);
            blocked = if timeout {
                Some("Você está silenciado neste grupo por enquanto.".to_owned())
            } else if c.can_send {
                None
            } else {
                Some("Você não pode escrever neste canal.".to_owned())
            };
        }
        let log = self.logs.get(&channel);
        Some(Chat {
            channel: channel.to_string(),
            guild,
            title,
            person,
            messages: self.rows(channel, may),
            loaded: log.is_some(),
            has_older: log.is_some_and(|l| l.has_older),
            typing: ui::typing_label(&names),
            blocked,
            draft: self.drafts.get(&channel).cloned().unwrap_or_default(),
            attached: chat_images(self.attached_to(channel)),
            room: u32::try_from(self.room(channel)).unwrap_or(u32::MAX),
        })
    }

    /// A foto de quem escreveu `messages`. De quem não está em lista nenhuma (saiu do grupo), vale a
    /// da mensagem mais nova.
    fn photos(&self, messages: &[Message]) -> HashMap<UserId, Option<AvatarId>> {
        let mut photos: HashMap<_, _> =
            messages.iter().filter_map(|m| m.author.as_ref()).map(|a| (a.id, a.avatar)).collect();
        for (&id, photo) in &mut photos {
            if let Some(user) = self.user(id) {
                *photo = user.avatar;
            }
        }
        photos
    }

    fn rows(&self, channel: ChannelId, may: MayChange) -> Vec<ChatMessage> {
        let messages = self.logs.get(&channel).map(MessageLog::messages).unwrap_or_default();
        let photos = self.photos(messages);
        let photo = |id: UserId| photos.get(&id).copied().flatten().map(|id| id.to_string());
        let mut rows = Vec::with_capacity(messages.len());
        let mut previous = None;
        for m in messages {
            let author =
                m.author.as_ref().map_or("Conta apagada", |a| a.display_name.as_str()).to_owned();
            let may = self.my_id().map(|me| may.of(m, me));
            rows.push(ChatMessage {
                id: m.id.to_string(),
                author_id: m.author.as_ref().map(|a| a.id.to_string()),
                photo: m.author.as_ref().and_then(|a| photo(a.id)),
                initials: ui::initials(&author),
                author,
                text: m.text().to_owned(),
                links: ChatLink::all(m.text()),
                images: chat_images(&m.images),
                at_ms: m.created_at.timestamp_millis(),
                mine: m.author.as_ref().is_some_and(|a| self.is_me(a.id)),
                can_edit: may.is_some_and(|may| may.edit),
                can_delete: may.is_some_and(|may| may.delete),
                edited: m.edited_at.is_some(),
                starts_group: ui::starts_group(previous, m),
                kind: match m.kind {
                    MessageKind::Text => Kind::Text,
                    MessageKind::CallMissed | MessageKind::CallEnded => Kind::Call,
                },
                delivery: Delivery::Sent,
            });
            previous = Some(m);
        }
        let me = self.me.as_ref().map(|me| me.display_name.clone()).unwrap_or_default();
        let my_photo = self.me.as_ref().and_then(photo_of);
        for o in self.outbox.iter().filter(|o| o.channel == channel) {
            rows.push(ChatMessage {
                id: format!("envio-{}", o.id),
                author_id: self.my_id().map(|me| me.to_string()),
                initials: ui::initials(&me),
                author: me.clone(),
                photo: my_photo.clone(),
                text: o.text.clone(),
                links: ChatLink::all(&o.text),
                images: chat_images(&o.images),
                at_ms: o.at.timestamp_millis(),
                mine: true,
                can_edit: false,
                can_delete: false,
                edited: false,
                starts_group: !rows.last().is_some_and(|r| r.mine),
                kind: Kind::Text,
                delivery: if o.failed { Delivery::Failed } else { Delivery::Sending },
            });
        }
        rows
    }
}

fn role_name(member: &Member) -> Option<String> {
    match (member.is_owner, member.role) {
        (true, _) => Some("Dono".to_owned()),
        (false, Role::Moderator) => Some("Moderador".to_owned()),
        (false, Role::Member) => None,
    }
}

pub(crate) fn photo_of(user: &User) -> Option<String> {
    user.avatar.map(|id| id.to_string())
}

/// Uma página cheia: ainda há mais antigas.
const PAGE: usize = MESSAGES_PAGE_DEFAULT as usize;

pub(crate) fn person(user: &User, online: bool) -> Person {
    Person {
        id: user.id.to_string(),
        name: user.display_name.clone(),
        username: user.username.clone(),
        initials: ui::initials(&user.display_name),
        photo: photo_of(user),
        online,
        status: user.status.into(),
    }
}

/// Quem está online antes, e em ordem de nome.
fn sort_people<T>(list: &mut [T], person: impl Fn(&T) -> &Person) {
    list.sort_by_cached_key(|item| {
        let p = person(item);
        (!p.online, p.name.to_lowercase())
    });
}

fn chat_images(images: &[MessageImage]) -> Vec<ChatImage> {
    images.iter().map(ChatImage::from).collect()
}

/// O que a lista de conversas mostra de uma mensagem.
fn preview(message: &Message) -> String {
    match (message.text(), message.images.len()) {
        ("", 1) => "Imagem".to_owned(),
        ("", count @ 2..) => format!("{count} imagens"),
        (text, _) => one_line(text),
    }
}

/// O texto numa linha só.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect()
}

#[allow(clippy::cast_precision_loss, reason = "os milissegundos de hoje cabem num f64")]
fn millis(at: DateTime<Utc>) -> f64 {
    at.timestamp_millis() as f64
}

#[cfg(test)]
pub mod fixtures;

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
