//! As imagens das mensagens fora da tela: preparar as que a pessoa escolhe, cola ou arrasta, e
//! abrir as que chegam. Tudo aqui é pesado: rode fora da thread da interface.

use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
};

use arboard::Clipboard;
use call_core::picture::upload_size;
use iced::widget::image::Handle;
use image::{
    DynamicImage, ImageFormat, ImageReader, Limits, RgbImage, RgbaImage,
    codecs::jpeg::JpegEncoder,
    imageops::{self, FilterType},
};
use proto::{
    MessageImage,
    image::{JPEG_QUALITY, MAX_BYTES, THUMB_SIDE, fits},
};

use crate::photos;

/// O lado da prévia na caixa de mensagem, com folga para a escala do Windows.
const PREVIEW_SIDE: u32 = 160;
/// A memória de uma imagem do maior tamanho, com folga para o decodificador.
const OPEN_BYTES: u64 = 128 * 1024 * 1024;
const UNREADABLE: &str = "Não consegui preparar essa imagem.";

/// Uma imagem pronta para subir, no formato de `proto::image`.
#[derive(Debug)]
pub struct Prepared {
    pub jpeg: Vec<u8>,
    pub preview: Handle,
}

impl Prepared {
    /// O que é transparente fica branco: o JPEG não guarda a transparência.
    fn new(image: DynamicImage) -> Result<Self, String> {
        let image = match image.color().has_alpha() {
            true => photos::flatten(&image, iced::Color::WHITE),
            false => image.into_rgb8(),
        };
        let (mut width, mut height) = upload_size(image.width(), image.height());
        loop {
            let small = match (width, height) == image.dimensions() {
                true => None,
                false => Some(imageops::resize(&image, width, height, FilterType::Triangle)),
            };
            let small = small.as_ref().unwrap_or(&image);
            let jpeg = encode(small)?;
            if jpeg.len() <= MAX_BYTES {
                return Ok(Self { jpeg, preview: preview(small) });
            }
            // Menor, e não com menos qualidade: texto borrado é pior que texto pequeno.
            (width, height) = ((width * 3 / 4).max(1), (height * 3 / 4).max(1));
        }
    }
}

fn encode(image: &RgbImage) -> Result<Vec<u8>, String> {
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode_image(image).map_err(|err| {
        log::warn!("imagem: não virou JPEG ({err})");
        UNREADABLE
    })?;
    Ok(jpeg)
}

fn preview(image: &RgbImage) -> Handle {
    let (w, h) = image.dimensions();
    let longest = w.max(h).max(PREVIEW_SIDE);
    let side = |v: u32| (v * PREVIEW_SIDE / longest).max(1);
    handle(imageops::resize(image, side(w), side(h), FilterType::Triangle).into())
}

fn handle(image: DynamicImage) -> Handle {
    let pixels = image.into_rgba8();
    Handle::from_rgba(pixels.width(), pixels.height(), pixels.into_raw())
}

/// Abre o arquivo escolhido, com limites. O erro é a frase para a pessoa.
pub fn from_file(path: &Path) -> Result<Prepared, String> {
    Prepared::new(photos::read(path)?)
}

/// O que há para colar que a caixa de texto não cola.
#[derive(Debug, Clone)]
pub enum Pasted {
    Picture(Result<Arc<Prepared>, String>),
    /// Arquivos copiados no Explorer.
    Files(Vec<PathBuf>),
}

/// Lê a área de transferência. Com texto nela, não há nada a fazer: a caixa de texto o cola.
pub fn from_clipboard() -> Option<Pasted> {
    let mut clipboard =
        Clipboard::new().inspect_err(|err| log::warn!("colar: sem acesso ({err})")).ok()?;
    if clipboard.get_text().is_ok_and(|text| !text.is_empty()) {
        return None;
    }
    if let Ok(files) = clipboard.get().file_list()
        && !files.is_empty()
    {
        return Some(Pasted::Files(files));
    }
    let image = clipboard.get_image().ok()?;
    let size = (u32::try_from(image.width).ok()?, u32::try_from(image.height).ok()?);
    let pixels = RgbaImage::from_raw(size.0, size.1, image.bytes.into_owned())?;
    Some(Pasted::Picture(Prepared::new(pixels.into()).map(Arc::new)))
}

/// Abre a miniatura que o servidor mandou.
pub fn open_thumb(jpeg: &[u8]) -> Result<Handle, String> {
    let image = decode(jpeg)?;
    if image.width().max(image.height()) > THUMB_SIDE {
        return Err(format!("{} por {} pixels", image.width(), image.height()));
    }
    Ok(handle(image))
}

