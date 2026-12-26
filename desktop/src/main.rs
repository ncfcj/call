//! App desktop do Call: a UI nativa em iced sobre a API do call-server.

// Sem a janela do console no build de release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio_file;
mod away;
mod camera;
mod capture;
mod chat;
mod chime;
mod dm_call;
mod ducking;
mod flash;
mod friends;
mod gateway;
mod i420;
mod latency;
mod loopback;
mod memory;
mod mic_test;
mod moderation;
mod music;
mod nexus_screen;
mod nexus_voice;
mod pace;
mod ptt;
mod remote;
mod ringtone;
mod screen;
mod session;
mod settings;
mod soundboard;
mod taskbar;
mod theme;
mod turn;
mod update;
mod video;
mod voice;
mod youtube;

use std::{
    fs::{File, OpenOptions},
    io::Write,
    sync::{Arc, Mutex},
};

use api_client::{ApiClient, ApiError};
use chat::Chat;
use iced::{
    Element, Length, Size, Subscription, Task,
    widget::{
        Column, button, center, column, container, opaque, progress_bar, row, space, stack, text,
        text_input,
    },
};
use proto::{LoginRequest, RegisterRequest, User};

/// A API de produção; `CALL_API_URL` troca, por exemplo para `http://localhost:3000`.
/// O domínio é do dono: trocar a máquina que serve o Call muda só o DNS (o túnel do Cloudflare), sem
/// release. Antes era o `call-70hr.onrender.com`; o cookie de refresh salvo para ele volta à URL nova.
const DEFAULT_API_URL: &str = "https://callserver.com.br";
/// O endereço até a 0.17.1. A sessão salva para ele passa para o [`DEFAULT_API_URL`] na primeira
/// abertura da versão nova.
const OLD_API_URL: &str = "https://call-70hr.onrender.com";

fn main() -> iced::Result {
    *LOGGER.file.lock().unwrap() = open_log();
    log::set_logger(&LOGGER).ok();
    log::set_max_level(log::LevelFilter::Info);
    if remote::run_helper() {
        return Ok(());
    }
    log::info!("Call {} abrindo", env!("CARGO_PKG_VERSION"));
    // O console do pânico fecha com o app; no log ele fica.
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("pânico: {info}\n{}", std::backtrace::Backtrace::force_capture());
        report(info);
    }));
    ducking::start();
    // Sem isso, o rustls entra em pânico ao abrir a primeira conexão TLS (a API e o Nexus).
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    iced::application(boot, update, view)
        .title("Call")
        .theme(|_: &State| theme::theme())
        .settings(iced::Settings {
            fonts: theme::FONT_FILES.map(Into::into).to_vec(),
            default_font: theme::BODY,
            default_text_size: theme::TEXT_SIZE.into(),
            ..iced::Settings::default()
        })
        .subscription(subscription)
        // Fechar a janela passa pelo `update`: com a versão nova baixada, instala na saída.
        .exit_on_close_request(false)
        .window(iced::window::Settings {
            size: Size::new(1280.0, 720.0),
            // Abaixo disso a lista e o painel ao lado espremem a sala e as mensagens, e os
            // diálogos saem cortados (issue 08).
            min_size: Some(Size::new(960.0, 600.0)),
            icon: iced::window::icon::from_rgba(
                include_bytes!("../assets/icon-64.rgba").to_vec(),
                64,
                64,
            )
            .ok(),
            ..Default::default()
        })
        .run()
}

/// Avisos e erros no console (o build de debug tem um) e em `%APPDATA%\Call\log.txt`, que é o
/// que a versão instalada tem: o que a voz conta ao conectar.
struct Logger {
    file: Mutex<Option<File>>,
}

static LOGGER: Logger = Logger { file: Mutex::new(None) };

/// Acima disso, o log vira `log.old.txt` e começa outro: guarda a sessão anterior sem crescer sem fim.
const LOG_MAX_BYTES: u64 = 1024 * 1024;

fn open_log() -> Option<File> {
    let dir = settings::dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("log.txt");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LOG_MAX_BYTES) {
        let _ = std::fs::rename(&path, dir.join("log.old.txt"));
    }
    OpenOptions::new().create(true).append(true).open(path).ok()
}

impl log::Log for Logger {
    fn enabled(&self, meta: &log::Metadata<'_>) -> bool {
        meta.level() <= log::Level::Warn || meta.target().starts_with("call_desktop")
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} [{}] {}: {}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            record.level(),
            record.target(),
            record.args()
        );
        #[allow(clippy::print_stderr, reason = "é o destino do log")]
        {
            eprint!("{line}");
        }
        if let Some(file) = self.file.lock().unwrap().as_mut() {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Login,
    Register,
}

#[derive(Default)]
struct Form {
    /// O nome de login, privado.
    login: String,
    /// O nome público (`@nome`), só no cadastro.
    username: String,
    display_name: String,
    password: String,
}

struct Auth {
    mode: Mode,
    form: Form,
    busy: bool,
    error: Option<String>,
}

impl Auth {
    fn new(error: Option<String>) -> Self {
        Self { mode: Mode::Login, form: Form::default(), busy: false, error }
    }
}

