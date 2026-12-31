use nexus_cliente::ParticipanteId;
use proto::ServerEvent;

use super::*;
use crate::{
    state::fixtures::{ANA, BIA, ME, at, cid, dm, gid, guild, signed_in, uid, user, voice},
    view::CallPhase as Phase,
};

const GUILD: u128 = 10;
const ROOM: u128 = 11;
const OTHER: u128 = 12;
const DM: u128 = 20;

/// Você num servidor com dois canais de voz e numa conversa com a Ana.
fn state() -> State {
    let mut s = signed_in();
    s.guilds = vec![guild(GUILD, ME)];
    s.channels.insert(gid(GUILD), vec![voice(ROOM, GUILD), voice(OTHER, GUILD)]);
    s.dms = vec![dm(DM, ANA, None)];
    s
}

/// Na chamada do canal de voz, na tentativa 1.
fn live() -> State {
    let mut s = state();
    s.join_voice(cid(ROOM));
    s.on_room(1, RoomEvent::Joined, at(0));
    s
}

fn join(channel: u128, attempt: u64, secs: u64) -> Effect {
    Effect::Join { channel: cid(channel), attempt, wait: Duration::from_secs(secs) }
}

fn tell(channel: Option<u128>, muted: bool, deafened: bool) -> Effect {
    Effect::Tell(ClientEvent::VoiceStateUpdate {
        channel_id: channel.map(cid),
        muted,
        deafened,
        screen: false,
        camera: false,
        away_ms: None,
    })
}

fn notice(text: &str) -> Effect {
    Effect::Notice(text.to_owned())
}

fn call(s: &State) -> view::Call {
    s.call_view(at(0)).unwrap()
}

fn phase(s: &State) -> Option<Phase> {
    s.call_view(at(0)).map(|c| c.phase)
}

fn in_room(id: u64, n: u128) -> Participante {
    let who = user(n);
    Participante {
        id: ParticipanteId(id),
        identidade: who.id.to_string(),
        nome: who.display_name,
        publicacoes: Vec::new(),
    }
}

fn ring(s: &mut State) -> Vec<Effect> {
    s.apply(ServerEvent::CallRing { channel_id: cid(DM), caller: user(ANA) }, at(0))
}

fn accepted(s: &mut State) -> Vec<Effect> {
    s.apply(ServerEvent::CallAccepted { channel_id: cid(DM) }, at(3))
}

fn ended(s: &mut State, reason: CallEndReason) -> Vec<Effect> {
    s.apply(ServerEvent::CallEnded { channel_id: cid(DM), reason }, at(9))
}

// --- Canal de voz ---------------------------------------------------------------------------

#[test]
fn a_voice_channel_opens_and_closes() {
    let mut s = state();
    assert!(!s.in_call());
    assert_eq!(s.join_voice(cid(99)), [], "canal que não existe");
    assert_eq!(s.join_voice(cid(ROOM)), [join(ROOM, 1, 0)]);
    assert!(s.in_call() && s.wants(1) && !s.wants(2));
    assert_eq!(phase(&s), Some(Phase::Joining));
    assert_eq!(s.tell_voice(), None, "ainda não entrou");
    assert_eq!(s.join_voice(cid(ROOM)), [], "já está entrando");

    let joined = s.on_room(1, RoomEvent::Joined, at(0));
    assert_eq!(joined, [Effect::Tune, tell(Some(ROOM), false, false)]);
    let shown = call(&s);
    assert_eq!((shown.title.as_str(), shown.place.as_str()), ("canal-11", "Turma 10"));
    assert_eq!((shown.phase, shown.person), (Phase::Live, None));

    assert_eq!(s.hang_up(), [Effect::CloseRoom, tell(None, false, false)]);
    assert!(!s.in_call() && s.call_view(at(0)).is_none());
    assert_eq!(s.hang_up(), []);
}

#[test]
fn another_channel_takes_the_place_of_the_first() {
    let mut s = live();
    let effects = s.join_voice(cid(OTHER));
    assert_eq!(effects, [Effect::CloseRoom, tell(None, false, false), join(OTHER, 2, 0)]);
    for late in [RoomEvent::Lost, RoomEvent::Joined] {
        assert_eq!(s.on_room(1, late, at(1)), [], "a sala antiga já não conta");
    }
    assert_eq!(phase(&s), Some(Phase::Joining));
}

