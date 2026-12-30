//! O lado do Windows: no host, o mouse e o teclado pelo `SendInput` ([`Pc`]), a faixa "está
//! controlando" com o corte ([`Strip`]) e o ajudante de administrador ([`admin`]); no convidado, o
//! gancho do teclado ([`Keyboard`]).
//!
//! A faixa é uma janela do Win32 com thread própria, e não do iced: ela continua respondendo com a
//! janela do Call travada ou minimizada. O atalho e o gancho que percebe o mouse do host são da
//! mesma thread, e existem só enquanto alguém controla. Ela se esconde sozinha e volta com o mouse do
//! host na beirada de cima ([`Reveal`]); escondida, o atalho segue valendo.
#![allow(unsafe_code, reason = "o mouse, a faixa e o atalho só existem no Win32")]

#[path = "admin.rs"]
mod admin;

use std::{
    cell::{Cell, OnceCell, RefCell},
    sync::{Arc, Weak, mpsc},
    time::{Duration, Instant},
};

pub use admin::{elevate, help};

use nexus_cliente::{Botao, Posicao};
use windows::{
    Win32::{
        Foundation::{
            COLORREF, CloseHandle, ERROR_ACCESS_DENIED, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
            POINT, RECT, WPARAM,
        },
        Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Graphics::Gdi::{
            BeginPaint, CLEARTYPE_QUALITY, CreateFontW, CreateSolidBrush, DT_CENTER,
            DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
            EndPaint, FW_SEMIBOLD, FillRect, GetMonitorInfoW, HDC, HMONITOR, InvalidateRect,
            MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, PAINTSTRUCT, ScreenToClient,
            SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
        },
        Security::{
            GetSidSubAuthority, GetTokenInformation, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
            TokenIntegrityLevel,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::{
                GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenProcess,
                OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
                SetThreadDpiAwarenessContext,
            },
            Input::{
                KeyboardAndMouse::{
                    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
                    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX,
                    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOUSE_EVENT_FLAGS,
                    MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
                    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
                    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
                    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP,
                    MOUSEINPUT, MapVirtualKeyW, RegisterHotKey, SendInput, UnregisterHotKey,
                    VIRTUAL_KEY, VK_F11, VK_NUMLOCK, VK_PACKET, VK_PAUSE, VK_RSHIFT,
                },
                RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices,
            },
            WindowsAndMessaging::{
                CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
                GA_ROOT, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW,
                GetClientRect, GetCursorPos, GetForegroundWindow, GetMessageW, GetShellWindow,
                GetSystemMetrics, GetWindow, GetWindowLongW, GetWindowRect,
                GetWindowThreadProcessId, HHOOK, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT,
                HTMAXBUTTON, HTMINBUTTON, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IsHungAppWindow,
                IsIconic, IsWindowVisible, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED,
                LLKHF_UP, LLMHF_INJECTED, LoadCursorW, MSG, MSLLHOOKSTRUCT, PostMessageW,
                PostQuitMessage, PostThreadMessageW, RegisterClassExW, SM_CXVIRTUALSCREEN,
                SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
                SMTO_ABORTIFHUNG, SW_HIDE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SWP_SHOWWINDOW, SendMessageTimeoutW, SetForegroundWindow, SetTimer, SetWindowPos,
                SetWindowsHookExW, ShowWindow, ShowWindowAsync, UnhookWindowsHookEx,
                WH_KEYBOARD_LL, WH_MOUSE_LL, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY,
                WM_HOTKEY, WM_LBUTTONDOWN, WM_NCHITTEST, WM_PAINT, WM_QUIT, WM_TIMER, WNDCLASSEXW,
                WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
                WindowFromPoint, XBUTTON1, XBUTTON2,
            },
        },
    },
    core::{PCWSTR, w},
};

use crate::ptt;

use super::{
    Admin, CUT_KEYS, Focus, Guest, HOST_FIRST, Input, Key, Pixels, Reveal, Shared, Target, Under,
    absolute, pixel,
};

/// Vai em tudo que o app injeta: o gancho do convidado não devolve o que veio do outro lado.
const OURS: usize = 0x4341_4C4C;
/// A classe da janela da faixa.
const STRIP_CLASS: PCWSTR = w!("CallControleRemoto");

/// A largura e a altura da faixa, e a largura dos botões, em 100% de escala.
const WIDTH: i32 = 660;
const HEIGHT: i32 = 40;
const BUTTON: i32 = 220;
const RELEASE_BUTTON: i32 = 100;
/// Os pixels da beirada de cima do monitor que trazem a faixa de volta.
const EDGE: i32 = 4;

/// Até quantos donos subir, de uma janela à compartilhada.
const OWNERS: usize = 16;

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

/// O monitor onde a faixa abre: o compartilhado, ou o que tem a maior parte da janela.
fn monitor_of(target: Target) -> u64 {
    match target {
        Target::Monitor(monitor) => monitor,
        Target::Window(window) => {
            let window = HWND(window as *mut _);
            unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) }.0 as u64
        }
    }
}

