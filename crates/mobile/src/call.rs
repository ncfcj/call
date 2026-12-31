//! As regras da chamada, sem rede nem som: em qual você está, se ela toca, e o que fazer quando a
//! conexão cai.
//!
//! A chamada só acaba quando alguém sai, quando o servidor tira você ou depois de
//! [`GIVE_UP`] sem conseguir voltar. Uma queda ou uma troca de rede entra de novo na sala sozinha.
//! Cada entrada é uma tentativa numerada: o que chega de uma antiga não conta.

use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use call_core::{CallPhase, CallState, RING_TIMEOUT_MS, VoiceControls, ui};
use chrono::{DateTime, Utc};
use nexus_cliente::{Participante, ParticipanteId, TipoDePublicacao};
use proto::{CallEndReason, ChannelId, ClientEvent, GuildId, User, UserId, VoiceState};

use crate::{
    state::{Effect, State, person, photo_of},
    view,
};

/// Sem conseguir voltar por este tempo, a chamada acaba.
pub const GIVE_UP: Duration = Duration::from_secs(5 * 60);
/// Quanto esperar o servidor dizer que ninguém atendeu, antes de concluir isso sozinho (o aviso
/// pode se perder com a rede).
pub const RING_OUT: Duration = Duration::from_millis(RING_TIMEOUT_MS + 5_000);
/// A espera entre uma tentativa e outra dobra a cada uma, até aqui.
const LONGEST_WAIT: Duration = Duration::from_secs(16);
const VOLUME_MAX: u32 = 200;
const VOLUME_NORMAL: u32 = 100;

/// A sala em que você está, ou para a qual tenta voltar.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub channel: ChannelId,
    /// O servidor do canal de voz; `None` na chamada privada.
    pub guild: Option<GuildId>,
    link: Link,
    /// A tentativa mais nova, e se ela ainda não respondeu.
    attempt: u64,
    joining: bool,
    /// A tentativa que está no ar: numa troca de rede, a antiga segue até a nova entrar.
    room: u64,
    people: Vec<Participante>,
    speaking: HashSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    Joining,
    Live,
    Lost { since: DateTime<Utc>, tries: u32 },
}

/// A chamada privada, tocando ou em andamento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Private {
    pub channel: ChannelId,
    pub(crate) peer: User,
    state: CallState,
    /// Este celular ligou ou atendeu, e não outro aparelho seu: só ele entra na sala.
    mine: bool,
    /// Qual toque é, para o prazo de um não acabar com o seguinte.
    ring: u64,
}

/// O que a sala conta.
#[derive(Debug, Clone, PartialEq)]
pub enum RoomEvent {
    /// A voz já sai e já chega.
    Joined,
    Failed(String),
    People(Vec<Participante>),
    Speaking(HashSet<String>),
    /// O servidor tirou você, com o motivo.
    Removed(String),
    /// Caiu sem ninguém pedir.
    Lost,
}

/// O que vale agora para o microfone e para o som.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tuning {
    pub mic_open: bool,
    pub silent: bool,
    /// A sua câmera sai agora.
    pub camera: bool,
    /// O volume da voz de cada um, de 0 a 2.
    pub gains: Vec<(ParticipanteId, f32)>,
    /// Idem, o do som da tela de cada um.
    pub screen_gains: Vec<(ParticipanteId, f32)>,
}

impl State {
    // --- Entrar e sair ----------------------------------------------------------------------

    /// Entra num canal de voz. Uma voz por vez: a chamada de antes acaba.
    pub fn join_voice(&mut self, channel: ChannelId) -> Vec<Effect> {
        let Some(guild) = self.guild_of(channel) else { return Vec::new() };
        if self.call.as_ref().is_some_and(|c| c.channel == channel) {
            return Vec::new();
        }
        let mut effects = self.hang_up();
        effects.extend(self.enter(channel, Some(guild)));
        effects
    }

