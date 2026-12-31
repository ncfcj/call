//! As escolhas do usuário que valem entre aberturas do app: microfone, saída, a tecla do
//! Push-to-Talk, o modo de entrada, o volume de cada pessoa, a última versão aberta e a última
//! mensagem lida de cada conversa. Ficam num arquivo de texto em `%APPDATA%\Call\config.txt`,
//! uma `chave=valor` por linha.

use std::collections::BTreeMap;
use std::path::PathBuf;

use call_core::{InputKind, InputMode};
use proto::{ChannelId, MessageId};

use crate::theme::Look;
use crate::voice::{NoiseMode, Prefs, VOLUME_MAX, Volumes};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Settings {
    pub prefs: Prefs,
    /// O nome da tecla, como "F8".
    pub ptt: Option<String>,
    /// `input_mode=voz,auto,-45`. Sem a linha (de antes do limiar), quem tinha tecla fica no
    /// Push-to-Talk e os outros com o microfone sempre aberto; sem arquivo (instalação nova),
    /// detecção de voz com o ajuste automático.
    pub input_mode: InputMode,
    /// `volume.<id do usuário>=<%>`; só os diferentes de 100%.
    pub volumes: Volumes,
    /// A versão do app na última abertura: as novidades aparecem uma vez quando ela muda.
    pub seen: Option<String>,
    /// A versão que o instalador foi rodar; se a abertura seguinte ainda for a antiga, falhou.
    pub updating: Option<String>,
    /// `read.<id da conversa>=<id da mensagem>`: a última mensagem lida de cada canal e conversa.
    pub read: BTreeMap<ChannelId, MessageId>,
    /// As linhas `alert_*` (`1` ou `0`).
    pub alerts: Alerts,
    /// O nome do arquivo escolhido como toque da chamada; a cópia fica em [`ringtone_path`].
    /// Sem ela, o toque padrão.
    pub ringtone: Option<String>,
    /// `call_accept` e `call_decline`: as teclas de atender e recusar a chamada recebida.
    pub call_keys: CallKeys,
    /// `noise=off|standard|advanced`: o cancelamento de ruído do microfone. Sem a linha, o
    /// Avançado.
    pub noise: NoiseMode,
    /// `look=light`: o tema claro. Sem a linha, o escuro.
    pub look: Look,
    /// O aviso de que fechar a janela só esconde o Call já apareceu: é uma vez só.
    pub told_stay_open: bool,
}

/// As teclas globais que atendem e recusam enquanto uma chamada toca para você, como "F9".
/// Sem tecla, sem atalho.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CallKeys {
    pub accept: Option<String>,
    pub decline: Option<String>,
}

/// Os interruptores da aba Notificações. Tudo ligado numa instalação nova.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alerts {
    /// O ponto no ícone do servidor com canal não lido.
    pub servers: bool,
    /// O número de não lidas (ou o ponto de pedido de amizade) no botão de Amigos.
    pub friends: bool,
    /// O número de não lidas no ícone do Call na barra de tarefas.
    pub taskbar: bool,
    /// `alert_call_on_top`: a chamada recebida traz o Call para cima dos outros apps.
    pub call_on_top: bool,
    /// `alert_sound_private`: o som de mensagem nova nas conversas privadas.
    pub sound_private: bool,
    /// `alert_sound_servers`: o mesmo som nos canais de texto dos servidores.
    pub sound_servers: bool,
    /// `auto_away`: aparecer como ausente na chamada com o computador parado.
    pub auto_away: bool,
    /// `stay_open`: fechar a janela a esconde, e o Call segue aberto ao lado do relógio.
    pub stay_open: bool,
}

impl Default for Alerts {
    fn default() -> Self {
        Self {
            servers: true,
            friends: true,
            taskbar: true,
            call_on_top: true,
            sound_private: true,
            sound_servers: true,
            auto_away: true,
            stay_open: true,
        }
    }
}

/// `%APPDATA%\Call`: as configurações e o log.
pub fn dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Call"))
}

/// A cópia do toque escolhido, `%APPDATA%\Call\toque.<extensão do original>`: o original pode
/// sumir ou mudar sem o app saber.
pub fn ringtone_path(name: &str) -> Option<PathBuf> {
    dir().zip(ringtone_file(name)).map(|(dir, file)| dir.join(file))
}

/// Só uma extensão aceita vira o nome da cópia: nada de caminho vindo do nome do arquivo.
fn ringtone_file(name: &str) -> Option<String> {
    let ext = std::path::Path::new(name).extension()?.to_str()?.to_lowercase();
    crate::ringtone::EXTENSIONS.contains(&ext.as_str()).then(|| format!("toque.{ext}"))
}

fn path() -> Option<PathBuf> {
    dir().map(|dir| dir.join("config.txt"))
}

