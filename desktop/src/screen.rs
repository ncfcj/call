//! Compartilhamento de tela (`.scratch/compartilhamento-de-tela`). A captura é a do Windows
//! Graphics Capture ([`crate::capture`]), numa thread que acorda quando a tela muda, com o quadro já
//! reduzido na GPU para o tamanho de envio, e o entrega ao [`crate::nexus_screen`], que o
//! codifica em H.264 na mesma thread (sem fila no meio) e manda pelo Nexus. O som, da janela ou do
//! computador, vem do `loopback`. Quem assiste recebe sempre o que o host envia e desenha os quadros com o
//! `video`.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use iced::{futures::Stream, widget::image};
use nexus_cliente::Projetor;

use crate::{
    capture::{Capturer, Grab},
    i420::I420,
    latency::Shots,
    loopback::{self, Sound},
    nexus_screen,
    pace::Pace,
    turn::Turn,
    video::{Frame, Tap},
};

/// A prévia da sua própria tela, num bloco da chamada.
pub const PREVIEW: (u32, u32) = (640, 360);
/// A prévia não precisa do fps da transmissão: uns 15 quadros por segundo bastam.
pub const PREVIEW_GAP: Duration = Duration::from_millis(66);
/// As miniaturas do diálogo de compartilhar.
const THUMB: (u32, u32) = (320, 180);

/// Uma tela ou uma janela que dá para compartilhar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: u64,
    pub title: String,
    pub window: bool,
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.title)
    }
}

/// A qualidade da transmissão: a altura (a largura segue o 16:9) e os quadros por segundo.
/// Nunca aumenta a fonte: uma tela 1080p em "2160p" sai em 1080p.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quality {
    pub height: u32,
    pub fps: u32,
}

/// As qualidades do diálogo, da melhor (a padrão) para a mais leve.
pub const QUALITIES: [Quality; 9] = [
    Quality { height: 2160, fps: 60 },
    Quality { height: 2160, fps: 30 },
    Quality { height: 1440, fps: 60 },
    Quality { height: 1440, fps: 30 },
    Quality { height: 1080, fps: 60 },
    Quality { height: 1080, fps: 30 },
    Quality { height: 720, fps: 60 },
    Quality { height: 720, fps: 30 },
    Quality { height: 480, fps: 30 },
];

impl Default for Quality {
    fn default() -> Self {
        QUALITIES[0]
    }
}

impl fmt::Display for Quality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.height {
            2160 => write!(f, "4K {}fps", self.fps),
            1440 => write!(f, "2K {}fps", self.fps),
            h => write!(f, "{h}p {}fps", self.fps),
        }
    }
}

impl Quality {
    fn max(self) -> (u32, u32) {
        (self.height * 16 / 9, self.height)
    }

    /// O tamanho publicado de uma fonte `source` nesta qualidade: nunca maior que a fonte.
    fn size(self, source: (u32, u32)) -> (u32, u32) {
        fit(source.0, source.1, self.max())
    }

    /// A qualidade mais baixa, no mesmo fps, que publica `source` do mesmo tamanho que esta:
    /// "4K 60fps" numa tela 2560x1440 é "2K 60fps".
    pub fn capped(self, source: (u32, u32)) -> Self {
        let size = self.size(source);
        QUALITIES
            .into_iter()
            .filter(|q| q.fps == self.fps && q.height <= self.height && q.size(source) == size)
            .min_by_key(|q| q.height)
            .unwrap_or(self)
    }
}

