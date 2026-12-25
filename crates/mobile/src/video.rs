//! As telas e as câmeras que estão à vista no celular.
//!
//! Só chega o que alguma [`Video`] aberta mostra: abrir uma pede ao servidor, e fechar a última
//! daquela pessoa para de receber. A pessoa é a mesma depois de uma troca de rede, e o pedido se
//! refaz sozinho na conexão nova.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Condvar, Mutex, Weak},
    time::{Duration, Instant},
};

use nexus_cliente::{Cliente, Participante, ParticipanteId};

use crate::lock;

/// Quadros esperando o decodificador; mais que isso, ele não está dando conta, e o certo é pular
/// para a imagem de agora.
const MOST_WAITING: usize = 30;
/// O pedido de quadro-chave pode se perder: sem imagem, ele se repete.
const ASK_AGAIN: Duration = Duration::from_millis(500);

/// Que vídeo de uma pessoa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum VideoKind {
    Screen,
    Camera,
}

/// Um quadro H.264 inteiro, pronto para o decodificador.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Frame {
    pub data: Vec<u8>,
    /// O relógio dele, em microssegundos.
    pub time_us: i64,
}

/// Uma imagem à vista. O Kotlin a fecha quando ela sai da tela.
#[derive(uniffi::Object)]
pub struct Video {
    of: Key,
    all: Weak<Videos>,
    queue: Mutex<Queue>,
    arrived: Condvar,
}

/// A pessoa, pela identidade, e o vídeo dela.
type Key = (String, VideoKind);

#[derive(Default)]
struct Queue {
    frames: VecDeque<(Arc<[u8]>, u64)>,
    /// O último quadro entregue serve de base para o próximo da fila.
    flowing: bool,
    asked: Option<Instant>,
}

#[uniffi::export]
impl Video {
    /// O próximo quadro, esperando por ele até `wait_ms`. O primeiro é sempre um quadro-chave.
    pub fn next(&self, wait_ms: u32) -> Option<Frame> {
        let wait = Duration::from_millis(wait_ms.into());
        let queue = lock(&self.queue);
        let waited = self.arrived.wait_timeout_while(queue, wait, |q| q.frames.is_empty());
        let (mut queue, _) = waited.unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some((data, time)) = queue.frames.pop_front() else {
            let ask = queue.wants_key(Instant::now());
            drop(queue);
            if ask {
                self.ask_key();
            }
            return None;
        };
        Some(Frame { data: data.to_vec(), time_us: microseconds(time) })
    }

    /// O decodificador recomeçou: só serve um quadro-chave.
    pub fn restart(&self) {
        lock(&self.queue).restart();
        self.ask_key();
    }
}

impl Video {
    fn ask_key(&self) {
        if let Some(all) = self.all.upgrade() {
            all.ask_key(&self.of);
        }
    }

    fn push(&self, data: &Arc<[u8]>, time: u64) {
        lock(&self.queue).push(data, time);
        self.arrived.notify_one();
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        if let Some(all) = self.all.upgrade() {
            all.closed(&self.of);
        }
    }
}

impl Queue {
    fn push(&mut self, data: &Arc<[u8]>, time: u64) {
        if self.frames.len() >= MOST_WAITING {
            self.restart();
        }
        if !self.flowing && !is_key(data) {
            return;
        }
        self.flowing = true;
        self.frames.push_back((data.clone(), time));
    }

    fn restart(&mut self) {
        self.frames.clear();
        self.flowing = false;
    }

    /// Falta um quadro-chave, e já é hora de pedir (de novo).
    fn wants_key(&mut self, now: Instant) -> bool {
        let due = self.asked.is_none_or(|at| now.duration_since(at) >= ASK_AGAIN);
        if self.flowing || !due {
            return false;
        }
        self.asked = Some(now);
        true
    }
}

/// Todas as imagens à vista, e a conexão de onde elas vêm.
#[derive(Default)]
pub struct Videos {
    open: Mutex<HashMap<Key, Vec<Weak<Video>>>>,
    room: Mutex<Room>,
}

#[derive(Default)]
struct Room {
    client: Weak<Cliente>,
    people: HashMap<String, ParticipanteId>,
    /// O que já foi pedido nesta conexão.
    asked: HashSet<(ParticipanteId, VideoKind)>,
}

impl Videos {
    pub fn open(self: &Arc<Self>, user: String, kind: VideoKind) -> Arc<Video> {
        let of = (user, kind);
        let video = Arc::new(Video {
            of: of.clone(),
            all: Arc::downgrade(self),
            queue: Mutex::default(),
            arrived: Condvar::new(),
        });
        lock(&self.open).entry(of).or_default().push(Arc::downgrade(&video));
        self.follow();
        video
    }

    fn closed(&self, of: &Key) {
        let mut open = lock(&self.open);
        if let Some(videos) = open.get_mut(of) {
            videos.retain(|v| v.strong_count() > 0);
            if videos.is_empty() {
                open.remove(of);
            }
        }
        drop(open);
        self.follow();
    }

