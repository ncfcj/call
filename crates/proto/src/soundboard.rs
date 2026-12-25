//! O quadro de áudios: sons curtos do servidor que qualquer membro na voz toca para todos do
//! canal. O áudio vai no mesmo PCM dos sons de entrada e saída ([`crate::sound`]).

use serde::{Deserialize, Serialize};

use crate::{SoundId, UserId, sound::RATE};

/// O som mais longo aceito, em segundos.
pub const MAX_SECS: u32 = 5;
/// 5 s de PCM de 16 bits em [`RATE`] Hz.
pub const MAX_BYTES: usize = (RATE * MAX_SECS * 2) as usize;
/// Quantos sons cabem em cada servidor.
pub const MAX_SOUNDS: usize = 24;
/// O maior nome, em caracteres.
pub const NAME_MAX: usize = 32;
/// Cada pessoa toca um som a cada tantos segundos.
pub const PLAY_EVERY_SECS: u64 = 3;

/// `GET /guilds/{id}/sounds`: um som do quadro, sem o áudio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuildSound {
    pub id: SoundId,
    pub name: String,
    /// Quem adicionou; `None` se a conta não existe mais.
    pub created_by: Option<UserId>,
}

/// `PATCH /guilds/{id}/sounds/{som}`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameSoundRequest {
    pub name: String,
}

/// O nome de um som, sem espaços nas pontas, com 1 a [`NAME_MAX`] caracteres visíveis.
pub fn clean_name(raw: &str) -> Result<String, &'static str> {
    let name = raw.trim();
    if !(1..=NAME_MAX).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err("o nome do som precisa ter de 1 a 32 caracteres, numa linha só");
    }
    Ok(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_short_and_in_one_line() {
        assert_eq!(MAX_BYTES, 240_000);
        assert_eq!(clean_name("  🎉 Festa ").unwrap(), "🎉 Festa");
        assert!(clean_name(&"ã".repeat(NAME_MAX)).is_ok(), "conta caracteres, não bytes");
        for bad in ["", "   ", "a\nb", "a\0b", &"a".repeat(NAME_MAX + 1)] {
            assert!(clean_name(bad).is_err(), "{bad:?}");
        }
    }
}
