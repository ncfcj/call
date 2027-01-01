//! O perfil de cada pessoa. A foto e o status vão no [`User`]; o resto (o "sobre", o banner, os jogos
//! favoritos, o nome na Steam e a idade da conta) só é pedido por quem abre o perfil.
//!
//! O app decodifica o arquivo escolhido, recorta e manda só os pixels (RGB, 8 bits por canal, sem
//! cabeçalho). O servidor confere o tamanho e gera ele mesmo o JPEG que os outros baixam: nenhum
//! byte do arquivo de origem chega a outra pessoa (ADR 0005).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{AvatarId, User};

/// O lado da foto, em pixels; ela é sempre quadrada.
pub const AVATAR_SIDE: u32 = 256;
/// O tamanho exato do corpo de `PUT /users/@me/avatar`: três bytes por pixel.
pub const AVATAR_BYTES: usize = (AVATAR_SIDE * AVATAR_SIDE * 3) as usize;

/// O banner, em pixels: três vezes mais largo que alto.
pub const BANNER_WIDTH: u32 = 768;
pub const BANNER_HEIGHT: u32 = 256;
/// O tamanho exato do corpo de `PUT /users/@me/banner`.
pub const BANNER_BYTES: usize = (BANNER_WIDTH * BANNER_HEIGHT * 3) as usize;

/// Quantos caracteres cabem no "sobre".
pub const ABOUT_MAX: usize = 250;
/// E quantas linhas, para o texto não empurrar o resto do cartão.
pub const ABOUT_MAX_LINES: usize = 6;

/// O maior nome que a Steam aceita.
pub const STEAM_MAX: usize = 32;

/// O nome exibido. Quem tem um maior, de quando iam até 64, fica com ele até trocar.
pub const DISPLAY_NAME_MAX: usize = 32;
pub const GAMES_MAX: usize = 6;
pub const GAME_MAX: usize = 40;

/// O que a pessoa mostra aos outros enquanto está online.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Available,
    Away,
    /// O app não toca o som de mensagem nova; as ligações continuam tocando.
    Busy,
    /// Os outros a veem offline. Só a própria pessoa recebe este valor.
    Invisible,
}

