//! A tela e a câmera pelo Nexus: o lado de quem assiste (decodificar e entregar o quadro mais
//! novo) e as peças do lado de quem transmite (codificar a imagem e o som). A captura continua no
//! [`crate::screen`] e no [`crate::camera`].
//!
//! O atraso manda (a meta é 10 ms de ponta a ponta): nenhum quadro espera outro. Quem assiste
//! decodifica assim que chega e põe na `Slot` só o mais novo; se o decodificador ficar para trás,
//! pula o que pode ser pulado e, se nem assim alcança, joga fora o que acumulou e pede um
//! quadro-chave, em vez de mostrar a tela atrasada. A memória
//! não cresce: as filas têm tamanho fixo e as imagens são reaproveitadas.

use std::{
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, SyncSender, TrySendError},
    },
    time::{Duration, Instant},
};

use nexus_cliente::{Banda, Espectador, Filmadora, ParticipanteId, Projetor, Relogio};
use nexus_video::{
    Ajustes, Codificado, Codificador, CodificadorAutomatico, Decodificador,
    DecodificadorAutomatico, Erro, Imagem, Quadro, Textura, Uso, e_dispensavel, e_quadro_chave,
};

use crate::{
    latency::{Latency, Shots, Trip},
    video::{Frame, Tap},
};

/// Um quadro esperando o decodificador há mais que isto: ele ficou para trás, e recomeça de um
/// quadro-chave. Com menos, ele alcança pulando os quadros de que nenhum outro depende: vários de
/// uma vez são só a rede que segurou e soltou, e recomeçar por isso virava um slideshow (o
/// quadro-chave é grande, e atrás dele chegam mais vários de uma vez).
const LATE: Duration = Duration::from_millis(250);
/// O tamanho da fila até o decodificador: meio segundo a 60 fps. Cheia, o quadro novo cai (e o
/// próximo quadro-chave recupera).
const QUEUE: usize = 32;
/// Sem imagem depois de pedir um quadro-chave, de quanto em quanto tempo pedir de novo. O pedido
/// ou o próprio quadro-chave podem se perder no caminho, e o Nexus ignora pedidos a menos de
/// 300 ms um do outro: pedir uma vez só deixava o vídeo parado para sempre.
const KEY_RETRY: Duration = Duration::from_millis(500);

/// Um quadro H.264 que chegou.
struct Arrival {
    data: Arc<[u8]>,
    /// Quando chegou o primeiro pacote dele, e quando ficou completo.
    first: Instant,
    complete: Instant,
}

/// A tela que você assiste: uma thread decodifica os quadros de uma pessoa e entrega o mais novo
/// no [`Tap`]. Largar o `Watcher` para a thread.
pub struct Watcher {
    who: ParticipanteId,
    frames: SyncSender<Arrival>,
    tap: Tap,
    /// O atraso, medido só na tela.
    latency: Option<Arc<Latency>>,
}

impl Watcher {
    pub fn start(who: ParticipanteId, espectador: Espectador, clock: Relogio) -> Self {
        Self::with(who, Some(Latency::new(clock)), move || espectador.pedir_quadro_chave(who))
    }

    /// A câmera de `who`: o mesmo decodificador, com o pedido de quadro-chave da câmera.
    pub fn start_camera(who: ParticipanteId, espectador: Espectador) -> Self {
        Self::with(who, None, move || espectador.pedir_quadro_chave_da_camera(who))
    }

    /// Com quem pede o quadro-chave (`ask_key`) à parte, para os testes.
    fn with(
        who: ParticipanteId,
        latency: Option<Arc<Latency>>,
        ask_key: impl Fn() + Send + 'static,
    ) -> Self {
        let (frames, rx) = mpsc::sync_channel(QUEUE);
        let tap = Tap::default();
        let out = tap.clone();
        // Quem passa a assistir começa de um quadro-chave.
        ask_key();
        let meter = latency.clone();
        std::thread::spawn(move || decode(&rx, &out, meter.as_ref(), &ask_key));
        Self { who, frames, tap, latency }
    }

    pub fn who(&self) -> ParticipanteId {
        self.who
    }

    pub fn tap(&self) -> Tap {
        self.tap.clone()
    }

    /// O atraso da tela agora, em milissegundos, se dá para medir.
    pub fn latency_ms(&self) -> Option<u32> {
        self.latency.as_ref()?.now_ms()
    }

