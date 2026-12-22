//! O controle remoto da tela compartilhada (spec `acesso-a-tela-compartilhada`): as regras, sem
//! Windows nem iced. Quem compartilha é o host; quem controla é o convidado.
//!
//! - [`Control`]: em que pé está o controle na chamada, para a tela do app.
//! - [`Guest`]: o mouse do convidado virando ações, no ritmo certo.
//! - [`Host`]: as ações virando mouse no host, numa thread própria, e a faixa com o corte
//!   ([`strip`]), noutra. Nenhuma das duas depende da janela do app, que pode estar travada ou
//!   minimizada.
//!
//! Não existe controle sem o corte: sem a faixa e o atalho, o [`Host::start`] falha.

use std::{
    collections::HashSet,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use nexus_cliente::{Acao, Botao, FimDoControle, ParticipanteId, Posicao};

#[cfg(windows)]
#[path = "remote/windows.rs"]
mod platform;
#[cfg(not(windows))]
#[path = "remote/other.rs"]
mod platform;

/// O atalho que corta o controle, como aparece para a pessoa. O F12 não serve: o Windows o
/// reserva para depuradores (documentação do `RegisterHotKey`).
pub const CUT_KEYS: &str = "Ctrl+Alt+Shift+F11";

/// Sem resposta do host neste tempo, o pedido é recusado.
const ANSWER_IN: Duration = Duration::from_secs(30);
/// O host mexeu no mouse dele: as ações do convidado param por este tempo.
const HOST_FIRST: Duration = Duration::from_secs(1);
/// Com algo apertado e sem sinal do convidado por este tempo, o host solta tudo.
const SILENCE: Duration = Duration::from_secs(1);
/// De quanto em quanto tempo o convidado diz que segue aí, com algo apertado.
const STILL_HERE: Duration = Duration::from_millis(300);
/// O intervalo mínimo entre dois movimentos.
pub const MOVE_EVERY: Duration = Duration::from_millis(8);

// --- O estado, para a tela do app ----------------------------------------------------------------

/// O que mudou no controle, visto do seu lado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    /// A sua tela entrou na sala: agora dá para dizer se ela pode ser controlada.
    ScreenUp,
    /// A tela de alguém pode (ou deixou de poder) ser controlada.
    Available(ParticipanteId, bool),
    /// Alguém quer controlar o seu computador.
    Request(ParticipanteId),
    /// O dono da tela ofereceu o controle.
    Offer(ParticipanteId),
    /// Você controla o computador desta pessoa.
    Controlling(ParticipanteId),
    /// Esta pessoa controla o seu.
    Controlled(ParticipanteId),
    /// Acabou o seu controle, ou pedido, sobre o computador desta pessoa.
    GuestEnded(ParticipanteId, FimDoControle),
    /// Acabou o controle, ou o pedido, desta pessoa sobre o seu computador.
    HostEnded(ParticipanteId, FimDoControle),
}

/// Alguém e o nome dela na hora: ela pode sair da sala antes de o aviso aparecer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: ParticipanteId,
    pub name: String,
}

/// Em que pé está o controle na chamada.
#[derive(Debug, Default)]
pub struct Control {
    available: HashSet<ParticipanteId>,
    /// O seu pedido, esperando a resposta.
    asked: Option<Person>,
    /// O computador que você controla.
    controlling: Option<Person>,
    /// Quem espera a sua resposta, e desde quando.
    requests: Vec<(Person, Instant)>,
    /// Quem você permitiu, até a faixa abrir e o servidor confirmar.
    allowed: Option<Person>,
    /// Quem controla o seu computador, e desde quando.
    controller: Option<(Person, Instant)>,
}

/// O que o botão da tela assistida faz agora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// A tela não pode ser controlada.
    Unavailable,
    Request,
    Cancel,
    Release,
}

impl Control {
    pub fn ask(&self, host: ParticipanteId) -> Ask {
        let is = |p: &Option<Person>| p.as_ref().is_some_and(|p| p.id == host);
        if is(&self.controlling) {
            Ask::Release
        } else if is(&self.asked) {
            Ask::Cancel
        } else if self.available.contains(&host) {
            Ask::Request
        } else {
            Ask::Unavailable
        }
    }

    pub fn asked(&mut self, host: Person) {
        self.asked = Some(host);
    }

