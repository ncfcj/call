//! O texto de uma mensagem, que dá para selecionar e copiar, com os links que dá para abrir.
//!
//! Quem desenha e seleciona o texto é o `text_editor`, que não sabe o que é um link. Em volta dele,
//! o [`Linked`] acha em que link o mouse está, por um parágrafo igual que nunca é desenhado.

use std::sync::Arc;

use call_core::links::{self, Link};
use iced::{
    Event, Length, Pixels, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout,
        mouse::{self, Button, Cursor},
        renderer::{self, Renderer as _},
        text::{
            self as core_text, Alignment, Difference, Highlighter, LineHeight, Paragraph as _,
            Renderer as _, Shaping, Span, Wrapping, highlighter::Format,
        },
        widget::{Operation, Tree, tree},
    },
    widget::column,
};

use super::*;

const SIZE: f32 = 15.0;
const LINE: f32 = 22.0;
/// Onde passa o sublinhado, a partir do alto da linha.
const UNDERLINE: f32 = 18.0;
/// Até quantos pixels o mouse anda entre apertar e soltar e ainda é um clique, e não uma seleção.
const CLICK_SLACK: f32 = 4.0;

type Paragraph = <iced::Renderer as core_text::Renderer>::Paragraph;

#[derive(Debug, Clone)]
pub enum LinkMsg {
    /// Clique num link.
    Follow(Link),
    /// Botão direito num link.
    Menu(Link),
    Open(String),
    /// O navegador abriu?
    Opened(Result<(), String>),
    Copy(String),
}

/// O texto de uma mensagem na tela. Mudou a mensagem, cria-se outro.
pub(super) struct Words {
    content: text_editor::Content,
    marked: Marked,
}

/// O texto e os links dele. Cada [`Words`] tem o seu, e dois textos iguais não são o mesmo: o iced
/// reaproveita o estado do widget de uma mensagem para outra, e é por aqui que ele percebe a troca.
#[derive(Clone)]
struct Marked(Arc<(String, Vec<Link>)>);

impl PartialEq for Marked {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Words {
    pub(super) fn new(text: &str) -> Self {
        Self {
            content: text_editor::Content::with_text(text),
            marked: Marked(Arc::new((text.to_owned(), links::find(text)))),
        }
    }

    #[cfg(test)]
    pub(super) fn text(&self) -> &str {
        &self.marked.0.0
    }

    /// Só a seleção vale no texto de uma mensagem: digitar, colar ou apagar não muda nada.
    pub(super) fn select(&mut self, action: text_editor::Action) {
        if !action.is_edit() {
            self.content.perform(action);
        }
    }

    pub(super) fn view(&self, id: MessageId) -> Element<'_, Msg> {
        let editor = text_editor(&self.content)
            .on_action(move |action| Msg::Select(id, action))
            .padding(0)
            .size(SIZE)
            .line_height(Pixels(LINE))
            // Um link comprido, sem espaço, quebra no meio em vez de sair da coluna.
            .wrapping(Wrapping::WordOrGlyph)
            .style(style);
        if self.marked.0.1.is_empty() {
            return editor.into();
        }
        let editor = editor.highlight_with::<Colored>(self.marked.clone(), |(), _| Format {
            color: Some(theme::c().accent_text),
            font: None,
        });
        Element::new(Linked { marked: &self.marked, editor: editor.into() })
    }
}

/// Parece texto comum.
fn style(theme: &iced::Theme, status: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: iced::Color::TRANSPARENT.into(),
        border: Border::default(),
        ..text_editor::default(theme, status)
    }
}

/// Pinta os links no `text_editor`, que pede uma linha por vez, na ordem.
struct Colored(usize);

impl Highlighter for Colored {
    type Settings = Marked;
    type Highlight = ();
    type Iterator<'a> = std::vec::IntoIter<(std::ops::Range<usize>, ())>;

    fn new(_: &Marked) -> Self {
        Self(0)
    }

    fn update(&mut self, _: &Marked) {
        self.0 = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.0 = self.0.min(line);
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.0 += 1;
        // Um link nunca passa de uma linha para a outra: achar por linha dá os mesmos.
        let found: Vec<_> = links::find(line).into_iter().map(|link| (link.range, ())).collect();
        found.into_iter()
    }

