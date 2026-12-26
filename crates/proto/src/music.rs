//! A música na sala: a biblioteca de faixas do grupo e o player de cada canal de voz.
//!
//! O servidor guarda só o estado do player; cada app baixa a faixa e a toca. Uma faixa é Opus
//! estéreo de 48 kHz em taxa constante, sem contêiner: pacotes de [`PACKET_MS`] com
//! [`PACKET_BYTES`] cada, um depois do outro. Com o tamanho fixo, o ponto da música e o byte do
//! arquivo saem um do outro numa conta, e o servidor confere a faixa sem decodificar nada.

use serde::{Deserialize, Serialize};

use crate::{TrackId, UserId};

/// Quanto som há em cada pacote.
pub const PACKET_MS: u32 = 20;
/// 128 kbps em 20 ms.
pub const PACKET_BYTES: usize = 320;
/// O primeiro byte de todo pacote (RFC 6716, 3.1): CELT de banda cheia, 20 ms, estéreo, um quadro.
pub const PACKET_TOC: u8 = 0xFC;
/// A faixa mais curta aceita, em pacotes: 1 s.
pub const MIN_PACKETS: u32 = 1000 / PACKET_MS;
/// A faixa mais longa aceita, em minutos.
pub const MAX_MINUTES: u32 = 10;
pub const MAX_PACKETS: u32 = MAX_MINUTES * 60 * 1000 / PACKET_MS;
/// O maior arquivo aceito: 9,6 MB.
pub const MAX_BYTES: usize = MAX_PACKETS as usize * PACKET_BYTES;
/// Quantos pacotes vêm em cada pedaço baixado: 16 s, 256 KB.
pub const CHUNK_PACKETS: u32 = 800;
/// Quantas faixas cabem na biblioteca de cada grupo.
pub const MAX_TRACKS: usize = 100;
/// Quantos itens cabem na fila de uma sala.
pub const MAX_QUEUE: usize = 100;
/// O maior título e o maior nome de artista, em caracteres.
pub const TITLE_MAX: usize = 80;
/// O vídeo mais longo aceito, 12 h, e a duração de um vídeo que ninguém abriu ainda.
pub const VIDEO_MAX_MS: u32 = 12 * 60 * 60 * 1000;

/// `GET /guilds/{id}/music`: uma faixa da biblioteca, sem o áudio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicTrack {
    pub id: TrackId,
    pub title: String,
    pub artist: Option<String>,
    pub duration_ms: u32,
    /// Quem enviou; `None` se a conta não existe mais.
    pub created_by: Option<UserId>,
}

/// Uma vez de uma faixa ou de um vídeo na fila. A mesma faixa pode estar na fila mais de uma vez,
/// com ids diferentes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueItem {
    /// Único enquanto o player existir.
    pub id: u32,
    /// A faixa da biblioteca. Num vídeo, zerado: o app 0.33.0, que não conhece vídeos, lê o resto
    /// da fila mesmo assim.
    pub track_id: TrackId,
    /// Num vídeo, [`VIDEO_MAX_MS`] até um app contar a duração.
    pub duration_ms: u32,
    /// Quem pôs na fila.
    pub user_id: UserId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<Video>,
}

/// Um vídeo do YouTube na fila. Cada app o mostra no player oficial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Video {
    /// O id do YouTube, conferido por [`is_video_id`].
    pub id: String,
    pub title: String,
}

/// O player de uma sala, como estava quando o servidor mandou.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicPlayer {
    /// A fila inteira, com o que já tocou. Nunca vazia.
    pub items: Vec<QueueItem>,
    /// O id do item atual.
    pub current: u32,
    pub playing: bool,
    /// O ponto da faixa. Negativo: ela começa daqui a tantos milissegundos, o tempo de os apps
    /// baixarem o começo.
    pub position_ms: i64,
    /// No fim da fila, volta ao começo.
    pub repeat: bool,
}