    pub fn controls(&self, host: ParticipanteId) -> bool {
        self.ask(host) == Ask::Release
    }

    /// O pedido para mostrar agora: um por vez, e nenhum enquanto alguém controla.
    pub fn request(&self) -> Option<&Person> {
        if self.hosting() {
            return None;
        }
        self.requests.first().map(|(p, _)| p)
    }

    /// Respondeu ao pedido de `guest`. Devolve quem é, se ele ainda esperava.
    pub fn answered(&mut self, guest: ParticipanteId, allow: bool) -> Option<Person> {
        let at = self.requests.iter().position(|(p, _)| p.id == guest)?;
        let (person, _) = self.requests.remove(at);
        if allow {
            self.allowed = Some(person.clone());
        }
        Some(person)
    }

    /// O controle de `guest` ainda vale: ninguém desistiu enquanto a faixa abria.
    pub fn expects(&self, guest: ParticipanteId) -> bool {
        self.allowed.as_ref().is_some_and(|p| p.id == guest)
            || self.controller.as_ref().is_some_and(|(p, _)| p.id == guest)
    }

    /// Alguém controla o seu computador, ou está para controlar.
    pub fn hosting(&self) -> bool {
        self.allowed.is_some() || self.controller.is_some()
    }

    /// A faixa não abriu: a permissão não vale.
    pub fn failed(&mut self) {
        self.allowed = None;
    }

    /// Os pedidos sem resposta há [`ANSWER_IN`], que saem da lista: recuse cada um.
    pub fn expired(&mut self, now: Instant) -> Vec<Person> {
        let old = |at: &Instant| now.duration_since(*at) >= ANSWER_IN;
        let gone = self.requests.iter().filter(|(_, at)| old(at)).map(|(p, _)| p.clone()).collect();
        self.requests.retain(|(_, at)| !old(at));
        gone
    }

    /// Aplica a novidade e devolve o aviso para a pessoa, se houver.
    pub fn apply(
        &mut self,
        news: News,
        now: Instant,
        name: impl Fn(ParticipanteId) -> String,
    ) -> Option<String> {
        let person = |id| Person { id, name: name(id) };
        match news {
            News::ScreenUp => None,
            News::Available(id, true) => {
                self.available.insert(id);
                None
            }
            News::Available(id, false) => {
                self.available.remove(&id);
                None
            }
            News::Request(id) => {
                if !self.requests.iter().any(|(p, _)| p.id == id) {
                    self.requests.push((person(id), now));
                }
                None
            }
            News::Offer(id) => Some(format!(
                "{} ofereceu o controle do computador. Para aceitar, clique em \"Pedir controle\".",
                name(id)
            )),
            News::Controlling(id) => {
                self.asked = None;
                self.controlling = Some(person(id));
                Some(format!("Você está controlando o computador de {}.", name(id)))
            }
            News::Controlled(id) => {
                let guest = self.allowed.take().unwrap_or_else(|| person(id));
                log::info!("controle remoto: {} ({}) começou a controlar", guest.name, id.0);
                self.controller = Some((guest, now));
                None
            }
            News::GuestEnded(id, why) => {
                let was = self.controlling.take_if(|p| p.id == id);
                let host = was.or_else(|| self.asked.take_if(|p| p.id == id))?;
                guest_notice(&host.name, why)
            }
            News::HostEnded(id, why) => {
                self.requests.retain(|(p, _)| p.id != id);
                self.allowed.take_if(|p| p.id == id);
                let (guest, since) = self.controller.take_if(|(p, _)| p.id == id)?;
                log::info!(
                    "controle remoto: {} ({}) parou depois de {} s ({why:?})",
                    guest.name,
                    id.0,
                    now.duration_since(since).as_secs()
                );
                Some(format!("{} não controla mais o seu computador.", guest.name))
            }
        }
    }
}