#[test]
fn a_room_that_does_not_open_gives_the_reason() {
    let mut s = state();
    s.join_voice(cid(ROOM));
    assert_eq!(s.on_room(7, RoomEvent::Failed("x".into()), at(0)), [], "de outra tentativa");
    let effects = s.on_room(1, RoomEvent::Failed("sem resposta".into()), at(0));
    assert!(effects.contains(&notice("Não consegui entrar na chamada: sem resposta")));
    assert!(!s.in_call());
}

#[test]
fn the_server_can_take_you_out() {
    let mut s = live();
    assert_eq!(s.on_room(9, RoomEvent::Removed("x".into()), at(0)), []);
    assert!(s.in_call());
    let effects = s.on_room(1, RoomEvent::Removed("você entrou por outro aparelho".into()), at(0));
    let why = notice("Você saiu da chamada: você entrou por outro aparelho.");
    assert_eq!(effects, [Effect::CloseRoom, tell(None, false, false), why]);
    assert!(!s.in_call());
}

// --- A conexão ------------------------------------------------------------------------------

#[test]
fn a_dropped_call_tries_again_with_growing_waits_until_it_is_back() {
    let mut s = live();
    let since = at(5);
    let effects = s.on_room(1, RoomEvent::Lost, since);
    assert_eq!(effects, [Effect::GiveUp { since }, join(ROOM, 2, 1)]);
    assert_eq!(phase(&s), Some(Phase::Reconnecting));
    for (attempt, wait) in [(2, 2), (3, 4), (4, 8), (5, 16), (6, 16)] {
        let effects = s.on_room(attempt, RoomEvent::Failed("x".into()), at(6));
        assert_eq!(effects, [join(ROOM, attempt + 1, wait)], "um só prazo por queda");
    }
    s.on_room(7, RoomEvent::Joined, at(30));
    assert_eq!(phase(&s), Some(Phase::Live));
    assert_eq!(s.give_up(since), [], "já voltou");
    let effects = s.on_room(7, RoomEvent::Lost, at(40));
    assert_eq!(effects, [Effect::GiveUp { since: at(40) }, join(ROOM, 8, 1)], "do começo");
}

#[test]
fn after_five_minutes_away_the_call_ends() {
    let mut s = live();
    s.on_room(1, RoomEvent::Lost, at(5));
    assert_eq!(s.give_up(at(4)), [], "o prazo de outra queda");
    let effects = s.give_up(at(5));
    assert!(effects.contains(&notice("A chamada caiu: 5 minutos sem conseguir voltar.")));
    assert!(effects.contains(&Effect::CloseRoom) && !s.in_call());
}

#[test]
fn without_a_network_it_waits_for_one() {
    let mut s = live();
    assert_eq!(s.network_down(at(5)), [Effect::GiveUp { since: at(5) }]);
    assert_eq!(phase(&s), Some(Phase::Offline));
    assert_eq!(s.on_room(1, RoomEvent::Lost, at(6)), [], "tentar agora não adianta");
    assert_eq!(s.network_up(), [join(ROOM, 2, 0)]);
    assert_eq!(phase(&s), Some(Phase::Reconnecting));
    s.on_room(2, RoomEvent::Joined, at(8));
    assert_eq!(phase(&s), Some(Phase::Live));

    let mut s = state();
    assert_eq!((s.network_down(at(0)), s.network_up()), (vec![], vec![]), "fora de chamada");
    s.join_voice(cid(ROOM));
    assert_eq!(s.network_down(at(0)), [], "quem ainda entra não caiu");
}

