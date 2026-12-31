//! Refaz a imagem que uma pessoa mandou, para os outros abrirem sem risco (ADR 0006). Sai só o que
//! foi gerado aqui, a partir dos pixels: metadados e bytes escondidos ficam para trás.

use std::io::Cursor;

use image::{
    DynamicImage, ImageDecoder, RgbImage,
    codecs::jpeg::{JpegDecoder, JpegEncoder},
    imageops::{self, FilterType},
};
use proto::image::{JPEG_QUALITY, MAX_BYTES, THUMB_SIDE, fits};

/// O maior arquivo gerado. Ele é parecido com o que chegou, a não ser num feito para inchar.
const OUT_BYTES: usize = MAX_BYTES * 2;

const NOT_A_PICTURE: &str = "não consegui ler essa imagem";
const TOO_BIG: &str = "a imagem é grande demais";

/// A imagem refeita, em JPEG, e a miniatura dela.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub jpeg: Vec<u8>,
    pub thumb: Vec<u8>,
}

/// Abre o JPEG que o app mandou e gera os dois. Pesado: rode fora das threads do servidor.
pub fn remake(sent: &[u8]) -> Result<Picture, &'static str> {
    if !is_plain_jpeg(sent) {
        return Err(NOT_A_PICTURE);
    }
    let decoder = JpegDecoder::new(Cursor::new(sent)).map_err(|_| NOT_A_PICTURE)?;
    let (width, height) = decoder.dimensions();
    // O decodificador reserva a memória pelo que o cabeçalho diz: esta é a única barreira.
    if !fits(width, height) {
        return Err(TOO_BIG);
    }
    let pixels = DynamicImage::from_decoder(decoder).map_err(|_| NOT_A_PICTURE)?.into_rgb8();
    let jpeg = encode(&pixels)?;
    if !can_keep(jpeg.len()) {
        return Err(TOO_BIG);
    }
    let (w, h) = thumb_size(width, height);
    let thumb = encode(&imageops::resize(&pixels, w, h, FilterType::Triangle))?;
    Ok(Picture { width, height, jpeg, thumb })
}

fn can_keep(bytes: usize) -> bool {
    bytes <= OUT_BYTES
}

/// O tamanho da miniatura: na proporção da imagem, e o dela mesma se já for pequena.
fn thumb_size(width: u32, height: u32) -> (u32, u32) {
    let longest = width.max(height).max(THUMB_SIDE);
    let side = |v: u32| (v * THUMB_SIDE / longest).max(1);
    (side(width), side(height))
}

fn encode(pixels: &RgbImage) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(pixels)
        .map_err(|_| NOT_A_PICTURE)?;
    Ok(out)
}

