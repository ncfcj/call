//! O controle remoto da tela compartilhada (spec `acesso-a-tela-compartilhada`): as regras, sem
//! Windows nem iced. Quem compartilha é o host; quem controla é o convidado.
//!
//! - [`Control`]: em que pé está o controle na chamada, para a tela do app.
//! - [`Guest`]: o mouse e o teclado do convidado virando ações, no ritmo certo.
//! - [`Host`]: as ações virando mouse e teclado no host, numa thread própria, e a faixa com o
//!   corte, noutra. Nenhuma das duas depende da janela do app, que pode estar travada ou
//!   minimizada.
//!
//! Não existe controle sem o corte: sem a faixa e o atalho, o [`Host::start`] falha.

use std::{
    collections::HashSet,
    sync::{
        Arc, LazyLock, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use nexus_cliente::{Acao, Botao, FimDoControle, ParticipanteId, Posicao};

use crate::screen::Quality;

#[cfg(windows)]
#[path = "remote/windows.rs"]
mod platform;
#[cfg(not(windows))]
#[path = "remote/other.rs"]
mod platform;

/// O atalho que corta o controle, como aparece para a pessoa. O F12 não serve: o Windows o
/// reserva para depuradores (documentação do `RegisterHotKey`).
pub const CUT_KEYS: &str = "Ctrl+Alt+Shift+F11";

/// O atalho que devolve o teclado do convidado ao computador dele, sem encerrar o controle.
pub const RELEASE_KEYS: &str = "Ctrl+Alt+Shift+Q";

/// O argumento com que o app abre a si mesmo como administrador, só para aplicar o controle.
pub const ADMIN_ARG: &str = "--controle-admin";

/// Sem resposta do host neste tempo, o pedido é recusado.
const ANSWER_IN: Duration = Duration::from_secs(30);
/// O host mexeu no mouse dele: as ações do convidado param por este tempo.
const HOST_FIRST: Duration = Duration::from_secs(1);
/// Quanto as ações do convidado esperam depois de trocar o que está no ar: as que vinham a caminho
/// miravam na imagem de antes.
const AIM_PAUSE: Duration = Duration::from_secs(1);
/// Com algo apertado e sem sinal do convidado por este tempo, o host solta tudo.
const SILENCE: Duration = Duration::from_secs(1);
/// De quanto em quanto tempo o convidado diz que segue aí, com algo apertado.
const STILL_HERE: Duration = Duration::from_millis(300);
/// Quanto o aviso de janela de administrador fica na faixa depois do último clique perdido.
#[cfg_attr(not(windows), allow(dead_code))]
const OUT_OF_REACH_FOR: Duration = Duration::from_secs(15);
/// Quanto a faixa fica à vista ao abrir: dá tempo de ler o nome e o atalho.
const STRIP_FIRST: Duration = Duration::from_secs(5);
/// Quanto ela fica depois que o mouse sai dela, como os controles da tela cheia.
const STRIP_LINGER: Duration = Duration::from_secs(3);
/// Sem ninguém controlando, quanto o mouse precisa parar na beirada para chamar a barra: quem só
/// passa por ali (as abas do navegador, um jogo) não a vê.
#[cfg_attr(not(windows), allow(dead_code))]
const BAR_DWELL: Duration = Duration::from_millis(400);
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
    /// A quem você ofereceu o controle, desde quando, e se inclui os programas de administrador:
    /// o pedido dessa pessoa já está respondido.
    offered: Option<(Person, Instant, bool)>,
    /// Quem ofereceu o controle a você, esperando a sua resposta.
    offer: Option<(Person, Instant)>,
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

    /// Você ofereceu o controle a `guest`, já sabendo o que ele permite.
    pub fn offered(&mut self, guest: Person, admin: bool, now: Instant) {
        self.offered = Some((guest, now, admin));
    }

    /// O pedido de `guest` é o aceite da sua oferta? Devolve se inclui os programas de
    /// administrador. Vale uma vez só.
    pub fn accepted(&mut self, guest: ParticipanteId) -> Option<bool> {
        self.offered.take_if(|(p, ..)| p.id == guest).map(|(.., admin)| admin)
    }

    /// A oferta valia para a tela que estava no ar.
    pub fn withdraw_offer(&mut self) {
        self.offered = None;
    }

    /// Quem ofereceu o controle a você, para a pergunta na tela.
    pub fn offer(&self) -> Option<&Person> {
        self.offer.as_ref().map(|(p, _)| p)
    }

    pub fn take_offer(&mut self) -> Option<Person> {
        self.offer.take().map(|(p, _)| p)
    }

    /// Vence as ofertas sem resposta. Devolve quem não aceitou a sua.
    pub fn expired_offer(&mut self, now: Instant) -> Option<Person> {
        let old = |at: Instant| now.duration_since(at) >= ANSWER_IN;
        self.offer.take_if(|(_, at)| old(*at));
        self.offered.take_if(|(_, at, _)| old(*at)).map(|(p, ..)| p)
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
            News::Offer(id) => {
                self.offer = Some((person(id), now));
                None
            }
            News::Controlling(id) => {
                self.asked = None;
                self.controlling = Some(person(id));
                Some(format!(
                    "Você está controlando a tela de {}. Clique na imagem para usar também o teclado.",
                    name(id)
                ))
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

/// O pixel de `at` na `area` compartilhada: o monitor ou a janela. Nunca sai dela.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn pixel(at: Posicao, area: Pixels) -> (i32, i32) {
    let along = |v: u16, start: i32, size: i32| {
        let last = i64::from(size.max(1) - 1);
        let max = i64::from(u16::MAX);
        let offset = (i64::from(v) * last + max / 2) / max;
        start + i32::try_from(offset).unwrap_or(0)
    };
    (along(at.x, area.x, area.width), along(at.y, area.y, area.height))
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

/// Uma tecla física: o código dela (scan code) e se é das estendidas (as setas, o Windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub code: u16,
    pub extended: bool,
}

impl Key {
    const ESC: Self = Self::plain(0x01);
    const TAB: Self = Self::plain(0x0F);
    const Q: Self = Self::plain(0x10);
    const CTRL: Self = Self::plain(0x1D);
    const D: Self = Self::plain(0x20);
    const SHIFT: Self = Self::plain(0x2A);
    const ALT: Self = Self::plain(0x38);
    const WIN: Self = Self { code: 0x5B, extended: true };

    const fn plain(code: u16) -> Self {
        Self { code, extended: false }
    }

    fn ctrl(self) -> bool {
        self.code == 0x1D
    }

    fn alt(self) -> bool {
        self.code == 0x38
    }

    fn shift(self) -> bool {
        !self.extended && matches!(self.code, 0x2A | 0x36)
    }

    fn win(self) -> bool {
        self.extended && matches!(self.code, 0x5B | 0x5C)
    }

    /// O código cabe nos 7 bits de uma tecla de verdade. O resto o Windows poderia ler como outra
    /// tecla, e as regras abaixo não a reconheceriam.
    fn real(self) -> bool {
        (1..0x80).contains(&self.code)
    }

    /// Das estendidas, as que agem dentro de um programa: Enter e `/` do teclado numérico, Ctrl e
    /// Alt da direita, as setas e as vizinhas delas, e a de menu. As outras abrem programas (a
    /// calculadora, o e-mail), mexem no som ou desligam o computador.
    fn stays_inside(self) -> bool {
        !self.extended
            || matches!(self.code, 0x1C | 0x1D | 0x35 | 0x38 | 0x47..=0x49 | 0x4B | 0x4D | 0x4F..=0x53 | 0x5D)
    }
}

/// Um atalho do menu, para quando o teclado não está indo para o outro computador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    TaskManager,
    StartMenu,
    SwitchWindow,
    Desktop,
}

impl Shortcut {
    pub const ALL: [Self; 4] =
        [Self::TaskManager, Self::StartMenu, Self::SwitchWindow, Self::Desktop];

    pub fn label(self) -> &'static str {
        match self {
            Self::TaskManager => "Ctrl+Shift+Esc (Gerenciador de Tarefas)",
            Self::StartMenu => "Tecla Windows (menu Iniciar)",
            Self::SwitchWindow => "Alt+Tab (trocar de janela)",
            Self::Desktop => "Windows+D (área de trabalho)",
        }
    }

    fn keys(self) -> &'static [Key] {
        match self {
            Self::TaskManager => &[Key::CTRL, Key::SHIFT, Key::ESC],
            Self::StartMenu => &[Key::WIN],
            Self::SwitchWindow => &[Key::ALT, Key::TAB],
            Self::Desktop => &[Key::WIN, Key::D],
        }
    }
}

