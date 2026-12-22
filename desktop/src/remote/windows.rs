//! O lado do Windows do host: o mouse pelo `SendInput` ([`Pc`]) e a faixa "está controlando" com
//! o corte ([`Strip`]).
//!
//! A faixa é uma janela do Win32 com thread própria, e não do iced: ela continua respondendo com a
//! janela do Call travada ou minimizada. O atalho e o gancho que percebe o mouse do host são da
//! mesma thread, e existem só enquanto alguém controla.
#![allow(unsafe_code, reason = "o mouse, a faixa e o atalho só existem no Win32")]

use std::{
    cell::OnceCell,
    sync::{Arc, mpsc},
    time::Duration,
};

use nexus_cliente::{Botao, Posicao};
use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CLEARTYPE_QUALITY, CreateFontW, CreateSolidBrush, DT_CENTER,
            DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
            EndPaint, FW_SEMIBOLD, FillRect, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
            PAINTSTRUCT, ScreenToClient, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
        },
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentProcessId},
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
                SetThreadDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_MOUSE, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
                MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
                MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
                MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
                MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, RegisterHotKey,
                SendInput, UnregisterHotKey, VK_F11,
            },
            WindowsAndMessaging::{
                CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
                GetClientRect, GetMessageW, GetSystemMetrics, GetWindowThreadProcessId, HHOOK,
                HTCAPTION, HTCLIENT, HWND_TOPMOST, IDC_ARROW, LLMHF_INJECTED, LoadCursorW, MSG,
                MSLLHOOKSTRUCT, PostMessageW, PostQuitMessage, RegisterClassExW,
                SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN,
                SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
                SetTimer, SetWindowPos, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL,
                WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDOWN,
                WM_NCHITTEST, WM_PAINT, WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
                WS_EX_TOPMOST, WS_POPUP, WindowFromPoint, XBUTTON1, XBUTTON2,
            },
        },
    },
    core::w,
};

use super::{CUT_KEYS, Mouse, Pixels, Shared, absolute, pixel};

/// A largura e a altura da faixa, e a largura do botão, em 100% de escala.
const WIDTH: i32 = 620;
const HEIGHT: i32 = 40;
const BUTTON: i32 = 220;

/// O app fechou a faixa: o controle acabou por outro caminho, não é um corte.
const CLOSE: u32 = WM_APP;
const HOTKEY: i32 = 1;
/// Quanto esperar a faixa abrir.
const OPEN_IN: Duration = Duration::from_secs(5);

/// O monitor inteiro, em pixels. `None` se ele foi desligado.
fn monitor_info(monitor: u64) -> Option<MONITORINFO> {
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).ok()?,
        ..MONITORINFO::default()
    };
    unsafe { GetMonitorInfoW(HMONITOR(monitor as *mut _), &raw mut info) }.as_bool().then_some(info)
}

fn pixels(r: RECT) -> Pixels {
    Pixels { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top }
}

// --- O mouse -------------------------------------------------------------------------------------

/// O mouse deste computador, preso ao monitor compartilhado.
pub struct Pc {
    monitor: u64,
}

impl Pc {
    pub fn new(monitor: u64) -> Self {
        Self { monitor }
    }

    fn pixel(&self, at: Posicao) -> Option<(i32, i32)> {
        Some(pixel(at, pixels(monitor_info(self.monitor)?.rcMonitor)))
    }

    /// O movimento até `at`, para o `SendInput`.
    fn to(&self, at: Posicao) -> Option<INPUT> {
        let desk = unsafe {
            Pixels {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            }
        };
        let (x, y) = absolute(self.pixel(at)?, desk);
        let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        Some(mouse(x, y, 0, flags))
    }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    let mi = MOUSEINPUT {
        dx,
        dy,
        mouseData: data.cast_unsigned(),
        dwFlags: flags,
        time: 0,
        dwExtraInfo: 0,
    };
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
}