    /// Um quadro H.264 que acabou de ficar completo, com o primeiro pacote em `first`. Sem lugar na
    /// fila, cai (o decodificador vai pedir um quadro-chave quando notar o buraco).
    pub fn push(&self, data: Arc<[u8]>, first: Instant) {
        let arrival = Arrival { data, first, complete: Instant::now() };
        if let Err(TrySendError::Full(_)) = self.frames.try_send(arrival) {
            log::debug!("tela nova: decodificador atrasado, quadro descartado");
        }
    }
}

/// A espera por uma imagem: desde quando, o último pedido de quadro-chave e o que chegou enquanto
/// isso (sem quadros, a culpa é do caminho; com quadros-chave, é do decodificador).
struct Stall {
    since: Instant,
    asked: Instant,
    retries: u32,
    frames: u32,
    keys: u32,
}

impl Stall {
    fn new() -> Self {
        let now = Instant::now();
        Self { since: now, asked: now, retries: 0, frames: 0, keys: 0 }
    }
}

/// A thread do decodificador: até o `Watcher` cair.
fn decode(
    rx: &mpsc::Receiver<Arrival>,
    tap: &Tap,
    latency: Option<&Arc<Latency>>,
    ask_key: &dyn Fn(),
) {
    // `CALL_DECODIFICADOR=software` deixa só o OpenH264 (para comparar, ou contornar um driver).
    let hardware = std::env::var("CALL_DECODIFICADOR").as_deref() != Ok("software");
    let mut decoder = match DecodificadorAutomatico::novo(hardware) {
        Ok(d) => d,
        Err(err) => {
            log::warn!("tela nova: decodificador não abriu ({err})");
            return;
        }
    };
    let kind = if decoder.usando_hardware() { "hardware" } else { "software (OpenH264)" };
    log::info!("vídeo novo: decodificador por {kind}");
    let mut spare = Imagem::nova();
    // Sem referência: só um quadro-chave serve.
    let mut waiting_key = true;
    // Acaba quando sai uma imagem, não quando o quadro-chave chega. O `Watcher` já pediu o
    // primeiro.
    let mut stall = Some(Stall::new());
    let mut pending = Vec::with_capacity(QUEUE);
    loop {
        let received = match &mut stall {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(stall) => {
                if stall.asked.elapsed() >= KEY_RETRY {
                    // Na primeira vez e a cada 5 s.
                    if stall.retries.is_multiple_of(10) {
                        log::info!(
                            "vídeo novo: parado há {} ms, pedindo o quadro-chave de novo \
                             (chegaram {} quadros, {} deles chave)",
                            stall.since.elapsed().as_millis(),
                            stall.frames,
                            stall.keys
                        );
                    }
                    stall.retries += 1;
                    stall.asked = Instant::now();
                    ask_key();
                }
                rx.recv_timeout(KEY_RETRY.saturating_sub(stall.asked.elapsed()))
            }
        };
        let first = match received {
            Ok(frame) => frame,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        pending.clear();
        pending.push(first);
        pending.extend(rx.try_iter());
        if let Some(stall) = &mut stall {
            for frame in &pending {
                stall.frames += 1;
                stall.keys += u32::from(e_quadro_chave(&frame.data));
            }
        }
        if pending[0].complete.elapsed() > LATE {
            // Atrasado: mostrar tudo isso deixaria a tela cada vez mais para trás.
            if stall.is_none() {
                log::info!(
                    "tela nova: {} quadros acumulados, pulando para o próximo quadro-chave",
                    pending.len()
                );
            }
            waiting_key = true;
            match pending.iter().rposition(|f| e_quadro_chave(&f.data)) {
                Some(key) => {
                    pending.drain(..key);
                }
                None => {
                    // Já esperando, o pedido de antes vale até o `KEY_RETRY`.
                    if stall.is_none() {
                        stall = Some(Stall::new());
                        ask_key();
                    }
                    continue;
                }
            }
        }
        let newest = pending.len() - 1;
        for (n, frame) in pending.iter().enumerate() {
            if n < newest && e_dispensavel(&frame.data) {
                continue;
            }
            if waiting_key {
                if !e_quadro_chave(&frame.data) {
                    continue;
                }
                waiting_key = false;
            }
            let decoded = decoder.decodificar(&frame.data, &mut spare);
            if let Some(err) = decoder.falha_do_hardware() {
                log::warn!("vídeo novo: a placa de vídeo não decodifica, segue o OpenH264 ({err})");
            }
            match decoded {
                Ok(true) => {
                    if let Some(stall) = stall.take().filter(|s| s.retries > 0) {
                        log::info!(
                            "vídeo novo: voltou depois de {} ms e {} pedidos a mais",
                            stall.since.elapsed().as_millis(),
                            stall.retries
                        );
                    }
                    let trip = latency.and_then(|latency| {
                        Trip::decoded(latency, &frame.data, frame.first, frame.complete)
                    });
                    let image = std::mem::take(&mut spare);
                    if let Some(Frame::Nexus(old, _)) = tap.put(Frame::Nexus(image, trip)) {
                        spare = old;
                    }
                }
                // Sem imagem: se continuar assim, o `KEY_RETRY` pede um quadro-chave.
                Ok(false) => {
                    stall.get_or_insert_with(Stall::new);
                }
                Err(err) => {
                    if !matches!(err, Erro::Corrompido) {
                        log::warn!("vídeo novo: o decodificador recusou um quadro ({err})");
                    }
                    waiting_key = true;
                    stall.get_or_insert_with(Stall::new).asked = Instant::now();
                    ask_key();
                }
            }
        }
    }
}

/// Por onde sai o vídeo codificado: a tela (com a hora de cada captura, para medir o atraso) ou a
/// câmera.
pub enum Out {
    Screen(Projetor, Shots),
    Camera(Filmadora),
}

impl Out {
    fn send(&self, frame: Vec<u8>, tempo: u64) {
        match self {
            Self::Screen(projetor, _) => projetor.mostrar(frame, tempo),
            Self::Camera(filmadora) => filmadora.filmar(frame, tempo),
        }
    }
}

/// O relógio do vídeo (90 kHz) agora. É um só para o app todo: trocar de tela no meio da transmissão
/// não pode voltar no tempo, porque ela segue na mesma faixa.
fn video_clock() -> u64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    u64::try_from(START.elapsed().as_micros() * 9 / 100).unwrap_or(u64::MAX)
}

