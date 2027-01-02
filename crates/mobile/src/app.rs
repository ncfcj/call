//! O que o Kotlin chama: ações, e retratos para desenhar.

use std::{
    io,
    path::PathBuf,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::Duration,
};

use api_client::{ApiClient, ApiError, Entry};
use chrono::Utc;
use proto::{
    ChannelId, ClientEvent, CodeSent, GuildId, Message, MessageImage, MessagesQuery, User, UserId,
    message::{MESSAGES_PAGE_MAX, message_content},
};
use tokio::{
    runtime::Runtime,
    sync::{Notify, mpsc},
};
use uuid::Uuid;

use crate::{
    attached,
    call::{GIVE_UP, RING_OUT, RoomEvent},
    film::Film,
    gateway::{self, Command, Event, Timing},
    lock,
    pictures::{self, Shelf},
    room::{self, Phone},
    saved,
    state::{Effect, Outgoing, Page, State},
    video::{Video, VideoKind},
    view::{Call, Chat, Connection, GuildPage, Home, Person, Stage},
};

/// Uma só para o processo: o app nasce e morre com ele.
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("call")
        .enable_all()
        .build()
        .expect("o runtime do app")
});

/// Quanto esperar para juntar várias mudanças numa gravação só.
const SAVE_AFTER: Duration = Duration::from_millis(700);

pub(crate) const OFFLINE: &str = "Sem conexão com o Call. Confira a internet e tente de novo.";

/// Quem desenha as telas. As chamadas vêm de threads do Rust: não faça nada demorado nelas.
#[uniffi::export(with_foreign)]
pub trait Watcher: Send + Sync {
    /// Algum retrato mudou: leia de novo o que está na tela.
    fn changed(&self);
    /// A chamada mudou, e só ela: enquanto alguém fala, isto vem várias vezes por segundo.
    fn call_changed(&self);
    /// Um aviso curto para a pessoa.
    fn notice(&self, text: String);
    /// Guarde a sessão, cifrada, antes de devolver; `None` a apaga.
    fn keep_session(&self, session: Option<String>);
}

/// Uma ação que não deu certo, com o texto para mostrar.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum AppError {
    #[error("{text}")]
    Refused { text: String },
}

pub(crate) type AppResult<T> = Result<T, AppError>;

pub(crate) fn refused(text: impl Into<String>) -> AppError {
    AppError::Refused { text: text.into() }
}

fn explain(err: &ApiError) -> AppError {
    match err {
        ApiError::Network(_) => refused(OFFLINE),
        ApiError::Api { body, .. } => refused(body.message.clone()),
        ApiError::Status(_) => {
            refused("O servidor do Call não respondeu direito. Tente de novo em instantes.")
        }
    }
}

/// Uma conta aberta. Sair e entrar de novo cria outra; o que ainda estava no ar na antiga não
/// mexe na nova.
pub(crate) struct Session {
    pub(crate) api: ApiClient,
    pub(crate) state: Mutex<State>,
    commands: mpsc::UnboundedSender<Command>,
    ended: AtomicBool,
    unsaved: Notify,
    phone: Phone,
    /// O app está na tela.
    front: AtomicBool,
    /// O último recado à conexão foi para ficar aberta.
    awake: AtomicBool,
}

pub(crate) struct Core {
    url: String,
    /// O nome deste celular na lista de aparelhos da conta.
    device: String,
    pub(crate) dir: PathBuf,
    watcher: Arc<dyn Watcher>,
    session: Mutex<Option<Arc<Session>>>,
    /// Um de cada vez no arquivo: gravar depois de sair deixaria a conta no celular.
    disk: Mutex<()>,
    /// A pessoa deixou o Call usar o microfone.
    microphone: AtomicBool,
}

impl Core {
    pub(crate) fn session(&self) -> Option<Arc<Session>> {
        lock(&self.session).clone()
    }

    /// Um cliente novo, que entrega cada cookie a quem o guarda.
    fn api(&self) -> ApiClient {
        let api = ApiClient::new(self.url.clone()).with_device(&self.device);
        let watcher = self.watcher.clone();
        api.on_session_change(move |cookie| watcher.keep_session(cookie));
        api
    }

    fn start(self: &Arc<Self>, api: ApiClient, state: State) {
        let (commands, queue) = mpsc::unbounded_channel();
        let session = Arc::new(Session {
            api: api.clone(),
            state: Mutex::new(state),
            commands,
            ended: AtomicBool::new(false),
            unsaved: Notify::new(),
            phone: Phone::default(),
            front: AtomicBool::new(true),
            awake: AtomicBool::new(true),
        });
        *lock(&self.session) = Some(session.clone());
        self.tidy(&session);
        let (core, open) = (self.clone(), session.clone());
        RUNTIME.spawn(gateway::run(api, queue, Timing::default(), move |event| {
            core.on_event(&open, event);
        }));
        RUNTIME.spawn(self.clone().save_changes(session.clone()));
        self.update(&session, |_| Vec::new());
    }