/// Um JPEG como o app gera: sequencial, de uma passada só e sem nada depois do fim. Os outros são
/// recusados antes de abrir: um progressivo de poucos MB pode pedir minutos de processador.
fn is_plain_jpeg(bytes: &[u8]) -> bool {
    const START: [u8; 2] = [0xff, 0xd8];
    const END: [u8; 2] = [0xff, 0xd9];
    let Some(mut rest) = bytes.strip_prefix(&START).and_then(|b| b.strip_suffix(&END)) else {
        return false;
    };
    let mut frames = 0;
    loop {
        let [0xff, marker, high, low, ..] = *rest else { return false };
        let Some(after) = rest.get(2 + usize::from(u16::from_be_bytes([high, low]))..) else {
            return false;
        };
        rest = after;
        match marker {
            // O quadro sequencial.
            0xc0 => frames += 1,
            // As tabelas, os metadados (que não passam daqui) e o comentário.
            0xc4 | 0xdb | 0xe0..=0xef | 0xfe => {}
            // Os pixels vão até o fim. Neles, um 0xff é sempre seguido de zero: outro valor é um
            // marcador, de outra passada ou de outra imagem.
            0xda => {
                let marker = rest.windows(2).any(|pair| pair[0] == 0xff && pair[1] != 0);
                return frames == 1 && !marker && rest.last() != Some(&0xff);
            }
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgb;

    use super::*;

    fn picture(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            let shade = |v: u32| u8::try_from(v % 256).unwrap();
            Rgb([shade(x), shade(y), shade(x + y)])
        })
    }

    fn jpeg(width: u32, height: u32) -> Vec<u8> {
        encode(&picture(width, height)).unwrap()
    }

    fn size(jpeg: &[u8]) -> (u32, u32) {
        JpegDecoder::new(Cursor::new(jpeg)).unwrap().dimensions()
    }

    /// `jpeg` com um pedaço a mais logo no começo, como o EXIF de uma câmera.
    fn with_segment(jpeg: &[u8], marker: u8, body: &[u8]) -> Vec<u8> {
        let length = u16::try_from(body.len() + 2).unwrap().to_be_bytes();
        [&jpeg[..2], &[0xff, marker], &length, body, &jpeg[2..]].concat()
    }

    #[test]
    fn a_big_picture_gets_a_smaller_thumb() {
        let made = remake(&jpeg(1280, 720)).unwrap();
        assert_eq!((made.width, made.height), (1280, 720));
        assert_eq!(size(&made.jpeg), (1280, 720));
        assert_eq!(size(&made.thumb), (640, 360));
        assert_eq!(size(&remake(&jpeg(300, 1280)).unwrap().thumb), (150, 640));
        assert_eq!(size(&remake(&jpeg(4096, 2)).unwrap().thumb), (640, 1), "nunca some");
    }

    #[test]
    fn a_small_picture_is_its_own_thumb() {
        for (w, h) in [(THUMB_SIDE, 10), (10, THUMB_SIDE), (1, 1)] {
            let made = remake(&jpeg(w, h)).unwrap();
            assert_eq!(size(&made.thumb), (w, h));
            assert_eq!(made.thumb, made.jpeg);
        }
        assert_eq!(size(&remake(&jpeg(THUMB_SIDE + 1, 10)).unwrap().thumb).0, THUMB_SIDE);
    }

    #[test]
    fn the_colors_survive() {
        let blue = RgbImage::from_pixel(64, 64, Rgb([20, 60, 200]));
        let made = remake(&encode(&blue).unwrap()).unwrap();
        let out = image::load_from_memory(&made.jpeg).unwrap().into_rgb8();
        let Rgb([r, g, b]) = *out.get_pixel(30, 30);
        assert!(r.abs_diff(20) < 4 && g.abs_diff(60) < 4 && b.abs_diff(200) < 4, "{r} {g} {b}");
    }

    #[test]
    fn metadata_does_not_reach_the_others() {
        let exif = with_segment(&jpeg(50, 40), 0xe1, b"Exif\0\0-23.5505,-46.6333");
        let comment = with_segment(&exif, 0xfe, b"PK\x03\x04 <script>");
        let made = remake(&comment).unwrap();
        for out in [made.jpeg, made.thumb] {
            assert!(!out.windows(4).any(|w| w == b"Exif" || w == b"-46." || w == b"PK\x03\x04"));
        }
    }

    #[test]
    fn a_size_the_header_lies_about_is_refused_before_the_pixels() {
        // O quadro (0xffc0) guarda a altura e a largura depois do tamanho e da precisão.
        let mut bomb = jpeg(16, 16);
        let frame = bomb.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        bomb[frame + 5..frame + 9].copy_from_slice(&[0x13, 0x88, 0x13, 0x88]);
        assert_eq!(remake(&bomb).err(), Some(TOO_BIG), "5000 x 5000");
    }

    #[test]
    fn a_picture_that_swells_when_remade_is_refused() {
        assert!(can_keep(MAX_BYTES + MAX_BYTES / 2), "crescer um pouco é normal");
        assert!(can_keep(OUT_BYTES) && !can_keep(OUT_BYTES + 1) && !can_keep(OUT_BYTES * 2));
    }

    #[test]
    fn only_the_plain_jpeg_of_the_app_opens() {
        let good = jpeg(40, 30);
        assert!(is_plain_jpeg(&good));
        let refused = |bytes: &[u8], why: &str| {
            assert_eq!(remake(bytes).err(), Some(NOT_A_PICTURE), "{why}");
        };
        refused(b"", "vazio");
        refused(&[0xff, 0xd8, 0xff, 0xd9], "sem nada dentro");
        refused(b"\x89PNG\r\n\x1a\n", "outro formato");
        refused(b"MZ\x90\0", "um programa");
        refused(b"<svg xmlns='http://www.w3.org/2000/svg'/>", "SVG");
        refused(&good[..good.len() - 2], "cortado");
        refused(&[&good[..], b"PK\x03\x04"].concat(), "um ZIP depois do fim");
        refused(&[&good[..], &good[..]].concat(), "duas imagens");

        let frame = good.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        let mut progressive = good.clone();
        progressive[frame + 1] = 0xc2;
        refused(&progressive, "progressivo");
        // Outra passada nos mesmos pixels.
        let scan = good.windows(2).position(|w| w == [0xff, 0xda]).unwrap();
        let again = [&good[..good.len() - 2], &good[scan..]].concat();
        refused(&again, "duas passadas");
        let length = usize::from(u16::from_be_bytes([good[frame + 2], good[frame + 3]]));
        let twice = [&good[..frame], &good[frame..frame + 2 + length], &good[frame..]].concat();
        refused(&twice, "dois quadros");
        let no_frame = [&good[..frame], &good[frame + 2 + length..]].concat();
        refused(&no_frame, "sem quadro");
        let mut long = with_segment(&good, 0xe1, b"x");
        long[4..6].copy_from_slice(&[0xff, 0xff]);
        refused(&long, "um pedaço maior que o arquivo");
        let mut open_end = good[..good.len() - 2].to_vec();
        open_end.extend([0xff, 0xff, 0xd9]);
        refused(&open_end, "um marcador colado no fim");
    }
}