#[test]
fn on_a_network_switch_the_old_room_stays_until_the_new_one_opens() {
    let mut s = live();
    s.on_room(1, RoomEvent::People(vec![in_room(5, ANA)]), at(0));
    assert_eq!(s.network_up(), [join(ROOM, 2, 0)]);
    assert_eq!(phase(&s), Some(Phase::Live), "a voz ainda corre pela antiga");
    let ana = HashSet::from([uid(ANA).to_string()]);
    s.on_room(1, RoomEvent::Speaking(ana), at(0));
    assert!(call(&s).people[1].speaking);
    s.on_room(9, RoomEvent::Speaking(HashSet::new()), at(0));
    assert!(call(&s).people[1].speaking, "de uma sala que já não conta");
    for (room, counts) in [(9, false), (1, true), (2, true)] {
        let people = RoomEvent::People(vec![in_room(5, ANA)]);
        assert_eq!(!s.on_room(room, people, at(0)).is_empty(), counts, "da sala {room}");
    }
    // O Nexus tira a conexão antiga quando a nova entra: não é ninguém expulsando você.
    assert_eq!(s.on_room(1, RoomEvent::Removed("outra entrou".into()), at(0)), []);
    s.on_room(2, RoomEvent::Joined, at(1));
    assert!(!call(&s).people[1].speaking, "recomeça a escutar");
    assert_eq!(phase(&s), Some(Phase::Live));

    // A nova falhou, com a antiga de pé: segue nela.
    s.network_up();
    assert_eq!(s.on_room(3, RoomEvent::Failed("x".into()), at(2)), []);
    assert_eq!(phase(&s), Some(Phase::Live));
    // A antiga cai com a nova a caminho: só espera.
    s.network_up();
    assert_eq!(s.on_room(2, RoomEvent::Lost, at(3)), []);
    assert_eq!(phase(&s), Some(Phase::Reconnecting));
    assert_eq!(
        s.on_room(4, RoomEvent::Failed("x".into()), at(4)),
        [join(ROOM, 5, 1)],
        "e se ela falhar, continua tentando"
    );
}

// --- Chamada privada ------------------------------------------------------------------------

#[test]
fn a_call_rings_is_answered_and_ends() {
    let mut s = live();
    assert_eq!(ring(&mut s), [Effect::RingOut { ring: 2 }]);
    assert_eq!(s.ringing_view().unwrap().name, "Ana");
    assert_eq!(call(&s).title, "canal-11", "tocar não tira você da sala");

    let effects = s.accept_call();
    assert_eq!(s.ringing_view(), None);
    let answer = Effect::AcceptCall(cid(DM));
    assert_eq!(effects, [Effect::CloseRoom, tell(None, false, false), answer], "sai do canal");
    assert_eq!(s.accept_call(), [], "um toque duplo atende uma vez só");
    let shown = call(&s);
    assert_eq!((shown.phase, shown.title.as_str()), (Phase::Joining, "Ana"));
    assert_eq!(shown.person.unwrap().name, "Ana");
    assert_eq!((shown.since_ms, shown.people.len()), (None, 0));
    assert_eq!(accepted(&mut s), [join(DM, 3, 0)]);
    assert_eq!(phase(&s), Some(Phase::Joining));
    assert_eq!(s.on_room(3, RoomEvent::Joined, at(4)), [Effect::Tune], "só o canal tem estado");
    let shown = call(&s);
    assert_eq!((shown.phase, shown.title.as_str()), (Phase::Live, "Ana"));
    assert_eq!(shown.since_ms, Some(at(3).timestamp_millis()));
    assert_eq!(s.tell_voice(), None);

    assert_eq!(ended(&mut s, CallEndReason::HungUp), [Effect::CloseRoom]);
    assert!(!s.in_call());
}

#[test]
fn hanging_up_tells_the_server() {
    let mut s = state();
    assert_eq!(s.place_call(cid(99), at(0)), [], "conversa que não existe");
    let effects = s.place_call(cid(DM), at(0));
    assert_eq!(effects, [Effect::RingOut { ring: 1 }, Effect::PlaceCall(cid(DM))]);
    assert_eq!(phase(&s), Some(Phase::Outgoing));
    assert_eq!(s.accept_call(), [], "quem ligou não atende");
    assert_eq!(s.decline_call(), []);
    assert_eq!(accepted(&mut s), [join(DM, 2, 0)]);
    assert_eq!(s.hang_up(), [Effect::CloseRoom, Effect::EndCall(cid(DM))]);
    assert_eq!(ended(&mut s, CallEndReason::HungUp), [], "o aviso do que você mesmo fez");
}

#[test]
fn a_call_can_be_refused_by_either_side() {
    let mut s = state();
    ring(&mut s);
    assert_eq!(s.decline_call(), [Effect::DeclineCall(cid(DM))]);
    assert!(!s.in_call());
    s.place_call(cid(DM), at(0));
    assert_eq!(ended(&mut s, CallEndReason::Declined), [notice("Ana recusou a chamada.")]);
    assert!(!s.in_call());
}

#[test]
fn calling_back_someone_who_is_calling_you_answers() {
    let mut s = state();
    ring(&mut s);
    assert_eq!(s.place_call(cid(DM), at(1)), [Effect::AcceptCall(cid(DM))]);
}

