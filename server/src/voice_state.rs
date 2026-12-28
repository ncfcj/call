//! Quem está em cada canal de voz, com o mute e o deaf, em memória.
//!
//! Duas fontes alimentam o mapa:
//!
//! - **Avisos do Nexus** (entrou e saiu, e a conferência periódica com a lista dele): são a fonte
//!   da verdade para a presença. São eles que tiram da lista quem fechou o app ou perdeu a
//!   conexão. Cada entrada vem com o id da conexão no Nexus (`sid`); a saída só vale se for da
//!   mesma conexão. Assim, quando a mesma pessoa entra de novo e o Nexus derruba a conexão antiga,
//!   a saída da antiga não a tira da lista.
//! - **Client, pelo WebSocket** (`VOICE_STATE_UPDATE`): o mute, o deaf e a ausência (o Nexus não
//!   sabe deles) e o canal em que está. O canal declarado aparece antes do aviso do Nexus chegar. O client não
//!   tira ninguém de um canal que veio do Nexus. Com a mesma conta em dois aparelhos, vale o que
//!   está na chamada: o outro, que só abriu o app, não apaga o mute nem a câmera dele.
//!
//! Um lugar que o Nexus não confirma (a pessoa caiu da voz e o app declarou o canal ao reconectar)
//! não dura para sempre: a conferência periódica o tira ([`VoiceStates::expire`]).
//!
//! Como o hub do WebSocket, só funciona com uma instância do servidor.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use proto::{ChannelId, GuildId, UserId, UserSounds, VoiceState};

use crate::{state::EMPTY_ROOM_GRACE, ws::hub::ConnId};

/// Quanto um lugar dura sem o Nexus confirmar, com o app conectado: um pouco mais que os 10 minutos
/// em que o app do Windows insiste em voltar para a sala (`REJOIN_FOR`).
const UNCONFIRMED_GRACE: Duration = Duration::from_secs(11 * 60);

/// Quanto um lugar dura sem o Nexus confirmar, depois que o app também se desconectou.
const DISCONNECTED_GRACE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VoiceFlags {
    pub muted: bool,
    pub deafened: bool,
    pub screen: bool,
    pub camera: bool,
    /// Desde quando está ausente ("volto logo"); `None` é presente.
    pub away: Option<Instant>,
}

#[derive(Debug, Clone)]
struct Seat {
    guild: GuildId,
    channel: ChannelId,
    /// Id da conexão no Nexus; `None` quando o lugar veio só do aviso do client.
    sid: Option<String>,
    since: Instant,
    /// Desde quando o app da chamada está sem conexão; `None` com ele conectado.
    disconnected_since: Option<Instant>,
}

impl Seat {
    fn new(guild: GuildId, channel: ChannelId, sid: Option<String>, now: Instant) -> Self {
        Self { guild, channel, sid, since: now, disconnected_since: None }
    }

    /// Já passou o prazo de um lugar que o Nexus não confirma?
    fn expired(&self, now: Instant) -> bool {
        now.duration_since(self.since) >= UNCONFIRMED_GRACE
            || self
                .disconnected_since
                .is_some_and(|at| now.duration_since(at) >= DISCONNECTED_GRACE)
    }
}

/// Desde quando a chamada de um canal está em andamento.
#[derive(Debug, Clone, Copy)]
struct CallClock {
    since: Instant,
    /// Quando o último saiu. Quem volta logo (a internet piscou) continua a mesma chamada.
    empty_since: Option<Instant>,
}

#[derive(Default)]
struct Inner {
    seats: HashMap<UserId, Seat>,
    /// Último mute e deaf de cada usuário, mesmo fora de uma chamada.
    flags: HashMap<UserId, VoiceFlags>,
    /// A conexão do aparelho de cada um que está na chamada.
    in_call: HashMap<UserId, ConnId>,
    /// Os sons de entrada e saída de quem já entrou na voz, lidos do banco na entrada.
    sounds: HashMap<UserId, UserSounds>,
    /// O tempo de chamada de cada canal, do primeiro que entrou ao último que saiu.
    calls: HashMap<ChannelId, CallClock>,
}

