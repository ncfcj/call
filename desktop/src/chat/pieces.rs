//! As peças que se repetem nas telas: ícones, botões, avatares, dicas, campos, menus e cartões.

use iced::widget::{column, image};

use super::*;
use crate::photos;

/// Os ícones são do Lucide (`assets/lucide-LICENSE.txt`), em traço, tingidos por [`icon`].
macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        $(pub(crate) const $name: &[u8] =
            include_bytes!(concat!("../../assets/", $file, ".svg"));)*
    };
}

icons! {
    ALERT = "alert",
    ASLEEP = "asleep",
    AVAILABLE = "available",
    BOOT = "boot",
    BUSY = "busy",
    CAMERA = "camera",
    CAMERA_OFF = "camera-off",
    CHAT = "chat",
    CHECK = "check",
    CLOCK = "clock",
    CROWN = "crown",
    DOOR = "door",
    DOWN = "down",
    DOWNLOAD = "download",
    FLASH = "flash",
    FULLSCREEN = "fullscreen",
    FULLSCREEN_EXIT = "fullscreen-exit",
    HANGUP = "hangup",
    HASH = "hash",
    HEADSET = "headset",
    HEADSET_OFF = "headset-off",
    IMAGE = "image",
    KEYBOARD = "keyboard",
    MIC = "mic",
    MIC_OFF = "mic-off",
    MUG = "mug",
    MUSIC = "music",
    NEXT = "next",
    OFFLINE = "offline",
    PAUSE = "pause",
    PENCIL = "pencil",
    PEOPLE = "people",
    PERSON_PLUS = "person-plus",
    PHONE = "phone",
    PLAY = "play",
    PLUS = "plus",
    POINTER = "pointer",
    PREVIOUS = "previous",
    REPEAT = "repeat",
    RIGHT = "right",
    ROOM = "room",
    SCREEN = "screen",
    SCREEN_OFF = "screen-off",
    SEARCH = "search",
    SETTINGS = "settings",
    SHUFFLE = "shuffle",
    SOUNDBOARD = "soundboard",
    STOP = "stop",
    TRASH = "trash",
    WAVE = "wave",
    X = "x",
}

pub(crate) fn icon<'a>(bytes: &'static [u8], side: f32, color: iced::Color) -> svg::Svg<'a> {
    svg(svg::Handle::from_memory(bytes))
        .width(side)
        .height(side)
        .style(move |_, _| svg::Style { color: Some(color) })
}

/// O papel de um botão, com o fundo e a cor do que vai dentro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// A ação principal da tela.
    Primary,
    Neutral,
    /// Vermelho cheio: sair da chamada, excluir.
    Danger,
    /// Ligado agora (transmitindo, com a câmera no ar).
    On,
    /// Desligado por você (mudo, sem som).
    Off,
    /// Sem fundo, atenuado: as ações do cabeçalho.
    Ghost,
}

impl Tone {
    pub(crate) fn style(self) -> fn(&iced::Theme, button::Status) -> button::Style {
        match self {
            Self::Primary => theme::primary_button,
            Self::Neutral => theme::secondary_button,
            Self::Danger => theme::danger_button,
            Self::On => theme::on_button,
            Self::Off => theme::off_button,
            Self::Ghost => theme::ghost_button,
        }
    }

    fn ink(self) -> iced::Color {
        let c = theme::c();
        match self {
            Self::Primary => c.on_accent,
            Self::Neutral => c.text,
            Self::Danger => c.on_danger,
            Self::On => c.background,
            Self::Off => c.danger,
            Self::Ghost => c.muted,
        }
    }
}

/// Um botão só com o ícone, com o nome na dica. Sem `msg`, fica desligado.
pub(super) fn icon_button<'a>(
    glyph: &'static [u8],
    label: &'a str,
    msg: Option<Msg>,
    tone: Tone,
) -> Element<'a, Msg> {
    let ink = if msg.is_some() { tone.ink() } else { tone.ink().scale_alpha(0.5) };
    tip(
        button(center(icon(glyph, 16.0, ink)))
            .width(36)
            .height(32)
            .padding(0)
            .on_press_maybe(msg)
            .style(tone.style()),
        label,
        tooltip::Position::Bottom,
    )
}

