//! As mesmas cores da web (`web/style.css`). O visual muda depois do MVP.

use iced::{Color, Theme, color, theme::Palette, widget::button};

/// `--bg-0`: barra de servidores e painel do usuário.
pub const SURFACE_DARK: Color = color!(0x1e1f22);
/// `--bg-1`: cartões e lista de membros.
pub const SURFACE_CARD: Color = color!(0x2b2d31);
/// Menus e listas que abrem por cima: mais escuros que tudo atrás deles.
pub const SURFACE_FLOAT: Color = color!(0x111214);
/// O aviso curto (ex.: convite copiado): verde claro com o texto verde escuro.
pub const TOAST_BG: Color = color!(0xc6f0d4);
pub const TOAST_TEXT: Color = color!(0x0d3b20);
/// `--bg-3`: a bolinha de quem está na voz.
pub const SURFACE_HIGH: Color = color!(0x383a40);
pub const MUTED: Color = color!(0x949ba4);
pub const ONLINE: Color = color!(0x23a55a);
/// O "Ligar" nos menus: verde claro, para se destacar das outras opções.
pub const CALL: Color = color!(0x57d68d);
pub const DANGER: Color = color!(0xf23f43);
/// Fundo da faixa de aviso.
pub const DANGER_BG: Color = color!(0x5c1d1f);
/// Embaixo da coluna: o painel de voz (verde bem escuro) e o seu painel, cada um com o seu tom,
/// separados por uma linha, e a barra de servidores separada da coluna também.
pub const PANEL_VOICE: Color = color!(0x1d2721);
pub const PANEL_USER: Color = color!(0x232428);
pub const DIVIDER: Color = color!(0x3f4147);
/// A dica do mouse: mais escura que tudo, com borda, para não se confundir com o fundo.
pub const TOOLTIP: Color = color!(0x111214);

/// Os botões com o texto branco, como no Discord (os do iced escurecem o texto no cinza e no
/// vermelho).
pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    white(button::secondary(theme, status))
}

pub fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    white(button::danger(theme, status))
}

pub fn success_button(theme: &Theme, status: button::Status) -> button::Style {
    white(button::success(theme, status))
}

fn white(mut style: button::Style) -> button::Style {
    style.text_color = Color { a: style.text_color.a, ..Color::WHITE };
    style
}

pub fn theme() -> Theme {
    Theme::custom(
        "Call",
        Palette {
            background: color!(0x313338),
            text: color!(0xdbdee1),
            primary: color!(0x5865f2),
            success: ONLINE,
            warning: color!(0xf0b232),
            danger: DANGER,
        },
    )
}