/// O mouse e o teclado do convidado virando ações. Quem manda é o widget da tela e o gancho do
/// teclado, direto: um ciclo do iced por movimento atrasaria tudo.
pub struct Guest {
    /// O computador controlado.
    pub host: ParticipanteId,
    send: Box<dyn Fn(Acao) + Send + Sync>,
    hand: Mutex<Hand>,
    /// O gancho do teclado, que existe só enquanto você controla.
    hook: OnceLock<platform::Keyboard>,
}

struct Hand {
    held: Vec<Botao>,
    keys: Vec<Key>,
    /// O teclado vai para o outro computador (com a janela do Call em foco).
    typing: bool,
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
            keys: Vec::new(),
            typing: false,
            at: Posicao::default(),
            pending: false,
            moved: None,
            spoke: Instant::now(),
        };
        Self { host, send, hand: Mutex::new(hand), hook: OnceLock::new() }
    }

    /// Liga o gancho do teclado. Sem ele, o mouse e o menu de atalhos seguem funcionando.
    pub fn listen_keys(self: &Arc<Self>) {
        match platform::Keyboard::open(Arc::downgrade(self)) {
            Ok(hook) => {
                let _ = self.hook.set(hook);
            }
            Err(err) => log::error!("controle remoto: o teclado não vai para o outro lado ({err})"),
        }
    }

    /// O teclado está indo para o outro computador.
    pub fn typing(&self) -> bool {
        self.hand.lock().is_ok_and(|h| h.typing)
    }

    /// Clicou na imagem (`true`) ou fora dela.
    pub fn set_typing(&self, on: bool, now: Instant) {
        if let Ok(mut hand) = self.hand.lock() {
            hand.typing = on;
            if !on {
                self.release_hand(&mut hand, now);
            }
        }
    }

    /// Uma tecla de verdade, com a janela do Call em foco (`focused`) ou não. `true`: ela é do
    /// outro computador, e nada neste deve recebê-la.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn key(&self, key: Key, down: bool, focused: bool, now: Instant) -> bool {
        let Ok(mut hand) = self.hand.lock() else { return false };
        if !down {
            // A que foi apertada aqui antes, solta aqui.
            if !hand.keys.contains(&key) {
                return false;
            }
            hand.keys.retain(|k| *k != key);
        } else if !hand.typing || !focused {
            return false;
        } else {
            let any = |is: fn(Key) -> bool| hand.keys.iter().any(|k| is(*k));
            if key == Key::Q && any(Key::ctrl) && any(Key::alt) && any(Key::shift) {
                hand.typing = false;
                self.release_hand(&mut hand, now);
                return true;
            }
            // Segurada, a tecla repete: a repetição também vai.
            if !hand.keys.contains(&key) {
                hand.keys.push(key);
            }
        }
        self.say(&mut hand, key_action(key, down), now);
        true
    }

    /// Aperta e solta um atalho inteiro.
    pub fn shortcut(&self, shortcut: Shortcut, now: Instant) {
        let Ok(mut hand) = self.hand.lock() else { return };
        for key in shortcut.keys() {
            self.say(&mut hand, key_action(*key, true), now);
        }
        for key in shortcut.keys().iter().rev() {
            self.say(&mut hand, key_action(*key, false), now);
        }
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
        if let Ok(mut hand) = self.hand.lock() {
            self.release_hand(&mut hand, now);
        }
    }

    fn release_hand(&self, hand: &mut Hand, now: Instant) {
        if hand.held.is_empty() && hand.keys.is_empty() {
            return;
        }
        hand.held.clear();
        hand.keys.clear();
        self.say(hand, Acao::SoltarTudo, now);
    }

    /// Roda a cada [`MOVE_EVERY`]: manda o movimento que esperava e o sinal de que você segue aí.
    pub fn tick(&self, now: Instant) {
        let Ok(mut hand) = self.hand.lock() else { return };
        self.flush(&mut hand, now);
        let holding = !hand.held.is_empty() || !hand.keys.is_empty();
        if holding && now.duration_since(hand.spoke) >= STILL_HERE {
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

/// O que está no ar e pode ser controlado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A tela inteira (o `HMONITOR`): o convidado usa o computador todo.
    Monitor(u64),
    /// Uma janela (o `HWND`): o mouse e o teclado só valem nela e nas que ela abre.
    Window(u64),
}

fn key_action(key: Key, down: bool) -> Acao {
    Acao::Tecla { codigo: key.code, estendida: key.extended, apertada: down }
}

/// O que está sob um ponto da tela, para o convidado não mexer no app do host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    /// Outro programa, ou a área de trabalho.
    Other,
    /// A moldura da janela do Call: a barra de título, as bordas, minimizar e maximizar. Dá para
    /// tirar a janela da frente, sem mexer no que há dentro.
    Frame,
    /// Fora do alcance: o conteúdo do Call, o X dele, a faixa do controle ou, com só uma janela no
    /// ar, tudo o que não é dela.
    Blocked,
}

