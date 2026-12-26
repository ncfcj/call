//! A janela de escolher o que transmitir (`.scratch/janela-de-transmitir`): a lista de telas e
//! janelas à esquerda e, à direita, a imagem ao vivo do que a sala vai ver.

use iced::widget::column;

use super::*;
use crate::screen::{Peek, QUALITIES, Quality, Seen, Source};

/// A rolagem da lista: a escolha pelas setas a leva junto.
const LIST: &str = "fontes-da-tela";
const WIDTH: f32 = 960.0;
const HEIGHT: f32 = 600.0;
const LIST_WIDTH: f32 = 272.0;

/// O que a janela sabe até agora e o que a pessoa escolheu.
#[derive(Default)]
pub(super) struct SharePicker {
    sources: Vec<Source>,
    /// Já veio a lista (antes disso, o "procurando").
    loaded: bool,
    thumbs: HashMap<u64, iced::widget::image::Handle>,
    chosen: Option<u64>,
    /// A captura da prévia da fonte escolhida: largá-la a encerra.
    peek: Option<Peek>,
    /// O que a prévia encontrou. `None`: ainda abrindo.
    seen: Option<Seen>,
    audio: bool,
    /// Este Windows captura som.
    can_hear: bool,
    quality: Quality,
    /// O que está no ar ao abrir: a janela troca em vez de começar.
    on_air: Option<u64>,
}

impl SharePicker {
    /// Abre com o som marcado. Trocando o que transmite, começa com o som e a qualidade de `now`.
    pub(super) fn opening(now: Option<(&Source, bool, Quality)>) -> Self {
        Self {
            on_air: now.map(|(source, ..)| source.id),
            quality: now.map_or_else(Quality::default, |(_, _, quality)| quality),
            audio: now.is_none_or(|(_, audio, _)| audio),
            can_hear: crate::loopback::supported(),
            ..Self::default()
        }
    }

    /// A lista chegou: escolhe a tela principal ou, trocando, o que está no ar.
    pub(super) fn list(&mut self, sources: Vec<Source>) -> Task<Msg> {
        let first = sources
            .iter()
            .find(|s| Some(s.id) == self.on_air)
            .or_else(|| sources.iter().find(|s| s.primary))
            .or_else(|| sources.first())
            .map(|s| s.id);
        self.sources.clone_from(&sources);
        self.loaded = true;
        let thumbs =
            Task::run(screen::thumbnails(sources), |(id, thumb)| Msg::ShareThumb(id, thumb));
        let look = first.map_or_else(Task::none, |id| self.choose(id));
        Task::batch([thumbs, look])
    }

    pub(super) fn thumb(&mut self, id: u64, thumb: iced::widget::image::Handle) {
        self.thumbs.insert(id, thumb);
    }

    /// Escolhe a fonte `id` e começa a mostrar a imagem dela, no lugar da anterior.
    pub(super) fn choose(&mut self, id: u64) -> Task<Msg> {
        // Clicar de novo numa janela que sumiu tenta outra vez.
        if self.chosen == Some(id) && self.seen != Some(Seen::Gone) {
            return Task::none();
        }
        let Some(source) = self.sources.iter().find(|s| s.id == id) else { return Task::none() };
        let (peek, news) = screen::peek(source.clone());
        self.chosen = Some(id);
        self.peek = Some(peek);
        self.seen = None;
        Task::run(news, move |seen| Msg::ShareSeen(id, seen))
    }

    /// As setas: a fonte de cima ou a de baixo, sem dar a volta.
    pub(super) fn step(&mut self, down: bool) -> Task<Msg> {
        let now = self.chosen.and_then(|id| self.sources.iter().position(|s| s.id == id));
        let Some(next) = neighbor(self.sources.len(), now, down) else { return Task::none() };
        let look = self.choose(self.sources[next].id);
        #[allow(clippy::cast_precision_loss)] // poucas dezenas de janelas
        let y = next as f32 / (self.sources.len() - 1).max(1) as f32;
        let show = iced::widget::operation::snap_to(LIST, scrollable::RelativeOffset { x: 0.0, y });
        Task::batch([look, show])
    }

