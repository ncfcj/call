//! A flashbang: a tela inteira fica branca, o branco esmaece e a imagem escolhida aparece por baixo
//! dele, some e pronto. Só o administrador do Call joga (`proto::flash`).
//!
//! É um clarão só, sem piscar, e o mouse e o teclado passam direto pelas janelas dele: a pessoa
//! nunca perde o controle do computador.

#![cfg_attr(not(windows), allow(dead_code, reason = "o clarão só aparece no Windows"))]

use std::{io::Cursor, path::Path, time::Duration};

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, codecs::jpeg::JpegEncoder,
    imageops::FilterType,
};
use proto::flash::MAX_BYTES;

/// Os arquivos que o app sabe abrir.
pub const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// O maior lado da imagem enviada.
const MAX_SIDE: u32 = 1920;
/// Abaixo disto, uma imagem que ainda não cabe em [`MAX_BYTES`] é recusada.
const MIN_SIDE: u32 = 240;
/// O maior lado aceito ao abrir um arquivo, e a memória que ele pode gastar.
const OPEN_SIDE: u32 = 16_384;
const OPEN_BYTES: u64 = 512 * 1024 * 1024;

/// O branco cheio, o branco esmaecendo, a imagem sozinha e a imagem esmaecendo.
const WHITE: Duration = Duration::from_millis(900);
const WHITE_FADE: Duration = Duration::from_millis(2600);
const IMAGE: Duration = Duration::from_millis(4000);
const IMAGE_FADE: Duration = Duration::from_millis(600);

/// De quanto em quanto tempo o app olha se a pessoa saiu do jogo em tela cheia.
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// Quanto a tela precisa ficar livre antes do clarão: o Windows ainda está trocando a imagem do
/// monitor, e um jogo carregando sai e volta sozinho.
const SETTLE: Duration = Duration::from_millis(800);

/// Espera a pessoa sair do jogo em tela cheia: o exclusivo taparia o clarão, e no sem borda ele
/// atrapalharia a partida. Com a tela já livre, volta na hora. Devolve se precisou esperar.
fn wait_for_screen(busy: impl Fn() -> bool, sleep: impl Fn(Duration)) -> bool {
    let mut waited = false;
    while busy() {
        waited = true;
        while busy() {
            sleep(LOOK_EVERY);
        }
        sleep(SETTLE);
    }
    waited
}

/// Quanto se vê do branco e da imagem, de 0 a 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    white: u8,
    image: u8,
}

/// O que mostrar `at` depois do começo; `None` quando acabou.
fn frame(at: Duration) -> Option<Frame> {
    let image_at = WHITE + WHITE_FADE + IMAGE;
    if at >= image_at + IMAGE_FADE {
        return None;
    }
    Some(Frame { white: fade(at, WHITE, WHITE_FADE), image: fade(at, image_at, IMAGE_FADE) })
}

/// 255 até `from`; dali, desce até 0 em `over`.
fn fade(at: Duration, from: Duration, over: Duration) -> u8 {
    let left = 1.0 - at.saturating_sub(from).as_secs_f32() / over.as_secs_f32();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "de 0 a 255")]
    let alpha = (left.clamp(0.0, 1.0) * 255.0).round() as u8;
    alpha
}

/// O maior tamanho com a proporção de `image` que cabe em `room`.
fn fit(image: (u32, u32), room: (u32, u32)) -> (u32, u32) {
    let ((w, h), (rw, rh)) = (image, room);
    let (w, h, rw, rh) = (u64::from(w.max(1)), u64::from(h.max(1)), u64::from(rw), u64::from(rh));
    let (fw, fh) = if w * rh > h * rw { (rw, h * rw / w) } else { (w * rh / h, rh) };
    let side = |v: u64| u32::try_from(v).unwrap_or(u32::MAX).max(1);
    (side(fw), side(fh))
}

/// Abre a imagem com limites, já virada como a câmera do celular pediu (EXIF).
pub(crate) fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    let mut reader =
        ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(OPEN_SIDE);
    limits.max_image_height = Some(OPEN_SIDE);
    limits.max_alloc = Some(OPEN_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// Lê o arquivo escolhido e devolve a imagem pronta para mandar: PNG se tem transparência, JPEG se
/// não, sempre dentro de [`MAX_BYTES`].
pub fn prepare(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    encode(&decode(&bytes)?)
}

fn encode(image: &DynamicImage) -> Result<Vec<u8>, String> {
    let transparent =
        image.color().has_alpha() && image.to_rgba8().pixels().any(|pixel| pixel.0[3] < 255);
    let mut side = MAX_SIDE;
    while side >= MIN_SIDE {
        let small = if image.width().max(image.height()) > side {
            image.resize(side, side, FilterType::Triangle)
        } else {
            image.clone()
        };
        let mut out = Vec::new();
        if transparent {
            DynamicImage::from(small.into_rgba8())
                .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        } else {
            JpegEncoder::new_with_quality(&mut out, 85).encode_image(&small.into_rgb8())
        }
        .map_err(|e| e.to_string())?;
        if out.len() <= MAX_BYTES {
            return Ok(out);
        }
        side = side * 3 / 4;
    }
    Err("ela é grande demais".to_owned())
}

/// Mostra a flashbang com esta imagem, numa thread só dela. Num jogo em tela cheia, exclusiva ou
/// sem borda, espera a pessoa sair dele ou trocar de janela. Se uma já está na tela ou esperando, ignora.
#[cfg_attr(not(windows), allow(clippy::needless_pass_by_value, reason = "a thread fica com ela"))]
pub fn show(bytes: Vec<u8>) {
    #[cfg(windows)]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        static SHOWING: AtomicBool = AtomicBool::new(false);
        if SHOWING.swap(true, Ordering::SeqCst) {
            return;
        }
        let thread = std::thread::Builder::new().name("flashbang".into()).spawn(move || {
            if wait_for_screen(windows::in_game, std::thread::sleep) {
                log::info!("flashbang: esperou a tela cheia acabar");
            }
            let shown = decode(&bytes)
                .and_then(|image| windows::show(&image).map_err(|err| err.to_string()));
            if let Err(err) = shown {
                log::warn!("flashbang: não apareceu ({err})");
            }
            SHOWING.store(false, Ordering::SeqCst);
        });
        if let Err(err) = thread {
            log::warn!("flashbang: a thread não abriu ({err})");
            SHOWING.store(false, Ordering::SeqCst);
        }
    }
    #[cfg(not(windows))]
    if let Err(err) = decode(&bytes) {
        log::warn!("flashbang: a imagem não abriu ({err})");
    }
}

