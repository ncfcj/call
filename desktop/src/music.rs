//! A música da sala neste PC: preparar o arquivo escolhido para a biblioteca do grupo e tocar a faixa
//! do player no ponto que o servidor conta. As telas ficam em `chat/music.rs`.

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, PoisonError},
    time::{Duration, Instant},
};

use call_voice::{Converter, Mixer, RATE, Sound, TRACK_FRAME, TrackDecoder, TrackEncoder};
use proto::{
    MusicPlayer, TrackId, Video,
    music::{CHUNK_PACKETS, MAX_MINUTES, PACKET_BYTES, PACKET_MS, TITLE_MAX, clean_title},
};
use tokio::{sync::watch, task::JoinSet};

use crate::audio_file::Reader;

/// O maior arquivo aberto: 10 min de WAV estéreo em 96 kHz e 24 bits.
const MAX_FILE: u64 = 400 * 1024 * 1024;
/// O volume a que toda música é levada, para uma não gritar depois da outra e para a conversa caber
/// por cima (-23 dBFS de média, como a TV).
const LOUDNESS: f32 = 0.07;
/// Uma gravação muito baixa sobe até tanto; além disso, o que aparece é o chiado.
const MAX_BOOST: f32 = 4.0;

/// Uma música pronta para enviar.
#[derive(Clone)]
pub struct Upload {
    pub title: String,
    pub artist: Option<String>,
    pub track: Vec<u8>,
}

/// Lê o arquivo escolhido e o converte para o formato do servidor (`proto::music`). O arquivo é lido
/// duas vezes, a primeira só para medir o volume: inteiro na memória, seriam 230 MB.
pub fn prepare(path: &Path) -> Result<Upload, String> {
    let mut reader = Reader::open(path, MAX_FILE)?;
    let title = reader.title.take().and_then(|title| tag(&title));
    let artist = reader.artist.take().and_then(|artist| tag(&artist));
    let gain = gain(&mut reader)?;

    let mut reader = Reader::open(path, MAX_FILE)?;
    let mut converter = Converter::with_channels(reader.rate, RATE, 2)?;
    let mut encoder = TrackEncoder::new();
    let mut samples = Vec::new();
    while let Some((interleaved, channels)) = reader.next()? {
        samples.clear();
        converter.push(&stereo(&interleaved, channels, gain), &mut samples);
        encoder.push(&samples)?;
    }
    // O conversor trabalha em blocos: um pouco de silêncio empurra o último para fora.
    samples.clear();
    converter.push(&vec![0.0; reader.rate as usize / 25 * 2], &mut samples);
    encoder.push(&samples)?;
    Ok(Upload {
        title: title.unwrap_or_else(|| file_title(path)),
        artist,
        track: encoder.finish()?,
    })
}

/// Os dois lados de um áudio de `channels` canais, no volume `gain`. De um surround, ficam os
/// da frente.
fn stereo(interleaved: &[f32], channels: usize, gain: f32) -> Vec<f32> {
    interleaved
        .chunks_exact(channels)
        .flat_map(|frame| [frame[0] * gain, frame[1.min(channels - 1)] * gain])
        .collect()
}

/// Por quanto multiplicar a música para ela chegar a [`LOUDNESS`] sem passar do máximo. De quebra,
/// confere a duração.
fn gain(reader: &mut Reader) -> Result<f32, String> {
    let most = u64::from(MAX_MINUTES * 60 * reader.rate);
    let (mut frames, mut count, mut sum, mut peak) = (0_u64, 0_u64, 0.0_f64, 0.0_f32);
    while let Some((samples, channels)) = reader.next()? {
        frames += (samples.len() / channels) as u64;
        if frames > most {
            return Err(format!("a música passa de {MAX_MINUTES} minutos"));
        }
        count += samples.len() as u64;
        sum += samples.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
        peak = samples.iter().fold(peak, |peak, s| peak.max(s.abs()));
    }
    if peak == 0.0 {
        return Err("o arquivo não tem som".to_owned());
    }
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let loudness = (sum / count as f64).sqrt() as f32;
    Ok((LOUDNESS / loudness).min(MAX_BOOST).min(1.0 / peak))
}

