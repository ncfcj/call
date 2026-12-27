//! O caminho entre o app, a chamada e o som, sem rede nenhuma. O caminho inteiro está em `tests/`.

use nexus_cliente::ParticipanteId;
use tempfile::TempDir;

use super::*;
use crate::{
    state::fixtures::{BIA, ME, cid, gid, guild, signed_in, user, voice},
    view::CallPhase,
};

const GUILD: u128 = 10;
const ROOM: u128 = 11;

#[derive(Default)]
struct Notices(Mutex<Vec<String>>);

impl Watcher for Notices {
    fn changed(&self) {}
    fn call_changed(&self) {}
    fn notice(&self, text: String) {
        lock(&self.0).push(text);
    }
    fn keep_session(&self, _: Option<String>) {}
}

struct Opened {
    app: CallApp,
    session: Arc<Session>,
    notices: Arc<Notices>,
    _dir: TempDir,
}

/// O app aberto com um canal de voz, num servidor que não responde.
fn open() -> Opened {
    let mut state = signed_in();
    state.guilds = vec![guild(GUILD, ME)];
    state.channels.insert(gid(GUILD), vec![voice(ROOM, GUILD)]);
    let dir = TempDir::new().unwrap();
    let notices = Arc::<Notices>::default();
    let core = Arc::new(Core {
        url: "http://127.0.0.1:1".into(),
        device: String::new(),
        dir: dir.path().into(),
        watcher: notices.clone(),
        session: Mutex::default(),
        disk: Mutex::default(),
        microphone: AtomicBool::default(),
    });
    core.start(core.api(), state);
    let session = core.session().unwrap();
    Opened { app: CallApp { core }, session, notices, _dir: dir }
}

impl Opened {
    /// A tentativa 1 de entrar no canal, sem ninguém tentando de verdade.
    fn joining(&self) {
        lock(&self.session.state).join_voice(cid(ROOM));
    }

    fn room(&self, event: RoomEvent) {
        self.app.core.on_room(&self.session, 1, event);
    }

    fn phase(&self) -> CallPhase {
        self.app.call().unwrap().phase
    }
}

#[test]
fn the_sound_opens_with_the_room_and_follows_the_choices() {
    let o = open();
    let audio = || o.session.phone.audio();
    o.joining();
    let bia = nexus_cliente::Participante {
        id: ParticipanteId(5),
        identidade: user(BIA).id.to_string(),
        nome: "bia".into(),
        publicacoes: Vec::new(),
    };
    o.room(RoomEvent::People(vec![bia]));
    assert_eq!(audio(), None, "a sala ainda não abriu");
    o.room(RoomEvent::Joined);
    assert_eq!(audio(), Some((false, false)), "sem licença, só ouve");
    o.app.microphone(true);
    assert_eq!(audio(), Some((true, false)));
    o.app.set_own_cleaning(true);
    assert_eq!(audio(), Some((true, true)));

    let sound = &o.session.phone.line.sound;
    let now = || (sound.mic_open.load(SeqCst), sound.deafened.load(SeqCst));
    assert_eq!(now(), (true, false));
    o.app.set_muted(true);
    assert_eq!(now(), (false, false));
    o.app.set_muted(false);
    o.app.toggle_deaf();
    assert_eq!(now(), (false, true));
    o.app.toggle_deaf();
    o.app.hold(true);
    assert_eq!(now(), (false, true), "na ligação da operadora");
    o.app.hold(false);
    assert_eq!(now(), (true, false));
}

#[test]
fn a_call_waits_for_the_network() {
    let o = open();
    o.joining();
    o.room(RoomEvent::Joined);
    o.app.network_down();
    assert_eq!(o.phase(), CallPhase::Offline);
    o.app.network_up();
    assert_eq!(o.phase(), CallPhase::Reconnecting);
}

#[test]
fn off_the_screen_only_a_call_keeps_the_connection() {
    let o = open();
    let awake = || o.session.awake.load(SeqCst);
    o.app.set_muted(false);
    assert!(awake(), "na tela");
    o.app.back();
    assert!(!awake());
    o.app.front();
    o.joining();
    o.app.back();
    assert!(awake(), "em chamada");
    o.app.hang_up();
    assert!(!awake());
}

#[test]
fn a_refused_call_says_why() {
    let o = open();
    let answer = Err(ApiError::Status(500));
    assert!(o.app.core.answered(&o.session, cid(ROOM), answer).is_err());
    assert_eq!(lock(&o.notices.0).len(), 1);
}

#[test]
fn what_is_left_for_later_happens() {
    let o = open();
    o.joining();
    o.app.core.later(&o.session, Duration::from_millis(20), State::hang_up);
    assert!(o.app.call().is_some(), "ainda não");
    std::thread::sleep(Duration::from_secs(1));
    assert!(o.app.call().is_none());
}

#[test]
fn the_videos_go_through_the_open_account() {
    let o = open();
    assert!(o.app.open_video("bia".into(), VideoKind::Camera).is_some());
    assert!(Arc::ptr_eq(&o.app.film().unwrap(), &o.session.phone.film));
    o.joining();
    o.room(RoomEvent::Joined);
    let mine = || o.app.call().unwrap().people[0].camera;
    o.app.set_camera(true);
    assert!(mine());
    o.app.set_camera(false);
    assert!(!mine());
}
