//! O player do YouTube no Windows: uma janela sem moldura que pertence à do Call e anda com ela, com o WebView2
//! (o Edge que já vem no sistema). Não é uma janela filha porque, numa placa de vídeo de verdade, o desenho do
//! iced pode cobrir as filhas: o vídeo tocava sem aparecer.
#![allow(unsafe_code, reason = "o WebView2 e a janela dele só existem como COM e Win32")]

use std::{
    cell::RefCell,
    sync::{Arc, atomic::Ordering, mpsc},
    time::Instant,
};

use iced::{
    Rectangle, Task,
    futures::channel::mpsc::UnboundedSender,
    window::{self, raw_window_handle::RawWindowHandle},
};
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_WEB_ERROR_STATUS,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, CreateCoreWebView2EnvironmentWithOptions,
        ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Environment,
        ICoreWebView2EnvironmentOptions,
    },
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{BLACK_BRUSH, ClientToScreen, GetStockObject, HBRUSH},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook},
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
            Shell::SHCreateMemStream,
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
                EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, GetClientRect, GetMessageW,
                GetWindowThreadProcessId, IDC_ARROW, IsChild, IsIconic, IsWindowVisible,
                LoadCursorW, MSG, OBJID_WINDOW, PostMessageW, PostQuitMessage, RegisterClassExW,
                SW_HIDE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SetTimer, SetWindowPos,
                ShowWindow, TranslateMessage, WINEVENT_OUTOFCONTEXT, WM_APP, WM_DESTROY, WM_SIZE,
                WM_TIMER, WNDCLASSEXW, WS_CLIPCHILDREN, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
                WS_POPUP,
            },
        },
    },
    core::{Error, HSTRING, PCWSTR, PWSTR, Result, w},
};

use super::{Event, Shared, TICK_MS, event, order};

const CLASS: PCWSTR = w!("CallYouTube");
/// O endereço da página, que só existe aqui dentro. O YouTube exige um `Referer` com o identificador do app
/// (o do instalador, `app.call.desktop`) e recusa o vídeo sem ele (erro 153).
const PAGE: &str = "https://app.call.desktop/";
const HTML: &str = include_str!("player.html");
/// O lugar do player mudou.
const WM_PLACE: u32 = WM_APP;

/// O que o [`window_proc`] alcança. Uma janela por thread.
struct View {
    window: HWND,
    /// A janela do Call.
    owner: HWND,
    controller: ICoreWebView2Controller,
    page: ICoreWebView2,
    shared: Arc<Shared>,
}

thread_local! {
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
}

/// Abre o player numa thread só dele, preso à janela do Call.
pub fn start(shared: Arc<Shared>, events: UnboundedSender<Event>) -> Task<Event> {
    window::oldest()
        .and_then(move |id| {
            let (shared, events) = (shared.clone(), events.clone());
            window::run(id, move |window| {
                let Ok(handle) = window.window_handle() else { return };
                let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
                let owner = handle.hwnd.get();
                std::thread::spawn(move || {
                    if let Err(err) = run(owner, &shared, &events) {
                        log::error!("youtube: o player não abriu ({err})");
                        let why =
                            "O player do YouTube não abriu. Confira se o WebView2 está instalado.";
                        let _ = events.unbounded_send(Event::Failed(why.to_owned()));
                    }
                });
            })
        })
        .discard()
}

/// Avisa a thread do player de que o lugar dele mudou, sem esperar por ela.
pub fn wake(shared: &Shared) {
    let window = shared.window.load(Ordering::Relaxed);
    if window != 0 {
        let window = HWND(window as *mut _);
        let _ = unsafe { PostMessageW(Some(window), WM_PLACE, WPARAM(0), LPARAM(0)) };
    }
}

/// O COM desta thread, fechado por último.
struct Com;

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