/// Manda de uma vez, sem outro evento no meio.
fn send(inputs: &[INPUT]) {
    let size = i32::try_from(size_of::<INPUT>()).unwrap_or(0);
    let sent = unsafe { SendInput(inputs, size) };
    if sent as usize != inputs.len() {
        let err = windows::core::Error::from_thread();
        log::warn!("controle remoto: o Windows recusou o mouse ({err})");
    }
}

impl Mouse for Pc {
    fn allowed(&self, at: Posicao) -> bool {
        // As coordenadas valem para a escala real de cada monitor. É por thread, e barato.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let Some((x, y)) = self.pixel(at) else { return false };
        let mut process = 0;
        unsafe {
            let window = WindowFromPoint(POINT { x, y });
            GetWindowThreadProcessId(window, Some(&raw mut process));
            process != GetCurrentProcessId()
        }
    }

    fn go(&mut self, at: Posicao) {
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if let Some(to) = self.to(at) {
            send(&[to]);
        }
    }

    fn button(&mut self, button: Botao, down: bool, at: Option<Posicao>) {
        // O `SendInput` aperta o botão físico: com os botões trocados (canhoto), o esquerdo do
        // convidado é o direito daqui.
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        let button = match button {
            Botao::Esquerdo if swapped => Botao::Direito,
            Botao::Direito if swapped => Botao::Esquerdo,
            other => other,
        };
        let (press, release, data) = match button {
            Botao::Esquerdo => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
            Botao::Direito => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
            Botao::Meio => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
            Botao::Voltar => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, i32::from(XBUTTON1)),
            Botao::Avancar => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, i32::from(XBUTTON2)),
        };
        let click = mouse(0, 0, data, if down { press } else { release });
        match at.and_then(|at| self.to(at)) {
            Some(to) => send(&[to, click]),
            None => send(&[click]),
        }
    }

    fn scroll(&mut self, horizontal: i16, vertical: i16, at: Posicao) {
        let mut inputs: Vec<INPUT> = self.to(at).into_iter().collect();
        if vertical != 0 {
            inputs.push(mouse(0, 0, i32::from(vertical), MOUSEEVENTF_WHEEL));
        }
        if horizontal != 0 {
            inputs.push(mouse(0, 0, i32::from(horizontal), MOUSEEVENTF_HWHEEL));
        }
        send(&inputs);
    }
}

// --- A faixa -------------------------------------------------------------------------------------

/// A faixa aberta. Largar fecha.
pub struct Strip {
    /// O `HWND`, que não é `Send`; só recebe mensagens daqui.
    window: isize,
}

impl Strip {
    /// Abre a faixa no alto do `monitor`, com o botão e o atalho que chamam `cut`. Só devolve
    /// `Ok` com o corte funcionando.
    pub fn open(
        label: String,
        monitor: u64,
        shared: Arc<Shared>,
        cut: Box<dyn Fn() + Send>,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("faixa do controle".into())
            .spawn(move || strip_thread(State { label, shared, cut }, monitor, &tx))
            .map_err(|err| err.to_string())?;
        // Se demorar, o `tx` da thread falha e ela fecha a faixa sozinha.
        let window = rx
            .recv_timeout(OPEN_IN)
            .map_err(|_| "a faixa com o botão de parar não abriu".to_owned())??;
        Ok(Self { window })
    }
}