/// Um botão de 32 px com ícone e texto. Sem `msg`, fica desligado.
pub(super) fn action<'a>(
    glyph: &'static [u8],
    label: impl text::IntoFragment<'a>,
    msg: Option<Msg>,
    tone: Tone,
) -> Element<'a, Msg> {
    let ink = if msg.is_some() { tone.ink() } else { tone.ink().scale_alpha(0.5) };
    let label = text(label).font(bold()).color(ink).wrapping(text::Wrapping::None);
    button(
        row![icon(glyph, 16.0, ink), label]
            .spacing(8)
            .height(Length::Fill)
            .align_y(iced::Alignment::Center),
    )
    .height(32)
    .padding([0, 12])
    .on_press_maybe(msg)
    .style(tone.style())
    .into()
}

/// O quadrado arredondado de alguém: a foto ou, sem ela, as iniciais na cor da pessoa. `lit` é
/// quem está falando.
pub(crate) fn avatar<'a, M: 'a>(user: UserId, name: &str, side: f32, lit: bool) -> Element<'a, M> {
    let radius = match side {
        ..24.0 => theme::RADIUS_SMALL,
        ..=50.0 => theme::RADIUS,
        _ => theme::RADIUS_BIG,
    };
    let face: Element<'a, M> = match photos::face(user, side) {
        Some(photo) => image(photo).width(side).height(side).border_radius(radius).into(),
        None => {
            // Abaixo de 24 px, só uma letra é legível.
            let mut letters = initials(name);
            if side < 24.0 {
                letters.truncate(letters.chars().next().map_or(0, char::len_utf8));
            }
            let letters = text(letters).size((side * 0.38).max(11.0)).font(bold());
            container(letters.color(iced::Color::WHITE))
                .center(side)
                .style(move |_| container::Style {
                    background: Some(theme::person(user).into()),
                    border: Border::default().rounded(radius),
                    ..container::Style::default()
                })
                .into()
        }
    };
    // O anel fica por fora: o espaço dele existe sempre, para nada pular quando alguém fala.
    container(face)
        .padding(2)
        .style(move |_| container::Style {
            border: Border {
                color: if lit { theme::c().speaking } else { iced::Color::TRANSPARENT },
                width: 2.0,
                radius: (radius + 2.0).into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// O cabeçalho do miolo: o ícone, o título e as ações à direita, com uma linha embaixo.
pub(super) fn page_header<'a>(
    glyph: &'static [u8],
    title: &str,
    actions: impl Into<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    let title = one_line(title.to_owned(), title.to_owned(), 18.0, theme::TITLE, None);
    column![
        container(
            row![icon(glyph, 18.0, theme::c().text), title, actions.into()]
                .spacing(8)
                .align_y(iced::Alignment::Center),
        )
        .padding(iced::Padding::ZERO.left(16).right(12))
        .center_y(47),
        divider(),
    ]
    .into()
}

/// A faixa vertical de um pixel entre duas colunas.
pub(super) fn side_line<'a>() -> Element<'a, Msg> {
    container(space()).width(1).height(Length::Fill).style(|_| panel(theme::c().divider)).into()
}

/// Um interruptor com o nome à esquerda e, embaixo dele, uma explicação curta. Sem `on_toggle`,
/// só mostra.
pub(super) fn switch_row<'a>(
    label: &'a str,
    hint: Option<&'a str>,
    on: bool,
    on_toggle: Option<impl Fn(bool) -> Msg + 'a>,
) -> Element<'a, Msg> {
    let words = column![text(label)]
        .push(hint.map(|hint| text(hint).size(12).color(theme::c().muted)))
        .width(Length::Fill);
    let switch = iced::widget::toggler(on).size(22).on_toggle_maybe(on_toggle).style(theme::switch);
    container(row![words, switch].spacing(16).align_y(iced::Alignment::Center))
        .center_y(Length::Shrink)
        .padding([6, 0])
        .into()
}

/// Um texto numa linha só, do tamanho do espaço que sobrar: sem espaço, termina em "…" e
/// mostra `full` na dica do mouse.
pub(super) fn one_line<'a>(
    shown: String,
    full: impl text::IntoFragment<'a>,
    size: f32,
    font: Font,
    color: Option<iced::Color>,
) -> Element<'a, Msg> {
    let height = (size * 1.3).ceil();
    let full = full.into_fragment();
    responsive(move |room| {
        let (label, cut) = ellipsize(&shown, room.width, |s| text_width(s, size, font));
        let mut label = text(label).size(size).font(font).wrapping(text::Wrapping::None);
        if let Some(color) = color {
            label = label.color(color);
        }
        if cut { tip(label, full.clone(), tooltip::Position::Bottom) } else { label.into() }
    })
    .height(height)
    .into()
}