/// Por que o seu controle, ou pedido, sobre o computador de `host` acabou. `None` quando foi você.
fn guest_notice(host: &str, why: FimDoControle) -> Option<String> {
    Some(match why {
        FimDoControle::PeloConvidado | FimDoControle::DeixouDeAssistir => return None,
        FimDoControle::Recusado => format!("{host} não permitiu o controle."),
        FimDoControle::Ocupado => format!("Outra pessoa já controla o computador de {host}."),
        FimDoControle::Indisponivel => format!("A tela de {host} não pode ser controlada agora."),
        FimDoControle::PeloHost => format!("{host} encerrou o controle."),
        FimDoControle::TelaParou => {
            format!("O controle acabou: {host} parou ou trocou a transmissão.")
        }
        FimDoControle::Saiu => format!("O controle acabou: {host} saiu da chamada."),
        FimDoControle::Falha => "O controle acabou: a conexão não deu conta.".to_owned(),
        FimDoControle::Outro => "O controle acabou.".to_owned(),
    })
}

// --- Coordenadas ---------------------------------------------------------------------------------

/// Um retângulo: esquerda, topo, largura e altura.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// O ponto `at` como fração da imagem de tamanho `image`, desenhada inteira no meio de `area`
/// (com faixas pretas nas sobras). Fora da imagem dá `None`; com `clamp` (no meio de um arrasto),
/// a borda mais perto.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // de 0 a 65535
#[allow(clippy::cast_precision_loss)] // tamanhos de tela
pub fn fraction(area: Area, image: (u32, u32), at: (f32, f32), clamp: bool) -> Option<Posicao> {
    let (w, h) = (image.0 as f32, image.1 as f32);
    if w <= 0.0 || h <= 0.0 || area.width <= 0.0 || area.height <= 0.0 {
        return None;
    }
    let scale = (area.width / w).min(area.height / h);
    let (w, h) = (w * scale, h * scale);
    let x = (at.0 - area.x - (area.width - w) / 2.0) / w;
    let y = (at.1 - area.y - (area.height - h) / 2.0) / h;
    let inside = (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y);
    let unit = |v: f32| (v.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16;
    (inside || clamp).then(|| Posicao { x: unit(x), y: unit(y) })
}

/// Um retângulo em pixels da área de trabalho do Windows: a esquerda e o topo podem ser
/// negativos (monitor à esquerda ou acima do principal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pixels {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// O pixel de `at` no `monitor` compartilhado. Nunca sai dele.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn pixel(at: Posicao, monitor: Pixels) -> (i32, i32) {
    let along = |v: u16, start: i32, size: i32| {
        let last = i64::from(size.max(1) - 1);
        let max = i64::from(u16::MAX);
        let offset = (i64::from(v) * last + max / 2) / max;
        start + i32::try_from(offset).unwrap_or(0)
    };
    (along(at.x, monitor.x, monitor.width), along(at.y, monitor.y, monitor.height))
}

/// O pixel na medida do `MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK`: de 0 a 65535 na área de
/// trabalho inteira (`desk`). Mira o meio do pixel, para o arredondamento do Windows cair nele.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn absolute((x, y): (i32, i32), desk: Pixels) -> (i32, i32) {
    let along = |v: i32, start: i32, size: i32| {
        let size = i64::from(size.max(1));
        let offset = i64::from(v) - i64::from(start);
        let units = ((2 * offset + 1) * 65_536 / (2 * size)).clamp(0, 65_535);
        i32::try_from(units).unwrap_or(0)
    };
    (along(x, desk.x, desk.width), along(y, desk.y, desk.height))
}

// --- O convidado ---------------------------------------------------------------------------------

/// O mouse do convidado virando ações. Quem manda é o widget da tela, direto da thread da
/// janela: um ciclo do iced por movimento atrasaria tudo.
pub struct Guest {
    /// O computador controlado.
    pub host: ParticipanteId,
    send: Box<dyn Fn(Acao) + Send + Sync>,
    hand: Mutex<Hand>,
}

struct Hand {
    held: Vec<Botao>,
    at: Posicao,
    /// O movimento mais novo ainda não mandado.
    pending: bool,
    moved: Option<Instant>,
    /// A última vez que o host ouviu de você.
    spoke: Instant,
}

impl std::fmt::Debug for Guest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Guest").field("host", &self.host).finish_non_exhaustive()
    }
}

impl Guest {
    pub fn new(host: ParticipanteId, send: Box<dyn Fn(Acao) + Send + Sync>) -> Self {
        let hand = Hand {
            held: Vec::new(),
            at: Posicao::default(),
            pending: false,
            moved: None,
            spoke: Instant::now(),
        };
        Self { host, send, hand: Mutex::new(hand) }
    }

