//! Os sons de entrada e saída da sala de voz: quando tocar, a partir do `VOICE_STATE_UPDATE`; os
//! dois sons padrão, gerados aqui (sem arquivo), o de entrada subindo e o de saída descendo; e a
//! conversão de e para o PCM dos sons de cada pessoa (`proto::sound`).

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

use proto::{
    ChannelId, UserId,
    sound::{self, MAX_BYTES, MAX_SECS},
};

use crate::ringtone::{self, Clip};

/// Um som por pessoa a cada tanto, no máximo: entrar e sair sem parar não vira barulho.
const PER_USER: Duration = Duration::from_secs(5);
const RATE: u32 = 48_000;
/// Cada som são duas notas de 0,15 s.
const NOTE_SECS: f32 = 0.15;
/// Mi5 e Lá5: a entrada sobe de uma para a outra, e a saída desce.
const LOW: f32 = 659.25;
const HIGH: f32 = 880.0;
const VOLUME: f32 = 0.25;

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

/// Lê o arquivo escolhido como som de entrada ou saída e o converte para o PCM do servidor:
/// mono, 16 bits, em `sound::RATE` Hz. Recusa o que passar de [`MAX_SECS`].
pub fn prepare(path: &Path) -> Result<Vec<u8>, String> {
    let clip = ringtone::decode(path)?;
    #[allow(clippy::cast_precision_loss)]
    let secs = clip.samples.len() as f32 / clip.rate.max(1) as f32;
    if secs > MAX_SECS as f32 + 0.05 {
        return Err(format!("o áudio tem {secs:.1} s, e o limite é {MAX_SECS} s"));
    }
    let pcm = to_pcm(&clip);
    sound::check_pcm(&pcm)?;
    Ok(pcm)
}

/// `clip` em `sound::RATE` Hz e 16 bits, até [`MAX_BYTES`].
fn to_pcm(clip: &Clip) -> Vec<u8> {
    let step = f64::from(clip.rate.max(1)) / f64::from(sound::RATE);
    let last = clip.samples.len().saturating_sub(1);
    (0..)
        .map(|i| f64::from(i) * step)
        .take_while(|pos| *pos <= last as f64)
        .take(MAX_BYTES / 2)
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

/// O PCM baixado do servidor, pronto para tocar. Corta em [`MAX_SECS`] mesmo que o servidor
/// mande mais.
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

/// Lembra quando tocou o último som de cada pessoa.
#[derive(Debug, Default)]
pub struct Throttle {
    last: HashMap<UserId, Instant>,
}

impl Throttle {
    /// Pode tocar o som de `user` agora? Se sim, conta a partir de `now`.
    pub fn allow(&mut self, user: UserId, now: Instant) -> bool {
        if self.last.get(&user).is_some_and(|at| now.duration_since(*at) < PER_USER) {
            return false;
        }
        self.last.retain(|_, at| now.duration_since(*at) < PER_USER);
        self.last.insert(user, now);
        true
    }
}

#[cfg(test)]
mod tests {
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
        let pcm = to_pcm(&clip);
        assert_eq!(pcm.len(), 48_000, "1 s em 24 kHz, 2 bytes cada");
        let back = from_pcm(&pcm);
        assert_eq!(back.rate, 24_000);
        assert!((back.samples[100] - 0.5).abs() < 0.001);
        let long = Clip { samples: vec![0.5; 8000 * 4], rate: 8000 };
        assert_eq!(to_pcm(&long).len(), MAX_BYTES, "4 s viram 3");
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
