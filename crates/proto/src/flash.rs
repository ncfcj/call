//! A flashbang: o administrador do Call escolhe uma pessoa e uma imagem, e a tela dela fica
//! branca, esmaece e mostra a imagem.
//!
//! O app manda a imagem já reduzida, em JPEG ou PNG (`POST /flashbangs/{user}`); o servidor a guarda
//! só na memória, por pouco tempo, e avisa a pessoa com um `FLASHBANG`. O app dela baixa a imagem
//! (`GET /flashbangs/{id}`) antes de começar.

/// A maior imagem aceita, já comprimida.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

/// Confere que `bytes` parece um JPEG ou um PNG. Quem decodifica, com limites, é o app.
pub fn check_image(bytes: &[u8]) -> Result<(), &'static str> {
    let known = bytes.starts_with(b"\xFF\xD8\xFF") || bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    if known { Ok(()) } else { Err("a imagem precisa ser JPEG ou PNG") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_two_megabytes() {
        assert_eq!(MAX_BYTES, 2_097_152);
    }

    #[test]
    fn only_jpeg_and_png_pass() {
        assert!(check_image(b"\xFF\xD8\xFF\xE0resto").is_ok());
        assert!(check_image(b"\x89PNG\r\n\x1a\nresto").is_ok());
        for bad in [&b""[..], b"\xFF\xD8", b"GIF89a", b"<svg/>"] {
            assert!(check_image(bad).is_err(), "{bad:?}");
        }
    }
}