    fn enter(&mut self, channel: ChannelId, guild: Option<GuildId>) -> Vec<Effect> {
        self.attempts += 1;
        let attempt = self.attempts;
        self.call = Some(Call {
            channel,
            guild,
            link: Link::Joining,
            attempt,
            joining: true,
            room: 0,
            people: Vec::new(),
            speaking: HashSet::new(),
        });
        vec![Effect::Join { channel, attempt, wait: Duration::ZERO }]
    }

    /// Sai do que houver: da sala, e da chamada privada tocando ou em andamento.
    pub fn hang_up(&mut self) -> Vec<Effect> {
        let mut effects = self.leave_room();
        if let Some(private) = self.private.take() {
            effects.push(Effect::EndCall(private.channel));
        }
        effects
    }

    fn leave_room(&mut self) -> Vec<Effect> {
        let Some(call) = self.call.take() else { return Vec::new() };
        (self.held, self.camera) = (false, false);
        let mut effects = vec![Effect::CloseRoom];
        if call.guild.is_some() {
            effects.push(Effect::Tell(self.voice_state()));
        }
        effects
    }

    // --- Chamada privada --------------------------------------------------------------------

    /// Liga para a pessoa da conversa. Se ela já ligava para você, atende.
    pub fn place_call(&mut self, channel: ChannelId, now: DateTime<Utc>) -> Vec<Effect> {
        if let Some(private) = &self.private {
            return if private.channel == channel { self.accept_call() } else { Vec::new() };
        }
        let Some(me) = self.my_id() else { return Vec::new() };
        let Some(dm) = self.dms.iter().find(|d| d.channel_id == channel) else {
            return Vec::new();
        };
        let (peer, state) = (dm.user.clone(), CallState::ring(me, dm.user.id, ms(now)));
        let mut effects = self.leave_room();
        effects.push(self.ringing(channel, peer, state, true));
        effects.push(Effect::PlaceCall(channel));
        effects
    }

    fn ringing(&mut self, channel: ChannelId, peer: User, state: CallState, mine: bool) -> Effect {
        self.attempts += 1;
        let ring = self.attempts;
        self.private = Some(Private { channel, peer, state, mine, ring });
        Effect::RingOut { ring }
    }

    /// Atende. A sala abre quando o servidor confirmar.
    pub fn accept_call(&mut self) -> Vec<Effect> {
        let me = self.my_id();
        let Some(private) = self.private.as_mut().filter(|p| !p.mine && p.rings_for(me)) else {
            return Vec::new();
        };
        private.mine = true;
        let channel = private.channel;
        let mut effects = self.leave_room();
        effects.push(Effect::AcceptCall(channel));
        effects
    }

    pub fn decline_call(&mut self) -> Vec<Effect> {
        let me = self.my_id();
        match self.private.take_if(|p| p.rings_for(me)) {
            Some(private) => vec![Effect::DeclineCall(private.channel)],
            None => Vec::new(),
        }
    }

    /// O servidor não aceitou ligar, atender ou desligar: a chamada não fica pendurada na tela.
    pub fn call_refused(&mut self, channel: ChannelId) -> Vec<Effect> {
        match self.private.take_if(|p| p.channel == channel) {
            Some(_) => self.leave_room(),
            None => Vec::new(),
        }
    }

    pub(crate) fn on_ring(
        &mut self,
        channel: ChannelId,
        caller: User,
        now: DateTime<Utc>,
    ) -> Vec<Effect> {
        let Some(me) = self.my_id() else { return Vec::new() };
        // A sua própria ligação (deste ou de outro aparelho), ou você já está em outra privada.
        if caller.id == me || self.private.is_some() {
            return Vec::new();
        }
        let state = CallState::ring(caller.id, me, ms(now));
        vec![self.ringing(channel, caller, state, false)]
    }

    pub(crate) fn on_accepted(&mut self, channel: ChannelId, now: DateTime<Utc>) -> Vec<Effect> {
        let Some(private) = self.private.as_mut().filter(|p| p.channel == channel) else {
            return Vec::new();
        };
        if !private.mine {
            // Outro aparelho seu atendeu.
            self.private = None;
            return Vec::new();
        }
        let callee = private.state.callee;
        if private.state.accept(callee, ms(now)).is_err() {
            return Vec::new();
        }
        self.enter(channel, None)
    }