/// Quem recebe as teclas agora.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// Um programa qualquer, com a tela inteira no ar.
    Other,
    /// O Call, com a tela inteira no ar.
    Call,
    /// A janela compartilhada, ou uma que ela abriu.
    Shared,
    /// Outra janela, com só uma no ar.
    Blocked,
}

/// O mouse e o teclado do computador, para o [`Injector`]. No Windows, o `SendInput`.
pub trait Input {
    /// O que está no ar mudou: as posições passam a valer nele.
    fn aim(&mut self, target: Target);
    /// O convidado vai clicar ou rolar em `at`: com só uma janela no ar, ela vem para a frente das
    /// que a cobrem. Ele a vê inteira, e não sabe que está coberta.
    fn uncover(&mut self, at: Posicao);
    fn under(&self, at: Posicao) -> Under;
    /// Um arrasto que começa em `at` move ou redimensiona a janela compartilhada.
    fn moves_shared(&self, at: Posicao) -> bool;
    fn focus(&self) -> Focus;
    /// A janela em `at` (`None`: a que recebe as teclas) é de um programa com mais permissão que
    /// este: o Windows ignora o que vai para ela, sem dizer.
    fn out_of_reach(&self, at: Option<Posicao>) -> bool;
    fn key(&mut self, key: Key, down: bool);
    fn go(&mut self, at: Posicao);
    /// Aperta ou solta, levando o ponteiro para `at` antes (`None`: onde ele estiver).
    fn button(&mut self, button: Botao, down: bool, at: Option<Posicao>);
    fn scroll(&mut self, horizontal: i16, vertical: i16, at: Posicao);
}

/// Aplica as ações de quem controla, com as regras do host.
struct Injector<M: Input> {
    mouse: M,
    held: Vec<Botao>,
    keys: Vec<Key>,
    /// O arrasto começou na moldura do Call ou da janela compartilhada: ela está sendo movida, e
    /// pode ainda não ter chegado aonde o ponteiro está.
    moving: bool,
    /// Uma ação foi para uma janela fora do alcance.
    lost: bool,
    heard: Instant,
    /// O que está no ar acabou de mudar: até aqui, nada é aplicado ([`AIM_PAUSE`]).
    paused_until: Instant,
}

impl<M: Input> Injector<M> {
    fn new(mouse: M, now: Instant) -> Self {
        Self {
            mouse,
            held: Vec::new(),
            keys: Vec::new(),
            moving: false,
            lost: false,
            heard: now,
            paused_until: now,
        }
    }

    /// Outra tela ou janela no ar: solta tudo na de antes e passa para ela.
    fn aim(&mut self, target: Target, now: Instant) {
        self.release();
        self.mouse.aim(target);
        self.paused_until = now + AIM_PAUSE;
    }

    fn allowed(&self, at: Posicao) -> bool {
        self.moving || self.mouse.under(at) != Under::Blocked
    }

    /// Com o Call em primeiro plano, só passa o que leva para fora dele: a tecla Windows,
    /// Alt+Tab, Ctrl+Esc e Ctrl+Shift+Esc. Com só uma janela no ar é o contrário: as teclas são só
    /// para ela, e o que levaria para fora não passa.
    fn key_allowed(&self, key: Key) -> bool {
        let any = |is: fn(Key) -> bool| self.keys.iter().any(|k| is(*k));
        let (ctrl, alt, win) = (any(Key::ctrl), any(Key::alt), any(Key::win));
        match self.mouse.focus() {
            _ if !key.real() => false,
            Focus::Other => true,
            Focus::Call if key.ctrl() || key.alt() || key.shift() || key.win() => true,
            Focus::Call => {
                !win && ((key == Key::TAB && alt && !ctrl) || (key == Key::ESC && ctrl && !alt))
            }
            Focus::Shared => {
                let switches = (key.code == Key::TAB.code && alt)
                    || (key.code == Key::ESC.code && (ctrl || alt));
                !switches && key.stays_inside()
            }
            Focus::Blocked => false,
        }
    }