    /// Acaba com a sessão neste celular. `false` se ela já tinha acabado.
    fn end(&self, session: &Session) -> bool {
        if session.ended.swap(true, SeqCst) {
            return false;
        }
        *lock(&self.session) = None;
        session.phone.close();
        session.unsaved.notify_one();
        {
            let _disk = lock(&self.disk);
            saved::erase(&self.dir);
        }
        self.watcher.keep_session(None);
        self.watcher.changed();
        self.watcher.call_changed();
        true
    }

    pub(crate) fn changed(&self) {
        self.watcher.changed();
    }

    /// Muda o estado, avisa a tela e faz o que a mudança pediu.
    fn update(self: &Arc<Self>, session: &Arc<Session>, f: impl FnOnce(&mut State) -> Vec<Effect>) {
        if session.ended.load(SeqCst) {
            return;
        }
        let effects = {
            let mut state = lock(&session.state);
            let mut effects = f(&mut state);
            let read = state.marks.take_untold();
            effects.extend(read.into_iter().map(|(channel, m)| Effect::Read(channel, m)));
            effects
        };
        session.unsaved.notify_one();
        self.watcher.changed();
        self.call_changed(session, effects);
    }

    /// Como o [`Core::update`], para o que só mexe na chamada: não relê as listas nem grava.
    fn update_call(
        self: &Arc<Self>,
        session: &Arc<Session>,
        f: impl FnOnce(&mut State) -> Vec<Effect>,
    ) {
        if !session.ended.load(SeqCst) {
            let effects = f(&mut lock(&session.state));
            self.call_changed(session, effects);
        }
    }

    fn call_changed(self: &Arc<Self>, session: &Arc<Session>, effects: Vec<Effect>) {
        self.watcher.call_changed();
        for effect in effects {
            self.perform(session, effect);
        }
        self.mind_sleep(session);
    }

    /// Fora da tela, a conexão só continua aberta durante uma chamada.
    fn mind_sleep(&self, session: &Session) {
        let awake = session.front.load(SeqCst) || lock(&session.state).in_call();
        if session.awake.swap(awake, SeqCst) != awake {
            let command = if awake { Command::Front } else { Command::Back };
            let _ = session.commands.send(command);
        }
    }

    fn perform(self: &Arc<Self>, session: &Arc<Session>, effect: Effect) {
        match effect {
            Effect::Subscribe(guild_id) => {
                let event = ClientEvent::Subscribe { guild_id };
                let _ = session.commands.send(Command::Send(event));
            }
            Effect::Tell(event) => {
                let _ = session.commands.send(Command::Send(event));
            }
            Effect::Notice(text) => self.watcher.notice(text),
            Effect::Tune => session.phone.tune(&lock(&session.state).tuning()),
            Effect::CloseRoom => session.phone.close(),
            Effect::Join { channel, attempt, wait } => {
                RUNTIME.spawn(self.clone().join(session.clone(), channel, attempt, wait));
            }
            Effect::RingOut { ring } => self.later(session, RING_OUT, move |s| s.ring_out(ring)),
            Effect::GiveUp { since } => self.later(session, GIVE_UP, move |s| s.give_up(since)),
            fetch => {
                RUNTIME.spawn(self.clone().fetch(session.clone(), fetch));
            }
        }
    }