/// O teto da taxa da tela: 25 Mbps em 4K 60 fps, 15 em 1440p, 10 em 1080p e 6 em 720p. Um quadro
/// menor precisa de mais bits por pixel, porque os vizinhos se parecem menos: por isso a taxa cresce
/// com os pixels elevados a 2/3, e não com eles.
///
/// Medido em 24/12 com o VMAF (de 0 a 100; 6 pontos já se notam), três filmagens de muito movimento e
/// o x264 no modo de baixa latência, 60 fps. Antes eram 0,05 bit por pixel em qualquer tamanho:
///
/// | tamanho | antes                 | agora                |
/// |---------|-----------------------|----------------------|
/// | 720p    | 2,8 Mbps: 80 e 90     | 6 Mbps: 91 e 95      |
/// | 1080p   | 6,2 Mbps: 68, 81 e 89 | 10 Mbps: 82, 88 e 92 |
/// | 1440p   | 11 Mbps: 82 e 89      | 15 Mbps: 87 e 90     |
pub(crate) fn bitrate((w, h): (u32, u32), fps: u32) -> u64 {
    const FULL: f64 = 3840.0 * 2160.0;
    let pixels = f64::from(w) * f64::from(h);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // positiva, até 25 Mbps
    let rate = (0.05 * f64::from(fps) * FULL.cbrt() * pixels.cbrt().powi(2)) as u64;
    rate
}

/// As telas (numeradas) e as janelas abertas com título.
pub fn sources() -> Vec<Source> {
    // Antes da primeira captura: sem ela, o Windows desenha a borda amarela.
    static ASKED: std::sync::Once = std::sync::Once::new();
    ASKED.call_once(loopback::borderless);
    let screens = crate::capture::list(false).into_iter().enumerate().map(|(i, (id, _))| Source {
        id,
        title: format!("Tela {}", i + 1),
        window: false,
    });
    let windows = crate::capture::list(true).into_iter().map(|(id, title)| Source {
        id,
        title,
        window: true,
    });
    screens.chain(windows).collect()
}

/// As miniaturas de `list`, uma a uma, conforme ficam prontas. A que não captura (janela
/// minimizada) fica sem.
pub fn thumbnails(list: Vec<Source>) -> impl Stream<Item = (u64, image::Handle)> {
    let (tx, rx) = iced::futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        for source in list {
            if let Some(thumb) = snapshot(&source)
                && tx.unbounded_send((source.id, thumb)).is_err()
            {
                return;
            }
        }
    });
    rx
}

/// Um quadro só de `source`, já reduzido para miniatura.
fn snapshot(source: &Source) -> Option<image::Handle> {
    let mut capturer = Capturer::open(source.id, source.window, false).ok()?;
    let size = fit_source(capturer.source_size()?, THUMB);
    let mut i420 = I420::default();
    // O primeiro quadro demora um pouco; uma janela minimizada não manda nenhum.
    for _ in 0..20 {
        if matches!(capturer.grab(size).ok()?, Grab::New(_)) {
            capturer.read(&mut i420).ok()?;
            let rgba = i420.to_rgba();
            return Some(image::Handle::from_rgba(i420.width(), i420.height(), rgba));
        }
        capturer.wait(Duration::from_millis(25));
    }
    None
}

/// O [`fit`] de um tamanho de fonte que pode vir ímpar ou zerado.
fn fit_source((w, h): (u32, u32), max: (u32, u32)) -> (u32, u32) {
    fit(w.max(2), h.max(2), max)
}

/// O compartilhamento no ar. `stop` avisa as threads, que tiram a tela da sala (a não ser que
/// outro compartilhamento já a tenha substituído).
#[derive(Clone)]
pub struct Share {
    stop: Arc<AtomicBool>,
    /// De onde vem a prévia da sua tela.
    pub preview: Preview,
    /// Muda a cada compartilhamento: a prévia troca junto.
    pub sid: String,
    /// Com o som: o da janela ou, na tela inteira, o do computador.
    pub audio: bool,
    /// O que está no ar e como: trocar a qualidade recomeça com a mesma fonte.
    pub source: Source,
    pub quality: Quality,
    /// O tamanho da fonte, medido no primeiro quadro (`None`: não veio a tempo).
    pub source_size: Option<(u32, u32)>,
}

/// A prévia da sua tela (ou da sua câmera): a captura entregando direto.
#[derive(Clone)]
pub struct Preview(pub Tap);