enum Screen {
    /// Conferindo se a sessão salva ainda vale. O Render free pode levar um minuto para acordar.
    /// Com o erro da última tentativa, se a rede falhou.
    Booting(Option<String>),
    Auth(Auth),
    Home(Box<Chat>),
}

#[derive(Debug, Clone)]
enum Message {
    /// Fim do refresh da abertura: sem usuário, vai para o login, com o erro se houver.
    Booted(Option<User>, Option<String>),
    /// Tenta de novo abrir a sessão salva, depois de uma falha de rede.
    Restore,
    Mode(Mode),
    Login(String),
    Username(String),
    DisplayName(String),
    Password(String),
    Submit,
    /// Tab (`false`) ou Shift+Tab (`true`) na tela de entrada: o iced não move o foco sozinho.
    Tab(bool),
    Authed(Result<User, String>),
    LoggedOut,
    /// Mensagem do chat da sessão `epoch`; as de uma sessão anterior são descartadas.
    Chat(u64, chat::Msg),
    /// Hora de procurar uma versão nova (a cada 6 h, com o app aberto).
    CheckUpdate,
    /// Resultado da procura, com quem a pediu.
    UpdateFound(Result<Option<Box<cargo_packager_updater::Update>>, String>, Asked),
    /// Fim do download do instalador, já com a assinatura conferida.
    Downloaded(Result<Arc<Vec<u8>>, String>),
    /// Redesenha o progresso do download.
    DownloadTick,
    /// Instala; sem o download pronto, baixa e instala em seguida.
    Install(update::How),
    /// A pessoa fechou a janela.
    CloseRequested,
    /// "Continuar sem atualizar" na tela de atualização: segue para o app, com a faixa no topo.
    SkipUpdate,
    /// Abre ou fecha (`None`) o modal de novidades.
    Notes(Option<Notes>),
    /// "Changelog completo": abre a página da release dessa versão no navegador.
    Changelog(String),
}

/// Quem pediu para procurar uma versão nova.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// A abertura do app: instala sem perguntar.
    Open,
    /// A procura de tempos em tempos: só baixa e avisa.
    Timer,
    /// O botão da aba Sobre: baixa, instala e reinicia.
    Button,
}

/// A procura pedida no botão da aba Sobre.
#[derive(Debug, Default)]
enum Search {
    #[default]
    Idle,
    Running,
    /// Não há versão mais nova que esta.
    Latest,
    Failed,
}

/// De qual versão são as novidades do modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notes {
    /// A versão nova achada ("Ver novidades" na faixa).
    Update,
    /// Esta versão: na primeira abertura depois de atualizar, ou pela aba Sobre.
    Current,
}

/// O instalador da versão nova.
#[derive(Debug, Default)]
enum Fetch {
    #[default]
    Idle,
    Downloading(Arc<update::Progress>),
    Ready(Arc<Vec<u8>>),
    Failed(String),
}

struct State {
    api: ApiClient,
    screen: Screen,
    /// Conta os logins, para separar as tarefas de uma sessão das da anterior.
    epoch: u64,
    /// O cookie que está no cofre, para só regravar quando o refresh o trocar.
    saved: Option<String>,
    /// Release nova, se houver, e o download do instalador dela.
    update: Option<Box<cargo_packager_updater::Update>>,
    fetch: Fetch,
    search: Search,
    /// Instalar assim que o download terminar, e de que jeito.
    install_when_ready: Option<update::How>,
    /// A versão de uma atualização anterior que não terminou (o `updating=` do `config.txt`).
    failed: Option<String>,
    /// A tela de atualização da abertura cobre o app até instalar ou o usuário seguir sem.
    update_screen: bool,
    notes: Option<Notes>,
    /// Novidades desta versão a mostrar quando o app principal abrir (não na tela de conexão
    /// nem no login).
    news_pending: bool,
}

fn boot() -> (State, Task<Message>) {
    theme::set_look(settings::load().look);
    let url = std::env::var("CALL_API_URL").unwrap_or_else(|_| DEFAULT_API_URL.to_owned());
    let api = ApiClient::new(url);
    // Só no endereço de produção: com o CALL_API_URL, a sessão é a daquele endereço e pronto.
    let saved = if api.base_url() == DEFAULT_API_URL {
        session::load_or_move(DEFAULT_API_URL, OLD_API_URL)
    } else {
        session::load(api.base_url())
    };
    let task = match &saved {
        Some(cookie) => {
            api.restore_refresh_cookie(cookie);
            restore(&api)
        }
        None => Task::done(Message::Booted(None, None)),
    };
    let check = look_for_update(Asked::Open);
    let news_pending = news_at_open(saved.is_some());
    let state = State {
        api,
        screen: Screen::Booting(None),
        epoch: 0,
        saved,
        update: None,
        fetch: Fetch::Idle,
        search: Search::Idle,
        install_when_ready: None,
        failed: failed_update(),
        update_screen: false,
        notes: None,
        news_pending,
    };
    (state, Task::batch([task, check]))
}

fn look_for_update(asked: Asked) -> Task<Message> {
    Task::perform(update::check(), move |found| Message::UpdateFound(found, asked))
}