/// `POST /guilds/{id}/music/player`: um comando para o player da sala em que a pessoa está.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum MusicCommand {
    /// Põe as faixas no fim da fila. Sem nada tocando, começa pela primeira delas.
    Add {
        tracks: Vec<TrackId>,
    },
    /// Põe um vídeo do YouTube no fim da fila. Sem nada tocando, começa por ele.
    AddVideo {
        video: Video,
    },
    /// O player do YouTube contou quanto dura o vídeo `item`, o atual. O servidor não abre vídeos.
    VideoLength {
        item: u32,
        duration_ms: u32,
    },
    Play,
    Pause,
    /// Encerra o player e esvazia a fila.
    Stop,
    /// Passa ao próximo. `item` é o que a pessoa via tocando: se já é outro, o comando não faz
    /// nada, e dois cliques de duas pessoas não pulam duas músicas.
    Next {
        item: u32,
    },
    /// Volta ao começo da faixa ou, logo no começo dela, à anterior. `item` como em `Next`.
    Previous {
        item: u32,
    },
    /// Toca este item da fila, do começo.
    Jump {
        item: u32,
    },
    /// Vai para este ponto da faixa atual.
    Seek {
        position_ms: u32,
    },
    /// Tira da fila. Se era o atual, segue o próximo.
    Remove {
        item: u32,
    },
    /// Embaralha o que ainda vai tocar.
    Shuffle,
    Repeat {
        on: bool,
    },
}

/// Confere uma faixa enviada, sem decodificar. Devolve quantos pacotes ela tem.
pub fn check_track(bytes: &[u8]) -> Result<u32, &'static str> {
    if bytes.len() > MAX_BYTES {
        return Err("a música precisa ter até 10 minutos");
    }
    let packets = u32::try_from(bytes.len() / PACKET_BYTES).unwrap_or(u32::MAX);
    if packets < MIN_PACKETS {
        return Err("a música precisa ter pelo menos 1 segundo");
    }
    let whole = bytes.len().is_multiple_of(PACKET_BYTES);
    if !whole || bytes.chunks(PACKET_BYTES).any(|packet| packet[0] != PACKET_TOC) {
        return Err("a música não está no formato esperado");
    }
    Ok(packets)
}

/// O título de uma faixa, sem espaços nas pontas, com 1 a [`TITLE_MAX`] caracteres visíveis.
pub fn clean_title(raw: &str) -> Result<String, &'static str> {
    let title = raw.trim();
    if !(1..=TITLE_MAX).contains(&title.chars().count()) || title.chars().any(char::is_control) {
        return Err("o título e o artista precisam ter até 80 caracteres, numa linha só");
    }
    Ok(title.to_owned())
}

