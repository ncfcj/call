//! Os sons de entrada e saída de cada pessoa: o que os outros ouvem quando ela entra ou sai de
//! uma sala de voz, em qualquer servidor.
//!
//! O app decodifica o arquivo escolhido e envia só as amostras: PCM de 16 bits, mono, em
//! [`RATE`] Hz, sem cabeçalho (`PUT /users/@me/sounds/{kind}`). Assim o servidor não decodifica
//! formato nenhum: confere o tamanho e o conteúdo com [`check_pcm`] e devolve as mesmas amostras
//! (`GET /user-sounds/{id}`).

use serde::{Deserialize, Serialize};

use crate::SoundId;

/// Amostras por segundo.
pub const RATE: u32 = 24_000;
/// O som mais longo aceito.
pub const MAX_SECS: u32 = 3;
/// 3 s de PCM de 16 bits em [`RATE`] Hz.
pub const MAX_BYTES: usize = (RATE * MAX_SECS * 2) as usize;
/// O maior nome de arquivo guardado, em caracteres.
pub const NAME_MAX: usize = 100;
/// O mais curto: 50 ms.
const MIN_BYTES: usize = (RATE / 20 * 2) as usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundKind {
    Join,
    Leave,
}

impl SoundKind {
    /// Valor da coluna `user_sounds.kind` e do caminho da rota.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Join => "join",
            Self::Leave => "leave",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "join" => Some(Self::Join),
            "leave" => Some(Self::Leave),
            _ => None,
        }
    }
}

/// Um som seu: o id e o nome do arquivo de onde veio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MySound {
    pub id: SoundId,
    pub name: String,
}

/// `GET /users/@me/sounds` (e a resposta de trocar um): os seus sons; `None` é o padrão do app.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MySounds {
    pub join: Option<MySound>,
    pub leave: Option<MySound>,
}

impl MySounds {
    pub fn get(&self, kind: SoundKind) -> Option<&MySound> {
        match kind {
            SoundKind::Join => self.join.as_ref(),
            SoundKind::Leave => self.leave.as_ref(),
        }
    }
}

/// Os ids dos sons de alguém, para o `VoiceState`; `None` é o padrão do app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserSounds {
    pub join: Option<SoundId>,
    pub leave: Option<SoundId>,
}

impl UserSounds {
    pub fn get(self, kind: SoundKind) -> Option<SoundId> {
        match kind {
            SoundKind::Join => self.join,
            SoundKind::Leave => self.leave,
        }
    }

    pub fn set(&mut self, kind: SoundKind, id: Option<SoundId>) {
        match kind {
            SoundKind::Join => self.join = id,
            SoundKind::Leave => self.leave = id,
        }
    }
}

/// O nome guardado: sem caracteres de controle (o `\0` quebraria o `TEXT` do Postgres), sem
/// espaços nas pontas e com até [`NAME_MAX`] caracteres; vazio vira "som".
pub fn clean_name(raw: &str) -> String {
    let visible: String = raw.chars().filter(|c| !c.is_control()).collect();
    let name: String = visible.trim().chars().take(NAME_MAX).collect();
    if name.is_empty() { "som".to_owned() } else { name }
}

/// As amostras de 16 bits de `pcm` (little-endian).
pub fn samples(pcm: &[u8]) -> impl Iterator<Item = i16> + '_ {
    pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b))
}

/// Um som aceito: de 50 ms a `max_bytes`, um número par de bytes e não todo em silêncio.
pub fn check_pcm(pcm: &[u8], max_bytes: usize) -> Result<(), &'static str> {
    if pcm.len() > max_bytes {
        return Err("o som é longo demais");
    }
    if pcm.len() < MIN_BYTES || !pcm.len().is_multiple_of(2) {
        return Err("o som é curto demais ou está estragado");
    }
    if samples(pcm).all(|s| s.unsigned_abs() < 33) {
        return Err("o som está em silêncio");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_and_set_by_kind() {
        let (a, b) = (SoundId(uuid::Uuid::from_u128(1)), SoundId(uuid::Uuid::from_u128(2)));
        let mut ids = UserSounds::default();
        ids.set(SoundKind::Join, Some(a));
        ids.set(SoundKind::Leave, Some(b));
        assert_eq!((ids.get(SoundKind::Join), ids.get(SoundKind::Leave)), (Some(a), Some(b)));
        let mine = MySounds { join: None, leave: Some(MySound { id: b, name: "x".into() }) };
        assert_eq!(mine.get(SoundKind::Leave).map(|s| s.id), Some(b));
        assert!(mine.get(SoundKind::Join).is_none());
    }

    fn tone(len: usize, amp: i16) -> Vec<u8> {
        (0..len).flat_map(|i| (if i % 2 == 0 { amp } else { -amp }).to_le_bytes()).collect()
    }

    #[test]
    fn only_short_audible_pcm_passes() {
        assert_eq!(MAX_BYTES, 144_000);
        let check_pcm = |pcm: &[u8]| super::check_pcm(pcm, MAX_BYTES);
        assert!(check_pcm(&tone(MAX_BYTES / 2, 5000)).is_ok(), "3 s");
        assert!(check_pcm(&tone(MAX_BYTES / 2 + 1, 5000)).is_err(), "passa de 3 s");
        assert!(check_pcm(&tone(100, 5000)).is_err(), "curto demais");
        assert!(check_pcm(&tone(1199, 5000)).is_err(), "um pouco menos de 50 ms");
        assert!(check_pcm(&tone(1200, 5000)).is_ok(), "50 ms");
        assert!(check_pcm(&tone(24_000, 32)).is_err(), "baixo demais conta como silêncio");
        assert!(check_pcm(&tone(24_000, 33)).is_ok());
        assert!(check_pcm(&tone(24_000, 5000)[1..]).is_err(), "byte sobrando");
        assert!(check_pcm(&tone(24_000, 0)).is_err(), "silêncio");
        assert_eq!(SoundKind::parse("join"), Some(SoundKind::Join));
        assert_eq!(SoundKind::parse("x"), None);
        for kind in [SoundKind::Join, SoundKind::Leave] {
            assert_eq!(SoundKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(SoundKind::Leave.as_str(), "leave");
        assert_eq!(clean_name("  "), "som");
        assert_eq!(clean_name(&"a".repeat(200)).len(), NAME_MAX);
        // Caracteres de controle somem (o `\0` faria o Postgres recusar o TEXT e virar 500).
        assert_eq!(clean_name("a\u{0}b\n"), "ab");
        assert_eq!(clean_name("\u{0}\n\t"), "som");
    }
}