impl Inner {
    /// Põe `user` no lugar `seat`. O primeiro do canal começa a contar o tempo da chamada.
    fn seat(&mut self, user: UserId, seat: Seat, now: Instant) {
        self.calls.retain(|_, call| {
            call.empty_since.is_none_or(|at| now.duration_since(at) < EMPTY_ROOM_GRACE)
        });
        let call =
            self.calls.entry(seat.channel).or_insert(CallClock { since: now, empty_since: None });
        call.empty_since = None;
        self.seats.insert(user, seat);
    }

    /// Tira `user` do lugar dele. Se era o último do canal, marca quando ele esvaziou.
    fn unseat(&mut self, user: UserId, now: Instant) -> Option<Seat> {
        let seat = self.seats.remove(&user)?;
        if !self.seats.values().any(|s| s.channel == seat.channel)
            && let Some(call) = self.calls.get_mut(&seat.channel)
        {
            call.empty_since = Some(now);
        }
        Some(seat)
    }

    /// Há quanto tempo a chamada de `channel` está em andamento.
    fn elapsed(&self, channel: ChannelId, now: Instant) -> Option<Duration> {
        self.calls.get(&channel).map(|call| now.duration_since(call.since))
    }

    fn state(&self, user: UserId, guild: GuildId, channel: Option<ChannelId>) -> VoiceState {
        let flags = self.flags.get(&user).copied().unwrap_or_default();
        let sounds = self.sounds.get(&user).copied().unwrap_or_default();
        VoiceState {
            guild_id: guild,
            user_id: user,
            channel_id: channel,
            muted: flags.muted,
            deafened: flags.deafened,
            screen: flags.screen,
            camera: flags.camera,
            join_sound: sounds.join,
            leave_sound: sounds.leave,
            call_ms: channel.and_then(|channel| self.elapsed(channel, Instant::now())).map(millis),
            away_ms: flags.away.map(|since| millis(since.elapsed())),
        }
    }

    fn left(&self, user: UserId, seat: &Seat) -> VoiceState {
        self.state(user, seat.guild, None)
    }
}

fn millis(t: Duration) -> u64 {
    u64::try_from(t.as_millis()).unwrap_or(u64::MAX)
}

#[derive(Default)]
pub struct VoiceStates {
    inner: Mutex<Inner>,
}

impl VoiceStates {
    pub fn new() -> Self {
        Self::default()
    }

    /// `user` entrou em `channel`. Devolve os eventos a publicar (no servidor de cada um): a
    /// saída do canal anterior, se mudou de servidor, e a entrada. Nada, se já estava lá.
    pub fn join(
        &self,
        guild: GuildId,
        channel: ChannelId,
        user: UserId,
        sid: Option<String>,
    ) -> Vec<VoiceState> {
        let mut inner = self.inner.lock().unwrap();
        let mut events = Vec::new();
        if let Some(seat) = inner.seats.get_mut(&user)
            && seat.channel == channel
        {
            seat.disconnected_since = None;
            if sid.is_some() {
                seat.sid = sid;
            }
            return events;
        }
        if let Some(old) = inner.unseat(user, Instant::now())
            && old.guild != guild
        {
            // No mesmo servidor, a entrada no canal novo já diz que saiu do antigo.
            events.push(inner.left(user, &old));
        }
        let now = Instant::now();
        inner.seat(user, Seat::new(guild, channel, sid, now), now);
        events.push(inner.state(user, guild, Some(channel)));
        events
    }

    /// O Nexus avisou que a conexão `sid` de `user` saiu de `channel` (`None`: qualquer conexão).
    pub fn leave(&self, channel: ChannelId, user: UserId, sid: Option<&str>) -> Option<VoiceState> {
        let mut inner = self.inner.lock().unwrap();
        let seat = inner.seats.get(&user)?;
        let same_connection = sid.is_none_or(|sid| seat.sid.as_deref().is_none_or(|s| s == sid));
        if seat.channel != channel || !same_connection {
            return None;
        }
        let seat = inner.unseat(user, Instant::now())?;
        Some(inner.left(user, &seat))
    }