/// Uma etiqueta do arquivo no que o servidor aceita; `None` se não sobra nada.
pub fn tag(text: &str) -> Option<String> {
    let visible: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let short: String = visible.trim().chars().take(TITLE_MAX).collect();
    clean_title(&short).ok()
}

/// O título de um arquivo sem etiqueta: o nome dele, sem a extensão.
fn file_title(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    tag(&stem).unwrap_or_else(|| "Sem título".to_owned())
}

/// O que tocar agora, contado pelo relógio deste PC a partir do último aviso do servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    pub item: u32,
    pub track: TrackId,
    /// Um vídeo do YouTube, que quem mostra é o [`crate::youtube`].
    pub video: Option<Video>,
    pub duration_ms: i64,
    pub playing: bool,
    position_ms: i64,
    heard: Instant,
    /// A faixa seguinte, para o começo dela já estar aqui na virada.
    next: Option<TrackId>,
}

impl Now {
    /// O estado que `player` descreve, recebido em `heard`.
    pub fn new(player: &MusicPlayer, heard: Instant) -> Option<Self> {
        let index = player.items.iter().position(|item| item.id == player.current)?;
        let item = &player.items[index];
        let next = player.items.get(index + 1).or(player.items.first().filter(|_| player.repeat));
        Some(Self {
            item: item.id,
            track: item.track_id,
            video: item.video.clone(),
            duration_ms: i64::from(item.duration_ms),
            playing: player.playing,
            position_ms: player.position_ms,
            heard,
            next: next.filter(|item| item.video.is_none()).map(|item| item.track_id),
        })
    }

    /// O ponto da faixa em `at`. Negativo: ela ainda vai começar.
    pub fn position_ms(&self, at: Instant) -> i64 {
        if !self.playing {
            return self.position_ms;
        }
        let elapsed = i64::try_from(at.duration_since(self.heard).as_millis()).unwrap_or(i64::MAX);
        self.position_ms.saturating_add(elapsed).min(self.duration_ms)
    }
}

/// Quanto manter decodificado à frente do que toca: cobre uma pausa do computador.
const AHEAD_MS: usize = 600;
/// De quanto em quanto tempo completar o que está à frente.
const STEP: Duration = Duration::from_millis(100);
/// Até quanto o que toca aqui pode se afastar do ponto do servidor.
const MAX_DRIFT_MS: i64 = 300;
/// Ao cair no meio da faixa, quantos pacotes decodificar antes sem tocar: o Opus se apoia nos
/// anteriores.
const PREROLL: u32 = 4;
/// Quanto antes do fim baixar o começo da faixa seguinte.
const NEXT_SOON_MS: i64 = 20_000;
/// Quanto esperar para pedir de novo um pedaço que não veio.
const RETRY: Duration = Duration::from_secs(2);

/// Um pedaço de uma faixa: ela e a posição do pedaço ([`CHUNK_PACKETS`] cada).
type Chunk = (TrackId, u32);

/// Quem enche a mistura com a faixa atual.
struct Deck {
    /// A faixa que está sendo decodificada e o próximo pacote dela.
    track: Option<TrackId>,
    packet: u32,
    decoder: TrackDecoder,
    chunks: HashMap<Chunk, Vec<u8>>,
}

impl Deck {
    fn new() -> Self {
        Self { track: None, packet: 0, decoder: TrackDecoder::new(), chunks: HashMap::new() }
    }

