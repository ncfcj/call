//! A sala do Nexus e o som dela. As regras ficam em [`crate::call`]: aqui se faz o que elas pedem e
//! se conta o que aconteceu.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, atomic::Ordering::Relaxed, mpsc},
    time::{Duration, Instant},
};

use call_voice::{Capture, Listener, Mixer, Playback, SPEAKING_TICK, Sound};
use nexus_cliente::{Aviso, Cliente, Falante, Opcoes, Participante};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::{
    audio::Audio,
    call::{RoomEvent, Tuning},
    film::Film,
    lock,
    video::{VideoKind, Videos},
};

/// Para entrar na sala, e depois para a voz poder sair.
const ENTER_WITHIN: Duration = Duration::from_secs(10);
const SPEAK_WITHIN: Duration = Duration::from_secs(15);
/// Mais avisos que isto esperando, e o celular não está dando conta de decodificar: a voz da fila
/// já é velha. Pular até a de agora mantém a conversa ao vivo, e uma queda não fica sem ser vista.
const BEHIND: usize = 100;

/// O que a conexão, o microfone e a caixa de som dividem. Sobrevive às trocas de conexão: numa
/// troca de rede, o aparelho de som não fecha.
#[derive(Default)]
pub struct Line {
    pub sound: Arc<Sound>,
    /// Por onde a voz sai agora.
    out: Mutex<Option<Falante>>,
}

impl Line {
    /// O microfone, já ligado ao codificador. `clean` tira o eco e o ruído aqui, e não no aparelho.
    pub fn microphone(self: &Arc<Self>, clean: bool) -> Result<Capture, String> {
        let (frames_tx, frames) = mpsc::channel();
        let line = self.clone();
        std::thread::spawn(move || {
            call_voice::encode(&frames, |packet, samples| {
                if let Some(out) = lock(&line.out).as_ref() {
                    out.falar_trecho(packet, samples);
                }
            });
        });
        Capture::new(1, call_voice::RATE, clean, self.sound.clone(), frames_tx)
    }

    /// A mistura, para uma saída com `channels` canais.
    pub fn speaker(&self, channels: usize) -> Result<Playback, String> {
        Playback::new(channels, call_voice::RATE, self.sound.clone())
    }

    fn connected(&self, out: Option<Falante>) {
        self.sound.can_speak.store(out.is_some(), Relaxed);
        *lock(&self.out) = out;
    }
}

/// O som ligado e a sala aberta, de uma chamada ou da troca entre duas.
#[derive(Default)]
pub struct Phone {
    pub line: Arc<Line>,
    pub videos: Arc<Videos>,
    pub film: Arc<Film>,
    audio: Mutex<Option<Audio>>,
    room: Mutex<Option<Arc<Cliente>>>,
}

impl Phone {
    /// Liga o som, se ainda não está ligado. Sem `mic` (a pessoa não deixou), só ouve.
    pub fn start_audio(&self, mic: bool, clean: bool) {
        lock(&self.audio).get_or_insert_with(|| Audio::open(&self.line, mic, clean));
    }

    /// Reabre o som com outra escolha, se ele está ligado.
    pub fn reopen_audio(&self, mic: bool, clean: bool) {
        let mut audio = lock(&self.audio);
        if let Some(old) = audio.take() {
            old.close();
            *audio = Some(Audio::open(&self.line, mic, clean));
        }
    }

    /// Como o som está aberto: com microfone, e com a limpeza do Call.
    #[cfg(test)]
    pub fn audio(&self) -> Option<(bool, bool)> {
        lock(&self.audio).as_ref().map(|a| (a.mic, a.clean))
    }

    pub fn tune(&self, tuning: &Tuning) {
        let sound = &self.line.sound;
        sound.mic_open.store(tuning.mic_open, Relaxed);
        sound.deafened.store(tuning.silent, Relaxed);
        let mut mixer = lock(&sound.mixer);
        mixer.gains = tuning.gains.iter().copied().collect();
        mixer.screen_gains = tuning.screen_gains.iter().copied().collect();
        drop(mixer);
        self.film.want(tuning.camera);
    }

    /// Passa a usar a conexão `client`, no lugar da que houver, e conta em `on` o que vier dela.
    pub fn enter(
        &self,
        me: String,
        client: Cliente,
        news: UnboundedReceiver<Aviso>,
        on: impl Fn(RoomEvent) + Send + 'static,
    ) {
        let client = Arc::new(client);
        self.line.connected(None);
        // Largar a antiga fecha a conexão dela.
        *lock(&self.room) = Some(client.clone());
        *lock(&self.line.sound.mixer) = Mixer::default();
        let weak = Arc::downgrade(&client);
        self.videos.connected(weak.clone());
        self.film.connected(weak.clone());
        let ends = (self.line.clone(), self.videos.clone(), self.film.clone());
        tokio::spawn(follow(me, ends, weak, news, on));
    }