#[cfg(windows)]
#[path = "flash/windows.rs"]
mod windows;

#[cfg(test)]
mod tests {
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    use super::*;

    #[test]
    fn one_flash_that_only_fades() {
        assert_eq!(frame(Duration::ZERO), Some(Frame { white: 255, image: 255 }));
        assert_eq!(frame(WHITE), Some(Frame { white: 255, image: 255 }));
        assert_eq!(frame(WHITE + WHITE_FADE / 2).unwrap().white, 128);
        let alone = Some(Frame { white: 0, image: 255 });
        assert_eq!(frame(WHITE + WHITE_FADE), alone);
        assert_eq!(frame(WHITE + WHITE_FADE + IMAGE), alone);
        assert_eq!(frame(WHITE + WHITE_FADE + IMAGE + IMAGE_FADE), None);
        // O branco nunca volta a subir: não pisca.
        let whites: Vec<u8> =
            (0..900).map_while(|i| frame(Duration::from_millis(i * 10))).map(|f| f.white).collect();
        assert!(whites.is_sorted_by(|a, b| a >= b));
    }

    #[test]
    fn waits_only_while_a_game_owns_the_screen() {
        use std::cell::{Cell, RefCell};
        // Cada olhada no estado da tela, em ordem; depois da última, livre.
        let run = |looks: &[bool]| {
            let (next, slept) = (Cell::new(0), RefCell::new(Vec::new()));
            let busy = || looks.get(next.replace(next.get() + 1)).copied().unwrap_or(false);
            let waited = wait_for_screen(busy, |time| slept.borrow_mut().push(time));
            (waited, slept.into_inner())
        };
        assert_eq!(run(&[false]), (false, vec![]), "livre: sai na hora");
        let (waited, slept) = run(&[true, true, true, false]);
        assert_eq!((waited, slept), (true, vec![LOOK_EVERY, LOOK_EVERY, SETTLE]));
        // O jogo voltou enquanto a tela assentava: espera de novo.
        let (_, slept) = run(&[true, false, true, true, false, false]);
        assert_eq!(slept, [SETTLE, LOOK_EVERY, SETTLE]);
    }

    #[test]
    fn the_image_fits_the_screen_keeping_its_shape() {
        assert_eq!(fit((100, 100), (1920, 1080)), (1080, 1080));
        assert_eq!(fit((400, 100), (1920, 1080)), (1920, 480));
        assert_eq!(fit((3840, 2160), (1920, 1080)), (1920, 1080));
        assert_eq!(fit((10_000, 1), (1920, 1080)), (1920, 1));
    }

    #[test]
    fn photos_go_as_jpeg_and_transparency_as_png() {
        let photo = RgbImage::from_pixel(4000, 1000, Rgb([200, 30, 30]));
        let out = encode(&photo.into()).unwrap();
        assert!(out.starts_with(b"\xFF\xD8\xFF") && proto::flash::check_image(&out).is_ok());
        let back = decode(&out).unwrap();
        assert_eq!((back.width(), back.height()), (1920, 480));

        let opaque = RgbaImage::from_pixel(50, 40, Rgba([1, 2, 3, 255]));
        assert!(encode(&opaque.into()).unwrap().starts_with(b"\xFF\xD8\xFF"));
        let clear = RgbaImage::from_pixel(50, 40, Rgba([1, 2, 3, 100]));
        let out = encode(&clear.into()).unwrap();
        assert!(out.starts_with(b"\x89PNG") && proto::flash::check_image(&out).is_ok());
        assert_eq!(decode(&out).unwrap().to_rgba8().get_pixel(9, 9).0, [1, 2, 3, 100]);
    }

    #[test]
    fn an_image_that_compresses_badly_shrinks_until_it_fits() {
        let mut seed = 1_u32;
        let noise = RgbaImage::from_fn(1400, 1400, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [a, b, c, _] = (seed >> 3).to_le_bytes();
            Rgba([a, b, c, 128])
        });
        let out = encode(&noise.into()).unwrap();
        assert!(out.len() <= MAX_BYTES);
        assert!(decode(&out).unwrap().width() < 1400);
    }

    #[test]
    fn not_an_image() {
        assert!(decode(b"oi").is_err());
        assert!(prepare(Path::new("nao-existe.png")).is_err());
    }
}
