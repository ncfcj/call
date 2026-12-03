//! As mesmas cores da web (`web/style.css`). O visual muda depois do MVP.

use iced::{Color, Theme, color, theme::Palette};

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