/// O mouse e o teclado crus, na numeração do USB.
const RAW_INPUT: [u16; 2] = [2, 6];

/// Faz os ganchos deste processo valerem também com a janela dele em foco. Um processo que
/// registra o teclado cru (raw input) deixa de receber o próprio `WH_KEYBOARD_LL` enquanto está em
/// primeiro plano, e o winit registra o mouse e o teclado ao abrir. O iced não usa nada disso: as
/// teclas e os cliques do app chegam pelas mensagens comuns da janela.
fn drop_raw_input() {
    let devices = RAW_INPUT.map(|usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: RIDEV_REMOVE,
        ..RAWINPUTDEVICE::default()
    });
    let size = u32::try_from(size_of::<RAWINPUTDEVICE>()).unwrap_or(0);
    if let Err(err) = unsafe { RegisterRawInputDevices(&devices, size) } {
        log::warn!("controle remoto: o teclado cru segue registrado ({err})");
    }
}

// --- O mouse -------------------------------------------------------------------------------------

/// O mouse e o teclado deste computador, presos ao que está no ar.
pub struct Pc {
    target: Target,
    /// A thread da janela compartilhada. O Windows reaproveita o número de uma janela que fechou:
    /// com outra thread, não é mais ela.
    thread: u32,
    /// Quantos botões o convidado segura e, enquanto isso, onde a janela compartilhada estava:
    /// arrastada pelo título, ela anda junto do ponteiro, e a posição na imagem não muda com ela.
    held: u32,
    grabbed: Option<Pixels>,
    /// O processo do Call. No ajudante de administrador, é outro processo.
    app: u32,
    /// O nível de permissão deste processo.
    level: Option<u32>,
}

impl Pc {
    pub fn new(target: Target, app: u32) -> Self {
        let thread = match target {
            Target::Monitor(_) => 0,
            Target::Window(window) => thread_of(HWND(window as *mut _)),
        };
        let level = level_of(unsafe { GetCurrentProcess() }).ok();
        Self { target, thread, held: 0, grabbed: None, app, level }
    }

    /// A pessoa acabou de clicar em Permitir: o Call dá o primeiro plano ao que está no ar, senão
    /// as teclas do convidado seriam para ele, e descartadas.
    pub fn leave_call(&self) {
        unsafe {
            if self.is_call(GetForegroundWindow()) {
                let next = self.shared().unwrap_or_else(|| GetShellWindow());
                let _ = SetForegroundWindow(next);
            }
        }
    }

    /// A janela no ar, se é só uma.
    fn shared(&self) -> Option<HWND> {
        match self.target {
            Target::Monitor(_) => None,
            Target::Window(window) => Some(HWND(window as *mut _)),
        }
    }

    /// Se `window` é a compartilhada (`shared`), uma que ela abriu (os diálogos têm dono) ou um
    /// menu dela. O menu e a lista de um campo nem sempre têm dono: são da mesma thread e, ao
    /// contrário das outras janelas do programa, sem barra de título.
    fn is_shared(&self, shared: HWND, window: HWND) -> bool {
        unsafe {
            let root = GetAncestor(window, GA_ROOT);
            let mut next = root;
            for _ in 0..OWNERS {
                if next.is_invalid() {
                    break;
                }
                if next == shared {
                    return thread_of(shared) == self.thread;
                }
                next = GetWindow(next, GW_OWNER).unwrap_or_default();
            }
            let has = |index, bits: u32| GetWindowLongW(root, index).cast_unsigned() & bits == bits;
            thread_of(root) == self.thread
                && has(GWL_STYLE, WS_POPUP.0)
                && !has(GWL_STYLE, WS_CAPTION.0)
                && has(GWL_EXSTYLE, WS_EX_TOOLWINDOW.0)
        }
    }

    /// O que está no ar, em pixels. `None` se o monitor foi desligado, ou se a janela fechou ou
    /// está minimizada.
    fn area(&self) -> Option<Pixels> {
        if let Some(area) = self.grabbed {
            return Some(area);
        }
        match self.target {
            Target::Monitor(monitor) => Some(pixels(monitor_info(monitor)?.rcMonitor)),
            Target::Window(window) => {
                let window = HWND(window as *mut _);
                let gone = self.thread == 0 || thread_of(window) != self.thread;
                if gone || unsafe { IsIconic(window) }.as_bool() {
                    return None;
                }
                window_area(window)
            }
        }
    }

    /// Se a janela é do Call ou do ajudante dele.
    fn is_call(&self, window: HWND) -> bool {
        let process = process_of(window);
        process == self.app || process == unsafe { GetCurrentProcessId() }
    }

    fn pixel(&self, at: Posicao) -> Option<(i32, i32)> {
        // As coordenadas valem para a escala real de cada monitor. É por thread, e barato.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        Some(pixel(at, self.area()?))
    }

    /// O ponto e a janela que está nele.
    fn window_at(&self, at: Posicao) -> Option<(POINT, HWND)> {
        let (x, y) = self.pixel(at)?;
        let p = POINT { x, y };
        Some((p, unsafe { WindowFromPoint(p) }))
    }

