//! As cores, as fontes e os estilos do app. Cada cor é um papel com um valor no tema escuro e
//! outro no claro; as medidas estão em `.claude/skills/visual-e-usabilidade`.

use std::{
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use iced::{
    Border, Color, Font, Theme, color,
    font::Weight,
    theme::{Palette, palette::Extended, palette::Pair},
    widget::{button, scrollable, toggler},
};

/// O tema escolhido em Configurações > Aparência.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    #[default]
    Dark,
    Light,
}

/// Quantas cores os avatares revezam.
const PEOPLE: usize = 8;

/// As cores de um tema, pelo papel.
pub struct Colors {
    /// O miolo da janela.
    pub background: Color,
    /// A lista da esquerda, os blocos da sala e os diálogos.
    pub panel: Color,
    /// Botões neutros, campos e a linha escolhida.
    pub raised: Color,
    /// O mouse em cima do que já é `raised`.
    pub high: Color,
    /// Menus, dicas e a faixa do nome sobre um bloco.
    pub float: Color,
    pub divider: Color,
    /// A borda que mostra onde é o campo: 3:1.
    pub field_border: Color,
    pub text: Color,
    pub muted: Color,
    /// A ação principal da tela, com `on_accent` por cima.
    pub accent: Color,
    accent_hover: Color,
    pub on_accent: Color,
    /// O destaque em texto e no contorno do foco.
    pub accent_text: Color,
    /// Só para voz: quem está falando e o medidor do microfone.
    pub speaking: Color,
    /// O vermelho de texto, ícone e contorno.
    pub danger: Color,
    /// O fundo vermelho, com `on_danger` por cima.
    pub danger_fill: Color,
    danger_hover: Color,
    pub on_danger: Color,
    /// Ausente e os problemas de conexão.
    pub warning: Color,
    /// O fundo do avatar de cada pessoa, com texto branco.
    people: [Color; PEOPLE],
}

const PEOPLE_COLORS: [Color; PEOPLE] = [
    color!(0xa45859),
    color!(0x9c622f),
    color!(0x7a7424),
    color!(0x3f7f4f),
    color!(0x017f7f),
    color!(0x2f77a4),
    color!(0x6c68a9),
    color!(0x925b8d),
];

/// Grafite e brasa.
static DARK: Colors = Colors {
    background: color!(0x171513),
    panel: color!(0x1f1c19),
    raised: color!(0x2a2622),
    high: color!(0x36302b),
    float: color!(0x0e0a08),
    divider: color!(0x46413e),
    field_border: color!(0x787069),
    text: color!(0xede6dc),
    muted: color!(0xa89f94),
    accent: color!(0xe8743b),
    accent_hover: color!(0xf08650),
    on_accent: color!(0x1a0f08),
    accent_text: color!(0xed7940),
    speaking: color!(0x6fe79f),
    danger: color!(0xff688d),
    danger_fill: color!(0xc53760),
    danger_hover: color!(0xad2e53),
    on_danger: color!(0xfdf9f9),
    warning: color!(0xe7bf57),
    people: PEOPLE_COLORS,
};

/// Névoa e brasa.
static LIGHT: Colors = Colors {
    background: color!(0xf1f4f5),
    panel: color!(0xe7eaeb),
    raised: color!(0xdcdedf),
    high: color!(0xcfd1d2),
    float: color!(0xfbfcfc),
    divider: color!(0xbbbebf),
    field_border: color!(0x797d7d),
    text: color!(0x191b1c),
    muted: color!(0x555959),
    accent: color!(0xba4f1f),
    accent_hover: color!(0xa34517),
    on_accent: color!(0xfdf9f8),
    accent_text: color!(0x9b3700),
    speaking: color!(0x05844b),
    danger: color!(0x9c113f),
    danger_fill: color!(0xc6375c),
    danger_hover: color!(0xad2e4f),
    on_danger: color!(0xfdf9f9),
    warning: color!(0x6f5503),
    people: PEOPLE_COLORS,
};

/// Global porque os estilos do iced são funções soltas, sem acesso ao estado do app. Só a escolha
/// da pessoa muda.
static IS_LIGHT: AtomicBool = AtomicBool::new(false);

pub fn set_look(look: Look) {
    IS_LIGHT.store(look == Look::Light, Ordering::Relaxed);
}

/// As cores do tema escolhido.
pub fn c() -> &'static Colors {
    if IS_LIGHT.load(Ordering::Relaxed) { &LIGHT } else { &DARK }
}

/// A cor do avatar de uma pessoa: a mesma em toda tela e em todo computador.
pub fn person(id: proto::UserId) -> Color {
    c().people[usize::from(id.0.as_bytes()[15]) % PEOPLE]
}

