//! O lado do Windows: no host, o mouse e o teclado pelo `SendInput` ([`Pc`]), a faixa "está
//! controlando" com o corte ([`Strip`]) e o ajudante de administrador ([`admin`]); no convidado, o
//! gancho do teclado ([`Keyboard`]).
//!
//! A faixa é uma janela do Win32 com thread própria, e não do iced: ela continua respondendo com a
//! janela do Call travada ou minimizada. O atalho e o gancho que percebe o mouse do host são da
//! mesma thread, e existem só enquanto alguém controla.
#![allow(unsafe_code, reason = "o mouse, a faixa e o atalho só existem no Win32")]

#[path = "admin.rs"]
mod admin;

use std::{
    cell::OnceCell,
    sync::{Arc, Weak, mpsc},
    time::{Duration, Instant},
};

pub use admin::{elevate, help};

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
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::{GetCurrentProcessId, GetCurrentThreadId},
        },
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
                SetThreadDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
                KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX,
                MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOUSE_EVENT_FLAGS,
                MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
                MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
                MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
                MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, MapVirtualKeyW,
                RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_F11, VK_NUMLOCK,
                VK_PACKET, VK_PAUSE, VK_RSHIFT,
            },
            WindowsAndMessaging::{
                CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
                GetClassNameW, GetClientRect, GetForegroundWindow, GetMessageW, GetShellWindow,
                GetSystemMetrics, GetWindowThreadProcessId, HHOOK, HTBOTTOMRIGHT, HTCAPTION,
                HTCLIENT, HTLEFT, HTMAXBUTTON, HTMINBUTTON, HWND_TOPMOST, IDC_ARROW,
                KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_UP, LLMHF_INJECTED,
                LoadCursorW, MSG, MSLLHOOKSTRUCT, PostMessageW, PostQuitMessage,
                PostThreadMessageW, RegisterClassExW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
                SM_SWAPBUTTON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SMTO_ABORTIFHUNG,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SendMessageTimeoutW,
                SetForegroundWindow, SetTimer, SetWindowPos, SetWindowsHookExW,
                UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WINDOW_EX_STYLE, WM_APP,
                WM_CLOSE, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDOWN, WM_NCHITTEST, WM_PAINT, WM_QUIT,
                WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
                WindowFromPoint, XBUTTON1, XBUTTON2,
            },
        },
    },
    core::{PCWSTR, w},
};

use super::{CUT_KEYS, Guest, Input, Key, Pixels, Shared, Under, absolute, pixel};

/// Vai em tudo que o app injeta: o gancho do convidado não devolve o que veio do outro lado.
const OURS: usize = 0x4341_4C4C;
/// A classe da janela da faixa.
const STRIP_CLASS: PCWSTR = w!("CallControleRemoto");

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

/// O mouse e o teclado deste computador; o mouse, preso ao monitor compartilhado.
pub struct Pc {
    monitor: u64,
    /// O processo do Call. No ajudante de administrador, é outro processo.
    app: u32,
}

impl Pc {
    pub fn new(monitor: u64, app: u32) -> Self {
        Self { monitor, app }
    }

    /// A pessoa acabou de clicar em Permitir: o Call sai do primeiro plano, senão as teclas do
    /// convidado seriam para ele, e descartadas.
    pub fn leave_call(&self) {
        if self.call_focused() {
            let _ = unsafe { SetForegroundWindow(GetShellWindow()) };
        }
    }