/// Mostra o vídeo por cima da janela `owner` até o [`super::Viewer`] ser solto. Chame de uma thread só para isto.
fn run(owner: isize, shared: &Arc<Shared>, events: &UnboundedSender<Event>) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let _com = Com;
    let owner = HWND(owner as *mut _);
    let window = window(owner)?;
    let environment = environment()?;
    let controller = controller(&environment, window)?;
    let page = unsafe { controller.CoreWebView2()? };
    protect(&page)?;
    listen(&page, events)?;
    serve(&page, &environment)?;

    VIEW.set(Some(View {
        window,
        owner,
        controller: controller.clone(),
        page: page.clone(),
        shared: shared.clone(),
    }));
    unsafe {
        controller.SetIsVisible(true)?;
        page.Navigate(&HSTRING::from(PAGE))?;
        SetTimer(Some(window), 1, TICK_MS, None);
        // Termina com esta thread. Se falhar, o tique ainda leva o vídeo atrás da janela, aos saltos.
        let (mut process, first) = (0, EVENT_OBJECT_SHOW);
        let thread = GetWindowThreadProcessId(owner, Some(&raw mut process));
        let (last, how) = (EVENT_OBJECT_LOCATIONCHANGE, WINEVENT_OUTOFCONTEXT);
        SetWinEventHook(first, last, None, Some(owner_changed), process, thread, how);
    }
    shared.window.store(window.0 as isize, Ordering::Relaxed);
    let at = shared.state().place();
    place(window, owner, at);

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
    }
    shared.window.store(0, Ordering::Relaxed);
    VIEW.set(None);
    unsafe { controller.Close() }
}

/// A janela do player, ainda escondida.
fn window(owner: HWND) -> Result<HWND> {
    let instance: HINSTANCE = unsafe { GetModuleHandleW(None) }?.into();
    let class = WNDCLASSEXW {
        cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(0),
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }?,
        hbrBackground: HBRUSH(unsafe { GetStockObject(BLACK_BRUSH) }.0),
        lpszClassName: CLASS,
        ..WNDCLASSEXW::default()
    };
    // Da segunda vez em diante a classe já existe, e o erro não importa: sem ela, a janela falha.
    unsafe { RegisterClassExW(&raw const class) };
    // Fora da barra de tarefas e do Alt+Tab, sempre logo acima do Call e abaixo do que o cobrir.
    let (ex, style) = (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, WS_POPUP | WS_CLIPCHILDREN);
    let (title, instance) = (w!("YouTube na sala"), Some(instance));
    unsafe {
        CreateWindowExW(ex, CLASS, title, style, 0, 0, 1, 1, Some(owner), None, instance, None)
    }
}

/// Põe o player em `at` da janela do Call, ou o esconde.
fn place(window: HWND, owner: HWND, at: Option<Rectangle>) {
    // Com o Call ao lado do relógio, o Windows não esconde o player sozinho.
    let there = unsafe { IsWindowVisible(owner).as_bool() && !IsIconic(owner).as_bool() };
    let Some(at) = at.filter(|_| there) else {
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
        return;
    };
    let mut corner = POINT::default();
    let _ = unsafe { ClientToScreen(owner, &raw mut corner) };
    let dpi = unsafe { GetDpiForWindow(owner) };
    let (x, y, width, height) = pixels(at, dpi);
    let (x, y) = (corner.x + x, corner.y + y);
    let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW;
    let _ = unsafe { SetWindowPos(window, None, x, y, width, height, flags) };
}

/// A janela do Call andou, sumiu ou voltou: o player vai junto, sem esperar o tique.
extern "system" fn owner_changed(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if object != OBJID_WINDOW.0 {
        return;
    }
    let view = VIEW.with_borrow(|view| {
        let view = view.as_ref().filter(|view| view.owner == window)?;
        Some((view.window, view.owner, view.shared.clone()))
    });
    if let Some((window, owner, shared)) = view {
        let at = shared.state().place();
        place(window, owner, at);
    }
}

/// Um lugar do iced em pontos da tela, com as bordas onde o iced as desenha.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // cabe numa tela
fn pixels(at: Rectangle, dpi: u32) -> (i32, i32, i32, i32) {
    let px = |v: f32| (v * dpi as f32 / 96.0).round() as i32;
    let (x, y) = (px(at.x), px(at.y));
    (x, y, px(at.x + at.width) - x, px(at.y + at.height) - y)
}

/// Estica o player até as bordas da janela dele.
fn fit(window: HWND) {
    let controller = VIEW.with_borrow(|view| view.as_ref().map(|v| v.controller.clone()));
    let mut rect = RECT::default();
    if let Some(controller) = controller
        && unsafe { GetClientRect(window, &raw mut rect) }.is_ok()
    {
        let _ = unsafe { controller.SetBounds(rect) };
    }
}

