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
        if level_db(&samples) > SPEAKING_DB {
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

    #[test]
    fn you_and_the_others_light_up_while_speaking() {
        let person = |id, identidade: &str| Participante {
            id: ParticipanteId(id),
            identidade: identidade.into(),
            nome: String::new(),
            publicacoes: Vec::new(),
        };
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