/// A atualização da vez anterior não terminou? Se terminou, o registro sai.
fn failed_update() -> Option<String> {
    let mut saved = settings::load();
    match update::after_update(saved.updating.as_deref(), env!("CARGO_PKG_VERSION")) {
        update::AfterUpdate::Nothing => None,
        update::AfterUpdate::Done => {
            saved.updating = None;
            settings::save(&saved);
            None
        }
        update::AfterUpdate::Failed(version) => {
            log::warn!("atualização: a da vez anterior, para {version}, não terminou");
            Some(version)
        }
    }
}

/// Primeira abertura desta versão? Grava a versão, para o modal aparecer uma vez só.
fn news_at_open(used_before: bool) -> bool {
    let mut saved = settings::load();
    let current = env!("CARGO_PKG_VERSION");
    let show = update::news_at_open(saved.seen.as_deref(), current, used_before);
    if saved.seen.as_deref() != Some(current) {
        saved.seen = Some(current.to_owned());
        settings::save(&saved);
    }
    show && !update::current_notes().is_empty()
}

/// Troca o cookie salvo por uma sessão aberta.
fn restore(api: &ApiClient) -> Task<Message> {
    let api = api.clone();
    Task::perform(
        async move {
            match api.refresh().await {
                Ok(user) => (Some(user), None),
                // Sessão vencida ou revogada: volta para o login, sem alarde.
                Err(err) if err.is_unauthorized() => (None, None),
                Err(err) => (None, Some(err.to_string())),
            }
        },
        |(user, error)| Message::Booted(user, error),
    )
}

/// Sem rede na abertura, a sessão salva continua valendo: espera e tenta de novo.
const RESTORE_RETRY: std::time::Duration = std::time::Duration::from_secs(5);

fn update(state: &mut State, message: Message) -> Task<Message> {
    match message {
        Message::Booted(None, Some(error)) if state.saved.is_some() => {
            state.screen = Screen::Booting(Some(error));
            return Task::perform(tokio::time::sleep(RESTORE_RETRY), |()| Message::Restore);
        }
        Message::Restore => return restore(&state.api),
        Message::Booted(user, error) => {
            sync_session(state);
            return match user {
                Some(user) => start_chat(state, user),
                None => {
                    state.screen = Screen::Auth(Auth::new(error));
                    Task::none()
                }
            };
        }
        Message::Authed(Ok(user)) => {
            sync_session(state);
            return start_chat(state, user);
        }
        Message::Authed(Err(message)) => {
            if let Screen::Auth(auth) = &mut state.screen {
                auth.busy = false;
                auth.error = Some(message);
            }
        }
        Message::Chat(_, chat::Msg::Logout) => {
            // Sai já do cofre e da tela: se o app fechar antes de a API responder, a sessão não
            // volta na próxima abertura.
            session::save(state.api.base_url(), None);
            state.saved = None;
            let hang_up = leave_voice(state);
            state.screen = Screen::Auth(Auth::new(None));
            let api = state.api.clone();
            let logout = Task::perform(async move { api.logout().await }, |_| Message::LoggedOut);
            return Task::batch([hang_up, logout]);
        }
        Message::LoggedOut => sync_session(state),
        Message::Tab(back) => {
            return if back {
                iced::widget::operation::focus_previous()
            } else {
                iced::widget::operation::focus_next()
            };
        }
        Message::CheckUpdate => {
            if !matches!(state.fetch, Fetch::Downloading(_)) {
                return look_for_update(Asked::Timer);
            }
        }
        Message::UpdateFound(found, asked) => {
            if asked == Asked::Button {
                state.search = match &found {
                    Ok(Some(_)) => Search::Idle,
                    Ok(None) => Search::Latest,
                    Err(_) => Search::Failed,
                };
            }
            let found = found.unwrap_or_else(|err| {
                log::warn!("atualização: não consegui conferir ({err})");
                None
            });
            // Sem resposta (ex.: sem rede), não apaga um aviso que já está na tela.
            let mut task = Task::none();
            if let Some(found) = found {
                let other = state.update.as_ref().is_none_or(|u| u.version != found.version);
                if other || matches!(state.fetch, Fetch::Idle | Fetch::Failed(_)) {
                    task = start_download(state, &found);
                }
                state.update = Some(found);
                if asked == Asked::Button {
                    return Task::batch([task, install(state, update::How::Quiet)]);
                }
            }
            // Na abertura instala sozinho, se não estiver numa chamada; depois, só avisa, para
            // não fechar o app no meio de uma conversa. Se a vez anterior falhou, a pessoa decide.
            let in_call = matches!(&state.screen, Screen::Home(chat) if chat.in_call());
            if asked == Asked::Open && !in_call && state.update.is_some() {
                state.update_screen = true;
                if state.failed.is_none() {
                    state.install_when_ready = Some(update::How::Quiet);
                }
            }
            return task;
        }
        Message::Downloaded(Ok(bytes)) => {
            state.fetch = Fetch::Ready(bytes);
            if let Some(how) = state.install_when_ready {
                return Task::done(Message::Install(how));
            }
        }
        Message::Downloaded(Err(err)) => {
            log::warn!("atualização: o download falhou ({err})");
            state.fetch = Fetch::Failed(err);
            state.install_when_ready = None;
        }
        Message::DownloadTick => {}
        Message::Install(how) => return install(state, how),
        Message::CloseRequested => {
            // Com o download pronto, instala sem janela e sem reabrir; o processo termina lá.
            if matches!(state.fetch, Fetch::Ready(_)) {
                let _ = install(state, update::How::OnClose);
            } else if state.update.is_some() {
                let fetch = match &state.fetch {
                    Fetch::Idle => "não começou",
                    Fetch::Downloading(_) => "ainda baixando",
                    Fetch::Ready(_) => "pronto",
                    Fetch::Failed(_) => "falhou",
                };
                log::info!("atualização: fechando sem instalar; o download {fetch}");
            }
            return iced::exit();
        }
        Message::SkipUpdate => {
            state.update_screen = false;
            state.install_when_ready = None;
        }
        Message::Notes(notes) => state.notes = notes,
        Message::Changelog(version) => {
            // O `explorer` abre a URL no navegador padrão, sem dependência nova.
            let url = update::release_url(&version);
            if let Err(err) = std::process::Command::new("explorer").arg(&url).spawn() {
                log::warn!("não abri {url} ({err})");
            }
        }
        Message::Chat(_, chat::Msg::News) => state.notes = Some(Notes::Current),
        Message::Chat(_, chat::Msg::UpdateApp) => {
            // Já achada, é só instalar; `install` baixa antes, se faltar.
            if state.update.is_some() {
                return install(state, update::How::Quiet);
            }
            state.search = Search::Running;
            return look_for_update(Asked::Button);
        }
        Message::Chat(epoch, msg) => {
            let Screen::Home(chat) = &mut state.screen else { return Task::none() };
            if epoch != state.epoch {
                return Task::none();
            }
            let mut task = chat.update(msg).map(move |msg| Message::Chat(epoch, msg));
            if chat.expired {
                task = Task::batch([task, leave_voice(state)]);
                state.screen =
                    Screen::Auth(Auth::new(Some("Sua sessão expirou. Entre de novo.".into())));
            }
            sync_session(state);
            return task;
        }
        other => {
            if let Screen::Auth(auth) = &mut state.screen {
                return edit_auth(&state.api, auth, other);
            }
        }
    }
    Task::none()
}