/// A largura de verdade de um texto numa linha, como o iced desenha.
pub(super) fn text_width(content: &str, size: f32, font: Font) -> f32 {
    use iced::advanced::text::{self as core_text, Paragraph as _};
    type Paragraph = <iced::Renderer as core_text::Renderer>::Paragraph;
    Paragraph::with_text(core_text::Text {
        content,
        bounds: iced::Size::INFINITE,
        size: size.into(),
        line_height: core_text::LineHeight::default(),
        font,
        align_x: core_text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: core_text::Shaping::default(),
        wrapping: core_text::Wrapping::None,
    })
    .min_width()
}

/// O maior começo de `name` que, com "…", cabe em `room` (pela medida `width`). Diz se cortou.
pub(super) fn ellipsize(name: &str, room: f32, width: impl Fn(&str) -> f32) -> (String, bool) {
    if width(name) <= room {
        return (name.to_owned(), false);
    }
    let chars: Vec<char> = name.chars().collect();
    let cut = |n: usize| format!("{}…", chars[..n].iter().collect::<String>().trim_end());
    // Busca binária: o maior n que ainda cabe.
    let (mut low, mut high) = (0, chars.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        if width(&cut(mid)) <= room {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    (cut(low), true)
}

/// Um selo pequeno, como "dono" ou "moderador".
pub(super) fn pill<'a>(label: &'a str) -> Element<'a, Msg> {
    let label = text(label).size(11).color(theme::c().muted);
    container(label.wrapping(text::Wrapping::WordOrGlyph))
        .padding([1, 7])
        .style(|_| container::Style {
            background: Some(theme::c().high.into()),
            border: Border { radius: theme::RADIUS_SMALL.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

/// Uma pessoa numa lista de diálogo: o avatar, o nome, o selo e, à direita, uma ação.
pub(super) fn person<'a>(
    user: &User,
    badge: Option<&'a str>,
    action: Option<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    let name = user.display_name.clone();
    row![avatar(user.id, &name, 28.0, false), text(name)]
        .push(badge.map(pill))
        .push(space().width(Length::Fill))
        .push(action)
        .spacing(10)
        .align_y(iced::Alignment::Center)
        .into()
}

/// A caixa de busca por nome das listas de membros.
pub(super) fn search_box(value: &str) -> Element<'_, Msg> {
    text_input("Buscar pelo nome", value)
        .on_input(Msg::MemberFilter)
        .padding([8, 12])
        .style(field_style)
        .into()
}

/// Os campos de texto: a borda mostra onde é o campo e, em foco, engrossa na cor de destaque.
pub(crate) fn field_style(theme: &iced::Theme, status: text_input::Status) -> text_input::Style {
    let c = theme::c();
    let focused = matches!(status, text_input::Status::Focused { .. });
    let disabled = matches!(status, text_input::Status::Disabled);
    text_input::Style {
        background: if disabled { c.panel } else { c.raised }.into(),
        border: Border {
            color: if focused { c.accent_text } else { c.field_border },
            width: if focused { 2.0 } else { 1.0 },
            radius: theme::RADIUS.into(),
        },
        placeholder: c.muted,
        ..text_input::default(theme, status)
    }
}

/// O mesmo para um campo de várias linhas.
pub(super) fn editor_style(theme: &iced::Theme, status: text_editor::Status) -> text_editor::Style {
    let c = theme::c();
    let focused = matches!(status, text_editor::Status::Focused { .. });
    text_editor::Style {
        background: c.raised.into(),
        border: Border {
            color: if focused { c.accent_text } else { c.field_border },
            width: if focused { 2.0 } else { 1.0 },
            radius: theme::RADIUS.into(),
        },
        placeholder: c.muted,
        ..text_editor::default(theme, status)
    }
}

pub(super) fn dropdown(theme: &iced::Theme, status: pick_list::Status) -> pick_list::Style {
    let hovered = !matches!(status, pick_list::Status::Active);
    pick_list::Style {
        background: theme::c().raised.into(),
        border: Border {
            color: if hovered { theme::c().accent_text } else { theme::c().field_border },
            width: 1.0,
            radius: theme::RADIUS.into(),
        },
        ..pick_list::default(theme, status)
    }
}

pub(super) fn dropdown_menu(theme: &iced::Theme) -> iced::overlay::menu::Style {
    iced::overlay::menu::Style {
        background: theme::c().float.into(),
        border: Border { color: theme::c().divider, width: 1.0, radius: theme::RADIUS.into() },
        selected_background: theme::c().high.into(),
        shadow: shadow(16.0),
        ..iced::overlay::menu::default(theme)
    }
}

/// Uma opção numa lista de diálogo: realça ao passar o mouse e, escolhida, ganha a borda de
/// destaque.
pub(super) fn row_button(_: &iced::Theme, status: button::Status, selected: bool) -> button::Style {
    let c = theme::c();
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: (selected || hovered).then_some(c.raised.into()),
        text_color: c.text,
        border: Border {
            color: if selected { c.accent_text } else { iced::Color::TRANSPARENT },
            width: 1.5,
            radius: theme::RADIUS.into(),
        },
        ..button::Style::default()
    }
}

/// Uma de poucas opções lado a lado: a que não foi escolhida também tem borda.
pub(super) fn choice_button(
    theme: &iced::Theme,
    status: button::Status,
    selected: bool,
) -> button::Style {
    let mut style = row_button(theme, status, selected);
    if !selected {
        style.border.color = theme::c().field_border;
    }
    style
}

pub fn card_style() -> container::Style {
    container::Style {
        background: Some(theme::c().panel.into()),
        border: Border { color: theme::c().divider, width: 1.0, radius: theme::RADIUS_BIG.into() },
        shadow: shadow(24.0),
        ..container::Style::default()
    }
}

/// Menus do botão direito: mais escuros que tudo atrás deles.
pub(super) fn float_style() -> container::Style {
    container::Style {
        background: Some(theme::c().float.into()),
        border: Border { color: theme::c().divider, width: 1.0, radius: theme::RADIUS.into() },
        shadow: shadow(16.0),
        ..container::Style::default()
    }
}

/// Um bloco dentro de um diálogo (ex.: os interruptores da moderação).
pub(super) fn section_style() -> container::Style {
    container::Style {
        background: Some(theme::c().background.into()),
        border: Border { radius: theme::RADIUS.into(), ..Border::default() },
        ..container::Style::default()
    }
}

pub(super) fn shadow(blur: f32) -> iced::Shadow {
    iced::Shadow {
        color: iced::Color { a: 0.45, ..iced::Color::BLACK },
        offset: iced::Vector::new(0.0, 8.0),
        blur_radius: blur,
    }
}

pub(super) fn panel(color: iced::Color) -> container::Style {
    container::Style { background: Some(color.into()), ..container::Style::default() }
}

/// A linha de um pixel entre as áreas da tela.
pub(super) fn divider<'a>() -> Element<'a, Msg> {
    container(space()).width(Length::Fill).height(1).style(|_| panel(theme::c().divider)).into()
}

/// O cabeçalho de uma seção: em negrito, 13px e atenuado, sem caixa alta.
pub(super) fn heading<'a>(label: impl text::IntoFragment<'a>) -> Element<'a, Msg> {
    container(text(label).size(13).font(bold()).color(theme::c().muted))
        .padding(iced::Padding { top: 12.0, ..iced::Padding::ZERO })
        .into()
}