    /// O movimento até `at`, para o `SendInput`.
    fn to(&self, at: Posicao) -> Option<INPUT> {
        let to = self.pixel(at)?;
        let desk = unsafe {
            Pixels {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            }
        };
        let (x, y) = absolute(to, desk);
        let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        Some(mouse(x, y, 0, flags))
    }
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    process
}

/// A thread da janela, ou 0 se ela não existe mais.
fn thread_of(window: HWND) -> u32 {
    unsafe { GetWindowThreadProcessId(window, None) }
}

/// Onde a janela aparece, sem a sombra nem as bordas invisíveis: é o que a captura manda. O OBS e o
/// FFmpeg fazem a mesma conta.
fn window_area(window: HWND) -> Option<Pixels> {
    let mut area = RECT::default();
    let size = u32::try_from(size_of::<RECT>()).ok()?;
    let bounds = DWMWA_EXTENDED_FRAME_BOUNDS;
    unsafe { DwmGetWindowAttribute(window, bounds, (&raw mut area).cast(), size) }.ok()?;
    let area = pixels(area);
    (area.width > 0 && area.height > 0).then_some(area)
}

/// O nível de permissão do processo (o "integrity level", que o Windows compara para deixar um
/// programa mexer na janela de outro). O erro é o do [`OpenProcessToken`].
fn level_of(process: HANDLE) -> windows::core::Result<u32> {
    // O rótulo e, logo depois, o SID de uma parte só para onde ele aponta.
    let mut label = [0_u64; 8];
    let mut size = 0;
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &raw mut token)?;
        let read = GetTokenInformation(
            token,
            TokenIntegrityLevel,
            Some(label.as_mut_ptr().cast()),
            u32::try_from(size_of_val(&label)).unwrap_or(0),
            &raw mut size,
        );
        let _ = CloseHandle(token);
        read?;
        let sid = (*label.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        Ok(*GetSidSubAuthority(sid, 0))
    }
}

/// Se o processo tem mais permissão que `mine`. Um programa comum nem consegue ler o nível de um
/// de administrador: acesso negado ali quer dizer que sim. Sem conseguir abrir o processo (um jogo
/// com antitrapaça, por exemplo), não dá para saber, e nada é dito.
fn above(process: u32, mine: u32) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) else {
            return false;
        };
        let level = level_of(handle);
        let _ = CloseHandle(handle);
        level.map_or_else(|err| err.code() == ERROR_ACCESS_DENIED.to_hresult(), |its| its > mine)
    }
}

/// A parte da janela do Call em `p`. Sem resposta dela, vale como o conteúdo.
fn part_of_call(window: HWND, p: POINT) -> Under {
    let mut name = [0; 32];
    let len = unsafe { GetClassNameW(window, &mut name) };
    let len = usize::try_from(len).unwrap_or(0);
    if len == 0 || name[..len] == *unsafe { STRIP_CLASS.as_wide() } {
        return Under::Blocked;
    }
    match hit_test(window, p) {
        Some(HTCAPTION | HTMINBUTTON | HTMAXBUTTON) => Under::Frame,
        Some(hit) if is_border(hit) => Under::Frame,
        _ => Under::Blocked,
    }
}

fn is_border(hit: u32) -> bool {
    (HTLEFT..=HTBOTTOMRIGHT).contains(&hit)
}

