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
            POINT, RECT, SIZE, WPARAM,
        },
        Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Graphics::Gdi::{
            BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, ClientToScreen,
            CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush,
            DEFAULT_CHARSET, DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX,
            DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FW_NORMAL,
            FW_SEMIBOLD, FillRect, GetDC, GetMonitorInfoW, GetStockObject, GetTextExtentPoint32W,
            HDC, HFONT, HGDIOBJ, HMONITOR, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromWindow, NULL_PEN, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, Polyline,
            ReleaseDC, RoundRect, SRCCOPY, ScreenToClient, SelectObject, SetBkMode, SetTextColor,
            TRANSPARENT,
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
            Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED, WM_MOUSELEAVE},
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
                    MOUSEINPUT, MapVirtualKeyW, RegisterHotKey, SendInput, TME_LEAVE,
                    TRACKMOUSEEVENT, TrackMouseEvent, UnregisterHotKey, VIRTUAL_KEY, VK_F11,
                    VK_NUMLOCK, VK_PACKET, VK_PAUSE, VK_RSHIFT,
                },
                RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices,
            },
            Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
            WindowsAndMessaging::{
                CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
                DestroyWindow, DispatchMessageW, EndMenu, GA_ROOT, GW_OWNER, GWL_EXSTYLE,
                GWL_STYLE, GetAncestor, GetClassNameW, GetClientRect, GetCursorPos,
                GetForegroundWindow, GetMessageW, GetShellWindow, GetSystemMetrics, GetWindow,
                GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, HHOOK, HTBOTTOMRIGHT,
                HTCAPTION, HTCLIENT, HTLEFT, HTMAXBUTTON, HTMINBUTTON, HWND_NOTOPMOST,
                HWND_TOPMOST, IDC_ARROW, InsertMenuItemW, IsHungAppWindow, IsIconic,
                IsWindowVisible, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_UP,
                LLMHF_INJECTED, LoadCursorW, MENUINFO, MENUITEMINFOW, MFS_DISABLED, MFS_ENABLED,
                MFT_OWNERDRAW, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIM_BACKGROUND, MSG,
                MSLLHOOKSTRUCT, PostMessageW, PostQuitMessage, PostThreadMessageW,
                RegisterClassExW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON,
                SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SMTO_ABORTIFHUNG, SW_HIDE, SW_RESTORE,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
                SendMessageTimeoutW, SetForegroundWindow, SetMenuInfo, SetTimer, SetWindowPos,
                SetWindowsHookExW, ShowWindow, ShowWindowAsync, TPM_LEFTALIGN, TPM_NONOTIFY,
                TPM_RETURNCMD, TPM_TOPALIGN, TrackPopupMenu, UnhookWindowsHookEx, WH_KEYBOARD_LL,
                WH_MOUSE_LL, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_DRAWITEM, WM_HOTKEY,
                WM_LBUTTONDOWN, WM_MEASUREITEM, WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WM_QUIT,
                WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
                WS_EX_TOPMOST, WS_POPUP, WindowFromPoint, XBUTTON1, XBUTTON2,
            },
        },
    },
    core::{PCWSTR, PWSTR, w},
};

use crate::{
    ptt,
    screen::{self, Quality},
};

use super::{
    Admin, Asks, BAR_DWELL, CUT_KEYS, Change, Focus, Guest, HOST_FIRST, Input, Key, OnAir, Pixels,
    Reveal, Shared, Target, Under, absolute, pixel,
};

/// Vai em tudo que o app injeta: o gancho do convidado não devolve o que veio do outro lado.
const OURS: usize = 0x4341_4C4C;
/// A classe da janela da faixa.
const STRIP_CLASS: PCWSTR = w!("CallControleRemoto");

/// A largura e a altura da faixa e a altura dos botões, em 100% de escala.
const WIDTH: i32 = 1000;
/// Com menos botões, sem ninguém controlando.
const BAR_WIDTH: i32 = 820;
const HEIGHT: i32 = 52;
const BUTTON: i32 = 34;
/// O espaço entre dois botões, e entre os da transmissão e o do controle.
const GAP: i32 = 6;
const GROUP_GAP: i32 = 20;
/// Uma linha dos menus, um título dentro deles, e a maior largura do texto.
const ROW: i32 = 32;
const TITLE_ROW: i32 = 28;
const ROW_TEXT: i32 = 420;