    fn current_line(&self) -> usize {
        self.0
    }
}

/// O parágrafo igual ao do `text_editor`, em que o link `i` é o trecho `2 * i + 1`.
fn paragraph(marked: &Marked, font: Font, width: f32) -> Paragraph {
    let (text, links) = &*marked.0;
    let mut spans: Vec<Span<'_, (), Font>> = Vec::with_capacity(links.len() * 2 + 1);
    let mut from = 0;
    for link in links {
        spans.push(Span::new(&text[from..link.range.start]));
        spans.push(Span::new(&text[link.range.clone()]));
        from = link.range.end;
    }
    spans.push(Span::new(&text[from..]));
    Paragraph::with_spans(shape(spans.as_slice(), font, width))
}

fn shape<T>(content: T, font: Font, width: f32) -> core_text::Text<T, Font> {
    core_text::Text {
        content,
        bounds: Size::new(width, f32::INFINITY),
        size: Pixels(SIZE),
        line_height: LineHeight::Absolute(Pixels(LINE)),
        font,
        align_x: Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::WordOrGlyph,
    }
}

/// Os retângulos do link `i`, um por linha que ele ocupa.
fn places(paragraph: &Paragraph, i: usize) -> Vec<Rectangle> {
    paragraph.span_bounds(2 * i + 1)
}

struct Linked<'a> {
    marked: &'a Marked,
    editor: Element<'a, Msg>,
}

#[derive(Default)]
struct State {
    shaped: Option<(Marked, Paragraph)>,
    /// O link em que o botão esquerdo desceu, e onde.
    pressed: Option<(usize, Point)>,
}

impl Linked<'_> {
    /// O link embaixo do mouse.
    fn under(&self, tree: &Tree, layout: Layout<'_>, cursor: Cursor) -> Option<usize> {
        let at = cursor.position_in(layout.bounds())?;
        let (_, paragraph) = tree.state.downcast_ref::<State>().shaped.as_ref()?;
        (0..self.marked.0.1.len()).find(|i| places(paragraph, *i).iter().any(|r| r.contains(at)))
    }
}