/// O cabeçalho com uma contagem: o nome da seção e, à direita, o número atenuado.
pub(super) fn heading_count<'a>(label: &'a str, count: usize) -> Element<'a, Msg> {
    let line = row![
        text(label).size(13).font(bold()).color(theme::c().muted).width(Length::Fill),
        text(count.to_string()).size(13).color(theme::c().muted),
    ]
    .align_y(iced::Alignment::Center);
    container(line).padding(iced::Padding { top: 12.0, ..iced::Padding::ZERO }).into()
}

/// Um menu do botão direito: abre no cursor (`height` é a altura estimada do conteúdo).
pub(super) fn menu_at<'a>(
    at: Point,
    height: f32,
    content: impl Fn() -> Element<'a, Msg> + 'a,
) -> Element<'a, Msg> {
    float_at(at, iced::Size::new(MENU_WIDTH, height), 8, content)
}

/// Um cartão flutuante que abre em `at`, sem sair da janela. A altura em `size` pode ser
/// estimada para mais: ela só decide se o cartão cabe abaixo de `at` ou encosta no pé da janela.
pub(super) fn float_at<'a>(
    at: Point,
    size: iced::Size,
    padding: u16,
    content: impl Fn() -> Element<'a, Msg> + 'a,
) -> Element<'a, Msg> {
    place_at(at, size, move |_| opaque(float_card(content(), padding, size.width)))
}

pub(super) fn float_card<'a>(
    content: impl Into<Element<'a, Msg>>,
    padding: u16,
    width: f32,
) -> Element<'a, Msg> {
    container(content).padding(padding).width(width).style(|_| float_style()).into()
}