/// As cores do tema escuro do app ([`crate::theme`]), nos dois temas: a faixa fica por cima de
/// outros programas.
const PANEL: u32 = 0x1f_1c19;
const RAISED: u32 = 0x2a_2622;
const HIGH: u32 = 0x36_302b;
const TEXT: u32 = 0xed_e6dc;
const MUTED: u32 = 0xa8_9f94;
const ACCENT: u32 = 0xe8_743b;
const ACCENT_HOVER: u32 = 0xf0_8650;
const ON_ACCENT: u32 = 0x1a_0f08;
const DANGER: u32 = 0xff_688d;
const DANGER_FILL: u32 = 0xc5_3760;
const DANGER_HOVER: u32 = 0xad_2e53;
const ON_DANGER: u32 = 0xfd_f9f9;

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
    fn aim(&mut self, target: Target) {
        *self = Self::new(target, self.app);
        self.leave_call();
    }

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
    /// Abre a faixa no alto do monitor do que está no ar, com os botões que chamam `asks` e o
    /// atalho do corte. `name` é quem controla e `app`, o processo do Call. Só devolve `Ok` com o
    /// corte funcionando.
    pub fn open(name: String, app: u32, shared: Arc<Shared>, asks: Asks) -> Result<Self, String> {
        // Se demorar, o `tx` da thread falha e ela fecha a faixa sozinha.
        let window = Self::start(Some(name), app, shared, asks)?
            .0
            .recv_timeout(OPEN_IN)
            .map_err(|_| "a faixa com o botão de parar não abriu".to_owned())??;
        Ok(Self { window })
    }

    /// O mesmo, sem esperar. Sem `guest`, ninguém controla: a faixa não tem atalho nem ganchos, que
    /// atrasariam o mouse de quem joga, e fecha sozinha quando o `shared` acaba.
    pub fn start(
        guest: Option<String>,
        app: u32,
        shared: Arc<Shared>,
        asks: Asks,
    ) -> Result<Opening, String> {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("faixa do controle".into())
            .spawn(move || {
                let on_air = shared.on_air();
                let state = State {
                    reveal: RefCell::new(new_reveal(guest.is_some())),
                    guest,
                    source: RefCell::new(name_of(on_air.target)),
                    monitor: Cell::new(monitor_of(on_air.target)),
                    app,
                    shared,
                    asks,
                    shown: Cell::new((Admin::Quiet, on_air)),
                    hovered: Cell::new(None),
                    menu: RefCell::default(),
                };
                strip_thread(state, &tx);
            })
            .map_err(|err| err.to_string())?;
        Ok(Opening(rx))
    }
}

/// Uma faixa abrindo: o `HWND`, ou o erro.
pub struct Opening(mpsc::Receiver<Result<isize, String>>);

fn new_reveal(controlled: bool) -> Reveal {
    Reveal::new(Instant::now(), if controlled { Duration::ZERO } else { BAR_DWELL })
}