    /// Completa a música da mistura para ela estar no ponto de `now` em `at`. Devolve os pedaços que
    /// faltam, do mais urgente ao menos.
    fn step(&mut self, sound: &Sound, now: &Now, at: Instant) -> Vec<Chunk> {
        let position = now.position_ms(at);
        let total = u32::try_from(now.duration_ms).unwrap_or(0) / PACKET_MS;
        let queued = {
            let mut mixer = mixer(sound);
            if now.playing {
                mixer.music.play();
            } else {
                mixer.music.pause();
            }
            mixer.music.queued_ms()
        };
        let ahead = i64::try_from(queued).unwrap_or(i64::MAX);
        let drift = i64::from(self.packet * PACKET_MS) - ahead - position;
        let finished = self.packet >= total && position + MAX_DRIFT_MS >= now.duration_ms;
        let same = self.track == Some(now.track);
        if !same || (!finished && (queued == 0 || drift.abs() > MAX_DRIFT_MS)) {
            self.cue(sound, now.track, position);
        }

        let mut samples = Vec::new();
        while mixer_ms(&samples) + self.queued_ms(sound) < AHEAD_MS && self.packet < total {
            let Some(packet) = self.read(now.track, self.packet) else { break };
            samples.extend(packet);
            self.packet += 1;
        }
        if !samples.is_empty() {
            mixer(sound).music.push(&samples);
        }
        self.missing(now, position, total)
    }

    /// Recomeça do ponto `position` de `track`, se o pedaço dele já chegou. Senão, fica em silêncio.
    fn cue(&mut self, sound: &Sound, track: TrackId, position: i64) {
        mixer(sound).music.clear();
        self.track = Some(track);
        self.decoder = TrackDecoder::new();
        let point = u32::try_from(position.max(0)).unwrap_or(u32::MAX) / PACKET_MS;
        self.packet = point;
        if !self.chunks.contains_key(&(track, point / CHUNK_PACKETS)) {
            return;
        }
        // Ainda vai começar: o silêncio até lá entra na fila, e ela começa na hora certa.
        let wait = usize::try_from(-position).unwrap_or(0) * RATE as usize / 1000 * 2;
        if wait > 0 {
            mixer(sound).music.push(&vec![0.0; wait]);
        }
        for before in point.saturating_sub(PREROLL)..point {
            self.read(track, before);
        }
    }

    fn queued_ms(&self, sound: &Sound) -> usize {
        mixer(sound).music.queued_ms()
    }

    /// Decodifica um pacote, se o pedaço dele está aqui.
    fn read(&mut self, track: TrackId, packet: u32) -> Option<Vec<f32>> {
        let chunk = self.chunks.get(&(track, packet / CHUNK_PACKETS))?;
        let start = (packet % CHUNK_PACKETS) as usize * PACKET_BYTES;
        let bytes = chunk.get(start..start + PACKET_BYTES).unwrap_or_default();
        Some(self.decoder.decode(bytes))
    }

    /// Os pedaços que vêm a seguir e não estão aqui. O resto sai da memória.
    fn missing(&mut self, now: &Now, position: i64, total: u32) -> Vec<Chunk> {
        let current = self.packet / CHUNK_PACKETS;
        let mut wanted: Vec<Chunk> = [current, current + 1]
            .into_iter()
            .filter(|chunk| chunk * CHUNK_PACKETS < total)
            .map(|chunk| (now.track, chunk))
            .collect();
        if now.duration_ms - position < NEXT_SOON_MS {
            wanted.extend(now.next.map(|track| (track, 0)));
        }
        self.chunks.retain(|chunk, _| wanted.contains(chunk));
        wanted.retain(|chunk| !self.chunks.contains_key(chunk));
        wanted
    }
}

fn mixer(sound: &Sound) -> std::sync::MutexGuard<'_, Mixer> {
    sound.mixer.lock().unwrap_or_else(PoisonError::into_inner)
}

fn mixer_ms(samples: &[f32]) -> usize {
    samples.len() / TRACK_FRAME * PACKET_MS as usize
}