    /// `host_moved`: há quanto tempo o host mexeu no mouse dele.
    fn apply(&mut self, action: Acao, now: Instant, host_moved: Option<Duration>) {
        self.heard = now;
        if now < self.paused_until {
            return;
        }
        if host_moved.is_some_and(|ago| ago < HOST_FIRST) {
            // Os dois brigando pelo ponteiro não serve: quem está no computador ganha.
            self.release();
            return;
        }
        match action {
            Acao::Mover(at) => {
                // Um arrasto não entra no Call: soltar um arquivo nele seria agir pelo host.
                if self.held.is_empty() || (self.allowed(at) && !self.enters_frame(at)) {
                    self.mouse.go(at);
                }
            }
            Acao::Botao { botao, apertado: true, posicao } => {
                if self.held.contains(&botao) {
                    return;
                }
                let first = self.held.is_empty();
                if first {
                    self.mouse.uncover(posicao);
                }
                let under = self.mouse.under(posicao);
                // Na moldura, só o esquerdo: o direito abre o menu com "Fechar".
                let frame = under == Under::Frame && botao == Botao::Esquerdo;
                if under == Under::Other || (frame && first) {
                    let left = botao == Botao::Esquerdo;
                    self.moving = frame || (first && left && self.mouse.moves_shared(posicao));
                    self.lost |= self.mouse.out_of_reach(Some(posicao));
                    self.held.push(botao);
                    self.mouse.button(botao, true, Some(posicao));
                }
            }
            Acao::Botao { botao, apertado: false, posicao } => {
                if self.held.contains(&botao) {
                    self.held.retain(|b| *b != botao);
                    let free = self.allowed(posicao) && !self.enters_frame(posicao);
                    self.mouse.button(botao, false, free.then_some(posicao));
                    self.moving &= !self.held.is_empty();
                }
            }
            Acao::Rolar { horizontal, vertical, posicao } => {
                if self.held.is_empty() {
                    self.mouse.uncover(posicao);
                }
                if self.mouse.under(posicao) == Under::Other {
                    self.lost |= self.mouse.out_of_reach(Some(posicao));
                    self.mouse.scroll(horizontal, vertical, posicao);
                }
            }
            Acao::SoltarTudo => self.release(),
            Acao::Tecla { codigo, estendida, apertada } => {
                let key = Key { code: codigo, extended: estendida };
                if apertada && self.key_allowed(key) {
                    if !self.keys.contains(&key) {
                        self.keys.push(key);
                    }
                    self.lost |= self.mouse.out_of_reach(None);
                    self.mouse.key(key, true);
                } else if !apertada && self.keys.contains(&key) {
                    self.keys.retain(|k| *k != key);
                    self.mouse.key(key, false);
                }
            }
            Acao::Presente => {}
        }
    }

    /// Um arrasto de fora chegando à moldura do Call.
    fn enters_frame(&self, at: Posicao) -> bool {
        !self.moving && self.mouse.under(at) == Under::Frame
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
        self.moving = false;
        for key in std::mem::take(&mut self.keys).into_iter().rev() {
            self.mouse.key(key, false);
        }
    }
}

/// Nada fica apertado, qualquer que seja o fim.
impl<M: Input> Drop for Injector<M> {
    fn drop(&mut self) {
        self.release();
    }
}

/// O que está no ar durante um controle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnAir {
    /// O que o convidado controla.
    pub target: Target,
    pub quality: Quality,
    /// O tamanho da fonte: decide que qualidades fazem diferença.
    pub size: Option<(u32, u32)>,
}

/// O que a pessoa muda na transmissão pela faixa, sem abrir o app.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Stop,
    Quality(Quality),
    /// Outra tela ou janela no ar. O controle vai junto.
    Source(Target),
}

/// O que a faixa chama, na thread dela.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Asks {
    /// A pessoa cortou o controle, ou ele não tem mais como seguir.
    pub cut: Box<dyn Fn() + Send>,
    pub change: Box<dyn Fn(Change) + Send>,
    /// A pessoa clicou em Liberar, para incluir os programas de administrador. Sem ele, a faixa não
    /// oferece.
    pub release: Option<Box<dyn Fn() + Send>>,
}

/// O que a faixa, o gancho do mouse e a thread que aplica as ações dividem.
pub struct Shared {
    cut: AtomicBool,
    /// Quando o host mexeu no mouse ou no teclado, em ms desde a primeira leitura do relógio (0: nunca).
    host_moved: AtomicU64,
    /// Quando uma ação se perdeu numa janela de administrador, na mesma conta.
    lost: AtomicU64,
    /// A pessoa clicou em Liberar: o Windows está pedindo a confirmação dela.
    releasing: AtomicBool,
    on_air: Mutex<OnAir>,
}

/// O que a faixa diz das janelas de administrador, quando o controle não as inclui.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admin {
    /// Nada a dizer.
    Quiet,
    /// O convidado esbarrou numa delas: a faixa oferece Liberar.
    OutOfReach,
    /// Esperando a confirmação do Windows.
    Releasing,
}

/// Quando a faixa está à vista: ao abrir e, depois, só quando o host procura por ela ou quando ela
/// tem algo a perguntar. Escondida, o atalho do corte continua valendo.
#[cfg_attr(not(windows), allow(dead_code))]
struct Reveal {
    /// Quanto o ponteiro precisa ficar perto para chamá-la.
    dwell: Duration,
    /// Desde quando ele está perto.
    arrived: Option<Instant>,
    near: bool,
    until: Instant,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Reveal {
    fn new(now: Instant, dwell: Duration) -> Self {
        Self { dwell, arrived: None, near: false, until: now + STRIP_FIRST }
    }

    /// Se a faixa fica à vista agora. `near`: o ponteiro está na beirada de cima ou na faixa.
    /// `by_host`: quem mexe é o host. O convidado não a chama, senão ela cobriria o que ele usa no
    /// alto da tela. `asking`: a faixa fala das janelas de administrador.
    fn shown(&mut self, near: bool, by_host: bool, asking: bool, now: Instant) -> bool {
        self.arrived = near.then(|| self.arrived.unwrap_or(now));
        let stayed = self.arrived.is_some_and(|at| now.duration_since(at) >= self.dwell);
        let calls = by_host && (stayed || now < self.until);
        self.near = near && (calls || self.near);
        if self.near || asking {
            self.until = self.until.max(now + STRIP_LINGER);
        }
        now < self.until
    }
}

static CLOCK: LazyLock<Instant> = LazyLock::new(Instant::now);

impl Shared {
    fn new(on_air: OnAir) -> Arc<Self> {
        Arc::new(Self {
            cut: AtomicBool::new(false),
            host_moved: AtomicU64::new(0),
            lost: AtomicU64::new(0),
            releasing: AtomicBool::new(false),
            on_air: Mutex::new(on_air),
        })
    }

