//! Os sons de entrada e saída da sala de voz: quando tocar, a partir do `VOICE_STATE_UPDATE`; os
//! dois sons padrão, gerados aqui (sem arquivo), o de entrada subindo e o de saída descendo; e a
//! conversão de e para o PCM dos sons de cada pessoa (`proto::sound`). Também o som de mensagem nova.

use std::{
    collections::HashMap,
    hash::Hash,
    path::Path,
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

use proto::{
    ChannelId,
    sound::{self, MAX_BYTES},
};

use crate::{
    ringtone::{self, Clip},
    settings::Alerts,
};

/// Um som por pessoa (entrada e saída) ou por conversa (mensagem) a cada tanto, no máximo: entrar
/// e sair sem parar, ou uma conversa animada, não vira barulho.
const PER_KEY: Duration = Duration::from_secs(5);
const RATE: u32 = 48_000;
/// Cada som são duas notas de 0,15 s.
const NOTE_SECS: f32 = 0.15;
/// Mi5 e Lá5: a entrada sobe de uma para a outra, e a saída desce.
const LOW: f32 = 659.25;
const HIGH: f32 = 880.0;
const VOLUME: f32 = 0.25;
/// A mensagem é uma nota só, um Dó6 que some em 0,35 s: mais aguda e mais baixa que a entrada e a
/// saída, para não confundir.
const MESSAGE_NOTE: f32 = 1046.5;
const MESSAGE_SECS: f32 = 0.35;
const MESSAGE_VOLUME: f32 = 0.18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chime {
    Join,
    Leave,
}

impl Chime {
    pub fn clip(self) -> Arc<Clip> {
        static JOIN: LazyLock<Arc<Clip>> = LazyLock::new(|| Arc::new(notes(LOW, HIGH)));
        static LEAVE: LazyLock<Arc<Clip>> = LazyLock::new(|| Arc::new(notes(HIGH, LOW)));
        match self {
            Self::Join => JOIN.clone(),
            Self::Leave => LEAVE.clone(),
        }
    }
}

/// Duas notas seguidas, cada uma com um ataque curto e o fim caindo, para não estalar.
fn notes(first: f32, second: f32) -> Clip {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let per_note = (NOTE_SECS * RATE as f32) as usize;
    #[allow(clippy::cast_precision_loss)]
    let samples = [first, second]
        .iter()
        .flat_map(|&freq| {
            (0..per_note).map(move |i| {
                let t = i as f32 / RATE as f32;
                let attack = (t / 0.005).min(1.0);
                let decay = 1.0 - i as f32 / per_note as f32;
                (std::f32::consts::TAU * freq * t).sin() * attack * decay * VOLUME
            })
        })
        .collect();
    Clip { samples, rate: RATE }
}

/// O som de mensagem nova.
pub fn message_clip() -> Arc<Clip> {
    static MESSAGE: LazyLock<Arc<Clip>> = LazyLock::new(|| Arc::new(ping()));
    MESSAGE.clone()
}

/// Uma nota com a oitava de cima por dentro, caindo como um sino e chegando a zero no fim.
fn ping() -> Clip {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let len = (MESSAGE_SECS * RATE as f32) as usize;
    #[allow(clippy::cast_precision_loss)]
    let samples = (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let phase = std::f32::consts::TAU * MESSAGE_NOTE * t;
            let tone = phase.sin() * 0.8 + (phase * 2.0).sin() * 0.2;
            let attack = (t / 0.005).min(1.0);
            let decay = (-t * 12.0).exp() * (1.0 - i as f32 / len as f32);
            tone * attack * decay * MESSAGE_VOLUME
        })
        .collect();
    Clip { samples, rate: RATE }
}

/// Uma mensagem que acabou de chegar pelo WebSocket, vista por este app.
#[derive(Debug, Clone, Copy)]
pub struct Incoming {
    /// Você mandou, deste ou de outro computador.
    pub mine: bool,
    /// Escrita por alguém, e não o registro de uma chamada (que já tocou o toque dela).
    pub text: bool,
    /// De uma conversa privada; senão, de um canal de servidor.
    pub private: bool,
    /// A conversa dela está na tela, com a janela em foco.
    pub on_screen: bool,
    /// Você está sem som.
    pub deafened: bool,
    /// O seu status é Ocupado.
    pub busy: bool,
}

/// A mensagem toca o som?
pub fn message_sounds(alerts: Alerts, message: Incoming) -> bool {
    let wanted = if message.private { alerts.sound_private } else { alerts.sound_servers };
    let quiet = message.deafened || message.busy;
    wanted && message.text && !message.mine && !message.on_screen && !quiet
}