impl Preview {
    /// De onde descem os quadros da prévia.
    pub fn feed(&self) -> Feed {
        Feed::Tap(self.0.clone())
    }
}

/// De onde descem os quadros de uma tela ou câmera para a `Slot` do desenho.
pub enum Feed {
    /// Um produtor que entrega sozinho (o decodificador do Nexus, a prévia da captura).
    Tap(Tap),
}

impl fmt::Debug for Share {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Share").field("sid", &self.sid).finish_non_exhaustive()
    }
}

impl Share {
    /// Ainda no ar: a janela compartilhada fechar também para.
    pub fn live(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// O que a thread da captura entrega ao começar: o tamanho medido da tela ou janela e por onde mandar
/// o som.
type Ready = Result<(Option<(u32, u32)>, Projetor), String>;

/// Por quanto tempo, no máximo, tentar de novo uma captura que quebrou (o driver de vídeo reiniciou, a
/// tela mudou de modo), e de quanto em quanto.
const REOPEN_FOR: Duration = Duration::from_secs(5);
const REOPEN_EVERY: Duration = Duration::from_millis(250);

/// Abre de novo a captura de `source`, que quebrou, até `until`.
fn reopen(source: &Source, stop: &AtomicBool, until: Instant) -> Option<Capturer> {
    while !stop.load(Ordering::Relaxed) && Instant::now() < until {
        std::thread::sleep(REOPEN_EVERY);
        if let Ok(capturer) = Capturer::open(source.id, source.window, true) {
            return Some(capturer);
        }
    }
    None
}

/// Para onde vão os quadros capturados: o codificador, na própria thread da captura, e a prévia,
/// direto à `Slot`.
struct Sink {
    sender: Box<nexus_screen::Sender>,
    preview: Tap,
    last_preview: Option<Instant>,
    /// O quadro da prévia: os buffers do que já foi mostrado voltam para cá.
    small: I420,
    /// A vez desta tela na sala. Largar o `Sink` a tira do ar.
    turn: Turn,
    /// Lê o quadro direto da placa (`CALL_CODIFICADOR=memoria` desliga, para comparar).
    direct: bool,
    /// O quadro na memória, quando o codificador não o lê da placa.
    frame: I420,
}

impl Sink {
    /// Codifica e manda o último quadro do `capturer`, que estava na tela em `captured`.
    fn push(&mut self, capturer: &mut Capturer, size: (u32, u32), captured: Instant) {
        let texture = capturer.texture().filter(|_| self.direct).cloned();
        let frame = &mut self.frame;
        self.sender.send_texture(texture.as_ref(), captured, || match capturer.read(frame) {
            Ok(()) => frame.quadro(),
            Err(err) => {
                log::debug!("tela: quadro recusado ({err})");
                None
            }
        });
        if !self.preview.wanted() {
            self.last_preview = None;
        } else if let Err(err) = self.preview(capturer, size) {
            log::debug!("tela: sem a prévia ({err})");
        }
    }

    /// Mostra o quadro da prévia que já desceu da placa e, no ritmo dela, pede o próximo. Nunca
    /// espera a placa: com um jogo a ocupando, a espera atrasaria o próximo quadro de quem assiste.
    fn preview(&mut self, capturer: &mut Capturer, size: (u32, u32)) -> Result<(), String> {
        // Sem uma prévia recente, o que desceu é de quando ela foi fechada: uma imagem velha.
        if self.last_preview.is_some() && capturer.take_small(&mut self.small)? {
            let shown = Frame::Own(std::mem::take(&mut self.small));
            if let Some(Frame::Own(old)) = self.preview.put(shown) {
                self.small = old;
            }
        }
        let now = Instant::now();
        if self.last_preview.is_none_or(|t| now.duration_since(t) >= PREVIEW_GAP) {
            self.last_preview = Some(now);
            capturer.start_small(fit(size.0, size.1, PREVIEW))?;
        }
        Ok(())
    }
}

/// A thread da captura: mede a fonte, cria o destino (`sink`) do tamanho que cabe nela e manda cada
/// quadro assim que a tela muda, no máximo 1 a cada 1/fps s ([`Pace`]), até mandarem parar, outra tela
/// tomar a vez ou a fonte sumir (janela fechada). Uma janela que muda de tamanho continua cabendo no
/// mesmo envio.
fn capture(
    source: &Source,
    quality: Quality,
    stop: &Arc<AtomicBool>,
    ready: &mpsc::Sender<Ready>,
    sink: impl FnOnce((u32, u32)) -> Result<(Sink, Projetor), String>,
) {
    crate::capture::hurry();
    let mut capturer = match Capturer::open(source.id, source.window, true) {
        Ok(capturer) => capturer,
        Err(err) => {
            let _ = ready.send(Err(err));
            return;
        }
    };
    let source_size = capturer.source_size();
    let max = source_size.map_or(quality.max(), |s| quality.size(s));
    let (mut sink, projetor) = match sink(max) {
        Ok(sink) => sink,
        Err(err) => {
            let _ = ready.send(Err(err));
            return;
        }
    };
    let _ = ready.send(Ok((source_size, projetor)));
    let mut pace = Pace::new(quality.fps, Instant::now());
    let mut checked = Instant::now();
    // Desde quando a captura está quebrada.
    let mut broken: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) && sink.turn.mine() {
        // Confere uma vez por segundo se a janela ainda existe.
        if source.window && checked.elapsed() >= Duration::from_secs(1) {
            checked = Instant::now();
            if !loopback::window_alive(source.id) {
                log::info!("tela: a janela fechou");
                stop.store(true, Ordering::Relaxed);
                break;
            }
        }
        // Acorda quando a tela muda ou na hora de repetir a imagem, e a cada passo para ver se
        // alguém pediu um quadro-chave ou mandou parar.
        let changed = capturer.wait(pace.wait(Instant::now()));
        if changed {
            // Mudou antes da vez (um monitor mais rápido que o fps): sai na hora dela, com o mais
            // novo que houver até lá.
            std::thread::sleep(pace.open_at().saturating_duration_since(Instant::now()));
        } else if pace.repeat_at().is_none_or(|at| Instant::now() < at) && !sink.sender.key_wanted()
        {
            continue;
        }
        // A fonte muda de tamanho (janela redimensionada): o envio acompanha, sem passar do
        // máximo da qualidade.
        let out = capturer.source_size().map_or(max, |s| fit_source(s, max));
        let now = Instant::now();
        match capturer.grab(out) {
            Ok(Grab::New(captured)) => {
                broken = None;
                pace.sent(now, true);
                sink.push(&mut capturer, out, captured);
            }
            // O aviso era de um quadro que já foi junto com o de antes.
            Ok(Grab::Same) if changed => {}
            // Tela parada: o quadro de antes vai de novo (quem entra no meio e o pedido de
            // quadro-chave precisam de quadro chegando). Ele ainda é o que está na tela: a hora é a
            // de agora.
            Ok(Grab::Same) => {
                pace.sent(now, false);
                sink.push(&mut capturer, out, now);
            }
            Ok(Grab::Nothing) => {}
            Err(err) => {
                let until = *broken.get_or_insert(now) + REOPEN_FOR;
                let reopened = if capturer.closed() { None } else { reopen(source, stop, until) };
                if let Some(again) = reopened {
                    log::warn!("tela: a captura quebrou ({err}) e abriu de novo");
                    capturer = again;
                    // Nada saiu desta ainda: não há o que repetir.
                    pace = Pace::new(quality.fps, Instant::now());
                } else {
                    log::info!("tela: a captura acabou ({err})");
                    stop.store(true, Ordering::Relaxed);
                }
            }
        }
    }
}

/// O que a captura precisa do Nexus: como pôr a tela no ar e quando o próximo quadro deve ser chave.
/// A sala é do `nexus_voice`.
pub struct NexusLink {
    /// Põe a tela na sala. Só depois de a captura abrir: a janela escolhida pode ter fechado, e a
    /// tela que já está no ar não pode cair por isso. `None`: a sala fechou.
    pub publish: Box<dyn FnOnce() -> Option<(Projetor, Turn)> + Send>,
    /// A hora comum da sala, para marcar a captura de cada quadro.
    pub clock: nexus_cliente::Relogio,
    /// Quanto vídeo cabe na rede: a taxa segue ela.
    pub budget: nexus_cliente::Banda,
    pub keyframe: Arc<AtomicBool>,
}

/// Começa a capturar `source` em `quality` e a mandar pelo Nexus (`link`, que publica o som também se
/// `audio`). O som da janela, ou o do computador numa tela inteira, vai numa faixa à parte (o volume
/// de quem assiste é separado do da voz).
pub async fn start_nexus(
    link: NexusLink,
    source: Source,
    audio: bool,
    quality: Quality,
) -> Result<Share, String> {
    let NexusLink { publish, clock, budget, keyframe } = link;
    let stop = Arc::new(AtomicBool::new(false));
    let preview = Tap::default();
    let (ready_tx, ready_rx) = mpsc::channel();
    {
        let (stop, source, preview) = (stop.clone(), source.clone(), preview.clone());
        std::thread::spawn(move || {
            let sink = |max: (u32, u32)| {
                let (projetor, turn) = publish().ok_or("a chamada caiu")?;
                let sender = nexus_screen::Sender::new(
                    nexus_screen::Out::Screen(projetor.clone(), Shots::new(clock)),
                    budget,
                    keyframe,
                    bitrate(max, quality.fps),
                    quality.fps,
                )?;
                let sink = Sink {
                    sender: Box::new(sender),
                    preview,
                    last_preview: None,
                    small: I420::default(),
                    turn,
                    direct: std::env::var("CALL_CODIFICADOR").as_deref() != Ok("memoria"),
                    frame: I420::default(),
                };
                Ok((sink, projetor))
            };
            capture(&source, quality, &stop, &ready_tx, sink);
            log::info!("tela: parou");
        });
    }
    let (source_size, projetor) = tokio::task::spawn_blocking(move || ready_rx.recv())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|_| "a captura não começou".to_owned())??;
    let size = source_size.map_or(quality.max(), |s| quality.size(s));
    let quality = source_size.map_or(quality, |s| quality.capped(s));
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut share = Share {
        stop: stop.clone(),
        preview: Preview(preview),
        sid: format!("nexus-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
        audio: false,
        source,
        quality,
        source_size,
    };
    if audio {
        let sound = if share.source.window {
            Sound::of_window(share.source.id)
        } else {
            Some(Sound::of_computer())
        };
        match sound {
            Some(sound) => {
                let mut sender = nexus_screen::SoundSender::new(projetor);
                std::thread::spawn(move || {
                    if let Err(err) = loopback::capture(sound, &stop, |pcm| sender.push(pcm)) {
                        log::warn!("tela: o som parou ({err})");
                    }
                });
                share.audio = true;
            }
            None => log::warn!("tela: sem o som da janela (a janela não tem processo)"),
        }
    }
    let from = source_size.map_or("desconhecida".to_owned(), |(w, h)| format!("{w}x{h}"));
    log::info!("tela: fonte {from}, compartilhando em {}x{} ({quality})", size.0, size.1);
    Ok(share)
}

/// O tamanho de envio: o original, ou reduzido sem distorcer até caber em `max`, sempre par (o
/// I420 divide a cor em blocos de 2x2).
// Os valores ficam entre 2 e o máximo: não há o que truncar nem sinal a perder.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn fit(w: u32, h: u32, max: (u32, u32)) -> (u32, u32) {
    let scale =
        f64::min(1.0, f64::min(f64::from(max.0) / f64::from(w), f64::from(max.1) / f64::from(h)));
    let even = |v: f64| ((v as u32) & !1).max(2);
    (even(f64::from(w) * scale), even(f64::from(h) * scale))
}