/// Entrou: abre o chat de uma sessão nova.
fn start_chat(state: &mut State, user: User) -> Task<Message> {
    state.epoch += 1;
    let epoch = state.epoch;
    let (chat, task) = Chat::new(state.api.clone(), user);
    state.screen = Screen::Home(Box::new(chat));
    if std::mem::take(&mut state.news_pending) {
        state.notes = Some(Notes::Current);
    }
    task.map(move |msg| Message::Chat(epoch, msg))
}

/// Fecha a chamada antes de sair da tela do chat. A resposta chega depois e é descartada.
/// Baixa o instalador de `found` em segundo plano.
fn start_download(state: &mut State, found: &cargo_packager_updater::Update) -> Task<Message> {
    let progress = Arc::new(update::Progress::default());
    state.fetch = Fetch::Downloading(progress.clone());
    Task::perform(update::download(found.clone(), progress), Message::Downloaded)
}

/// Roda o instalador baixado (o app fecha) ou, sem ele, baixa e instala depois.
fn install(state: &mut State, how: update::How) -> Task<Message> {
    let Some(found) = state.update.clone() else { return Task::none() };
    let in_call = matches!(&state.screen, Screen::Home(chat) if chat.in_call());
    match &state.fetch {
        // Na chamada, só ao fechar: o resto espera o botão "Reiniciar para atualizar".
        Fetch::Ready(_) if in_call && how != update::How::OnClose => {
            state.install_when_ready = None;
            Task::none()
        }
        Fetch::Ready(bytes) => {
            // Se o app não voltar na versão nova, a próxima abertura sabe que falhou.
            let mut saved = settings::load();
            saved.updating = Some(found.version.clone());
            settings::save(&saved);
            let bytes = bytes.as_ref().clone();
            log::info!("atualização: rodando o instalador da {} ({how:?})", found.version);
            if let Err(err) = update::install(&found, bytes, how) {
                log::warn!("atualização: o instalador não abriu ({err})");
                state.fetch = Fetch::Failed(err);
                state.install_when_ready = None;
            }
            Task::none()
        }
        Fetch::Downloading(_) => {
            state.install_when_ready = Some(how);
            Task::none()
        }
        Fetch::Idle | Fetch::Failed(_) => {
            state.install_when_ready = Some(how);
            start_download(state, &found)
        }
    }
}

fn leave_voice(state: &mut State) -> Task<Message> {
    let Screen::Home(chat) = &mut state.screen else { return Task::none() };
    chat.leave_voice().discard()
}

