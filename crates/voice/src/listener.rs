//! O que chega de cada pessoa da sala: a voz e o som da tela, decodificados para a mistura, e quem
//! está falando.

use std::{
    collections::{HashMap, HashSet},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use call_core::level_db;
use nexus_cliente::{Participante, ParticipanteId};

use crate::{Incoming, SPEAKING_DB, Sound};

/// Quanto tempo depois do último trecho alto a pessoa ainda conta como falando.
const SPEAKING_HOLD: Duration = Duration::from_millis(400);
/// De quanto em quanto tempo rever quem está falando: o anel acende junto com a voz.
pub const SPEAKING_TICK: Duration = Duration::from_millis(50);

/// O lado de quem ouve. Uma por sala, na tarefa que recebe os avisos dela.
#[derive(Default)]
pub struct Listener {
    voices: HashMap<ParticipanteId, Incoming>,
    screens: HashMap<ParticipanteId, Incoming>,
    /// A última vez que a voz de cada um chegou alta, e a sua.
    loud: HashMap<ParticipanteId, Instant>,
    my_loud: Option<Instant>,
}

impl Listener {
    /// Um pacote da voz de `from`, no horário `tempo` do relógio dela.
    pub fn voice(&mut self, sound: &Sound, from: ParticipanteId, tempo: u64, data: &[u8]) {
        let incoming = self.voices.entry(from).or_default();
        let samples = incoming.receive(tempo, data);
        if let Some(losses) = incoming.losses() {
            log::info!("voz nova: a voz de {}: {losses}", from.0);
        }
        if samples.is_empty() {
            return;
        }
        if level_db(&samples) >= SPEAKING_DB {
            self.loud.insert(from, Instant::now());
        }
        if let Ok(mut mixer) = sound.mixer.lock() {
            mixer.push(from, &samples, tempo, Instant::now());
        }
    }

    /// Um pacote do som da tela de `from`.
    pub fn screen(&mut self, sound: &Sound, from: ParticipanteId, tempo: u64, data: &[u8]) {
        let incoming = self.screens.entry(from).or_insert_with(|| Incoming::new(2));
        let samples = incoming.receive(tempo, data);
        if let Some(losses) = incoming.losses() {
            log::info!("tela nova: o som dela: {losses}");
        }
        if let Ok(mut mixer) = sound.mixer.lock() {
            mixer.push_screen(from, &samples);
        }
    }

    /// A tela (ou outra publicação) de `from` acabou: a próxima começa com um decodificador novo.
    pub fn screen_ended(&mut self, from: ParticipanteId) {
        self.screens.remove(&from);
    }

    /// `id` saiu da sala.
    pub fn left(&mut self, sound: &Sound, id: ParticipanteId) {
        self.voices.remove(&id);
        self.screens.remove(&id);
        self.loud.remove(&id);
        if let Ok(mut mixer) = sound.mixer.lock() {
            mixer.left(id);
        }
    }

    /// As identidades de quem está falando em `now`, com a sua (`me`). Pergunte a cada
    /// [`SPEAKING_TICK`].
    pub fn speaking(
        &mut self,
        sound: &Sound,
        me: &str,
        people: &[Participante],
        now: Instant,
    ) -> HashSet<String> {
        if sound.my_voice.swap(false, Ordering::Relaxed) {
            self.my_loud = Some(now);
        }
        who_speaks((me, self.my_loud), people, &self.loud, now)
    }
}

/// As identidades de quem está falando em `now`: você (`me`, com a última vez que a sua voz saiu
/// alta; o Nexus só lista os outros) e os outros, pelo último trecho alto que chegou de cada um.
fn who_speaks(
    me: (&str, Option<Instant>),
    people: &[Participante],
    loud: &HashMap<ParticipanteId, Instant>,
    now: Instant,
) -> HashSet<String> {
    let recent = |at: Option<&Instant>| at.is_some_and(|t| now.duration_since(*t) < SPEAKING_HOLD);
    let mut speaking: HashSet<String> =
        people.iter().filter(|p| recent(loud.get(&p.id))).map(|p| p.identidade.clone()).collect();
    if recent(me.1.as_ref()) {
        speaking.insert(me.0.to_owned());
    }
    speaking
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Encoder, FRAME, tests::tone};

    fn person(id: u64, identidade: &str) -> Participante {
        Participante {
            id: ParticipanteId(id),
            identidade: identidade.into(),
            nome: String::new(),
            publicacoes: Vec::new(),
        }
    }

    /// Uma sala com a Ana, e o que ela manda: um tom.
    struct Room {
        listener: Listener,
        sound: Sound,
        packets: Vec<Vec<u8>>,
    }

    const ANA: ParticipanteId = ParticipanteId(1);

    impl Room {
        fn new() -> Self {
            let mut encoder = Encoder::new();
            let packets = tone(440.0).iter().map(|f| encoder.encode(f).unwrap()).collect();
            Self { listener: Listener::default(), sound: Sound::default(), packets }
        }

        /// O nível do que toca nos próximos 100 ms.
        fn plays(&self) -> f32 {
            let mut mixer = self.sound.mixer.lock().unwrap();
            let played: Vec<f32> = (0..FRAME * 5).map(|_| mixer.next_stereo().0).collect();
            level_db(&played)
        }

        fn sends(&mut self, send: fn(&mut Listener, &Sound, ParticipanteId, u64, &[u8])) {
            for (n, packet) in self.packets.iter().enumerate().take(10) {
                send(&mut self.listener, &self.sound, ANA, (n * FRAME) as u64, packet);
            }
        }

        fn speaking(&mut self) -> Vec<String> {
            let people = [person(1, "ana"), person(2, "bia")];
            let now = Instant::now();
            self.listener.speaking(&self.sound, "eu", &people, now).into_iter().collect()
        }
    }

    #[test]
    fn a_voice_that_arrives_plays_and_lights_up() {
        let mut room = Room::new();
        assert_eq!(room.speaking(), [""; 0]);
        room.sends(Listener::voice);
        assert!(room.plays() > -20.0);
        assert_eq!(room.speaking(), ["ana"]);
        room.sends(Listener::voice);
        room.listener.left(&room.sound, ANA);
        assert_eq!(room.speaking(), [""; 0]);
        assert!(room.plays() < -90.0, "o que faltava tocar foi junto");
        room.sends(Listener::voice);
        assert!(room.plays() > -20.0, "quem volta começa do zero");
    }

    #[test]
    fn a_quiet_voice_does_not_light_up() {
        let mut room = Room::new();
        let mut encoder = Encoder::new();
        room.packets = (0..10).map(|_| encoder.encode(&[0.0; FRAME]).unwrap()).collect();
        room.sends(Listener::voice);
        assert_eq!(room.speaking(), [""; 0]);
    }

    #[test]
    fn your_voice_lights_you_up() {
        let mut room = Room::new();
        room.sound.my_voice.store(true, Ordering::Relaxed);
        assert_eq!(room.speaking(), ["eu"]);
        assert!(!room.sound.my_voice.load(Ordering::Relaxed), "vale por uma olhada");
        assert_eq!(room.speaking(), ["eu"], "e o anel segura um pouco");
    }

    #[test]
    fn the_sound_of_the_next_screen_starts_over() {
        let mut room = Room::new();
        room.sends(Listener::screen);
        assert!(room.plays() > -20.0);
        room.plays();
        room.sends(Listener::screen);
        assert!(room.plays() < -90.0, "pacotes repetidos não tocam");
        room.listener.screen_ended(ANA);
        room.sends(Listener::screen);
        assert!(room.plays() > -20.0);
    }

    #[test]
    fn you_and_the_others_light_up_while_speaking() {
        let people = [person(1, "ana"), person(2, "bia")];
        let start = Instant::now();
        let loud = HashMap::from([(ParticipanteId(1), start)]);
        let names = |mine, at| {
            let mut names: Vec<_> =
                who_speaks(("eu", mine), &people, &loud, at).into_iter().collect();
            names.sort();
            names
        };
        assert_eq!(names(Some(start), start), ["ana", "eu"], "você também acende");
        assert_eq!(names(None, start), ["ana"], "calado, só os outros");
        assert!(names(Some(start), start + SPEAKING_HOLD).is_empty(), "apaga ao parar de falar");
    }
}
