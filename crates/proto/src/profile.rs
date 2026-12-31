//! O perfil de cada pessoa: a foto e o texto "sobre". O id da foto vai no [`User`]; o texto só é
//! pedido por quem abre o perfil.
//!
//! O app decodifica o arquivo escolhido, recorta e manda só os pixels (RGB, 8 bits por canal, sem
//! cabeçalho). O servidor confere o tamanho e gera ele mesmo o JPEG que os outros baixam: nenhum
//! byte do arquivo de origem chega a outra pessoa (ADR 0005).

use serde::{Deserialize, Serialize};

use crate::User;

/// O lado da foto, em pixels; ela é sempre quadrada.
pub const AVATAR_SIDE: u32 = 256;
/// O tamanho exato do corpo de `PUT /users/@me/avatar`: três bytes por pixel.
pub const AVATAR_BYTES: usize = (AVATAR_SIDE * AVATAR_SIDE * 3) as usize;

/// Quantos caracteres cabem no "sobre".
pub const ABOUT_MAX: usize = 250;
/// E quantas linhas, para o texto não empurrar o resto do cartão.
pub const ABOUT_MAX_LINES: usize = 6;

/// O perfil de alguém, para o cartão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub user: User,
    /// Texto puro; vazio se a pessoa não escreveu nada.
    pub about: String,
}

/// Corpo de `PATCH /users/@me/profile`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateProfileRequest {
    pub about: String,
}

/// O "sobre" como fica guardado: sem espaços nas pontas e sem os caracteres invisíveis que
/// embaralham o texto em volta (controles e troca de direção).
pub fn clean_about(raw: &str) -> Result<String, &'static str> {
    let text: String = raw
        .replace("\r\n", "\n")
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|&c| c == '\n' || !(c.is_control() || is_direction_mark(c)))
        .collect();
    let text = text.trim();
    if text.chars().count() > ABOUT_MAX {
        return Err("o sobre passa de 250 caracteres");
    }
    if text.split('\n').count() > ABOUT_MAX_LINES {
        return Err("o sobre passa de 6 linhas");
    }
    Ok(text.to_owned())
}

/// Os caracteres que mudam a direção do texto. O árabe e o hebraico não precisam deles.
fn is_direction_mark(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_keeps_the_text_and_drops_what_hides_in_it() {
        assert_eq!(clean_about("  oi,\r\ntudo\tbem? 👩‍💻 \n").unwrap(), "oi,\ntudo bem? 👩‍💻");
        assert_eq!(clean_about("a\u{202e}b\u{2066}c\u{200f}d\u{0}e\u{1b}f").unwrap(), "abcdef");
        assert_eq!(clean_about("<script>x</script>").unwrap(), "<script>x</script>");
        assert_eq!(clean_about(" \n ").unwrap(), "");
    }

    #[test]
    fn about_has_a_limit_of_characters_and_lines() {
        let max = "é".repeat(ABOUT_MAX);
        assert_eq!(clean_about(&format!(" {max} ")).unwrap(), max, "as pontas não contam");
        assert!(clean_about(&format!("{max}é")).is_err());
        assert!(clean_about(&vec!["a"; ABOUT_MAX_LINES].join("\n")).is_ok());
        assert!(clean_about(&vec!["a"; ABOUT_MAX_LINES + 1].join("\n")).is_err());
    }

    #[test]
    fn a_photo_is_three_bytes_per_pixel() {
        assert_eq!(AVATAR_BYTES, 196_608);
    }
}