    /// Busca o que uma mudança pediu. Uma falha fica sem aviso: a próxima conexão busca de novo.
    async fn fetch(self: Arc<Self>, session: Arc<Session>, effect: Effect) {
        let api = &session.api;
        let result = match effect {
            Effect::Guilds => {
                api.my_guilds().await.map(|r| self.update(&session, |s| s.set_guilds(r)))
            }
            Effect::Channels(guild) => api.channels(guild).await.map(|r| {
                self.update(&session, |s| {
                    s.channels.insert(guild, r);
                    Vec::new()
                });
            }),
            Effect::Members(guild) => api.members(guild).await.map(|r| {
                self.update(&session, |s| {
                    s.members.insert(guild, r);
                    Vec::new()
                });
            }),
            Effect::Friends => api.friends().await.map(|r| {
                self.update(&session, |s| {
                    s.friends = r;
                    Vec::new()
                });
            }),
            Effect::Dms => api.dms().await.map(|r| self.update(&session, |s| s.set_dms(r))),
            Effect::Reads => {
                lock(&session.state).marks.before_sync();
                match api.reads().await {
                    Ok(reads) => Ok(Some(reads)),
                    Err(ApiError::Api { status: 404, .. } | ApiError::Status(404)) => Ok(None),
                    Err(err) => Err(err),
                }
            }
            .map(|reads| {
                self.update(&session, |s| {
                    s.set_reads(reads.as_deref());
                    Vec::new()
                });
            }),
            Effect::Read(channel, message) => api.mark_read(channel, message).await,
            Effect::PlaceCall(channel) => {
                self.answered(&session, channel, api.place_call(channel).await)
            }
            Effect::AcceptCall(channel) => {
                self.answered(&session, channel, api.accept_call(channel).await)
            }
            // Se a chamada já tinha acabado, tanto melhor.
            Effect::DeclineCall(channel) => api.decline_call(channel).await,
            Effect::EndCall(channel) => api.end_call(channel).await,
            Effect::Latest(channel) => {
                self.messages(&session, channel, Page::Latest, MessagesQuery::default()).await
            }
            Effect::After(channel, after) => {
                let q = MessagesQuery {
                    after: Some(after),
                    limit: Some(MESSAGES_PAGE_MAX),
                    before: None,
                };
                self.messages(&session, channel, Page::After, q).await
            }
            Effect::Refresh(channel, newest) => {
                let q = MessagesQuery { limit: Some(MESSAGES_PAGE_MAX), ..Default::default() };
                self.messages(&session, channel, Page::Refresh(newest), q).await
            }
            Effect::Subscribe(_)
            | Effect::Notice(_)
            | Effect::Tell(_)
            | Effect::Tune
            | Effect::CloseRoom
            | Effect::Join { .. }
            | Effect::RingOut { .. }
            | Effect::GiveUp { .. } => Ok(()),
        };
        if let Err(err) = result {
            self.check_session(&session, &err);
        }
    }

    /// O servidor respondeu ao pedido de ligar ou atender. Se recusou, a chamada sai da tela.
    fn answered(
        self: &Arc<Self>,
        session: &Arc<Session>,
        channel: ChannelId,
        answer: Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        if let Err(err) = &answer {
            self.update_call(session, |s| s.call_refused(channel));
            self.watcher.notice(explain(err).to_string());
        }
        answer
    }

    /// Faz `f` depois de `wait`, se a sessão ainda for a mesma.
    fn later(
        self: &Arc<Self>,
        session: &Arc<Session>,
        wait: Duration,
        f: impl FnOnce(&mut State) -> Vec<Effect> + Send + 'static,
    ) {
        let (core, session) = (self.clone(), session.clone());
        RUNTIME.spawn(async move {
            tokio::time::sleep(wait).await;
            core.update_call(&session, f);
        });
    }

    /// Uma tentativa de entrar na sala. Se a pessoa saiu ou outra tomou o lugar, para no caminho.
    async fn join(
        self: Arc<Self>,
        session: Arc<Session>,
        channel: ChannelId,
        attempt: u64,
        wait: Duration,
    ) {
        tokio::time::sleep(wait).await;
        if !lock(&session.state).wants(attempt) {
            return;
        }
        let entered = match session.api.nexus_token(channel).await {
            Ok(token) => room::enter(token.url, token.token).await,
            Err(err) => {
                self.check_session(&session, &err);
                Err(explain(&err).to_string())
            }
        };
        let (client, news) = match entered {
            Ok(entered) => entered,
            Err(why) => {
                return self.on_room(&session, attempt, RoomEvent::Failed(why));
            }
        };
        let (core, open) = (self.clone(), session.clone());
        let on = move |event| core.on_room(&open, attempt, event);
        let state = lock(&session.state);
        let me = state.my_id().map(|id| id.to_string()).unwrap_or_default();
        // Com o estado preso: quem sai da chamada agora fecha a sala que acabou de abrir.
        if state.wants(attempt) {
            session.phone.enter(me, client, news, on);
        }
    }

    fn on_room(self: &Arc<Self>, session: &Arc<Session>, attempt: u64, event: RoomEvent) {
        if let RoomEvent::Failed(why) = &event {
            log::warn!("não entrou na sala: {why}");
        }
        if event == RoomEvent::Joined {
            let state = lock(&session.state);
            if state.wants(attempt) {
                session.phone.start_audio(self.microphone.load(SeqCst), state.own_cleaning);
            }
        }
        self.update_call(session, |s| s.on_room(attempt, event, Utc::now()));
    }

    async fn messages(
        self: &Arc<Self>,
        session: &Arc<Session>,
        channel: ChannelId,
        page: Page,
        q: MessagesQuery,
    ) -> Result<(), ApiError> {
        let messages = session.api.messages(channel, &q).await?;
        self.update(session, |s| s.page(channel, page, messages));
        Ok(())
    }

    /// O servidor recusou a sessão no meio de um pedido.
    fn check_session(&self, session: &Session, err: &ApiError) {
        if err.is_unauthorized() {
            self.expired(session);
        }
    }

    fn expired(&self, session: &Session) {
        if self.end(session) {
            self.watcher.notice("Sua sessão acabou. Entre de novo.".to_owned());
        }
    }