#[test]
fn one_private_call_at_a_time() {
    let mut s = state();
    s.dms.push(dm(21, BIA, None));
    s.place_call(cid(DM), at(0));
    assert_eq!(s.place_call(cid(21), at(0)), []);
    let other = ServerEvent::CallRing { channel_id: cid(21), caller: user(BIA) };
    assert_eq!(s.apply(other, at(0)), []);
    let end = ServerEvent::CallEnded { channel_id: cid(21), reason: CallEndReason::Missed };
    assert_eq!(s.apply(end, at(0)), []);
    assert_eq!(s.apply(ServerEvent::CallAccepted { channel_id: cid(21) }, at(0)), []);
    assert_eq!(s.call_refused(cid(21)), []);
    assert_eq!(call(&s).title, "Ana");
}

#[test]
fn your_own_call_from_another_device_does_not_ring() {
    let mut s = state();
    let mine = ServerEvent::CallRing { channel_id: cid(DM), caller: user(ME) };
    assert_eq!(s.apply(mine, at(0)), []);
    assert!(!s.in_call());
}

#[test]
fn answered_on_another_device_it_stops_ringing_here() {
    let mut s = live();
    ring(&mut s);
    assert_eq!(accepted(&mut s), []);
    assert_eq!(s.ringing_view(), None);
    assert_eq!(call(&s).title, "canal-11", "e o canal de voz continua");
}

#[test]
fn a_call_the_server_refuses_leaves_the_screen() {
    let mut s = state();
    s.place_call(cid(DM), at(0));
    assert_eq!(s.call_refused(cid(DM)), []);
    assert!(!s.in_call());
}

#[test]
fn a_ring_ends_alone_if_the_server_goes_quiet() {
    let mut s = state();
    s.place_call(cid(DM), at(0));
    assert_eq!(s.ring_out(9), [], "o prazo de outro toque");
    assert_eq!(s.ring_out(1), [notice("Ana não atendeu.")]);
    assert!(!s.in_call());
    ring(&mut s);
    assert_eq!(s.ring_out(2), []);
    assert!(!s.in_call(), "perdida: fica na conversa, sem aviso");
    ring(&mut s);
    s.accept_call();
    accepted(&mut s);
    assert_eq!(s.ring_out(3), []);
    assert!(s.in_call(), "atendida, o prazo não vale");
}

#[test]
fn coming_back_online_repeats_what_the_server_may_have_forgotten() {
    let mut s = live();
    ring(&mut s);
    assert!(s.connected().contains(&tell(Some(ROOM), false, false)));
    assert_eq!(s.ringing_view(), None, "o toque que ainda vale chega de novo");
    let mut s = state();
    s.place_call(cid(DM), at(0));
    s.connected();
    assert_eq!(phase(&s), Some(Phase::Outgoing), "o que você faz não some");
}

// --- Som ------------------------------------------------------------------------------------

#[test]
fn mute_and_deafen_reach_the_sound_and_the_others() {
    let mut s = live();
    assert_eq!(
        s.tuning(),
        Tuning { mic_open: true, silent: false, camera: false, ..Tuning::default() }
    );
    assert_eq!(s.toggle_mute(), [Effect::Tune, tell(Some(ROOM), true, false)]);
    assert!(!s.tuning().mic_open && !s.tuning().silent && call(&s).muted);
    assert_eq!(s.set_muted(true), [], "já está");
    assert_eq!(s.set_muted(false), [Effect::Tune, tell(Some(ROOM), false, false)]);
    s.toggle_deaf();
    assert!(!s.tuning().mic_open && s.tuning().silent && call(&s).deafened);
    let mut s = state();
    assert_eq!(s.toggle_mute(), [Effect::Tune], "fora do canal, ninguém precisa saber");
}

#[test]
fn a_carrier_call_silences_this_one_until_it_ends() {
    let mut s = live();
    assert_eq!(s.hold(true), [Effect::Tune]);
    assert!(!s.tuning().mic_open && s.tuning().silent);
    assert_eq!(phase(&s), Some(Phase::Held));
    s.hold(false);
    assert!(s.tuning().mic_open && !s.tuning().silent);
    s.hold(true);
    s.hang_up();
    s.join_voice(cid(ROOM));
    assert!(s.tuning().mic_open, "a próxima começa normal");
    s.hang_up();
    s.hold(true);
    assert!(!s.tuning().silent, "sem chamada, nada a segurar");
}