extern "system" fn window_proc(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => fit(window),
        WM_TIMER | WM_PLACE => {
            let view = VIEW.with_borrow(|view| {
                view.as_ref().map(|view| (view.owner, view.page.clone(), view.shared.clone()))
            });
            if let Some((owner, page, shared)) = view {
                follow(window, owner, &page, &shared, msg == WM_TIMER);
            }
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => {}
    }
    unsafe { DefWindowProcW(window, msg, wp, lp) }
}

/// Leva ao player o que mudou: o lugar dele e, a cada `tick`, o ponto da sala.
fn follow(window: HWND, owner: HWND, page: &ICoreWebView2, shared: &Shared, tick: bool) {
    let (show, at) = {
        let state = shared.state();
        (state.show.clone(), state.place())
    };
    let Some(show) = show else {
        let _ = unsafe { DestroyWindow(window) };
        return;
    };
    place(window, owner, at);
    if !tick {
        return;
    }
    give_focus_back(window, owner);
    if let Some(order) = order(&show, Instant::now()) {
        let _ = unsafe { page.PostWebMessageAsString(&HSTRING::from(order)) };
    }
}

/// Um clique no vídeo vale, mas o teclado volta para o Call: o iced não o pediria de volta. O evento de foco do
/// WebView2 chega antes de o navegador terminar de pegá-lo, então isto é conferido a cada tique.
fn give_focus_back(window: HWND, owner: HWND) {
    // As duas janelas dividem a fila de entrada: aqui aparece o foco de qualquer uma, e o do navegador.
    let focused = unsafe { GetFocus() };
    if focused == window || unsafe { IsChild(window, focused) }.as_bool() {
        let _ = unsafe { SetFocus(Some(owner)) };
    }
}

/// Um erro da ponte do WebView2 como erro do Windows.
fn failed(err: webview2_com::Error) -> Error {
    match err {
        webview2_com::Error::WindowsError(err) => err,
        other => Error::new(E_FAIL, format!("{other:?}")),
    }
}

/// O Edge com os dados numa pasta do Call, separada da do navegador da pessoa.
fn environment() -> Result<ICoreWebView2Environment> {
    let folder = std::env::var_os("LOCALAPPDATA")
        .map(|dir| std::path::PathBuf::from(dir).join("Call").join("youtube"))
        .ok_or_else(|| Error::new(E_FAIL, "sem LOCALAPPDATA"))?;
    let folder = HSTRING::from(folder.as_path());
    let options = CoreWebView2EnvironmentOptions::default();
    // Quem pôs o vídeo na fila já clicou, mas no app: para o player, ninguém clicou nele.
    let arguments = "--autoplay-policy=no-user-gesture-required";
    unsafe { options.set_additional_browser_arguments(arguments.to_owned()) };
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let (sender, receiver) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |code, environment| {
            code?;
            let _ = sender.send(environment);
            Ok(())
        }),
    )
    .map_err(failed)?;
    receiver.try_recv().ok().flatten().ok_or_else(|| E_FAIL.into())
}

fn controller(
    environment: &ICoreWebView2Environment,
    window: HWND,
) -> Result<ICoreWebView2Controller> {
    let environment = environment.clone();
    let (sender, receiver) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            environment
                .CreateCoreWebView2Controller(window, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |code, controller| {
            code?;
            let _ = sender.send(controller);
            Ok(())
        }),
    )
    .map_err(failed)?;
    receiver.try_recv().ok().flatten().ok_or_else(|| E_FAIL.into())
}

/// Lê um texto que o WebView2 devolve por ponteiro.
fn read(get: impl FnOnce(*mut PWSTR) -> Result<()>) -> Result<String> {
    let mut text = PWSTR::null();
    get(&raw mut text)?;
    Ok(take_pwstr(text))
}