    pub fn on_air(&self) -> OnAir {
        *self.on_air.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_on_air(&self, on_air: OnAir) {
        *self.on_air.lock().unwrap_or_else(PoisonError::into_inner) = on_air;
    }

    /// O controle acabou deste lado.
    pub fn ended(&self) -> bool {
        self.cut.load(Ordering::SeqCst)
    }

    fn now_ms() -> u64 {
        u64::try_from(CLOCK.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// O host mexeu no mouse ou no teclado de verdade (não o convidado, pelo app).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn host_moved(&self) {
        self.host_moved.store(Self::now_ms().max(1), Ordering::Relaxed);
    }

    fn since_host_moved(&self) -> Option<Duration> {
        Self::since(&self.host_moved)
    }

    fn since(at: &AtomicU64) -> Option<Duration> {
        let at = at.load(Ordering::Relaxed);
        (at > 0).then(|| Duration::from_millis(Self::now_ms().saturating_sub(at)))
    }

    /// Uma ação do convidado foi para uma janela de administrador, e o Windows a ignorou.
    fn lost(&self) {
        self.lost.store(Self::now_ms().max(1), Ordering::Relaxed);
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn admin(&self) -> Admin {
        if self.releasing.load(Ordering::SeqCst) {
            Admin::Releasing
        } else if Self::since(&self.lost).is_some_and(|ago| ago < OUT_OF_REACH_FOR) {
            Admin::OutOfReach
        } else {
            Admin::Quiet
        }
    }

    /// A pessoa clicou em Liberar. `false` se já tinha clicado.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn release(&self) -> bool {
        !self.releasing.swap(true, Ordering::SeqCst)
    }

    /// Ela não confirmou, ou não deu certo: tudo segue como estava, sem insistir.
    fn not_released(&self) {
        self.lost.store(0, Ordering::Relaxed);
        self.releasing.store(false, Ordering::SeqCst);
    }
}

/// O seu computador sendo controlado: largar encerra, fecha a faixa e solta tudo.
pub struct Host {
    pub guest: ParticipanteId,
    actions: Sender<Acao>,
    shared: Arc<Shared>,
    /// `None` quando quem tem a faixa é o ajudante de administrador.
    strip: Option<platform::Strip>,
    /// A thread das ações, ou a que as leva ao ajudante.
    thread: Option<JoinHandle<()>>,
}

/// O que a pessoa permitiu.
#[derive(Debug, Clone)]
pub struct Grant {
    pub guest: ParticipanteId,
    pub name: String,
    pub on_air: OnAir,
    /// Alcança também os programas de administrador.
    pub admin: bool,
}

impl Host {
    /// Começa o controle que a pessoa permitiu: aqui mesmo ou, com os programas de administrador,
    /// pelo ajudante, que o Windows abre depois de a pessoa confirmar.
    ///
    /// No `asks.release`, chame o [`release`](Self::release) noutra thread.
    pub fn grant(grant: &Grant, asks: Asks) -> Result<Self, String> {
        if !grant.admin {
            return Self::start(grant, std::process::id(), asks);
        }
        Self::elevated(grant, || Ok(()), asks)
    }

    /// Inclui os programas de administrador num controle já em andamento: devolve o que toma o
    /// lugar dele. Espera a confirmação do Windows, com o de antes funcionando. `ready` roda com
    /// ela dada, e fecha o de antes ([`close`](Self::close)): a faixa e o atalho são um só.
    pub fn release(
        grant: &Grant,
        ready: impl FnOnce() -> Result<(), String>,
        asks: Asks,
    ) -> Result<Self, String> {
        Self::elevated(grant, ready, asks).inspect_err(|_| {
            // O clique em Liberar deixou a faixa em primeiro plano.
            platform::Pc::new(grant.on_air.target, std::process::id()).leave_call();
        })
    }

    fn elevated(
        grant: &Grant,
        ready: impl FnOnce() -> Result<(), String>,
        asks: Asks,
    ) -> Result<Self, String> {
        let end = Shared::new(grant.on_air);
        let (actions, inbox) = mpsc::channel();
        let thread = platform::elevate(grant, inbox, end.clone(), ready, asks)?;
        Ok(Self { guest: grant.guest, actions, shared: end, strip: None, thread: Some(thread) })
    }

    /// Abre a faixa "Fulano está controlando" no monitor do que está no ar, registra o atalho e
    /// deixa o convidado mexer no mouse. Depois do corte, nada mais é aplicado, com ou sem rede.
    ///
    /// `app` é o processo do Call, que o convidado não pode tocar. Espera a faixa abrir: não chame
    /// na thread da janela.
    pub fn start(grant: &Grant, app: u32, asks: Asks) -> Result<Self, String> {
        let (guest, target) = (grant.guest, grant.on_air.target);
        let shared = Shared::new(grant.on_air);
        let (actions, inbox) = mpsc::channel();
        let cut = {
            let (shared, actions, cut) = (shared.clone(), actions.clone(), asks.cut);
            move || {
                shared.cut.store(true, Ordering::SeqCst);
                // Acorda a thread das ações, que solta tudo.
                let _ = actions.send(Acao::SoltarTudo);
                cut();
            }
        };
        let asks = Asks { cut: Box::new(cut), ..asks };
        let strip = platform::Strip::open(grant.name.clone(), app, shared.clone(), asks)?;
        let mouse = platform::Pc::new(target, app);
        mouse.leave_call();
        let state = shared.clone();
        let thread = std::thread::Builder::new()
            .name("controle".into())
            .spawn(move || run(mouse, target, &inbox, &state))
            .map_err(|err| err.to_string())?;
        Ok(Self { guest, actions, shared, strip: Some(strip), thread: Some(thread) })
    }

    /// Encerra e espera soltar tudo: o ajudante chama antes de o processo acabar.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn finish(mut self) {
        let thread = self.thread.take();
        drop(self);
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }

    /// Uma ação do convidado, na ordem em que chegou.
    pub fn act(&self, action: Acao) {
        let _ = self.actions.send(action);
    }

    pub fn on_air(&self) -> OnAir {
        self.shared.on_air()
    }

    /// A transmissão mudou de qualidade ou de tela: a faixa mostra, e o controle vai junto.
    pub fn show_on_air(&self, on_air: OnAir) {
        self.shared.set_on_air(on_air);
        if self.strip.is_none() {
            // Acorda a thread que leva as novidades ao ajudante.
            let _ = self.actions.send(Acao::Presente);
        }
    }

    /// Para de aplicar, solta tudo e fecha a faixa.
    pub fn close(&mut self) {
        self.shared.cut.store(true, Ordering::SeqCst);
        let _ = self.actions.send(Acao::SoltarTudo);
        self.strip = None;
    }

    pub fn closed(&self) -> bool {
        self.shared.ended()
    }

    /// Liberar não deu certo: este controle continua.
    pub fn not_released(&self) {
        self.shared.not_released();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.close();
    }
}

/// A barra de quem transmite sem ninguém controlando: a mesma faixa, só com o que muda a transmissão.
/// Largar fecha.
pub struct Bar {
    shared: Arc<Shared>,
    /// Quem espera a faixa abrir. Largado antes disso, ela nem aparece.
    _opening: Option<platform::Opening>,
}

impl Bar {
    /// Não espera a barra abrir. Sem ela a transmissão segue, e o app tem os mesmos controles.
    pub fn open(on_air: OnAir, change: impl Fn(Change) + Send + 'static) -> Self {
        let shared = Shared::new(on_air);
        let asks = Asks { cut: Box::new(|| {}), change: Box::new(change), release: None };
        let opening = platform::Strip::start(None, std::process::id(), shared.clone(), asks);
        let opening = opening.inspect_err(|err| log::warn!("tela: sem a barra ({err})")).ok();
        Self { shared, _opening: opening }
    }