/// Toca na mistura de `sound` o que `now` disser, até `now` fechar. O `fetch` baixa um pedaço, a
/// partir do pacote dado.
pub async fn run<F>(
    sound: Arc<Sound>,
    mut now: watch::Receiver<Now>,
    fetch: impl Fn(TrackId, u32) -> F,
) where
    F: Future<Output = Result<Vec<u8>, String>> + Send + 'static,
{
    let mut deck = Deck::new();
    // Ao sair desta função, os downloads no meio param junto.
    let mut downloads = JoinSet::new();
    // Os pedidos no ar, e os que falharam há pouco.
    let mut asked: HashMap<Chunk, Option<Instant>> = HashMap::new();
    let mut step = tokio::time::interval(STEP);
    step.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let current = now.borrow_and_update().clone();
        asked.retain(|_, failed| failed.is_none_or(|at| at.elapsed() < RETRY));
        for chunk in deck.step(&sound, &current, Instant::now()) {
            if asked.contains_key(&chunk) {
                continue;
            }
            asked.insert(chunk, None);
            let download = fetch(chunk.0, chunk.1 * CHUNK_PACKETS);
            downloads.spawn(async move { (chunk, download.await) });
        }
        tokio::select! {
            _ = step.tick() => {}
            changed = now.changed() => if changed.is_err() { break },
            Some(done) = downloads.join_next() => match done {
                Ok((chunk, Ok(bytes))) => {
                    asked.remove(&chunk);
                    deck.chunks.insert(chunk, bytes);
                }
                Ok((chunk, Err(err))) => {
                    log::warn!("música: um pedaço da faixa não veio ({err})");
                    asked.insert(chunk, Some(Instant::now()));
                }
                Err(_) => {}
            },
        }
    }
}

/// A música parou: o que já estava na mistura não toca.
pub fn silence(sound: &Sound) {
    let mut mixer = mixer(sound);
    mixer.music.pause();
    mixer.music.clear();
}

#[cfg(test)]
mod tests {
    use proto::{QueueItem, UserId, music::check_track};
    use uuid::Uuid;

    use super::*;

    fn id(n: u128) -> TrackId {
        TrackId(Uuid::from_u128(n))
    }