/// O WebSocket, a voz e o relógio do chat, só com a sessão aberta.
fn subscription(state: &State) -> Subscription<Message> {
    let mut check = Subscription::batch([
        iced::time::every(UPDATE_EVERY).map(|_| Message::CheckUpdate),
        iced::window::close_requests().map(|_| Message::CloseRequested),
    ]);
    if matches!(state.fetch, Fetch::Downloading(_)) {
        let tick = iced::time::every(std::time::Duration::from_millis(250));
        check = Subscription::batch([check, tick.map(|_| Message::DownloadTick)]);
    }
    if state.notes.is_some() {
        check = Subscription::batch([check, iced::keyboard::listen().filter_map(close_key)]);
    }
    if let Screen::Auth(_) = &state.screen {
        return Subscription::batch([check, iced::keyboard::listen().filter_map(auth_key)]);
    }
    let Screen::Home(chat) = &state.screen else { return check };
    let home = Subscription::batch([
        gateway::subscription(&state.api, state.epoch).map(chat::Msg::Gateway),
        chat.voice_subscription(),
        iced::time::every(std::time::Duration::from_secs(1)).map(|_| chat::Msg::Tick),
        iced::window::events().filter_map(|(_, event)| match event {
            iced::window::Event::Focused => Some(chat::Msg::Focus(true)),
            iced::window::Event::Unfocused => Some(chat::Msg::Focus(false)),
            iced::window::Event::Opened { size, .. } | iced::window::Event::Resized(size) => {
                Some(chat::Msg::WindowSize(size))
            }
            _ => None,
        }),
    ])
    .with(state.epoch)
    .map(|(epoch, msg)| Message::Chat(epoch, msg));
    Subscription::batch([check, home])
}

/// Teclas que nenhum campo usou na tela de entrada: Tab e Shift+Tab trocam de campo, e Enter
/// entra (num campo, o Enter já chega pelo `on_submit` dele).
#[allow(clippy::needless_pass_by_value, reason = "o filter_map do iced entrega o evento por valor")]
fn auth_key(event: iced::keyboard::Event) -> Option<Message> {
    use iced::keyboard::{Event, Key, key::Named};
    match event {
        Event::KeyPressed { key: Key::Named(Named::Tab), modifiers, .. } => {
            Some(Message::Tab(modifiers.shift()))
        }
        Event::KeyPressed { key: Key::Named(Named::Enter), .. } => Some(Message::Submit),
        _ => None,
    }
}

/// Esc fecha o modal de novidades.
#[allow(clippy::needless_pass_by_value, reason = "o filter_map do iced entrega o evento por valor")]
fn close_key(event: iced::keyboard::Event) -> Option<Message> {
    use iced::keyboard::{Event, Key, key::Named};
    matches!(event, Event::KeyPressed { key: Key::Named(Named::Escape), .. })
        .then_some(Message::Notes(None))
}

/// De quanto em quanto tempo, com o app aberto, procura uma versão nova.
const UPDATE_EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

/// O cookie muda a cada refresh e some no logout; o cofre acompanha.
fn sync_session(state: &mut State) {
    let cookie = state.api.refresh_cookie();
    if cookie != state.saved {
        session::save(state.api.base_url(), cookie.as_deref());
        state.saved = cookie;
    }
}

fn edit_auth(api: &ApiClient, auth: &mut Auth, message: Message) -> Task<Message> {
    let form = &mut auth.form;
    match message {
        Message::Mode(mode) => {
            auth.mode = mode;
            auth.error = None;
        }
        Message::Login(v) => form.login = v,
        Message::Username(v) => form.username = v,
        Message::DisplayName(v) => form.display_name = v,
        Message::Password(v) => form.password = v,
        Message::Submit if !auth.busy => {
            auth.busy = true;
            auth.error = None;
            let api = api.clone();
            let login = form.login.trim().to_owned();
            let password = form.password.clone();
            if auth.mode == Mode::Login {
                let req = LoginRequest { login, password };
                return Task::perform(async move { api.login(&req).await }, authed);
            }
            let req = RegisterRequest {
                login,
                username: form.username.trim().to_owned(),
                display_name: form.display_name.trim().to_owned(),
                password,
            };
            return Task::perform(async move { api.register(&req).await }, authed);
        }
        _ => {}
    }
    Task::none()
}

fn authed(result: Result<User, ApiError>) -> Message {
    Message::Authed(result.map_err(|err| err.to_string()))
}