impl Drop for Strip {
    fn drop(&mut self) {
        let window = HWND(self.window as *mut _);
        // Falha se a pessoa já cortou: a janela se fechou sozinha.
        let _ = unsafe { PostMessageW(Some(window), CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

struct State {
    label: String,
    shared: Arc<Shared>,
    cut: Box<dyn Fn() + Send>,
}

thread_local! {
    /// O estado da faixa desta thread, para a função da janela e o gancho.
    static STATE: OnceCell<State> = const { OnceCell::new() };
}

fn strip_thread(state: State, monitor: u64, opened: &mpsc::Sender<Result<isize, String>>) {
    STATE.with(|s| {
        let _ = s.set(state);
    });
    let (window, hook) = match open_window(monitor) {
        Ok(open) => open,
        Err(err) => {
            let _ = opened.send(Err(err));
            return;
        }
    };
    if opened.send(Ok(window.0 as isize)).is_err() {
        let _ = unsafe { DestroyWindow(window) };
    }
    let mut msg = MSG::default();
    // O 0 é o `PostQuitMessage` do `WM_DESTROY`; o -1, um erro que não se repete com `None`.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
        unsafe { DispatchMessageW(&raw const msg) };
    }
    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

/// A janela, o atalho e o gancho, nessa ordem; ela só aparece com os três prontos.
fn open_window(monitor: u64) -> Result<(HWND, HHOOK), String> {
    let failed = |what: &str| {
        let what = what.to_owned();
        move |err: windows::core::Error| format!("{what} ({err})")
    };
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let info = monitor_info(monitor).ok_or("o monitor compartilhado não está mais ligado")?;
        let (mut dpi, mut dpi_y) = (96, 96);
        let _ = GetDpiForMonitor(
            HMONITOR(monitor as *mut _),
            MDT_EFFECTIVE_DPI,
            &raw mut dpi,
            &raw mut dpi_y,
        );
        let area = pixels(info.rcWork);
        let width = scaled(WIDTH, dpi).min(area.width);

        let module: HINSTANCE = GetModuleHandleW(None).map_err(failed("a faixa não abriu"))?.into();
        let class = WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(0),
            lpfnWndProc: Some(strip_proc),
            hInstance: module,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("CallControleRemoto"),
            ..WNDCLASSEXW::default()
        };
        // Da segunda vez em diante a classe já existe: o `CreateWindowExW` diz se falta algo.
        RegisterClassExW(&raw const class);
        let style: WINDOW_EX_STYLE = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let window = CreateWindowExW(
            style,
            w!("CallControleRemoto"),
            w!("Controle remoto do Call"),
            WS_POPUP,
            area.x + (area.width - width) / 2,
            area.y,
            width,
            scaled(HEIGHT, dpi),
            None,
            None,
            Some(module),
            None,
        )
        .map_err(failed("a faixa com o botão de parar não abriu"))?;
        // Da janela, e não da thread: arrastando a faixa, quem lê a fila é o Windows, e um atalho
        // da thread se perderia.
        let keys = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        if RegisterHotKey(Some(window), HOTKEY, keys, u32::from(VK_F11.0)).is_err() {
            let _ = DestroyWindow(window);
            return Err(format!("outro programa já usa o atalho {CUT_KEYS}, que corta o controle"));
        }
        let hook = match SetWindowsHookExW(WH_MOUSE_LL, Some(host_mouse), Some(module), 0) {
            Ok(hook) => hook,
            Err(err) => {
                let _ = DestroyWindow(window);
                return Err(format!("não dá para perceber o seu mouse ({err})"));
            }
        };
        on_top(window);
        // Outra janela "sempre no topo" pode cobrir a faixa: ela volta a cada segundo.
        SetTimer(Some(window), 1, 1000, None);
        Ok((window, hook))
    }
}

fn scaled(size: i32, dpi: u32) -> i32 {
    size * i32::try_from(dpi).unwrap_or(96) / 96
}

fn on_top(window: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
    let _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
}

/// A pessoa cortou: para de aplicar na hora, avisa o app e some.
fn cut(window: HWND) {
    log::info!("controle remoto: cortado por quem está no computador");
    STATE.with(|s| {
        if let Some(state) = s.get() {
            (state.cut)();
        }
    });
    let _ = unsafe { DestroyWindow(window) };
}

/// O gancho do mouse: anota quando o movimento é do host. O que o app injeta vem marcado.
unsafe extern "system" fn host_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // Com `code` >= 0, o Windows garante um `MSLLHOOKSTRUCT` aqui.
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        if event.flags & LLMHF_INJECTED == 0 {
            STATE.with(|s| {
                if let Some(state) = s.get() {
                    state.shared.host_moved();
                }
            });
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// O botão "Parar", à direita da faixa.
fn button_area(window: HWND) -> RECT {
    let mut area = RECT::default();
    let _ = unsafe { GetClientRect(window, &raw mut area) };
    let height = area.bottom - area.top;
    let gap = height / 8;
    RECT {
        left: (area.right - height * BUTTON / HEIGHT).max(0),
        top: gap,
        right: area.right - gap,
        bottom: area.bottom - gap,
    }
}

/// O ponto que vem no `lparam` das mensagens de mouse (pode ser negativo).
fn point(lparam: LPARAM) -> POINT {
    #[allow(clippy::cast_possible_truncation)] // são duas metades de 16 bits com sinal
    let (x, y) = (lparam.0 as i16, (lparam.0 >> 16) as i16);
    POINT { x: i32::from(x), y: i32::from(y) }
}

fn inside(area: RECT, p: POINT) -> bool {
    (area.left..area.right).contains(&p.x) && (area.top..area.bottom).contains(&p.y)
}

unsafe extern "system" fn strip_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_HOTKEY => cut(window),
        // Alt+F4 ou outro programa fechando: sem a faixa, não há controle.
        WM_CLOSE => cut(window),
        WM_LBUTTONDOWN if inside(button_area(window), point(lparam)) => cut(window),
        CLOSE => {
            let _ = unsafe { DestroyWindow(window) };
        }
        WM_TIMER => on_top(window),
        // Fora do botão, arrastar move a faixa.
        WM_NCHITTEST => {
            let mut at = point(lparam);
            let _ = unsafe { ScreenToClient(window, &raw mut at) };
            let hit = if inside(button_area(window), at) { HTCLIENT } else { HTCAPTION };
            return LRESULT(isize::try_from(hit).unwrap_or(0));
        }
        WM_PAINT => paint(window),
        WM_DESTROY => unsafe {
            let _ = UnregisterHotKey(Some(window), HOTKEY);
            PostQuitMessage(0);
        },
        _ => return unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
    LRESULT(0)
}

/// Uma cor 0xRRGGBB no formato do GDI (0xBBGGRR).
fn color(rgb: u32) -> COLORREF {
    COLORREF((rgb & 0xFF) << 16 | (rgb & 0xFF00) | rgb >> 16)
}

fn paint(window: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(window, &raw mut ps);
        let mut area = RECT::default();
        let _ = GetClientRect(window, &raw mut area);
        let height = area.bottom - area.top;
        let button = button_area(window);
        // As cores do tema: o fundo escuro e o vermelho dos botões.
        fill(dc, area, 0x1e_1f22);
        fill(dc, button, 0xd2_2d39);
        let font = CreateFontW(
            -height * 15 / HEIGHT,
            0,
            0,
            0,
            i32::try_from(FW_SEMIBOLD.0).unwrap_or(600),
            0,
            0,
            0,
            windows::Win32::Graphics::Gdi::DEFAULT_CHARSET,
            windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS,
            windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color(0xff_ffff));
        let flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
        let label = STATE.with(|s| s.get().map(|s| s.label.clone()).unwrap_or_default());
        let mut text: Vec<u16> = label.encode_utf16().collect();
        let mut left = RECT { left: height / 3, right: button.left - height / 4, ..area };
        DrawTextW(dc, &mut text, &raw mut left, flags);
        let mut text: Vec<u16> = format!("Parar ({CUT_KEYS})").encode_utf16().collect();
        let mut right = button;
        DrawTextW(dc, &mut text, &raw mut right, flags | DT_CENTER);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = EndPaint(window, &raw const ps);
    }
}

unsafe fn fill(dc: HDC, area: RECT, rgb: u32) {
    unsafe {
        let brush = CreateSolidBrush(color(rgb));
        FillRect(dc, &raw const area, brush);
        let _ = DeleteObject(brush.into());
    }
}
