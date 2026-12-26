//! As cores e os estilos do app. O visual muda depois do MVP.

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
/// O texto atenuado: passa de 4,5:1 no fundo do chat e no realce (`SURFACE_HIGH`), até no selo
/// de 11px.
pub const MUTED: Color = color!(0xa3a9b2);
pub const ONLINE: Color = color!(0x23a55a);
/// O "Ligar" nos menus: verde claro, para se destacar das outras opções.
pub const CALL: Color = color!(0x57d68d);
/// O vermelho das bolinhas e bordas. Em texto e ícone, use `DANGER_TEXT`; com texto branco por
/// cima, `DANGER_FILL`.
pub const DANGER: Color = color!(0xf23f43);
/// O vermelho de texto e ícone (avisos, itens perigosos): passa de 4,5:1 em toda superfície. O
/// mesmo `dangerText` do Android.
pub const DANGER_TEXT: Color = color!(0xff8a8c);
/// O ícone e o texto de quem está ausente.
pub const AWAY: Color = color!(0xf0b232);
/// O fundo dos botões e selos vermelhos com texto branco: 4,5:1 ou mais com o branco.
pub const DANGER_FILL: Color = color!(0xd22d39);
const DANGER_FILL_HOVER: Color = color!(0xb8262f);
/// O fundo dos botões verdes com texto branco (ex.: "Entrar na chamada"). O `ONLINE` das
/// bolinhas fica mais claro, porque não leva texto.
pub const SUCCESS_FILL: Color = color!(0x1a7f45);
const SUCCESS_FILL_HOVER: Color = color!(0x166d3b);
/// O fundo dos botões cinza. O do iced (`#878b94`) é claro demais para o texto branco: 3,4:1.
const SECONDARY_FILL: Color = color!(0x4e5058);
const SECONDARY_FILL_HOVER: Color = color!(0x5f626b);
/// O texto e os ícones sobre um fundo cheio (botões verde, vermelho e cinza).
pub const TEXT_ON_FILL: Color = Color::WHITE;
/// Fundo da faixa de aviso.
pub const DANGER_BG: Color = color!(0x5c1d1f);
/// Embaixo da coluna: o painel de voz (verde bem escuro) e o seu painel, cada um com o seu tom,
/// separados por uma linha, e a barra de servidores separada da coluna também.
pub const PANEL_VOICE: Color = color!(0x1d2721);
pub const PANEL_USER: Color = color!(0x232428);
pub const DIVIDER: Color = color!(0x3f4147);
/// A dica do mouse: mais escura que tudo, com borda, para não se confundir com o fundo.
pub const TOOLTIP: Color = color!(0x111214);

/// Os botões com o texto branco (os do iced escurecem o texto no cinza e no vermelho).
pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    filled(button::secondary(theme, status), status, SECONDARY_FILL, SECONDARY_FILL_HOVER)
}

pub fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    filled(button::danger(theme, status), status, DANGER_FILL, DANGER_FILL_HOVER)
}

pub fn success_button(theme: &Theme, status: button::Status) -> button::Style {
    filled(button::success(theme, status), status, SUCCESS_FILL, SUCCESS_FILL_HOVER)
}

/// Troca o fundo do botão do iced, claro demais para o texto branco, por um tom que passa no
/// contraste, com outro para o mouse em cima.
fn filled(
    style: button::Style,
    status: button::Status,
    base: Color,
    hover: Color,
) -> button::Style {
    let background = match status {
        button::Status::Hovered => hover,
        button::Status::Disabled => base.scale_alpha(0.5),
        button::Status::Active | button::Status::Pressed => base,
    };
    white(button::Style { background: Some(background.into()), ..style })
}

fn white(mut style: button::Style) -> button::Style {
    style.text_color = Color { a: style.text_color.a, ..TEXT_ON_FILL };
    style
}

/// O fundo do chat.
pub const BACKGROUND: Color = color!(0x313338);
/// O texto na cor cheia.
pub const TEXT: Color = color!(0xdbdee1);

pub fn theme() -> Theme {
    Theme::custom(
        "Call",
        Palette {
            background: BACKGROUND,
            text: TEXT,
            primary: color!(0x5865f2),
            success: ONLINE,
            warning: AWAY,
            // O `text::danger` do iced usa esta cor; os botões vermelhos têm o fundo próprio.
            danger: DANGER_TEXT,
        },
    )
}

/// O contraste entre duas cores opacas, pela fórmula do WCAG 2 (de 1 a 21). Por ora só os testes
/// usam; a `aparencia` vai usar para conferir os temas editados.
#[cfg(test)]
fn contrast(a: Color, b: Color) -> f32 {
    fn channel(c: f32) -> f32 {
        if c <= 0.039_28 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }
    fn luminance(c: Color) -> f32 {
        0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    }
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Texto normal: 4,5:1 (WCAG AA). Ícones e partes de controle: 3:1.
    const TEXT_MIN: f32 = 4.5;

    #[test]
    fn contrast_formula_matches_known_pairs() {
        assert!((contrast(Color::WHITE, Color::BLACK) - 21.0).abs() < 0.01);
        assert!((contrast(TEXT, TEXT) - 1.0).abs() < 0.001);
        // O verde antigo dos botões reprovava: 3,18:1 com o branco.
        assert!((contrast(TEXT_ON_FILL, color!(0x23a55a)) - 3.18).abs() < 0.01);
    }

    #[test]
    fn text_passes_on_filled_buttons() {
        type Style = fn(&Theme, button::Status) -> button::Style;
        let styles: [(&str, Style); 3] =
            [("verde", success_button), ("vermelho", danger_button), ("cinza", secondary_button)];
        for (name, style) in styles {
            for status in [button::Status::Active, button::Status::Hovered, button::Status::Pressed]
            {
                let button::Style { background, text_color, .. } = style(&theme(), status);
                let Some(iced::Background::Color(fill)) = background else {
                    panic!("botão {name} sem fundo liso")
                };
                let ratio = contrast(text_color, fill);
                assert!(ratio >= TEXT_MIN, "texto no botão {name} ({status:?}): {ratio:.2}:1");
            }
        }
    }

    #[test]
    fn text_passes_on_every_surface() {
        let surfaces = [
            ("fundo do chat", BACKGROUND),
            ("cartão", SURFACE_CARD),
            ("realce", SURFACE_HIGH),
            ("barra escura", SURFACE_DARK),
            ("menu", SURFACE_FLOAT),
            ("painel de voz", PANEL_VOICE),
            ("seu painel", PANEL_USER),
        ];
        for (color_name, color) in [
            ("texto", TEXT),
            ("atenuado", MUTED),
            ("ausente", AWAY),
            ("vermelho", DANGER_TEXT),
            ("vermelho do iced", theme().palette().danger),
        ] {
            for (surface_name, surface) in surfaces {
                let ratio = contrast(color, surface);
                assert!(ratio >= TEXT_MIN, "{color_name} sobre {surface_name}: {ratio:.2}:1");
            }
        }
        assert!(contrast(TOAST_TEXT, TOAST_BG) >= TEXT_MIN);
    }
}