/// A taxa do codificador: a escolhida, ou a que cabe na rede, se for menor.
struct Rate {
    chosen: u32,
    now: u32,
    /// A última que foi para o log.
    logged: u32,
}

impl Rate {
    fn new(chosen: u32) -> Self {
        Self { chosen, now: chosen, logged: chosen }
    }

    /// A taxa nova, se a rede (`fits`, ou sem limite conhecido) pede uma troca que valha a pena.
    fn follow(&mut self, fits: Option<u32>, why: impl Fn() -> String) -> Option<u32> {
        let target = fits.unwrap_or(self.chosen).min(self.chosen);
        let worth = target.abs_diff(self.now) > self.now / 50;
        if target == self.now || !(worth || target == self.chosen) {
            return None;
        }
        self.now = target;
        if target == self.chosen || target.abs_diff(self.logged) > self.logged / 4 {
            self.logged = target;
            log::info!(
                "vídeo novo: a taxa segue a rede, {:.1} de {:.1} Mbps ({})",
                f64::from(target) / 1e6,
                f64::from(self.chosen) / 1e6,
                why()
            );
        }
        Some(target)
    }
}

/// Quem segura a taxa, para o log.
fn held_by(budget: &Banda) -> String {
    match budget.queda() {
        Some((when, why)) if when.elapsed() < Duration::from_secs(60) => {
            format!("a sua internet, há {} s: {why}", when.elapsed().as_secs())
        }
        _ => "a internet de quem assiste".to_owned(),
    }
}

/// O lado de quem transmite: codifica cada quadro capturado (da tela ou da câmera) e manda.
pub struct Sender {
    out_to: Out,
    /// Quanto vídeo cabe na rede agora, da sua internet à de quem assiste.
    budget: Banda,
    rate: Rate,
    fps: u32,
    encoder: CodificadorAutomatico,
    keyframe: Arc<AtomicBool>,
    out: Vec<u8>,
}