#[cfg(test)]
mod tests {
    use super::{PREVIEW, QUALITIES, Quality, bitrate, fit, fit_source};

    #[test]
    fn fit_keeps_small_sizes_and_shrinks_big_ones_without_distortion() {
        let full_hd = Quality { height: 1080, fps: 60 }.max();
        assert_eq!(full_hd, (1920, 1080));
        assert_eq!(fit(1280, 720, full_hd), (1280, 720));
        assert_eq!(fit(1920, 1080, full_hd), (1920, 1080));
        assert_eq!(fit(3840, 2160, full_hd), (1920, 1080));
        // Ultrawide: a largura manda.
        assert_eq!(fit(3440, 1440, full_hd), (1920, 802));
        // Janela ímpar fica par.
        assert_eq!(fit(801, 601, full_hd), (800, 600));
        // Janela alta e fina: a altura manda.
        assert_eq!(fit(500, 2000, full_hd), (270, 1080));
        // A prévia de uma tela 1080p.
        assert_eq!(fit(1920, 1080, PREVIEW), (640, 360));
        // Uma janela que o Windows mede com zero ou ímpar.
        assert_eq!(fit_source((0, 0), PREVIEW), (2, 2));
        assert_eq!(fit_source((1001, 701), (4000, 4000)), (1000, 700));
    }

