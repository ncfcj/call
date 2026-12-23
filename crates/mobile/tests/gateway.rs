//! A conexão contra um servidor de mentira, que obedece ao teste: responde, cala ou recusa.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use call_mobile::gateway::{self, Command, Event, Timing};
use proto::{ChannelId, ClientEvent, ServerEvent, UserId};
use serde_json::json;
use tokio::sync::mpsc;

#[derive(Default)]
struct Fake {
    no_session: AtomicBool,
    /// Recusa abrir a conexão, como um servidor reiniciando.
    down: AtomicBool,
    no_hello: AtomicBool,
    /// Não responde aos sinais, como uma rede que sumiu.
    mute: AtomicBool,
    heartbeat_ms: AtomicU64,
    opened: AtomicUsize,
    closed: AtomicUsize,
    beats: AtomicUsize,
    got: Mutex<Vec<ClientEvent>>,
}

type Shared = Arc<Fake>;

async fn refresh(State(fake): State<Shared>) -> Response {
    if fake.no_session.load(SeqCst) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let user = json!({"id": UserId(uuid::Uuid::nil()), "username": "ana", "display_name": "Ana"});
    Json(json!({"access_token": "t", "expires_in": 900, "user": user})).into_response()
}

async fn ticket(State(fake): State<Shared>) -> Response {
    if fake.down.load(SeqCst) {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    Json(json!({"ticket": "x", "expires_in": 30})).into_response()
}

async fn ws(State(fake): State<Shared>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(move |socket| talk(fake, socket))
}

async fn talk(fake: Shared, mut socket: WebSocket) {
    fake.opened.fetch_add(1, SeqCst);
    let text = |event: &ServerEvent| Message::Text(serde_json::to_string(event).unwrap().into());
    if !fake.no_hello.load(SeqCst) {
        let hello = ServerEvent::Hello {
            heartbeat_interval_ms: fake.heartbeat_ms.load(SeqCst),
            user_id: UserId(uuid::Uuid::nil()),
            message_ttl_days: None,
            admin: false,
        };
        let _ = socket.send(text(&hello)).await;
    }
    while let Some(Ok(message)) = socket.recv().await {
        let Message::Text(json) = message else { continue };
        let event: ClientEvent = serde_json::from_str(&json).unwrap();
        if event == ClientEvent::Heartbeat {
            fake.beats.fetch_add(1, SeqCst);
            if !fake.mute.load(SeqCst) {
                let _ = socket.send(text(&ServerEvent::HeartbeatAck)).await;
            }
        } else {
            fake.got.lock().unwrap().push(event);
        }
    }
    fake.closed.fetch_add(1, SeqCst);
}

struct Rig {
    fake: Shared,
    commands: Option<mpsc::UnboundedSender<Command>>,
    events: Arc<Mutex<Vec<Event>>>,
    task: tokio::task::JoinHandle<()>,
}

const TIMING: Timing = Timing {
    open: Duration::from_millis(400),
    answer: Duration::from_millis(200),
    back: Duration::from_millis(300),
};

impl Rig {
    /// Liga a conexão a um servidor já no estado que `prepare` deixou.
    async fn start(heartbeat_ms: u64, prepare: impl FnOnce(&Fake)) -> Self {
        let fake = Shared::default();
        fake.heartbeat_ms.store(heartbeat_ms, SeqCst);
        prepare(&fake);
        let app = Router::new()
            .route("/auth/refresh", post(refresh))
            .route("/ws/ticket", post(ticket))
            .route("/ws", get(ws))
            .with_state(fake.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(axum::serve(listener, app).into_future());
        let events = Arc::new(Mutex::new(Vec::new()));
        let (commands, queue) = mpsc::unbounded_channel();
        let log = events.clone();
        let task = tokio::spawn(gateway::run(ApiClient::new(url), queue, TIMING, move |e| {
            log.lock().unwrap().push(e);
        }));
        Self { fake, commands: Some(commands), events, task }
    }

    fn tell(&self, command: Command) {
        self.commands.as_ref().unwrap().send(command).unwrap();
    }

    fn count(&self, wanted: &Event) -> usize {
        self.events.lock().unwrap().iter().filter(|e| *e == wanted).count()
    }

    /// Espera `f` valer; o teste falha se demorar.
    async fn until(&self, what: &str, f: impl Fn(&Self) -> bool) -> Duration {
        let start = Instant::now();
        while !f(self) {
            let events = self.events.lock().unwrap().clone();
            assert!(start.elapsed() < Duration::from_secs(5), "{what}: {events:?}");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        start.elapsed()
    }

    async fn connected(&self, times: usize) -> Duration {
        self.until("conectar", |r| r.count(&Event::Connected) >= times).await
    }

    fn opened(&self) -> usize {
        self.fake.opened.load(SeqCst)
    }

    fn closed(&self) -> usize {
        self.fake.closed.load(SeqCst)
    }
}

async fn pause(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

#[tokio::test]
async fn it_connects_with_the_saved_session_and_keeps_beating() {
    let rig = Rig::start(100, |_| {}).await;
    rig.connected(1).await;
    pause(650).await;
    let beats = rig.fake.beats.load(SeqCst);
    assert!((4..=6).contains(&beats), "um sinal a cada 100 ms, foram {beats}");
    assert_eq!(rig.opened(), 1, "as respostas mantêm a conexão, que passou do prazo de abrir");
    let events = rig.events.lock().unwrap().clone();
    assert_eq!(events[0], Event::Connecting);
    assert!(matches!(&events[1], Event::Me(me) if me.username == "ana"));
    assert_eq!(events[2], Event::Connected);
    assert!(matches!(events[3], Event::Server(ServerEvent::Hello { .. })));
}

#[tokio::test]
async fn a_silent_network_is_noticed_and_the_connection_replaced() {
    let rig = Rig::start(100, |f| f.mute.store(true, SeqCst)).await;
    rig.connected(1).await;
    let took = rig.until("notar", |r| r.count(&Event::Waiting { in_secs: 2 }) == 1).await;
    assert!(took >= Duration::from_millis(250), "sinal em 100 ms e mais 200 de espera: {took:?}");
    assert!(took < Duration::from_millis(900), "{took:?}");
    rig.fake.mute.store(false, SeqCst);
    let took = rig.connected(2).await;
    assert!(took >= Duration::from_millis(800), "espera antes de voltar: {took:?}");
}

#[tokio::test]
async fn a_server_that_never_says_hello_is_left() {
    let rig = Rig::start(60_000, |f| f.no_hello.store(true, SeqCst)).await;
    rig.until("desistir", |r| r.closed() == 1).await;
    // A troca de rede não manda sinal antes do HELLO.
    assert_eq!(rig.fake.beats.load(SeqCst), 0);
    assert_eq!(rig.count(&Event::Connected), 0);
}

#[tokio::test]
async fn behind_another_app_it_sleeps_and_wakes_at_once() {
    let rig = Rig::start(60_000, |_| {}).await;
    rig.connected(1).await;
    rig.tell(Command::Back);
    pause(150).await;
    rig.tell(Command::Front);
    pause(400).await;
    assert_eq!(rig.closed(), 0, "voltou antes do prazo");
    assert_eq!(rig.fake.beats.load(SeqCst), 1, "ao voltar, confere se a conexão vive");

    rig.tell(Command::Back);
    let took = rig.until("dormir", |r| r.closed() == 1).await;
    assert!(took >= Duration::from_millis(250), "{took:?}");
    rig.tell(Command::NetworkChanged);
    pause(300).await;
    assert_eq!(rig.opened(), 1, "dormindo, a rede não acorda");
    rig.tell(Command::Front);
    let took = rig.connected(2).await;
    assert!(took < Duration::from_millis(500), "sem espera: {took:?}");
    pause(400).await;
    assert_eq!(rig.closed(), 1, "acordado, fica");
}

#[tokio::test]
async fn going_back_while_waiting_still_ends_asleep() {
    let rig = Rig::start(60_000, |f| f.down.store(true, SeqCst)).await;
    let waiting = |r: &Rig| {
        r.events.lock().unwrap().iter().filter(|e| matches!(e, Event::Waiting { .. })).count()
    };
    rig.until("cair", |r| waiting(r) == 1).await;
    rig.tell(Command::Back);
    pause(50).await;
    rig.fake.down.store(false, SeqCst);
    rig.tell(Command::NetworkChanged);
    let took = rig.connected(1).await;
    assert!(took < Duration::from_millis(500), "a rede nova vale tentar já: {took:?}");
    // O prazo de dormir conta de quando conectou: antes dele, ainda dá para receber algo.
    let took = rig.until("dormir", |r| r.closed() == 1).await;
    assert!(took >= Duration::from_millis(200), "{took:?}");
    pause(100).await;
    assert_eq!(rig.opened(), 1);
}

#[tokio::test]
async fn each_failure_waits_longer_and_the_front_starts_over() {
    let rig = Rig::start(60_000, |f| f.down.store(true, SeqCst)).await;
    let last = |r: &Rig| {
        r.events.lock().unwrap().iter().rev().find_map(|e| match e {
            Event::Waiting { in_secs } => Some(*in_secs),
            _ => None,
        })
    };
    rig.until("a segunda espera", |r| last(r) == Some(3)).await;
    rig.tell(Command::Send(ClientEvent::Heartbeat));
    pause(50).await;
    assert_eq!(last(&rig), Some(3), "mandar algo não apressa");
    rig.tell(Command::Front);
    rig.until("a primeira de novo", |r| last(r) == Some(2)).await;
}

#[tokio::test]
async fn a_new_network_checks_the_connection_right_away() {
    let rig = Rig::start(60_000, |_| {}).await;
    rig.connected(1).await;
    rig.fake.mute.store(true, SeqCst);
    rig.tell(Command::NetworkChanged);
    let took = rig.until("cair", |r| r.closed() == 1).await;
    assert!(took < Duration::from_millis(600), "{took:?}");
    assert_eq!(rig.fake.beats.load(SeqCst), 1);
}

#[tokio::test]
async fn events_reach_the_server_and_a_refused_session_ends_it() {
    let rig = Rig::start(60_000, |_| {}).await;
    rig.connected(1).await;
    let typing = ClientEvent::TypingStart { channel_id: ChannelId(uuid::Uuid::nil()) };
    rig.tell(Command::Send(typing.clone()));
    rig.until("chegar", |r| !r.fake.got.lock().unwrap().is_empty()).await;
    assert_eq!(*rig.fake.got.lock().unwrap(), [typing]);

    let rig = Rig::start(60_000, |f| f.no_session.store(true, SeqCst)).await;
    rig.until("recusar", |r| r.task.is_finished()).await;
    assert_eq!(*rig.events.lock().unwrap(), [Event::Connecting, Event::SignedOut]);
}

#[tokio::test]
async fn it_stops_when_nobody_commands_it() {
    let mut rig = Rig::start(60_000, |_| {}).await;
    rig.connected(1).await;
    rig.commands = None;
    rig.until("fechar", |r| r.closed() == 1 && r.task.is_finished()).await;

    let mut rig = Rig::start(60_000, |f| f.down.store(true, SeqCst)).await;
    rig.until("cair", |r| r.events.lock().unwrap().len() >= 3).await;
    rig.commands = None;
    let took = rig.until("parar de esperar", |r| r.task.is_finished()).await;
    assert!(took < Duration::from_millis(500), "{took:?}");
}