impl Drop for Strip {
    fn drop(&mut self) {
        let window = HWND(self.window as *mut _);
        // Falha se a pessoa já cortou: a janela se fechou sozinha.
        let _ = unsafe { PostMessageW(Some(window), CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

struct State {
    /// Quem controla. Sem ninguém, a faixa é só a barra da transmissão.
    guest: Option<String>,
    /// O nome do que está no ar.
    source: RefCell<String>,
    /// Onde a faixa está.
    monitor: Cell<u64>,
    app: u32,
    shared: Arc<Shared>,
    asks: Asks,
    /// O que a faixa mostra agora.
    shown: Cell<(Admin, OnAir)>,
    reveal: RefCell<Reveal>,
    /// O botão com o mouse em cima.
    hovered: Cell<Option<Button>>,
    /// As linhas do menu aberto; vazio, nenhum está.
    menu: RefCell<Vec<Row>>,
}

/// Os botões da faixa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Quality,
    Source,
    StopSharing,
    Release,
    StopControl,
}

/// Uma linha de um menu da faixa.
struct Row {
    text: String,
    /// O que escolher faz. Sem nada, é um título.
    change: Option<Change>,
    /// É o que está no ar.
    current: bool,
}

thread_local! {
    /// O estado da faixa desta thread, para a função da janela e o gancho.
    static STATE: OnceCell<State> = const { OnceCell::new() };
}

fn strip_thread(state: State, opened: &mpsc::Sender<Result<isize, String>>) {
    let (monitor, controlled) = (state.monitor.get(), state.guest.is_some());
    STATE.with(|s| {
        let _ = s.set(state);
    });
    let (window, hooks) = match open_window(monitor, controlled) {
        Ok(open) => open,
        Err(err) => {
            log::warn!("faixa: não abriu ({err})");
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

/// Onde a faixa fica no `monitor`: no alto e no meio. `None` se ele foi desligado.
fn place_on(monitor: u64, controlled: bool) -> Option<Pixels> {
    let area = pixels(monitor_info(monitor)?.rcWork);
    let (mut dpi, mut dpi_y) = (96, 96);
    let monitor = HMONITOR(monitor as *mut _);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi, &raw mut dpi_y) };
    let width = if controlled { WIDTH } else { BAR_WIDTH };
    let width = scaled(width, dpi).min(area.width);
    let x = area.x + (area.width - width) / 2;
    Some(Pixels { x, y: area.y, width, height: scaled(HEIGHT, dpi) })
}

/// A janela e, com alguém controlando (`controlled`), o atalho e os ganchos, nessa ordem; ela só
/// aparece com todos prontos.
fn open_window(monitor: u64, controlled: bool) -> Result<(HWND, Vec<HHOOK>), String> {
    let failed = |what: &str| {
        let what = what.to_owned();
        move |err: windows::core::Error| format!("{what} ({err})")
    };
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let place =
            place_on(monitor, controlled).ok_or("o monitor compartilhado não está mais ligado")?;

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
            if controlled { w!("Controle remoto do Call") } else { w!("Transmissão do Call") },
            WS_POPUP,
            place.x,
            place.y,
            place.width,
            place.height,
            None,
            None,
            Some(module),
            None,
        )
        .map_err(failed("a faixa com o botão de parar não abriu"))?;
        if !controlled {
            // Quem a mostra é o `show_or_hide`: pode haver um jogo em tela cheia.
            SetTimer(Some(window), 1, 250, None);
            return Ok((window, Vec::new()));
        }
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
            (Ok(mouse), Ok(keys)) => vec![mouse, keys],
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

/// O estado da faixa desta thread; `None` antes de ela abrir.
fn with_state<T>(read: impl FnOnce(&State) -> T) -> Option<T> {
    STATE.with(|s| s.get().map(read))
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
    let show = with_state(|state| {
        let controlled = state.guest.is_some();
        if !controlled && exclusive_game() {
            return false;
        }
        let moved = || state.shared.since_host_moved().is_some_and(|ago| ago < HOST_FIRST);
        let by_host = !controlled || moved();
        let menu = !state.menu.borrow().is_empty();
        let asking = menu || state.shown.get().0 != Admin::Quiet;
        let near = pointer_near(window, state.monitor.get(), controlled);
        state.reveal.borrow_mut().shown(near, by_host, asking, Instant::now())
    });
    if show.unwrap_or(true) {
        on_top(window);
    } else {
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
    }
}

/// Um jogo em tela cheia exclusiva: uma janela por cima o minimizaria.
fn exclusive_game() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|now| now == QUNS_RUNNING_D3D_FULL_SCREEN)
}

/// Se o ponteiro está na beirada de cima do monitor ou, com a faixa à vista, em cima dela. Sem
/// ninguém controlando, só vale a beirada onde a barra abre: os cantos ficam para os programas.
fn pointer_near(window: HWND, monitor: u64, controlled: bool) -> bool {
    let (mut at, mut strip) = (POINT::default(), RECT::default());
    unsafe {
        // Falha na tela de bloqueio e na do UAC, que ficam noutra área do Windows.
        if GetCursorPos(&raw mut at).is_err() {
            return false;
        }
        let on_edge = monitor_info(monitor).is_some_and(|info| {
            let mut edge = info.rcMonitor;
            edge.bottom = edge.top + EDGE;
            if let Some(bar) = place_on(monitor, controlled).filter(|_| !controlled) {
                (edge.left, edge.right) = (bar.x, bar.x + bar.width);
            }
            inside(edge, at)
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
    with_state(|state| (state.asks.cut)());
    close(window);
}

/// Fecha a faixa e, se houver, o menu aberto nela.
fn close(window: HWND) {
    unsafe {
        let _ = EndMenu();
        let _ = DestroyWindow(window);
    }
}

/// Troca o que a faixa diz da transmissão e das janelas de administrador, se mudou.
fn refresh(window: HWND) {
    let shown = with_state(|state| {
        let offers = state.asks.release.is_some();
        let admin = if offers { state.shared.admin() } else { Admin::Quiet };
        let now = (admin, state.shared.on_air());
        (state.shown.replace(now), now)
    });
    let Some((before, now)) = shown else { return };
    if before.1.target != now.1.target {
        follow(window, now.1.target);
    }
    if before != now {
        redraw(window);
    }
}

/// Outra tela ou janela no ar: a faixa vai para o monitor dela e aparece de novo.
fn follow(window: HWND, target: Target) {
    let monitor = monitor_of(target);
    let controlled = with_state(|state| state.guest.is_some()).unwrap_or(true);
    let moved = with_state(|state| {
        state.source.replace(name_of(target));
        state.reveal.replace(new_reveal(controlled));
        state.monitor.replace(monitor) != monitor
    });
    if moved == Some(true)
        && let Some(to) = place_on(monitor, controlled)
    {
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(window, None, to.x, to.y, to.width, to.height, flags) };
    }
}

fn redraw(window: HWND) {
    let _ = unsafe { InvalidateRect(Some(window), None, false) };
}

fn click(window: HWND, button: Button) {
    match button {
        Button::Quality | Button::Source => choose(window, button),
        Button::StopSharing => ask(Change::Stop),
        Button::Release => release(window),
        Button::StopControl => cut(window),
    }
}

fn ask(change: Change) {
    log::info!("faixa: {change:?} pedido");
    with_state(|state| (state.asks.change)(change));
}

/// A pessoa clicou em Liberar: o app chama a confirmação do Windows.
fn release(window: HWND) {
    // A pergunta do Windows só aparece na frente se quem pede está em primeiro plano, e a faixa
    // não fica assim com o clique.
    let _ = unsafe { SetForegroundWindow(window) };
    with_state(|state| {
        if let Some(release) = &state.asks.release
            && state.shared.release()
        {
            log::info!("controle remoto: liberando as janelas de administrador");
            release();
        }
    });
    refresh(window);
}

// --- Os menus da faixa ---------------------------------------------------------------------------

/// O nome de uma tela ou janela, como na janela de escolher o que transmitir.
fn name_of(target: Target) -> String {
    let source = screen::listed().into_iter().find(|s| s.target() == target);
    source.map_or_else(|| "Transmissão".to_owned(), |s| s.label().0.to_owned())
}

fn quality_rows(on_air: OnAir) -> Vec<Row> {
    let row = |quality: Quality| Row {
        text: quality.to_string(),
        change: Some(Change::Quality(quality)),
        current: quality == on_air.quality,
    };
    Quality::choices(on_air.size).map(row).collect()
}

/// As telas e as janelas, menos as do Call. Com alguém controlando, diz que o controle vai junto.
fn source_rows(now: Target, app: u32, controlled: bool) -> Vec<Row> {
    let title = |text: &str| Row { text: text.to_owned(), change: None, current: false };
    let sources: Vec<_> = screen::listed()
        .into_iter()
        .filter(
            |s| !matches!(s.target(), Target::Window(w) if process_of(HWND(w as *mut _)) == app),
        )
        .collect();
    let mut rows = Vec::new();
    if controlled {
        rows.push(title("O controle vai junto com a troca"));
    }
    for (name, window) in [("Telas", false), ("Janelas", true)] {
        if sources.iter().any(|s| s.window == window) {
            rows.push(title(name));
        }
        for source in sources.iter().filter(|s| s.window == window) {
            let (name, about) = source.label();
            rows.push(Row {
                text: about.map_or_else(|| name.to_owned(), |about| format!("{name}  ·  {about}")),
                change: Some(Change::Source(source.target())),
                current: source.target() == now,
            });
        }
    }
    rows
}

/// Abre o menu do `button` embaixo dele e pede o que a pessoa escolher.
fn choose(window: HWND, button: Button) {
    let Some(at) = buttons(window).into_iter().find(|(b, _)| *b == button).map(|(_, at)| at) else {
        return;
    };
    let rows = with_state(|state| match button {
        Button::Quality => quality_rows(state.shown.get().1),
        _ => source_rows(state.shown.get().1.target, state.app, state.guest.is_some()),
    });
    let Some(rows) = rows else { return };
    let before = unsafe { GetForegroundWindow() };
    let chosen = open_menu(window, at, rows);
    // As teclas voltam para o programa de antes: com a faixa na frente, as do convidado não valem.
    let _ = unsafe { SetForegroundWindow(before) };
    if let Some(change) = chosen {
        ask(change);
    }
}

/// O menu é o do Windows, que rola e aceita o teclado; a faixa só desenha as linhas. Devolve o que a
/// pessoa escolheu, se não era o que já está no ar.
fn open_menu(window: HWND, button: RECT, rows: Vec<Row>) -> Option<Change> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (at, row) in rows.iter().enumerate() {
            let mut text: Vec<u16> = row.text.encode_utf16().chain([0]).collect();
            let state = if row.change.is_none() { MFS_DISABLED } else { MFS_ENABLED };
            let item = MENUITEMINFOW {
                cbSize: u32::try_from(size_of::<MENUITEMINFOW>()).unwrap_or(0),
                // O texto vai junto para os leitores de tela.
                fMask: MIIM_ID | MIIM_FTYPE | MIIM_STATE | MIIM_STRING,
                fType: MFT_OWNERDRAW,
                fState: state,
                // O 0 é "nada escolhido".
                wID: u32::try_from(at + 1).unwrap_or(0),
                dwTypeData: PWSTR(text.as_mut_ptr()),
                ..MENUITEMINFOW::default()
            };
            let _ = InsertMenuItemW(menu, item.wID, false, &raw const item);
        }
        let brush = CreateSolidBrush(color(PANEL));
        let look = MENUINFO {
            cbSize: u32::try_from(size_of::<MENUINFO>()).unwrap_or(0),
            fMask: MIM_BACKGROUND,
            hbrBack: brush,
            ..MENUINFO::default()
        };
        let _ = SetMenuInfo(menu, &raw const look);
        with_state(|state| state.menu.replace(rows));
        // Sem a faixa em primeiro plano, clicar fora não fecharia o menu.
        let _ = SetForegroundWindow(window);
        let mut at = POINT { x: button.left, y: button.bottom + button.top / 2 };
        let _ = ClientToScreen(window, &raw mut at);
        let flags = TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY;
        let picked = TrackPopupMenu(menu, flags, at.x, at.y, None, window, None);
        let _ = DestroyMenu(menu);
        let _ = DeleteObject(brush.into());
        let rows = with_state(|state| state.menu.take())?;
        let row = rows.get(usize::try_from(picked.0).ok()?.checked_sub(1)?)?;
        row.change.filter(|_| !row.current)
    }
}

fn row_height(row: &Row) -> i32 {
    if row.change.is_some() { ROW } else { TITLE_ROW }
}

/// O tamanho de uma linha do menu.
fn measure_row(window: HWND, item: &mut MEASUREITEMSTRUCT) {
    let row = item.itemID.saturating_sub(1) as usize;
    let size = with_state(|state| {
        let menu = state.menu.borrow();
        let row = menu.get(row)?;
        let text = unsafe {
            let dc = GetDC(Some(window));
            let width = Pen::new(dc, window).width(&row.text);
            ReleaseDC(Some(window), dc);
            width.min(unit(window, ROW_TEXT))
        };
        Some((text + unit(window, 48), unit(window, row_height(row))))
    });
    if let Some((width, height)) = size.flatten() {
        item.itemWidth = width.unsigned_abs();
        item.itemHeight = height.unsigned_abs();
    }
}

fn draw_row(window: HWND, item: &DRAWITEMSTRUCT) {
    with_state(|state| {
        let menu = state.menu.borrow();
        let Some(row) = menu.get(item.itemID.saturating_sub(1) as usize) else { return };
        let area = item.rcItem;
        let chosen = item.itemState.0 & ODS_SELECTED.0 != 0 && row.change.is_some();
        unsafe {
            fill(item.hDC, area, if chosen { HIGH } else { PANEL });
            let pen = Pen::new(item.hDC, window);
            let left = area.left + unit(window, 32);
            let text = RECT { left, right: area.right - unit(window, 12), ..area };
            if row.current {
                let (x, y) = (area.left + unit(window, 12), i32::midpoint(area.top, area.bottom));
                let step = unit(window, 4);
                line(item.hDC, &[(x, y), (x + step, y + step), (x + step * 3, y - step)], ACCENT);
            }
            if row.change.is_some() {
                pen.write(&row.text, text, TEXT, 0);
            } else {
                let title = RECT { left: area.left + unit(window, 12), ..text };
                pen.small().write(&row.text, title, MUTED, 0);
            }
        }
    });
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

/// `size` em 100% de escala, no tamanho em que a faixa abriu.
fn unit(window: HWND, size: i32) -> i32 {
    let mut area = RECT::default();
    let _ = unsafe { GetClientRect(window, &raw mut area) };
    size * area.bottom / HEIGHT
}

/// Os botões à vista e onde estão, da direita para a esquerda.
fn buttons(window: HWND) -> Vec<(Button, RECT)> {
    let shown = with_state(|state| (state.guest.is_some(), state.shown.get().0));
    let (controlled, admin) = shown.unwrap_or((true, Admin::Quiet));
    placed(window, controlled, admin)
}

/// Com uma pergunta das janelas de administrador, os botões da transmissão dão lugar a ela. O Liberar
/// fica onde estava o que transmitir, longe dos dois que param: ele some sozinho, e um clique
/// atrasado só abre um menu.
fn placed(window: HWND, controlled: bool, admin: Admin) -> Vec<(Button, RECT)> {
    let mut area = RECT::default();
    let _ = unsafe { GetClientRect(window, &raw mut area) };
    let list: &[(Button, i32, i32)] = match admin {
        _ if !controlled => &[
            (Button::StopSharing, 148, GROUP_GAP),
            (Button::Source, 180, GAP),
            (Button::Quality, 118, GAP),
        ],
        Admin::Quiet => &[
            (Button::StopControl, 132, GROUP_GAP),
            (Button::Source, 180, GAP),
            (Button::Quality, 118, GAP),
            (Button::StopSharing, 148, GAP),
        ],
        Admin::OutOfReach => &[(Button::StopControl, 132, GROUP_GAP), (Button::Release, 96, GAP)],
        Admin::Releasing => &[(Button::StopControl, 132, GAP)],
    };
    let margin = unit(window, (HEIGHT - BUTTON) / 2);
    let mut right = area.right - margin;
    let place = |&(button, width, gap): &(Button, i32, i32)| {
        let left = right - unit(window, width);
        let at = RECT { left, top: margin, right, bottom: area.bottom - margin };
        right = left - unit(window, gap);
        (button, at)
    };
    list.iter().map(place).collect()
}

fn button_at(window: HWND, p: POINT) -> Option<Button> {
    buttons(window).into_iter().find(|(_, area)| inside(*area, p)).map(|(button, _)| button)
}

/// Acende o botão com o mouse em cima, e só ele.
fn hover(window: HWND, button: Option<Button>) {
    if with_state(|state| state.hovered.replace(button) != button) != Some(true) {
        return;
    }
    if button.is_some() {
        let mut leave = TRACKMOUSEEVENT {
            cbSize: u32::try_from(size_of::<TRACKMOUSEEVENT>()).unwrap_or(0),
            dwFlags: TME_LEAVE,
            hwndTrack: window,
            dwHoverTime: 0,
        };
        let _ = unsafe { TrackMouseEvent(&raw mut leave) };
    }
    redraw(window);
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
        // O app largou a faixa: o controle ou a transmissão acabou.
        WM_TIMER if with_state(|state| state.shared.ended()) == Some(true) => close(window),
        // Alt+F4 ou outro programa fechando: sem a faixa, não há controle.
        WM_CLOSE => cut(window),
        WM_LBUTTONDOWN => {
            if let Some(button) = button_at(window, point(lparam)) {
                click(window, button);
            }
        }
        WM_MOUSEMOVE => hover(window, button_at(window, point(lparam))),
        WM_MOUSELEAVE => hover(window, None),
        // Com um menu aberto, o Windows garante estas estruturas no `lparam`.
        WM_MEASUREITEM => measure_row(window, unsafe { &mut *(lparam.0 as *mut _) }),
        WM_DRAWITEM => draw_row(window, unsafe { &*(lparam.0 as *const _) }),
        CLOSE => close(window),
        WM_TIMER => {
            refresh(window);
            show_or_hide(window);
        }
        // Fora dos botões, arrastar move a faixa.
        WM_NCHITTEST => {
            let mut at = point(lparam);
            let _ = unsafe { ScreenToClient(window, &raw mut at) };
            let hit = if button_at(window, at).is_some() { HTCLIENT } else { HTCAPTION };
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

/// Desenha a faixa num bitmap e o copia de uma vez, para ela não piscar com o mouse passando.
fn paint(window: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let screen = BeginPaint(window, &raw mut ps);
        let mut area = RECT::default();
        let _ = GetClientRect(window, &raw mut area);
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, area.right, area.bottom);
        let old = SelectObject(dc, bitmap.into());
        with_state(|state| draw(window, dc, area, state));
        let _ = BitBlt(screen, 0, 0, area.right, area.bottom, Some(dc), 0, 0, SRCCOPY);
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        let _ = EndPaint(window, &raw const ps);
    }
}

unsafe fn draw(window: HWND, dc: HDC, area: RECT, state: &State) {
    let (admin, on_air) = state.shown.get();
    let quality = on_air.quality.to_string();
    let source = state.source.borrow();
    let what = match on_air.target {
        Target::Monitor(_) => "o seu computador",
        Target::Window(_) => "a sua janela",
    };
    let label = match &state.guest {
        Some(name) => format!("{name} está controlando {what}"),
        None => "Você está transmitindo".to_owned(),
    };
    unsafe {
        fill(dc, area, PANEL);
        let pen = Pen::new(dc, window);
        let mut end = area.right;
        for (button, at) in buttons(window) {
            let over = state.hovered.get() == Some(button);
            let (label, menu, ink, back, back_over) = match button {
                Button::Quality => (quality.as_str(), true, TEXT, RAISED, HIGH),
                Button::Source => (source.as_str(), true, TEXT, RAISED, HIGH),
                // Um botão cheio por faixa, o que encerra o que ela anuncia.
                Button::StopSharing if state.guest.is_none() => {
                    ("Parar de transmitir", false, ON_DANGER, DANGER_FILL, DANGER_HOVER)
                }
                Button::StopSharing => ("Parar de transmitir", false, DANGER, RAISED, HIGH),
                Button::Release => ("Liberar", false, ON_ACCENT, ACCENT, ACCENT_HOVER),
                Button::StopControl => {
                    ("Parar o controle", false, ON_DANGER, DANGER_FILL, DANGER_HOVER)
                }
            };
            round(dc, at, unit(window, 8), if over { back_over } else { back });
            if menu {
                let (step, pad) = (unit(window, 5), unit(window, 12));
                let (x, y) = (at.right - pad - step * 2, i32::midpoint(at.top, at.bottom));
                let text = RECT { left: at.left + pad, right: x - step, ..at };
                pen.write(label, text, ink, 0);
                let top = y - step / 2;
                line(dc, &[(x, top), (x + step, top + step), (x + step * 2, top)], MUTED);
            } else {
                pen.write(label, at, ink, DT_CENTER.0);
            }
            end = at.left;
        }
        let (title, hint) = match admin {
            _ if state.guest.is_none() => {
                let hint = "Para ver de novo, pare o mouse no alto da tela";
                (label.as_str(), hint.to_owned())
            }
            Admin::Quiet => (label.as_str(), format!("{CUT_KEYS} para o controle")),
            Admin::OutOfReach => {
                let hint = "Sem isso, quem controla não consegue mexer nela.";
                ("Janela de administrador. Liberar?", hint.to_owned())
            }
            Admin::Releasing => ("Confirme no aviso do Windows", String::new()),
        };
        let left = unit(window, 16);
        let text = RECT { left, right: end - left, ..area };
        if hint.is_empty() {
            pen.write(title, text, TEXT, 0);
        } else {
            let (top, middle) = (unit(window, 7), unit(window, 28));
            pen.write(title, RECT { top, bottom: middle, ..text }, TEXT, 0);
            let bottom = area.bottom - unit(window, 6);
            pen.small().write(&hint, RECT { top: middle, bottom, ..text }, MUTED, 0);
        }
    }
}

/// Escreve num `HDC` com a letra da faixa. Largar devolve a de antes.
struct Pen {
    dc: HDC,
    window: HWND,
    font: HFONT,
    before: HGDIOBJ,
}

impl Pen {
    unsafe fn new(dc: HDC, window: HWND) -> Self {
        unsafe { Self::sized(dc, window, 14, FW_SEMIBOLD.0) }
    }

    /// A letra das linhas de apoio.
    unsafe fn small(&self) -> Self {
        unsafe { Self::sized(self.dc, self.window, 12, FW_NORMAL.0) }
    }

    unsafe fn sized(dc: HDC, window: HWND, size: i32, weight: u32) -> Self {
        unsafe {
            let font = CreateFontW(
                -unit(window, size),
                0,
                0,
                0,
                i32::try_from(weight).unwrap_or(400),
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            );
            SetBkMode(dc, TRANSPARENT);
            Self { dc, window, font, before: SelectObject(dc, font.into()) }
        }
    }

    /// Numa linha, no meio da altura de `area`; o que não cabe vira reticências.
    unsafe fn write(&self, text: &str, mut area: RECT, ink: u32, align: u32) {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
        unsafe {
            SetTextColor(self.dc, color(ink));
            DrawTextW(self.dc, &mut text, &raw mut area, DRAW_TEXT_FORMAT(flags.0 | align));
        }
    }

    unsafe fn width(&self, text: &str) -> i32 {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        let _ = unsafe { GetTextExtentPoint32W(self.dc, &text, &raw mut size) };
        size.cx
    }
}

impl Drop for Pen {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.font.into());
        }
    }
}

