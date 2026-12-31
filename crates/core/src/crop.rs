//! O recorte quadrado da foto de perfil: onde ele está e até onde pode ir. Só contas, em pixels da
//! imagem original; quem desenha e quem corta usam as mesmas.

/// O maior zoom: numa foto de celular reduzida a 2048 px, ainda sobram os 256 px do recorte.
pub const ZOOM_MAX: f32 = 6.0;

/// Um quadrado dentro de uma imagem, que nunca sai dela.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    width: f32,
    height: f32,
    zoom: f32,
    /// O centro do quadrado.
    center: (f32, f32),
}

/// O quadrado em pixels inteiros: o canto e o lado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Square {
    pub x: u32,
    pub y: u32,
    pub side: u32,
}

impl Crop {
    /// O maior quadrado, no meio da imagem.
    #[allow(clippy::cast_precision_loss)] // os lados cabem em 24 bits
    pub fn new(width: u32, height: u32) -> Self {
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        Self { width, height, zoom: 1.0, center: (width / 2.0, height / 2.0) }
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    fn side(&self) -> f32 {
        self.width.min(self.height) / self.zoom
    }

    /// Aproxima (até [`ZOOM_MAX`]) ou afasta, sem mudar o centro, a não ser que ele não caiba mais.
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(1.0, ZOOM_MAX);
        self.keep_inside();
    }

    /// Arrasta a imagem `(dx, dy)` pontos, num quadro que mostra o recorte com `frame` pontos de
    /// lado: a imagem acompanha o mouse, então o quadrado vai para o outro lado.
    pub fn drag(&mut self, dx: f32, dy: f32, frame: f32) {
        let scale = self.side() / frame.max(1.0);
        self.center.0 -= dx * scale;
        self.center.1 -= dy * scale;
        self.keep_inside();
    }

    fn keep_inside(&mut self) {
        let half = self.side() / 2.0;
        self.center.0 = self.center.0.clamp(half, self.width - half);
        self.center.1 = self.center.1.clamp(half, self.height - half);
    }

    /// O recorte em pixels, sempre inteiro dentro da imagem.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // de 0 ao lado da imagem
    pub fn square(&self) -> Square {
        let side = self.side().floor().max(1.0);
        // O `keep_inside` já garante que o canto cai dentro da imagem.
        let corner = |center: f32| (center - side / 2.0).round();
        Square {
            x: corner(self.center.0) as u32,
            y: corner(self.center.1) as u32,
            side: side as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_the_largest_square_in_the_middle() {
        assert_eq!(Crop::new(400, 200).square(), Square { x: 100, y: 0, side: 200 });
        assert_eq!(Crop::new(200, 400).square(), Square { x: 0, y: 100, side: 200 });
        assert_eq!(Crop::new(1, 1).square(), Square { x: 0, y: 0, side: 1 });
        assert_eq!(Crop::new(0, 0).square(), Square { x: 0, y: 0, side: 1 });
    }

    #[test]
    fn zoom_keeps_the_center_and_has_limits() {
        let mut crop = Crop::new(400, 200);
        crop.set_zoom(2.0);
        assert_eq!(crop.square(), Square { x: 150, y: 50, side: 100 });
        crop.set_zoom(99.0);
        assert_eq!((crop.zoom(), crop.square().side), (ZOOM_MAX, 33));
        crop.set_zoom(0.0);
        assert_eq!((crop.zoom(), crop.square().side), (1.0, 200));
    }

    #[test]
    fn the_image_follows_the_mouse() {
        // Num quadro de 100 pontos, o recorte de 200 px anda 2 px a cada ponto.
        let mut crop = Crop::new(400, 200);
        crop.drag(10.0, 0.0, 100.0);
        assert_eq!(crop.square(), Square { x: 80, y: 0, side: 200 });
        crop.set_zoom(2.0);
        crop.drag(-10.0, 20.0, 100.0);
        assert_eq!(crop.square(), Square { x: 140, y: 30, side: 100 });
        let mut tall = Crop::new(200, 400);
        tall.drag(0.0, 10.0, 100.0);
        assert_eq!(tall.square(), Square { x: 0, y: 80, side: 200 });
    }

    #[test]
    fn dragging_past_the_edge_does_not_accumulate() {
        let mut crop = Crop::new(400, 200);
        crop.set_zoom(2.0);
        crop.drag(-9999.0, -9999.0, 100.0);
        crop.drag(10.0, 10.0, 100.0);
        assert_eq!(crop.square(), Square { x: 290, y: 90, side: 100 }, "volta no mesmo instante");
    }

    #[test]
    fn tiny_images_stay_inside_too() {
        for (width, height) in [(1, 1), (3, 1), (5, 7), (301, 299)] {
            for zoom in [1.0, 1.7, 3.3, ZOOM_MAX] {
                for far in [-9999.0, 9999.0] {
                    let mut crop = Crop::new(width, height);
                    crop.set_zoom(zoom);
                    crop.drag(far, far, 100.0);
                    let Square { x, y, side } = crop.square();
                    assert!(side >= 1 && x + side <= width && y + side <= height, "{crop:?}");
                }
            }
        }
    }

    #[test]
    fn never_leaves_the_image() {
        let mut crop = Crop::new(400, 200);
        crop.set_zoom(2.0);
        crop.drag(-9999.0, -9999.0, 100.0);
        assert_eq!(crop.square(), Square { x: 300, y: 100, side: 100 });
        // Afastar com o recorte no canto o traz de volta para dentro.
        crop.set_zoom(1.0);
        assert_eq!(crop.square(), Square { x: 200, y: 0, side: 200 });
        crop.drag(9999.0, 9999.0, 100.0);
        assert_eq!(crop.square(), Square { x: 0, y: 0, side: 200 });
    }
}