/// A página é só o player: não sai do endereço dela, não abre janelas nem pede permissões.
fn protect(page: &ICoreWebView2) -> Result<()> {
    let mut token = 0;
    unsafe {
        let settings = page.Settings()?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        let navigation = NavigationStartingEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            let stays = read(|uri| args.Uri(uri)).is_ok_and(|uri| uri == PAGE);
            args.SetCancel(!stays)
        }));
        page.add_NavigationStarting(&navigation, &raw mut token)?;
        let loaded = NavigationCompletedEventHandler::create(Box::new(|_, args| {
            let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
            if let Some(args) = args {
                args.WebErrorStatus(&raw mut status)?;
            }
            log::info!("youtube: página carregada, erro {}", status.0);
            Ok(())
        }));
        page.add_NavigationCompleted(&loaded, &raw mut token)?;
        // "Assistir no YouTube" abre no navegador da pessoa.
        let new_window = NewWindowRequestedEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            args.SetHandled(true)?;
            let uri = read(|uri| args.Uri(uri))?;
            if uri.starts_with("https://www.youtube.com/") || uri.starts_with("https://youtu.be/") {
                let _ = std::process::Command::new("explorer").arg(&uri).spawn();
            }
            Ok(())
        }));
        page.add_NewWindowRequested(&new_window, &raw mut token)?;
        let permission = PermissionRequestedEventHandler::create(Box::new(|_, args| match args {
            Some(args) => args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY),
            None => Ok(()),
        }));
        page.add_PermissionRequested(&permission, &raw mut token)
    }
}

