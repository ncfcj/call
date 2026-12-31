//! O vídeo do YouTube da fila da sala, no player oficial, dentro da janela do Call. O YouTube exige o player
//! à vista, sem nada por cima e com pelo menos 200 x 200: por isso não dá para tocar só o som.
//!
//! O player é uma janela filha, presa no lugar que a interface reserva ([`Viewer::slot`]). O Windows a desenha
//! por cima de tudo que o iced desenha: com um menu ou diálogo aberto, ela precisa sair da frente
//! ([`Viewer::cover`]). Ela segue o ponto que o servidor conta, como o [`crate::music`] faz com as faixas: o que
//! muda aqui vai para ela em até [`TICK_MS`]; o que a pessoa faz nela volta como [`Event`].

mod slot;
#[cfg(windows)]
mod windows;

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::AtomicIsize},
    time::Instant,
};

use iced::{Rectangle, Task, futures::channel::mpsc::unbounded};
use proto::music::is_video_id;

use crate::music::Now;

/// De quanto em quanto tempo o player lê o que mostrar.
#[cfg(windows)]
const TICK_MS: u32 = 250;

/// O que o player mostra.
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
    /// O player não abriu, e por quê.
    Failed(String),
}

/// O que a interface e a thread do player dividem.
struct Shared {
    state: Mutex<State>,
    /// A janela do player (`HWND`), ou 0 enquanto ela não existe.
    #[cfg_attr(not(windows), allow(dead_code))]
    window: AtomicIsize,
}

struct State {
    /// `None`: o player fecha.
    show: Option<Show>,
    /// O lugar dele na janela do Call, na medida do iced.
    bounds: Option<Rectangle>,
    covered: bool,
}

impl State {
    /// Onde o player aparece agora.
    fn place(&self) -> Option<Rectangle> {
        self.bounds.filter(|_| self.show.is_some() && !self.covered)
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// O player aberto. Ao soltar, ele fecha.
pub struct Viewer(Arc<Shared>);

impl Viewer {
    /// Abre o player, com a tarefa que o liga à janela do Call e traz o que acontece nele. Ele fica numa thread
    /// só dele: o WebView2 quer uma fila de mensagens do Windows, e a do app não espera por ele.
    pub fn open(show: Show) -> (Self, Task<Event>) {
        let state = State { show: Some(show), bounds: None, covered: false };
        let shared = Arc::new(Shared { state: Mutex::new(state), window: AtomicIsize::new(0) });
        let (events, receiver) = unbounded();
        #[cfg(windows)]
        let start = windows::start(shared.clone(), events);
        #[cfg(not(windows))]
        let start = {
            let why = "O YouTube só toca no app do Windows.".to_owned();
            let _ = events.unbounded_send(Event::Failed(why));
            Task::none()
        };
        (Self(shared), Task::batch([start, Task::run(receiver, |event| event)]))
    }

    /// Muda o que o player mostra.
    pub fn update(&self, change: impl FnOnce(&mut Show)) {
        if let Some(show) = &mut self.0.state().show {
            change(show);
        }
    }

    /// Tira o player da frente, sem parar o vídeo, enquanto algo do Call está por cima do lugar dele.
    pub fn cover(&self, covered: bool) {
        self.change(|state| state.covered = covered);
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.0.state();
        let before = state.place();
        change(&mut state);
        let moved = state.place() != before;
        drop(state);
        if moved {
            #[cfg(windows)]
            windows::wake(&self.0);
        }
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.change(|state| state.show = None);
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
        // O player já diz à pessoa, na própria janela, por que um vídeo não toca.
        _ => {
            log::info!("youtube: {message}");
            None
        }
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
        for other in ["", "length", "length 7", "length 7 -1", "length x 1", "error 7 150", "ready"]
        {
            assert_eq!(event(other), None, "{other:?}");
        }
    }

    #[test]
    fn the_player_shows_only_in_a_place_with_nothing_over_it() {
        let (viewer, _task) = Viewer::open(show("aB3-_678901", true, 0, Instant::now()));
        let shared = viewer.0.clone();
        let place = || shared.state().place();
        viewer.update(|show| show.volume = 5);
        assert_eq!(shared.state().show.as_ref().unwrap().volume, 5);
        assert_eq!(place(), None, "a interface ainda não desenhou o lugar");
        let bounds = Rectangle { x: 10.0, y: 20.0, width: 480.0, height: 270.0 };
        viewer.change(|state| state.bounds = Some(bounds));
        assert_eq!(place(), Some(bounds));
        viewer.cover(true);
        assert_eq!(place(), None, "um menu abriu");
        viewer.cover(false);
        assert_eq!(place(), Some(bounds));
        drop(viewer);
        assert_eq!(place(), None);
        assert!(shared.state().show.is_none(), "a thread do player lê isto e fecha");
    }
}