impl Sender {
    pub fn new(
        out_to: Out,
        budget: Banda,
        keyframe: Arc<AtomicBool>,
        bitrate: u64,
        fps: u32,
    ) -> Result<Self, String> {
        let uso = match out_to {
            Out::Screen(..) => Uso::Tela,
            Out::Camera(_) => Uso::Camera,
        };
        let ajustes = Ajustes { taxa: u32::try_from(bitrate).unwrap_or(u32::MAX), fps };
        // `CALL_CODIFICADOR=software` deixa só o OpenH264 (para comparar, ou contornar um driver).
        let hardware = std::env::var("CALL_CODIFICADOR").as_deref() != Ok("software");
        let encoder =
            CodificadorAutomatico::novo(uso, ajustes, hardware).map_err(|e| e.to_string())?;
        log::info!(
            "vídeo novo: codificador {}",
            if encoder.usando_hardware() { "por hardware" } else { "por software (OpenH264)" }
        );
        Ok(Self {
            out_to,
            budget,
            rate: Rate::new(ajustes.taxa),
            fps,
            encoder,
            keyframe,
            out: Vec::new(),
        })
    }

    /// Codifica e manda um quadro I420 (largura e altura pares) capturado em `captured`. `false` se
    /// o quadro não saiu: a rede está cheia, ninguém o vê, ou o codificador o pulou para não passar da taxa ou o
    /// recusou.
    pub fn send(&mut self, frame: &Quadro<'_>, captured: Instant) -> bool {
        self.send_with(captured, |encoder, out| encoder.codificar(frame, out))
    }

    /// O mesmo que o [`Self::send`], com um quadro que está na placa de vídeo (`texture`). `read` o
    /// traz para a memória, e só é chamado se o codificador não lê da placa.
    pub fn send_texture<'a>(
        &mut self,
        texture: Option<&Textura>,
        captured: Instant,
        read: impl FnOnce() -> Option<Quadro<'a>>,
    ) -> bool {
        self.send_with(captured, |encoder, out| {
            let direct = texture.map_or(Err(Erro::SemPlaca), |t| encoder.codificar_textura(t, out));
            if !matches!(direct, Err(Erro::SemPlaca)) {
                return direct;
            }
            let frame = read().ok_or(Erro::QuadroInvalido("sem o quadro na memória"))?;
            encoder.codificar(&frame, out)
        })
    }

    /// Alguém espera um quadro-chave.
    pub fn key_wanted(&self) -> bool {
        self.keyframe.load(Ordering::Relaxed) && !self.unseen()
    }

    /// Ninguém recebe este vídeo agora.
    fn unseen(&self) -> bool {
        match self.out_to {
            Out::Screen(..) => self.budget.tela_sem_publico(),
            Out::Camera(_) => self.budget.camera_sem_publico(),
        }
    }

    fn send_with(
        &mut self,
        captured: Instant,
        encode: impl FnOnce(&mut CodificadorAutomatico, &mut Vec<u8>) -> Result<Codificado, Erro>,
    ) -> bool {
        // Mais um quadro na fila só chegaria atrasado: o próximo sai com a imagem mais nova. Sem
        // ninguém vendo, a placa e a internet ficam livres; quem chega pede um quadro-chave.
        if self.budget.cheia() || self.unseen() {
            return false;
        }
        let fits = match self.out_to {
            Out::Screen(..) => self.budget.tela(),
            Out::Camera(_) => self.budget.camera(),
        };
        if let Some(taxa) = self.rate.follow(fits, || held_by(&self.budget))
            && let Err(err) = self.encoder.ajustar(Ajustes { taxa, fps: self.fps })
        {
            log::warn!("vídeo novo: a taxa não mudou ({err})");
        }
        if self.keyframe.swap(false, Ordering::Relaxed) {
            self.encoder.pedir_quadro_chave();
        }
        let began = Instant::now();
        let result = encode(&mut self.encoder, &mut self.out);
        let mut packet = Vec::with_capacity(self.out.len() + 64);
        if let (Out::Screen(_, shots), Ok(coded)) = (&mut self.out_to, &result) {
            shots.stamp(captured, began, *coded, self.out.is_empty(), &mut packet);
        }
        if let Some(err) = self.encoder.falha_do_hardware() {
            let on = if self.encoder.usando_hardware() {
                "nele mesmo, com o quadro vindo da memória"
            } else {
                "no OpenH264"
            };
            log::warn!("vídeo novo: o codificador por hardware falhou ({err}); seguindo {on}");
        }
        match result {
            // Vazio: o codificador pulou o quadro para não passar da taxa.
            Ok(_) if self.out.is_empty() => false,
            Ok(_) => {
                packet.extend_from_slice(&self.out);
                self.out_to.send(packet, video_clock());
                true
            }
            Err(err) => {
                log::warn!("vídeo novo: o codificador recusou um quadro ({err})");
                false
            }
        }
    }
}