fn view(state: &State) -> Element<'_, Message> {
    if state.update_screen
        && let Some(found) = &state.update
    {
        return update_screen(state, found);
    }
    let content = match &state.screen {
        Screen::Booting(error) => {
            let label = match error {
                Some(err) => format!("Sem conexão com o servidor ({err}). Tentando de novo…"),
                None => "Conectando ao servidor…".to_owned(),
            };
            container(text(label).color(theme::c().muted)).center(Length::Fill).into()
        }
        Screen::Auth(auth) => auth_view(auth),
        Screen::Home(chat) => {
            let epoch = state.epoch;
            chat.view(update_status(
                state.update.as_ref().map(|found| found.version.as_str()),
                &state.fetch,
                &state.search,
                state.install_when_ready.is_some(),
                chat.in_call(),
            ))
            .map(move |msg| Message::Chat(epoch, msg))
        }
    };
    let page = match &state.update {
        Some(found) => column![update_bar(state, found), content].into(),
        None => content,
    };
    let (version, notes) = match (state.notes, &state.update) {
        (Some(Notes::Update), Some(found)) => (found.version.clone(), update::notes(found)),
        (Some(Notes::Current), _) => {
            (env!("CARGO_PKG_VERSION").to_owned(), update::current_notes())
        }
        _ => return page,
    };
    let list: Element<'_, Message> = if notes.is_empty() {
        text("Sem novidades registradas.").color(theme::c().muted).into()
    } else {
        notes_list(notes)
    };
    let card = container(
        column![
            text!("Novidades da versão {version}").size(20).font(chat::bold()),
            list,
            row![
                button("Ok").on_press(Message::Notes(None)).style(theme::primary_button),
                button("Changelog completo")
                    .on_press(Message::Changelog(version))
                    .style(theme::secondary_button),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(420)
    // O iced não desfoca o que está por trás; um véu leve e a sombra difusa do cartão fazem o
    // papel do blur, com o app ainda visível.
    .style(|_| container::Style {
        shadow: iced::Shadow {
            color: iced::Color { a: 0.5, ..iced::Color::BLACK },
            offset: iced::Vector::new(0.0, 8.0),
            blur_radius: 32.0,
        },
        ..chat::card_style()
    });
    let backdrop = center(card).style(|_| container::Style {
        background: Some(iced::Color { a: 0.35, ..iced::Color::BLACK }.into()),
        ..container::Style::default()
    });
    stack![page, opaque(backdrop)].into()
}

/// A lista de novidades, um item por linha.
fn notes_list<'a>(notes: Vec<&str>) -> Element<'a, Message> {
    column(notes.into_iter().map(|note| text!("• {note}").into())).spacing(6).into()
}

/// O que a aba Sobre mostra do atualizador. `version` é a versão nova já achada, e `restarting`,
/// se ela instala sozinha no fim do download. Reiniciar fecha o app: nunca durante uma chamada.
fn update_status(
    version: Option<&str>,
    fetch: &Fetch,
    search: &Search,
    restarting: bool,
    in_call: bool,
) -> chat::UpdateStatus {
    let status =
        |text: String, button, enabled| chat::UpdateStatus { text, failed: false, button, enabled };
    let Some(version) = version else {
        const UPDATE: &str = "Procurar e atualizar";
        return match search {
            Search::Idle if in_call => status(
                "Procura e baixa a versão nova. O Call só reinicia depois da chamada.".to_owned(),
                UPDATE,
                true,
            ),
            Search::Idle => status(
                "Procura a versão nova, baixa, instala e abre o Call de novo.".to_owned(),
                UPDATE,
                true,
            ),
            Search::Running => status("Procurando a versão nova…".to_owned(), UPDATE, false),
            Search::Latest => {
                status("Você já está na versão mais nova.".to_owned(), "Procurar de novo", true)
            }
            Search::Failed => chat::UpdateStatus {
                failed: true,
                ..status(
                    "Não deu para procurar a versão nova. Confira a internet e tente de novo."
                        .to_owned(),
                    "Tentar de novo",
                    true,
                )
            },
        };
    };
    match fetch {
        Fetch::Idle | Fetch::Downloading(_) => {
            let percent = match fetch {
                Fetch::Downloading(progress) => progress.percent(),
                _ => None,
            };
            let percent = percent.map_or(String::new(), |percent| format!(" ({percent}%)"));
            let next = match (in_call, restarting) {
                (true, _) => " O Call só reinicia depois da chamada.",
                (false, true) => " O Call reinicia sozinho no fim.",
                (false, false) => "",
            };
            status(
                format!("Baixando a versão {version}{percent}.{next}"),
                "Reiniciar para atualizar",
                !in_call && !restarting,
            )
        }
        Fetch::Ready(_) if in_call => {
            status(format!("A versão {version} está pronta."), "Reiniciar depois da chamada", false)
        }
        Fetch::Ready(_) => {
            status(format!("A versão {version} está pronta."), "Reiniciar para atualizar", true)
        }
        Fetch::Failed(err) => chat::UpdateStatus {
            failed: true,
            ..status(format!("A atualização falhou: {err}"), "Tentar de novo", true)
        },
    }
}

/// O que o download e a instalação estão fazendo, para as duas telas.
fn fetch_status(state: &State) -> String {
    match &state.fetch {
        Fetch::Downloading(progress) => match progress.percent() {
            Some(percent) => format!("Baixando... {percent}%"),
            None => "Baixando…".to_owned(),
        },
        Fetch::Ready(_) if state.install_when_ready.is_some() => {
            "Instalando; o Call abre de novo sozinho…".to_owned()
        }
        Fetch::Idle => "Baixando…".to_owned(),
        Fetch::Ready(_) => "Pronta para instalar.".to_owned(),
        Fetch::Failed(err) => format!("A atualização falhou: {err}"),
    }
}

/// A tela da abertura com versão nova: cobre o app enquanto baixa e instala, com as novidades.
/// Segue os diálogos do chat: título, seções em maiúsculas e as ações no rodapé, a principal à
/// direita.
fn update_screen<'a>(
    state: &'a State,
    found: &'a cargo_packager_updater::Update,
) -> Element<'a, Message> {
    // Os dois botões da falha, à direita; o texto nunca quebra dentro do botão.
    let footer = || -> Option<Element<'a, Message>> {
        let action = |label| button(text(label).wrapping(text::Wrapping::None)).padding([8, 14]);
        Some(
            row![
                space().width(Length::Fill),
                action("Continuar sem atualizar")
                    .on_press(Message::SkipUpdate)
                    .style(theme::secondary_button),
                action("Tentar de novo").on_press(Message::Install(update::How::Quiet)),
            ]
            .spacing(8)
            .into(),
        )
    };
    let (status, footer): (Element<'a, Message>, Option<Element<'a, Message>>) =
        match (&state.fetch, &state.failed) {
            (Fetch::Failed(err), _) => (alert("A atualização falhou.", err.clone()), footer()),
            // A vez anterior não terminou: em vez de tentar sozinho de novo, a pessoa escolhe.
            (_, Some(version)) if state.install_when_ready.is_none() => (
                alert(
                    format!("A atualização para {version} não terminou."),
                    "O Call fechou para instalar e voltou na versão de antes. Tente de novo ou \
                     continue sem atualizar."
                        .to_owned(),
                ),
                footer(),
            ),
            (Fetch::Downloading(progress), _) => {
                let percent = progress.percent();
                let bar = progress_bar(0.0..=100.0, percent.unwrap_or(0) as f32).girth(6).style(
                    |theme: &iced::Theme| progress_bar::Style {
                        background: theme::c().high.into(),
                        bar: theme.palette().primary.into(),
                        border: iced::Border { radius: 3.0.into(), ..iced::Border::default() },
                    },
                );
                let label = row![
                    text("Baixando a versão nova")
                        .size(13)
                        .color(theme::c().muted)
                        .width(Length::Fill),
                    text(percent.map_or(String::new(), |p| format!("{p}%")))
                        .size(13)
                        .color(theme::c().muted),
                ];
                (column![label, bar].spacing(6).into(), None)
            }
            _ => (
                text("Instalando; o Call abre de novo sozinho…")
                    .size(13)
                    .color(theme::c().muted)
                    .into(),
                None,
            ),
        };
    let mut body = column![
        column![
            text("Atualizando o Call").size(20).font(chat::bold()),
            text!("Versão {} → {}", found.current_version, found.version)
                .size(13)
                .color(theme::c().muted),
        ]
        .spacing(4),
    ]
    .spacing(20);
    let notes = update::notes(found);
    if !notes.is_empty() {
        let label = text("Novidades").size(13).font(chat::bold()).color(theme::c().muted);
        body = body.push(column![label, notes_list(notes)].spacing(8));
    }
    body = body.push(status);
    if let Some(footer) = footer {
        body = body.push(footer);
    }
    center(container(body).padding(24).width(540).style(|_| chat::card_style())).into()
}