    fn on_event(self: &Arc<Self>, session: &Arc<Session>, event: Event) {
        match event {
            Event::Me(me) => self.update(session, |s| {
                s.me = Some(me);
                Vec::new()
            }),
            Event::Connected => self.update(session, State::connected),
            Event::Server(event) => self.update(session, |s| s.apply(event, Utc::now())),
            Event::Connecting => self.update(session, |s| {
                s.disconnected(Connection::Connecting);
                Vec::new()
            }),
            Event::Waiting { in_secs } => self.update(session, |s| {
                s.disconnected(Connection::Waiting { in_secs });
                Vec::new()
            }),
            Event::SignedOut => self.expired(session),
        }
    }

    async fn save_changes(self: Arc<Self>, session: Arc<Session>) {
        while !session.ended.load(SeqCst) {
            session.unsaved.notified().await;
            tokio::time::sleep(SAVE_AFTER).await;
            self.save(&session);
        }
    }

    fn save(&self, session: &Session) {
        let text = saved::encode(&lock(&session.state));
        let _disk = lock(&self.disk);
        if let Some(text) = text
            && !session.ended.load(SeqCst)
        {
            // Sem espaço no celular, o app segue; só abre sem nada guardado da próxima vez.
            let _ = saved::write(&self.dir, &text);
        }
    }

    async fn deliver(self: Arc<Self>, session: Arc<Session>, outgoing: Outgoing) {
        let sent = if session.api.signed_in() {
            self.upload(&session, &outgoing).await
        } else {
            // O app abriu sem rede: a sessão ainda nem foi renovada.
            Ok(None)
        };
        match sent {
            Ok(Some(message)) => {
                self.keep_thumbs(&session, &outgoing, &message);
                self.update(&session, |s| {
                    s.sent(outgoing.id, message);
                    Vec::new()
                });
                self.tidy(&session);
            }
            Ok(None) => self.undelivered(&session, outgoing.id),
            Err(err) => {
                self.undelivered(&session, outgoing.id);
                if !matches!(err, ApiError::Network(_)) {
                    self.watcher.notice(explain(&err).to_string());
                }
                self.check_session(&session, &err);
            }
        }
    }

    /// Sobe as imagens, uma de cada vez, e depois a mensagem. `None` se uma já não está no celular.
    async fn upload(
        &self,
        session: &Session,
        outgoing: &Outgoing,
    ) -> Result<Option<Message>, ApiError> {
        let mut ids = Vec::with_capacity(outgoing.images.len());
        for image in &outgoing.images {
            let Some(jpeg) = attached::read(&self.dir, image.id) else {
                self.watcher
                    .notice("Uma imagem se perdeu. Apague a mensagem e envie outra.".into());
                return Ok(None);
            };
            ids.push(session.api.upload_image(outgoing.channel, jpeg).await?.id);
        }
        session.api.send_with_images(outgoing.channel, &outgoing.text, ids).await.map(Some)
    }

    /// As miniaturas das imagens que você acabou de mandar não precisam descer.
    fn keep_thumbs(&self, session: &Session, outgoing: &Outgoing, message: &Message) {
        for (mine, theirs) in outgoing.images.iter().zip(&message.images) {
            if let Some(jpeg) = attached::read_thumb(&self.dir, mine.id) {
                self.keep_picture(session, Shelf::Thumbs, theirs.id.0, &jpeg);
            }
        }
    }

    /// Apaga do celular as imagens que já saíram dele, ou de que a pessoa desistiu.
    pub(crate) fn tidy(&self, session: &Session) {
        let _disk = lock(&self.disk);
        let unsent = lock(&session.state).unsent_images();
        attached::keep_only(&self.dir, &unsent);
    }

    fn undelivered(self: &Arc<Self>, session: &Arc<Session>, id: u64) {
        self.update(session, |s| {
            s.failed(id);
            Vec::new()
        });
    }
}

/// O app inteiro, visto do Kotlin. Um por processo.
#[derive(uniffi::Object)]
pub struct CallApp {
    pub(crate) core: Arc<Core>,
}

impl CallApp {
    /// Faz `f` com a sessão aberta, no runtime do Rust. O Kotlin espera sem prender a tela.
    pub(crate) async fn act<T, F>(
        &self,
        f: impl FnOnce(Arc<Core>, Arc<Session>) -> F + Send + 'static,
    ) -> AppResult<T>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ApiError>> + Send + 'static,
    {
        let core = self.core.clone();
        let session = core.session().ok_or_else(|| refused(OFFLINE))?;
        // Sem a sessão renovada (o app abriu sem rede), o pedido seria recusado como se ela
        // tivesse acabado.
        if !session.api.signed_in() {
            return Err(refused(OFFLINE));
        }
        on_runtime(async move {
            let result = f(core.clone(), session.clone()).await;
            result.map_err(|err| {
                core.check_session(&session, &err);
                explain(&err)
            })
        })
        .await
    }