impl Widget<Msg, iced::Theme, iced::Renderer> for Linked<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.editor)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.editor));
    }

    fn size(&self) -> Size<Length> {
        self.editor.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = self.editor.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        let (font, width) = (renderer.default_font(), node.size().width);
        let shaped = &mut tree.state.downcast_mut::<State>().shaped;
        match shaped {
            Some((marked, paragraph)) if marked == self.marked => {
                match paragraph.compare(shape((), font, width)) {
                    Difference::None => {}
                    Difference::Bounds => paragraph.resize(Size::new(width, f32::INFINITY)),
                    Difference::Shape => *paragraph = self::paragraph(marked, font, width),
                }
            }
            _ => *shaped = Some((self.marked.clone(), paragraph(self.marked, font, width))),
        }
        layout::Node::with_children(node.size(), vec![node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Msg>,
        viewport: &Rectangle,
    ) {
        use mouse::Event::{ButtonPressed, ButtonReleased};

        let links = &self.marked.0.1;
        match event {
            Event::Mouse(ButtonPressed(Button::Right)) => {
                if let Some(i) = self.under(tree, layout, cursor) {
                    shell.publish(Msg::Link(LinkMsg::Menu(links[i].clone())));
                    shell.capture_event();
                }
            }
            Event::Mouse(ButtonPressed(Button::Left)) => {
                let pressed = self.under(tree, layout, cursor).zip(cursor.position());
                tree.state.downcast_mut::<State>().pressed = pressed;
            }
            Event::Mouse(ButtonReleased(Button::Left)) => {
                let pressed = tree.state.downcast_mut::<State>().pressed.take();
                if let Some((i, from)) = pressed
                    && cursor.position().is_some_and(|at| at.distance(from) <= CLICK_SLACK)
                    && self.under(tree, layout, cursor) == Some(i)
                {
                    shell.publish(Msg::Link(LinkMsg::Follow(links[i].clone())));
                }
            }
            _ => {}
        }
        // O `text_editor` recebe tudo, para a seleção poder começar e acabar num link.
        let inner = layout.children().next().unwrap_or(layout);
        self.editor.as_widget_mut().update(
            &mut tree.children[0],
            event,
            inner,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.under(tree, layout, cursor).is_some() {
            return mouse::Interaction::Pointer;
        }
        let inner = layout.children().next().unwrap_or(layout);
        self.editor.as_widget().mouse_interaction(
            &tree.children[0],
            inner,
            cursor,
            viewport,
            renderer,
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let inner = layout.children().next().unwrap_or(layout);
        self.editor.as_widget_mut().operate(&mut tree.children[0], inner, renderer, operation);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if !bounds.intersects(viewport) {
            return;
        }
        let inner = layout.children().next().unwrap_or(layout);
        let child = &tree.children[0];
        self.editor.as_widget().draw(child, renderer, theme, style, inner, cursor, viewport);
        let Some((_, paragraph)) = &tree.state.downcast_ref::<State>().shaped else { return };
        let origin = Vector::new(bounds.x, bounds.y + UNDERLINE);
        for place in (0..self.marked.0.1.len()).flat_map(|i| places(paragraph, i)) {
            let line = Rectangle { height: 1.0, ..place } + origin;
            let quad = renderer::Quad { bounds: line, ..renderer::Quad::default() };
            renderer.fill_quad(quad, theme::c().accent_text);
        }
    }
}

impl Chat {
    pub(super) fn on_link(&mut self, msg: LinkMsg) -> Task<Msg> {
        match msg {
            // O endereço que engana o olho abre o menu, que mostra o site de verdade.
            LinkMsg::Follow(link) if link.real_site.is_none() => return open(link.url),
            LinkMsg::Follow(link) | LinkMsg::Menu(link) => {
                self.link_menu = Some((link, self.cursor));
            }
            LinkMsg::Open(url) => {
                self.link_menu = None;
                return open(url);
            }
            LinkMsg::Opened(Ok(())) => {}
            LinkMsg::Opened(Err(err)) => {
                log::warn!("link: o navegador não abriu ({err})");
                self.notify("Não deu para abrir o navegador. Copie o link pelo botão direito.");
            }
            LinkMsg::Copy(url) => {
                self.link_menu = None;
                self.toast = Some(("Link copiado".to_owned(), Instant::now() + TOAST_TTL));
                return iced::clipboard::write(url);
            }
        }
        Task::none()
    }

    /// O menu do botão direito num link.
    pub(super) fn link_menu_view(&self) -> Option<Element<'_, Msg>> {
        let (link, at) = self.link_menu.as_ref()?;
        let warning = if link.real_site.is_some() { 64.0 } else { 0.0 };
        Some(menu_at(*at, 16.0 + 2.0 * (MENU_ROW + 2.0) + warning, move || {
            let real = link.real_site.as_deref().map(|site| {
                let label = text("Este link abre outro site:").size(12).color(theme::c().muted);
                let site = text(site).font(bold()).wrapping(Wrapping::WordOrGlyph);
                container(column![label, site].spacing(2)).padding([4, 8])
            });
            column![]
                .push(real)
                .push(menu_item("Abrir link", Msg::Link(LinkMsg::Open(link.url.clone()))))
                .push(menu_item("Copiar link", Msg::Link(LinkMsg::Copy(link.url.clone()))))
                .spacing(2)
                .into()
        }))
    }
}

/// Abre o endereço no navegador padrão. Fora da thread da interface: o Windows pode demorar.
fn open(url: String) -> Task<Msg> {
    let open = tokio::task::spawn_blocking(move || open::that_detached(url));
    Task::perform(open, |opened| {
        let opened = opened.map_err(|err| err.to_string());
        Msg::Link(LinkMsg::Opened(opened.and_then(|o| o.map_err(|err| err.to_string()))))
    })
}

#[cfg(test)]
mod tests {
    use iced::{
        advanced::{clipboard, graphics, renderer::Headless as _},
        futures::executor::block_on,
    };
    use text_editor::{Action, Edit};
    use uuid::Uuid;

    use super::*;

    const WIDTH: f32 = 300.0;
    const ID: MessageId = MessageId(Uuid::from_u128(1));

    fn renderer() -> iced::Renderer {
        let font = include_bytes!("../../assets/atkinson-regular.ttf").as_slice();
        graphics::text::font_system().write().expect("fontes").load_font(font.into());
        let new = iced::Renderer::new(theme::BODY, Pixels(SIZE), Some("tiny-skia"));
        block_on(new).expect("renderizador")
    }

    /// Um texto na tela, sem janela: recebe os eventos do mouse e guarda o que o widget pediu.
    struct Screen<'a> {
        view: Element<'a, Msg>,
        tree: Tree,
        node: layout::Node,
        renderer: iced::Renderer,
        asked: Vec<Msg>,
    }

    impl<'a> Screen<'a> {
        fn new(words: &'a Words) -> Self {
            let (view, renderer) = (words.view(ID), renderer());
            let tree = Tree::new(&view);
            let node = layout::Node::default();
            let mut screen = Self { view, tree, node, renderer, asked: Vec::new() };
            screen.lay(WIDTH);
            screen
        }

        fn lay(&mut self, width: f32) {
            let limits = layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY));
            self.node = self.view.as_widget_mut().layout(&mut self.tree, &self.renderer, &limits);
        }

        /// O meio da linha `line` do link `i`.
        fn link(&self, i: usize, line: usize) -> Point {
            let (_, paragraph) = self.tree.state.downcast_ref::<State>().shaped.as_ref().unwrap();
            places(paragraph, i)[line].center()
        }

        fn mouse(&mut self, event: mouse::Event, at: Point) -> &mut Self {
            let mut shell = Shell::new(&mut self.asked);
            self.view.as_widget_mut().update(
                &mut self.tree,
                &Event::Mouse(event),
                Layout::new(&self.node),
                Cursor::Available(at),
                &self.renderer,
                &mut clipboard::Null,
                &mut shell,
                &Rectangle::with_size(Size::INFINITE),
            );
            self
        }

        fn drag(&mut self, from: Point, to: Point) -> Vec<String> {
            self.mouse(mouse::Event::ButtonPressed(Button::Left), from);
            self.mouse(mouse::Event::CursorMoved { position: to }, to);
            self.mouse(mouse::Event::ButtonReleased(Button::Left), to);
            self.links()
        }

        fn click(&mut self, at: Point) -> Vec<String> {
            self.drag(at, at)
        }

        /// Os links que o widget pediu para abrir ou para o menu.
        fn links(&mut self) -> Vec<String> {
            self.asked
                .drain(..)
                .filter_map(|msg| match msg {
                    Msg::Link(LinkMsg::Follow(link)) => Some(link.url),
                    Msg::Link(LinkMsg::Menu(link)) => Some(format!("menu {}", link.url)),
                    _ => None,
                })
                .collect()
        }

        fn pointer(&self, at: Point) -> mouse::Interaction {
            self.view.as_widget().mouse_interaction(
                &self.tree,
                Layout::new(&self.node),
                Cursor::Available(at),
                &Rectangle::with_size(Size::INFINITE),
                &self.renderer,
            )
        }
    }

    #[test]
    fn a_click_opens_the_link_under_the_mouse() {
        let words = Words::new("veja https://a.com/x\ne www.b.com.br, ok?");
        let mut screen = Screen::new(&words);
        let (first, second) = (screen.link(0, 0), screen.link(1, 0));
        assert_eq!(screen.click(first), ["https://a.com/x"]);
        assert_eq!(screen.click(second), ["https://www.b.com.br/"]);
        assert!(screen.click(Point::new(5.0, 5.0)).is_empty());
        assert!(screen.click(Point::new(WIDTH - 5.0, 5.0)).is_empty());
        assert_eq!(screen.pointer(first), mouse::Interaction::Pointer);
        assert_eq!(screen.pointer(Point::new(5.0, 5.0)), mouse::Interaction::Text);
    }

    #[test]
    fn selecting_over_a_link_does_not_open_it() {
        let words = Words::new("https://a.com/comprido https://b.com");
        let mut screen = Screen::new(&words);
        let (first, second) = (screen.link(0, 0), screen.link(1, 0));
        assert!(screen.drag(first, first + Vector::new(30.0, 0.0)).is_empty());
        assert!(screen.drag(first, second).is_empty());
        // Soltar num link o que começou fora dele também não abre.
        assert!(screen.drag(Point::new(WIDTH - 1.0, 5.0), first).is_empty());
        // A mão treme um pouco, e ainda é um clique.
        assert_eq!(screen.drag(first, first + Vector::new(2.0, 1.0)).len(), 1);
    }

    #[test]
    fn the_right_button_opens_the_menu_only_on_a_link() {
        let words = Words::new("veja https://a.com/x");
        let mut screen = Screen::new(&words);
        let right = mouse::Event::ButtonPressed(Button::Right);
        let at = screen.link(0, 0);
        assert_eq!(screen.mouse(right, at).links(), ["menu https://a.com/x"]);
        assert!(screen.mouse(right, Point::new(5.0, 5.0)).links().is_empty());
    }

    #[test]
    fn a_long_link_breaks_and_opens_from_any_line() {
        let url = format!("https://a.com/{}", "x".repeat(200));
        let words = Words::new(&url);
        let mut screen = Screen::new(&words);
        let tall = screen.node.size().height;
        assert!(tall >= 3.0 * LINE, "{tall}");
        let last = screen.link(0, 2);
        assert_eq!(screen.click(last), [url.as_str()]);
        // A janela mudou de largura: os lugares mudam com ela.
        screen.lay(2.0 * WIDTH);
        assert!(screen.node.size().height < tall);
        let wide = screen.link(0, 1);
        assert!(wide.x > 0.75 * WIDTH);
        assert_eq!(screen.click(wide).len(), 1);
    }

    #[test]
    fn the_hidden_paragraph_breaks_lines_like_the_text_on_screen() {
        let text = "Olha a página https://pt.wikipedia.org/wiki/Rust_(linguagem), que é boa.\n\n\
                    Depois vem www.exemplo.com.br/uma/coisa/bem/comprida?e=1 e mais texto 🎉 aqui.";
        let words = Words::new(text);
        let mut screen = Screen::new(&words);
        for width in (40..700).step_by(20) {
            screen.lay(width as f32);
            let (_, paragraph) = screen.tree.state.downcast_ref::<State>().shaped.as_ref().unwrap();
            assert_eq!(paragraph.min_bounds().height, screen.node.size().height, "{width}");
        }
    }

    #[test]
    fn the_widget_notices_another_message_in_its_place() {
        let (old, new) = (Words::new("https://a.com"), Words::new("oi, https://b.com"));
        let mut screen = Screen::new(&old);
        screen.view = new.view(ID);
        screen.tree.diff(&screen.view);
        screen.lay(WIDTH);
        let at = screen.link(0, 0);
        assert_eq!(screen.click(at), ["https://b.com/"]);
        // O destaque recomeça da primeira linha.
        let mut colored = Colored::new(&old.marked);
        colored.highlight_line("https://a.com");
        assert_eq!(colored.current_line(), 1);
        assert!(old.marked != Words::new("https://a.com").marked);
        colored.update(&new.marked);
        assert_eq!(colored.current_line(), 0);
    }

    #[test]
    fn message_text_can_be_selected_but_not_edited() {
        let mut words = Words::new("olá mundo");
        words.select(Action::Edit(Edit::Insert('x')));
        words.select(Action::Edit(Edit::Delete));
        assert_eq!(words.content.text(), "olá mundo");
        words.select(Action::SelectAll);
        assert_eq!(words.content.selection().as_deref(), Some("olá mundo"));
    }

    #[test]
    fn a_link_to_another_site_asks_before_opening() {
        let me = User {
            id: UserId(Uuid::from_u128(1)),
            username: "ana".into(),
            display_name: "Ana".into(),
            avatar: None,
            status: Default::default(),
        };
        let (mut chat, _) = Chat::new(ApiClient::new("http://localhost:1"), me);
        // O primeiro "а" é cirílico.
        let link = links::find("https://\u{430}pple.com").remove(0);
        let _ = chat.on_link(LinkMsg::Follow(link.clone()));
        assert_eq!(chat.link_menu.as_ref().map(|(open, _)| open), Some(&link));
        assert!(chat.link_menu_view().is_some());
        let _ = chat.on_link(LinkMsg::Copy(link.url));
        assert!(chat.link_menu.is_none());
    }
}