impl Status {
    pub const ALL: [Self; 4] = [Self::Available, Self::Away, Self::Busy, Self::Invisible];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Away => "away",
            Self::Busy => "busy",
            Self::Invisible => "invisible",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.as_str() == s)
    }

    /// O que os outros podem saber: o invisível parece alguém disponível que saiu.
    #[must_use]
    pub fn for_others(self) -> Self {
        if self == Self::Invisible { Self::Available } else { self }
    }

    #[allow(clippy::trivially_copy_pass_by_ref)] // a assinatura é do serde
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Corpo de `PUT /users/@me/status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetStatusRequest {
    pub status: Status,
}

/// O perfil de alguém, para o cartão. Os textos são puros, e vazios se a pessoa não os preencheu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub user: User,
    #[serde(flatten)]
    pub details: ProfileDetails,
    /// O banner (`GET /banners/{id}`). O id muda a cada troca.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<AvatarId>,
    /// Quando a conta foi criada.
    pub since: DateTime<Utc>,
}

/// O que a pessoa escreve no perfil. É também o corpo de `PATCH /users/@me/profile`, que troca tudo
/// de uma vez.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileDetails {
    pub about: String,
    pub games: Vec<String>,
    /// O nome na Steam, como texto: ninguém confere se a conta é mesmo da pessoa.
    pub steam: String,
}

impl ProfileDetails {
    /// Como fica guardado, ou o que está errado.
    pub fn clean(&self) -> Result<Self, &'static str> {
        Ok(Self {
            about: clean_about(&self.about)?,
            games: clean_games(&self.games)?,
            steam: clean_steam(&self.steam)?,
        })
    }
}

/// O "sobre" sem espaços nas pontas e sem os caracteres invisíveis que embaralham o texto em volta
/// (controles e troca de direção).
pub fn clean_about(raw: &str) -> Result<String, &'static str> {
    let text: String = raw
        .replace("\r\n", "\n")
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|&c| c == '\n' || !is_hidden(c))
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

/// Os jogos sem os vazios nem os repetidos, na ordem em que vieram.
pub fn clean_games(raw: &[String]) -> Result<Vec<String>, &'static str> {
    let mut games: Vec<String> = Vec::new();
    for game in raw {
        let game = clean_line(game, GAME_MAX).ok_or("um jogo passa de 40 caracteres")?;
        let repeated = games.iter().any(|g| g.to_lowercase() == game.to_lowercase());
        if !game.is_empty() && !repeated {
            games.push(game);
        }
    }
    if games.len() > GAMES_MAX {
        return Err("são no máximo 6 jogos");
    }
    Ok(games)
}

pub fn clean_steam(raw: &str) -> Result<String, &'static str> {
    clean_line(raw, STEAM_MAX).ok_or("o nome na Steam passa de 32 caracteres")
}

/// O nome exibido, numa linha só e sem o que não se vê.
pub fn clean_display_name(raw: &str) -> Result<String, &'static str> {
    let seen: String = raw.chars().filter(|&c| !is_invisible(c)).collect();
    let name = clean_line(&seen, DISPLAY_NAME_MAX).ok_or("o nome passa de 32 caracteres")?;
    if name.chars().all(is_mark) {
        return Err("escreva um nome para os outros verem");
    }
    if name.starts_with(['@', '＠', '﹫']) {
        return Err("o nome exibido não pode começar com @");
    }
    let chars: Vec<char> = name.chars().collect();
    if chars.windows(3).any(|three| three.iter().all(|&c| is_mark(c))) {
        return Err("o nome tem acentos demais numa letra só");
    }
    Ok(name)
}

/// Um texto numa linha só, com um espaço entre as palavras; `None` se passa de `max` caracteres.
fn clean_line(raw: &str, max: usize) -> Option<String> {
    let words = raw.split_whitespace().map(|word| word.replace(is_hidden, ""));
    let line = words.filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    (line.chars().count() <= max).then_some(line)
}

fn is_hidden(c: char) -> bool {
    c.is_control() || is_direction_mark(c)
}

/// Os que não desenham nada, ou só um vazio: dois nomes diferentes pareceriam iguais.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}'..='\u{200d}'
        | '\u{2060}'..='\u{2064}' | '\u{2800}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}'
        | '\u{e0000}'..='\u{e007f}')
}

/// Os que se empilham na letra anterior, sem ocupar lugar.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}'
        | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}' | '\u{fe20}'..='\u{fe2f}')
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
        assert!(clean_about(&["a"; ABOUT_MAX_LINES].join("\n")).is_ok());
        assert!(clean_about(&["a"; ABOUT_MAX_LINES + 1].join("\n")).is_err());
    }

    #[test]
    fn a_display_name_is_one_clean_line() {
        for (raw, clean) in [
            ("  Nilton\n  Costa ", "Nilton Costa"),
            ("Ni\u{200b}l\u{202e}ton\u{3164}", "Nilton"),
            ("Zoë 🔥", "Zoë 🔥"),
            ("❤\u{fe0f} 1\u{fe0f}\u{20e3}", "❤\u{fe0f} 1\u{fe0f}\u{20e3}"),
            ("a@b", "a@b"),
        ] {
            assert_eq!(clean_display_name(raw).as_deref(), Ok(clean), "{raw:?}");
        }
        for empty in ["", "  \n", "\u{200b}\u{3164}", "\u{301}", "\u{fe0f}"] {
            assert!(clean_display_name(empty).unwrap_err().contains("escreva"), "{empty:?}");
        }
        for at in ["@nilton", " \u{200b}@nilton", "＠nilton"] {
            assert!(clean_display_name(at).unwrap_err().contains('@'), "{at:?}");
        }
    }

    #[test]
    fn a_display_name_has_a_limit_of_characters_and_marks() {
        let max = "é".repeat(DISPLAY_NAME_MAX);
        assert_eq!(clean_display_name(&format!(" {max} ")), Ok(max.clone()));
        assert!(clean_display_name(&format!("{max}é")).unwrap_err().contains("32"));
        assert!(clean_display_name("a\u{301}\u{302}b\u{303}").is_ok());
        assert!(clean_display_name("a\u{301}\u{302}\u{303}").unwrap_err().contains("acentos"));
    }

    #[test]
    fn a_photo_is_three_bytes_per_pixel() {
        assert_eq!(AVATAR_BYTES, 196_608);
        assert_eq!(BANNER_BYTES, 589_824);
    }

    fn games(raw: &[&str]) -> Result<Vec<String>, &'static str> {
        clean_games(&raw.iter().map(|&g| g.to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn games_come_clean_without_blanks_or_repeats() {
        let raw = [" Counter-Strike  2\n", "", "\u{202e}", "Celeste", "celeste", "É\u{7}lden"];
        assert_eq!(games(&raw).unwrap(), ["Counter-Strike 2", "Celeste", "Élden"]);
        assert_eq!(games(&[]).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn games_have_a_limit() {
        let six = ["a", "b", "c", "d", "e", "f"];
        assert_eq!(games(&six).unwrap().len(), GAMES_MAX);
        assert!(games(&[six.as_slice(), &["F", ""]].concat()).is_ok(), "repetido não conta");
        assert!(games(&[six.as_slice(), &["g"]].concat()).is_err());
        assert!(games(&["é".repeat(GAME_MAX).as_str()]).is_ok());
        assert!(games(&["é".repeat(GAME_MAX + 1).as_str()]).is_err());
    }

    #[test]
    fn details_are_cleaned_together() {
        let raw = ProfileDetails {
            about: " oi ".into(),
            games: vec![" Hades ".into()],
            steam: " Zé  do\u{200f} Tiro ".into(),
        };
        let clean = ProfileDetails {
            about: "oi".into(),
            games: vec!["Hades".into()],
            steam: "Zé do Tiro".into(),
        };
        assert_eq!(raw.clean(), Ok(clean));
        let steam = |len| ProfileDetails { steam: "é".repeat(len), ..raw.clone() };
        assert!(steam(STEAM_MAX).clean().is_ok() && steam(STEAM_MAX + 1).clean().is_err());
        assert!(
            ProfileDetails { about: "é".repeat(ABOUT_MAX + 1), ..raw.clone() }.clean().is_err()
        );
        assert!(ProfileDetails { games: vec!["é".repeat(99)], ..raw }.clean().is_err());
    }

    #[test]
    fn invisible_looks_available_to_the_others() {
        for status in Status::ALL {
            assert_eq!(Status::parse(status.as_str()), Some(status));
            assert_eq!(serde_json::to_value(status).unwrap(), status.as_str());
            let seen = if status == Status::Invisible { Status::Available } else { status };
            assert_eq!(status.for_others(), seen);
        }
        assert_eq!(Status::parse("online"), None);
    }

    #[test]
    fn a_user_without_status_is_available_and_the_default_is_not_sent() {
        let json =
            r#"{"id":"00000000-0000-0000-0000-000000000000","username":"a","display_name":"A"}"#;
        let mut user: User = serde_json::from_str(json).unwrap();
        assert_eq!(user.status, Status::Available);
        assert_eq!(serde_json::to_string(&user).unwrap(), json);
        user.status = Status::Busy;
        assert_eq!(serde_json::to_value(&user).unwrap()["status"], "busy");
    }
}