#[test]
fn each_voice_has_its_volume() {
    let mut s = live();
    assert_eq!(s.set_volume(uid(ANA), 50), [Effect::Tune]);
    let people = vec![in_room(5, ANA), in_room(6, BIA)];
    assert_eq!(s.on_room(1, RoomEvent::People(people), at(0)), [Effect::Tune]);
    assert_eq!(s.tuning().gains, [(ParticipanteId(5), 0.5), (ParticipanteId(6), 1.0)]);
    s.set_volume(uid(ANA), 900);
    assert_eq!(call(&s).people.iter().map(|p| p.volume).collect::<Vec<_>>(), [100, 200, 100]);
    s.set_volume(uid(ANA), 100);
    assert!(s.volumes.is_empty(), "o normal não ocupa lugar");
}

#[test]
fn the_sound_of_a_screen_has_its_own_volume() {
    let mut s = live();
    s.on_room(1, RoomEvent::People(vec![in_room(5, ANA), in_room(6, BIA)]), at(0));
    s.set_volume(uid(ANA), 50);
    assert_eq!(s.set_screen_volume(uid(ANA), 30), [Effect::Tune]);
    assert_eq!(s.tuning().gains, [(ParticipanteId(5), 0.5), (ParticipanteId(6), 1.0)]);
    assert_eq!(s.tuning().screen_gains, [(ParticipanteId(5), 0.3), (ParticipanteId(6), 1.0)]);
    let volumes =
        |s: &State| call(s).people.iter().map(|p| (p.volume, p.screen_volume)).collect::<Vec<_>>();
    assert_eq!(volumes(&s), [(100, 100), (50, 30), (100, 100)]);
    s.set_screen_volume(uid(ANA), 900);
    assert_eq!(volumes(&s)[1], (50, 200));
}

#[test]
fn the_waits_are_the_promised_ones() {
    assert_eq!(GIVE_UP, Duration::from_mins(5));
    // O servidor desiste antes, e a resposta dele tem 5 s para chegar.
    assert_eq!(RING_OUT, Duration::from_millis(RING_TIMEOUT_MS) + Duration::from_secs(5));
}

// --- Retrato --------------------------------------------------------------------------------

#[test]
fn the_people_come_with_who_speaks_and_who_is_muted() {
    let mut s = live();
    let state = |n, muted, deafened| VoiceState {
        user_id: uid(n),
        guild_id: gid(GUILD),
        channel_id: Some(cid(ROOM)),
        muted,
        deafened,
        screen: false,
        camera: false,
        join_sound: None,
        leave_sound: None,
        call_ms: Some(60_000),
        away_ms: (n == ANA).then_some(0),
    };
    s.apply(ServerEvent::VoiceStateUpdate(state(ANA, false, true)), at(0));
    // A sala mostra as pessoas antes de a voz abrir, e fora de ordem.
    s.on_room(1, RoomEvent::People(vec![in_room(6, BIA), in_room(5, ANA)]), at(0));
    let speaking = HashSet::from([uid(BIA).to_string(), uid(ME).to_string()]);
    assert_eq!(s.on_room(1, RoomEvent::Speaking(speaking), at(0)), []);
    let shown = call(&s);
    let people: Vec<_> = shown
        .people
        .iter()
        .map(|p| (p.name.as_str(), p.me, p.speaking, p.muted, p.deafened, p.away))
        .collect();
    let expected = [
        ("Eu Mesmo", true, true, false, false, false),
        ("Ana", false, false, true, true, true),
        ("bia", false, true, false, false, false),
    ];
    assert_eq!(people, expected);
    assert_eq!(shown.since_ms, Some(at(-60).timestamp_millis()), "a chamada já andava");

    // Todos saíram, e você continua: o contador também.
    s.apply(
        ServerEvent::VoiceStateUpdate(VoiceState { channel_id: None, ..state(ANA, false, false) }),
        at(5),
    );
    assert!(call(&s).since_ms.is_some());
    s.hang_up();
    s.apply(
        ServerEvent::VoiceStateUpdate(VoiceState { channel_id: None, ..state(ANA, false, false) }),
        at(6),
    );
    s.join_voice(cid(ROOM));
    assert_eq!(call(&s).since_ms, None, "essa acabou");
}