    pub(crate) fn with_state<T>(&self, f: impl FnOnce(&State) -> Option<T>) -> Option<T> {
        let session = self.core.session()?;
        let state = lock(&session.state);
        f(&state)
    }

    pub(crate) fn change(&self, f: impl FnOnce(&mut State) -> Vec<Effect>) {
        if let Some(session) = self.core.session() {
            self.core.update(&session, f);
        }
    }

    fn change_call(&self, f: impl FnOnce(&mut State) -> Vec<Effect>) {
        if let Some(session) = self.core.session() {
            self.core.update_call(&session, f);
        }
    }

    fn reopen_audio(&self) {
        if let Some(session) = self.core.session() {
            let clean = lock(&session.state).own_cleaning;
            session.phone.reopen_audio(self.core.microphone.load(SeqCst), clean);
        }
    }

    fn command(&self, command: Command) {
        if let Some(session) = self.core.session() {
            let _ = session.commands.send(command);
        }
    }

    /// Abre a conta com a resposta de `f`, ou devolve o código que falta.
    pub(crate) async fn enter<F>(
        &self,
        f: impl FnOnce(ApiClient) -> F + Send + 'static,
    ) -> AppResult<Option<CodeSent>>
    where
        F: Future<Output = Result<Entry, ApiError>> + Send + 'static,
    {
        let core = self.core.clone();
        on_runtime(async move {
            let api = core.api();
            match f(api.clone()).await.map_err(|err| explain(&err))? {
                Entry::Open(me) => {
                    core.start(api, State { me: Some(me), ..State::default() });
                    Ok(None)
                }
                Entry::Code(sent) => Ok(Some(sent)),
            }
        })
        .await
    }

    /// Um pedido que não depende de uma conta aberta.
    pub(crate) async fn outside<T, F>(
        &self,
        f: impl FnOnce(ApiClient) -> F + Send + 'static,
    ) -> AppResult<T>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ApiError>> + Send + 'static,
    {
        let api = self.core.api();
        on_runtime(async move { f(api).await.map_err(|err| explain(&err)) }).await
    }
}

/// Roda no runtime do Rust, mesmo que quem espera desista (a tela fechou no meio).
pub(crate) async fn on_runtime<T: Send + 'static>(
    f: impl Future<Output = AppResult<T>> + Send + 'static,
) -> AppResult<T> {
    RUNTIME.spawn(f).await.unwrap_or_else(|_| Err(refused("O Call tropeçou. Tente de novo.")))
}

/// Os ids voltam do Kotlin como saíram; um estranho é erro de programação e não faz nada.
pub(crate) fn id<T: From<uuid::Uuid>>(text: &str) -> Option<T> {
    uuid::Uuid::parse_str(text).ok().map(T::from)
}

pub(crate) fn known<T: From<uuid::Uuid>>(text: &str) -> AppResult<T> {
    id(text).ok_or_else(|| refused("Isso não existe mais."))
}

/// O número de um envio, do id que a lista mostra.
fn outgoing_id(message: &str) -> Option<u64> {
    message.strip_prefix("envio-")?.parse().ok()
}

#[uniffi::export]
impl CallApp {
    /// `dir` é uma pasta privada do app; `device`, o nome do celular; `session`, o que o [`Watcher::keep_session`] guardou por
    /// último. Com uma sessão, o app já abre com o que estava no celular e conecta sozinho.
    #[uniffi::constructor]
    pub fn new(
        url: String,
        dir: String,
        device: String,
        session: Option<String>,
        watcher: Arc<dyn Watcher>,
    ) -> Arc<Self> {
        #[cfg(target_os = "android")]
        android_logger::init_once(
            android_logger::Config::default()
                .with_tag("call")
                .with_max_level(log::LevelFilter::Info),
        );
        let core = Arc::new(Core {
            url,
            device,
            dir: dir.into(),
            watcher,
            session: Mutex::default(),
            disk: Mutex::default(),
            microphone: AtomicBool::default(),
        });
        if let Some(cookie) = session {
            let api = core.api();
            api.restore_refresh_cookie(&cookie);
            core.start(api, saved::read(&core.dir).unwrap_or_default());
        } else {
            // Uma sessão que o Android não devolveu (chave perdida): o que ficou não é de ninguém.
            saved::erase(&core.dir);
        }
        Arc::new(Self { core })
    }

    // --- Retratos ---------------------------------------------------------------------------

    pub fn stage(&self) -> Stage {
        match self.core.session() {
            None => Stage::Entrance,
            Some(session) if lock(&session.state).me.is_none() => Stage::Opening,
            Some(session) if session.api.email_required() => Stage::Email,
            Some(_) => Stage::Home,
        }
    }