    /// Acabou a chamada: fecha a sala e o som.
    pub fn close(&self) {
        self.line.connected(None);
        self.film.want(false);
        lock(&self.room).take();
        // Fechar o aparelho de som espera as threads dele, e quem chama pode ser a da tela.
        let audio = lock(&self.audio).take();
        std::thread::spawn(move || audio.map(Audio::close));
        *lock(&self.line.sound.mixer) = Mixer::default();
    }
}

/// Entra na sala com o token que o servidor do Call deu.
pub async fn enter(
    url: String,
    token: String,
) -> Result<(Cliente, UnboundedReceiver<Aviso>), String> {
    let options = Opcoes {
        url,
        token,
        publicar: true,
        recebe_tela: true,
        recebe_camera: true,
        escolhe_telas: true,
        escolhe_cameras: true,
        ..Opcoes::default()
    };
    tokio::time::timeout(ENTER_WITHIN, Cliente::entrar(options))
        .await
        .map_err(|_| "o servidor de voz não respondeu".to_owned())?
        .map_err(|err| err.to_string())
}

/// A tarefa de uma conexão: quem entra e sai, a voz que chega e quem está falando.
async fn follow(
    me: String,
    (line, videos, film): (Arc<Line>, Arc<Videos>, Arc<Film>),
    client: std::sync::Weak<Cliente>,
    mut news: UnboundedReceiver<Aviso>,
    on: impl Fn(RoomEvent),
) {
    let sound = &line.sound;
    let mut listener = Listener::default();
    let mut people: Vec<Participante> = Vec::new();
    let mut speaking = HashSet::new();
    let mut tick = tokio::time::interval(SPEAKING_TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut speak_by = Some(Instant::now() + SPEAK_WITHIN);
    loop {
        let event = tokio::select! {
            event = news.recv() => event,
            _ = tick.tick() => {
                if speak_by.is_some_and(|by| Instant::now() > by) {
                    on(RoomEvent::Failed("a rede não deixou a voz sair".to_owned()));
                    return;
                }
                let next = listener.speaking(sound, &me, &people, Instant::now());
                if next != speaking {
                    speaking.clone_from(&next);
                    on(RoomEvent::Speaking(next));
                }
                continue;
            }
        };
        // Sem ninguém com a conexão, outra tomou o lugar desta.
        let (Some(event), Some(client)) = (event, client.upgrade()) else { return };
        match event {
            Aviso::BemVindo { participantes, .. } => people = participantes,
            Aviso::Entrou(person) => {
                people.retain(|p| p.id != person.id);
                people.push(person);
            }
            Aviso::Saiu(id) => {
                people.retain(|p| p.id != id);
                listener.left(sound, id);
            }
            Aviso::Publicou { de, publicacao } => {
                if let Some(person) = people.iter_mut().find(|p| p.id == de) {
                    person.publicacoes.push(publicacao);
                }
            }
            Aviso::DeixouDePublicar { de, publicacao } => {
                if let Some(person) = people.iter_mut().find(|p| p.id == de) {
                    person.publicacoes.retain(|p| p.id != publicacao);
                }
                listener.screen_ended(de);
            }
            Aviso::PodeFalar => {
                speak_by = None;
                line.connected(Some(client.falante()));
                on(RoomEvent::Joined);
                continue;
            }
            Aviso::Voz { de, tempo, dados } => {
                if (..BEHIND).contains(&news.len()) {
                    listener.voice(sound, de, tempo, &dados);
                }
                continue;
            }
            Aviso::SomDaTela { de, tempo, dados } => {
                listener.screen(sound, de, tempo, &dados);
                continue;
            }
            Aviso::Tela { de, tempo, dados, .. } => {
                videos.frame(de, VideoKind::Screen, &dados, tempo);
                continue;
            }
            Aviso::Camera { de, tempo, dados } => {
                videos.frame(de, VideoKind::Camera, &dados, tempo);
                continue;
            }
            Aviso::PodeMostrarCamera => {
                film.ready();
                continue;
            }
            Aviso::PedidoDeQuadroChaveDaCamera => {
                film.restart();
                continue;
            }
            Aviso::Removido(why) => {
                line.connected(None);
                on(RoomEvent::Removed(why));
                return;
            }
            Aviso::Caiu(why) => {
                log::warn!("a sala fechou ({why})");
                line.connected(None);
                on(if speak_by.is_some() { RoomEvent::Failed(why) } else { RoomEvent::Lost });
                return;
            }
            _ => continue,
        }
        let others = others(&people, &me);
        videos.people(others.iter());
        on(RoomEvent::People(others));
    }
}

/// Os outros da sala, cada um uma vez só: quem entra de novo ainda aparece por um instante com a
/// conexão antiga, e vale a mais nova.
fn others(people: &[Participante], me: &str) -> Vec<Participante> {
    let newest = |p: &&Participante| {
        !people.iter().any(|other| other.identidade == p.identidade && other.id.0 > p.id.0)
    };
    people.iter().filter(|p| p.identidade != me).filter(newest).cloned().collect()
}

#[cfg(test)]
#[path = "room_tests.rs"]
mod tests;
