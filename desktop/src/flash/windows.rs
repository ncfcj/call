//! As duas janelas da flashbang no Windows: a imagem e, por cima dela, o branco. Cada uma só muda a
//! própria transparência, e quem mistura é o compositor do Windows, na placa de vídeo.
#![allow(unsafe_code, reason = "cobrir a tela toda, por cima dos outros programas, só no Win32")]

use std::{ffi::c_void, time::Instant};

use image::{DynamicImage, imageops::FilterType};
use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
            CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
            GetMonitorInfoW, GetStockObject, HBITMAP, HBRUSH, HDC, HGDIOBJ, HMONITOR,
            MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
            MonitorFromWindow, SelectObject, WHITE_BRUSH,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_STYLE,
                GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowLongW,
                GetWindowRect, GetWindowThreadProcessId, LWA_ALPHA, MSG, PM_REMOVE, PeekMessageW,
                RegisterClassExW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
                SM_YVIRTUALSCREEN, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SetLayeredWindowAttributes, SetWindowPos, ShowWindow, ULW_ALPHA,
                UpdateLayeredWindow, WNDCLASSEXW, WS_CAPTION, WS_EX_LAYERED, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{fit, frame};

const CLASS: PCWSTR = w!("CallFlashbang");
/// Uns 60 quadros por segundo.
const STEP: std::time::Duration = std::time::Duration::from_millis(16);

/// Mostra tudo e só volta no fim. Chame de uma thread só para isto.
pub fn show(image: &DynamicImage) -> Result<()> {
    // Pixels de verdade em cada monitor, qualquer que seja a escala. Vale só nesta thread.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let instance: HINSTANCE = unsafe { GetModuleHandleW(None) }?.into();
    let class = WNDCLASSEXW {
        cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(0),
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hbrBackground: HBRUSH(unsafe { GetStockObject(WHITE_BRUSH) }.0),
        lpszClassName: CLASS,
        ..WNDCLASSEXW::default()
    };
    // Da segunda vez em diante a classe já existe, e o erro não importa: sem ela, a janela falha.
    unsafe { RegisterClassExW(&raw const class) };

    // Tudo que demora (abrir e redimensionar) fica pronto antes do clarão.
    let screen = monitor();
    let room = (extent(screen.left, screen.right), extent(screen.top, screen.bottom));
    let size = fit((image.width(), image.height()), room);
    let picture =
        Picture::new(&image.resize_exact(size.0, size.1, FilterType::Triangle).into_rgba8())?;
    let at = POINT {
        x: screen.left + (screen.right - screen.left - picture.size.cx) / 2,
        y: screen.top + (screen.bottom - screen.top - picture.size.cy) / 2,
    };

    let desk = unsafe {
        RECT {
            left: GetSystemMetrics(SM_XVIRTUALSCREEN),
            top: GetSystemMetrics(SM_YVIRTUALSCREEN),
            right: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    };
    let white = Window::new(instance, desk.left, desk.top, desk.right, desk.bottom)?;
    let below = Window::new(instance, at.x, at.y, picture.size.cx, picture.size.cy)?;

    white.alpha(255)?;
    white.reveal();
    picture.draw(&below, at, 255)?;
    // Logo abaixo do branco, e as duas acima dos outros programas.
    let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
    unsafe { SetWindowPos(below.0, Some(white.0), 0, 0, 0, 0, flags) }?;
    below.reveal();

    let start = Instant::now();
    let mut last = frame(std::time::Duration::ZERO);
    while let Some(now) = frame(start.elapsed()) {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&raw const msg) };
        }
        if last.is_none_or(|l| l.white != now.white) {
            white.alpha(now.white)?;
        }
        if last.is_none_or(|l| l.image != now.image) {
            picture.draw(&below, at, now.image)?;
        }
        last = Some(now);
        std::thread::sleep(STEP);
    }
    Ok(())
}

/// A pessoa está num jogo em tela cheia, exclusiva ou sem borda? Na dúvida, não: o clarão aparece.
pub fn in_game() -> bool {
    exclusive() || borderless()
}

/// Um programa está em tela cheia exclusiva?
fn exclusive() -> bool {
    let state = unsafe { SHQueryUserNotificationState() };
    state.is_ok_and(|state| state == QUNS_RUNNING_D3D_FULL_SCREEN)
}