/// Abre a imagem inteira, que precisa ter o tamanho anunciado na mensagem.
pub fn open_full(jpeg: &[u8], wanted: MessageImage) -> Result<Handle, String> {
    let image = decode(jpeg)?;
    if (image.width(), image.height()) != (wanted.width, wanted.height) {
        return Err(format!("{} por {} pixels", image.width(), image.height()));
    }
    Ok(handle(image))
}

/// Só JPEG, e só até o tamanho combinado: o arquivo vem de outra pessoa.
fn decode(jpeg: &[u8]) -> Result<DynamicImage, String> {
    let mut reader = ImageReader::with_format(Cursor::new(jpeg), ImageFormat::Jpeg);
    let mut limits = Limits::default();
    limits.max_alloc = Some(OPEN_BYTES);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(|err| err.to_string())?;
    let (width, height) = image::ImageDecoder::dimensions(&decoder);
    if !fits(width, height) {
        return Err(format!("{width} por {height} pixels"));
    }
    DynamicImage::from_decoder(decoder).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use image::{Rgb, Rgba};
    use proto::ImageId;
    use uuid::Uuid;

    use super::*;

    fn announced(width: u32, height: u32) -> MessageImage {
        MessageImage { id: ImageId(Uuid::nil()), width, height }
    }

    fn opened(prepared: &Prepared) -> RgbImage {
        decode(&prepared.jpeg).unwrap().into_rgb8()
    }

    fn size_of(handle: &Handle) -> (u32, u32) {
        let Handle::Rgba { width, height, .. } = handle else { panic!("{handle:?}") };
        (*width, *height)
    }

    #[test]
    fn a_picture_goes_as_a_jpeg_of_the_same_size() {
        let photo = RgbImage::from_pixel(1920, 1080, Rgb([200, 30, 30]));
        let ready = Prepared::new(photo.into()).unwrap();
        assert_eq!(opened(&ready).dimensions(), (1920, 1080));
        assert_eq!(size_of(&ready.preview), (160, 90));
        let tiny = Prepared::new(RgbImage::new(20, 10).into()).unwrap();
        assert_eq!(size_of(&tiny.preview), (20, 10), "a prévia não amplia");
    }

    #[test]
    fn a_huge_picture_shrinks_to_the_limits() {
        let wide = Prepared::new(RgbImage::new(8192, 100).into()).unwrap();
        assert_eq!(opened(&wide).dimensions(), (4096, 50));
        let mut seed = 1_u32;
        let noise = RgbImage::from_fn(2600, 2600, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [a, b, c, _] = seed.to_be_bytes();
            Rgb([a, b, c])
        });
        let ready = Prepared::new(noise.into()).unwrap();
        assert!(ready.jpeg.len() <= MAX_BYTES, "{} bytes", ready.jpeg.len());
        assert!(opened(&ready).width() < 2600);
    }

    #[test]
    fn transparency_turns_white() {
        let half = RgbaImage::from_fn(64, 64, |x, _| {
            if x < 32 { Rgba([0, 0, 0, 0]) } else { Rgba([10, 200, 30, 255]) }
        });
        let out = opened(&Prepared::new(half.into()).unwrap());
        assert!(out.get_pixel(8, 8).0.iter().all(|v| *v > 250), "{:?}", out.get_pixel(8, 8));
        assert!(out.get_pixel(56, 8).0[1] > 190);
    }

    #[test]
    fn only_the_announced_jpeg_opens() {
        let jpeg = encode(&RgbImage::new(900, 700)).unwrap();
        assert_eq!(size_of(&open_full(&jpeg, announced(900, 700)).unwrap()), (900, 700));
        assert!(open_full(&jpeg, announced(900, 701)).is_err(), "outro tamanho");
        assert!(open_thumb(&jpeg).is_err(), "grande demais para uma miniatura");
        assert!(open_thumb(&encode(&RgbImage::new(THUMB_SIDE, 5)).unwrap()).is_ok());
        assert!(open_full(&jpeg[..200], announced(900, 700)).is_err(), "cortado");
        let mut png = Cursor::new(Vec::new());
        RgbImage::new(9, 9).write_to(&mut png, ImageFormat::Png).unwrap();
        assert!(open_thumb(png.get_ref()).is_err(), "outro formato");
        // O cabeçalho mente: 60 mil por 60 mil.
        let mut bomb = jpeg;
        let frame = bomb.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        bomb[frame + 5..frame + 9].copy_from_slice(&[0xea, 0x60, 0xea, 0x60]);
        assert!(open_full(&bomb, announced(60_000, 60_000)).is_err());
    }

    #[test]
    fn a_file_that_is_no_picture_is_refused() {
        assert!(from_file(Path::new("nao-existe.png")).is_err());
        assert!(from_file(Path::new(file!())).is_err());
    }
}