    /// Se a janela é do Call ou do ajudante dele.
    fn is_call(&self, window: HWND) -> bool {
        let process = process_of(window);
        process == self.app || process == unsafe { GetCurrentProcessId() }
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

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    process
}

/// A parte da janela do Call em `p`. Sem resposta dela, vale como o conteúdo.
fn part_of_call(window: HWND, p: POINT) -> Under {
    let mut name = [0; 32];
    let len = unsafe { GetClassNameW(window, &mut name) };
    let len = usize::try_from(len).unwrap_or(0);
    if len == 0 || name[..len] == *unsafe { STRIP_CLASS.as_wide() } {
        return Under::Call;
    }
    let at = LPARAM(isize::try_from((p.y & 0xFFFF) << 16 | (p.x & 0xFFFF)).unwrap_or(0));
    let mut hit = 0;
    let sent = unsafe {
        SendMessageTimeoutW(
            window,
            WM_NCHITTEST,
            WPARAM(0),
            at,
            SMTO_ABORTIFHUNG,
            50,
            Some(&raw mut hit),
        )
    };
    let hit = u32::try_from(hit).unwrap_or(0);
    let border = (HTLEFT..=HTBOTTOMRIGHT).contains(&hit);
    match hit {
        _ if sent.0 == 0 => Under::Call,
        HTCAPTION | HTMINBUTTON | HTMAXBUTTON => Under::Frame,
        _ if border => Under::Frame,
        _ => Under::Call,
    }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    let mi = MOUSEINPUT {
        dx,
        dy,
        mouseData: data.cast_unsigned(),
        dwFlags: flags,
        time: 0,
        dwExtraInfo: OURS,
    };
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
}

/// Manda de uma vez, sem outro evento no meio.
fn send(inputs: &[INPUT]) {
    let size = i32::try_from(size_of::<INPUT>()).unwrap_or(0);
    let sent = unsafe { SendInput(inputs, size) };
    if sent as usize != inputs.len() {
        let err = windows::core::Error::from_thread();
        log::warn!("controle remoto: o Windows recusou o comando ({err})");
    }
}

impl Input for Pc {
    fn under(&self, at: Posicao) -> Under {
        // As coordenadas valem para a escala real de cada monitor. É por thread, e barato.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        // Sem o monitor, nada é aplicado.
        let Some((x, y)) = self.pixel(at) else { return Under::Call };
        let p = POINT { x, y };
        let window = unsafe { WindowFromPoint(p) };
        if self.is_call(window) { part_of_call(window, p) } else { Under::Other }
    }

    fn call_focused(&self) -> bool {
        self.is_call(unsafe { GetForegroundWindow() })
    }