/// O som da tela: Opus estéreo em CELT (o modo de música), 128 kbps, quadros de 20 ms. Não passa
/// por nada da voz (porta, limiar, redução de ruído).
pub struct SoundSender {
    projetor: Projetor,
    opus: ruopus::OpusEncoder,
    pending: Vec<f32>,
}

/// 20 ms de estéreo a 48 kHz.
const SOUND_FRAME: usize = 960 * 2;
/// A taxa do som da tela: o máximo do Opus para música em estéreo de boa qualidade sem pesar.
const SOUND_BITRATE: u32 = 128_000;

impl SoundSender {
    pub fn new(projetor: Projetor) -> Self {
        let mut opus = ruopus::OpusEncoder::new(2);
        opus.set_application(ruopus::Application::Audio);
        opus.set_bitrate(Some(SOUND_BITRATE));
        opus.set_bandwidth(ruopus::Bandwidth::FullBand);
        Self { projetor, opus, pending: Vec::with_capacity(SOUND_FRAME * 2) }
    }

    /// Amostras i16 estéreo intercaladas, a 48 kHz (como o loopback do Windows entrega).
    pub fn push(&mut self, pcm: &[i16]) {
        self.pending.extend(pcm.iter().map(|s| f32::from(*s) / 32_768.0));
        while self.pending.len() >= SOUND_FRAME {
            let (opus, frame) = (&mut self.opus, &self.pending[..SOUND_FRAME]);
            // 128 kbps em 20 ms: 320 bytes.
            let coded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                opus.encode(frame, (SOUND_BITRATE / 400) as usize)
            }));
            match coded {
                Ok(Ok(packet)) => self.projetor.tocar(packet, 960),
                Ok(Err(err)) => log::debug!("tela nova: o Opus recusou o som ({err:?})"),
                Err(_) => {
                    log::warn!("tela nova: o Opus falhou no som; recomeçando o codificador");
                    *self = Self::new(self.projetor.clone());
                    return;
                }
            }
            self.pending.drain(..SOUND_FRAME);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };

    use iced::futures::StreamExt;

    use nexus_video::openh264::CodificadorOpenH264;

    use super::*;
    use crate::video::Slot;

    const W: u32 = 320;
    const H: u32 = 180;

    /// Quadros H.264 de uma "tela" que muda a cada quadro, com chave nos `keys`.
    fn encoded(count: usize, keys: &[usize]) -> Vec<Arc<[u8]>> {
        let mut encoder =
            CodificadorOpenH264::novo(Uso::Tela, Ajustes { taxa: 2_000_000, fps: 30 }).unwrap();
        let (w, h) = (W as usize, H as usize);
        let (mut y, u, v) = (vec![0u8; w * h], vec![128u8; w * h / 4], vec![128u8; w * h / 4]);
        let mut out = Vec::new();
        let mut frames = Vec::new();
        for n in 0..count {
            #[allow(clippy::cast_possible_truncation)]
            y.iter_mut().enumerate().for_each(|(i, p)| *p = ((i + n * 7) % 251) as u8);
            if keys.contains(&n) {
                encoder.pedir_quadro_chave();
            }
            let quadro = Quadro::i420(W, H, (&y, &u, &v), (w, w / 2)).unwrap();
            encoder.codificar(&quadro, &mut out).unwrap();
            if !out.is_empty() {
                frames.push(Arc::from(out.as_slice()));
            }
        }
        frames
    }

    fn watcher() -> (Watcher, Arc<AtomicUsize>) {
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let watcher = Watcher::with(ParticipanteId(7), None, move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        (watcher, asked)
    }

    #[tokio::test]
    async fn frames_arrive_in_the_slot_one_by_one() {
        let frames = encoded(20, &[]);
        let (watcher, asked) = watcher();
        let mut sizes = Box::pin(watcher.tap().attach(Slot::new()));
        assert_eq!(asked.load(Ordering::Relaxed), 1, "quem começa a assistir pede um quadro-chave");
        for frame in frames {
            watcher.push(frame, Instant::now());
            let size = tokio::time::timeout(Duration::from_secs(2), sizes.next()).await;
            assert_eq!(size.unwrap(), Some((W, H)));
        }
        assert_eq!(asked.load(Ordering::Relaxed), 1, "sem perda, nada mais a pedir");
    }

    /// A rede segurou e soltou vários de uma vez: a imagem alcança o último, sem recomeçar.
    #[tokio::test]
    async fn a_burst_catches_up_without_a_key() {
        // Antes de assistir: codificar demora numa máquina ocupada, e a espera pediria a chave de novo.
        let frames = encoded(48, &[]);
        let (watcher, asked) = watcher();
        let mut sizes = Box::pin(watcher.tap().attach(Slot::new()));
        for burst in frames.chunks(12) {
            for frame in burst {
                watcher.push(frame.clone(), Instant::now());
            }
            let size = tokio::time::timeout(Duration::from_secs(2), sizes.next()).await;
            assert_eq!(size.unwrap(), Some((W, H)));
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(asked.load(Ordering::Relaxed), 1, "nada se perdeu, nada a pedir");
    }

    #[tokio::test]
    async fn a_lost_frame_asks_for_a_key_and_the_key_recovers() {
        let (watcher, asked) = watcher();
        let mut sizes = Box::pin(watcher.tap().attach(Slot::new()));
        let frames = encoded(30, &[20]);
        // Um quadro de que os outros dependem (metade deles pode sumir sem falta) se perdeu: até o
        // 19, não há referência.
        let lost = (5..).find(|n| !e_dispensavel(&frames[*n])).unwrap();
        for (n, frame) in frames.into_iter().enumerate() {
            if n == lost {
                continue;
            }
            watcher.push(frame, Instant::now());
            if n >= 20 {
                let size = tokio::time::timeout(Duration::from_secs(2), sizes.next()).await;
                assert_eq!(size.unwrap(), Some((W, H)), "quadro {n}");
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(asked.load(Ordering::Relaxed) >= 2, "a perda devia pedir um quadro-chave");
    }

    #[tokio::test]
    async fn a_lost_key_is_asked_again_until_the_picture_returns() {
        let (watcher, asked) = watcher();
        let mut sizes = Box::pin(watcher.tap().attach(Slot::new()));
        let frames = encoded(40, &[20, 39]);
        let picture = Duration::from_secs(2);
        watcher.push(frames[0].clone(), Instant::now());
        assert!(tokio::time::timeout(picture, sizes.next()).await.is_ok());
        // O quadro 1 se perdeu, e o quadro-chave pedido (o 20) também: o vídeo segue chegando,
        // mas nada dele serve.
        for frame in frames[2..20].iter().chain(&frames[21..39]) {
            watcher.push(frame.clone(), Instant::now());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let before = asked.load(Ordering::Relaxed);
        assert!(before >= 2, "a perda devia pedir um quadro-chave");
        tokio::time::sleep(KEY_RETRY * 3).await;
        let after = asked.load(Ordering::Relaxed);
        assert!((before + 2..=before + 4).contains(&after), "de {before} para {after} pedidos");

        // O quadro-chave chega: a imagem volta e os pedidos param.
        watcher.push(frames.last().unwrap().clone(), Instant::now());
        assert!(tokio::time::timeout(picture, sizes.next()).await.is_ok());
        let after = asked.load(Ordering::Relaxed);
        tokio::time::sleep(KEY_RETRY * 2).await;
        assert_eq!(asked.load(Ordering::Relaxed), after, "com imagem, nada mais a pedir");
    }

    #[test]
    fn the_rate_follows_the_network_up_to_the_chosen_one() {
        let mut rate = Rate::new(20_000_000);
        let why = String::new;
        assert_eq!(rate.follow(None, why), None);
        assert_eq!(rate.follow(Some(30_000_000), why), None, "sobra rede: fica a escolhida");
        assert_eq!(rate.follow(Some(8_000_000), why), Some(8_000_000));
        assert_eq!(rate.follow(Some(8_050_000), why), None, "mudança pequena demais");
        assert_eq!(rate.follow(Some(9_000_000), why), Some(9_000_000));
        assert_eq!(rate.follow(Some(19_900_000), why), Some(19_900_000));
        assert_eq!(rate.follow(None, why), Some(20_000_000), "volta inteira, mesmo por pouco");
        assert_eq!(rate.follow(None, why), None);
    }

    #[test]
    fn nobody_watching_keeps_the_frame() {
        let tap = Tap::default();
        assert!(!tap.wanted());
        let back = tap.put(Frame::Nexus(Imagem::nova(), None));
        assert!(
            matches!(back, Some(Frame::Nexus(..))),
            "sem ninguém, o quadro volta para quem pôs"
        );
    }
}