    /// A prévia da fonte `id` mudou de situação.
    pub(super) fn saw(&mut self, id: u64, seen: Seen) {
        if self.chosen == Some(id) {
            self.seen = Some(seen);
        }
    }

    pub(super) fn set_audio(&mut self, on: bool) {
        self.audio = on;
    }

    pub(super) fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
    }

    /// De onde desce a imagem da prévia, com um nome por captura.
    pub(super) fn feed(&self) -> Option<(String, screen::Feed)> {
        let peek = self.peek.as_ref()?;
        Some((peek.sid.clone(), peek.feed()))
    }

    fn source(&self) -> Option<&Source> {
        self.sources.iter().find(|s| Some(s.id) == self.chosen)
    }

    /// O que vai ao ar se a pessoa confirmar agora. A janela que fechou não vai.
    pub(super) fn ready(&self) -> Option<(Source, bool, Quality)> {
        let source = self.source().filter(|_| self.seen != Some(Seen::Gone))?;
        Some((source.clone(), self.with_sound(), self.quality))
    }

    fn with_sound(&self) -> bool {
        self.audio && self.can_hear
    }

    /// O tamanho da fonte escolhida: o da prévia ou, antes dela, o que o Windows diz da tela.
    fn size(&self) -> Option<(u32, u32)> {
        match self.seen {
            Some(Seen::Live(size)) => Some(size),
            _ => self.source()?.size,
        }
    }

    /// O diálogo inteiro. `picture` é o último quadro da prévia.
    pub(super) fn view<'a>(
        &'a self,
        picture: Option<&'a Arc<crate::video::Slot>>,
    ) -> Element<'a, Msg> {
        let card = container(row![self.source_list(), self.stage(picture)])
            // A lista tem fundo próprio: não pode cobrir a borda do cartão.
            .padding(1)
            .max_width(WIDTH)
            .max_height(HEIGHT)
            .style(|_| card_style());
        // Na menor janela do app, sobra a borda para ver que é um diálogo.
        center(card).padding(24).into()
    }

    fn source_list(&self) -> Element<'_, Msg> {
        let mut list = Column::new().spacing(4).padding(iced::Padding::ZERO.right(12));
        for (title, window) in [("Telas", false), ("Janelas", true)] {
            let some = self.sources.iter().any(|s| s.window == window);
            if some || window {
                list = list.push(container(heading(title)).padding([0, 12]));
            }
            if !some && window {
                let none =
                    if self.loaded { "Nenhuma janela aberta." } else { "Procurando as janelas…" };
                list = list
                    .push(container(text(none).size(13).color(theme::c().muted)).padding([4, 12]));
            }
            for source in self.sources.iter().filter(|s| s.window == window) {
                list = list.push(self.source_row(source));
            }
        }
        container(column![
            container(text("Transmitir").size(20).font(theme::TITLE)).padding([0, 12]),
            scroll(list).id(LIST).height(Length::Fill),
        ])
        .width(LIST_WIDTH)
        .height(Length::Fill)
        .padding(iced::Padding { top: 20.0, right: 0.0, bottom: 8.0, left: 8.0 })
        .style(|_| container::Style {
            border: Border {
                radius: iced::border::left(theme::RADIUS_BIG - 1.0),
                ..Border::default()
            },
            ..panel(theme::c().background)
        })
        .into()
    }

    fn source_row<'a>(&'a self, source: &'a Source) -> Element<'a, Msg> {
        let selected = self.chosen == Some(source.id);
        let thumb: Element<'_, Msg> = match self.thumbs.get(&source.id) {
            Some(handle) => iced::widget::image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(iced::ContentFit::Contain)
                .into(),
            None => center(icon(SCREEN, 16.0, theme::c().muted)).into(),
        };
        let thumb = container(thumb).width(64).height(36).clip(true).style(|_| container::Style {
            border: Border::default().rounded(theme::RADIUS_SMALL),
            ..panel(theme::c().float)
        });
        let (name, about) = source.label();
        let font = if selected { theme::BOLD } else { theme::BODY };
        let words =
            column![one_line(name.to_owned(), &source.title, 14.0, font, None)].push(about.map(
                |about| one_line(about.clone(), about, 12.0, theme::BODY, Some(theme::c().muted)),
            ));
        button(row![thumb, words].spacing(10).align_y(iced::Alignment::Center))
            .width(Length::Fill)
            .height(52)
            .padding([8, 8])
            .on_press(Msg::ShareChoose(source.id))
            .style(move |t, st| row_button(t, st, selected))
            .into()
    }

    /// O lado direito: a imagem, a qualidade, o som e o botão.
    fn stage<'a>(&'a self, picture: Option<&'a Arc<crate::video::Slot>>) -> Element<'a, Msg> {
        let title = self.source().map_or("", |s| s.title.as_str());
        let top = row![
            column![
                text("É isto que a sala vai ver").size(12).color(theme::c().muted),
                one_line(title.to_owned(), title, 15.0, theme::BOLD, None),
            ]
            .width(Length::Fill),
            icon_button(X, "Fechar", Some(Msg::SharePicker(false)), Tone::Ghost),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center);
        let bottom = row![container(self.sound()).width(Length::Fill), self.confirm()]
            .spacing(16)
            .align_y(iced::Alignment::Center);
        column![top, self.preview(picture), self.quality_row(), bottom]
            .spacing(12)
            .padding(iced::Padding { top: 16.0, right: 20.0, bottom: 20.0, left: 20.0 })
            .into()
    }

    fn preview<'a>(&'a self, picture: Option<&'a Arc<crate::video::Slot>>) -> Element<'a, Msg> {
        let notice = |glyph, color, title: &'a str, hint: &'a str| -> Element<'a, Msg> {
            center(
                column![
                    icon(glyph, 24.0, color),
                    text(title).font(theme::BOLD),
                    text(hint).size(13).color(theme::c().muted),
                ]
                .spacing(6)
                .align_x(iced::Alignment::Center),
            )
            .into()
        };
        let muted = theme::c().muted;
        let inside = match (self.seen, picture) {
            (Some(Seen::Gone), _) => notice(
                ALERT,
                theme::c().warning,
                "Não deu para abrir a imagem",
                "A janela pode ter fechado. Escolha outra na lista.",
            ),
            (Some(Seen::Minimized), _) => notice(
                SCREEN,
                muted,
                "Esta janela está minimizada",
                "A sala só vê a imagem quando você abrir a janela.",
            ),
            (Some(Seen::Live(_)), Some(slot)) => room::screen_picture(slot),
            _ if self.loaded && self.sources.is_empty() => {
                notice(SCREEN, muted, "Nada para transmitir", "Nenhuma tela ou janela apareceu.")
            }
            _ => center(text("Abrindo a imagem…").size(13).color(muted)).into(),
        };
        container(inside)
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .style(|_| container::Style {
                border: Border::default().rounded(theme::RADIUS),
                ..panel(theme::c().float)
            })
            .into()
    }

    fn quality_row(&self) -> Element<'_, Msg> {
        let mut sizes = row![].spacing(4);
        for height in heights(self.size()) {
            let best = height == QUALITIES[0].height;
            let label = if best { best_label(self.size()) } else { format!("{height}p") };
            let quality = with_height(self.quality, height);
            sizes = sizes.push(option(label, height == self.quality.height, Some(quality)));
        }
        let mut rates = row![].spacing(4);
        for fps in [60, 30] {
            let quality = Quality { fps, ..self.quality };
            let there = QUALITIES.contains(&quality).then_some(quality);
            rates = rates.push(option(fps.to_string(), fps == self.quality.fps, there));
        }
        let label = |name| text(name).size(12).color(theme::c().muted);
        row![label("Imagem"), sizes, space().width(4), label("Quadros por segundo"), rates]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into()
    }

    fn sound(&self) -> Element<'_, Msg> {
        let window = self.source().is_some_and(|s| s.window);
        let (label, hint) = if !self.can_hear {
            ("Sem som neste Windows", "Precisa do Windows 10 versão 2004 ou mais novo.")
        } else if window {
            ("Com o som da janela", "Só o som deste programa.")
        } else {
            ("Com o som do computador", "Todos os programas, até os avisos. A chamada não.")
        };
        column![
            checkbox(self.with_sound())
                .label(label)
                .font(theme::BOLD)
                .on_toggle_maybe(self.can_hear.then_some(Msg::ShareAudio)),
            container(text(hint).size(12).color(theme::c().muted))
                .padding(iced::Padding::ZERO.left(24)),
        ]
        .into()
    }

    /// O botão diz o que vai acontecer.
    fn confirm(&self) -> Element<'_, Msg> {
        let label = match (self.on_air.is_some(), self.with_sound()) {
            (true, _) => "Trocar para esta",
            (false, true) => "Transmitir com som",
            (false, false) => "Transmitir sem som",
        };
        action(SCREEN, label, self.ready().map(|_| Msg::Share), Tone::Primary)
    }
}

