//! Regras de tela sem a tela: o que os apps mostram, em funções puras.

use chrono::{DateTime, Utc};
use proto::{Message, auth::CODE_RESEND_SECS};

/// Até duas iniciais em maiúsculas, para o ícone do servidor ("Amigos da Ana" vira "AD").
pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

/// Minutos sem mensagens do mesmo autor para mostrar o cabeçalho (autor e hora) de novo.
pub const GROUP_GAP_MINUTES: i64 = 5;

/// A mensagem começa um grupo novo (com autor e hora) se é a primeira, se mudou o autor, ou se
/// passaram 5 minutos desde a anterior.
pub fn starts_group(prev: Option<&Message>, message: &Message) -> bool {
    let Some(prev) = prev else { return true };
    let same_author = prev.author.as_ref().map(|a| a.id) == message.author.as_ref().map(|a| a.id);
    let gap = message.created_at - prev.created_at;
    !same_author || gap.num_minutes() >= GROUP_GAP_MINUTES
}

/// "Ana está digitando..." ou "Ana, Bia estão digitando...". `None` quando ninguém digita.
pub fn typing_label(names: &[String]) -> Option<String> {
    match names {
        [] => None,
        [one] => Some(format!("{one} está digitando...")),
        many => Some(format!("{} estão digitando...", many.join(", "))),
    }
}

/// Opções de um seletor de dispositivos: sem o `default` (o "Padrão do sistema" já é a primeira
/// opção da lista) e com nome genérico quando o sistema não diz o nome.
pub fn device_options<'a>(
    devices: impl IntoIterator<Item = (&'a str, &'a str)>,
    noun: &str,
) -> Vec<(String, String)> {
    devices
        .into_iter()
        .filter(|(id, _)| *id != "default")
        .enumerate()
        .map(|(i, (id, label))| {
            let label =
                if label.is_empty() { format!("{noun} {}", i + 1) } else { label.to_owned() };
            (id.to_owned(), label)
        })
        .collect()
}

/// O tempo de uma chamada: "00:42", "12:05" ou, a partir de uma hora, "1:02:05".
pub fn call_time_label(elapsed_ms: u64) -> String {
    let secs = elapsed_ms / 1000;
    let (hours, mins, secs) = (secs / 3600, secs / 60 % 60, secs % 60);
    if hours > 0 { format!("{hours}:{mins:02}:{secs:02}") } else { format!("{mins:02}:{secs:02}") }
}

/// Há quanto tempo alguém está ausente: "Ausente", "Ausente há 5 min" ou, a partir de uma hora,
/// "Ausente há 2 h".
pub fn away_label(away_ms: u64) -> String {
    match away_ms / 60_000 {
        0 => "Ausente".to_owned(),
        mins @ 1..60 => format!("Ausente há {mins} min"),
        mins => format!("Ausente há {} h", mins / 60),
    }
}

/// O que serve do código digitado ou colado: só os algarismos, até `len`.
pub fn clean_code(typed: &str, len: usize) -> String {
    typed.chars().filter(char::is_ascii_digit).take(len).collect()
}

/// Quantos segundos faltam para poder pedir outro código, `since_secs` depois do último.
pub fn resend_wait(since_secs: u64) -> Option<u64> {
    CODE_RESEND_SECS.checked_sub(since_secs).filter(|left| *left > 0)
}

