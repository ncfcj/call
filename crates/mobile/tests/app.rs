//! O app inteiro, sem a tela, contra o servidor do Call de verdade numa porta livre.

use std::{
    net::SocketAddr,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

use api_client::ApiClient;
use axum::{
    extract::Request,
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::IntoResponse,
};
use call_mobile::{
    app::{AppError, CallApp, Watcher},
    view::{Connection, Delivery, Stage},
};
use call_server::{routes, state::AppState};
use proto::{ChannelKind, CreateChannelRequest, CreateInviteRequest, InviteDuration, LoginRequest};
use sqlx::PgPool;
use tempfile::TempDir;
use tokio::task::JoinHandle;

#[path = "app/call.rs"]
mod call;

static MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

struct Server {
    db: PgPool,
    addr: SocketAddr,
    task: JoinHandle<std::io::Result<()>>,
    /// Recusa todos os pedidos, como com a sessão acabada.
    refuse: Arc<AtomicBool>,
}

impl Server {
    async fn start(db: PgPool) -> Self {
        Self::on(db, "127.0.0.1:0".parse().unwrap()).await
    }

    async fn on(db: PgPool, addr: SocketAddr) -> Self {
        Self::with(db, addr, |_| {}).await
    }

    /// `adjust` muda o servidor antes de ele subir, sabendo o endereço dele.
    async fn with(db: PgPool, addr: SocketAddr, adjust: impl FnOnce(&mut AppState)) -> Self {
        let origin = vec![HeaderValue::from_static("http://localhost:8080")];
        let secret = "segredo-de-teste-com-mais-de-32-bytes";
        let mut state = AppState::new(db.clone(), secret, false, origin, None, 30);
        adjust(&mut state);
        let refuse = Arc::<AtomicBool>::default();
        let flag = refuse.clone();
        let gate = middleware::from_fn(move |request: Request, next: Next| {
            let refused = flag.load(SeqCst);
            async move {
                if refused {
                    StatusCode::UNAUTHORIZED.into_response()
                } else {
                    next.run(request).await
                }
            }
        });
        let app =
            routes::router(state).layer(gate).into_make_service_with_connect_info::<SocketAddr>();
        let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(axum::serve(listener, app).into_future());
        Self { db, addr, task, refuse }
    }

    fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// A conta de `name`, por fora do app (como o PC dela).
    async fn desktop(&self, name: &str) -> ApiClient {
        let api = ApiClient::new(self.url());
        let login = LoginRequest { login: format!("login_{name}"), password: PASSWORD.clone() };
        api.login(&login).await.unwrap();
        api
    }
}

/// A mesma para todas as contas do teste, sorteada a cada execução.
static PASSWORD: LazyLock<String> = LazyLock::new(|| uuid::Uuid::now_v7().to_string());

/// O lado do Kotlin: guarda a sessão e anota os avisos.
#[derive(Default)]
struct Phone {
    session: Mutex<Option<String>>,
    notices: Mutex<Vec<String>>,
}

impl Watcher for Phone {
    fn changed(&self) {}
    fn call_changed(&self) {}
    fn notice(&self, text: String) {
        self.notices.lock().unwrap().push(text);
    }
    fn keep_session(&self, session: Option<String>) {
        *self.session.lock().unwrap() = session;
    }
}

struct Device {
    app: Arc<CallApp>,
    phone: Arc<Phone>,
    dir: TempDir,
}

impl Device {
    fn new(server: &Server) -> Self {
        Self::open(server, TempDir::new().unwrap(), Arc::default())
    }

    fn open(server: &Server, dir: TempDir, phone: Arc<Phone>) -> Self {
        let session = phone.session.lock().unwrap().clone();
        let path = dir.path().to_str().unwrap().to_owned();
        let app = CallApp::new(server.url(), path, session, phone.clone());
        Self { app, phone, dir }
    }

    /// Fecha o app e abre de novo, no mesmo celular.
    fn reopen(self, server: &Server) -> Self {
        self.app.back();
        Self::open(server, self.dir, self.phone)
    }

    async fn registered(server: &Server, name: &str) -> Self {
        let device = Self::new(server);
        let login = format!("login_{name}");
        let shown = name.to_uppercase();
        device
            .app
            .register(login, name.into(), shown, PASSWORD.clone(), String::new())
            .await
            .unwrap();
        device.online().await;
        device
    }

    async fn online(&self) {
        self.until("conectar", |a| a.home().is_some_and(|h| h.connection == Connection::Online))
            .await;
    }

    async fn until(&self, what: &str, f: impl Fn(&CallApp) -> bool) {
        let start = Instant::now();
        while !f(&self.app) {
            assert!(start.elapsed() < Duration::from_secs(8), "{what}: {:#?}", self.app.home());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    fn texts(&self, channel: &str) -> Vec<String> {
        let chat = self.app.chat(channel);
        chat.map(|c| c.messages.into_iter().map(|m| m.text).collect()).unwrap_or_default()
    }

    fn notices(&self) -> Vec<String> {
        self.phone.notices.lock().unwrap().clone()
    }

    fn saved(&self) -> bool {
        std::fs::read_dir(self.dir.path()).unwrap().next().is_some()
    }

    /// Fica amigo de `other` e abre a conversa.
    async fn befriend(&self, other: &Self) -> String {
        let name = other.app.home().unwrap().me.username;
        self.app.add_friend(format!(" @{name} ")).await.unwrap();
        other.until("o pedido", |a| a.home().unwrap().incoming.len() == 1).await;
        let me = self.app.home().unwrap().me.id;
        other.app.accept_friend(me).await.unwrap();
        self.until("a amizade", |a| a.home().unwrap().friends.len() == 1).await;
        let friend = self.app.home().unwrap().friends.remove(0).id;
        self.app.open_dm(friend).await.unwrap()
    }
}

fn text(err: &AppError) -> &str {
    let AppError::Refused { text } = err;
    text
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn an_account_opens_survives_closing_the_app_and_ends_on_logout(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::new(&server);
    assert_eq!(ana.app.stage(), Stage::Entrance);
    assert_eq!(ana.app.home(), None);
    let err = ana.app.login("login_ana".into(), PASSWORD.clone()).await.unwrap_err();
    assert!(!text(&err).is_empty());
    assert_eq!(ana.app.stage(), Stage::Entrance);

    let ana = Device::registered(&server, "ana").await;
    assert_eq!(ana.app.stage(), Stage::Home);
    assert_eq!(ana.app.home().unwrap().me.name, "ANA");
    let first = ana.phone.session.lock().unwrap().clone();
    assert!(first.is_some());

    ana.until("gravar sozinho, sem esperar o app ir para trás", |_| ana.saved()).await;

    let ana = ana.reopen(&server);
    assert_eq!(ana.app.stage(), Stage::Home, "abre com o que estava no celular");
    ana.online().await;
    let second = ana.phone.session.lock().unwrap().clone();
    assert!(second.is_some() && second != first, "o cookie novo foi guardado");

    // Sem nada guardado, a sessão sozinha basta.
    std::fs::remove_dir_all(ana.dir.path()).unwrap();
    std::fs::create_dir(ana.dir.path()).unwrap();
    let session = ana.phone.clone();
    let ana = Device::open(&server, TempDir::new().unwrap(), session);
    assert_eq!(ana.app.stage(), Stage::Opening);
    ana.online().await;
    ana.app.back();
    assert!(ana.saved());

    ana.app.logout().await;
    assert_eq!(ana.app.stage(), Stage::Entrance);
    assert_eq!(*ana.phone.session.lock().unwrap(), None);
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert!(!ana.saved(), "nada da conta fica no celular");
    assert!(ana.notices().is_empty(), "sair não é a sessão acabar");
    ana.app.login("login_ana".into(), PASSWORD.clone()).await.unwrap();
    ana.online().await;
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn the_signup_code_reaches_the_server(db: PgPool) {
    let server = Server::with(db, "127.0.0.1:0".parse().unwrap(), |s| {
        s.signup_code = Some("entra".into());
    })
    .await;
    let ana = Device::new(&server);
    let register = |code: &str| {
        let (login, name) = ("login_ana".into(), "Ana".into());
        ana.app.register(login, "ana".into(), name, PASSWORD.clone(), code.into())
    };
    let err = register("").await.unwrap_err();
    assert_eq!(text(&err), "código de convite inválido");
    register(" entra ").await.unwrap();
    assert_eq!(ana.app.stage(), Stage::Home);
}

/// O servidor recusa a sessão no meio do uso, e não só ao conectar.
#[sqlx::test(migrator = "MIGRATIONS")]
async fn a_session_refused_by_a_request_ends_too(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    server.refuse.store(true, SeqCst);
    ana.app.open_dm(uuid::Uuid::nil().to_string()).await.unwrap_err();
    assert_eq!(ana.app.stage(), Stage::Entrance);
    // O aviso vem logo depois de a tela mudar.
    ana.until("avisar", |_| !ana.notices().is_empty()).await;
    assert_eq!(ana.notices(), ["Sua sessão acabou. Entre de novo."]);
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn a_refused_session_goes_back_to_the_entrance_once(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    ana.app.back();
    assert!(ana.saved());
    sqlx::query("UPDATE refresh_tokens SET revoked_at = now()").execute(&server.db).await.unwrap();
    let ana = ana.reopen(&server);
    ana.until("sair", |a| a.stage() == Stage::Entrance).await;
    // O aviso vem logo depois de a tela mudar.
    ana.until("avisar", |_| !ana.notices().is_empty()).await;
    assert_eq!(ana.notices(), ["Sua sessão acabou. Entre de novo."]);
    assert_eq!(*ana.phone.session.lock().unwrap(), None);
    assert!(!ana.saved());
    // Sem sessão, nenhum resto da conta anterior fica.
    std::fs::write(ana.dir.path().join("estado.json"), "{}").unwrap();
    let ana = Device::open(&server, ana.dir, ana.phone);
    assert!(!ana.saved());
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn reading_on_one_device_clears_the_other(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    bia.app.send(&channel, "uma".into()).unwrap();
    ana.until("receber", |a| a.home().unwrap().pending == 1).await;

    // Um celular novo na conta: a não lida aparece nele também, vinda do servidor.
    ana.app.show_chat(Some(channel.clone()));
    let pc = server.desktop("ana").await;
    let marks = || async { pc.reads().await.unwrap().remove(0) };
    while marks().await.read.is_none() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    ana.app.show_chat(None);
    bia.app.send(&channel, "duas".into()).unwrap();
    ana.until("a segunda", |a| a.home().unwrap().pending == 1).await;
    let new = Device::new(&server);
    new.app.login("login_ana".into(), PASSWORD.clone()).await.unwrap();
    new.until("a mesma conta", |a| a.home().is_some_and(|h| h.pending == 1)).await;

    new.app.show_chat(Some(channel));
    ana.until("ler no outro", |a| a.home().unwrap().pending == 0).await;
    assert_eq!(marks().await.unread, None);
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn friends_talk_and_see_what_is_unread(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;

    ana.app.draft(&channel, "o".into());
    assert_eq!(ana.app.chat(&channel).unwrap().draft, "o");
    ana.app.send(&channel, "oi, Bia".into()).unwrap();
    let chat = ana.app.chat(&channel).unwrap();
    assert_eq!((chat.messages.len(), chat.draft.as_str()), (1, ""));
    ana.until("entregar", |a| {
        let chat = a.chat(&channel).unwrap();
        chat.messages.len() == 1 && chat.messages[0].delivery == Delivery::Sent
    })
    .await;

    bia.until("receber", |a| a.home().unwrap().pending == 1).await;
    let row = bia.app.home().unwrap().conversations.remove(0);
    assert_eq!(
        (row.channel.as_str(), row.preview.as_str(), row.unread),
        (channel.as_str(), "oi, Bia", 1)
    );
    bia.app.show_chat(Some(channel.clone()));
    assert_eq!(bia.app.home().unwrap().pending, 0);
    bia.app.draft(&channel, "e".into());
    ana.until("ver digitando", |a| a.chat(&channel).unwrap().typing.is_some()).await;
    bia.app.send(&channel, "e aí".into()).unwrap();
    ana.until("a resposta", |a| a.home().unwrap().pending == 1).await;
    assert_eq!(ana.texts(&channel), ["oi, Bia", "e aí"]);

    let err = ana.app.send(&channel, "   ".into()).unwrap_err();
    assert_eq!(text(&err), "a mensagem não pode ficar vazia");
    assert!(ana.app.send("não é id", "oi".into()).is_err());

    let friend = ana.app.home().unwrap().friends.remove(0).id;
    ana.app.unfriend(friend).await.unwrap();
    assert!(ana.app.home().unwrap().friends.is_empty());
    bia.until("desfazer", |a| a.chat(&channel).unwrap().blocked.is_some()).await;
    // Recusado pelo servidor: fica na conversa como não enviada, e o motivo aparece.
    ana.app.send(&channel, "ainda?".into()).unwrap();
    ana.until("recusar", |a| {
        a.chat(&channel).unwrap().messages.last().unwrap().delivery == Delivery::Failed
    })
    .await;
    ana.until("avisar", |_| ana.notices().len() == 1).await;
    let id = ana.app.chat(&channel).unwrap().messages.last().unwrap().id.clone();
    ana.app.send(&channel, "e agora?".into()).unwrap();
    ana.until("recusar a segunda", |_| ana.notices().len() == 2).await;
    let second = ana.app.chat(&channel).unwrap().messages.last().unwrap().id.clone();
    assert_ne!(id, second);
    ana.app.discard(&second);
    assert_eq!(ana.texts(&channel).last().unwrap(), "ainda?", "só a escolhida sai");
    ana.app.discard(&id);
    assert_eq!(ana.texts(&channel).len(), 2);
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn requests_can_be_refused_and_cancelled(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let err = ana.app.add_friend("ninguem".into()).await.unwrap_err();
    assert!(!text(&err).is_empty());
    ana.app.add_friend("bia".into()).await.unwrap();
    let asked = ana.app.home().unwrap().outgoing.remove(0);
    assert_eq!(asked.username, "bia");
    bia.until("o pedido", |a| a.home().unwrap().incoming.len() == 1).await;
    let caio = Device::registered(&server, "caio").await;
    caio.app.add_friend("bia".into()).await.unwrap();
    bia.until("os dois pedidos", |a| a.home().unwrap().incoming.len() == 2).await;
    bia.app.drop_request(ana.app.home().unwrap().me.id).await.unwrap();
    let left = bia.app.home().unwrap().incoming;
    assert_eq!(left.len(), 1, "só o recusado sai");
    assert_eq!(left[0].username, "caio");
    ana.until("a recusa", |a| a.home().unwrap().outgoing.is_empty()).await;
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn nothing_is_lost_while_the_network_is_away(db: PgPool) {
    let server = Server::start(db.clone()).await;
    let addr = server.addr;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    ana.app.send(&channel, "antes".into()).unwrap();
    bia.until("receber", |a| a.home().unwrap().pending == 1).await;
    drop(bia);

    // O servidor some com a Ana de app fechado, e ela abre e escreve sem rede.
    server.task.abort();
    let _ = server.task.await;
    let offline = Server {
        db: db.clone(),
        addr,
        task: tokio::spawn(async { Ok(()) }),
        refuse: Arc::default(),
    };
    let ana = ana.reopen(&offline);
    assert_eq!(ana.texts(&channel), ["antes"], "o que já estava no celular aparece");
    ana.app.send(&channel, "sem rede".into()).unwrap();
    let failed = |a: &CallApp| {
        a.chat(&channel).unwrap().messages.last().unwrap().delivery == Delivery::Failed
    };
    ana.until("falhar", failed).await;
    let err = ana.app.add_friend("caio".into()).await.unwrap_err();
    assert!(text(&err).starts_with("Sem conexão"), "{err}");
    assert_eq!(ana.app.stage(), Stage::Home, "sem rede não é sessão acabada");
    assert!(ana.notices().is_empty());

    // Já esperando bastante entre uma tentativa e outra.
    ana.until("esperar mais", |a| {
        a.home().unwrap().connection == Connection::Waiting { in_secs: 3 }
    })
    .await;
    let start = Instant::now();
    let server = Server::on(db, addr).await;
    let bia = server.desktop("bia").await;
    let id = bia.dms().await.unwrap()[0].channel_id;
    bia.send_message(id, "chegou enquanto isso").await.unwrap();
    ana.app.network_changed();
    ana.online().await;
    assert!(start.elapsed() < Duration::from_millis(1500), "não esperou: {:?}", start.elapsed());
    ana.until("alcançar", |a| {
        a.chat(&channel).unwrap().messages.iter().any(|m| m.text == "chegou enquanto isso")
    })
    .await;
    let last = ana.app.chat(&channel).unwrap().messages.last().unwrap().id.clone();
    ana.app.resend(&last);
    ana.until("sair", |a| !failed(a)).await;
    ana.until("entregar", |a| {
        a.chat(&channel).unwrap().messages.iter().all(|m| m.delivery == Delivery::Sent)
    })
    .await;
    assert_eq!(ana.texts(&channel), ["antes", "chegou enquanto isso", "sem rede"]);
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn a_guild_opens_by_invite_with_its_history(db: PgPool) {
    let server = Server::start(db).await;
    let _bia = Device::registered(&server, "bia").await;
    let ana = Device::registered(&server, "ana").await;
    let bia = server.desktop("bia").await;
    let guild = bia.create_guild("Turma").await.unwrap().id;
    let channel = CreateChannelRequest { name: "papo".into(), kind: ChannelKind::Text };
    let papo = bia.create_channel(guild, &channel).await.unwrap().id;
    let author = bia.refresh().await.unwrap().id;
    // Direto no banco: pela API, o limite de envio seguraria o teste.
    for n in 0..60_u32 {
        sqlx::query(
            "INSERT INTO messages (id, channel_id, author_id, content) VALUES ($1, $2, $3, $4)",
        )
        .bind(uuid::Uuid::from_u128(u128::from(n) + 1))
        .bind(papo.0)
        .bind(author.0)
        .bind(format!("m{n}"))
        .execute(&server.db)
        .await
        .unwrap();
    }
    let ask =
        CreateInviteRequest { expires_in: InviteDuration::OneHour, max_uses: None, note: None };
    let code = bia.create_invite(guild, &ask).await.unwrap().code;

    assert!(ana.app.join_guild("errado".into()).await.is_err());
    let id = ana.app.join_guild(format!(" {code} ")).await.unwrap();
    assert_eq!(id, guild.to_string());
    ana.app.visit_guild(&id);
    ana.until("a página", |a| a.guild(&id).is_some_and(|g| g.loaded && g.members.len() == 2)).await;
    // Inscrita: a mensagem nova chega sem abrir o canal.
    tokio::time::sleep(Duration::from_millis(300)).await;
    bia.send_message(papo, "viva").await.unwrap();
    ana.until("o ponto", |a| a.home().unwrap().guilds[0].unread).await;

    let papo = papo.to_string();
    ana.app.show_chat(Some(papo.clone()));
    ana.until("a primeira página", |a| a.chat(&papo).unwrap().loaded).await;
    assert!(ana.app.chat(&papo).unwrap().has_older);
    let before = ana.texts(&papo).len();
    ana.app.load_older(papo.clone()).await.unwrap();
    assert!(ana.texts(&papo).len() > before);
    assert!(ana.texts(&papo).contains(&"m0".to_owned()));
    assert!(!ana.app.chat(&papo).unwrap().has_older);
    ana.app.show_chat(None);

    // Volta ao fechar: outra conexão se inscreve sozinha.
    let ana = ana.reopen(&server);
    ana.online().await;
    let count = ana.texts(&papo).len();
    tokio::time::sleep(Duration::from_millis(300)).await;
    bia.send_message(papo.parse::<uuid::Uuid>().unwrap().into(), "depois").await.unwrap();
    ana.until("a de depois", |_| ana.texts(&papo).len() > count).await;

    let other = bia.create_guild("Outra").await.unwrap().id;
    let code = bia.create_invite(other, &ask).await.unwrap().code;
    ana.app.join_guild(code.clone()).await.unwrap();
    ana.app.join_guild(code).await.unwrap();
    let names =
        |a: &CallApp| -> Vec<_> { a.home().unwrap().guilds.into_iter().map(|g| g.name).collect() };
    assert_eq!(names(&ana.app).len(), 2, "entrar de novo não repete, nem tira as outras");

    ana.app.leave_guild(id.clone()).await.unwrap();
    assert_eq!(names(&ana.app), ["Outra"]);
    assert_eq!(ana.app.guild(&id), None);
    assert!(ana.notices().is_empty(), "saiu porque quis");
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn coming_to_the_front_tries_again_at_once(db: PgPool) {
    let server = Server::start(db.clone()).await;
    let addr = server.addr;
    let ana = Device::registered(&server, "ana").await;
    server.task.abort();
    let _ = server.task.await;
    let refuse = Arc::default();
    let offline = Server { db: db.clone(), addr, task: tokio::spawn(async { Ok(()) }), refuse };
    let ana = ana.reopen(&offline);
    ana.until("esperar mais", |a| {
        a.home().unwrap().connection == Connection::Waiting { in_secs: 3 }
    })
    .await;
    let start = Instant::now();
    let _server = Server::on(db, addr).await;
    ana.app.front();
    ana.online().await;
    assert!(start.elapsed() < Duration::from_millis(1500), "não esperou: {:?}", start.elapsed());
}