/// Lê o arquivo escolhido como som de entrada, de saída ou do quadro de áudios e o converte para o
/// PCM do servidor: mono, 16 bits, em `sound::RATE` Hz. Recusa o que passar de `max_secs`.
pub fn prepare(path: &Path, max_secs: u32) -> Result<Vec<u8>, String> {
    let clip = ringtone::decode(path)?;
    #[allow(clippy::cast_precision_loss)]
    let secs = clip.samples.len() as f32 / clip.rate.max(1) as f32;
    if secs > max_secs as f32 + 0.05 {
        let secs = format!("{secs:.1}").replace('.', ",");
        return Err(format!(
            "o áudio tem {secs} s, e o limite é {max_secs} s; corte o trecho e escolha de novo"
        ));
    }
    let max_bytes = (sound::RATE * max_secs * 2) as usize;
    let pcm = to_pcm(&clip, max_bytes);
    sound::check_pcm(&pcm, max_bytes)?;
    Ok(pcm)
}

/// `clip` em `sound::RATE` Hz e 16 bits, até `max_bytes`.
fn to_pcm(clip: &Clip, max_bytes: usize) -> Vec<u8> {
    let step = f64::from(clip.rate.max(1)) / f64::from(sound::RATE);
    let last = clip.samples.len().saturating_sub(1);
    (0..)
        .map(|i| f64::from(i) * step)
        .take_while(|pos| *pos <= last as f64)
        .take(max_bytes / 2)
        .flat_map(|pos| {
            // shortcut: interpolação linear; serve para sons de poucos segundos.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let i = pos as usize;
            #[allow(clippy::cast_possible_truncation)]
            let frac = (pos - pos.floor()) as f32;
            let (a, b) = (clip.samples[i], clip.samples[(i + 1).min(last)]);
            #[allow(clippy::cast_possible_truncation)]
            let value = ((a + (b - a) * frac).clamp(-1.0, 1.0) * 32_767.0) as i16;
            value.to_le_bytes()
        })
        .collect()
}

/// O PCM de um som de entrada ou saída baixado do servidor, pronto para tocar. Corta no limite
/// mesmo que o servidor mande mais.
pub fn from_pcm(pcm: &[u8]) -> Clip {
    let pcm = &pcm[..pcm.len().min(MAX_BYTES)];
    let samples = sound::samples(pcm).map(|s| f32::from(s) / 32_768.0).collect();
    Clip { samples, rate: sound::RATE }
}

/// O som de uma mudança de lugar na voz de alguém (`me`: você mesmo), de `old` para `new`, para
/// quem está em `mine` (o seu canal de voz nesse servidor). Mudar só o mute ou o deaf não toca.
pub fn chime_for(
    me: bool,
    mine: Option<ChannelId>,
    old: Option<ChannelId>,
    new: Option<ChannelId>,
) -> Option<Chime> {
    if old == new {
        return None;
    }
    if me {
        return Some(if new.is_some() { Chime::Join } else { Chime::Leave });
    }
    let mine = mine?;
    if new == Some(mine) {
        Some(Chime::Join)
    } else if old == Some(mine) {
        Some(Chime::Leave)
    } else {
        None
    }
}

/// Lembra quando tocou o último som de cada pessoa ou conversa.
#[derive(Debug)]
pub struct Throttle<K> {
    last: HashMap<K, Instant>,
}

impl<K> Default for Throttle<K> {
    fn default() -> Self {
        Self { last: HashMap::new() }
    }
}