    pub fn home(&self) -> Option<Home> {
        self.with_state(State::home)
    }

    pub fn guild(&self, guild: &str) -> Option<GuildPage> {
        self.with_state(|s| s.guild_page(id(guild)?))
    }

    pub fn chat(&self, channel: &str) -> Option<Chat> {
        self.with_state(|s| s.chat(id(channel)?, Utc::now()))
    }

    // --- Conta ------------------------------------------------------------------------------

    /// Sai da conta. Sem rede, sai do mesmo jeito: o que importa é o celular ficar sem ela.
    pub async fn logout(&self) {
        let core = self.core.clone();
        let _ = on_runtime(async move {
            if let Some(session) = core.session() {
                let _ = session.api.logout().await;
                core.end(&session);
            }
            Ok(())
        })
        .await;
    }

    // --- O que o Android conta --------------------------------------------------------------

    /// O app apareceu na tela.
    pub fn front(&self) {
        if let Some(session) = self.core.session() {
            session.front.store(true, SeqCst);
            session.awake.store(true, SeqCst);
        }
        self.command(Command::Front);
        self.change_call(|s| s.set_away(false));
    }

    /// O app foi para trás de outro: o processo pode morrer a qualquer momento.
    pub fn back(&self) {
        if let Some(session) = self.core.session() {
            session.front.store(false, SeqCst);
            self.change_call(|s| s.set_away(true));
            self.core.mind_sleep(&session);
            self.core.save(&session);
        }
    }

    /// A pessoa quer tentar conectar já.
    pub fn network_changed(&self) {
        self.command(Command::NetworkChanged);
    }

    /// Há rede, e é outra (Wi-Fi no lugar do 4G, ou o contrário).
    pub fn network_up(&self) {
        self.command(Command::NetworkChanged);
        self.change_call(State::network_up);
    }

    /// Não há mais rede nenhuma.
    pub fn network_down(&self) {
        self.command(Command::NetworkChanged);
        self.change_call(|s| s.network_down(Utc::now()));
    }

    // --- Chamada ----------------------------------------------------------------------------

    /// A chamada em que você está; [`Watcher::call_changed`] diz quando reler, também a de baixo.
    pub fn call(&self) -> Option<Call> {
        self.with_state(|s| s.call_view(Utc::now()))
    }

    /// Quem liga para você agora, mesmo com você em outra chamada.
    pub fn ringing(&self) -> Option<Person> {
        self.with_state(|s| s.ringing_view())
    }

    /// Se a pessoa deixou usar o microfone. Sem ele, a chamada só ouve.
    pub fn microphone(&self, allowed: bool) {
        if self.core.microphone.swap(allowed, SeqCst) != allowed {
            self.reopen_audio();
        }
    }

    /// Se o eco e o ruído saem pelo Call, e não pelo aparelho.
    pub fn own_cleaning(&self) -> bool {
        self.with_state(|s| Some(s.own_cleaning)).unwrap_or(false)
    }

    pub fn set_own_cleaning(&self, own: bool) {
        self.change(|s| {
            s.own_cleaning = own;
            Vec::new()
        });
        self.reopen_audio();
    }

    pub fn video_on_mobile(&self) -> bool {
        self.with_state(|s| Some(s.video_on_mobile)).unwrap_or(false)
    }

    /// Se telas e câmeras abrem nos dados móveis sem perguntar.
    pub fn set_video_on_mobile(&self, always: bool) {
        self.change(|s| {
            s.video_on_mobile = always;
            Vec::new()
        });
    }

    /// Passa a receber a tela ou a câmera de `user`, até fechar o que isto devolve. `None` sem
    /// conta aberta.
    pub fn open_video(&self, user: String, kind: VideoKind) -> Option<Arc<Video>> {
        Some(self.core.session()?.phone.videos.open(user, kind))
    }

    /// Liga ou desliga a sua câmera, até o fim da chamada. Fora do app ela pausa.
    pub fn set_camera(&self, on: bool) {
        self.change_call(|s| s.set_camera(on));
    }

    /// Por onde os quadros da sua câmera saem. `None` sem conta aberta.
    pub fn film(&self) -> Option<Arc<Film>> {
        Some(self.core.session()?.phone.film.clone())
    }

    pub fn join_voice(&self, channel: &str) {
        if let Some(channel) = id(channel) {
            self.change_call(|s| s.join_voice(channel));
        }
    }

    /// Liga para a pessoa da conversa `channel`.
    pub fn place_call(&self, channel: &str) {
        if let Some(channel) = id(channel) {
            self.change_call(|s| s.place_call(channel, Utc::now()));
        }
    }

    pub fn accept_call(&self) {
        self.change_call(State::accept_call);
    }

    pub fn decline_call(&self) {
        self.change_call(State::decline_call);
    }

    /// Sai do canal de voz, desliga ou cancela.
    pub fn hang_up(&self) {
        self.change_call(State::hang_up);
    }