/// O id de um vídeo do YouTube: 11 letras, números, `-` ou `_`.
pub fn is_video_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// O id do vídeo de um link do YouTube ou do YouTube Music. `None`: não é um link de vídeo.
pub fn video_id(link: &str) -> Option<&str> {
    let link = link.trim();
    let link = link.strip_prefix("https://").or(link.strip_prefix("http://")).unwrap_or(link);
    let (host, path) = link.split_once('/')?;
    let id = match host.strip_prefix("www.").unwrap_or(host) {
        "youtu.be" => path,
        "youtube.com" | "m.youtube.com" | "music.youtube.com" => {
            match path.strip_prefix("watch?") {
                Some(query) => query.split(['&', '#']).find_map(|pair| pair.strip_prefix("v="))?,
                None => ["shorts/", "live/", "embed/"].iter().find_map(|p| path.strip_prefix(p))?,
            }
        }
        _ => return None,
    };
    let id = id.split(['?', '&', '#', '/']).next()?;
    is_video_id(id).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(packets: u32) -> Vec<u8> {
        let mut packet = vec![0; PACKET_BYTES];
        packet[0] = PACKET_TOC;
        packet.repeat(packets as usize)
    }

    #[test]
    fn a_track_is_whole_packets_of_our_opus() {
        assert_eq!((MIN_PACKETS, MAX_PACKETS, MAX_BYTES), (50, 30_000, 9_600_000));
        assert_eq!(check_track(&track(MIN_PACKETS)), Ok(MIN_PACKETS));
        assert_eq!(check_track(&track(MAX_PACKETS)), Ok(MAX_PACKETS));

        assert!(check_track(&track(MIN_PACKETS - 1)).unwrap_err().contains("1 segundo"));
        assert!(check_track(&track(MAX_PACKETS + 1)).unwrap_err().contains("10 minutos"));
        let mut cut = track(60);
        cut.pop();
        assert!(check_track(&cut).unwrap_err().contains("formato"));
        let mut other = track(60);
        other[59 * PACKET_BYTES] = 0x78;
        assert!(check_track(&other).unwrap_err().contains("formato"));
    }

    #[test]
    fn titles_are_trimmed_and_in_one_line() {
        assert_eq!(clean_title("  Águas de Março ").unwrap(), "Águas de Março");
        assert!(clean_title(&"ã".repeat(TITLE_MAX)).is_ok(), "conta caracteres, não bytes");
        for bad in ["", "  ", "a\nb", &"a".repeat(TITLE_MAX + 1)] {
            assert!(clean_title(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_video_link_gives_the_id_and_any_other_link_does_not() {
        for link in [
            "https://www.youtube.com/watch?v=aB3-_678901",
            " https://youtube.com/watch?list=PL1&v=aB3-_678901&t=42s ",
            "http://m.youtube.com/watch?v=aB3-_678901#t=1",
            "https://music.youtube.com/watch?v=aB3-_678901&si=x",
            "https://youtu.be/aB3-_678901?si=x",
            "youtu.be/aB3-_678901",
            "https://www.youtube.com/shorts/aB3-_678901/",
            "https://www.youtube.com/live/aB3-_678901?feature=share",
            "https://www.youtube.com/embed/aB3-_678901",
        ] {
            assert_eq!(video_id(link), Some("aB3-_678901"), "{link}");
        }
        for link in [
            "",
            "aB3-_678901",
            "https://www.youtube.com/",
            "https://www.youtube.com/playlist?list=PL1",
            "https://www.youtube.com/watch?av=aB3-_678901",
            "https://www.youtube.com/watch?v=curto",
            "https://youtu.be/aB3-_6789012",
            "https://youtu.be/aB3-_67890'",
            "https://youtube.com.exemplo.net/watch?v=aB3-_678901",
            "https://exemplo.net/youtu.be/aB3-_678901",
        ] {
            assert_eq!(video_id(link), None, "{link}");
        }
    }

    #[test]
    fn an_item_without_a_video_keeps_the_format_of_0_33() {
        let old = r#"{"id":1,"track_id":"00000000-0000-0000-0000-000000000007","duration_ms":10,"user_id":"00000000-0000-0000-0000-000000000001"}"#;
        let item: QueueItem = serde_json::from_str(old).unwrap();
        assert_eq!(item.video, None);
        assert_eq!(VIDEO_MAX_MS, 43_200_000, "12 h");
        assert_eq!(serde_json::to_string(&item).unwrap(), old);
    }

    #[test]
    fn commands_wire_format() {
        let json = |c: &MusicCommand| serde_json::to_string(c).unwrap();
        assert_eq!(json(&MusicCommand::Pause), r#"{"command":"pause"}"#);
        assert_eq!(
            json(&MusicCommand::Seek { position_ms: 1500 }),
            r#"{"command":"seek","position_ms":1500}"#
        );
        let next = r#"{"command":"next","item":7}"#;
        assert_eq!(
            serde_json::from_str::<MusicCommand>(next).unwrap(),
            MusicCommand::Next { item: 7 }
        );
    }
}
