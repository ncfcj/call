//! O vídeo do YouTube da fila da sala, no player oficial, numa janela própria. O YouTube exige o player à
//! vista, sem nada por cima e com pelo menos 200 x 200: por isso não dá para tocar só o som.
//!
//! A janela segue o ponto que o servidor conta, como o [`crate::music`] faz com as faixas. O que muda aqui
//! vai para ela em até [`TICK_MS`]; o que a pessoa faz nela volta como [`Event`].

#[cfg(windows)]
mod windows;

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Instant,
};

use iced::futures::channel::mpsc::{UnboundedReceiver, unbounded};
use proto::music::is_video_id;

use crate::music::Now;

/// De quanto em quanto tempo a janela lê o que mostrar.
#[cfg(windows)]
const TICK_MS: u32 = 250;

/// O que a janela mostra.
#[derive(Debug, Clone)]
pub struct Show {
    pub now: Now,
    /// De 0 a 100.
    pub volume: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Event {
    /// Quanto dura o vídeo do item.
    Length {
        item: u32,
        duration_ms: u32,
    },
    /// A pessoa clicou no vídeo.
    Pause,
    Play,
    /// A pessoa fechou a janela.
    Closed,
    /// A janela não abriu, e por quê.
    Failed(String),
}

/// A janela aberta. Ao soltar, ela fecha.
pub struct Viewer(Arc<Mutex<Option<Show>>>);

impl Viewer {
    /// Abre a janela numa thread só dela: o WebView2 quer uma fila de mensagens do Windows, e a do app não
    /// espera por ele.
    pub fn open(show: Show) -> (Self, UnboundedReceiver<Event>) {
        let show = Arc::new(Mutex::new(Some(show)));
        let (events, receiver) = unbounded();
        #[cfg(windows)]
        {
            let show = show.clone();
            std::thread::spawn(move || {
                if let Err(err) = windows::run(&show, &events) {
                    log::error!("youtube: a janela não abriu ({err})");
                    let why =
                        "O player do YouTube não abriu. Confira se o WebView2 está instalado.";
                    let _ = events.unbounded_send(Event::Failed(why.to_owned()));
                }
            });
        }
        #[cfg(not(windows))]
        let _ =
            events.unbounded_send(Event::Failed("O YouTube só toca no app do Windows.".to_owned()));
        (Self(show), receiver)
    }

    /// Muda o que a janela mostra.
    pub fn update(&self, change: impl FnOnce(&mut Show)) {
        if let Some(show) = &mut *self.0.lock().unwrap_or_else(PoisonError::into_inner) {
            change(show);
        }
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// O aviso para a página (`youtube/player.html`): item, id do vídeo, tocando, segundos e volume. `None`: o
/// id não tem a forma de um id do YouTube, e não vai para a página.
#[cfg_attr(not(windows), allow(dead_code))]
fn order(show: &Show, at: Instant) -> Option<String> {
    let id = &show.now.video.as_ref().filter(|video| is_video_id(&video.id))?.id;
    let ms = show.now.position_ms(at).max(0);
    let playing = u8::from(show.now.playing);
    Some(format!("{} {id} {playing} {}.{:03} {}", show.now.item, ms / 1000, ms % 1000, show.volume))
}

/// O que a página contou. `None`: nada que interesse ao app.
#[cfg_attr(not(windows), allow(dead_code))]
fn event(message: &str) -> Option<Event> {
    let mut words = message.split(' ');
    match words.next()? {
        "length" => Some(Event::Length {
            item: words.next()?.parse().ok()?,
            duration_ms: words.next()?.parse().ok()?,
        }),
        "pause" => Some(Event::Pause),
        "play" => Some(Event::Play),
        "error" => {
            // O player já diz à pessoa o que houve, na própria janela.
            log::warn!("youtube: o vídeo não tocou ({message})");
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use proto::{MusicPlayer, QueueItem, TrackId, UserId, Video};
    use uuid::Uuid;

    use super::*;

    fn show(id: &str, playing: bool, position_ms: i64, heard: Instant) -> Show {
        let item = QueueItem {
            id: 7,
            track_id: TrackId(Uuid::nil()),
            duration_ms: 200_000,
            user_id: UserId(Uuid::nil()),
            video: Some(Video { id: id.into(), title: "Clipe".into() }),
        };
        let player =
            MusicPlayer { items: vec![item], current: 7, playing, position_ms, repeat: false };
        Show { now: Now::new(&player, heard).unwrap(), volume: 80 }
    }

    #[test]
    fn the_page_hears_the_point_of_the_room() {
        let heard = Instant::now();
        let at = heard + Duration::from_millis(2_005);
        let order = |id, playing, ms| order(&show(id, playing, ms, heard), at);
        assert_eq!(order("aB3-_678901", true, 40_000).unwrap(), "7 aB3-_678901 1 42.005 80");
        assert_eq!(order("aB3-_678901", false, 40_000).unwrap(), "7 aB3-_678901 0 40.000 80");
        assert_eq!(order("aB3-_678901", false, -500).unwrap(), "7 aB3-_678901 0 0.000 80");
        assert_eq!(order("x 1 0 0 0 0", true, 0), None, "um id estranho não vai para a página");
    }

    #[test]
    fn the_page_tells_what_happened() {
        assert_eq!(event("length 7 213061"), Some(Event::Length { item: 7, duration_ms: 213_061 }));
        assert_eq!((event("pause"), event("play")), (Some(Event::Pause), Some(Event::Play)));
        for other in ["", "length", "length 7", "length 7 -1", "length x 1", "error 7 150", "oi"] {
            assert_eq!(event(other), None, "{other:?}");
        }
    }

    #[test]
    fn dropping_the_viewer_closes_the_window() {
        let (viewer, _events) = Viewer::open(show("aB3-_678901", true, 0, Instant::now()));
        let shared = viewer.0.clone();
        viewer.update(|show| show.volume = 5);
        assert_eq!(shared.lock().unwrap().as_ref().unwrap().volume, 5);
        drop(viewer);
        assert!(shared.lock().unwrap().is_none());
    }
}