/// A janela em uso é de outro programa e cobre o monitor inteiro? O Windows não diz se ela é de um
/// jogo: um vídeo em tela cheia também conta.
fn borderless() -> bool {
    // Pixels de verdade, para comparar a janela com o monitor. Vale só nesta thread.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let window = unsafe { GetForegroundWindow() };
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    // Assistir a uma tela em tela cheia no próprio Call não segura o clarão.
    process != 0 && process != std::process::id() && !is_desktop(window) && fills_monitor(window)
}

/// A área de trabalho também é uma janela sem borda do tamanho do monitor.
fn is_desktop(window: HWND) -> bool {
    let mut name = [0; 32];
    let len = usize::try_from(unsafe { GetClassNameW(window, &mut name) }).unwrap_or(0);
    matches!(String::from_utf16_lossy(&name[..len]).as_str(), "Progman" | "WorkerW")
}

/// Sem barra de título e cobrindo o monitor. Uma janela comum maximizada também o cobre onde não há
/// barra de tarefas, mas tem a barra de título.
fn fills_monitor(window: HWND) -> bool {
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) }.cast_unsigned();
    let mut rect = RECT::default();
    if style & WS_CAPTION.0 == WS_CAPTION.0
        || unsafe { GetWindowRect(window, &raw mut rect) }.is_err()
    {
        return false;
    }
    let screen = area(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) });
    rect.left <= screen.left
        && rect.top <= screen.top
        && rect.right >= screen.right
        && rect.bottom >= screen.bottom
}

/// O monitor em que a pessoa está com o mouse.
fn monitor() -> RECT {
    let mut mouse = POINT::default();
    // Sem o mouse (a tela bloqueada, por exemplo), fica no 0, 0: o monitor principal.
    let _ = unsafe { GetCursorPos(&raw mut mouse) };
    area(unsafe { MonitorFromPoint(mouse, MONITOR_DEFAULTTOPRIMARY) })
}

fn area(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(0),
        ..MONITORINFO::default()
    };
    let _ = unsafe { GetMonitorInfoW(monitor, &raw mut info) };
    info.rcMonitor
}

fn extent(from: i32, to: i32) -> u32 {
    u32::try_from(to - from).unwrap_or(0).max(1)
}

extern "system" fn window_proc(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(window, msg, wp, lp) }
}

/// Uma janela sem borda, por cima de tudo, que não pega foco, clique nem lugar na barra de
/// tarefas. Largar fecha.
struct Window(HWND);

impl Window {
    fn new(instance: HINSTANCE, x: i32, y: i32, width: i32, height: i32) -> Result<Self> {
        let style =
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let window = unsafe {
            CreateWindowExW(
                style,
                CLASS,
                w!(""),
                WS_POPUP,
                x,
                y,
                width,
                height,
                None,
                None,
                Some(instance),
                None,
            )
        }?;
        Ok(Self(window))
    }

    fn alpha(&self, alpha: u8) -> Result<()> {
        unsafe { SetLayeredWindowAttributes(self.0, COLORREF(0), alpha, LWA_ALPHA) }
    }