/// Põe `card` em `at`, sem sair da janela, que ele recebe. O `size` é como no [`float_at`].
pub(super) fn place_at<'a>(
    at: Point,
    size: iced::Size,
    card: impl Fn(iced::Size) -> Element<'a, Msg> + 'a,
) -> Element<'a, Msg> {
    responsive(move |area| {
        let card = card(area);
        let x = at.x.min(area.width - size.width - EDGE).max(0.0);
        if at.y + size.height + EDGE <= area.height {
            return pin(card).x(x).y(at.y).into();
        }
        container(card)
            .padding(iced::Padding::ZERO.left(x).bottom(EDGE))
            .height(Length::Fill)
            .align_y(iced::Alignment::End)
            .into()
    })
    .into()
}

/// Item de menu com ícone; `danger` é o que tira algo de alguém ou não tem volta.
pub(super) fn menu_entry<'a>(
    glyph: &'static [u8],
    label: &'a str,
    msg: Msg,
    danger: bool,
) -> Element<'a, Msg> {
    let color = if danger { theme::c().danger } else { theme::c().text };
    menu_line(row![icon(glyph, 16.0, color), text(label).color(color)].spacing(8), msg)
}

pub(super) fn menu_item(label: &str, msg: Msg) -> Element<'_, Msg> {
    menu_line(row![text(label)], msg)
}

fn menu_line<'a>(line: iced::widget::Row<'a, Msg>, msg: Msg) -> Element<'a, Msg> {
    button(line.height(Length::Fill).align_y(iced::Alignment::Center))
        .width(Length::Fill)
        .height(MENU_ROW)
        .padding([0, 8])
        .on_press(msg)
        .style(theme::ghost_button)
        .into()
}

/// Um diálogo do tamanho dado, com o estilo dos cartões.
pub(super) fn dialog_card<'a>(
    width: u32,
    height: u32,
    content: impl Into<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    container(content).padding(24).width(width).height(height).style(|_| card_style()).into()
}

/// Um diálogo no meio da tela, sobre uma sombra que deixa ver o app e bloqueia os cliques nele.
pub(super) fn modal(card: Element<'_, Msg>) -> Element<'_, Msg> {
    opaque(shaded(card))
}

/// Um [`modal`] que o clique na sombra fecha, com `close`. O clique no cartão é só dele.
pub(super) fn dismissible_modal(card: Element<'_, Msg>, close: Msg) -> Element<'_, Msg> {
    opaque(mouse_area(shaded(opaque(card))).on_press(close))
}

fn shaded(card: Element<'_, Msg>) -> Element<'_, Msg> {
    container(center(card))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| panel(iced::Color { a: 0.6, ..iced::Color::BLACK }))
        .into()
}

const MENU_WIDTH: f32 = 232.0;
/// O respiro entre um cartão flutuante e a borda da janela.
pub(super) const EDGE: f32 = 8.0;
/// A altura de um item de menu.
pub(super) const MENU_ROW: f32 = 32.0;

/// Um erro, no canto de cima. Some sozinho depois de uns segundos.
pub(super) fn alert_card(message: &str) -> Element<'_, Msg> {
    notice_card(ALERT, message, theme::c().danger)
}

/// O aviso curto e bom no canto de cima à direita. Não pega cliques.
pub(super) fn toast_card(message: &str) -> Element<'_, Msg> {
    notice_card(CHECK, message, theme::c().speaking)
}

fn notice_card<'a>(glyph: &'static [u8], message: &'a str, color: iced::Color) -> Element<'a, Msg> {
    container(
        row![icon(glyph, 18.0, color), text(message)].spacing(10).align_y(iced::Alignment::Center),
    )
    .padding([10, 14])
    .max_width(560)
    .style(move |_| container::Style {
        border: Border { color, ..float_style().border },
        ..float_style()
    })
    .into()
}

/// A dica do mouse: pequena, num fundo próprio com borda, a uns pixels do botão.
pub(super) fn tip<'a>(
    content: impl Into<Element<'a, Msg>>,
    label: impl text::IntoFragment<'a>,
    position: tooltip::Position,
) -> Element<'a, Msg> {
    let label = text(label).size(13).color(theme::c().text);
    tooltip(content, container(label).padding([4, 8]), position)
        .gap(6)
        .delay(theme::TIP_DELAY)
        .style(|_| container::Style {
            border: Border {
                radius: theme::RADIUS_SMALL.into(),
                width: 1.0,
                color: theme::c().divider,
            },
            shadow: shadow(8.0),
            ..panel(theme::c().float)
        })
        .into()
}