/// Uma opção de qualidade; sem `quality`, desligada.
fn option<'a>(label: String, selected: bool, quality: Option<Quality>) -> Element<'a, Msg> {
    let font = if selected { theme::BOLD } else { theme::BODY };
    button(text(label).size(13).font(font))
        .padding([6, 12])
        .on_press_maybe(quality.map(Msg::ShareQuality))
        .style(move |t, st| choice_button(t, st, selected))
        .into()
}

/// O item acima (ou abaixo) do `now` numa lista de `len`; sem nenhum escolhido, o primeiro.
fn neighbor(len: usize, now: Option<usize>, down: bool) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(match (now, down) {
        (None, _) => 0,
        (Some(at), true) => (at + 1).min(last),
        (Some(at), false) => at.saturating_sub(1),
    })
}

/// As alturas que fazem diferença numa fonte de tamanho `source`, da máxima para a menor: as que
/// dariam a mesma imagem que a máxima ficam de fora.
fn heights(source: Option<(u32, u32)>) -> Vec<u32> {
    let best = QUALITIES[0];
    let same = |q: Quality| source.is_some_and(|s| q.size(s) == best.size(s));
    let mut out = vec![best.height];
    for quality in QUALITIES {
        if out.last() != Some(&quality.height) && !same(quality) {
            out.push(quality.height);
        }
    }
    out
}