    pub fn holding(&self) -> bool {
        self.hand.lock().is_ok_and(|h| !h.held.is_empty())
    }

    /// O ponteiro foi para `at`: sai agora, ou no [`tick`](Self::tick) se o anterior acabou de
    /// sair.
    pub fn moved(&self, at: Posicao, now: Instant) {
        let Ok(mut hand) = self.hand.lock() else { return };
        if hand.at == at && hand.moved.is_some() {
            return;
        }
        hand.at = at;
        hand.pending = true;
        self.flush(&mut hand, now);
    }

    /// Apertou ou soltou. Soltar o que não foi apertado aqui não vai: o outro lado não viu.
    pub fn button(&self, button: Botao, down: bool, at: Option<Posicao>, now: Instant) {
        let Ok(mut hand) = self.hand.lock() else { return };
        let held = hand.held.contains(&button);
        if held == down {
            return;
        }
        if down {
            hand.held.push(button);
        } else {
            hand.held.retain(|b| *b != button);
        }
        hand.at = at.unwrap_or(hand.at);
        // O clique leva a posição: o movimento guardado perdeu a graça.
        hand.pending = false;
        let action = Acao::Botao { botao: button, apertado: down, posicao: hand.at };
        self.say(&mut hand, action, now);
    }

    /// Rolou `x` para a direita e `y` para cima, em passos da roda.
    pub fn scrolled(&self, x: f32, y: f32, at: Posicao, now: Instant) {
        #[allow(clippy::cast_possible_truncation)] // o `as` de f32 para i16 satura
        let units = |steps: f32| (steps * 120.0).round() as i16;
        let (horizontal, vertical) = (units(x), units(y));
        if (horizontal, vertical) == (0, 0) {
            return;
        }
        let Ok(mut hand) = self.hand.lock() else { return };
        hand.at = at;
        hand.pending = false;
        self.say(&mut hand, Acao::Rolar { horizontal, vertical, posicao: at }, now);
    }

    /// Solta tudo: a janela perdeu o foco.
    pub fn release(&self, now: Instant) {
        let Ok(mut hand) = self.hand.lock() else { return };
        if hand.held.is_empty() {
            return;
        }
        hand.held.clear();
        self.say(&mut hand, Acao::SoltarTudo, now);
    }

    /// Roda a cada [`MOVE_EVERY`]: manda o movimento que esperava e o sinal de que você segue aí.
    pub fn tick(&self, now: Instant) {
        let Ok(mut hand) = self.hand.lock() else { return };
        self.flush(&mut hand, now);
        if !hand.held.is_empty() && now.duration_since(hand.spoke) >= STILL_HERE {
            self.say(&mut hand, Acao::Presente, now);
        }
    }

    fn flush(&self, hand: &mut Hand, now: Instant) {
        let soon = hand.moved.is_some_and(|at| now.duration_since(at) < MOVE_EVERY);
        if !hand.pending || soon {
            return;
        }
        hand.pending = false;
        hand.moved = Some(now);
        // Sem contar como sinal: o movimento pode se perder no caminho.
        (self.send)(Acao::Mover(hand.at));
    }

    fn say(&self, hand: &mut Hand, action: Acao, now: Instant) {
        hand.spoke = now;
        (self.send)(action);
    }
}

// --- O host --------------------------------------------------------------------------------------

/// O mouse do computador, para o [`Injector`]. No Windows, o `SendInput`.
pub trait Mouse {
    /// Se o ponto não está sobre uma janela do Call: o convidado não mexe no app do host.
    fn allowed(&self, at: Posicao) -> bool;
    fn go(&mut self, at: Posicao);
    /// Aperta ou solta, levando o ponteiro para `at` antes (`None`: onde ele estiver).
    fn button(&mut self, button: Botao, down: bool, at: Option<Posicao>);
    fn scroll(&mut self, horizontal: i16, vertical: i16, at: Posicao);
}

/// Aplica as ações de quem controla, com as regras do host.
struct Injector<M: Mouse> {
    mouse: M,
    held: Vec<Botao>,
    heard: Instant,
}

impl<M: Mouse> Injector<M> {
    fn new(mouse: M, now: Instant) -> Self {
        Self { mouse, held: Vec::new(), heard: now }
    }

