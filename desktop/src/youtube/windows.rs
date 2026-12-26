//! A janela do player do YouTube no Windows, com o WebView2 (o Edge que já vem no sistema).
#![allow(unsafe_code, reason = "o WebView2 e a janela dele só existem como COM e Win32")]

use std::{
    cell::RefCell,
    sync::{Mutex, PoisonError, mpsc},
    time::Instant,
};

use iced::futures::channel::mpsc::UnboundedSender;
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
        Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            Shell::SHCreateMemStream,
            WindowsAndMessaging::{
                AdjustWindowRect, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
                DispatchMessageW, GetClientRect, GetMessageW, IDC_ARROW, LoadCursorW, MINMAXINFO,
                MSG, PostQuitMessage, RegisterClassExW, SW_SHOWNOACTIVATE, SetTimer, ShowWindow,
                TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_DESTROY,
                WM_GETMINMAXINFO, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_MAXIMIZEBOX,
                WS_SYSMENU, WS_THICKFRAME,
            },
        },
    },
    core::{Error, HSTRING, PCWSTR, PWSTR, Result, w},
};

use super::{Event, Show, TICK_MS, event, order};

const CLASS: PCWSTR = w!("CallYouTube");
/// O endereço da página, que só existe aqui dentro. O YouTube exige um `Referer` com o identificador do app
/// (o do instalador, `app.call.desktop`) e recusa o vídeo sem ele (erro 153).
const PAGE: &str = "https://app.call.desktop/";
const HTML: &str = include_str!("player.html");
/// O tamanho do vídeo ao abrir e o menor. O YouTube pede pelo menos 480 x 270 para 16:9.
const SIZE: (i32, i32) = (640, 360);
const MIN_SIZE: (i32, i32) = (480, 270);
/// Sem botão de minimizar: o YouTube não deixa tocar com o player escondido.
const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_THICKFRAME.0 | WS_MAXIMIZEBOX.0);

/// O que o [`window_proc`] alcança. Uma janela por thread.
struct View {
    controller: ICoreWebView2Controller,
    page: ICoreWebView2,
    tick: Box<dyn Fn(&ICoreWebView2) -> bool>,
    closed: Box<dyn Fn()>,
}

thread_local! {
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
}

/// O COM desta thread, fechado por último.
struct Com;

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

/// Mostra `show` até ele virar `None` ou a pessoa fechar a janela. Chame de uma thread só para isto.
pub fn run(
    show: &std::sync::Arc<Mutex<Option<Show>>>,
    events: &UnboundedSender<Event>,
) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let _com = Com;
    let window = window()?;
    let environment = environment()?;
    let controller = controller(&environment, window)?;
    let page = unsafe { controller.CoreWebView2()? };
    protect(&page)?;
    listen(&page, events)?;
    serve(&page, &environment)?;

    let show = show.clone();
    let tick = move |page: &ICoreWebView2| {
        let show = show.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let Some(show) = show else { return false };
        if let Some(order) = order(&show, Instant::now()) {
            let _ = unsafe { page.PostWebMessageAsString(&HSTRING::from(order)) };
        }
        true
    };
    let events = events.clone();
    let closed = move || {
        let _ = events.unbounded_send(Event::Closed);
    };
    VIEW.set(Some(View {
        controller: controller.clone(),
        page: page.clone(),
        tick: Box::new(tick),
        closed: Box::new(closed),
    }));
    fit(window);
    unsafe {
        controller.SetIsVisible(true)?;
        page.Navigate(&HSTRING::from(PAGE))?;
        // Sem tirar o foco de quem está num jogo.
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        SetTimer(Some(window), 1, TICK_MS, None);
    }

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
    }
    VIEW.set(None);
    unsafe { controller.Close() }
}

fn window() -> Result<HWND> {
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
    let (width, height) = outer(SIZE)?;
    let (x, y, title) = (CW_USEDEFAULT, CW_USEDEFAULT, w!("YouTube na sala"));
    let ex = WINDOW_EX_STYLE::default();
    unsafe {
        CreateWindowExW(
            ex,
            CLASS,
            title,
            STYLE,
            x,
            y,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

/// O tamanho da janela para o vídeo ter `size`.
fn outer((width, height): (i32, i32)) -> Result<(i32, i32)> {
    let mut rect = RECT { left: 0, top: 0, right: width, bottom: height };
    unsafe { AdjustWindowRect(&raw mut rect, STYLE, false) }?;
    Ok((rect.right - rect.left, rect.bottom - rect.top))
}

/// Estica o player até as bordas da janela.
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
        WM_TIMER => {
            let open = VIEW.with_borrow(|view| view.as_ref().is_none_or(|v| (v.tick)(&v.page)));
            if !open {
                let _ = unsafe { DestroyWindow(window) };
            }
        }
        WM_GETMINMAXINFO => {
            if let Ok((x, y)) = outer(MIN_SIZE) {
                // SAFETY: nesta mensagem, o Windows passa um `MINMAXINFO` válido e só nosso.
                unsafe { (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x, y } };
            }
        }
        // O padrão do Windows destrói a janela em seguida.
        WM_CLOSE => VIEW.with_borrow(|view| view.iter().for_each(|v| (v.closed)())),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => {}
    }
    unsafe { DefWindowProcW(window, msg, wp, lp) }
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
    use std::{sync::Arc, time::Duration};

    use iced::futures::channel::mpsc::unbounded;
    use proto::{MusicPlayer, QueueItem, TrackId, UserId, Video, music::VIDEO_MAX_MS};
    use uuid::Uuid;

    use super::*;
    use crate::music::Now;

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
        let show = Arc::new(Mutex::new(Some(Show { now, volume: 10 })));
        let (events, mut receiver) = unbounded();
        let shared = show.clone();
        let window = std::thread::spawn(move || run(&shared, &events));

        // Numa máquina de nuvem, o YouTube pede para provar que não é um robô, e o player conta o mesmo
        // erro 150 de um vídeo que não sai do site. Sem um `Referer` aceito, seria o 153.
        let robot = || LOG.0.lock().unwrap().iter().any(|line| line == "youtube: error 7 150");
        let end = Instant::now() + Duration::from_secs(60);
        let mut heard = None;
        while heard.is_none() && !robot() && Instant::now() < end && !window.is_finished() {
            std::thread::sleep(Duration::from_millis(200));
            heard = receiver.try_recv().ok();
        }
        *show.lock().unwrap() = None;
        window.join().unwrap().unwrap();
        let played = matches!(heard, Some(Event::Length { item: 7, duration_ms: 60_000.. }));
        assert!(played || robot(), "{heard:?}; {:#?}", LOG.0.lock().unwrap());
    }
}