/// O nome da maior resolução para uma fonte de tamanho `source`: a que vai ao ar de fato. Uma tela
/// 16:9 comum tem nome curto ("1440p"); as outras telas e as janelas mostram a largura e a altura.
fn best_label(source: Option<(u32, u32)>) -> String {
    let Some(source) = source else {
        // Ainda não medida (uma janela minimizada, por exemplo).
        return "Até 4K".to_owned();
    };
    match QUALITIES[0].size(source) {
        (3840, 2160) => "4K".to_owned(),
        (w, h) if QUALITIES.iter().any(|q| q.height == h && h * 16 / 9 == w) => format!("{h}p"),
        (w, h) => format!("{w} × {h}"),
    }
}

/// `quality` com outra altura, no mesmo fps se essa altura o tem.
fn with_height(quality: Quality, height: u32) -> Quality {
    let asked = Quality { height, ..quality };
    if QUALITIES.contains(&asked) {
        return asked;
    }
    QUALITIES.into_iter().find(|q| q.height == height).unwrap_or(quality)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(id: u64, window: bool, primary: bool) -> Source {
        Source { id, title: format!("fonte {id}"), window, primary, size: None }
    }

    /// Com a lista já aberta, sem capturar nada.
    fn picker(chosen: u64) -> SharePicker {
        SharePicker {
            sources: vec![source(1, false, false), source(2, true, false)],
            chosen: Some(chosen),
            ..SharePicker::opening(None)
        }
    }

    #[test]
    fn it_opens_with_the_sound_on_unless_what_is_on_air_has_none() {
        assert!(SharePicker::opening(None).audio);
        let source = source(1, true, false);
        for audio in [true, false] {
            let picker = SharePicker::opening(Some((&source, audio, QUALITIES[4])));
            assert_eq!((picker.audio, picker.quality), (audio, QUALITIES[4]));
        }
    }

    #[test]
    fn a_windows_that_cannot_capture_sound_goes_without_it() {
        let mut picker = SharePicker { can_hear: true, ..picker(2) };
        assert!(picker.ready().unwrap().1);
        picker.can_hear = false;
        assert!(!picker.ready().unwrap().1);
    }

    #[test]
    fn it_starts_on_what_is_on_air_or_on_the_main_screen() {
        let list = || vec![source(1, false, false), source(2, false, true), source(3, true, false)];
        let mut fresh = SharePicker::opening(None);
        let _ = fresh.list(list());
        assert_eq!(fresh.chosen, Some(2));
        let on_air = source(3, true, false);
        let mut swap = SharePicker::opening(Some((&on_air, true, QUALITIES[0])));
        let _ = swap.list(list());
        assert_eq!(swap.chosen, Some(3));
        let mut empty = SharePicker::opening(None);
        let _ = empty.list(Vec::new());
        assert!(empty.chosen.is_none() && empty.ready().is_none());
    }

    #[test]
    fn a_window_that_closed_cannot_go_on_air_and_late_news_of_another_are_ignored() {
        let mut picker = picker(2);
        assert!(picker.ready().is_some());
        picker.saw(1, Seen::Gone);
        assert!(picker.ready().is_some());
        picker.saw(2, Seen::Minimized);
        assert!(picker.ready().is_some());
        picker.saw(2, Seen::Gone);
        assert!(picker.ready().is_none());
    }

    #[test]
    fn the_arrows_stop_at_the_ends() {
        assert_eq!(neighbor(0, None, true), None);
        assert_eq!(neighbor(3, None, true), Some(0));
        assert_eq!(neighbor(3, Some(1), true), Some(2));
        assert_eq!(neighbor(3, Some(2), true), Some(2));
        assert_eq!(neighbor(3, Some(1), false), Some(0));
        assert_eq!(neighbor(3, Some(0), false), Some(0));
    }

    #[test]
    fn the_best_size_is_named_by_what_goes_on_air() {
        let cases = [
            (Some((3840, 2160)), "4K"),
            (Some((2560, 1440)), "1440p"),
            (Some((1920, 1080)), "1080p"),
            (Some((1920, 1200)), "1920 × 1200"),
            (Some((3440, 1440)), "3440 × 1440"),
            (Some((801, 613)), "800 × 612"),
            // Maior que o 4K: o que vai ao ar é a imagem reduzida.
            (Some((7680, 4320)), "4K"),
            (Some((5120, 1440)), "3840 × 1080"),
            (None, "Até 4K"),
        ];
        for (source, label) in cases {
            assert_eq!(best_label(source), label, "{source:?}");
        }
    }

    #[test]
    fn only_the_sizes_that_change_the_picture_are_offered() {
        assert_eq!(heights(None), [2160, 1440, 1080, 720, 480]);
        assert_eq!(heights(Some((3840, 2160))), [2160, 1440, 1080, 720, 480]);
        assert_eq!(heights(Some((2560, 1440))), [2160, 1080, 720, 480]);
        assert_eq!(heights(Some((1920, 1080))), [2160, 720, 480]);
        assert_eq!(heights(Some((640, 400))), [2160]);
        // O 480p só existe a 30 quadros por segundo.
        let q = |height, fps| Quality { height, fps };
        assert_eq!(with_height(q(1080, 60), 720), q(720, 60));
        assert_eq!(with_height(q(1080, 60), 480), q(480, 30));
    }
}
