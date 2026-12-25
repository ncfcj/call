//! A câmera do celular na sala: se ela está publicada, e o que o codificador precisa saber antes de
//! cada quadro. Quem filma e codifica é o Kotlin.

use std::{
    sync::{
        Mutex, Weak,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use nexus_cliente::{Banda, Cliente, Filmadora};

use crate::lock;

/// O próximo quadro pode sair, deste jeito.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct Take {
    /// Tem que ser um quadro-chave: alguém começou a ver, ou perdeu a imagem.
    pub key: bool,
    /// O que cabe na rede agora, em bits por segundo. `None`: sem limite conhecido.
    pub most_bits: Option<u32>,
}

/// Por onde a sua câmera sai. Vale de uma conexão para a outra.
#[derive(uniffi::Object)]
pub struct Film {
    room: Mutex<Room>,
    key: AtomicBool,
    /// O relógio do vídeo: um só, para trocar de câmera ou de conexão não voltar no tempo.
    began: Instant,
}

#[derive(Default)]
struct Room {
    client: Weak<Cliente>,
    wanted: bool,
    out: Option<(Filmadora, Banda)>,
    /// A faixa abriu: antes disso, o quadro se perderia.
    ready: bool,
}

impl Default for Film {
    fn default() -> Self {
        Self { room: Mutex::default(), key: AtomicBool::default(), began: Instant::now() }
    }
}

#[uniffi::export]
impl Film {
    /// Pergunte antes de codificar cada quadro. `None`: este não sai, porque ninguém o vê ou a
    /// rede está cheia (ele só chegaria atrasado).
    pub fn next(&self) -> Option<Take> {
        let room = lock(&self.room);
        let (_, budget) = room.out.as_ref().filter(|_| room.ready)?;
        if budget.camera_sem_publico() || budget.cheia() {
            return None;
        }
        Some(Take { key: self.key.swap(false, Relaxed), most_bits: budget.camera() })
    }

    /// Manda um quadro H.264 inteiro (Annex B); um quadro-chave leva os parâmetros junto.
    pub fn send(&self, frame: Vec<u8>) {
        let room = lock(&self.room);
        if let Some((out, _)) = room.out.as_ref().filter(|_| room.ready) {
            out.filmar(frame, ticks(self.began.elapsed()));
        }
    }

    /// O codificador recomeçou, ou perdeu um quadro: o próximo tem que ser chave.
    pub fn restart(&self) {
        self.key.store(true, Relaxed);
    }
}

impl Film {
    /// Uma conexão nova: a câmera ligada entra nela também.
    pub fn connected(&self, client: Weak<Cliente>) {
        let mut room = lock(&self.room);
        *room = Room { client, wanted: room.wanted, ..Room::default() };
        if room.wanted {
            room.publish();
        }
    }

    pub fn want(&self, wanted: bool) {
        let mut room = lock(&self.room);
        if std::mem::replace(&mut room.wanted, wanted) == wanted {
            return;
        }
        if wanted {
            room.publish();
        } else {
            (room.out, room.ready) = (None, false);
            if let Some(client) = room.client.upgrade() {
                client.parar_camera();
            }
        }
    }

    /// O servidor abriu a faixa.
    pub fn ready(&self) {
        let mut room = lock(&self.room);
        room.ready = room.out.is_some();
        drop(room);
        self.restart();
    }
}

/// O tempo no relógio do vídeo, de 90 kHz.
fn ticks(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_micros() * 9 / 100).unwrap_or(u64::MAX)
}

impl Room {
    fn publish(&mut self) {
        self.out = self.client.upgrade().map(|c| (c.publicar_camera(), c.banda()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_video_clock_runs_at_90_khz() {
        assert_eq!(ticks(Duration::from_secs(2)), 180_000);
    }
}