/// O raio dos cantos: o que é pequeno, os controles e os cartões.
pub const RADIUS_SMALL: f32 = 4.0;
pub const RADIUS: f32 = 8.0;
pub const RADIUS_BIG: f32 = 12.0;

/// Quanto o mouse espera parado até a dica aparecer.
pub const TIP_DELAY: Duration = Duration::from_millis(500);

/// O tamanho do texto da interface.
pub const TEXT_SIZE: f32 = 14.0;

/// As fontes embutidas; as licenças estão ao lado delas em `assets`.
///
/// Um arquivo por peso: com a fonte variável, o iced não acha o negrito e cai na do sistema.
pub const FONT_FILES: [&[u8]; 3] = [
    include_bytes!("../assets/atkinson-regular.ttf"),
    include_bytes!("../assets/atkinson-semibold.ttf"),
    include_bytes!("../assets/bricolage-bold.ttf"),
];

/// O texto do app: distingue bem I, l e 1.
pub const BODY: Font = Font::with_name("Atkinson Hyperlegible Next");
pub const BOLD: Font = Font { weight: Weight::Semibold, ..BODY };
/// Os títulos.
pub const TITLE: Font = Font { weight: Weight::Bold, ..Font::with_name("Bricolage Grotesque") };

fn filled(status: button::Status, base: Color, hover: Color, text: Color) -> button::Style {
    let (background, text_color) = match status {
        button::Status::Hovered => (hover, text),
        button::Status::Disabled => (base.scale_alpha(0.4), text.scale_alpha(0.6)),
        button::Status::Active | button::Status::Pressed => (base, text),
    };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: Border::default().rounded(RADIUS),
        ..button::Style::default()
    }
}

/// A ação principal: uma por tela.
pub fn primary_button(_: &Theme, status: button::Status) -> button::Style {
    filled(status, c().accent, c().accent_hover, c().on_accent)
}

pub fn secondary_button(_: &Theme, status: button::Status) -> button::Style {
    filled(status, c().raised, c().high, c().text)
}

pub fn danger_button(_: &Theme, status: button::Status) -> button::Style {
    filled(status, c().danger_fill, c().danger_hover, c().on_danger)
}

/// Um botão ligado (transmitindo, com a câmera no ar): o contrário das cores do neutro.
pub fn on_button(_: &Theme, status: button::Status) -> button::Style {
    filled(status, c().text, c().muted, c().background)
}

/// Mudo ou sem som: só o contorno vermelho, para não competir com o "Sair", que é cheio.
pub fn off_button(_: &Theme, status: button::Status) -> button::Style {
    button::Style {
        border: Border { color: c().danger, width: 1.5, radius: RADIUS.into() },
        ..filled(status, Color::TRANSPARENT, c().raised, c().danger)
    }
}

/// Sem fundo até o mouse passar: as ações do cabeçalho e os itens de menu.
pub fn ghost_button(_: &Theme, status: button::Status) -> button::Style {
    filled(status, Color::TRANSPARENT, c().raised, c().text)
}

/// O interruptor: ligado, cheio na cor de destaque; desligado, só o contorno.
pub fn switch(_: &Theme, status: toggler::Status) -> toggler::Style {
    let on = match status {
        toggler::Status::Active { is_toggled }
        | toggler::Status::Hovered { is_toggled }
        | toggler::Status::Disabled { is_toggled } => is_toggled,
    };
    let faded = if matches!(status, toggler::Status::Disabled { .. }) { 0.5 } else { 1.0 };
    let (background, border, foreground) = if on {
        (c().accent, c().accent, c().on_accent)
    } else {
        (Color::TRANSPARENT, c().field_border, c().muted)
    };
    toggler::Style {
        background: background.scale_alpha(faded).into(),
        background_border_width: 1.5,
        background_border_color: border.scale_alpha(faded),
        foreground: foreground.scale_alpha(faded).into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: None,
        border_radius: None,
        padding_ratio: 0.15,
    }
}

pub fn theme() -> Theme {
    static THEMES: LazyLock<[Theme; 2]> = LazyLock::new(|| [build(&DARK), build(&LIGHT)]);
    THEMES[usize::from(IS_LIGHT.load(Ordering::Relaxed))].clone()
}

fn build(colors: &'static Colors) -> Theme {
    let palette = Palette {
        background: colors.background,
        text: colors.text,
        primary: colors.accent,
        success: colors.speaking,
        warning: colors.warning,
        danger: colors.danger,
    };
    // O iced escolhe sozinho a cor do texto sobre o destaque, e no mouse em cima ela reprova no
    // contraste (3,95:1). Caixas, rádios e barras de rolagem usam estes tons.
    Theme::custom_with_fn("Call", palette, |palette| {
        let mut all = Extended::generate(palette);
        let pair = |color, text| Pair { color, text };
        all.primary.base = pair(colors.accent, colors.on_accent);
        all.primary.strong = pair(colors.accent_hover, colors.on_accent);
        all.primary.weak = pair(colors.high, colors.text);
        all.background.weakest = pair(colors.background, colors.text);
        all.background.weaker = pair(colors.panel, colors.text);
        all.background.weak = pair(colors.raised, colors.text);
        all.background.strong = pair(colors.field_border, colors.text);
        all.background.strongest = pair(colors.field_border, colors.text);
        all.secondary.base = pair(colors.muted, colors.background);
        all
    })
}

