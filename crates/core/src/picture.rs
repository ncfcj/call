//! O tamanho das imagens das mensagens: com quanto cada uma sobe e quanto ocupa na conversa.

use proto::image::{MAX_PIXELS, MAX_SIDE, fits};

/// O tamanho em que uma imagem de `width` por `height` sobe: o dela ou, se for grande demais, o
/// maior que o servidor aceita, com a mesma proporção.
pub fn upload_size(width: u32, height: u32) -> (u32, u32) {
    if fits(width, height) {
        return (width, height);
    }
    let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let by_side = f64::from(MAX_SIDE) / w.max(h);
    let by_pixels = (f64::from(MAX_PIXELS) / (w * h)).sqrt();
    let scale = by_side.min(by_pixels);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // de 1 a MAX_SIDE
    let side = |v: f64| (v * scale).floor().max(1.0) as u32;
    (side(w), side(h))
}

/// O tamanho em que uma imagem aparece num espaço de `room` pontos: inteira, na proporção dela e
/// nunca ampliada.
#[allow(clippy::cast_precision_loss)] // os lados cabem em 24 bits
pub fn shown_size(width: u32, height: u32, room: (f32, f32)) -> (f32, f32) {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (room.0 / w).min(room.1 / h).min(1.0);
    ((w * scale).round().max(1.0), (h * scale).round().max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_fits_goes_as_it_is() {
        for size in [(3840, 2160), (1, 1), (MAX_SIDE, 10), (3000, 3000)] {
            assert_eq!(upload_size(size.0, size.1), size);
        }
    }

    #[test]
    fn a_big_picture_shrinks_until_it_fits() {
        assert_eq!(upload_size(8192, 100), (4096, 50), "comprida demais");
        assert_eq!(upload_size(100, 8192), (50, 4096), "alta demais");
        assert_eq!(upload_size(4000, 4000), (3000, 3000), "pixels demais");
        assert_eq!(upload_size(16_384, 1), (4096, 1), "nunca some");
        for size in [(4000, 3000), (16_384, 16_384), (4097, 2197), (5000, 1800)] {
            let (w, h) = upload_size(size.0, size.1);
            assert!(fits(w, h), "{size:?} virou {w} x {h}");
            let shape = f64::from(size.0) / f64::from(size.1);
            assert!((f64::from(w) / f64::from(h) - shape).abs() < 0.01 * shape, "{size:?}");
        }
    }

    #[test]
    fn in_the_conversation_it_fits_the_room_and_never_grows() {
        let room = (400.0, 300.0);
        assert_eq!(shown_size(1600, 900, room), (400.0, 225.0));
        assert_eq!(shown_size(900, 1800, room), (150.0, 300.0));
        assert_eq!(shown_size(40, 30, room), (40.0, 30.0));
        assert_eq!(shown_size(4096, 2, room), (400.0, 1.0), "um risco ainda tem altura");
        assert_eq!(shown_size(2, 4096, room), (1.0, 300.0));
    }
}