    pub fn toggle_mute(&self) {
        self.change_call(State::toggle_mute);
    }

    pub fn toggle_deaf(&self) {
        self.change_call(State::toggle_deaf);
    }

    /// O mudo pedido pelo botão do fone, do carro ou do relógio.
    pub fn set_muted(&self, muted: bool) {
        self.change_call(|s| s.set_muted(muted));
    }

    /// Uma ligação da operadora começou (`true`) ou acabou.
    pub fn hold(&self, held: bool) {
        self.change_call(|s| s.hold(held));
    }

    /// O volume da voz de alguém para você, de 0 a 200.
    pub fn set_volume(&self, user: &str, volume: u32) {
        if let Some(user) = id(user) {
            self.change(|s| s.set_volume(user, volume));
        }
    }

    /// O volume do som da tela de alguém para você, de 0 a 200.
    pub fn set_screen_volume(&self, user: &str, volume: u32) {
        if let Some(user) = id(user) {
            self.change(|s| s.set_screen_volume(user, volume));
        }
    }

    // --- Mensagens --------------------------------------------------------------------------

    /// A conversa que está na tela, ou nenhuma. O que chega nela conta como lido.
    pub fn show_chat(&self, channel: Option<String>) {
        self.change(|s| s.open(channel.and_then(|c| id(&c))));
    }

    /// A cada mudança na caixa de texto.
    pub fn draft(&self, channel: &str, text: String) {
        let (Some(session), Some(channel_id)) = (self.core.session(), id(channel)) else { return };
        let tell = lock(&session.state).draft(channel_id, text, Utc::now());
        session.unsaved.notify_one();
        if tell {
            let _ = session.commands.send(Command::Send(ClientEvent::TypingStart { channel_id }));
        }
    }

    /// Envia, com as imagens anexadas. A mensagem aparece na conversa na hora, e o resultado chega
    /// nela.
    pub fn send(&self, channel: &str, text: String) -> AppResult<()> {
        let channel: ChannelId = known(channel)?;
        let session = self.core.session().ok_or_else(|| refused(OFFLINE))?;
        let outgoing = {
            let mut state = lock(&session.state);
            message_content(&text, state.attached_to(channel).len()).map_err(refused)?;
            let text = if text.trim().is_empty() { String::new() } else { text };
            state.enqueue(channel, text, Utc::now())
        };
        self.dispatch(session, outgoing);
        Ok(())
    }

    /// Tenta de novo uma mensagem que não saiu.
    pub fn resend(&self, message: &str) {
        let (Some(session), Some(id)) = (self.core.session(), outgoing_id(message)) else {
            return;
        };
        let outgoing = lock(&session.state).retry(id);
        if let Some(outgoing) = outgoing {
            self.dispatch(session, outgoing);
        }
    }

    /// Desiste de uma mensagem que não saiu.
    pub fn discard(&self, message: &str) {
        if let Some(id) = outgoing_id(message) {
            self.change(|s| {
                s.discard(id);
                Vec::new()
            });
            self.tidy();
        }
    }

    /// Troca o texto de uma mensagem sua.
    pub async fn edit_message(
        &self,
        channel: String,
        message: String,
        text: String,
    ) -> AppResult<()> {
        let (channel, message) = (known(&channel)?, known(&message)?);
        self.act(move |core, session| async move {
            let edited = session.api.edit_message(channel, message, &text).await?;
            core.update(&session, |s| {
                s.edited(edited);
                Vec::new()
            });
            Ok(())
        })
        .await
    }

    /// Apaga uma mensagem sua, para todos.
    pub async fn delete_message(&self, channel: String, message: String) -> AppResult<()> {
        let (channel, message) = (known(&channel)?, known(&message)?);
        self.act(move |core, session| async move {
            session.api.delete_message(channel, message).await?;
            core.update(&session, |s| s.deleted(channel, message));
            Ok(())
        })
        .await
    }

    /// Busca as mensagens de antes das que já estão na conversa.
    pub async fn load_older(&self, channel: String) -> AppResult<()> {
        let channel: ChannelId = known(&channel)?;
        self.act(move |core, session| async move {
            let before = lock(&session.state).logs.get(&channel).and_then(|l| l.oldest_id());
            let Some(before) = before else { return Ok(()) };
            let q = MessagesQuery { before: Some(before), ..Default::default() };
            core.messages(&session, channel, Page::Older, q).await
        })
        .await
    }

    // --- Amigos -----------------------------------------------------------------------------

    /// Abre a conversa com um amigo e devolve o canal dela.
    pub async fn open_dm(&self, user: String) -> AppResult<String> {
        let user: UserId = known(&user)?;
        self.act(move |core, session| async move {
            let dm = session.api.open_dm(user).await?;
            let channel = dm.channel_id.to_string();
            core.update(&session, |s| {
                s.add_dm(dm);
                Vec::new()
            });
            Ok(channel)
        })
        .await
    }