    pub fn show_on_air(&self, on_air: OnAir) {
        self.shared.set_on_air(on_air);
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        self.shared.cut.store(true, Ordering::SeqCst);
    }
}

/// O app aberto pelo próprio Call como administrador ([`ADMIN_ARG`]): aplica as ações que ele
/// manda e sai. `false` se este não é o caso.
pub fn run_helper() -> bool {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some(ADMIN_ARG) {
        return false;
    }
    if let (Some(pipe), Some(app)) = (args.next(), args.next().and_then(|a| a.parse().ok()))
        && let Err(err) = platform::help(&pipe, app)
    {
        log::error!("controle remoto: o ajudante de administrador parou ({err})");
    }
    true
}

/// A thread das ações, até o corte. `target` é o que o `mouse` alcança ao começar.
fn run(mouse: impl Input, mut target: Target, inbox: &mpsc::Receiver<Acao>, shared: &Shared) {
    let mut injector = Injector::new(mouse, Instant::now());
    loop {
        let next = inbox.recv_timeout(Duration::from_millis(100));
        if shared.cut.load(Ordering::SeqCst) {
            break;
        }
        let now = shared.on_air().target;
        if std::mem::replace(&mut target, now) != now {
            injector.aim(now, Instant::now());
        }
        match next {
            Ok(action) => injector.apply(action, Instant::now(), shared.since_host_moved()),
            Err(RecvTimeoutError::Timeout) => {
                injector.tick(Instant::now(), shared.since_host_moved());
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if std::mem::take(&mut injector.lost) {
            shared.lost();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: ParticipanteId = ParticipanteId(1);
    const BIA: ParticipanteId = ParticipanteId(2);
    /// Dali para baixo, na tela de mentira, é uma janela de administrador.
    const ADMIN: u16 = 60_000;

    fn name(id: ParticipanteId) -> String {
        if id == ANA { "Ana".into() } else { "Bia".into() }
    }

    fn pos(x: u16, y: u16) -> Posicao {
        Posicao { x, y }
    }

    pub fn on_air(target: Target) -> OnAir {
        OnAir { target, quality: crate::screen::QUALITIES[2], size: Some((2560, 1440)) }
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

    #[test]
    fn the_strip_hides_and_returns_when_the_host_reaches_for_it() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut strip = Reveal::new(start, Duration::ZERO);
        assert!(strip.shown(false, true, false, at(4)));
        assert!(!strip.shown(false, true, false, at(5)), "some sozinha");
        assert!(!strip.shown(true, false, false, at(6)), "o convidado não a chama");
        assert!(strip.shown(true, true, false, at(7)));
        assert!(strip.shown(true, false, false, at(60)), "com o mouse parado nela, fica");
        assert!(strip.shown(false, true, false, at(62)));
        assert!(!strip.shown(false, true, false, at(63)));
    }

    #[test]
    fn a_pointer_just_passing_by_does_not_call_the_bar() {
        let start = Instant::now();
        let at = |ms| start + STRIP_FIRST + Duration::from_millis(ms);
        let mut bar = Reveal::new(start, BAR_DWELL);
        assert!(!bar.shown(true, true, false, at(0)));
        assert!(!bar.shown(true, true, false, at(399)));
        assert!(!bar.shown(false, true, false, at(400)));
        assert!(!bar.shown(true, true, false, at(500)), "a conta recomeça");
        assert!(bar.shown(true, true, false, at(900)));
        // À vista, basta o ponteiro voltar para ela ficar.
        assert!(bar.shown(false, true, false, at(1000)));
        assert!(bar.shown(true, true, false, at(3800)));
        assert!(bar.shown(false, true, false, at(6700)));
        assert!(!bar.shown(false, true, false, at(6800)));
    }

    #[test]
    fn the_strip_stays_while_it_asks_about_an_admin_window() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut strip = Reveal::new(start, Duration::ZERO);
        assert!(!strip.shown(false, false, false, at(10)));
        assert!(strip.shown(false, false, true, at(11)));
        assert!(strip.shown(false, false, true, at(30)));
        assert!(!strip.shown(false, false, false, at(33)));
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

    /// Anota o que faria. Com a tela inteira no ar, no alto dela há uma janela do Call, com a
    /// moldura. Com só uma janela (`Focus::Shared` ou `Focus::Blocked`), a moldura é a dela, e
    /// abaixo está outro programa.
    #[derive(Clone)]
    struct Fake(Arc<Mutex<Vec<String>>>, Focus);

    impl Default for Fake {
        fn default() -> Self {
            Self::new(Focus::Other)
        }
    }

    impl Fake {
        fn new(focus: Focus) -> Self {
            Self(Arc::default(), focus)
        }
        fn window_only(&self) -> bool {
            matches!(self.1, Focus::Shared | Focus::Blocked)
        }
        fn done(&self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
        fn note(&self, what: String) {
            self.0.lock().unwrap().push(what);
        }
    }

    impl Input for Fake {
        fn aim(&mut self, target: Target) {
            self.note(format!("vale em {target:?}"));
        }
        fn uncover(&mut self, _: Posicao) {
            if self.window_only() {
                self.note("descobre".into());
            }
        }
        fn under(&self, at: Posicao) -> Under {
            match at.y {
                0..100 if self.window_only() => Under::Other,
                _ if self.window_only() => Under::Blocked,
                0..10 => Under::Frame,
                10..100 => Under::Blocked,
                _ => Under::Other,
            }
        }
        fn moves_shared(&self, at: Posicao) -> bool {
            self.window_only() && at.y < 10
        }
        fn focus(&self) -> Focus {
            self.1
        }
        fn out_of_reach(&self, at: Option<Posicao>) -> bool {
            at.is_some_and(|at| at.y >= ADMIN)
        }
        fn key(&mut self, key: Key, down: bool) {
            self.note(format!("{} {:x}", if down { "+" } else { "-" }, key.code));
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
    fn what_goes_to_an_admin_window_is_noticed() {
        let now = Instant::now();
        let mut i = Injector::new(Fake::default(), now);
        i.apply(Acao::Mover(pos(0, ADMIN)), now, None);
        i.apply(press(true, pos(0, 200)), now, None);
        i.apply(press(false, pos(0, ADMIN)), now, None);
        assert!(!i.lost, "passar por cima não é usar");
        i.apply(press(true, pos(0, ADMIN)), now, None);
        assert!(std::mem::take(&mut i.lost));
        i.apply(Acao::Rolar { horizontal: 0, vertical: 120, posicao: pos(0, ADMIN) }, now, None);
        assert!(i.lost);
    }

    #[test]
    fn the_strip_offers_the_admin_windows_once_per_answer() {
        let shared = Shared::new(on_air(Target::Monitor(1)));
        assert_eq!(shared.admin(), Admin::Quiet);
        shared.lost();
        assert_eq!(shared.admin(), Admin::OutOfReach);
        assert!(shared.release());
        assert!(!shared.release(), "o segundo clique não abre outra confirmação");
        assert_eq!(shared.admin(), Admin::Releasing);
        shared.not_released();
        assert_eq!(shared.admin(), Admin::Quiet, "recusou: só volta se esbarrar de novo");
        shared.lost();
        assert_eq!(shared.admin(), Admin::OutOfReach);
    }

    #[test]
    fn the_guest_can_move_the_hosts_call_window_by_its_frame() {
        let (fake, now) = (Fake::default(), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        i.apply(press(true, pos(0, 5)), now, None);
        i.apply(Acao::Mover(pos(0, 50)), now, None);
        i.apply(press(false, pos(0, 60)), now, None);
        assert_eq!(fake.done(), ["aperta Some(5)", "vai 50", "solta Some(60)"]);
        // Solto, o conteúdo volta a ser proibido.
        i.apply(press(true, pos(0, 60)), now, None);
        let right = Acao::Botao { botao: Botao::Direito, apertado: true, posicao: pos(0, 5) };
        i.apply(right, now, None);
        assert!(fake.done().is_empty());
    }

    fn keys(i: &mut Injector<Fake>, keys: &[Key], now: Instant) {
        for key in keys {
            i.apply(key_action(*key, true), now, None);
        }
        for key in keys.iter().rev() {
            i.apply(key_action(*key, false), now, None);
        }
    }

    #[test]
    fn with_the_call_in_front_only_the_way_out_works() {
        let (fake, now) = (Fake::new(Focus::Call), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        keys(&mut i, &[Key::Q], now);
        keys(&mut i, &[Key::ALT, Key::plain(0x3E)], now); // Alt+F4
        keys(&mut i, &[Key::WIN, Key::D], now);
        assert_eq!(fake.done(), ["+ 38", "- 38", "+ 5b", "- 5b"]);
        keys(&mut i, Shortcut::TaskManager.keys(), now);
        assert_eq!(fake.done(), ["+ 1d", "+ 2a", "+ 1", "- 1", "- 2a", "- 1d"]);
        keys(&mut i, Shortcut::SwitchWindow.keys(), now);
        assert_eq!(fake.done(), ["+ 38", "+ f", "- f", "- 38"]);
    }

    #[test]
    fn with_one_window_shared_the_mouse_stays_in_it() {
        let (fake, now) = (Fake::new(Focus::Shared), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        i.apply(press(true, pos(0, 200)), now, None);
        i.apply(press(false, pos(0, 200)), now, None);
        i.apply(Acao::Rolar { horizontal: 0, vertical: 120, posicao: pos(0, 200) }, now, None);
        assert_eq!(fake.done(), ["descobre", "descobre"], "outro programa não recebe nada");
        // Um arrasto para outro programa solta onde estava, e não traz a janela de novo.
        i.apply(press(true, pos(0, 50)), now, None);
        i.apply(Acao::Mover(pos(0, 60)), now, None);
        i.apply(Acao::Mover(pos(0, 200)), now, None);
        i.apply(press(false, pos(0, 200)), now, None);
        assert_eq!(fake.done(), ["descobre", "aperta Some(50)", "vai 60", "solta None"]);
    }

    #[test]
    fn the_shared_window_follows_the_drag_of_its_title() {
        let (fake, now) = (Fake::new(Focus::Shared), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        i.apply(press(true, pos(0, 5)), now, None);
        i.apply(Acao::Mover(pos(0, 200)), now, None);
        i.apply(press(false, pos(0, 210)), now, None);
        assert_eq!(fake.done(), ["descobre", "aperta Some(5)", "vai 200", "solta Some(210)"]);
        // Com o botão direito, a moldura abre um menu: não é mover.
        let right = |down, at| Acao::Botao { botao: Botao::Direito, apertado: down, posicao: at };
        i.apply(right(true, pos(0, 5)), now, None);
        i.apply(right(false, pos(0, 200)), now, None);
        assert_eq!(fake.done(), ["descobre", "aperta Some(5)", "solta None"]);
    }

    #[test]
    fn with_one_window_shared_the_keys_that_leave_it_do_not_work() {
        let (fake, now) = (Fake::new(Focus::Shared), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        keys(&mut i, &[Key::CTRL, Key::D], now);
        assert_eq!(fake.done(), ["+ 1d", "+ 20", "- 20", "- 1d"]);
        for shortcut in Shortcut::ALL {
            keys(&mut i, shortcut.keys(), now);
        }
        let ways_out: Vec<_> = fake.done().into_iter().filter(|k| k.starts_with('+')).collect();
        // Sobram o Ctrl+Shift, o Alt e o D, sem o que os torna um atalho do Windows.
        assert_eq!(ways_out, ["+ 1d", "+ 2a", "+ 38", "+ 20"]);
        // Alt+Esc troca de janela; o Tab segurado antes do Alt vira Alt+Tab ao repetir.
        keys(&mut i, &[Key::ALT, Key::ESC], now);
        assert_eq!(fake.done(), ["+ 38", "- 38"]);
        i.apply(key_action(Key::TAB, true), now, None);
        i.apply(key_action(Key::ALT, true), now, None);
        i.apply(key_action(Key::TAB, true), now, None);
        assert_eq!(fake.done(), ["+ f", "+ 38"]);
        i.release();
        fake.done();
        // As setas e o Delete ficam; a tecla da calculadora e a de desligar, não.
        let extended = |code| Key { code, extended: true };
        for code in [0x48, 0x53, 0x21, 0x5E] {
            keys(&mut i, &[extended(code)], now);
        }
        assert_eq!(fake.done(), ["+ 48", "- 48", "+ 53", "- 53"]);
    }

    #[test]
    fn with_one_window_shared_no_key_goes_to_another() {
        let (fake, now) = (Fake::new(Focus::Blocked), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        keys(&mut i, &[Key::CTRL, Key::D], now);
        assert!(fake.done().is_empty());
    }

    #[test]
    fn a_code_that_is_no_key_is_dropped() {
        for focus in [Focus::Other, Focus::Call, Focus::Shared] {
            let (fake, now) = (Fake::new(focus), Instant::now());
            let mut i = Injector::new(fake.clone(), now);
            keys(&mut i, &[Key::plain(0xE05B), Key::plain(0x15B), Key::plain(0)], now);
            assert!(fake.done().is_empty(), "{focus:?}");
        }
    }

    #[test]
    fn a_dropped_guest_leaves_no_key_down() {
        let (fake, now) = (Fake::default(), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        i.apply(key_action(Key::CTRL, true), now, None);
        i.apply(key_action(Key::Q, true), now, None);
        i.apply(key_action(Key::Q, true), now, None);
        i.tick(now + SILENCE, None);
        assert_eq!(fake.done(), ["+ 1d", "+ 10", "+ 10", "- 10", "- 1d"]);
    }

    #[test]
    fn keys_go_only_after_a_click_and_with_the_focus() {
        let (g, rx) = guest();
        let now = Instant::now();
        assert!(!g.key(Key::D, true, true, now));
        g.set_typing(true, now);
        assert!(!g.key(Key::D, false, true, now), "apertada aqui, solta aqui");
        assert!(!g.key(Key::D, true, false, now), "outro programa em foco");
        assert!(g.key(Key::D, true, true, now));
        assert!(g.key(Key::D, false, false, now), "a soltura acompanha o aperto");
        let sent: Vec<_> = rx.try_iter().collect();
        assert_eq!(sent, [key_action(Key::D, true), key_action(Key::D, false)]);
    }

    #[test]
    fn the_release_shortcut_gives_the_keyboard_back() {
        let (g, rx) = guest();
        let now = Instant::now();
        g.set_typing(true, now);
        for key in [Key::CTRL, Key::ALT, Key::SHIFT, Key::Q] {
            assert!(g.key(key, true, true, now));
        }
        assert!(!g.typing());
        assert_eq!(rx.try_iter().last(), Some(Acao::SoltarTudo));
        assert!(!g.key(Key::D, true, true, now));
    }

    #[test]
    fn an_accepted_offer_answers_that_request_once() {
        let (mut c, now) = (Control::default(), Instant::now());
        c.offered(Person { id: BIA, name: "Bia".into() }, true, now);
        assert_eq!(c.accepted(ANA), None);
        assert_eq!(c.accepted(BIA), Some(true));
        assert_eq!(c.accepted(BIA), None);
        c.offered(Person { id: BIA, name: "Bia".into() }, false, now);
        assert_eq!(c.expired_offer(now + ANSWER_IN).map(|p| p.id), Some(BIA));
        assert_eq!(c.accepted(BIA), None);
        c.apply(News::Offer(ANA), now, name);
        assert_eq!(c.offer().map(|p| p.id), Some(ANA));
        c.expired_offer(now + ANSWER_IN);
        assert_eq!(c.offer(), None);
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
    fn a_new_source_drops_what_was_held_and_waits_for_the_new_picture() {
        let (fake, now) = (Fake::default(), Instant::now());
        let mut i = Injector::new(fake.clone(), now);
        i.apply(press(true, pos(0, 200)), now, None);
        i.aim(Target::Window(7), now);
        assert_eq!(fake.done(), ["aperta Some(200)", "solta None", "vale em Window(7)"]);
        // Este clique mirou na imagem de antes.
        let late = now + AIM_PAUSE - Duration::from_millis(1);
        i.apply(press(false, pos(0, 200)), late, None);
        i.apply(press(true, pos(0, 300)), late, None);
        assert!(fake.done().is_empty());
        i.apply(press(true, pos(0, 400)), now + AIM_PAUSE, None);
        assert_eq!(fake.done(), ["aperta Some(400)"]);
    }

    #[test]
    fn the_control_follows_what_is_on_air() {
        let (fake, shared) = (Fake::default(), Shared::new(on_air(Target::Monitor(1))));
        let (tx, rx) = mpsc::channel();
        let other = OnAir { quality: crate::screen::QUALITIES[5], ..shared.on_air() };
        // Trocar só a qualidade não interrompe nada.
        shared.set_on_air(other);
        tx.send(Acao::Mover(pos(0, 200))).unwrap();
        std::thread::scope(|s| {
            let (mouse, seen) = (fake.clone(), &*shared);
            s.spawn(move || run(mouse, Target::Monitor(1), &rx, seen));
            let wait = |count| {
                while fake.0.lock().unwrap().len() < count {
                    std::thread::yield_now();
                }
            };
            wait(1);
            shared.set_on_air(on_air(Target::Window(7)));
            wait(2);
            drop(tx);
        });
        assert_eq!(fake.done(), ["vai 200", "vale em Window(7)"]);
    }

    #[test]
    fn after_the_cut_nothing_is_applied() {
        let fake = Fake::default();
        let shared = Shared::new(on_air(Target::Monitor(1)));
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|s| {
            let (mouse, shared) = (fake.clone(), &*shared);
            let thread = s.spawn(move || run(mouse, Target::Monitor(1), &rx, shared));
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