    #[test]
    fn qualities_go_from_the_best_down_and_the_best_is_the_default() {
        assert_eq!(Quality::default(), QUALITIES[0]);
        assert_eq!(QUALITIES[0].max(), (3840, 2160));
        assert_eq!(QUALITIES[0].to_string(), "4K 60fps");
        assert_eq!(QUALITIES[3].to_string(), "2K 30fps");
        assert_eq!(QUALITIES[4].to_string(), "1080p 60fps");
        assert!(QUALITIES.windows(2).all(|w| w[0].height >= w[1].height));
        let mbps = |q: Quality| bitrate(q.max(), q.fps) / 1_000_000;
        assert_eq!([0, 2, 4, 6].map(|n| mbps(QUALITIES[n])), [24, 14, 9, 5]);
    }

    #[test]
    fn the_source_caps_the_published_size_and_the_quality() {
        let q = |height, fps| Quality { height, fps };
        // (fonte, qualidade pedida, tamanho publicado, qualidade guardada)
        let cases = [
            ((3840, 2160), q(2160, 60), (3840, 2160), q(2160, 60)),
            ((3840, 2160), q(1080, 30), (1920, 1080), q(1080, 30)),
            ((2560, 1440), q(2160, 60), (2560, 1440), q(1440, 60)),
            ((2560, 1440), q(1080, 60), (1920, 1080), q(1080, 60)),
            ((1920, 1080), q(2160, 30), (1920, 1080), q(1080, 30)),
            // Ultrawide: o 4K publica a largura toda; o 2K já reduz.
            ((3440, 1440), q(2160, 60), (3440, 1440), q(2160, 60)),
            ((3440, 1440), q(1440, 60), (2560, 1070), q(1440, 60)),
            ((800, 600), q(2160, 60), (800, 600), q(720, 60)),
            ((800, 600), q(480, 30), (640, 480), q(480, 30)),
        ];
        for (source, asked, size, kept) in cases {
            assert_eq!(asked.size(source), size, "{source:?} em {asked}");
            assert_eq!(asked.capped(source), kept, "{source:?} em {asked}");
            assert_eq!(kept.size(source), size);
        }
        // O bitrate segue o publicado: 4K numa tela 1440p gasta o de 1440p.
        let asked = q(2160, 60);
        assert_eq!(bitrate(asked.size((2560, 1440)), 60), bitrate(q(1440, 60).max(), 60));
    }
}