    /// `host_moved`: há quanto tempo o host mexeu no mouse dele.
    fn apply(&mut self, action: Acao, now: Instant, host_moved: Option<Duration>) {
        self.heard = now;
        if host_moved.is_some_and(|ago| ago < HOST_FIRST) {
            // Os dois brigando pelo ponteiro não serve: quem está no computador ganha.
            self.release();
            return;
        }
        match action {
            Acao::Mover(at) => {
                // Um arrasto não entra no Call: soltar um arquivo nele seria agir pelo host.
                if self.held.is_empty() || self.mouse.allowed(at) {
                    self.mouse.go(at);
                }
            }
            Acao::Botao { botao, apertado: true, posicao } => {
                if !self.held.contains(&botao) && self.mouse.allowed(posicao) {
                    self.held.push(botao);
                    self.mouse.button(botao, true, Some(posicao));
                }
            }
            Acao::Botao { botao, apertado: false, posicao } => {
                if self.held.contains(&botao) {
                    self.held.retain(|b| *b != botao);
                    let at = self.mouse.allowed(posicao).then_some(posicao);
                    self.mouse.button(botao, false, at);
                }
            }
            Acao::Rolar { horizontal, vertical, posicao } => {
                if self.mouse.allowed(posicao) {
                    self.mouse.scroll(horizontal, vertical, posicao);
                }
            }
            Acao::SoltarTudo => self.release(),
            // O teclado chega na etapa 3 da spec.
            Acao::Presente | Acao::Tecla { .. } => {}
        }
    }

    /// Sem sinal do convidado com algo apertado, ou o host mexeu: solta tudo.
    fn tick(&mut self, now: Instant, host_moved: Option<Duration>) {
        let silent = now.duration_since(self.heard) >= SILENCE;
        if silent || host_moved.is_some_and(|ago| ago < HOST_FIRST) {
            self.release();
        }
    }

    fn release(&mut self) {
        for button in std::mem::take(&mut self.held) {
            self.mouse.button(button, false, None);
        }
    }
}

/// Nada fica apertado, qualquer que seja o fim.
impl<M: Mouse> Drop for Injector<M> {
    fn drop(&mut self) {
        self.release();
    }
}

/// O que a faixa, o gancho do mouse e a thread que aplica as ações dividem.
pub struct Shared {
    cut: AtomicBool,
    /// Quando o host mexeu no mouse, em ms desde a primeira leitura do relógio (0: nunca).
    host_moved: AtomicU64,
}

static CLOCK: LazyLock<Instant> = LazyLock::new(Instant::now);

impl Shared {
    fn now_ms() -> u64 {
        u64::try_from(CLOCK.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// O host mexeu no mouse de verdade (não o convidado, pelo app).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn host_moved(&self) {
        self.host_moved.store(Self::now_ms().max(1), Ordering::Relaxed);
    }

    fn since_host_moved(&self) -> Option<Duration> {
        let at = self.host_moved.load(Ordering::Relaxed);
        (at > 0).then(|| Duration::from_millis(Self::now_ms().saturating_sub(at)))
    }
}

/// O seu computador sendo controlado: largar encerra, fecha a faixa e solta tudo.
pub struct Host {
    pub guest: ParticipanteId,
    actions: Sender<Acao>,
    shared: Arc<Shared>,
    _strip: platform::Strip,
}

impl Host {
    /// Abre a faixa "`name` está controlando" no `monitor` compartilhado, registra o atalho e
    /// deixa `guest` mexer no mouse. `on_cut` roda na thread da faixa quando a pessoa corta; nada
    /// mais é aplicado a partir dali, com ou sem rede.
    ///
    /// Espera a faixa abrir: não chame na thread da janela.
    pub fn start(
        guest: ParticipanteId,
        name: &str,
        monitor: u64,
        on_cut: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let shared =
            Arc::new(Shared { cut: AtomicBool::new(false), host_moved: AtomicU64::new(0) });
        let (actions, inbox) = mpsc::channel();
        let cut = {
            let (shared, actions) = (shared.clone(), actions.clone());
            move || {
                shared.cut.store(true, Ordering::SeqCst);
                // Acorda a thread das ações, que solta tudo.
                let _ = actions.send(Acao::SoltarTudo);
                on_cut();
            }
        };
        let label = format!("{name} está controlando o seu computador");
        let strip = platform::Strip::open(label, monitor, shared.clone(), Box::new(cut))?;
        let mouse = platform::Pc::new(monitor);
        let state = shared.clone();
        std::thread::Builder::new()
            .name("controle".into())
            .spawn(move || run(mouse, &inbox, &state))
            .map_err(|err| err.to_string())?;
        Ok(Self { guest, actions, shared, _strip: strip })
    }