    /// Um WAV mono de 16 bits com estas amostras.
    fn wav(name: &str, rate: u32, samples: &[i16]) -> std::path::PathBuf {
        let data = u32::try_from(samples.len() * 2).unwrap();
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + data).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16_u32.to_le_bytes());
        out.extend([1, 0, 1, 0]); // PCM, mono
        out.extend(rate.to_le_bytes());
        out.extend((rate * 2).to_le_bytes());
        out.extend([2, 0, 16, 0]);
        out.extend(b"data");
        out.extend(data.to_le_bytes());
        out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        let dir = std::env::temp_dir().join(format!("call-musica-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, out).unwrap();
        path
    }

    /// `secs` segundos de um tom de 300 Hz, com o pico em `peak`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn tone(rate: u32, secs: u32, peak: f32) -> Vec<i16> {
        (0..rate * secs)
            .map(|i| (i as f32 * 300.0 * std::f32::consts::TAU / rate as f32).sin())
            .map(|s| (s * peak * 32_767.0) as i16)
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let count = samples.len() as f32;
        (samples.iter().map(|s| s * s).sum::<f32>() / count).sqrt()
    }

    #[test]
    fn a_file_becomes_a_track_at_the_common_volume() {
        for (name, peak) in [("Alta\u{7}  demais.wav", 1.0), ("baixa.wav", 0.05)] {
            let upload = prepare(&wav(name, 44_100, &tone(44_100, 2, peak))).unwrap();
            let packets = check_track(&upload.track).unwrap();
            assert!((100..=103).contains(&packets), "2 s: {packets} pacotes");
            let mut decoder = TrackDecoder::new();
            let sound: Vec<f32> =
                upload.track.chunks(PACKET_BYTES).flat_map(|p| decoder.decode(p)).collect();
            let middle = rms(&sound[48_000..144_000]);
            assert!((middle - LOUDNESS).abs() < 0.005, "{name}: {middle}");
        }
        assert_eq!(file_title(Path::new("/x/Alta\u{7}demais.wav")), "Alta demais");
        assert_eq!(file_title(Path::new("/x/ .wav")), "Sem título");
        assert_eq!(tag(&"ã".repeat(200)).unwrap().chars().count(), TITLE_MAX);
    }

    #[test]
    fn a_near_silent_file_is_not_blown_up_and_a_bad_one_is_refused() {
        let quiet = prepare(&wav("quieta.wav", 8_000, &tone(8_000, 2, 0.001))).unwrap();
        let mut decoder = TrackDecoder::new();
        let sound: Vec<f32> =
            quiet.track.chunks(PACKET_BYTES).flat_map(|p| decoder.decode(p)).collect();
        assert!(rms(&sound) < 0.004, "sobe até {MAX_BOOST} vezes");

        let error = |path: &Path| prepare(path).err().unwrap();
        assert!(error(&wav("muda.wav", 8_000, &[0; 8_000])).contains("não tem som"));
        let long = tone(8_000, MAX_MINUTES * 60 + 1, 0.5);
        assert!(error(&wav("longa.wav", 8_000, &long)).contains("10 minutos"));
        assert!(error(Path::new("/x/nota.txt")).contains("aceitos"));
    }

    #[test]
    fn a_surround_keeps_the_front_and_a_mono_fills_both_sides() {
        assert_eq!(stereo(&[0.1, 0.2], 1, 2.0), [0.2, 0.2, 0.4, 0.4]);
        assert_eq!(stereo(&[0.1, 0.2, 0.9, 0.3, 0.4, 0.9], 3, 1.0), [0.1, 0.2, 0.3, 0.4]);
    }

    fn player(tracks: &[u128], current: u32, position_ms: i64) -> MusicPlayer {
        let item = |(n, track): (usize, &u128)| QueueItem {
            id: u32::try_from(n).unwrap(),
            track_id: id(*track),
            duration_ms: 30_000,
            user_id: UserId(Uuid::nil()),
            video: None,
        };
        MusicPlayer {
            items: tracks.iter().enumerate().map(item).collect(),
            current,
            playing: true,
            position_ms,
            repeat: false,
        }
    }

    #[test]
    fn the_point_runs_with_the_clock_of_this_computer() {
        let heard = Instant::now();
        let mut state = player(&[7, 8], 0, -500);
        let now = Now::new(&state, heard).unwrap();
        assert_eq!((now.track, now.next), (id(7), Some(id(8))));
        assert_eq!(now.position_ms(heard), -500);
        assert_eq!(now.position_ms(heard + Duration::from_secs(3)), 2500);
        assert_eq!(now.position_ms(heard + Duration::from_secs(60)), 30_000);
        state.playing = false;
        let paused = Now::new(&state, heard).unwrap();
        assert_eq!(paused.position_ms(heard + Duration::from_secs(3)), -500);

        state.current = 1;
        assert_eq!(Now::new(&state, heard).unwrap().next, None, "é a última");
        state.repeat = true;
        assert_eq!(Now::new(&state, heard).unwrap().next, Some(id(7)));
        state.current = 9;
        assert_eq!(Now::new(&state, heard), None, "um item que não existe");
    }

    /// 30 s de silêncio, com um tom só entre 20 s e 25 s.
    fn track_with_a_tone() -> Vec<u8> {
        let mut encoder = TrackEncoder::new();
        #[allow(clippy::cast_precision_loss)]
        let sample = |i: u32| match i / RATE {
            20..25 => 0.3 * (i as f32 * 300.0 * std::f32::consts::TAU / RATE as f32).sin(),
            _ => 0.0,
        };
        let sound: Vec<f32> = (0..RATE * 30).flat_map(|i| [sample(i); 2]).collect();
        encoder.push(&sound).unwrap();
        encoder.finish().unwrap()
    }

    /// Uma saída de mentira, que toca enquanto o relógio anda.
    struct Room {
        deck: Deck,
        sound: Sound,
        track: Vec<u8>,
        at: Instant,
    }

    impl Room {
        fn new() -> Self {
            let track = track_with_a_tone();
            Self { deck: Deck::new(), sound: Sound::default(), track, at: Instant::now() }
        }

        /// Um passo de 100 ms; devolve o que tocou nele. O que faltar chega para o passo seguinte.
        fn step(&mut self, now: &Now) -> Vec<f32> {
            for (track, chunk) in self.deck.step(&self.sound, now, self.at) {
                let start = (chunk * CHUNK_PACKETS) as usize * PACKET_BYTES;
                let end = (start + CHUNK_PACKETS as usize * PACKET_BYTES).min(self.track.len());
                self.deck.chunks.insert((track, chunk), self.track[start..end].to_vec());
            }
            self.at += STEP;
            let mut mixer = mixer(&self.sound);
            (0..RATE / 10).map(|_| mixer.next_stereo().0).collect()
        }

        /// Toca até ouvir o tom; devolve o ponto da faixa em que ele começou, em ms.
        fn tone_at(&mut self, now: &Now) -> i64 {
            for _ in 0..300 {
                let start = now.position_ms(self.at);
                let heard = self.step(now);
                if let Some(first) = heard.iter().position(|s| s.abs() > 0.1) {
                    return start + i64::try_from(first).unwrap() * 1000 / i64::from(RATE);
                }
            }
            panic!("o tom não tocou");
        }
    }

    #[test]
    fn the_sound_is_at_the_point_of_the_server() {
        for start in [18_500, 15_990, 19_730] {
            let mut room = Room::new();
            let now = Now::new(&player(&[7], 0, start), room.at).unwrap();
            let tone = room.tone_at(&now);
            assert!((19_960..=20_040).contains(&tone), "de {start}: o tom saiu em {tone}");
        }
    }

    #[test]
    fn a_new_point_from_the_server_moves_the_sound() {
        let mut room = Room::new();
        let now = Now::new(&player(&[7], 0, -500), room.at).unwrap();
        for _ in 0..20 {
            assert!(room.step(&now).iter().all(|s| s.abs() < 0.01));
        }
        assert_eq!(room.deck.packet * PACKET_MS, 2000, "1,5 s tocados e 0,5 à frente");
        let now = Now::new(&player(&[7], 0, 19_000), room.at).unwrap();
        let tone = room.tone_at(&now);
        assert!((19_960..=20_040).contains(&tone), "{tone}");

        // Pausado, silêncio; ao voltar, segue do mesmo ponto, sem recomeçar.
        let mut state = player(&[7], 0, now.position_ms(room.at));
        state.playing = false;
        let paused = Now::new(&state, room.at).unwrap();
        room.step(&paused);
        assert!(room.step(&paused).iter().all(|s| *s == 0.0));
        state.playing = true;
        let packet = room.deck.packet;
        let back = Now::new(&state, room.at).unwrap();
        assert!(room.step(&back).iter().any(|s| s.abs() > 0.1));
        assert!(room.deck.packet - packet <= 5, "não recomeçou");
    }

    #[test]
    fn the_track_ends_quietly_and_the_next_one_is_ready() {
        let mut room = Room::new();
        let mut state = player(&[7, 8], 0, 29_000);
        let now = Now::new(&state, room.at).unwrap();
        for _ in 0..15 {
            room.step(&now);
        }
        assert_eq!(room.deck.packet, 1500, "o fim não recomeça a faixa");
        assert!(room.deck.chunks.contains_key(&(id(8), 0)), "o começo da próxima já está aqui");
        assert!(room.deck.chunks.len() <= 2, "e o que passou saiu da memória");

        (state.current, state.position_ms) = (1, 20_000);
        let next = Now::new(&state, room.at).unwrap();
        room.step(&next);
        assert_eq!(room.deck.track, Some(id(8)));
        assert!(room.step(&next).iter().any(|s| s.abs() > 0.1));
    }

    #[tokio::test]
    async fn the_music_downloads_what_it_plays_and_stops_with_the_player() {
        let track = Arc::new(track_with_a_tone());
        let sound = Arc::new(Sound::default());
        let (sender, receiver) =
            watch::channel(Now::new(&player(&[7], 0, 20_000), Instant::now()).unwrap());
        let fetch = move |_, from: u32| {
            let track = track.clone();
            async move {
                let start = from as usize * PACKET_BYTES;
                let end = (start + CHUNK_PACKETS as usize * PACKET_BYTES).min(track.len());
                Ok(track[start..end].to_vec())
            }
        };
        let task = tokio::spawn(run(sound.clone(), receiver, fetch));
        let waited = tokio::time::timeout(Duration::from_secs(10), async {
            while mixer(&sound).music.queued_ms() < 500 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });
        waited.await.expect("a música não chegou à mistura");
        drop(sender);
        task.await.unwrap();
        silence(&sound);
        assert_eq!(mixer(&sound).music.queued_ms(), 0);
    }
}