/// Repassa ao app o que a página conta. O que vem de dentro do quadro do YouTube não chega aqui.
fn listen(page: &ICoreWebView2, events: &UnboundedSender<Event>) -> Result<()> {
    let events = events.clone();
    let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let message = read(|text| unsafe { args.TryGetWebMessageAsString(text) })?;
        if let Some(event) = event(&message) {
            let _ = events.unbounded_send(event);
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe { page.add_WebMessageReceived(&handler, &raw mut token) }
}

/// Responde [`PAGE`] com a página que está dentro do app.
fn serve(page: &ICoreWebView2, environment: &ICoreWebView2Environment) -> Result<()> {
    let environment = environment.clone();
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        unsafe {
            let stream = SHCreateMemStream(Some(HTML.as_bytes()));
            let kind = w!("Content-Type: text/html; charset=utf-8");
            let response =
                environment.CreateWebResourceResponse(stream.as_ref(), 200, w!("OK"), kind)?;
            args.SetResponse(&response)
        }
    }));
    let mut token = 0;
    unsafe {
        let every = HSTRING::from(format!("{PAGE}*"));
        page.AddWebResourceRequestedFilter(&every, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        page.add_WebResourceRequested(&handler, &raw mut token)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Mutex, atomic::AtomicIsize},
        time::Duration,
    };

    use iced::futures::channel::mpsc::unbounded;
    use proto::{MusicPlayer, QueueItem, TrackId, UserId, Video, music::VIDEO_MAX_MS};
    use uuid::Uuid;
    use windows::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            GetWindowRect, PostThreadMessageW, SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS,
            ShowWindowAsync, WINDOW_EX_STYLE, WM_QUIT, WS_VISIBLE,
        },
    };

    use super::*;
    use crate::{
        music::Now,
        youtube::{Show, State},
    };

    /// Guarda o log, para a falha do teste dizer até onde o player foi.
    struct Log(Mutex<Vec<String>>);

    static LOG: Log = Log(Mutex::new(Vec::new()));

    impl log::Log for Log {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }

        fn log(&self, record: &log::Record) {
            if record.target().contains("youtube") {
                self.0.lock().unwrap().push(record.args().to_string());
            }
        }

        fn flush(&self) {}
    }

    /// Precisa de uma tela, do WebView2 e da internet: abre o vídeo de demonstração da documentação do
    /// YouTube. `cargo test -p call-desktop youtube -- --ignored`.
    #[test]
    #[ignore = "abre o player do YouTube na tela"]
    fn the_official_player_accepts_the_app() {
        log::set_logger(&LOG).unwrap();
        log::set_max_level(log::LevelFilter::Info);
        let item = QueueItem {
            id: 7,
            track_id: TrackId(Uuid::nil()),
            duration_ms: VIDEO_MAX_MS,
            user_id: UserId(Uuid::nil()),
            video: Some(Video { id: "M7lc1UVf-VE".into(), title: "Demonstração".into() }),
        };
        let player = MusicPlayer {
            items: vec![item],
            current: 7,
            playing: true,
            position_ms: 0,
            repeat: false,
        };
        let now = Now::new(&player, Instant::now()).unwrap();
        let bounds = Rectangle { x: 20.0, y: 40.0, width: 480.0, height: 270.0 };
        let show = Some(Show { now, volume: 10 });
        let state = State { show, bounds: Some(bounds), covered: false };
        let shared = Arc::new(Shared { state: Mutex::new(state), window: AtomicIsize::new(0) });
        let (owner, owner_thread) = owner();
        let (events, mut receiver) = unbounded();
        let window = std::thread::spawn({
            let shared = shared.clone();
            move || run(owner, &shared, &events)
        });

        // Numa máquina de nuvem, o YouTube pede para provar que não é um robô, e o player conta o mesmo
        // erro 150 de um vídeo que não sai do site. Sem um `Referer` aceito, seria o 153.
        let robot = || LOG.0.lock().unwrap().iter().any(|line| line == "youtube: error 7 150");
        let end = Instant::now() + Duration::from_secs(60);
        let mut heard = None;
        while heard.is_none() && !robot() && Instant::now() < end && !window.is_finished() {
            std::thread::sleep(Duration::from_millis(200));
            heard = receiver.try_recv().ok();
        }
        let player = || HWND(shared.window.load(Ordering::Relaxed) as *mut _);
        let visible = || unsafe { IsWindowVisible(player()) }.as_bool();
        let place = || {
            let mut rect = RECT::default();
            unsafe { GetWindowRect(player(), &raw mut rect) }.unwrap();
            (rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top)
        };
        let settle = || std::thread::sleep(Duration::from_millis(500));
        let dpi = unsafe { GetDpiForWindow(player()) };
        let (x, y, width, height) = pixels(bounds, dpi);
        assert!(visible());
        assert_eq!(place(), (100 + x, 100 + y, width, height), "dentro da janela do Call");
        shared.state().covered = true;
        wake(&shared);
        settle();
        assert!(!visible(), "um menu abriu por cima");
        shared.state().covered = false;
        shared.state().bounds = Some(Rectangle { x: 0.0, width: 240.0, ..bounds });
        wake(&shared);
        settle();
        assert!(visible());
        assert_eq!((place().0, place().2), (100, pixels(bounds, dpi).2 / 2));
        let call = HWND(owner as *mut _);
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS;
        unsafe { SetWindowPos(call, None, 140, 160, 800, 500, flags) }.unwrap();
        settle();
        assert_eq!((place().0, place().1), (140, 160 + y), "anda com a janela do Call");
        let _ = unsafe { ShowWindowAsync(call, SW_HIDE) };
        settle();
        assert!(!visible(), "o Call foi para o lado do relógio");
        let _ = unsafe { ShowWindowAsync(call, SW_SHOWNOACTIVATE) };
        settle();
        assert!(visible(), "o Call voltou");

        shared.state().show = None;
        window.join().unwrap().unwrap();
        unsafe { PostThreadMessageW(owner_thread, WM_QUIT, WPARAM(0), LPARAM(0)) }.unwrap();
        let played = matches!(heard, Some(Event::Length { item: 7, duration_ms: 60_000.. }));
        assert!(played || robot(), "{heard:?}; {:#?}", LOG.0.lock().unwrap());
    }

    /// Uma janela em (100, 100), no lugar da do Call, e a thread dela.
    fn owner() -> (isize, u32) {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let (class, style) = (w!("STATIC"), WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN);
            let ex = WINDOW_EX_STYLE::default();
            let window = unsafe {
                CreateWindowExW(ex, class, class, style, 100, 100, 800, 500, None, None, None, None)
            }
            .unwrap();
            sender.send((window.0 as isize, unsafe { GetCurrentThreadId() })).unwrap();
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
                unsafe { DispatchMessageW(&raw const msg) };
            }
        });
        receiver.recv().unwrap()
    }

    #[test]
    fn the_player_covers_the_place_in_any_scale() {
        let at = Rectangle { x: 10.3, y: 20.0, width: 480.0, height: 270.0 };
        assert_eq!(pixels(at, 96), (10, 20, 480, 270));
        assert_eq!(pixels(at, 144), (15, 30, 720, 405));
    }
}