    /// Pede amizade pelo nome de usuário, com ou sem o `@`.
    pub async fn add_friend(&self, username: String) -> AppResult<()> {
        let username = username.trim().trim_start_matches('@').to_owned();
        self.act(move |core, session| async move {
            let relationship = session.api.request_friend(&username).await?;
            core.relate(&session, relationship);
            Ok(())
        })
        .await
    }

    pub async fn accept_friend(&self, user: String) -> AppResult<()> {
        let user: UserId = known(&user)?;
        self.act(move |core, session| async move {
            let relationship = session.api.accept_friend(user).await?;
            core.relate(&session, relationship);
            Ok(())
        })
        .await
    }

    /// Recusa um pedido recebido ou cancela um enviado.
    pub async fn drop_request(&self, user: String) -> AppResult<()> {
        let user: UserId = known(&user)?;
        self.act(move |core, session| async move {
            session.api.cancel_friend_request(user).await?;
            core.unrelate(&session, user);
            Ok(())
        })
        .await
    }

    pub async fn unfriend(&self, user: String) -> AppResult<()> {
        let user: UserId = known(&user)?;
        self.act(move |core, session| async move {
            session.api.unfriend(user).await?;
            core.unrelate(&session, user);
            Ok(())
        })
        .await
    }

    // --- Servidores -------------------------------------------------------------------------

    /// A tela do servidor abriu: traz os membros, que só ela e a de membros mostram.
    pub fn visit_guild(&self, guild: &str) {
        if let Some(guild) = id(guild) {
            self.change(|_| vec![Effect::Members(guild)]);
        }
    }

    /// Entra num servidor por um convite e devolve o id dele.
    pub async fn join_guild(&self, code: String) -> AppResult<String> {
        self.act(move |core, session| async move {
            let guild = session.api.join_invite(&code).await?;
            let id = guild.id;
            core.update(&session, |s| {
                let mut guilds = s.guilds.clone();
                guilds.retain(|g| g.id != id);
                guilds.push(guild);
                s.set_guilds(guilds)
            });
            Ok(id.to_string())
        })
        .await
    }

    pub async fn leave_guild(&self, guild: String) -> AppResult<()> {
        let guild: GuildId = known(&guild)?;
        self.act(move |core, session| async move {
            session.api.leave_guild(guild).await?;
            core.update(&session, |s| {
                s.forget_guild(guild);
                Vec::new()
            });
            Ok(())
        })
        .await
    }
}

impl CallApp {
    pub(crate) fn tidy(&self) {
        if let Some(session) = self.core.session() {
            self.core.tidy(&session);
        }
    }

    fn dispatch(&self, session: Arc<Session>, outgoing: Outgoing) {
        self.core.update(&session, |_| Vec::new());
        RUNTIME.spawn(self.core.clone().deliver(session, outgoing));
    }
}

impl Core {
    /// Alguém, talvez você, como está agora no servidor.
    pub(crate) fn know(self: &Arc<Self>, session: &Arc<Session>, user: &User) {
        self.update(session, |s| {
            s.update_user(user);
            Vec::new()
        });
    }

    pub(crate) fn keep_picture(&self, session: &Session, shelf: Shelf, id: Uuid, jpeg: &[u8]) {
        let _disk = lock(&self.disk);
        if !session.ended.load(SeqCst) {
            // Sem espaço no celular, ela desce de novo da próxima vez.
            let _ = pictures::write(&self.dir, shelf, id, jpeg);
        }
    }

    /// Guarda uma imagem escolhida e a põe na próxima mensagem. `false` se não cabe mais nenhuma.
    pub(crate) fn attach(
        self: &Arc<Self>,
        session: &Arc<Session>,
        channel: ChannelId,
        image: MessageImage,
        jpeg: &[u8],
        thumb: &[u8],
    ) -> io::Result<bool> {
        let added = {
            // Preso até o fim: a faxina apagaria uma imagem que ainda não está em mensagem nenhuma.
            let _disk = lock(&self.disk);
            if session.ended.load(SeqCst) || lock(&session.state).room(channel) == 0 {
                return Ok(false);
            }
            attached::write(&self.dir, image.id, jpeg, thumb)?;
            lock(&session.state).attach(channel, image)
        };
        self.update(session, |_| Vec::new());
        Ok(added)
    }

    fn relate(self: &Arc<Self>, session: &Arc<Session>, relationship: proto::Relationship) {
        self.update(session, |s| {
            s.relate(relationship);
            Vec::new()
        });
    }

    fn unrelate(self: &Arc<Self>, session: &Arc<Session>, user: UserId) {
        self.update(session, |s| {
            s.friends.retain(|f| f.user.id != user);
            Vec::new()
        });
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