/// Um aviso de erro em bloco: o que houve, e embaixo, menor, o detalhe ou o que fazer.
fn alert<'a>(title: impl text::IntoFragment<'a>, detail: String) -> Element<'a, Message> {
    container(
        column![text(title).font(chat::bold()), text(detail).size(13).color(theme::c().muted),]
            .spacing(4),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(theme::c().background.into()),
        border: iced::Border { color: theme::c().danger, width: 1.0, radius: 8.0.into() },
        ..container::Style::default()
    })
    .into()
}

/// Faixa no topo quando há uma versão nova: o download, depois "Reiniciar para atualizar".
fn update_bar<'a>(
    state: &'a State,
    found: &'a cargo_packager_updater::Update,
) -> Element<'a, Message> {
    let news = button("Ver novidades")
        .on_press(Message::Notes(Some(Notes::Update)))
        .style(theme::secondary_button);
    let in_call = matches!(&state.screen, Screen::Home(chat) if chat.in_call());
    let (label, action): (String, Element<'a, Message>) = match &state.fetch {
        Fetch::Ready(_) if state.install_when_ready.is_none() => (
            format!("A versão {} do Call está pronta.", found.version),
            row![
                news,
                // Reiniciar fecha o app: nunca no meio de uma chamada.
                button(if in_call {
                    "Reiniciar depois da chamada"
                } else {
                    "Reiniciar para atualizar"
                })
                .on_press_maybe((!in_call).then_some(Message::Install(update::How::Quiet)))
                .style(theme::primary_button),
            ]
            .spacing(8)
            .into(),
        ),
        Fetch::Failed(_) => (
            fetch_status(state),
            row![
                news,
                button("Tentar de novo")
                    .on_press(Message::Install(update::How::Quiet))
                    .style(theme::primary_button)
            ]
            .spacing(8)
            .into(),
        ),
        _ => (format!("Versão {} do Call: {}", found.version, fetch_status(state)), news.into()),
    };
    let label = text(label).width(Length::Fill);
    let label = if matches!(state.fetch, Fetch::Failed(_)) {
        label.color(theme::c().danger)
    } else {
        label
    };
    container(row![label, action].spacing(12).align_y(iced::Alignment::Center))
        .padding([6, 12])
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(theme::c().panel.into()),
            ..container::Style::default()
        })
        .into()
}

/// O rótulo do campo que esconde o que se digita.
const PASSWORD: &str = "Senha";

