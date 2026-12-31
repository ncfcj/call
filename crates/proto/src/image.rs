//! As imagens das mensagens. O app abre o arquivo, reduz e manda um JPEG simples; o servidor o
//! abre, gera outro e uma miniatura, e só esses dois são guardados e entregues (ADR 0006).
//!
//! A imagem sobe antes, sozinha (`POST /channels/{id}/images`), e a mensagem depois a leva pelo id.

use serde::{Deserialize, Serialize};

use crate::ImageId;

/// Quantas imagens cabem numa mensagem.
pub const MAX_IMAGES: usize = 4;
/// O maior arquivo que o servidor recebe, 5 MB.
pub const MAX_BYTES: usize = 5_242_880;
/// O maior lado, em pixels.
pub const MAX_SIDE: u32 = 4096;
/// E o máximo de pixels: uma tela 4K inteira cabe com folga. É o que limita a memória de quem abre.
pub const MAX_PIXELS: u32 = 9_000_000;
/// O maior lado da miniatura, a que aparece na conversa.
pub const THUMB_SIDE: u32 = 640;
/// Acima disto o arquivo cresce e ninguém vê a diferença.
pub const JPEG_QUALITY: u8 = 88;

/// O texto de uma mensagem só com imagens, para o app que ainda não as mostra. Quem as mostra lê o
/// [`Message::text`](crate::Message::text).
pub const IMAGE_ONLY: &str = "[imagem]";

/// Uma imagem numa mensagem. O tamanho vem junto para a conversa reservar o lugar dela antes de
/// baixar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageImage {
    pub id: ImageId,
    pub width: u32,
    pub height: u32,
}

/// Uma imagem de `width` por `height` está dentro dos limites?
pub fn fits(width: u32, height: u32) -> bool {
    width > 0
        && height > 0
        && width.max(height) <= MAX_SIDE
        && u64::from(width) * u64::from(height) <= u64::from(MAX_PIXELS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_limits() {
        assert!(fits(3840, 2160), "uma tela 4K");
        assert!(fits(1, 1) && fits(MAX_SIDE, 1) && fits(1, MAX_SIDE) && fits(3000, 3000));
        assert!(!fits(0, 10) && !fits(10, 0));
        assert!(!fits(MAX_SIDE + 1, 1) && !fits(1, MAX_SIDE + 1));
        assert!(!fits(3001, 3000), "pixels demais");
        assert!(!fits(u32::MAX, u32::MAX));
    }
}