    fn reveal(&self) {
        let _ = unsafe { ShowWindow(self.0, SW_SHOWNOACTIVATE) };
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// A imagem num bitmap do GDI, com a transparência dela.
struct Picture {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    size: SIZE,
}

impl Picture {
    fn new(image: &image::RgbaImage) -> Result<Self> {
        let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        let size = SIZE { cx: side(image.width()), cy: side(image.height()) };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
                biWidth: size.cx,
                // Negativa: a primeira linha é a de cima.
                biHeight: -size.cy,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = unsafe {
            CreateDIBSection(None, &raw const info, DIB_RGB_COLORS, &raw mut bits, None, 0)
        }?;
        // SAFETY: a seção tem largura × altura × 4 bytes, sem sobra no fim da linha (32 bits por
        // pixel), e vive até o `Drop`.
        let out =
            unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), image.as_raw().len()) };
        for (to, from) in out.as_chunks_mut::<4>().0.iter_mut().zip(image.pixels()) {
            let [r, g, b, a] = from.0;
            // O Windows quer BGRA com a cor já multiplicada pela transparência.
            let times = |c: u8| u8::try_from(u16::from(c) * u16::from(a) / 255).unwrap_or(255);
            *to = [times(b), times(g), times(r), a];
        }
        let dc = unsafe { CreateCompatibleDC(None) };
        let old = unsafe { SelectObject(dc, bitmap.into()) };
        Ok(Self { dc, bitmap, old, size })
    }

    /// Põe a imagem na janela, com esta opacidade.
    fn draw(&self, window: &Window, at: POINT, alpha: u8) -> Result<()> {
        let origin = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: u8::try_from(AC_SRC_OVER).unwrap_or(0),
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: u8::try_from(AC_SRC_ALPHA).unwrap_or(1),
        };
        unsafe {
            UpdateLayeredWindow(
                window.0,
                None,
                Some(&raw const at),
                Some(&raw const self.size),
                Some(self.dc),
                Some(&raw const origin),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use image::{Rgba, RgbaImage};
    use windows::Win32::{
        Graphics::Gdi::{GetDC, GetPixel, ReleaseDC},
        UI::WindowsAndMessaging::{GetShellWindow, WINDOW_STYLE, WS_OVERLAPPEDWINDOW},
    };

    use super::*;

    /// A cor no centro da tela, como a pessoa vê (R, G, B).
    fn center() -> [u8; 3] {
        let screen = monitor();
        let (x, y) =
            (i32::midpoint(screen.left, screen.right), i32::midpoint(screen.top, screen.bottom));
        let color = unsafe {
            let dc = GetDC(None);
            let color = GetPixel(dc, x, y);
            ReleaseDC(None, dc);
            color
        };
        let [r, g, b, _] = color.0.to_le_bytes();
        [r, g, b]
    }

    /// Precisa de uma tela de verdade e leva 8 s:
    /// `cargo test -p call-desktop flash -- --ignored`.
    #[test]
    #[ignore = "abre a flashbang na tela"]
    fn the_screen_goes_white_and_then_shows_the_image() {
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        assert!(!in_game(), "nenhum jogo aberto aqui");
        let before = center();
        let image = RgbaImage::from_pixel(400, 300, Rgba([200, 30, 90, 255]));
        let thread = std::thread::spawn(move || show(&image.into()));
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(center(), [255, 255, 255], "o clarão");
        std::thread::sleep(Duration::from_millis(4300));
        assert_eq!(center(), [200, 30, 90], "a imagem");
        thread.join().unwrap().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(center(), before, "tudo volta ao que era");
    }

    #[test]
    fn only_a_window_without_title_over_the_whole_monitor_is_a_borderless_game() {
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let screen = area(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) });
        let (width, height) = (screen.right - screen.left, screen.bottom - screen.top);
        let fills = |style: WINDOW_STYLE, width, height| {
            let (x, y, ex) = (screen.left, screen.top, WS_EX_TOOLWINDOW);
            let (class, title) = (w!("STATIC"), w!(""));
            let window = unsafe {
                CreateWindowExW(
                    ex, class, title, style, x, y, width, height, None, None, None, None,
                )
            };
            fills_monitor(Window(window.unwrap()).0)
        };
        assert!(fills(WS_POPUP, width, height), "jogo sem borda");
        assert!(!fills(WS_POPUP, width, height - 1), "sobra uma linha da tela");
        assert!(!fills(WS_POPUP, width - 1, height), "sobra uma coluna da tela");
        assert!(!fills(WS_OVERLAPPEDWINDOW, width, height), "janela comum maximizada");
    }

    /// Outro programa, sem borda e do tamanho da tela, como um jogo.
    #[test]
    #[ignore = "abre uma janela na tela toda"]
    fn a_borderless_game_holds_the_flash_until_it_leaves() {
        let desktop = unsafe { GetShellWindow() };
        assert!(desktop.is_invalid() || is_desktop(desktop), "a área de trabalho não é jogo");
        let wait = |wanted: bool| {
            let end = Instant::now() + Duration::from_secs(30);
            while in_game() != wanted && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(200));
            }
            in_game() == wanted
        };
        assert!(wait(false), "nenhum jogo aberto aqui");
        let script = "Add-Type -AssemblyName System.Windows.Forms; \
            $f = New-Object Windows.Forms.Form; $f.FormBorderStyle = 'None'; \
            $f.WindowState = 'Maximized'; $f.TopMost = $true; \
            $f.Add_Shown({ $f.Activate() }); [void]$f.ShowDialog()";
        let mut game = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .spawn()
            .unwrap();
        let held = wait(true);
        game.kill().unwrap();
        game.wait().unwrap();
        assert!(held, "com o jogo na frente, segura");
        assert!(wait(false), "o jogo saiu: solta");
    }
}
