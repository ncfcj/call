//! O ponto vermelho no ícone do Call na barra de tarefas do Windows (o overlay icon do
//! `ITaskbarList3`), aceso enquanto há mensagem privada não lida. Fora do Windows não faz nada.

use iced::Task;

/// Acende (`true`) ou apaga o ponto. Uma falha só deixa a barra como estava, e vai para o log.
pub fn set_dot<T: Send + 'static>(on: bool) -> Task<T> {
    iced::window::oldest()
        .and_then(move |id| iced::window::run(id, move |window| paint(window, on)))
        .discard()
}

#[cfg(windows)]
#[allow(unsafe_code, reason = "o ITaskbarList3 e o CreateIcon só existem como COM e Win32")]
fn paint(window: &dyn iced::window::Window, on: bool) {
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
    use windows::Win32::UI::WindowsAndMessaging::{CreateIcon, DestroyIcon, HICON};
    use windows::core::w;

    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
    let hwnd = HWND(win32.hwnd.get() as *mut _);
    // O winit já inicia o COM (OLE) na thread da janela, onde este callback roda.
    let done = unsafe {
        CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER).and_then(
            |list| {
                list.HrInit()?;
                if !on {
                    return list.SetOverlayIcon(hwnd, HICON::default(), None);
                }
                let (and, xor) = dot_bits();
                let icon = CreateIcon(None, DOT, DOT, 1, 32, and.as_ptr(), xor.as_ptr())?;
                // A barra guarda uma cópia do ícone.
                let set = list.SetOverlayIcon(hwnd, icon, w!("Mensagem não lida"));
                let _ = DestroyIcon(icon);
                set
            },
        )
    };
    if let Err(err) = done {
        log::warn!("barra de tarefas: não troquei o ponto ({err})");
    }
}

#[cfg(not(windows))]
fn paint(_: &dyn iced::window::Window, _: bool) {}

/// O lado do ícone do overlay, em pixels (o Windows pede 16x16).
#[cfg(any(windows, test))]
const DOT: i32 = 16;

/// As duas máscaras do `CreateIcon` para um círculo vermelho: a AND (1 bit, linhas de 2 bytes),
/// toda zerada porque a transparência vai no alfa, e a XOR em BGRA de 32 bits.
#[cfg(any(windows, test))]
fn dot_bits() -> (Vec<u8>, Vec<u8>) {
    let side = DOT as usize;
    let and = vec![0; side.div_ceil(16) * 2 * side];
    let center = (side as f32 - 1.0) / 2.0;
    let mut xor = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let inside = (x as f32 - center).hypot(y as f32 - center) <= center;
            // `theme::DANGER` (#F23F43), opaco dentro do círculo.
            xor.extend(if inside { [0x43, 0x3F, 0xF2, 0xFF] } else { [0; 4] });
        }
    }
    (and, xor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_is_a_filled_circle_with_a_clear_corner() {
        let (and, xor) = dot_bits();
        assert_eq!(and.len(), 32);
        assert_eq!(xor.len(), 16 * 16 * 4);
        let alpha = |x: usize, y: usize| xor[(y * 16 + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(8, 8), 0xFF);
    }
}
