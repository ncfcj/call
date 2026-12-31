//! O recorte da foto e do banner do perfil: onde ele está e até onde pode ir. Só contas, em pixels
//! da imagem original; quem desenha e quem corta usam as mesmas.

/// O maior zoom: numa foto de celular reduzida a 2048 px, ainda sobram os 256 px do recorte.
pub const ZOOM_MAX: f32 = 6.0;

/// Um retângulo de proporção fixa dentro de uma imagem, que nunca sai dela.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    width: f32,
    height: f32,
    /// A largura do recorte dividida pela altura.
    ratio: f32,
    zoom: f32,
    /// O centro do recorte.
    center: (f32, f32),
}

/// O recorte em pixels inteiros: o canto e o tamanho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Crop {
    /// O maior recorte com `ratio` vezes mais largura que altura, no meio da imagem.
    #[allow(clippy::cast_precision_loss)] // os lados cabem em 24 bits
    pub fn new(width: u32, height: u32, ratio: f32) -> Self {
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        Self { width, height, ratio, zoom: 1.0, center: (width / 2.0, height / 2.0) }
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    fn size(&self) -> (f32, f32) {
        let width = self.width.min(self.height * self.ratio) / self.zoom;
        (width, width / self.ratio)
    }

    /// Aproxima (até [`ZOOM_MAX`]) ou afasta, sem mudar o centro, a não ser que ele não caiba mais.
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(1.0, ZOOM_MAX);
        self.keep_inside();
    }

    /// Arrasta a imagem `(dx, dy)` pontos, num quadro que mostra o recorte com `frame` pontos de
    /// largura: a imagem acompanha o mouse, então o recorte vai para o outro lado.
    pub fn drag(&mut self, dx: f32, dy: f32, frame: f32) {
        let scale = self.size().0 / frame.max(1.0);
        self.center.0 -= dx * scale;
        self.center.1 -= dy * scale;
        self.keep_inside();
    }

    fn keep_inside(&mut self) {
        let (width, height) = self.size();
        self.center.0 = self.center.0.clamp(width / 2.0, self.width - width / 2.0);
        self.center.1 = self.center.1.clamp(height / 2.0, self.height - height / 2.0);
    }

    /// O recorte em pixels, sempre inteiro dentro da imagem.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // de 0 ao lado da imagem
    pub fn area(&self) -> Area {
        let (width, height) = self.size();
        let (width, height) = (width.floor().max(1.0), height.floor().max(1.0));
        // O `keep_inside` já garante que o canto cai dentro da imagem.
        let corner = |center: f32, side: f32| (center - side / 2.0).round();
        Area {
            x: corner(self.center.0, width) as u32,
            y: corner(self.center.1, height) as u32,
            width: width as u32,
            height: height as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: u32, y: u32, side: u32) -> Area {
        Area { x, y, width: side, height: side }
    }

    #[test]
    fn starts_with_the_largest_square_in_the_middle() {
        assert_eq!(Crop::new(400, 200, 1.0).area(), square(100, 0, 200));
        assert_eq!(Crop::new(200, 400, 1.0).area(), square(0, 100, 200));
        assert_eq!(Crop::new(1, 1, 1.0).area(), square(0, 0, 1));
        assert_eq!(Crop::new(0, 0, 1.0).area(), square(0, 0, 1));
    }

    #[test]
    fn zoom_keeps_the_center_and_has_limits() {
        let mut crop = Crop::new(400, 200, 1.0);
        crop.set_zoom(2.0);
        assert_eq!(crop.area(), square(150, 50, 100));
        crop.set_zoom(99.0);
        assert_eq!((crop.zoom(), crop.area().width), (ZOOM_MAX, 33));
        crop.set_zoom(0.0);
        assert_eq!((crop.zoom(), crop.area().width), (1.0, 200));
    }

    #[test]
    fn the_image_follows_the_mouse() {
        // Num quadro de 100 pontos, o recorte de 200 px anda 2 px a cada ponto.
        let mut crop = Crop::new(400, 200, 1.0);
        crop.drag(10.0, 0.0, 100.0);
        assert_eq!(crop.area(), square(80, 0, 200));
        crop.set_zoom(2.0);
        crop.drag(-10.0, 20.0, 100.0);
        assert_eq!(crop.area(), square(140, 30, 100));
        let mut tall = Crop::new(200, 400, 1.0);
        tall.drag(0.0, 10.0, 100.0);
        assert_eq!(tall.area(), square(0, 80, 200));
    }

    #[test]
    fn dragging_past_the_edge_does_not_accumulate() {
        let mut crop = Crop::new(400, 200, 1.0);
        crop.set_zoom(2.0);
        crop.drag(-9999.0, -9999.0, 100.0);
        crop.drag(10.0, 10.0, 100.0);
        assert_eq!(crop.area(), square(290, 90, 100), "volta no mesmo instante");
    }

    #[test]
    fn tiny_images_stay_inside_too() {
        for (width, height) in [(1, 1), (3, 1), (1, 3), (5, 7), (301, 299)] {
            for (ratio, zoom) in [(1.0, 1.0), (1.0, 3.3), (3.0, 1.0), (3.0, 1.7), (3.0, ZOOM_MAX)] {
                for far in [-9999.0, 9999.0] {
                    let mut crop = Crop::new(width, height, ratio);
                    crop.set_zoom(zoom);
                    crop.drag(far, far, 100.0);
                    let area = crop.area();
                    assert!(area.width >= 1 && area.height >= 1, "{crop:?}");
                    assert!(area.x + area.width <= width, "{crop:?}");
                    assert!(area.y + area.height <= height, "{crop:?}");
                }
            }
        }
    }

    #[test]
    fn a_banner_is_wider_than_tall() {
        let mut crop = Crop::new(600, 400, 3.0);
        assert_eq!(crop.area(), Area { x: 0, y: 100, width: 600, height: 200 });
        // Num quadro de 300 pontos de largura, cada ponto vale 2 px nos dois sentidos.
        crop.drag(50.0, 20.0, 300.0);
        assert_eq!(
            crop.area(),
            Area { x: 0, y: 60, width: 600, height: 200 },
            "sem folga dos lados"
        );
        crop.set_zoom(2.0);
        assert_eq!(crop.area(), Area { x: 150, y: 110, width: 300, height: 100 });
        let low = Crop::new(900, 100, 3.0);
        assert_eq!(low.area(), Area { x: 300, y: 0, width: 300, height: 100 });
    }

    #[test]
    fn never_leaves_the_image() {
        let mut crop = Crop::new(400, 200, 1.0);
        crop.set_zoom(2.0);
        crop.drag(-9999.0, -9999.0, 100.0);
        assert_eq!(crop.area(), square(300, 100, 100));
        // Afastar com o recorte no canto o traz de volta para dentro.
        crop.set_zoom(1.0);
        assert_eq!(crop.area(), square(200, 0, 200));
        crop.drag(9999.0, 9999.0, 100.0);
        assert_eq!(crop.area(), square(0, 0, 200));
    }
}