/// O contraste entre duas cores opacas, pela fórmula do WCAG 2 (de 1 a 21).
/// A barra de rolagem: sem trilho, e mais forte com o mouse em cima.
pub fn scroll_style(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let active = !matches!(
        status,
        scrollable::Status::Active { .. }
            | scrollable::Status::Hovered {
                is_vertical_scrollbar_hovered: false,
                is_horizontal_scrollbar_hovered: false,
                ..
            }
    );
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: c().muted.scale_alpha(if active { 0.8 } else { 0.35 }).into(),
            border: Border::default().rounded(3),
        },
    };
    scrollable::Style {
        vertical_rail: rail,
        horizontal_rail: rail,
        ..scrollable::default(theme, status)
    }
}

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

    /// Texto normal (WCAG AA).
    const TEXT_MIN: f32 = 4.5;
    /// Ícones e bordas que mostram onde é o controle.
    const SHAPE_MIN: f32 = 3.0;

    const THEMES: [(&str, &Colors); 2] = [("escuro", &DARK), ("claro", &LIGHT)];

    fn assert_pairs(min: f32, pairs: &[(&str, Color, Color)], theme: &str) {
        for (name, front, back) in pairs {
            let ratio = contrast(*front, *back);
            assert!(ratio >= min, "{theme}: {name}: {ratio:.2}:1");
        }
    }

    #[test]
    fn contrast_formula_matches_known_pairs() {
        assert!((contrast(Color::WHITE, Color::BLACK) - 21.0).abs() < 0.01);
        assert!((contrast(DARK.text, DARK.text) - 1.0).abs() < 0.001);
        // O verde antigo dos botões reprovava: 3,18:1 com o branco.
        assert!((contrast(Color::WHITE, color!(0x23a55a)) - 3.18).abs() < 0.01);
    }

    #[test]
    fn text_passes_on_filled_buttons() {
        for (theme, c) in THEMES {
            assert_pairs(
                TEXT_MIN,
                &[
                    ("destaque", c.on_accent, c.accent),
                    ("destaque com o mouse", c.on_accent, c.accent_hover),
                    ("vermelho", c.on_danger, c.danger_fill),
                    ("vermelho com o mouse", c.on_danger, c.danger_hover),
                    ("ligado", c.background, c.text),
                    ("ligado com o mouse", c.background, c.muted),
                ],
                theme,
            );
            for person in c.people {
                assert_pairs(TEXT_MIN, &[("avatar", Color::WHITE, person)], theme);
            }
        }
    }

    #[test]
    fn text_passes_on_every_surface() {
        for (theme, c) in THEMES {
            for surface in [c.background, c.panel, c.raised, c.float] {
                assert_pairs(
                    TEXT_MIN,
                    &[
                        ("texto", c.text, surface),
                        ("atenuado", c.muted, surface),
                        ("ausente", c.warning, surface),
                        ("vermelho", c.danger, surface),
                    ],
                    theme,
                );
            }
            assert_pairs(TEXT_MIN, &[("texto no realce", c.text, c.high)], theme);
            for surface in [c.background, c.panel] {
                assert_pairs(TEXT_MIN, &[("texto de destaque", c.accent_text, surface)], theme);
            }
        }
    }

    #[test]
    fn shapes_pass_on_the_surfaces_they_use() {
        for (theme, c) in THEMES {
            for surface in [c.background, c.panel] {
                assert_pairs(
                    SHAPE_MIN,
                    &[
                        ("borda do campo", c.field_border, surface),
                        ("foco", c.accent_text, surface),
                        ("quem fala", c.speaking, surface),
                        ("interruptor ligado", c.accent, surface),
                    ],
                    theme,
                );
            }
        }
    }

    #[test]
    fn the_iced_widgets_keep_readable_text_on_the_accent() {
        for (theme, c) in THEMES {
            let all = build(if theme == "escuro" { &DARK } else { &LIGHT });
            let primary = all.extended_palette().primary;
            assert_pairs(
                TEXT_MIN,
                &[
                    ("base", primary.base.text, primary.base.color),
                    ("com o mouse", primary.strong.text, primary.strong.color),
                    ("seleção", c.text, primary.weak.color),
                ],
                theme,
            );
        }
    }
}