    /// Uma ação do convidado, na ordem em que chegou.
    pub fn act(&self, action: Acao) {
        let _ = self.actions.send(action);
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shared.cut.store(true, Ordering::SeqCst);
        let _ = self.actions.send(Acao::SoltarTudo);
    }
}

/// A thread das ações, até o corte.
fn run(mouse: impl Mouse, inbox: &mpsc::Receiver<Acao>, shared: &Shared) {
    let mut injector = Injector::new(mouse, Instant::now());
    loop {
        let next = inbox.recv_timeout(Duration::from_millis(100));
        if shared.cut.load(Ordering::SeqCst) {
            break;
        }
        match next {
            Ok(action) => injector.apply(action, Instant::now(), shared.since_host_moved()),
            Err(RecvTimeoutError::Timeout) => {
                injector.tick(Instant::now(), shared.since_host_moved());
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: ParticipanteId = ParticipanteId(1);
    const BIA: ParticipanteId = ParticipanteId(2);

    fn name(id: ParticipanteId) -> String {
        if id == ANA { "Ana".into() } else { "Bia".into() }
    }

    fn pos(x: u16, y: u16) -> Posicao {
        Posicao { x, y }
    }

    fn press(down: bool, at: Posicao) -> Acao {
        Acao::Botao { botao: Botao::Esquerdo, apertado: down, posicao: at }
    }

    #[test]
    fn the_guest_asks_controls_and_is_cut() {
        let (mut c, now) = (Control::default(), Instant::now());
        assert_eq!(c.ask(ANA), Ask::Unavailable);
        c.apply(News::Available(ANA, true), now, name);
        assert_eq!(c.ask(ANA), Ask::Request);
        c.asked(Person { id: ANA, name: "Ana".into() });
        assert_eq!(c.ask(ANA), Ask::Cancel);
        assert!(c.apply(News::Controlling(ANA), now, name).is_some());
        assert!(c.controls(ANA) && !c.controls(BIA));
        let notice = c.apply(News::GuestEnded(ANA, FimDoControle::PeloHost), now, name);
        assert_eq!(notice.as_deref(), Some("Ana encerrou o controle."));
        assert_eq!(c.ask(ANA), Ask::Request);
        // Um fim repetido (ou de um pedido que já não existe) não avisa de novo.
        assert_eq!(c.apply(News::GuestEnded(ANA, FimDoControle::PeloHost), now, name), None);
    }

    #[test]
    fn the_host_answers_one_request_at_a_time() {
        let (mut c, now) = (Control::default(), Instant::now());
        c.apply(News::Request(BIA), now, name);
        c.apply(News::Request(BIA), now, name);
        c.apply(News::Request(ANA), now, name);
        assert_eq!(c.request().map(|p| p.id), Some(BIA));
        assert!(!c.expects(BIA), "pedir não é ter permissão");
        assert!(c.answered(BIA, true).is_some());
        assert!(c.expects(BIA));
        assert_eq!(c.request(), None, "ninguém mais é perguntado enquanto um controla");
        c.apply(News::Controlled(BIA), now, name);
        assert!(c.expects(BIA));
        assert!(c.apply(News::HostEnded(BIA, FimDoControle::PeloConvidado), now, name).is_some());
        assert!(!c.expects(BIA));
        // Voltar pede permissão de novo.
        assert_eq!(c.answered(BIA, true), None);
        assert_eq!(c.request().map(|p| p.id), Some(ANA));
    }

    #[test]
    fn a_guest_who_gave_up_while_the_strip_opened_is_not_expected() {
        let (mut c, now) = (Control::default(), Instant::now());
        c.apply(News::Request(BIA), now, name);
        c.answered(BIA, true);
        c.apply(News::HostEnded(BIA, FimDoControle::PeloConvidado), now, name);
        assert!(!c.expects(BIA));
    }

    #[test]
    fn a_request_expires_after_30_seconds() {
        let (mut c, now) = (Control::default(), Instant::now());
        c.apply(News::Request(BIA), now, name);
        assert!(c.expired(now + Duration::from_secs(29)).is_empty());
        assert_eq!(c.expired(now + Duration::from_secs(30)).len(), 1);
        assert_eq!(c.request(), None);
    }

    #[test]
    fn the_fraction_ignores_the_black_bars() {
        // Imagem 16:9 numa área quadrada de 1600: 900 de altura, com 350 de faixa em cima.
        let area = Area { x: 100.0, y: 50.0, width: 1600.0, height: 1600.0 };
        let at = |x, y| fraction(area, (1920, 1080), (x, y), false);
        assert_eq!(at(100.0, 400.0), Some(pos(0, 0)));
        assert_eq!(at(1700.0, 1300.0), Some(pos(u16::MAX, u16::MAX)));
        assert_eq!(at(900.0, 850.0), Some(pos(32768, 32768)));
        assert_eq!(at(900.0, 399.0), None, "a faixa preta não é a tela");
        let dragged = fraction(area, (1920, 1080), (5000.0, 0.0), true);
        assert_eq!(dragged, Some(pos(u16::MAX, 0)));
        assert_eq!(fraction(area, (0, 0), (900.0, 850.0), true), None);
    }

    #[test]
    fn the_pointer_stays_on_the_shared_monitor() {
        // À esquerda e um pouco acima do principal.
        let left = Pixels { x: -2560, y: -200, width: 2560, height: 1440 };
        assert_eq!(pixel(pos(0, 0), left), (-2560, -200));
        assert_eq!(pixel(pos(u16::MAX, u16::MAX), left), (-1, 1239));
    }

    #[test]
    fn every_pixel_lands_on_itself() {
        let desk = Pixels { x: -2560, y: -200, width: 2560 + 3840, height: 2360 };
        for x in -2560..3840 {
            let (units, _) = absolute((x, 0), desk);
            // As duas contas conhecidas do Windows para voltar ao pixel.
            assert_eq!(units * desk.width / 65_536 + desk.x, x);
            let rounded = (i64::from(units) * i64::from(desk.width - 1) + 32_767) / 65_535;
            assert_eq!(i32::try_from(rounded).unwrap() + desk.x, x);
        }
    }

    fn guest() -> (Guest, mpsc::Receiver<Acao>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let send = move |a| tx.lock().unwrap().send(a).unwrap();
        (Guest::new(ANA, Box::new(send)), rx)
    }

    #[test]
    fn moves_go_every_8_ms_with_the_newest_position() {
        let (g, rx) = guest();
        let now = Instant::now();
        let ms = |n| now + Duration::from_millis(n);
        g.moved(pos(1, 1), ms(0));
        g.moved(pos(2, 2), ms(2));
        g.moved(pos(3, 3), ms(4));
        g.tick(ms(6));
        g.tick(ms(8));
        g.tick(ms(16));
        let sent: Vec<_> = rx.try_iter().collect();
        assert_eq!(sent, [Acao::Mover(pos(1, 1)), Acao::Mover(pos(3, 3))]);
    }

    #[test]
    fn a_click_carries_the_position_and_drops_the_waiting_move() {
        let (g, rx) = guest();
        let now = Instant::now();
        g.moved(pos(1, 1), now);
        g.moved(pos(2, 2), now);
        g.button(Botao::Esquerdo, true, Some(pos(3, 3)), now);
        g.tick(now + Duration::from_millis(20));
        let sent: Vec<_> = rx.try_iter().collect();
        assert_eq!(sent, [Acao::Mover(pos(1, 1)), press(true, pos(3, 3))]);
    }

    #[test]
    fn a_held_button_keeps_signalling_until_the_focus_is_lost() {
        let (g, rx) = guest();
        let now = Instant::now();
        let ms = |n| now + Duration::from_millis(n);
        g.release(ms(0));
        g.button(Botao::Esquerdo, false, None, ms(0));
        assert_eq!(rx.try_iter().count(), 0, "nada apertado, nada a soltar");
        g.button(Botao::Esquerdo, true, Some(pos(3, 3)), ms(0));
        g.tick(ms(299));
        g.tick(ms(300));
        g.release(ms(310));
        g.tick(ms(900));
        let sent: Vec<_> = rx.try_iter().collect();
        assert_eq!(sent, [press(true, pos(3, 3)), Acao::Presente, Acao::SoltarTudo]);
    }

    #[test]
    fn scrolling_counts_wheel_steps() {
        let (g, rx) = guest();
        g.scrolled(0.0, -1.0, pos(1, 1), Instant::now());
        g.scrolled(0.0, 0.001, pos(1, 1), Instant::now());
        let down = Acao::Rolar { horizontal: 0, vertical: -120, posicao: pos(1, 1) };
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [down]);
    }

    /// Anota o que faria; a metade de cima da tela é uma janela do Call.
    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Vec<String>>>);

    impl Fake {
        fn done(&self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
        fn note(&self, what: String) {
            self.0.lock().unwrap().push(what);
        }
    }

    impl Mouse for Fake {
        fn allowed(&self, at: Posicao) -> bool {
            at.y >= 100
        }
        fn go(&mut self, at: Posicao) {
            self.note(format!("vai {}", at.y));
        }
        fn button(&mut self, _: Botao, down: bool, at: Option<Posicao>) {
            self.note(format!("{} {:?}", if down { "aperta" } else { "solta" }, at.map(|p| p.y)));
        }
        fn scroll(&mut self, _: i16, vertical: i16, _: Posicao) {
            self.note(format!("rola {vertical}"));
        }
    }

    #[test]
    fn the_guest_cannot_click_or_drop_on_the_hosts_call() {
        let (fake, now) = (Fake::default(), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        i.apply(press(true, pos(0, 50)), now, None);
        i.apply(press(false, pos(0, 50)), now, None);
        i.apply(Acao::Rolar { horizontal: 0, vertical: 120, posicao: pos(0, 50) }, now, None);
        assert!(fake.done().is_empty());
        // Um arrasto para dentro do Call solta onde estava.
        i.apply(press(true, pos(0, 200)), now, None);
        i.apply(Acao::Mover(pos(0, 50)), now, None);
        i.apply(press(false, pos(0, 50)), now, None);
        assert_eq!(fake.done(), ["aperta Some(200)", "solta None"]);
    }

    #[test]
    fn the_host_comes_first() {
        let (fake, now) = (Fake::default(), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        i.apply(press(true, pos(0, 200)), now, None);
        i.apply(Acao::Mover(pos(0, 300)), now, Some(Duration::from_millis(10)));
        i.apply(press(false, pos(0, 300)), now, Some(Duration::from_millis(20)));
        assert_eq!(fake.done(), ["aperta Some(200)", "solta None"]);
        i.apply(Acao::Mover(pos(0, 300)), now, Some(Duration::from_secs(1)));
        assert_eq!(fake.done(), ["vai 300"]);
    }

    #[test]
    fn nothing_stays_pressed() {
        let (fake, now) = (Fake::default(), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        let ms = |n| now + Duration::from_millis(n);
        i.apply(press(true, pos(0, 200)), ms(0), None);
        i.apply(Acao::Presente, ms(900), None);
        i.tick(ms(1800), None);
        assert_eq!(fake.done(), ["aperta Some(200)"], "o sinal segura o arrasto");
        i.tick(ms(1900), None);
        assert_eq!(fake.done(), ["solta None"]);
        i.apply(press(true, pos(0, 200)), ms(2000), None);
        drop(i);
        assert_eq!(fake.done(), ["aperta Some(200)", "solta None"]);
    }

    #[test]
    fn after_the_cut_nothing_is_applied() {
        let fake = Fake::default();
        let shared = Shared { cut: AtomicBool::new(false), host_moved: AtomicU64::new(0) };
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|s| {
            let (mouse, shared) = (fake.clone(), &shared);
            let thread = s.spawn(move || run(mouse, &rx, shared));
            tx.send(press(true, pos(0, 200))).unwrap();
            while fake.0.lock().unwrap().is_empty() {
                std::thread::yield_now();
            }
            shared.cut.store(true, Ordering::SeqCst);
            for _ in 0..50 {
                let _ = tx.send(Acao::Mover(pos(0, 300)));
            }
            thread.join().unwrap();
        });
        assert_eq!(fake.done(), ["aperta Some(200)", "solta None"]);
    }
}