    /// Uma conexão nova: o que está à vista se pede de novo nela.
    pub fn connected(&self, client: Weak<Cliente>) {
        *lock(&self.room) = Room { client, ..Room::default() };
    }

    pub fn people<'a>(&self, people: impl Iterator<Item = &'a Participante>) {
        lock(&self.room).people = people.map(|p| (p.identidade.clone(), p.id)).collect();
        self.follow();
    }

    pub fn frame(&self, from: ParticipanteId, kind: VideoKind, data: &Arc<[u8]>, time: u64) {
        let user = lock(&self.room).people.iter().find(|(_, id)| **id == from).map(|p| p.0.clone());
        let Some(user) = user else { return };
        // Fora da trava: largar aqui a última referência de uma imagem chama o `closed`.
        let videos: Vec<_> = lock(&self.open)
            .get(&(user, kind))
            .into_iter()
            .flatten()
            .filter_map(Weak::upgrade)
            .collect();
        for video in videos {
            video.push(data, time);
        }
    }

    fn ask_key(&self, (user, kind): &Key) {
        let room = lock(&self.room);
        let (Some(client), Some(id)) = (room.client.upgrade(), room.people.get(user)) else {
            return;
        };
        match kind {
            VideoKind::Screen => client.pedir_quadro_chave(*id),
            VideoKind::Camera => client.pedir_quadro_chave_da_camera(*id),
        }
    }

    #[cfg(test)]
    pub fn nothing_asked(&self) -> bool {
        lock(&self.room).asked.is_empty()
    }

    /// Acerta com o servidor o que chega: o que está à vista, e nada mais.
    fn follow(&self) {
        let mut room = lock(&self.room);
        let wanted: HashSet<_> = lock(&self.open)
            .keys()
            .filter_map(|(user, kind)| Some((*room.people.get(user)?, *kind)))
            .collect();
        let Some(client) = room.client.upgrade() else { return };
        let tell = |(id, kind): &(ParticipanteId, VideoKind), on| match kind {
            VideoKind::Screen => client.assistir_tela(*id, on),
            VideoKind::Camera => client.ver_camera(*id, on),
        };
        wanted.difference(&room.asked).for_each(|v| tell(v, true));
        room.asked.difference(&wanted).for_each(|v| tell(v, false));
        room.asked = wanted;
    }
}

/// O quadro pode ser o primeiro: traz uma imagem inteira (NAL 5) ou os parâmetros dela (NAL 7).
fn is_key(annex_b: &[u8]) -> bool {
    annex_b.windows(4).any(|w| w[..3] == [0, 0, 1] && matches!(w[3] & 0x1f, 5 | 7))
}

/// Do relógio do vídeo, de 90 kHz.
fn microseconds(time: u64) -> i64 {
    i64::try_from(time.saturating_mul(100) / 9).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(nal: u8, n: u8) -> Arc<[u8]> {
        Arc::from([0, 0, 0, 1, 0x60 | nal, n])
    }

    fn numbers(video: &Video) -> Vec<u8> {
        std::iter::from_fn(|| video.next(0)).map(|f| f.data[5]).collect()
    }

    fn video() -> Arc<Video> {
        Arc::new(Videos::default()).open("ana".into(), VideoKind::Screen)
    }

    #[test]
    fn it_starts_at_a_key_frame_and_keeps_the_order() {
        let video = video();
        for (n, nal) in [1, 7, 1, 1].into_iter().enumerate() {
            video.push(&frame(nal, u8::try_from(n).unwrap()), 0);
        }
        assert_eq!(numbers(&video), [1, 2, 3]);
        video.restart();
        video.push(&frame(1, 4), 0);
        video.push(&frame(5, 5), 0);
        assert_eq!(numbers(&video), [5], "depois de recomeçar, só a partir de outro quadro-chave");
    }

    #[test]
    fn a_slow_decoder_jumps_to_the_next_key_frame() {
        let video = video();
        video.push(&frame(5, 0), 0);
        for n in 1..=30 {
            video.push(&frame(1, n), 0);
        }
        assert_eq!(numbers(&video), [0; 0], "a fila cheia não fica atrasada");
        video.push(&frame(5, 31), 0);
        assert_eq!(numbers(&video), [31]);
    }

    #[test]
    fn a_full_queue_still_plays_in_order() {
        let video = video();
        video.push(&frame(5, 0), 0);
        for n in 1..30 {
            video.push(&frame(1, n), 0);
        }
        assert_eq!(numbers(&video), (0..30).collect::<Vec<_>>());
    }

    #[test]
    fn it_asks_for_a_key_frame_until_one_comes_but_not_all_the_time() {
        let (mut queue, now) = (Queue::default(), Instant::now());
        assert!(queue.wants_key(now));
        assert!(!queue.wants_key(now + ASK_AGAIN / 2));
        assert!(queue.wants_key(now + ASK_AGAIN));
        queue.push(&frame(5, 0), 0);
        assert!(!queue.wants_key(now + ASK_AGAIN * 9));
    }

    #[test]
    fn the_clock_is_in_microseconds() {
        assert_eq!(microseconds(90_000), 1_000_000);
    }
}