    /// O client disse que não está em chamada nenhuma. Só tira um lugar que veio do próprio
    /// client; o que veio do Nexus espera o aviso de saída dele.
    pub fn leave_declared(&self, user: UserId) -> Option<VoiceState> {
        let mut inner = self.inner.lock().unwrap();
        if inner.seats.get(&user)?.sid.is_some() {
            return None;
        }
        let seat = inner.unseat(user, Instant::now())?;
        Some(inner.left(user, &seat))
    }

    /// Se o que `conn` conta de `user` vale: ou é o aparelho da chamada (`in_call` diz se ele está
    /// numa agora), ou nenhum outro está.
    pub fn speaks_for(&self, user: UserId, conn: ConnId, in_call: bool) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if in_call {
            inner.in_call.insert(user, conn);
            return true;
        }
        if inner.in_call.get(&user).is_some_and(|other| *other != conn) {
            return false;
        }
        inner.in_call.remove(&user);
        true
    }

    /// A conexão `conn` de `user` fechou: o aparelho conta de novo onde está quando voltar.
    pub fn disconnected(&self, user: UserId, conn: ConnId) {
        let mut inner = self.inner.lock().unwrap();
        if inner.in_call.get(&user) == Some(&conn) {
            inner.in_call.remove(&user);
            if let Some(seat) = inner.seats.get_mut(&user) {
                seat.disconnected_since = Some(Instant::now());
            }
        }
    }

    /// Tira os lugares que o Nexus não confirma há tempo demais: quem caiu da voz e não voltou.
    /// `in_room` diz se a pessoa está na sala do Nexus; quem está nunca sai por aqui. Devolve os
    /// eventos de saída.
    pub fn expire(
        &self,
        now: Instant,
        in_room: impl Fn(ChannelId, UserId) -> bool,
    ) -> Vec<VoiceState> {
        let mut inner = self.inner.lock().unwrap();
        let gone: Vec<UserId> = inner
            .seats
            .iter()
            .filter(|(user, seat)| seat.expired(now) && !in_room(seat.channel, **user))
            .map(|(user, _)| *user)
            .collect();
        gone.into_iter()
            .filter_map(|user| {
                let seat = inner.unseat(user, now)?;
                Some(inner.left(user, &seat))
            })
            .collect()
    }

    /// Guarda os sons de `user`, que vão nos eventos dele daqui em diante.
    pub fn set_sounds(&self, user: UserId, sounds: UserSounds) {
        self.inner.lock().unwrap().sounds.insert(user, sounds);
    }

    /// Guarda o mute e o deaf. Devolve o evento, se mudou e a pessoa está numa chamada.
    pub fn set_flags(&self, user: UserId, flags: VoiceFlags) -> Option<VoiceState> {
        let mut inner = self.inner.lock().unwrap();
        if inner.flags.insert(user, flags) == Some(flags) {
            return None;
        }
        let seat = inner.seats.get(&user)?;
        Some(inner.state(user, seat.guild, Some(seat.channel)))
    }

    /// `user` está sem som (deaf)?
    pub fn deafened(&self, user: UserId) -> bool {
        self.inner.lock().unwrap().flags.get(&user).is_some_and(|flags| flags.deafened)
    }

    /// Todos que estão na voz em `guild`.
    pub fn guild(&self, guild: GuildId) -> Vec<VoiceState> {
        let inner = self.inner.lock().unwrap();
        let mut states: Vec<VoiceState> = inner
            .seats
            .iter()
            .filter(|(_, seat)| seat.guild == guild)
            .map(|(user, seat)| inner.state(*user, guild, Some(seat.channel)))
            .collect();
        states.sort_by_key(|s| s.user_id);
        states
    }

    /// A sala acabou (ou o canal foi apagado): todos saem. Devolve os eventos de saída.
    pub fn clear_channel(&self, channel: ChannelId) -> Vec<VoiceState> {
        let mut inner = self.inner.lock().unwrap();
        let users: Vec<UserId> =
            inner.seats.iter().filter(|(_, s)| s.channel == channel).map(|(u, _)| *u).collect();
        users
            .into_iter()
            .filter_map(|user| {
                let seat = inner.unseat(user, Instant::now())?;
                Some(inner.left(user, &seat))
            })
            .collect()
    }

    /// O servidor foi apagado: ninguém mais aparece na voz dele.
    pub fn clear_guild(&self, guild: GuildId) {
        self.inner.lock().unwrap().seats.retain(|_, s| s.guild != guild);
    }

    /// Canal de voz de `guild` em que `user` está, se estiver.
    pub fn channel_of(&self, guild: GuildId, user: UserId) -> Option<ChannelId> {
        let inner = self.inner.lock().unwrap();
        inner.seats.get(&user).filter(|seat| seat.guild == guild).map(|seat| seat.channel)
    }

    /// Há alguém em `channel`?
    pub fn occupied(&self, channel: ChannelId) -> bool {
        self.inner.lock().unwrap().seats.values().any(|seat| seat.channel == channel)
    }

    /// `user` saiu do servidor (`guild`): se estava na voz dele, sai.
    pub fn remove_member(&self, guild: GuildId, user: UserId) -> Option<VoiceState> {
        let mut inner = self.inner.lock().unwrap();
        if inner.seats.get(&user)?.guild != guild {
            return None;
        }
        let seat = inner.unseat(user, Instant::now())?;
        Some(inner.left(user, &seat))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn ids() -> (GuildId, ChannelId, ChannelId, UserId) {
        (
            GuildId(Uuid::from_u128(1)),
            ChannelId(Uuid::from_u128(10)),
            ChannelId(Uuid::from_u128(11)),
            UserId(Uuid::from_u128(100)),
        )
    }

    #[test]
    fn join_and_leave_by_the_same_connection() {
        let (g, c, other, u) = ids();
        let v = VoiceStates::new();
        let events = v.join(g, c, u, Some("PA_1".into()));
        assert!(v.occupied(c) && !v.occupied(other));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].channel_id, Some(c));
        assert!(v.join(g, c, u, Some("PA_1".into())).is_empty(), "entrar de novo não repete");
        assert_eq!(v.guild(g).len(), 1);

        let left = v.leave(c, u, Some("PA_1")).unwrap();
        assert_eq!(left.channel_id, None);
        assert!(v.guild(g).is_empty());
        assert!(!v.occupied(c));
    }

    #[test]
    fn the_call_clock_runs_from_the_first_to_the_last() {
        let (g, c, c2, u) = ids();
        let other = UserId(Uuid::from_u128(200));
        let start = Instant::now();
        let seat = |channel| Seat::new(g, channel, None, start);
        let at = |secs| start + Duration::from_secs(secs);
        let mut inner = Inner::default();
        assert_eq!(inner.elapsed(c, at(0)), None, "canal vazio");

        inner.seat(u, seat(c), at(0));
        inner.seat(other, seat(c), at(60));
        assert_eq!(inner.elapsed(c, at(90)), Some(Duration::from_secs(90)), "desde o primeiro");
        inner.unseat(u, at(100));
        inner.seat(u, seat(c2), at(200));
        assert_eq!(inner.elapsed(c, at(200)), Some(Duration::from_secs(200)), "ainda tem alguém");
        assert_eq!(inner.elapsed(c2, at(200)), Some(Duration::ZERO), "cada canal conta o seu");

        // Todos caíram e um voltou dentro da tolerância: é a mesma chamada.
        inner.unseat(other, at(300));
        inner.seat(other, seat(c), at(319));
        assert_eq!(inner.elapsed(c, at(400)), Some(Duration::from_secs(400)));
        // Depois dela, é outra.
        inner.unseat(other, at(400));
        inner.seat(other, seat(c), at(420));
        assert_eq!(inner.elapsed(c, at(430)), Some(Duration::from_secs(10)));
    }

    #[test]
    fn states_carry_the_call_time_only_in_a_channel() {
        let (g, c, _, u) = ids();
        let v = VoiceStates::new();
        assert!(v.join(g, c, u, None)[0].call_ms.is_some_and(|ms| ms < 60_000));
        assert!(v.guild(g)[0].call_ms.is_some());
        assert_eq!(v.leave_declared(u).unwrap().call_ms, None);
    }

    #[test]
    fn only_the_device_in_the_call_speaks_for_you() {
        let (_, _, _, u) = ids();
        let (pc, phone) = (1, 2);
        let v = VoiceStates::new();
        assert!(v.speaks_for(u, pc, false), "ninguém na chamada: vale qualquer um");
        assert!(v.speaks_for(u, phone, true));
        assert!(!v.speaks_for(u, pc, false), "o PC só reconectou");
        assert!(v.speaks_for(UserId(Uuid::from_u128(200)), pc, false), "outra pessoa");
        assert!(v.speaks_for(u, pc, true), "passou a chamada para o PC");
        assert!(!v.speaks_for(u, phone, false));
        assert!(v.speaks_for(u, pc, false), "saiu");
        assert!(v.speaks_for(u, phone, false));

        v.speaks_for(u, phone, true);
        v.disconnected(u, pc);
        assert!(!v.speaks_for(u, pc, false), "quem caiu foi o PC");
        v.disconnected(u, phone);
        assert!(v.speaks_for(u, pc, false));
    }

    #[test]
    fn leave_of_an_old_connection_is_ignored() {
        let (g, c, _, u) = ids();
        let v = VoiceStates::new();
        v.join(g, c, u, Some("PA_aba1".into()));
        // A pessoa entra de novo; o Nexus derruba a conexão antiga e avisa a saída dela depois.
        v.join(g, c, u, Some("PA_aba2".into()));
        assert!(v.leave(c, u, Some("PA_aba1")).is_none());
        assert_eq!(v.guild(g).len(), 1);
        assert!(v.leave(c, u, Some("PA_aba2")).is_some());
    }

    #[test]
    fn sounds_go_in_the_join_and_in_the_leave() {
        let (g, c, _, u) = ids();
        let v = VoiceStates::new();
        let join = Some(proto::SoundId(Uuid::from_u128(7)));
        v.set_sounds(u, UserSounds { join, leave: None });
        assert_eq!(v.join(g, c, u, None)[0].join_sound, join);
        assert_eq!(v.leave_declared(u).unwrap().join_sound, join);
    }

    #[test]
    fn flags_follow_the_user_into_the_call() {
        let (g, c, _, u) = ids();
        let v = VoiceStates::new();
        let deaf = VoiceFlags { deafened: true, ..VoiceFlags::default() };
        assert!(v.set_flags(u, deaf).is_none(), "fora da chamada não publica");
        let joined = v.join(g, c, u, None);
        assert!(joined[0].deafened);
        assert!(v.set_flags(u, deaf).is_none(), "sem mudança não publica");
        let update = v.set_flags(u, VoiceFlags::default()).unwrap();
        assert!(!update.deafened && update.channel_id == Some(c));
        let camera = VoiceFlags { camera: true, ..VoiceFlags::default() };
        assert!(v.set_flags(u, camera).unwrap().camera, "ligar a câmera publica");
        assert!(!v.set_flags(u, VoiceFlags::default()).unwrap().camera);
    }

    #[test]
    fn being_away_carries_since_when() {
        let (g, c, _, u) = ids();
        let v = VoiceStates::new();
        assert_eq!(v.join(g, c, u, None)[0].away_ms, None);
        let away = VoiceFlags {
            away: Instant::now().checked_sub(Duration::from_secs(60)),
            ..VoiceFlags::default()
        };
        let told = v.set_flags(u, away).unwrap().away_ms.unwrap();
        assert!((60_000..120_000).contains(&told), "{told}");
        assert!(v.guild(g)[0].away_ms.is_some(), "quem chega depois também vê");
        assert_eq!(v.set_flags(u, VoiceFlags::default()).unwrap().away_ms, None);
    }

    #[test]
    fn declared_seat_is_removed_by_the_client_but_nexus_seat_is_not() {
        let (g, c, _, u) = ids();
        let v = VoiceStates::new();
        v.join(g, c, u, None);
        assert!(v.leave_declared(u).is_some());

        v.join(g, c, u, Some("PA_1".into()));
        assert!(v.leave_declared(u).is_none(), "pode ser outra aba na chamada");
        assert_eq!(v.guild(g).len(), 1);
    }

    #[test]
    fn a_seat_the_nexus_does_not_confirm_expires() {
        let (g, c, _, u) = ids();
        let v = VoiceStates::new();
        let after = |t: Duration| Instant::now() + t;
        v.speaks_for(u, 1, true);
        v.join(g, c, u, None);
        // Ainda tentando voltar: o app insiste por 10 minutos.
        let trying = after(Duration::from_secs(10 * 60));
        assert!(v.expire(trying, |_, _| false).is_empty());
        assert!(v.expire(after(UNCONFIRMED_GRACE), |_, _| true).is_empty(), "está na sala");
        let left = v.expire(after(UNCONFIRMED_GRACE), |_, _| false);
        assert_eq!((left.len(), left[0].user_id, left[0].channel_id), (1, u, None));
        assert!(v.guild(g).is_empty());
    }

    #[test]
    fn an_unconfirmed_seat_expires_sooner_without_the_app() {
        let (g, c, _, u) = ids();
        let v = VoiceStates::new();
        let after = |secs| Instant::now() + Duration::from_secs(secs);
        v.speaks_for(u, 1, true);
        v.join(g, c, u, None);
        v.disconnected(u, 1);
        assert!(v.expire(after(50), |_, _| false).is_empty(), "a conexão pode só ter piscado");

        // O app voltou e declarou o canal de novo: vale o prazo de quem está tentando voltar.
        v.speaks_for(u, 2, true);
        v.join(g, c, u, None);
        assert!(v.expire(after(70), |_, _| false).is_empty());

        v.disconnected(u, 2);
        assert!(v.expire(after(70), |_, _| true).is_empty(), "a mídia continua sem o WebSocket");
        assert_eq!(v.expire(after(70), |_, _| false).len(), 1);
    }

    #[test]
    fn moving_between_channels_and_guilds() {
        let (g, c1, c2, u) = ids();
        let g2 = GuildId(Uuid::from_u128(2));
        let v = VoiceStates::new();
        v.join(g, c1, u, None);
        let events = v.join(g, c2, u, None);
        assert_eq!(events.len(), 1, "no mesmo servidor, só a entrada no canal novo");
        assert_eq!(events[0].channel_id, Some(c2));

        let c3 = ChannelId(Uuid::from_u128(30));
        let events = v.join(g2, c3, u, None);
        assert_eq!(events.len(), 2, "saída do servidor antigo e entrada no novo");
        assert_eq!((events[0].guild_id, events[0].channel_id), (g, None));
        assert!(v.guild(g).is_empty());
    }

    #[test]
    fn clearing_a_channel_and_removing_a_member() {
        let (g, c, _, u) = ids();
        let other = UserId(Uuid::from_u128(200));
        let v = VoiceStates::new();
        v.join(g, c, u, None);
        v.join(g, c, other, None);
        assert_eq!(v.channel_of(g, u), Some(c));
        assert_eq!(v.channel_of(GuildId(Uuid::from_u128(9)), u), None, "outro servidor");
        assert!(v.remove_member(GuildId(Uuid::from_u128(9)), u).is_none());
        assert!(v.remove_member(g, u).is_some());
        assert_eq!(v.clear_channel(c).len(), 1);
        assert!(v.guild(g).is_empty());
    }

    #[test]
    fn clearing_a_guild_keeps_the_others() {
        let (g, c, _, u) = ids();
        let (g2, c2) = (GuildId(Uuid::from_u128(9)), ChannelId(Uuid::from_u128(10)));
        let other = UserId(Uuid::from_u128(200));
        let v = VoiceStates::new();
        v.join(g, c, u, None);
        v.join(g2, c2, other, None);
        v.clear_guild(g);
        assert!(v.guild(g).is_empty());
        assert_eq!(v.guild(g2).len(), 1);
    }
}