fn camera_told(effects: &[Effect]) -> Option<bool> {
    effects.iter().find_map(|e| match e {
        Effect::Tell(ClientEvent::VoiceStateUpdate { camera, .. }) => Some(*camera),
        _ => None,
    })
}

#[test]
fn the_camera_pauses_away_from_the_app_and_ends_with_the_call() {
    let mut s = live();
    assert!(!call(&s).people[0].camera);
    assert_eq!(camera_told(&s.set_camera(true)), Some(true));
    assert!(s.tuning().camera && call(&s).people[0].camera);
    assert!(s.set_camera(true).is_empty(), "já ligada");

    assert_eq!(camera_told(&s.set_away(true)), Some(false));
    assert!(!s.tuning().camera && call(&s).people[0].camera, "pausada, mas ligada");
    assert_eq!(camera_told(&s.set_away(false)), Some(true));
    assert!(s.tuning().camera);

    assert_eq!(camera_told(&s.hold(true)), Some(false), "uma ligação da operadora");
    assert_eq!(camera_told(&s.hold(false)), Some(true));

    s.hang_up();
    s.join_voice(cid(ROOM));
    assert!(!s.tuning().camera, "cada chamada começa sem ela");
}

#[test]
fn without_a_call_there_is_no_camera() {
    let mut s = state();
    assert!(s.set_camera(true).is_empty());
    assert!(!s.tuning().camera);
    assert!(s.set_away(true).is_empty(), "sem câmera, sair do app não muda a chamada");
}

#[test]
fn each_one_shows_only_what_they_publish() {
    use nexus_cliente::Publicacao;
    use nexus_proto::PublicacaoId;
    let mut s = live();
    let showing = |id, n, tipo| Participante {
        publicacoes: vec![Publicacao { id: PublicacaoId(id), tipo }],
        ..in_room(id, n)
    };
    let mut ana = showing(5, ANA, TipoDePublicacao::Tela);
    let bia = showing(6, BIA, TipoDePublicacao::Camera);
    s.on_room(1, RoomEvent::People(vec![ana.clone(), bia.clone()]), at(0));
    let shown: Vec<_> = call(&s).people.iter().map(|p| (p.screen, p.camera)).collect();
    assert_eq!(shown, [(false, false), (true, false), (false, true)]);

    let sound = |s: &State| call(s).people.iter().map(|p| p.screen_sound).collect::<Vec<_>>();
    assert_eq!(sound(&s), [false; 3], "uma tela pode vir sem som");
    ana.publicacoes.push(Publicacao { id: PublicacaoId(7), tipo: TipoDePublicacao::SomDaTela });
    s.on_room(1, RoomEvent::People(vec![ana, bia]), at(0));
    assert_eq!(sound(&s), [false, true, false]);
}

/// Quem entra depois vê há quanto tempo a chamada anda, não desde quando entrou.
#[test]
fn the_time_of_a_call_you_are_not_in_is_kept() {
    let mut s = state();
    let state = |n, channel, call_ms| VoiceState {
        user_id: uid(n),
        guild_id: gid(GUILD),
        channel_id: channel,
        muted: false,
        deafened: false,
        screen: false,
        camera: false,
        join_sound: None,
        leave_sound: None,
        call_ms,
        away_ms: None,
    };
    s.apply(ServerEvent::VoiceStateUpdate(state(ANA, Some(cid(ROOM)), Some(60_000))), at(0));
    s.apply(ServerEvent::VoiceStateUpdate(state(BIA, None, None)), at(1));
    s.join_voice(cid(ROOM));
    s.on_room(1, RoomEvent::Joined, at(2));
    assert_eq!(call(&s).since_ms, Some(at(-60).timestamp_millis()));
}

#[test]
fn a_new_photo_reaches_the_call_and_who_is_ringing() {
    let photo = |n| proto::AvatarId(uuid::Uuid::from_u128(n));
    let mut s = live();
    ring(&mut s);
    s.on_room(1, RoomEvent::People(vec![in_room(1, ANA), in_room(2, 77)]), at(0));
    for (who, n) in [(ANA, 90), (ME, 91)] {
        s.update_user(&User { avatar: Some(photo(n)), ..user(who) });
    }
    let shown: Vec<_> = call(&s).people.into_iter().map(|p| p.photo).collect();
    let of = |n| Some(photo(n).to_string());
    assert_eq!(shown, [of(91), of(90), None]);
    assert_eq!(s.ringing_view().unwrap().photo, of(90));
}