/// Um retângulo cheio de cantos arredondados.
unsafe fn round(dc: HDC, area: RECT, corner: i32, rgb: u32) {
    unsafe {
        let brush = CreateSolidBrush(color(rgb));
        let old = (SelectObject(dc, brush.into()), SelectObject(dc, GetStockObject(NULL_PEN)));
        // Sem contorno, ele desenha um pixel a menos à direita e embaixo.
        let _ = RoundRect(dc, area.left, area.top, area.right + 1, area.bottom + 1, corner, corner);
        SelectObject(dc, old.1);
        SelectObject(dc, old.0);
        let _ = DeleteObject(brush.into());
    }
}

/// Um traço que passa pelos `points`: a seta dos menus e a marca do que está no ar.
unsafe fn line(dc: HDC, points: &[(i32, i32)], rgb: u32) {
    let points: Vec<POINT> = points.iter().map(|&(x, y)| POINT { x, y }).collect();
    unsafe {
        let pen = CreatePen(PS_SOLID, 2, color(rgb));
        let old = SelectObject(dc, pen.into());
        let _ = Polyline(dc, &points);
        SelectObject(dc, old);
        let _ = DeleteObject(pen.into());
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

    use super::super::tests::on_air;

    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
    use windows::Win32::Security::{
        CreateRestrictedToken, CreateWellKnownSid, DuplicateToken, ImpersonateLoggedOnUser,
        LUA_TOKEN, PSID, RevertToSelf, SID_AND_ATTRIBUTES, SecurityImpersonation,
        SetTokenInformation, TOKEN_ALL_ACCESS, WinMediumLabelSid,
    };
    use windows::Win32::UI::Input::RIDEV_DEVNOTIFY;
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, HWND_MESSAGE, IsWindow, MF_STRING, PM_REMOVE, PeekMessageW, SW_MINIMIZE,
        SetCursorPos, WINDOW_STYLE, WM_KEYDOWN, WM_RBUTTONUP, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    use super::*;

    /// O atalho do corte é um só no Windows: os testes que abrem a faixa vão um por vez.
    pub static ONE_STRIP: Mutex<()> = Mutex::new(());

    /// O que a faixa pede chega pelo canal: uma mudança, ou `None` no corte.
    fn asks() -> (Asks, mpsc::Receiver<Option<Change>>) {
        let (cut, asked) = mpsc::channel();
        let change = cut.clone();
        let asks = Asks {
            cut: Box::new(move || {
                let _ = cut.send(None);
            }),
            change: Box::new(move |c| {
                let _ = change.send(Some(c));
            }),
            release: None,
        };
        (asks, asked)
    }

    /// Clica no `button`, no lugar dele quando a faixa mostra `admin`.
    fn press_button(strip: &Strip, admin: Admin, button: Button) {
        press_in(strip.window, true, admin, button);
    }

    fn press_in(window: isize, controlled: bool, admin: Admin, button: Button) {
        let window = HWND(window as *mut _);
        let area = placed(window, controlled, admin)
            .into_iter()
            .find(|(b, _)| *b == button)
            .expect("à vista")
            .1;
        let at = LPARAM(((area.top + 1) << 16 | (area.left + 1)) as isize);
        unsafe { PostMessageW(Some(window), WM_LBUTTONDOWN, WPARAM(0), at) }.expect("o clique");
    }

    /// Os menus da faixa trocam a qualidade e o que está no ar, pelo teclado, e escolher o que já
    /// está não pede nada. A faixa não some com um menu aberto.
    #[test]
    #[ignore = "abre menus e usa o teclado"]
    fn the_strip_changes_what_is_on_air() {
        const DOWN: Key = Key { code: 0x50, extended: true };
        const UP: Key = Key { code: 0x48, extended: true };
        const ENTER: Key = Key::plain(0x1C);
        let _one = ONE_STRIP.lock();
        // As janelas deste processo não entram na lista: nela, nada está marcado como no ar.
        let [window] = Program::open(100, 200);
        let target = window.target();
        let size = Some((1920, 1080));
        let shared = Shared::new(OnAir { target, quality: screen::QUALITIES[4], size });
        let (buttons, asked) = asks();
        let strip = Strip::open("a".into(), 0, shared, buttons).expect("a faixa");
        let choose = |button, keys: &[Key]| {
            press_button(&strip, Admin::Quiet, button);
            settle();
            for key in keys {
                press(*key);
            }
            press(ENTER);
            asked.recv_timeout(Duration::from_secs(2))
        };
        // 1080p60, 1080p30, 720p60...: as de cima dariam a mesma imagem.
        let quality = Change::Quality(screen::QUALITIES[5]);
        assert_eq!(choose(Button::Quality, &[DOWN, DOWN]), Ok(Some(quality)));
        assert!(choose(Button::Quality, &[DOWN]).is_err(), "já está no ar");

        press_button(&strip, Admin::Quiet, Button::Source);
        std::thread::sleep(super::super::STRIP_FIRST);
        assert!(unsafe { IsWindowVisible(HWND(strip.window as *mut _)) }.as_bool(), "menu aberto");
        press(Key::ESC);
        settle();
        // Para cima, com nada escolhido, vai à última linha. A tela está sempre na lista.
        let last = source_rows(target, 0, true).pop().and_then(|row| row.change);
        assert!(matches!(last, Some(Change::Source(_))), "{last:?}");
        assert_eq!(choose(Button::Source, &[UP]), Ok(last));

        // O controle acaba com um menu aberto: a faixa fecha e larga o atalho.
        press_button(&strip, Admin::Quiet, Button::Quality);
        settle();
        drop(strip);
        let next = Strip::open("b".into(), 0, Shared::new(on_air(target)), asks().0);
        assert!(next.is_ok(), "{:?}", next.err());
    }

    /// O convidado esbarrou, a faixa oferece, e a que a substitui abre logo depois dela.
    #[test]
    fn the_strip_offers_to_release_and_gives_way_to_the_next() {
        let _one = ONE_STRIP.lock();
        let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let monitor = Target::Monitor(monitor.0 as u64);
        let (released, was_released) = mpsc::channel();
        let shared = Shared::new(on_air(monitor));
        let release = Box::new(move || {
            let _ = released.send(());
        });
        let (mut offering, asked) = asks();
        offering.release = Some(release);
        let strip = Strip::open("a".into(), 0, shared.clone(), offering).expect("a faixa");
        press_button(&strip, Admin::Quiet, Button::StopSharing);
        let wait = Duration::from_millis(600);
        assert_eq!(asked.recv_timeout(wait), Ok(Some(Change::Stop)));
        shared.lost();
        std::thread::sleep(wait);
        press_button(&strip, Admin::OutOfReach, Button::Release);
        assert!(was_released.recv_timeout(wait).is_ok());
        assert_eq!(shared.admin(), Admin::Releasing);
        drop(strip);
        let next = Strip::open("b".into(), 0, Shared::new(on_air(monitor)), asks().0);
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
        let (asks, asked) = asks();
        let target = Target::Monitor(monitor.0 as u64);
        let shared = Shared::new(on_air(target));
        let strip = Strip::open("a".into(), 0, shared.clone(), asks).expect("a faixa");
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

        let [other] = Program::open(100, 200);
        shared.set_on_air(on_air(other.target()));
        settle();
        assert!(visible(), "outra janela no ar: ela aparece para dizer");

        let cut_keys = [Key::CTRL, Key::ALT, Key::SHIFT, Key::plain(0x57)];
        let mut pc = Pc::new(target, 0);
        for key in cut_keys {
            pc.key(key, true);
        }
        for key in cut_keys.into_iter().rev() {
            pc.key(key, false);
        }
        assert_eq!(asked.recv_timeout(OPEN_IN), Ok(None), "o atalho corta com ela escondida");
    }

    /// A barra de quem só transmite: não usa o atalho do corte, some, volta com o mouse parado na
    /// beirada, e fecha quando a transmissão acaba.
    #[test]
    #[ignore = "mexe no mouse"]
    fn the_bar_shows_without_anyone_in_control() {
        let _one = ONE_STRIP.lock();
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let monitor = monitor.0 as u64;
        let screen = pixels(monitor_info(monitor).expect("o monitor").rcMonitor);
        let to = |x, y| unsafe { SetCursorPos(x, y) }.expect("o mouse");
        let center = screen.x + screen.width / 2;
        to(center, screen.y + screen.height / 2);

        let (buttons, asked) = asks();
        let target = Target::Monitor(monitor);
        let shared = Shared::new(on_air(target));
        let opening = Strip::start(None, 0, shared.clone(), buttons).expect("a barra");
        let window = opening.0.recv_timeout(OPEN_IN).expect("a barra").expect("a barra");
        let visible = || unsafe { IsWindowVisible(HWND(window as *mut _)) }.as_bool();
        settle();
        assert!(visible(), "abre à vista");
        // O atalho continua livre para a faixa do controle.
        let control = Strip::open("a".into(), 0, Shared::new(on_air(target)), asks().0);
        assert!(control.is_ok(), "{:?}", control.err());
        drop(control);

        press_in(window, false, Admin::Quiet, Button::StopSharing);
        assert_eq!(asked.recv_timeout(OPEN_IN), Ok(Some(Change::Stop)));

        std::thread::sleep(super::super::STRIP_FIRST);
        settle();
        assert!(!visible(), "some sozinha");
        to(screen.x, screen.y);
        std::thread::sleep(BAR_DWELL * 3);
        assert!(!visible(), "o canto é dos programas");
        to(center, screen.y);
        std::thread::sleep(BAR_DWELL * 3);
        assert!(visible(), "o mouse parou na beirada");

        shared.cut.store(true, std::sync::atomic::Ordering::SeqCst);
        settle();
        assert!(!unsafe { IsWindow(Some(HWND(window as *mut _))) }.as_bool(), "fechou");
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

        // Trocar para outra janela: só ela passa a valer.
        pc.aim(other.target());
        let area = other.area();
        let middle = inside_of(area, area.width / 2, area.height / 2);
        pc.uncover(middle);
        assert_eq!(pc.under(middle), Under::Other);
        click(&mut pc, Botao::Esquerdo, middle);
        assert_eq!(unsafe { GetForegroundWindow() }, other.0);
        assert!(!pc.is_shared(other.0, sibling.0));
    }
}