impl<K: Eq + Hash> Throttle<K> {
    /// Pode tocar o som de `key` agora? Se sim, conta a partir de `now`.
    pub fn allow(&mut self, key: K, now: Instant) -> bool {
        if self.last.get(&key).is_some_and(|at| now.duration_since(*at) < PER_KEY) {
            return false;
        }
        self.last.retain(|_, at| now.duration_since(*at) < PER_KEY);
        self.last.insert(key, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use proto::UserId;

    use super::*;

    fn ch(n: u128) -> Option<ChannelId> {
        Some(ChannelId(uuid::Uuid::from_u128(n)))
    }

    #[test]
    fn who_hears_what() {
        let mine = ch(1);
        assert_eq!(chime_for(false, mine, None, ch(1)), Some(Chime::Join), "entrou no meu");
        assert_eq!(chime_for(false, mine, ch(1), None), Some(Chime::Leave), "saiu do meu");
        assert_eq!(chime_for(false, mine, ch(2), ch(1)), Some(Chime::Join), "veio de outro");
        assert_eq!(chime_for(false, mine, ch(1), ch(2)), Some(Chime::Leave), "foi para outro");
        assert_eq!(chime_for(false, mine, None, ch(2)), None, "entrou em outro");
        assert_eq!(chime_for(false, None, None, ch(1)), None, "não estou na voz");
        assert_eq!(chime_for(false, mine, ch(1), ch(1)), None, "só mudou o mute");
        assert_eq!(chime_for(true, None, None, ch(1)), Some(Chime::Join), "eu entrei");
        assert_eq!(chime_for(true, None, ch(1), None), Some(Chime::Leave), "eu saí");
        assert_eq!(chime_for(true, ch(2), ch(1), ch(2)), Some(Chime::Join), "eu troquei");
        assert_eq!(chime_for(true, mine, ch(1), ch(1)), None, "meu mute");
    }

    #[test]
    fn which_messages_sound() {
        let on = Alerts::default();
        let friend = Incoming {
            mine: false,
            text: true,
            private: true,
            on_screen: false,
            deafened: false,
            busy: false,
        };
        let server = Incoming { private: false, ..friend };
        assert!(message_sounds(on, friend), "de um amigo");
        assert!(message_sounds(on, server), "de um canal");
        assert!(!message_sounds(on, Incoming { mine: true, ..friend }), "a sua");
        assert!(!message_sounds(on, Incoming { text: false, ..friend }), "registro de chamada");
        assert!(!message_sounds(on, Incoming { on_screen: true, ..friend }), "você está lendo");
        assert!(!message_sounds(on, Incoming { deafened: true, ..friend }), "sem som");
        // Cada interruptor cala só o seu lado.
        let no_private = Alerts { sound_private: false, ..on };
        assert!(!message_sounds(no_private, friend) && message_sounds(no_private, server));
        let no_servers = Alerts { sound_servers: false, ..on };
        assert!(message_sounds(no_servers, friend) && !message_sounds(no_servers, server));
    }

    #[test]
    fn the_message_sound_is_short_soft_and_ends_in_silence() {
        let clip = message_clip();
        #[allow(clippy::cast_precision_loss)]
        let secs = clip.samples.len() as f32 / clip.rate as f32;
        assert!(secs < 0.5, "{secs} s");
        let peak = clip.samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
        assert!((0.05..=MESSAGE_VOLUME).contains(&peak), "{peak}");
        assert!(clip.samples[0].abs() < 0.001, "começa sem estalo");
        assert!(clip.samples.last().unwrap().abs() < 0.001, "termina sem estalo");
        assert_ne!(clip.samples, Chime::Join.clip().samples);
    }

    #[test]
    fn one_chime_per_person_every_five_seconds() {
        let (ana, bia) = (UserId(uuid::Uuid::from_u128(1)), UserId(uuid::Uuid::from_u128(2)));
        let t = Instant::now();
        let mut throttle = Throttle::default();
        assert!(throttle.allow(ana, t));
        assert!(!throttle.allow(ana, t + Duration::from_secs(4)));
        assert!(throttle.allow(bia, t + Duration::from_secs(4)), "outra pessoa toca");
        assert!(throttle.allow(ana, t + Duration::from_secs(5)));
    }

    #[test]
    fn pcm_goes_to_24_khz_and_is_cut_at_three_seconds() {
        let clip = Clip { samples: vec![0.5; 48_000], rate: 48_000 };
        let pcm = to_pcm(&clip, MAX_BYTES);
        assert_eq!(pcm.len(), 48_000, "1 s em 24 kHz, 2 bytes cada");
        let back = from_pcm(&pcm);
        assert_eq!(back.rate, 24_000);
        assert!((back.samples[100] - 0.5).abs() < 0.001);
        let long = Clip { samples: vec![0.5; 8000 * 4], rate: 8000 };
        assert_eq!(to_pcm(&long, MAX_BYTES).len(), MAX_BYTES, "4 s viram 3");
        assert_eq!(from_pcm(&vec![1; MAX_BYTES + 10]).samples.len(), MAX_BYTES / 2);
    }

    #[test]
    fn the_two_defaults_are_short_and_different() {
        let (join, leave) = (Chime::Join.clip(), Chime::Leave.clip());
        assert_ne!(join.samples, leave.samples);
        #[allow(clippy::cast_precision_loss)]
        let secs = join.samples.len() as f32 / join.rate as f32;
        assert!(secs < 0.5, "{secs} s");
        assert!(join.samples.iter().all(|s| s.abs() <= VOLUME));
    }
}