/// O que a janela diz que há em `p`. `None` se ela não responde.
fn hit_test(window: HWND, p: POINT) -> Option<u32> {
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
    (sent.0 != 0).then(|| u32::try_from(hit).unwrap_or(0))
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
    fn uncover(&mut self, at: Posicao) {
        let Some(shared) = self.shared() else { return };
        // Uma janela travada prenderia esta thread junto.
        if thread_of(shared) != self.thread || unsafe { IsHungAppWindow(shared) }.as_bool() {
            return;
        }
        unsafe {
            if IsIconic(shared).as_bool() {
                // O clique se perde, mas a imagem volta para o próximo.
                let _ = ShowWindowAsync(shared, SW_RESTORE);
                return;
            }
            let there = self.window_at(at);
            if there.is_none_or(|(_, window)| self.is_shared(shared, window)) {
                return;
            }
            // Só quem está em primeiro plano pode pôr outra janela nele. Passar por "sempre no
            // topo" a deixa acima das outras, e o clique a ativa.
            let topmost = WS_EX_TOPMOST.0;
            let always = GetWindowLongW(shared, GWL_EXSTYLE).cast_unsigned() & topmost == topmost;
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = SetWindowPos(shared, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            if !always {
                let _ = SetWindowPos(shared, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
            }
        }
    }

    fn under(&self, at: Posicao) -> Under {
        // Sem o monitor ou a janela, nada é aplicado.
        let Some((p, window)) = self.window_at(at) else { return Under::Blocked };
        match self.shared() {
            Some(shared) if self.is_shared(shared, window) => Under::Other,
            Some(_) => Under::Blocked,
            None if self.is_call(window) => part_of_call(window, p),
            None => Under::Other,
        }
    }

    fn moves_shared(&self, at: Posicao) -> bool {
        self.shared().is_some()
            && self.window_at(at).is_some_and(|(p, window)| {
                hit_test(window, p).is_some_and(|hit| hit == HTCAPTION || is_border(hit))
            })
    }

    fn focus(&self) -> Focus {
        let window = unsafe { GetForegroundWindow() };
        match self.shared() {
            Some(shared) if self.is_shared(shared, window) => Focus::Shared,
            Some(_) => Focus::Blocked,
            None if self.is_call(window) => Focus::Call,
            None => Focus::Other,
        }
    }

    fn out_of_reach(&self, at: Option<Posicao>) -> bool {
        let window = match at {
            Some(at) => {
                let Some((_, window)) = self.window_at(at) else { return false };
                window
            }
            None => unsafe { GetForegroundWindow() },
        };
        self.level.is_some_and(|mine| above(process_of(window), mine))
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
        if down {
            self.grabbed = self.shared().and_then(|_| self.area());
            self.held += 1;
        }
        match at.and_then(|at| self.to(at)) {
            Some(to) => send(&[to, click]),
            None => send(&[click]),
        }
        if !down {
            self.held = self.held.saturating_sub(1);
            if self.held == 0 {
                self.grabbed = None;
            }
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
    /// Abre a faixa no alto do monitor do `target`, com o botão e o atalho que chamam `cut`.
    /// Quando o convidado esbarra numa janela de administrador, ela oferece `release`, se houver.
    /// Só devolve `Ok` com o corte funcionando.
    pub fn open(
        label: String,
        target: Target,
        shared: Arc<Shared>,
        cut: Box<dyn Fn() + Send>,
        release: Option<Box<dyn Fn() + Send>>,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("faixa do controle".into())
            .spawn(move || {
                let state = State {
                    label,
                    monitor: monitor_of(target),
                    shared,
                    cut,
                    release,
                    shown: Cell::new(Admin::Quiet),
                    reveal: RefCell::new(Reveal::new(Instant::now())),
                };
                strip_thread(state, &tx);
            })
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
    monitor: u64,
    shared: Arc<Shared>,
    cut: Box<dyn Fn() + Send>,
    release: Option<Box<dyn Fn() + Send>>,
    /// O que a faixa mostra agora.
    shown: Cell<Admin>,
    reveal: RefCell<Reveal>,
}

thread_local! {
    /// O estado da faixa desta thread, para a função da janela e o gancho.
    static STATE: OnceCell<State> = const { OnceCell::new() };
}

fn strip_thread(state: State, opened: &mpsc::Sender<Result<isize, String>>) {
    let monitor = state.monitor;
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
        // A faixa que esta substitui (Liberar) pode ainda estar largando o atalho.
        let free = (0..20).any(|attempt| {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(50));
            }
            RegisterHotKey(Some(window), HOTKEY, keys, u32::from(VK_F11.0)).is_ok()
        });
        if !free {
            let _ = DestroyWindow(window);
            return Err(format!("outro programa já usa o atalho {CUT_KEYS}, que corta o controle"));
        }
        drop_raw_input();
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
        // Outra janela "sempre no topo" pode cobrir a faixa: ela volta. É também quando ela olha
        // se o convidado esbarrou numa janela de administrador, e se deve aparecer ou sumir.
        SetTimer(Some(window), 1, 250, None);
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

/// Mostra ou esconde a faixa, conforme o mouse e o que ela tem a dizer ([`Reveal`]).
fn show_or_hide(window: HWND) {
    let show = STATE.with(|s| {
        s.get().is_none_or(|state| {
            let by_host = state.shared.since_host_moved().is_some_and(|ago| ago < HOST_FIRST);
            let asking = state.shown.get() != Admin::Quiet;
            let near = pointer_near(window, state.monitor);
            state.reveal.borrow_mut().shown(near, by_host, asking, Instant::now())
        })
    });
    if show {
        on_top(window);
    } else {
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
    }
}

/// Se o ponteiro está na beirada de cima do monitor ou, com a faixa à vista, em cima dela.
fn pointer_near(window: HWND, monitor: u64) -> bool {
    let (mut at, mut strip) = (POINT::default(), RECT::default());
    unsafe {
        // Falha na tela de bloqueio e na do UAC, que ficam noutra área do Windows.
        if GetCursorPos(&raw mut at).is_err() {
            return false;
        }
        let on_edge = monitor_info(monitor).is_some_and(|info| {
            let screen = info.rcMonitor;
            inside(RECT { bottom: screen.top + EDGE, ..screen }, at)
        });
        on_edge
            || IsWindowVisible(window).as_bool()
                && GetWindowRect(window, &raw mut strip).is_ok()
                && inside(strip, at)
    }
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

/// Troca o que a faixa diz das janelas de administrador, se mudou.
fn refresh(window: HWND) {
    let changed = STATE.with(|s| {
        s.get().is_some_and(|state| {
            let now = if state.release.is_some() { state.shared.admin() } else { Admin::Quiet };
            state.shown.replace(now) != now
        })
    });
    if changed {
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
    }
}

fn shown() -> Admin {
    STATE.with(|s| s.get().map_or(Admin::Quiet, |state| state.shown.get()))
}

/// A pessoa clicou em Liberar: o app chama a confirmação do Windows.
fn release(window: HWND) {
    // A pergunta do Windows só aparece na frente se quem pede está em primeiro plano, e a faixa
    // não fica assim com o clique.
    let _ = unsafe { SetForegroundWindow(window) };
    STATE.with(|s| {
        if let Some(state) = s.get()
            && let Some(release) = &state.release
            && state.shared.release()
        {
            log::info!("controle remoto: liberando as janelas de administrador");
            release();
        }
    });
    refresh(window);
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
    drop_raw_input();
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
    let down = !event.flags.contains(LLKHF_UP);
    // O Push-to-Talk segue abrindo o microfone daqui.
    if down && ptt::is_hotkey(event.vkCode) {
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
    guest.key(key, down, focused, Instant::now())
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

/// O botão "Liberar", à esquerda do "Parar".
fn release_area(window: HWND) -> RECT {
    let stop = button_area(window);
    let gap = stop.top;
    let height = stop.bottom + gap;
    let right = stop.left - gap;
    RECT { left: (right - height * RELEASE_BUTTON / HEIGHT).max(0), right, ..stop }
}

/// Se `p` está no "Liberar", quando ele aparece.
fn on_release(window: HWND, p: POINT) -> bool {
    shown() == Admin::OutOfReach && inside(release_area(window), p)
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
        WM_LBUTTONDOWN if on_release(window, point(lparam)) => release(window),
        CLOSE => {
            let _ = unsafe { DestroyWindow(window) };
        }
        WM_TIMER => {
            refresh(window);
            show_or_hide(window);
        }
        // Fora dos botões, arrastar move a faixa.
        WM_NCHITTEST => {
            let mut at = point(lparam);
            let _ = unsafe { ScreenToClient(window, &raw mut at) };
            let button = inside(button_area(window), at) || on_release(window, at);
            let hit = if button { HTCLIENT } else { HTCAPTION };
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
        let admin = shown();
        let label = match admin {
            Admin::Quiet => STATE.with(|s| s.get().map(|s| s.label.clone()).unwrap_or_default()),
            Admin::OutOfReach => "Janela de administrador. Liberar?".to_owned(),
            Admin::Releasing => "Confirme no aviso do Windows".to_owned(),
        };
        let mut end = button.left;
        if admin == Admin::OutOfReach {
            let mut release = release_area(window);
            end = release.left;
            fill(dc, release, 0x1f_7a45);
            let mut text: Vec<u16> = "Liberar".encode_utf16().collect();
            DrawTextW(dc, &mut text, &raw mut release, flags | DT_CENTER);
        }
        let mut text: Vec<u16> = label.encode_utf16().collect();
        let mut left = RECT { left: height / 3, right: end - height / 4, ..area };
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

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint,
    };
    use windows::Win32::Security::{
        CreateRestrictedToken, CreateWellKnownSid, DuplicateToken, ImpersonateLoggedOnUser,
        LUA_TOKEN, PSID, RevertToSelf, SID_AND_ATTRIBUTES, SecurityImpersonation,
        SetTokenInformation, TOKEN_ALL_ACCESS, WinMediumLabelSid,
    };
    use windows::Win32::UI::Input::RIDEV_DEVNOTIFY;
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, HWND_MESSAGE, MF_STRING, PM_REMOVE,
        PeekMessageW, SW_MINIMIZE, SetCursorPos, TPM_LEFTALIGN, TrackPopupMenu, WINDOW_STYLE,
        WM_KEYDOWN, WM_RBUTTONUP, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    use super::*;

    /// O atalho do corte é um só no Windows: os testes que abrem a faixa vão um por vez.
    pub static ONE_STRIP: Mutex<()> = Mutex::new(());

    /// O convidado esbarrou, a faixa oferece, e a que a substitui abre logo depois dela.
    #[test]
    fn the_strip_offers_to_release_and_gives_way_to_the_next() {
        let _one = ONE_STRIP.lock();
        let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let monitor = Target::Monitor(monitor.0 as u64);
        let (released, was_released) = mpsc::channel();
        let shared = Shared::new();
        let release = Box::new(move || {
            let _ = released.send(());
        });
        let strip =
            Strip::open("a".into(), monitor, shared.clone(), Box::new(|| {}), Some(release))
                .expect("a faixa");
        let click = || {
            let window = HWND(strip.window as *mut _);
            let area = release_area(window);
            let at = LPARAM(((area.top + 1) << 16 | (area.left + 1)) as isize);
            unsafe { PostMessageW(Some(window), WM_LBUTTONDOWN, WPARAM(0), at) }.expect("o clique");
        };
        click();
        let wait = Duration::from_millis(600);
        assert!(was_released.recv_timeout(wait).is_err(), "sem esbarrar, não há botão");
        shared.lost();
        std::thread::sleep(wait);
        click();
        assert!(was_released.recv_timeout(wait).is_ok());
        assert_eq!(shared.admin(), Admin::Releasing);
        drop(strip);
        let next = Strip::open("b".into(), monitor, Shared::new(), Box::new(|| {}), None);
        assert!(next.is_ok(), "{:?}", next.err());
    }

    /// Some sozinha, volta com o mouse do host na beirada de cima, e o atalho vale escondida.
    #[test]
    #[ignore = "mexe no mouse"]
    fn the_strip_hides_and_the_host_brings_it_back() {
        let _one = ONE_STRIP.lock();
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let screen = pixels(monitor_info(monitor.0 as u64).expect("o monitor").rcMonitor);
        let to = |y| {
            unsafe { SetCursorPos(screen.x + screen.width / 2, y) }.expect("o ponteiro");
            settle();
        };
        let middle = screen.y + screen.height / 2;
        to(middle);
        let shared = Shared::new();
        let (cut, was_cut) = mpsc::channel();
        let on_cut = Box::new(move || {
            let _ = cut.send(());
        });
        let target = Target::Monitor(monitor.0 as u64);
        let strip = Strip::open("a".into(), target, shared.clone(), on_cut, None).expect("a faixa");
        let window = HWND(strip.window as *mut _);
        let visible = || unsafe { IsWindowVisible(window) }.as_bool();
        assert!(visible(), "abre à vista");
        std::thread::sleep(super::super::STRIP_FIRST);
        settle();
        assert!(!visible(), "some sozinha");

        to(screen.y);
        assert!(!visible(), "o convidado não a chama");
        to(middle);
        shared.host_moved();
        to(screen.y);
        assert!(visible(), "o host a chama");
        std::thread::sleep(super::super::STRIP_LINGER);
        settle();
        assert!(visible(), "com o mouse ali, ela fica");
        to(middle);
        std::thread::sleep(super::super::STRIP_LINGER);
        settle();
        assert!(!visible(), "o mouse saiu");

        let cut_keys = [Key::CTRL, Key::ALT, Key::SHIFT, Key::plain(0x57)];
        let mut pc = Pc::new(target, 0);
        for key in cut_keys {
            pc.key(key, true);
        }
        for key in cut_keys.into_iter().rev() {
            pc.key(key, false);
        }
        assert!(was_cut.recv_timeout(OPEN_IN).is_ok(), "o atalho corta com ela escondida");
    }

    /// O nível de um programa comum.
    const COMMON: u32 = 0x2000;

    /// Como um programa comum veria este processo, quando os testes rodam como administrador (é
    /// assim no CI): a thread assume a identidade comum da mesma pessoa.
    #[test]
    fn a_common_program_sees_an_admin_one_as_out_of_reach() {
        let me = unsafe { GetCurrentProcessId() };
        let mine = level_of(unsafe { GetCurrentProcess() }).expect("o próprio nível");
        assert!(!above(me, mine), "o que é do mesmo nível está ao alcance");
        assert!(!above(0, mine), "sem abrir o processo, nada é dito");
        if mine <= COMMON {
            println!("sem administrador: o resto não dá para testar aqui");
            return;
        }
        unsafe {
            let (mut own, mut common, mut thread) = Default::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &raw mut own).expect("abrir");
            CreateRestrictedToken(own, LUA_TOKEN, None, None, None, &raw mut common)
                .expect("a identidade comum");
            let mut sid = [0_u64; 9];
            let mut size = u32::try_from(size_of_val(&sid)).expect("cabe");
            let sid = PSID(sid.as_mut_ptr().cast());
            CreateWellKnownSid(WinMediumLabelSid, None, Some(sid), &raw mut size).expect("o SID");
            let label =
                TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: 0x20 } };
            let size = u32::try_from(size_of_val(&label)).expect("cabe");
            SetTokenInformation(common, TokenIntegrityLevel, (&raw const label).cast(), size)
                .expect("baixar o nível");
            DuplicateToken(common, SecurityImpersonation, &raw mut thread).expect("copiar");
            ImpersonateLoggedOnUser(thread).expect("assumir");
            let seen = above(me, COMMON);
            RevertToSelf().expect("voltar");
            for token in [own, common, thread] {
                let _ = CloseHandle(token);
            }
            assert!(seen);
        }
    }

    fn window(style: WINDOW_STYLE, parent: Option<HWND>) -> HWND {
        let (class, ex) = (w!("BUTTON"), WS_EX_TOPMOST);
        unsafe {
            CreateWindowExW(ex, class, w!(""), style, 0, 0, 300, 200, parent, None, None, None)
        }
        .expect("a janela")
    }

    /// Lê as mensagens desta thread por `time` e devolve quantas teclas a janela recebeu.
    fn typed_here(time: Duration) -> usize {
        let (end, mut keys) = (Instant::now() + time, 0);
        while Instant::now() < end {
            let mut msg = MSG::default();
            while unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                keys += usize::from(msg.message == WM_KEYDOWN);
                unsafe { DispatchMessageW(&raw const msg) };
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        keys
    }

    /// O que uma tecla de verdade faz: sem a marca do Call.
    fn press(key: Key) {
        for up in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
            let ki = KEYBDINPUT {
                wScan: key.code,
                dwFlags: KEYEVENTF_SCANCODE | up,
                ..Default::default()
            };
            send(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }]);
        }
    }

    /// Com a janela do Call em foco e o teclado cru registrado, como o winit deixa em todo app do
    /// iced: a tecla vai para o outro computador, e a que vem de lá chega à janela daqui.
    #[test]
    #[ignore = "abre uma janela, clica nela e digita"]
    fn what_is_typed_over_the_call_goes_to_the_other_computer() {
        let _one = ONE_STRIP.lock();
        let front = window(WS_POPUP | WS_VISIBLE, None);
        let sink = window(WINDOW_STYLE(0), Some(HWND_MESSAGE));
        let raw = RAW_INPUT.map(|usage| RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: usage,
            dwFlags: RIDEV_DEVNOTIFY,
            hwndTarget: sink,
        });
        let size = u32::try_from(size_of::<RAWINPUTDEVICE>()).expect("cabe");
        unsafe { RegisterRawInputDevices(&raw, size) }.expect("o teclado cru");

        let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let mut pc = Pc::new(Target::Monitor(monitor.0 as u64), 0);
        let at = Posicao { x: 2000, y: 2000 };
        pc.button(Botao::Esquerdo, true, Some(at));
        pc.button(Botao::Esquerdo, false, Some(at));
        typed_here(Duration::from_millis(300));
        assert_eq!(unsafe { GetForegroundWindow() }, front, "a janela do teste em foco");

        let (tx, sent) = mpsc::channel();
        let guest = Guest::new(
            nexus_cliente::ParticipanteId(1),
            Box::new(move |action| {
                let _ = tx.send(action);
            }),
        );
        let guest = Arc::new(guest);
        guest.listen_keys();
        guest.set_typing(true, Instant::now());
        press(Key::D);
        assert_eq!(typed_here(Duration::from_millis(300)), 0, "a tecla não age aqui");
        let keys: Vec<_> = sent.try_iter().collect();
        assert_eq!(
            keys,
            [super::super::key_action(Key::D, true), super::super::key_action(Key::D, false)]
        );

        // O Push-to-Talk (F9, código 0x43) abre o microfone daqui, e não vai.
        let talk = ptt::Ptt::new(global_hotkey::hotkey::Code::F9).expect("o atalho");
        press(Key::plain(0x43));
        typed_here(Duration::from_millis(300));
        assert_eq!(sent.try_iter().count(), 0, "o Push-to-Talk fica aqui");
        let talked = global_hotkey::GlobalHotKeyEvent::receiver().try_recv();
        assert_eq!(talked.map(|e| e.id).ok(), Some(talk.id()));
        drop(talk);
        press(Key::plain(0x43));
        typed_here(Duration::from_millis(300));
        assert_eq!(sent.try_iter().count(), 2, "sem o Push-to-Talk, a tecla vai");

        pc.key(Key::D, true);
        pc.key(Key::D, false);
        assert_eq!(typed_here(Duration::from_millis(300)), 1, "o que vem do convidado age aqui");
    }

    /// Uma janela comum na thread dela, como a de outro programa: com barra de título e, no botão
    /// direito, um menu que passa da borda.
    struct Program(HWND);

    // O número da janela serve em qualquer thread.
    unsafe impl Send for Program {}

    unsafe extern "system" fn program_proc(
        window: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_RBUTTONUP => unsafe {
                let menu = CreatePopupMenu().expect("o menu");
                for item in 1..=5 {
                    AppendMenuW(menu, MF_STRING, item, w!("Um item de menu")).expect("o item");
                }
                let mut p = point(lparam);
                let _ = ClientToScreen(window, &raw mut p);
                let _ = TrackPopupMenu(menu, TPM_LEFTALIGN, p.x, p.y, None, window, None);
                let _ = DestroyMenu(menu);
            },
            WM_DESTROY => unsafe { PostQuitMessage(0) },
            _ => return unsafe { DefWindowProcW(window, msg, wparam, lparam) },
        }
        LRESULT(0)
    }

    impl Program {
        /// Abre `N` janelas na mesma thread, uma ao lado da outra, a primeira em `x`, `y`.
        fn open<const N: usize>(x: i32, y: i32) -> [Self; N] {
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let module = GetModuleHandleW(None).expect("o módulo").into();
                let class = WNDCLASSEXW {
                    cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).expect("cabe"),
                    lpfnWndProc: Some(program_proc),
                    hInstance: module,
                    hbrBackground: CreateSolidBrush(color(0xff_0000)),
                    lpszClassName: w!("CallTeste"),
                    ..WNDCLASSEXW::default()
                };
                RegisterClassExW(&raw const class);
                let windows = std::array::from_fn(|n| {
                    let x = x + 40 * i32::try_from(n).expect("cabe");
                    let (style, ex) = (WS_OVERLAPPEDWINDOW | WS_VISIBLE, WINDOW_EX_STYLE(0));
                    let (class, name) = (w!("CallTeste"), w!("Teste"));
                    let made = CreateWindowExW(
                        ex,
                        class,
                        name,
                        style,
                        x,
                        y,
                        400,
                        300,
                        None,
                        None,
                        Some(module),
                        None,
                    );
                    Self(made.expect("a janela"))
                });
                tx.send(windows).expect("quem pediu");
                let mut msg = MSG::default();
                while GetMessageW(&raw mut msg, None, 0, 0).0 > 0 {
                    DispatchMessageW(&raw const msg);
                }
            });
            let windows = rx.recv().expect("as janelas");
            settle();
            windows
        }

        fn target(&self) -> Target {
            Target::Window(self.0.0 as u64)
        }

        fn area(&self) -> Pixels {
            window_area(self.0).expect("a janela aberta")
        }
    }

    impl Drop for Program {
        fn drop(&mut self) {
            let _ = unsafe { PostMessageW(Some(self.0), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }

    /// O tempo de as janelas reagirem.
    fn settle() {
        std::thread::sleep(Duration::from_millis(500));
    }

    /// `x` e `y` pixels para dentro da imagem de `area`.
    fn inside_of(area: Pixels, x: i32, y: i32) -> Posicao {
        let along = |v: i32, size: i32| {
            u16::try_from((v * 65_535 + (size - 1) / 2) / (size - 1)).expect("dentro")
        };
        Posicao { x: along(x, area.width), y: along(y, area.height) }
    }

    fn click(pc: &mut Pc, button: Botao, at: Posicao) {
        pc.button(button, true, Some(at));
        pc.button(button, false, Some(at));
        settle();
    }

    /// Com só uma janela no ar, o mouse e o teclado valem nela e no menu dela, e em mais nada: nem
    /// noutra janela do mesmo programa.
    #[test]
    #[ignore = "abre janelas, clica nelas e as move"]
    fn only_the_shared_window_can_be_used() {
        let _one = ONE_STRIP.lock();
        let [shared, sibling] = Program::open(100, 100);
        let [other] = Program::open(120, 120);
        let mut pc = Pc::new(shared.target(), 0);
        let area = shared.area();
        let middle = inside_of(area, area.width / 2, area.height / 2);

        assert_eq!(pc.under(middle), Under::Blocked, "coberta por outra");
        assert_eq!(pc.focus(), Focus::Blocked, "outra em foco");
        pc.uncover(middle);
        assert_eq!(pc.under(middle), Under::Other, "veio para a frente, já para este clique");
        click(&mut pc, Botao::Esquerdo, middle);
        assert_eq!(unsafe { GetForegroundWindow() }, shared.0, "o clique a ativa");
        assert_eq!(pc.focus(), Focus::Shared);

        // O menu, que sai da janela.
        let corner = inside_of(area, area.width - 20, area.height - 20);
        click(&mut pc, Botao::Direito, corner);
        let on_menu = POINT { x: area.x + area.width + 20, y: area.y + area.height };
        let menu = unsafe { WindowFromPoint(on_menu) };
        assert!(![shared.0, sibling.0, other.0].contains(&menu), "o menu abriu");
        assert!(pc.is_shared(shared.0, menu), "o menu é da janela");
        press(Key::ESC);
        settle();

        for window in [sibling.0, other.0, unsafe { GetShellWindow() }] {
            assert!(!pc.is_shared(shared.0, window));
        }

        // Arrastada pelo título, ela anda o mesmo que o ponteiro, para a frente e para trás.
        assert!(!pc.moves_shared(middle));
        let title = |x, y| inside_of(area, x, y);
        assert!(pc.moves_shared(title(100, 15)));
        pc.button(Botao::Esquerdo, true, Some(title(100, 15)));
        for step in 1..=10 {
            pc.go(title(100 + 6 * step, 15 + 5 * step));
            std::thread::sleep(Duration::from_millis(30));
        }
        pc.go(title(140, 45));
        std::thread::sleep(Duration::from_millis(100));
        pc.button(Botao::Esquerdo, false, Some(title(140, 45)));
        settle();
        let moved = shared.area();
        let by = (moved.x - area.x, moved.y - area.y);
        assert!((38..=42).contains(&by.0) && (28..=32).contains(&by.1), "andou {by:?}");
        assert_eq!((moved.width, moved.height), (area.width, area.height));

        // Minimizada, um clique a traz de volta, e o seguinte vale.
        let _ = unsafe { ShowWindowAsync(shared.0, SW_MINIMIZE) };
        settle();
        assert_eq!(pc.under(middle), Under::Blocked);
        pc.uncover(middle);
        settle();
        pc.uncover(middle);
        assert_eq!(pc.under(middle), Under::Other);

        // Fechada, não sobra nada para controlar.
        let target = shared.0;
        drop(shared);
        settle();
        assert_eq!(pc.under(middle), Under::Blocked);
        assert!(!pc.is_shared(target, target));
    }
}