/// Quando uma sessão foi usada: "Usado agora", "Usado há 5 min", "há 3 h" ou "há 2 dias".
pub fn last_used_label(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    match (now - at).num_minutes() {
        ..1 => "Usado agora".to_owned(),
        mins @ 1..60 => format!("Usado há {mins} min"),
        mins @ 60..1440 => format!("Usado há {} h", mins / 60),
        1440..2880 => "Usado há 1 dia".to_owned(),
        mins => format!("Usado há {} dias", mins / 1440),
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone, Utc};
    use proto::{ChannelId, MessageId, User, UserId};
    use uuid::Uuid;

    use super::*;

    #[test]
    fn initials_take_the_first_letters_of_two_words() {
        assert_eq!(initials("Amigos da Ana"), "AD");
        assert_eq!(initials("  turma   do   rock "), "TD");
        assert_eq!(initials("Solo"), "S");
        assert_eq!(initials("ágape érico"), "ÁÉ");
        assert_eq!(initials(""), "");
    }

    fn msg(author: Option<u128>, minute: i64) -> Message {
        Message {
            id: MessageId(Uuid::from_u128(u128::try_from(minute).unwrap() + 1)),
            channel_id: ChannelId(Uuid::nil()),
            author: author.map(|n| User {
                id: UserId(Uuid::from_u128(n)),
                username: format!("u{n}"),
                display_name: format!("U{n}"),
                avatar: None,
                status: Default::default(),
            }),
            content: "oi".into(),
            created_at: Utc.timestamp_opt(1_800_000_000, 0).unwrap() + Duration::minutes(minute),
            edited_at: None,
            kind: Default::default(),
            images: Vec::new(),
        }
    }

    #[test]
    fn group_starts_on_first_message_new_author_or_after_five_minutes() {
        assert!(starts_group(None, &msg(Some(1), 0)), "primeira mensagem");
        assert!(!starts_group(Some(&msg(Some(1), 0)), &msg(Some(1), 4)), "mesmo autor, 4 min");
        assert!(starts_group(Some(&msg(Some(1), 0)), &msg(Some(1), 5)), "mesmo autor, 5 min");
        assert!(starts_group(Some(&msg(Some(1), 0)), &msg(Some(2), 0)), "outro autor");
        assert!(starts_group(Some(&msg(Some(1), 0)), &msg(None, 0)), "conta apagada");
        assert!(!starts_group(Some(&msg(None, 0)), &msg(None, 1)), "duas de conta apagada");
    }

    #[test]
    fn typing_label_reads_naturally() {
        assert_eq!(typing_label(&[]), None);
        assert_eq!(typing_label(&["Ana".into()]).unwrap(), "Ana está digitando...");
        assert_eq!(
            typing_label(&["Ana".into(), "Bia".into()]).unwrap(),
            "Ana, Bia estão digitando..."
        );
    }

    #[test]
    fn device_options_skip_default_and_name_unlabeled_devices() {
        let devices = [("default", "Padrão"), ("a", "Headset"), ("b", ""), ("c", "")];
        assert_eq!(
            device_options(devices, "Microfone"),
            [
                ("a".to_owned(), "Headset".to_owned()),
                ("b".to_owned(), "Microfone 2".to_owned()),
                ("c".to_owned(), "Microfone 3".to_owned()),
            ]
        );
        assert!(device_options([("default", "Padrão")], "Saída").is_empty());
    }

    #[test]
    fn call_time_shows_hours_only_when_there_are_any() {
        assert_eq!(call_time_label(0), "00:00");
        assert_eq!(call_time_label(42_999), "00:42");
        assert_eq!(call_time_label(725_000), "12:05");
        assert_eq!(call_time_label(3_599_000), "59:59");
        assert_eq!(call_time_label(3_725_000), "1:02:05");
        assert_eq!(call_time_label(90_000_000), "25:00:00");
    }

    #[test]
    fn away_counts_in_minutes_and_then_in_hours() {
        assert_eq!(away_label(59_999), "Ausente");
        assert_eq!(away_label(60_000), "Ausente há 1 min");
        assert_eq!(away_label(3_599_999), "Ausente há 59 min");
        assert_eq!(away_label(3_600_000), "Ausente há 1 h");
        assert_eq!(away_label(7_300_000), "Ausente há 2 h");
    }

    #[test]
    fn code_keeps_only_the_digits_that_fit() {
        assert_eq!(clean_code(" 123 456\n", 6), "123456");
        assert_eq!(clean_code("12a34", 6), "1234");
        assert_eq!(clean_code("1234567", 6), "123456");
    }

    #[test]
    fn another_code_only_after_a_minute() {
        assert_eq!(resend_wait(0), Some(60));
        assert_eq!(resend_wait(59), Some(1));
        assert_eq!(resend_wait(60), None);
        assert_eq!(resend_wait(300), None);
    }

    #[test]
    fn last_use_in_the_largest_unit() {
        let now = Utc::now();
        let label = |mins| last_used_label(now - chrono::Duration::minutes(mins), now);
        // O relógio do PC pode estar atrás do relógio do servidor.
        assert_eq!(label(-5), "Usado agora");
        assert_eq!(label(0), "Usado agora");
        assert_eq!(label(1), "Usado há 1 min");
        assert_eq!(label(59), "Usado há 59 min");
        assert_eq!(label(60), "Usado há 1 h");
        assert_eq!(label(1439), "Usado há 23 h");
        assert_eq!(label(1440), "Usado há 1 dia");
        assert_eq!(label(2879), "Usado há 1 dia");
        assert_eq!(label(2880), "Usado há 2 dias");
    }
}
