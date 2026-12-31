//! O ponto vermelho com o número de mensagens privadas não lidas no ícone do Call na barra de
//! tarefas do Windows (o overlay icon do `ITaskbarList3`). Fora do Windows não faz nada.

use iced::Task;

/// Mostra o ponto com `count` não lidas, ou apaga com 0. Uma falha só deixa a barra como estava,
/// e vai para o log.
pub fn set_dot<T: Send + 'static>(count: usize) -> Task<T> {
    iced::window::oldest()
        .and_then(move |id| iced::window::run(id, move |window| paint(window, count)))
        .discard()
}

#[cfg(windows)]
#[allow(unsafe_code, reason = "o ITaskbarList3 e o CreateIcon só existem como COM e Win32")]
fn paint(window: &dyn iced::window::Window, count: usize) {
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIcon, DestroyIcon, HICON, IsWindowVisible, SM_CXSMICON,
    };
    use windows::core::w;

    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
    let hwnd = HWND(win32.hwnd.get() as *mut _);
    // Escondida, a janela não tem botão na barra: o ponto volta com ela.
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return;
    }
    // O winit já inicia o COM (OLE) na thread da janela, onde este callback roda.
    let done = unsafe {
        CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER).and_then(
            |list| {
                list.HrInit()?;
                if count == 0 {
                    return list.SetOverlayIcon(hwnd, HICON::default(), None);
                }
                // O ícone pequeno na escala da tela: desenhado já no tamanho, sem o Windows esticar.
                let side = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(hwnd)).max(16);
                let (and, xor) = dot_bits(side.cast_unsigned(), count);
                let icon = CreateIcon(None, side, side, 1, 32, and.as_ptr(), xor.as_ptr())?;
                // A barra guarda uma cópia do ícone.
                let set = list.SetOverlayIcon(hwnd, icon, w!("Mensagens não lidas"));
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
fn paint(_: &dyn iced::window::Window, _: usize) {}

/// O ponto em SVG: o círculo do `assets/dot.svg`, com o número em branco (acima de 9, "9+") se
/// houver um.
#[cfg(any(windows, test))]
fn dot_svg(count: Option<usize>) -> String {
    let Some(count) = count else { return include_str!("../assets/dot.svg").to_owned() };
    let (label, size) = if count > 9 { ("9+".to_owned(), 8) } else { (count.to_string(), 11) };
    let dot = include_str!("../assets/dot.svg").trim_end().trim_end_matches("</svg>");
    format!(
        "{dot}<text x=\"8\" y=\"8\" dy=\"0.35em\" text-anchor=\"middle\" \
         font-weight=\"bold\" font-size=\"{size}\" fill=\"#fff\">{label}</text></svg>"
    )
}

/// As duas máscaras do `CreateIcon` com o ponto em `side` pixels: a AND (1 bit, linhas de 2
/// bytes), zerada porque a transparência vai no alfa, e a XOR em BGRA de 32 bits.
#[cfg(any(windows, test))]
fn dot_bits(side: u32, count: usize) -> (Vec<u8>, Vec<u8>) {
    let mut xor = dot_pixels(side, Some(count));
    for pixel in xor.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let side = side as usize;
    (vec![0; side.div_ceil(16) * 2 * side], xor)
}

/// O ponto em `side` pixels, em RGBA.
#[cfg(any(windows, test))]
pub fn dot_pixels(side: u32, count: Option<usize>) -> Vec<u8> {
    svg_pixels(&dot_svg(count), side)
}

/// Um SVG quadrado do app em `side` pixels, em RGBA.
#[cfg(any(windows, test))]
pub fn svg_pixels(svg: &str, side: u32) -> Vec<u8> {
    use resvg::{tiny_skia, usvg};
    let mut options = usvg::Options::default();
    // A Noto Sans Bold só com os dígitos e o "+" (licença em `assets/digits-OFL.txt`), dentro do
    // executável: o número sai igual em qualquer máquina.
    options.fontdb_mut().load_font_data(include_bytes!("../assets/digits.ttf").to_vec());
    if let Some(family) = options.fontdb.faces().next().and_then(|f| f.families.first()) {
        options.font_family = family.0.clone();
    }
    let tree = usvg::Tree::from_str(svg, &options).expect("o SVG do app é válido");
    let mut pixmap = tiny_skia::Pixmap::new(side, side).expect("lado maior que zero");
    let scale = side as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_is_a_round_red_circle() {
        let (and, xor) = dot_bits(32, 1);
        assert_eq!(and.len(), 4 * 32);
        assert_eq!(xor.len(), 32 * 32 * 4);
        let pixel = |x: usize, y: usize| &xor[(y * 32 + x) * 4..][..4];
        assert_eq!(pixel(0, 0)[3], 0, "o canto fica transparente");
        assert_eq!(pixel(8, 8), [0x43, 0x3F, 0xF2, 0xFF], "o círculo é o vermelho do tema");
        // A borda é suavizada, não um degrau de pixel cheio.
        assert!(xor.chunks(4).any(|p| (1..255).contains(&p[3])));
    }

    #[test]
    fn the_dot_shows_the_count_up_to_nine() {
        assert!(dot_svg(Some(3)).starts_with("<svg"));
        assert!(dot_svg(Some(3)).ends_with(">3</text></svg>"));
        assert!(dot_svg(Some(12)).ends_with(">9+</text></svg>"));
        // A fonte embutida desenha o número em branco por cima do vermelho.
        assert!(dot_bits(32, 3).1.chunks(4).any(|p| p == [0xFF, 0xFF, 0xFF, 0xFF]));
    }
}
