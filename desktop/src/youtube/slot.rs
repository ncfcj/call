//! O lugar do vídeo na tela do Call: um retângulo preto que conta à janela do player onde ficar.

use iced::{
    Color, Element, Length, Rectangle, Size,
    advanced::{Layout, Widget, layout, mouse, renderer, widget::Tree},
};

use super::Viewer;

struct Slot<'a> {
    viewer: &'a Viewer,
    size: Size,
}

impl<Message, Theme, Renderer: renderer::Renderer> Widget<Message, Theme, Renderer> for Slot<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(self.size.width.into(), self.size.height.into())
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.size.width, self.size.height)
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        renderer.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, Color::BLACK);
        self.viewer.change(|state| state.bounds = Some(bounds));
    }
}

impl Viewer {
    /// O lugar do vídeo, com `size`. Um por tela: o último desenhado vale.
    pub fn slot<'a, Message: 'a>(&'a self, size: Size) -> Element<'a, Message> {
        Element::new(Slot { viewer: self, size })
    }
}
