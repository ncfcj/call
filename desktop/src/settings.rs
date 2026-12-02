//! As escolhas do usuário que valem entre aberturas do app: microfone, saída, a tecla do
//! Push-to-Talk, o modo de entrada, o volume de cada pessoa e a última versão aberta. Ficam num arquivo de texto em `%APPDATA%\Call\config.txt`, uma `chave=valor`
//! por linha.

use std::path::PathBuf;

use call_core::InputMode;

use crate::voice::{Prefs, VOLUME_MAX, Volumes};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Settings {
    pub prefs: Prefs,
    /// O nome da tecla, como "F8".
    pub ptt: Option<String>,
    /// `input_mode=voz,auto,-45`. Sem a linha (de antes do limiar), quem tinha tecla fica no
    /// Push-to-Talk e os outros com o microfone sempre aberto.
    pub input_mode: InputMode,
    /// `volume.<id do usuário>=<%>`; só os diferentes de 100%.
    pub volumes: Volumes,
    /// A versão do app na última abertura: as novidades aparecem uma vez quando ela muda.
    pub seen: Option<String>,
}

/// `%APPDATA%\Call`: as configurações e o log.
pub fn dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Call"))
}

fn path() -> Option<PathBuf> {
    dir().map(|dir| dir.join("config.txt"))
}

/// Sem arquivo (primeira abertura) ou ilegível, volta ao padrão.
pub fn load() -> Settings {
    path().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| parse(&s)).unwrap_or_default()
}

pub fn save(settings: &Settings) {
    let Some(path) = path() else { return };
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&path, format(settings)));
    if let Err(err) = written {
        log::warn!("configurações: não gravei {} ({err})", path.display());
    }
}

fn parse(text: &str) -> Settings {
    let mut settings = Settings::default();
    let mut input_mode = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim();
        if let Some(user) = key.strip_prefix("volume.") {
            if let Ok(volume) = value.trim().parse::<u16>()
                && volume != 100
            {
                settings.volumes.insert(user.to_owned(), volume.min(VOLUME_MAX));
            }
            continue;
        }
        let value = Some(value.trim().to_owned()).filter(|v| !v.is_empty());
        match key {
            "input" => settings.prefs.input = value,
            "output" => settings.prefs.output = value,
            "ptt" => settings.ptt = value,
            "seen" => settings.seen = value,
            "input_mode" => input_mode = value.as_deref().and_then(InputMode::decode),
            _ => {}
        }
    }
    settings.input_mode = input_mode.unwrap_or(if settings.ptt.is_some() {
        InputMode::PushToTalk
    } else {
        InputMode::default()
    });
    settings
}

fn format(settings: &Settings) -> String {
    let line =
        |key: &str, value: &Option<String>| format!("{key}={}\n", value.as_deref().unwrap_or(""));
    let mut out = [
        line("input", &settings.prefs.input),
        line("output", &settings.prefs.output),
        line("ptt", &settings.ptt),
        line("seen", &settings.seen),
        line("input_mode", &Some(settings.input_mode.encode())),
    ]
    .concat();
    for (user, volume) in &settings.volumes {
        out.push_str(&format!("volume.{user}={volume}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip() {
        let settings = Settings {
            prefs: Prefs { input: Some("{0.0.1.00000000}.{6a1b-77}".into()), output: None },
            ptt: Some("F8".into()),
            input_mode: InputMode::Voice { auto: true, threshold_db: -45 },
            volumes: [("u1".to_owned(), 0), ("u2".to_owned(), 150)].into(),
            seen: Some("0.1.6".into()),
        };
        assert_eq!(parse(&format(&settings)), settings);
    }

    #[test]
    fn volumes_are_clamped_and_100_is_the_default() {
        let settings = parse("volume.a=250\nvolume.b=100\nvolume.c=-3\nvolume.d=40\n");
        assert_eq!(settings.volumes, [("a".to_owned(), 200), ("d".to_owned(), 40)].into());
    }

    #[test]
    fn unknown_or_broken_lines_are_ignored() {
        let settings = parse("lixo\nvolume=3\nptt=KeyV\r\ninput=\n");
        assert_eq!(settings.ptt.as_deref(), Some("KeyV"));
        assert_eq!(settings.prefs.input, None);
    }

    #[test]
    fn a_config_from_before_the_threshold_keeps_working_as_it_did() {
        assert_eq!(
            parse(
                "ptt=F8
"
            )
            .input_mode,
            InputMode::PushToTalk
        );
        assert_eq!(
            parse(
                "input=
"
            )
            .input_mode,
            InputMode::default()
        );
        assert_eq!(
            parse(
                "ptt=F8
input_mode=lixo
"
            )
            .input_mode,
            InputMode::PushToTalk
        );
        assert_eq!(
            parse(
                "ptt=F8
input_mode=voz,manual,-40
"
            )
            .input_mode,
            InputMode::Voice { auto: false, threshold_db: -40 }
        );
    }
}