    pub(crate) fn on_ended(&mut self, channel: ChannelId, reason: CallEndReason) -> Vec<Effect> {
        let Some(private) = self.private.take_if(|p| p.channel == channel) else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        if self.call.as_ref().is_some_and(|c| c.channel == channel) {
            effects = self.leave_room();
        }
        let i_called = private.state.caller != private.peer.id;
        effects.extend(end_notice(reason, i_called, &private.peer.display_name));
        effects
    }

    /// Passou o prazo do toque `ring` sem o servidor dizer nada.
    pub fn ring_out(&mut self, ring: u64) -> Vec<Effect> {
        let late = |p: &mut Private| p.ring == ring && p.state.phase == CallPhase::Ringing;
        match self.private.take_if(late) {
            Some(p) if p.mine => {
                end_notice(CallEndReason::Missed, true, &p.peer.display_name).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    // --- A sala -----------------------------------------------------------------------------

    /// Se a tentativa `attempt` ainda interessa: a pessoa pode ter saído enquanto ela conectava.
    pub fn wants(&self, attempt: u64) -> bool {
        self.call.as_ref().is_some_and(|c| c.attempt == attempt)
    }

    pub fn on_room(&mut self, attempt: u64, event: RoomEvent, now: DateTime<Utc>) -> Vec<Effect> {
        let Some(call) = self.call.as_mut() else { return Vec::new() };
        match event {
            RoomEvent::Joined if attempt == call.attempt => {
                (call.link, call.joining, call.room) = (Link::Live, false, attempt);
                call.speaking.clear();
                let mut effects = vec![Effect::Tune];
                if call.guild.is_some() {
                    effects.push(Effect::Tell(self.voice_state()));
                }
                effects
            }
            RoomEvent::Failed(why) if attempt == call.attempt => {
                call.joining = false;
                match call.link {
                    Link::Joining => {
                        let mut effects = self.hang_up();
                        effects
                            .push(Effect::Notice(format!("Não consegui entrar na chamada: {why}")));
                        effects
                    }
                    // A sala de antes ainda vive.
                    Link::Live => Vec::new(),
                    Link::Lost { .. } => self.come_back(now),
                }
            }
            // As pessoas chegam antes do `Joined`, logo que a sala abre.
            RoomEvent::People(people) if attempt == call.room || attempt == call.attempt => {
                call.people = people;
                vec![Effect::Tune]
            }
            RoomEvent::Speaking(speaking) if attempt == call.room => {
                call.speaking = speaking;
                Vec::new()
            }
            RoomEvent::Removed(why) if attempt == call.room && !call.joining => {
                let mut effects = self.leave_room();
                self.private = None;
                effects.push(Effect::Notice(format!("Você saiu da chamada: {why}.")));
                effects
            }
            RoomEvent::Lost if attempt == call.room => {
                if call.joining {
                    call.lose(now);
                    return Vec::new();
                }
                self.come_back(now)
            }
            _ => Vec::new(),
        }
    }

    /// Entra de novo, com espera crescente. Sem rede nenhuma, espera ela voltar.
    fn come_back(&mut self, now: DateTime<Utc>) -> Vec<Effect> {
        let Some(call) = self.call.as_mut() else { return Vec::new() };
        let (since, tries, mut effects) = call.lose(now);
        if self.offline {
            return effects;
        }
        let wait = Duration::from_secs(1 << tries.min(4)).min(LONGEST_WAIT);
        call.link = Link::Lost { since, tries: tries + 1 };
        effects.push(self.join_again(wait));
        effects
    }

    /// Só com uma chamada aberta.
    fn join_again(&mut self, wait: Duration) -> Effect {
        self.attempts += 1;
        let attempt = self.attempts;
        let channel = self.call.as_mut().map(|call| {
            (call.attempt, call.joining) = (attempt, true);
            call.channel
        });
        channel.map_or(Effect::CloseRoom, |channel| Effect::Join { channel, attempt, wait })
    }

    /// O celular ficou sem rede.
    pub fn network_down(&mut self, now: DateTime<Utc>) -> Vec<Effect> {
        self.offline = true;
        let Some(call) = self.call.as_mut().filter(|c| c.link != Link::Joining) else {
            return Vec::new();
        };
        call.lose(now).2
    }

    /// Há rede, e é outra: a conexão da chamada está presa à antiga. Entra de novo já.
    pub fn network_up(&mut self) -> Vec<Effect> {
        self.offline = false;
        if self.call.is_none() {
            return Vec::new();
        }
        vec![self.join_again(Duration::ZERO)]
    }

    /// Passou o [`GIVE_UP`] desde a queda de `since`.
    pub fn give_up(&mut self, since: DateTime<Utc>) -> Vec<Effect> {
        let lost = |c: &Call| matches!(c.link, Link::Lost { since: s, .. } if s == since);
        if !self.call.as_ref().is_some_and(lost) {
            return Vec::new();
        }
        let mut effects = self.hang_up();
        effects.push(Effect::Notice("A chamada caiu: 5 minutos sem conseguir voltar.".to_owned()));
        effects
    }

    // --- Microfone e som --------------------------------------------------------------------

    pub fn toggle_mute(&mut self) -> Vec<Effect> {
        self.controls.toggle_mute();
        self.controls_changed()
    }

    pub fn toggle_deaf(&mut self) -> Vec<Effect> {
        self.controls.toggle_deaf();
        self.controls_changed()
    }

    /// O mudo pelo botão do fone ou do carro.
    pub fn set_muted(&mut self, muted: bool) -> Vec<Effect> {
        if muted == self.controls.mic_shown_muted() { Vec::new() } else { self.toggle_mute() }
    }

    /// Uma ligação da operadora começou (ou acabou): enquanto ela dura, o Call se cala.
    pub fn hold(&mut self, held: bool) -> Vec<Effect> {
        self.held = held && self.call.is_some();
        if self.camera { self.controls_changed() } else { vec![Effect::Tune] }
    }

    /// Liga ou desliga a sua câmera, até o fim da chamada.
    pub fn set_camera(&mut self, on: bool) -> Vec<Effect> {
        if on == self.camera || self.call.is_none() {
            return Vec::new();
        }
        self.camera = on;
        self.controls_changed()
    }

    /// O app saiu da tela, ou voltou: fora dela, o Android não deixa filmar, e a câmera pausa.
    pub fn set_away(&mut self, away: bool) -> Vec<Effect> {
        self.away = away;
        if self.camera { self.controls_changed() } else { Vec::new() }
    }

    fn filming(&self) -> bool {
        self.camera && !self.away && !self.held
    }

    /// O volume da voz de `user` para você, de 0 a 200.
    pub fn set_volume(&mut self, user: UserId, volume: u32) -> Vec<Effect> {
        keep_volume(&mut self.volumes, user, volume)
    }

    /// O volume do som da tela de `user` para você, separado do da voz.
    pub fn set_screen_volume(&mut self, user: UserId, volume: u32) -> Vec<Effect> {
        keep_volume(&mut self.screen_volumes, user, volume)
    }

    fn controls_changed(&self) -> Vec<Effect> {
        let mut effects = vec![Effect::Tune];
        effects.extend(self.tell_voice());
        effects
    }

    /// Ao conectar: o servidor pode ter esquecido onde você está.
    pub(crate) fn tell_voice(&self) -> Option<Effect> {
        let live = self.call.as_ref().is_some_and(|c| c.guild.is_some() && c.link == Link::Live);
        live.then(|| Effect::Tell(self.voice_state()))
    }

    /// Quem chama já sabe que a chamada, se há uma, é num canal e está de pé.
    fn voice_state(&self) -> ClientEvent {
        ClientEvent::VoiceStateUpdate {
            channel_id: self.call.as_ref().map(|c| c.channel),
            muted: self.controls.muted,
            deafened: self.controls.deafened,
            screen: false,
            camera: self.filming(),
            away_ms: None,
        }
    }

    pub fn tuning(&self) -> Tuning {
        #[allow(clippy::cast_precision_loss, reason = "até 200")]
        let gains = |volumes| {
            let people = self.call.iter().flat_map(|c| &c.people);
            people.map(|p| (p.id, volume_of(volumes, &p.identidade) as f32 / 100.0)).collect()
        };
        Tuning {
            mic_open: self.controls.mic_open() && !self.held,
            silent: self.controls.deafened || self.held,
            camera: self.filming(),
            gains: gains(&self.volumes),
            screen_gains: gains(&self.screen_volumes),
        }
    }

    // --- Retrato ----------------------------------------------------------------------------

    /// Em chamada, entrando ou voltando: a conexão com o servidor não dorme.
    pub fn in_call(&self) -> bool {
        self.call.is_some() || self.private.is_some()
    }

    /// O tempo de chamada que veio num estado de voz.
    pub(crate) fn hear_call_time(&mut self, state: &VoiceState, now: DateTime<Utc>) {
        if let (Some(channel), Some(elapsed)) = (state.channel_id, state.call_ms) {
            self.clocks.heard(state.guild_id, channel, elapsed, now.timestamp_millis());
        }
        let (mine, voice) = (self.call.as_ref().map(|c| c.channel), &self.voice);
        self.clocks.retain(|guild, channel| {
            let people = voice.get(&guild).into_iter().flat_map(|v| v.values());
            mine == Some(channel) || people.into_iter().any(|v| v.channel_id == Some(channel))
        });
    }

    /// Quem liga para você agora.
    pub fn ringing_view(&self) -> Option<view::Person> {
        self.private.as_ref().filter(|p| p.waits_answer()).map(|p| person(&p.peer, true))
    }

    pub fn call_view(&self, now: DateTime<Utc>) -> Option<view::Call> {
        let me = self.me.as_ref()?;
        // A que toca para você é outro retrato: ela não tira da tela a sala em que você está.
        let peer = self.private.as_ref().filter(|p| !p.waits_answer());
        let room = self.call.as_ref();
        let channel = room.map(|c| c.channel).or(peer.map(|p| p.channel))?;
        let guild = room.and_then(|c| c.guild);
        let calling = peer.is_some_and(|p| p.i_called() && p.state.phase == CallPhase::Ringing);
        let phase = match room.map(|c| c.link) {
            Some(Link::Live) if self.held => view::CallPhase::Held,
            Some(Link::Live) => view::CallPhase::Live,
            Some(Link::Lost { .. }) if self.offline => view::CallPhase::Offline,
            Some(Link::Lost { .. }) => view::CallPhase::Reconnecting,
            None if calling => view::CallPhase::Outgoing,
            Some(Link::Joining) | None => view::CallPhase::Joining,
        };
        let now = now.timestamp_millis();
        let since_ms = match (guild, peer) {
            (Some(_), _) => self
                .clocks
                .elapsed_ms(channel, now)
                .map(|elapsed| now.saturating_sub_unsigned(elapsed)),
            (None, Some(p)) if p.state.phase == CallPhase::Active => {
                i64::try_from(p.state.since_ms).ok()
            }
            _ => None,
        };
        let title = match (peer, self.channel(channel)) {
            (Some(p), _) => p.peer.display_name.clone(),
            (None, Some(c)) => c.name.clone(),
            (None, None) => "Canal de voz".to_owned(),
        };
        let place = guild.and_then(|g| self.guilds.iter().find(|x| x.id == g));
        Some(view::Call {
            channel: channel.to_string(),
            title,
            place: place.map(|g| g.name.clone()).unwrap_or_default(),
            person: peer.map(|p| person(&p.peer, true)),
            phase,
            since_ms,
            people: room.map(|c| self.call_people(me, c)).unwrap_or_default(),
            muted: self.controls.mic_shown_muted(),
            deafened: self.controls.deafened,
        })
    }

    fn call_people(&self, me: &User, call: &Call) -> Vec<view::CallPerson> {
        let states = call.guild.and_then(|g| self.voice.get(&g));
        let shows = |p: Option<&Participante>, kind| {
            p.is_some_and(|p| p.publicacoes.iter().any(|x| x.tipo == kind))
        };
        let one = |id: &str,
                   name: &str,
                   user: Option<&User>,
                   controls: VoiceControls,
                   p: Option<&Participante>| {
            view::CallPerson {
                id: id.to_owned(),
                name: name.to_owned(),
                initials: ui::initials(name),
                photo: user.and_then(photo_of),
                me: p.is_none(),
                speaking: call.speaking.contains(id),
                muted: controls.mic_shown_muted(),
                deafened: controls.deafened,
                away: controls.away,
                volume: volume_of(&self.volumes, id),
                screen_volume: volume_of(&self.screen_volumes, id),
                screen: shows(p, TipoDePublicacao::Tela),
                screen_sound: shows(p, TipoDePublicacao::SomDaTela),
                camera: match p {
                    Some(_) => shows(p, TipoDePublicacao::Camera),
                    None => self.camera,
                },
            }
        };
        let mut others: Vec<_> = call
            .people
            .iter()
            .map(|p| {
                let user = uuid::Uuid::parse_str(&p.identidade).ok().map(UserId);
                let state = user.and_then(|u| states?.get(&u));
                let controls = state.map_or_else(VoiceControls::default, |s| VoiceControls {
                    muted: s.muted,
                    deafened: s.deafened,
                    away: s.away_ms.is_some(),
                });
                one(&p.identidade, &p.nome, user.and_then(|u| self.user(u)), controls, Some(p))
            })
            .collect();
        others.sort_by_cached_key(|p| p.name.to_lowercase());
        let mine = one(&me.id.to_string(), &me.display_name, Some(me), self.controls, None);
        std::iter::once(mine).chain(others).collect()
    }
}

impl Call {
    /// A conexão caiu. Devolve desde quando, as tentativas, e o prazo para desistir se a queda
    /// começou agora.
    fn lose(&mut self, now: DateTime<Utc>) -> (DateTime<Utc>, u32, Vec<Effect>) {
        self.speaking.clear();
        if let Link::Lost { since, tries } = self.link {
            return (since, tries, Vec::new());
        }
        self.link = Link::Lost { since: now, tries: 0 };
        (now, 0, vec![Effect::GiveUp { since: now }])
    }
}

impl Private {
    fn rings_for(&self, me: Option<UserId>) -> bool {
        me.is_some_and(|me| self.state.rings_for(me))
    }

    fn i_called(&self) -> bool {
        self.state.caller != self.peer.id
    }

    /// Toca para você, e nenhum aparelho seu atendeu ainda.
    pub(crate) fn waits_answer(&self) -> bool {
        !self.mine && self.state.phase == CallPhase::Ringing
    }
}

/// Guarda o volume de `user`, de 0 a 200; o normal não ocupa lugar.
fn keep_volume(volumes: &mut HashMap<UserId, u32>, user: UserId, volume: u32) -> Vec<Effect> {
    match volume.min(VOLUME_MAX) {
        VOLUME_NORMAL => volumes.remove(&user),
        volume => volumes.insert(user, volume),
    };
    vec![Effect::Tune]
}

fn volume_of(volumes: &HashMap<UserId, u32>, id: &str) -> u32 {
    let user = uuid::Uuid::parse_str(id).ok().map(UserId);
    user.and_then(|u| volumes.get(&u)).copied().unwrap_or(VOLUME_NORMAL)
}

fn end_notice(reason: CallEndReason, i_called: bool, peer: &str) -> Option<Effect> {
    call_core::ended_notice(reason, i_called, peer).map(Effect::Notice)
}

fn ms(at: DateTime<Utc>) -> u64 {
    u64::try_from(at.timestamp_millis()).unwrap_or(0)
}

#[cfg(test)]
#[path = "call_tests.rs"]
mod tests;