/// A tela de entrada: à esquerda, o que é o Call; à direita, o formulário.
fn auth_view(auth: &Auth) -> Element<'_, Message> {
    let muted = theme::c().muted;
    let words = column![
        text("A sala está aberta.").size(44).line_height(1.1).font(theme::TITLE),
        text("Voz, tela e conversa com a sua turma, sem precisar ligar para ninguém.")
            .size(16)
            .line_height(1.5)
            .color(muted),
    ]
    .spacing(16)
    .max_width(400);
    let intro = container(column![
        text("Call").size(28).font(theme::TITLE),
        center(words).align_x(iced::Alignment::Start),
        text!("Versão {}", env!("CARGO_PKG_VERSION")).size(12).color(muted),
    ])
    .padding(48)
    .width(Length::FillPortion(2))
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(theme::c().panel.into()),
        ..container::Style::default()
    });

    let field = |label, value, on_input: fn(String) -> Message| {
        let input = text_input("", value)
            .on_input(on_input)
            .on_submit(Message::Submit)
            .secure(label == PASSWORD)
            .size(15)
            .padding([12, 14])
            .style(chat::field_style);
        column![text(label).font(chat::bold()), input].spacing(6)
    };
    let form = &auth.form;
    let register = auth.mode == Mode::Register;
    let mut fields = Column::new().spacing(16);
    fields = fields.push(field("Login", &form.login, Message::Login));
    if register {
        fields = fields
            .push(text("Só você sabe o login. Os outros veem o nome de usuário.").color(muted))
            .push(field(
                "Nome de usuário (o @ que os outros veem)",
                &form.username,
                Message::Username,
            ))
            .push(field("Nome de exibição", &form.display_name, Message::DisplayName));
    }
    fields = fields.push(field(PASSWORD, &form.password, Message::Password));
    if let Some(error) = &auth.error {
        let color = theme::c().danger;
        fields = fields
            .push(row![chat::icon(chat::ALERT, 18.0, color), text(error).color(color)].spacing(8));
    }
    let (title, submit, question, other, mode) = if register {
        ("Criar conta", "Criar conta", "Já tem conta?", "Entrar", Mode::Login)
    } else {
        ("Entrar", "Entrar", "Ainda não tem conta?", "Criar conta", Mode::Register)
    };
    let submit = if auth.busy { "Aguarde…" } else { submit };
    let switch = button(text(other).font(chat::bold()).color(theme::c().accent_text))
        .padding([4, 6])
        .on_press(Message::Mode(mode))
        .style(theme::ghost_button);
    let body = column![
        text(title).size(28).font(theme::TITLE),
        fields,
        button(text(submit).size(15).font(chat::bold()).center().width(Length::Fill))
            .width(Length::Fill)
            .padding([12, 14])
            .on_press_maybe((!auth.busy).then_some(Message::Submit))
            .style(theme::primary_button),
        container(row![text(question).color(muted), switch].align_y(iced::Alignment::Center),)
            .center_x(Length::Fill),
    ]
    .spacing(20)
    .max_width(360);
    // Criando conta numa janela baixa, os campos não cabem: rolam.
    let form = container(chat::scroll(container(body).padding(24).center_x(Length::Fill)))
        .width(Length::FillPortion(3))
        .center_y(Length::Fill);
    row![intro, form].into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{Event, Key, Location, Modifiers, key};

    fn press(key: Key, modifiers: Modifiers) -> Event {
        Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Code(key::Code::Tab),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        }
    }

    #[test]
    fn tab_moves_focus_and_enter_submits() {
        let tab = Key::Named(key::Named::Tab);
        let none = Modifiers::empty();
        assert!(matches!(auth_key(press(tab.clone(), none)), Some(Message::Tab(false))));
        assert!(matches!(auth_key(press(tab, Modifiers::SHIFT)), Some(Message::Tab(true))));
        assert!(matches!(
            auth_key(press(Key::Named(key::Named::Enter), none)),
            Some(Message::Submit)
        ));
        assert!(auth_key(press(Key::Character("a".into()), none)).is_none());
    }

    fn about(fetch: &Fetch, restarting: bool, in_call: bool) -> chat::UpdateStatus {
        update_status(Some("9.9.9"), fetch, &Search::Idle, restarting, in_call)
    }

    #[test]
    fn about_never_offers_a_restart_during_a_call() {
        let ready = Fetch::Ready(Arc::default());
        assert!(about(&ready, false, false).enabled);
        assert!(!about(&ready, false, true).enabled);

        let downloading = Fetch::Downloading(Arc::default());
        assert!(about(&downloading, false, false).enabled);
        assert!(!about(&downloading, false, true).enabled);
        assert!(!about(&downloading, true, false).enabled, "já vai reiniciar sozinho");
    }

    #[test]
    fn about_lets_you_try_again_after_a_failure() {
        let failed = about(&Fetch::Failed("sem rede".to_owned()), false, false);
        assert!(failed.failed && failed.enabled);
        assert!(failed.text.contains("sem rede"));
    }

    #[test]
    fn the_button_tells_up_to_date_from_a_failed_search() {
        let mut state = State {
            api: ApiClient::new("http://localhost"),
            screen: Screen::Booting(None),
            epoch: 0,
            saved: None,
            update: None,
            fetch: Fetch::Idle,
            search: Search::Idle,
            install_when_ready: None,
            failed: None,
            update_screen: false,
            notes: None,
            news_pending: false,
        };
        let status = |state: &State| update_status(None, &state.fetch, &state.search, false, false);
        state.search = Search::Running;
        assert!(!status(&state).enabled, "um clique por vez");

        let _ = update(&mut state, Message::UpdateFound(Err("fora".to_owned()), Asked::Timer));
        assert!(matches!(state.search, Search::Running), "só a resposta do botão conta");

        let _ = update(&mut state, Message::UpdateFound(Ok(None), Asked::Button));
        assert!(!status(&state).failed && status(&state).enabled);

        let _ = update(&mut state, Message::UpdateFound(Err("fora".to_owned()), Asked::Button));
        assert!(status(&state).failed && status(&state).enabled);
    }
}