/// A caneca e "Ausente há 5 min", embaixo do nome no bloco da chamada.
pub(super) fn away_line<'a>(label: String) -> Element<'a, Msg> {
    row![icon(MUG, 14.0, theme::c().warning), text(label).size(12).color(theme::c().warning)]
        .spacing(4)
        .align_y(iced::Alignment::Center)
        .into()
}

/// O ícone de quem está sem som ou mudo, com a palavra na dica. Sem som já fecha o microfone:
/// aparece só ele.
pub(super) fn quiet_icon<'a>(muted: bool, deafened: bool) -> Option<Element<'a, Msg>> {
    let (glyph, label) = match (muted, deafened) {
        (_, true) => (HEADSET_OFF, "Sem som"),
        (true, false) => (MIC_OFF, "Mudo"),
        (false, false) => return None,
    };
    Some(tip(icon(glyph, 14.0, theme::c().muted), label, tooltip::Position::Top))
}

/// O selo "Ao vivo" de quem compartilha a tela. Com `watch`, é o botão de assistir; o seu é só
/// o aviso.
pub(super) fn live<'a>(watch: Option<Msg>) -> Element<'a, Msg> {
    let label = text("Ao vivo").size(11).font(bold()).color(theme::c().on_danger);
    match watch {
        Some(msg) => tip(
            button(label).padding([1, 6]).on_press(msg).style(theme::danger_button),
            "Assistir à tela",
            tooltip::Position::Top,
        ),
        None => container(label)
            .padding([1, 6])
            .style(|_| container::Style {
                background: Some(theme::c().danger_fill.into()),
                border: Border { radius: theme::RADIUS_SMALL.into(), ..Border::default() },
                ..container::Style::default()
            })
            .into(),
    }
}

/// O número na cor de destaque: pedidos recebidos ou mensagens não lidas.
pub(super) fn count_badge<'a>(count: usize) -> Element<'a, Msg> {
    container(text(count.to_string()).size(12).font(bold()))
        .padding([1, 6])
        .style(|_| container::Style {
            background: Some(theme::c().accent.into()),
            text_color: Some(theme::c().on_accent),
            border: Border { radius: theme::RADIUS_SMALL.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

/// O contador de tempo de uma chamada.
pub(super) fn time_text<'a>(time: String) -> iced::widget::Text<'a> {
    text(time).size(12).color(theme::c().muted).wrapping(text::Wrapping::None)
}

pub fn bold() -> Font {
    theme::BOLD
}

/// Um botão neutro só com texto, ao lado de um ajuste. Sem `msg`, fica desligado.
pub(super) fn small_button(label: &str, msg: Option<Msg>) -> Element<'_, Msg> {
    button(text(label).size(13).wrapping(text::Wrapping::None))
        .padding([6, 12])
        .on_press_maybe(msg)
        .style(theme::secondary_button)
        .into()
}

/// Uma linha das Configurações: o nome, o valor de agora embaixo e o que muda à direita.
pub(super) fn setting<'a>(
    label: &'a str,
    now: String,
    control: impl Into<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    let words = column![text(label), text(now).size(12).color(theme::c().muted)];
    container(
        row![words.width(Length::Fill), control.into()]
            .spacing(16)
            .align_y(iced::Alignment::Center),
    )
    .padding([6, 0])
    .into()
}

/// O que deu certo ou não na última ação de uma aba das Configurações.
pub(super) fn said<'a>(said: Option<&'a Result<&'static str, String>>) -> Option<Element<'a, Msg>> {
    let (glyph, words, color) = match said? {
        Ok(words) => (CHECK, *words, theme::c().text),
        Err(why) => (ALERT, why.as_str(), theme::c().danger),
    };
    Some(row![icon(glyph, 18.0, color), text(words).color(color)].spacing(8).into())
}

/// O título de um grupo de ajustes.
pub(super) fn settings_title<'a>(label: &'a str) -> Element<'a, Msg> {
    container(text(label).font(bold())).padding(iced::Padding::ZERO.top(16).bottom(4)).into()
}

/// O que rola, com a barra fina e discreta em todas as telas.
pub fn scroll<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> scrollable::Scrollable<'a, M> {
    let bar = scrollable::Scrollbar::new().width(6).scroller_width(6).margin(1);
    scrollable(content).direction(scrollable::Direction::Vertical(bar)).style(theme::scroll_style)
}