/// Sem arquivo (primeira abertura) ou ilegível, volta ao padrão de uma instalação nova.
pub fn load() -> Settings {
    path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| parse(&s))
        .unwrap_or_else(|| Settings { input_mode: InputMode::NEW_INSTALL, ..Settings::default() })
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
        if let Some(channel) = key.strip_prefix("read.") {
            if let (Ok(channel), Ok(message)) = (channel.parse(), value.trim().parse()) {
                settings.read.insert(ChannelId(channel), MessageId(message));
            }
            continue;
        }
        let value = Some(value.trim().to_owned()).filter(|v| !v.is_empty());
        match key {
            "input" => settings.prefs.input = value,
            "output" => settings.prefs.output = value,
            "ptt" => settings.ptt = value,
            "seen" => settings.seen = value,
            "updating" => settings.updating = value,
            "ringtone" => settings.ringtone = value,
            "input_mode" => input_mode = value.as_deref().and_then(InputMode::decode),
            "alert_servers" => settings.alerts.servers = value.as_deref() != Some("0"),
            "alert_friends" => settings.alerts.friends = value.as_deref() != Some("0"),
            "alert_taskbar" => settings.alerts.taskbar = value.as_deref() != Some("0"),
            "alert_call_on_top" => settings.alerts.call_on_top = value.as_deref() != Some("0"),
            "alert_sound_private" => {
                settings.alerts.sound_private = value.as_deref() != Some("0");
            }
            "alert_sound_servers" => {
                settings.alerts.sound_servers = value.as_deref() != Some("0");
            }
            "auto_away" => settings.alerts.auto_away = value.as_deref() != Some("0"),
            "stay_open" => settings.alerts.stay_open = value.as_deref() != Some("0"),
            "told_stay_open" => settings.told_stay_open = value.as_deref() == Some("1"),
            "call_accept" => settings.call_keys.accept = value,
            "call_decline" => settings.call_keys.decline = value,
            "noise" => {
                settings.noise = value.as_deref().and_then(NoiseMode::decode).unwrap_or_default();
            }
            "look" if value.as_deref() == Some("light") => settings.look = Look::Light,
            _ => {}
        }
    }
    settings.input_mode = input_mode.unwrap_or(InputMode {
        kind: if settings.ptt.is_some() { InputKind::PushToTalk } else { InputKind::Open },
        ..InputMode::default()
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
        line("updating", &settings.updating),
        line("ringtone", &settings.ringtone),
        line("input_mode", &Some(settings.input_mode.encode())),
        line("alert_servers", &Some(u8::from(settings.alerts.servers).to_string())),
        line("alert_friends", &Some(u8::from(settings.alerts.friends).to_string())),
        line("alert_taskbar", &Some(u8::from(settings.alerts.taskbar).to_string())),
        line("alert_call_on_top", &Some(u8::from(settings.alerts.call_on_top).to_string())),
        line("alert_sound_private", &Some(u8::from(settings.alerts.sound_private).to_string())),
        line("alert_sound_servers", &Some(u8::from(settings.alerts.sound_servers).to_string())),
        line("auto_away", &Some(u8::from(settings.alerts.auto_away).to_string())),
        line("stay_open", &Some(u8::from(settings.alerts.stay_open).to_string())),
        line("told_stay_open", &Some(u8::from(settings.told_stay_open).to_string())),
        line("call_accept", &settings.call_keys.accept),
        line("call_decline", &settings.call_keys.decline),
        line("noise", &Some(settings.noise.encode().to_owned())),
        if settings.look == Look::Light { "look=light\n".to_owned() } else { String::new() },
    ]
    .concat();
    for (user, volume) in &settings.volumes {
        out.push_str(&format!("volume.{user}={volume}\n"));
    }
    for (channel, message) in &settings.read {
        out.push_str(&format!("read.{channel}={message}\n"));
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
            input_mode: InputMode { kind: InputKind::Voice, auto: false, threshold_db: -45 },
            volumes: [("u1".to_owned(), 0), ("u2".to_owned(), 150)].into(),
            seen: Some("0.1.6".into()),
            updating: Some("0.11.0".into()),
            read: [(ChannelId(uuid::Uuid::from_u128(1)), MessageId(uuid::Uuid::from_u128(2)))]
                .into(),
            alerts: Alerts {
                servers: false,
                friends: true,
                taskbar: false,
                call_on_top: false,
                sound_private: true,
                sound_servers: false,
                auto_away: false,
                stay_open: false,
            },
            ringtone: Some("minha música.mp3".into()),
            call_keys: CallKeys { accept: Some("F9".into()), decline: None },
            noise: NoiseMode::Standard,
            look: Look::Light,
            told_stay_open: true,
        };
        assert_eq!(parse(&format(&settings)), settings);
        // A linha `voz=` (de quando o LiveKit era opcional) não quebra nada: some na próxima gravação.
        assert_eq!(parse("voz=livekit"), Settings::default());
        assert!(!format(&parse("voz=livekit")).contains("voz="));
        assert_eq!(parse("").alerts, Alerts::default(), "sem a linha, o aviso fica ligado");
        assert_eq!(parse("").look, Look::Dark, "sem a linha, o tema escuro");
        assert_eq!(parse("").noise, NoiseMode::Advanced, "sem a linha, o Avançado");
        assert_eq!(parse("").ringtone, None, "sem a linha, o toque padrão");
        assert_eq!(ringtone_file("Minha.Música.MP3").as_deref(), Some("toque.mp3"));
        assert_eq!(ringtone_file("sem-extensao"), None);
        assert_eq!(ringtone_file("x.exe"), None);
        assert_eq!(ringtone_file("voz.OPUS").as_deref(), Some("toque.opus"));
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
        let kind = |text| parse(text).input_mode.kind;
        assert_eq!(kind("ptt=F8\n"), InputKind::PushToTalk);
        assert_eq!(kind("input=\n"), InputKind::Open);
        assert_eq!(kind("ptt=F8\ninput_mode=lixo\n"), InputKind::PushToTalk);
        assert_eq!(
            parse("ptt=F8\ninput_mode=voz,manual,-40\n").input_mode,
            InputMode { kind: InputKind::Voice, auto: false, threshold_db: -40 }
        );
    }
}