    fn key(&mut self, key: Key, down: bool) {
        let mut flags: KEYBD_EVENT_FLAGS = KEYEVENTF_SCANCODE;
        if key.extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        let ki = KEYBDINPUT {
            wVk: VIRTUAL_KEY(0),
            wScan: key.code,
            dwFlags: flags,
            time: 0,
            dwExtraInfo: OURS,
        };
        send(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }]);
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
    let (window, hooks) = match open_window(monitor) {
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
    for hook in hooks {
        let _ = unsafe { UnhookWindowsHookEx(hook) };
    }
}

/// A janela, o atalho e os ganchos, nessa ordem; ela só aparece com todos prontos.
fn open_window(monitor: u64) -> Result<(HWND, [HHOOK; 2]), String> {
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
            lpszClassName: STRIP_CLASS,
            ..WNDCLASSEXW::default()
        };
        // Da segunda vez em diante a classe já existe: o `CreateWindowExW` diz se falta algo.
        RegisterClassExW(&raw const class);
        let style: WINDOW_EX_STYLE = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let window = CreateWindowExW(
            style,
            STRIP_CLASS,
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
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(host_mouse), Some(module), 0);
        let keys = SetWindowsHookExW(WH_KEYBOARD_LL, Some(host_keys), Some(module), 0);
        let hooks = match (mouse, keys) {
            (Ok(mouse), Ok(keys)) => [mouse, keys],
            (mouse, keys) => {
                for hook in [mouse, keys].into_iter().flatten() {
                    let _ = UnhookWindowsHookEx(hook);
                }
                let _ = DestroyWindow(window);
                return Err("não dá para perceber o seu mouse e o seu teclado".into());
            }
        };
        on_top(window);
        // Outra janela "sempre no topo" pode cobrir a faixa: ela volta a cada segundo.
        SetTimer(Some(window), 1, 1000, None);
        Ok((window, hooks))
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

/// O mesmo para o teclado do host.
unsafe extern "system" fn host_keys(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // Com `code` >= 0, o Windows garante um `KBDLLHOOKSTRUCT` aqui.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if !event.flags.contains(LLKHF_INJECTED) {
            STATE.with(|s| {
                if let Some(state) = s.get() {
                    state.shared.host_moved();
                }
            });
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

// --- O teclado do convidado ----------------------------------------------------------------------

/// O gancho do teclado de quem controla, na thread dele. Largar tira.
pub struct Keyboard {
    thread: u32,
}

thread_local! {
    static GUEST: OnceCell<Weak<Guest>> = const { OnceCell::new() };
}

impl Keyboard {
    pub fn open(guest: Weak<Guest>) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("teclado do controle".into())
            .spawn(move || keyboard_thread(guest, &tx))
            .map_err(|err| err.to_string())?;
        let thread = rx.recv_timeout(OPEN_IN).map_err(|_| "sem resposta".to_owned())??;
        Ok(Self { thread })
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

fn keyboard_thread(guest: Weak<Guest>, opened: &mpsc::Sender<Result<u32, String>>) {
    GUEST.with(|g| {
        let _ = g.set(guest);
    });
    let hook = unsafe {
        GetModuleHandleW(None)
            .and_then(|m| SetWindowsHookExW(WH_KEYBOARD_LL, Some(guest_keys), Some(m.into()), 0))
    };
    let hook = match hook {
        Ok(hook) => hook,
        Err(err) => {
            let _ = opened.send(Err(err.to_string()));
            return;
        }
    };
    unsafe { SetTimer(None, 0, 200, None) };
    let mut msg = MSG::default();
    // Cria a fila da thread antes de alguém mandar o WM_QUIT: o `SetTimer` já criou.
    if opened.send(Ok(unsafe { GetCurrentThreadId() })).is_ok() {
        while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
            let Some(guest) = GUEST.with(|g| g.get().and_then(Weak::upgrade)) else { break };
            // Trocou de janela, ou apareceu a tela do Ctrl+Alt+Del (que esconde as solturas).
            if msg.message == WM_TIMER && !call_in_front() {
                guest.release(Instant::now());
            }
        }
    }
    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

fn call_in_front() -> bool {
    unsafe { process_of(GetForegroundWindow()) == GetCurrentProcessId() }
}

unsafe extern "system" fn guest_keys(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // Com `code` >= 0, o Windows garante um `KBDLLHOOKSTRUCT` aqui.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let guest = GUEST.with(|g| g.get().and_then(Weak::upgrade));
        if event.dwExtraInfo != OURS
            && let Some(guest) = guest
            && catch_key(&guest, event)
        {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Manda a tecla ao outro computador. `true` se ela é de lá.
fn catch_key(guest: &Guest, event: &KBDLLHOOKSTRUCT) -> bool {
    let vk = VIRTUAL_KEY(u16::try_from(event.vkCode).unwrap_or(0));
    let focused = call_in_front();
    // Sem código físico que dê para imitar: não vai, mas também não age aqui.
    // O 0x21D é o Ctrl que o Windows inventa junto do AltGr; o outro lado inventa o dele.
    if vk == VK_PAUSE || event.scanCode == 0x21D {
        return focused && guest.typing();
    }
    if vk == VK_PACKET {
        return false;
    }
    let mut key = Key {
        code: u16::try_from(event.scanCode & 0xFF).unwrap_or(0),
        extended: event.flags.contains(LLKHF_EXTENDED),
    };
    // O gancho marca estas duas como estendidas, e o `SendInput` não as aceita assim.
    if vk == VK_RSHIFT || vk == VK_NUMLOCK {
        key.extended = false;
    }
    if key.code == 0 {
        let scan = unsafe { MapVirtualKeyW(event.vkCode, MAPVK_VK_TO_VSC_EX) };
        key.code = u16::try_from(scan & 0xFF).unwrap_or(0);
        key.extended = scan & 0xFF00 == 0xE000;
        if key.code == 0 {
            return false;
        }
    }
    guest.key(key, !event.flags.contains(LLKHF_UP), focused, Instant::now())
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
