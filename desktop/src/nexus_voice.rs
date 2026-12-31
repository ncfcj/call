//! A voz, a tela e a câmera pelo Nexus, a nossa mídia. A tela e a câmera ficam em [`crate::nexus_screen`]
//! (o decodificador) e no [`crate::camera`] (a captura); aqui chegam os quadros delas e o som da
//! tela, que entra na mistura em estéreo, com volume próprio.
//!
//! O que há entre o dispositivo de som e o Nexus (limpeza, Opus, filas e mistura) é o `call-voice`,
//! que o app Android também usa. O microfone e a saída daqui são do `cpal`, abertos a 48 kHz quando o
//! dispositivo deixa.

use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use api_client::{ApiClient, ApiError};
use call_voice::{Capture, Listener, Playback, RATE, SPEAKING_TICK, Sound};
use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use nexus_cliente::{
    Aviso, Banda, Cliente, Controlador, Espectador, Falante, Filmadora, Opcoes, Participante,
    ParticipanteId, TipoDePublicacao,
};
use proto::ChannelId;
use tokio::sync::mpsc::{
    UnboundedReceiver, UnboundedSender, WeakUnboundedSender, unbounded_channel,
};

use crate::{
    nexus_screen::Watcher,
    remote::{self, Asks, Bar, Grant, Guest, Host, News, OnAir},
    turn::Turn,
    voice::{BOARD_VOLUME_KEY, Event, MUSIC_VOLUME_KEY, Prefs, stream_volume_key},
};

/// O que o áudio, a tela, a câmera e a tarefa da sala dividem.
#[derive(Default)]
struct Shared {
    /// O microfone, a mistura e a referência do eco.
    sound: Arc<Sound>,
    /// Quem mais está na sala.
    people: Mutex<Vec<Participante>>,
    /// A tela que você assiste: decodifica e entrega os quadros.
    watcher: Mutex<Option<Watcher>>,
    /// A sua tela: a captura manda o próximo quadro como chave.
    keyframe: Arc<AtomicBool>,
    /// As câmeras dos outros: um decodificador por pessoa com a câmera ligada.
    cameras: Mutex<HashMap<ParticipanteId, Watcher>>,
    /// A sua câmera: a captura manda o próximo quadro como chave.
    camera_keyframe: Arc<AtomicBool>,
    /// Alguém controla o seu computador: a faixa, o atalho e quem mexe no mouse.
    host: Mutex<Option<Host>>,
    /// Você controla o computador de alguém.
    guest: Mutex<Option<Arc<Guest>>>,
}

/// Uma sala do Nexus aberta, com o microfone e a saída.
pub struct Room {
    /// Você (identidade e nome): o Nexus só lista os outros.
    me: (String, String),
    shared: Arc<Shared>,
    client: Mutex<Option<Cliente>>,
    /// Ao soltar, a thread do áudio fecha o microfone e a saída.
    audio: Mutex<Option<mpsc::Sender<()>>>,
    events: Mutex<Option<UnboundedReceiver<Event>>>,
    /// Para a faixa do controle avisar a janela. Fraco: os eventos acabam com a tarefa da sala.
    events_tx: WeakUnboundedSender<Event>,
    /// Avisa o [`Room::uplink`] quando a voz pode sair.
    uplink: tokio::sync::watch::Receiver<bool>,
    /// O número da última tela que tomou a vez ([`Turn`]).
    screen_turn: Arc<Mutex<u64>>,
    /// Muda a cada câmera ligada: a captura de uma câmera substituída não tira a nova do ar.
    camera_owner: AtomicU64,
}

impl Room {
    /// Os eventos da sala, uma vez só (a subscription pega).
    pub fn take_events(&self) -> Option<UnboundedReceiver<Event>> {
        self.events.lock().ok()?.take()
    }

    pub fn me(&self) -> (String, String) {
        self.me.clone()
    }

    pub fn people(&self) -> Vec<Participante> {
        self.shared.people.lock().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn set_mic(&self, open: bool) {
        self.shared.sound.mic_open.store(open, Ordering::Relaxed);
    }

    /// Aplica o deaf e o volume (pela chave do volume, 1.0 = original) de cada um: o da voz pela
    /// identidade, o do som da tela pela [`stream_volume_key`], o do quadro de áudios e o da música.
    pub fn set_gains(&self, deafened: bool, gain: impl Fn(&str) -> f64) {
        self.shared.sound.deafened.store(deafened, Ordering::Relaxed);
        let people = self.people();
        if let Ok(mut mixer) = self.shared.sound.mixer.lock() {
            for person in people {
                #[allow(clippy::cast_possible_truncation)] // de 0 a 2
                let voice = gain(&person.identidade) as f32;
                #[allow(clippy::cast_possible_truncation)]
                let screen = gain(&stream_volume_key(&person.identidade)) as f32;
                mixer.gains.insert(person.id, voice);
                mixer.screen_gains.insert(person.id, screen);
            }
            #[allow(clippy::cast_possible_truncation)]
            let board = gain(BOARD_VOLUME_KEY) as f32;
            mixer.board.gain = board;
            #[allow(clippy::cast_possible_truncation)]
            let music = gain(MUSIC_VOLUME_KEY) as f32;
            mixer.music.gain = music;
        }
    }

    /// A mistura desta sala, para a música entrar nela.
    pub fn sound(&self) -> Arc<Sound> {
        self.shared.sound.clone()
    }

    /// Toca um som do quadro de áudios só aqui, na mistura: assim ele entra na referência do eco, e a
    /// caixa de som não o devolve aos outros.
    pub fn play_sound(&self, samples: Arc<[f32]>) {
        if let Ok(mut mixer) = self.shared.sound.mixer.lock() {
            mixer.board.play(samples);
        }
    }

    /// O que a captura precisa para pôr a sua tela no ar (e, com `audio`, o som dela). A que já
    /// estiver no ar segue até a nova abrir, e trocar não republica.
    pub fn screen_link(self: &Arc<Self>, audio: bool) -> Option<crate::screen::NexusLink> {
        let (clock, budget) = {
            let client = self.client.lock().ok()?;
            let client = client.as_ref()?;
            (client.relogio(), client.banda())
        };
        let room = Arc::downgrade(self);
        Some(crate::screen::NexusLink {
            publish: Box::new(move || {
                let ended = room.clone();
                let room = room.upgrade()?;
                let end = move || {
                    if let Some(room) = ended.upgrade() {
                        room.with_client(Cliente::parar_tela);
                    }
                };
                let (projetor, turn) = Turn::take(&room.screen_turn, end, || {
                    Some(room.client.lock().ok()?.as_ref()?.publicar_tela(audio))
                });
                // A tela nova (ou a mesma, com outra janela) começa por um quadro-chave.
                room.shared.keyframe.store(true, Ordering::Relaxed);
                Some((projetor?, turn))
            }),
            clock,
            budget,
            keyframe: self.shared.keyframe.clone(),
        })
    }

    /// Assiste à tela de `identity` (ou para, com `None`): os quadros dela vão para o
    /// [`Tap`](crate::video::Tap) devolvido, e o som dela entra na mistura. Só ela é
    /// decodificada.
    pub fn watch(&self, identity: Option<&str>) -> Option<crate::video::Tap> {
        let who = identity.and_then(|identity| {
            self.people().into_iter().find(|p| p.identidade == identity).map(|p| p.id)
        });
        let mut watcher = self.shared.watcher.lock().ok()?;
        let before = watcher.as_ref().map(Watcher::who);
        if before != who {
            let client = self.client.lock().ok()?;
            let client = client.as_ref()?;
            if let Some(before) = before {
                client.assistir_tela(before, false);
            }
            *watcher = who.map(|who| {
                // Pede a tela ao Nexus, que começa por um quadro-chave.
                client.assistir_tela(who, true);
                Watcher::start(who, client.espectador(), client.relogio())
            });
            if let Ok(mut mixer) = self.shared.sound.mixer.lock() {
                mixer.keep_screen(who);
            }
        }
        watcher.as_ref().map(Watcher::tap)
    }

    /// O atraso da tela assistida, da captura até o desenho, em milissegundos.
    pub fn watched_latency_ms(&self) -> Option<u32> {
        self.shared.watcher.lock().ok()?.as_ref()?.latency_ms()
    }

    /// Publica a sua câmera e devolve o que a captura precisa. Ao parar, tira a câmera da sala, a
    /// não ser que outra já a tenha substituído.
    pub fn camera_link(self: &Arc<Self>) -> Option<crate::camera::NexusLink> {
        let (filmadora, budget): (Filmadora, Banda) = {
            let client = self.client.lock().ok()?;
            let client = client.as_ref()?;
            (client.publicar_camera(), client.banda())
        };
        let owner = self.camera_owner.fetch_add(1, Ordering::Relaxed) + 1;
        self.shared.camera_keyframe.store(true, Ordering::Relaxed);
        let room = Arc::downgrade(self);
        Some(crate::camera::NexusLink {
            filmadora,
            budget,
            keyframe: self.shared.camera_keyframe.clone(),
            on_end: Box::new(move || {
                if let Some(room) = room.upgrade()
                    && room.camera_owner.load(Ordering::Relaxed) == owner
                    && let Ok(client) = room.client.lock()
                    && let Some(client) = client.as_ref()
                {
                    client.parar_camera();
                }
            }),
        })
    }

    /// As câmeras dos outros, para os blocos: a identidade, o número da pessoa (muda se ela sair
    /// e voltar) e de onde descem os quadros. Liga um decodificador para cada câmera nova e
    /// solta os das que desligaram.
    pub fn cameras(&self) -> Vec<(String, u64, crate::video::Tap)> {
        let on: Vec<(ParticipanteId, String)> = self
            .people()
            .into_iter()
            .filter(|p| p.publicacoes.iter().any(|x| x.tipo == TipoDePublicacao::Camera))
            .map(|p| (p.id, p.identidade))
            .collect();
        let Ok(mut watchers) = self.shared.cameras.lock() else { return Vec::new() };
        watchers.retain(|id, _| on.iter().any(|(who, _)| who == id));
        let mut list = Vec::with_capacity(on.len());
        for (id, identity) in on {
            let watcher = match watchers.entry(id) {
                Entry::Occupied(watcher) => watcher.into_mut(),
                Entry::Vacant(slot) => {
                    let Some(espectador) = self.espectador() else { continue };
                    slot.insert(Watcher::start_camera(id, espectador))
                }
            };
            list.push((identity, id.0, watcher.tap()));
        }
        list
    }

    /// Diz à sala se a sua tela no ar pode ser controlada.
    pub fn set_controllable(&self, on: bool) {
        self.with_client(|c| c.controle_disponivel(on));
    }

    pub fn ask_control(&self, host: ParticipanteId) {
        self.with_client(|c| c.pedir_controle(host));
    }

    /// Deixa de controlar o computador de `host`, ou desiste do pedido.
    pub fn release_control(&self, host: ParticipanteId) {
        self.shared.guest.lock().ok().and_then(|mut g| g.take());
        self.with_client(|c| c.largar_controle(host));
    }

    pub fn offer_control(&self, guest: ParticipanteId) {
        self.with_client(|c| c.oferecer_controle(guest));
    }

    pub fn refuse_control(&self, guest: ParticipanteId) {
        self.with_client(|c| c.responder_controle(guest, false));
    }

    /// Deixa `guest` controlar o `monitor` compartilhado. O corte abre antes de a permissão
    /// sair: se ele falhar, o pedido é recusado. Espera a faixa abrir: não chame na thread da
    /// janela.
    pub fn allow_control(self: &Arc<Self>, grant: &Grant) -> Result<(), String> {
        let guest = grant.guest;
        let on_release = {
            let room = Arc::downgrade(self);
            let grant = Grant { admin: true, ..grant.clone() };
            move || {
                let (room, grant) = (room.clone(), grant.clone());
                // A confirmação do Windows espera a pessoa, e quem chama é a faixa.
                std::thread::spawn(move || {
                    if let Some(room) = room.upgrade() {
                        room.release_admin(&grant);
                    }
                });
            }
        };
        let asks = Asks { release: Some(Box::new(on_release)), ..self.asks() };
        match Host::grant(grant, asks) {
            Ok(host) => {
                if let Ok(mut slot) = self.shared.host.lock() {
                    *slot = Some(host);
                }
                self.with_client(|c| c.responder_controle(guest, true));
                Ok(())
            }
            Err(err) => {
                self.refuse_control(guest);
                Err(err)
            }
        }
    }

    /// A barra de quem transmite, enquanto ninguém controla.
    pub fn bar(&self, on_air: OnAir) -> Bar {
        Bar::open(on_air, self.changes())
    }

    /// Leva ao app o que a pessoa muda na transmissão pela faixa.
    fn changes(&self) -> impl Fn(remote::Change) + Send + 'static {
        let events = self.events_tx.clone();
        move |change| {
            if let Some(events) = events.upgrade() {
                let _ = events.send(Event::Change(change));
            }
        }
    }

    /// O que a faixa pede: o corte, também pelo atalho, e as mudanças na transmissão.
    fn asks(self: &Arc<Self>) -> Asks {
        let room = Arc::downgrade(self);
        Asks {
            cut: Box::new(move || {
                if let Some(room) = room.upgrade() {
                    room.take_back();
                }
            }),
            change: Box::new(self.changes()),
            release: None,
        }
    }

    /// A transmissão mudou de qualidade ou de tela: com alguém no controle, ele vai junto. `false`
    /// se ninguém controla.
    pub fn show_on_air(&self, on_air: OnAir) -> bool {
        let Ok(host) = self.shared.host.lock() else { return false };
        host.as_ref().inspect(|host| host.show_on_air(on_air)).is_some()
    }

    /// A pessoa clicou em Liberar: inclui os programas de administrador no controle que já está
    /// em andamento. Se ela não confirmar, ele segue como estava.
    fn release_admin(self: &Arc<Self>, grant: &Grant) {
        // O que está no ar pode ter mudado desde a permissão.
        let on_air = self.shared.host.lock().ok().and_then(|h| Some(h.as_ref()?.on_air()));
        let Some(on_air) = on_air else { return };
        let ready = || self.shared.close_host(grant.guest);
        let released = Host::release(&Grant { on_air, ..grant.clone() }, ready, self.asks());
        let Ok(mut slot) = self.shared.host.lock() else { return };
        // Sem o de antes, o controle acabou enquanto isso: o novo, se abriu, fecha aqui.
        let Some(host) = slot.as_mut().filter(|h| h.guest == grant.guest) else { return };
        match released {
            Ok(new) if host.closed() => {
                // E de novo, enquanto a confirmação do Windows esperava.
                new.show_on_air(host.on_air());
                *host = new;
            }
            Ok(_) => {}
            Err(err) => {
                log::warn!("controle remoto: as janelas de administrador seguem de fora ({err})");
                if host.closed() {
                    drop(slot);
                    self.take_back();
                } else {
                    host.not_released();
                }
            }
        }
    }

    /// Tira o controle do seu computador de quem o tiver.
    pub fn take_back(&self) {
        self.shared.end_host(None);
        self.with_client(Cliente::retomar_controle);
    }

    /// O pedido de `guest` acabou enquanto a faixa abria: fecha a faixa.
    pub fn forget_guest(&self, guest: ParticipanteId) {
        self.shared.end_host(Some(guest));
    }

    /// Quem leva o seu mouse ao computador que você controla.
    pub fn guest(&self) -> Option<Arc<Guest>> {
        self.shared.guest.lock().ok()?.clone()
    }

    fn with_client(&self, act: impl FnOnce(&Cliente)) {
        if let Ok(client) = self.client.lock()
            && let Some(client) = client.as_ref()
        {
            act(client);
        }
    }

    fn espectador(&self) -> Option<Espectador> {
        Some(self.client.lock().ok()?.as_ref()?.espectador())
    }

    /// Espera a voz poder sair, até 15 s.
    pub async fn uplink(&self) -> bool {
        let mut rx = self.uplink.clone();
        tokio::time::timeout(Duration::from_secs(15), rx.wait_for(|ok| *ok))
            .await
            .is_ok_and(|r| r.is_ok())
    }

    /// Troca o microfone e a saída no meio da chamada: fecha os de agora e abre os escolhidos.
    pub fn set_devices(&self, prefs: &Prefs) {
        let Ok(mut audio) = self.audio.lock() else { return };
        let Some(falante) = self.client.lock().ok().and_then(|c| c.as_ref().map(Cliente::falante))
        else {
            return;
        };
        audio.take();
        match start_audio(prefs, self.shared.sound.clone(), falante) {
            Ok(stop) => *audio = Some(stop),
            Err(err) => log::error!("voz nova: o áudio escolhido não abriu ({err})"),
        }
    }

    pub async fn close(&self) {
        self.shared.end_control();
        self.audio.lock().ok().and_then(|mut a| a.take());
        let client = self.client.lock().ok().and_then(|mut c| c.take());
        if let Some(client) = client {
            client.sair().await;
        }
    }
}

impl Shared {
    /// Ninguém mais mexe no seu mouse (ou só `guest` deixa de mexer), e a faixa fecha.
    fn end_host(&self, guest: Option<ParticipanteId>) {
        let ended = self
            .host
            .lock()
            .ok()
            .and_then(|mut host| host.take_if(|h| guest.is_none_or(|g| h.guest == g)));
        drop(ended);
    }

    /// Fecha a faixa de `guest` para outra tomar o lugar dela. O lugar fica guardado: se o
    /// controle acabar no meio, quem o esvazia é o [`end_host`](Self::end_host).
    fn close_host(&self, guest: ParticipanteId) -> Result<(), String> {
        let mut slot = self.host.lock().map_err(|err| err.to_string())?;
        let host = slot.as_mut().filter(|h| h.guest == guest && !h.closed());
        host.ok_or("o controle já tinha acabado")?.close();
        Ok(())
    }

    /// Os dois lados do controle acabam: a sala fechou.
    fn end_control(&self) {
        self.end_host(None);
        self.guest.lock().ok().and_then(|mut g| g.take());
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.shared.end_control();
        call_voice::reset_mic_level();
    }
}

/// Pede o token do Nexus, entra na sala e abre o microfone e a saída.
pub async fn connect(
    api: ApiClient,
    channel: ChannelId,
    mic_open: bool,
    prefs: Prefs,
    identity: String,
    name: String,
) -> Result<Room, String> {
    let token = api.nexus_token(channel).await.map_err(|err| refusal(&err))?;
    log::info!("voz nova: entrando na sala em {}", token.url);
    let options = Opcoes {
        url: token.url,
        token: token.token,
        publicar: true,
        recebe_tela: true,
        recebe_camera: true,
        // Só a tela que você assiste desce: o [`Room::watch`] avisa o Nexus de qual é.
        escolhe_telas: true,
        escolhe_cameras: false,
        controle: true,
    };
    let (client, avisos) = tokio::time::timeout(Duration::from_secs(20), Cliente::entrar(options))
        .await
        .map_err(|_| UNREACHABLE.to_owned())?
        .map_err(|err| {
            log::warn!("voz nova: não entrei na sala ({err})");
            UNREACHABLE.to_owned()
        })?;
    let shared = Arc::new(Shared::default());
    shared.sound.mic_open.store(mic_open, Ordering::Relaxed);
    let audio = start_audio(&prefs, shared.sound.clone(), client.falante())?;
    let (events_tx, events) = unbounded_channel();
    let (uplink_tx, uplink) = tokio::sync::watch::channel(false);
    let weak_events = events_tx.downgrade();
    let controlador = client.controlador();
    tokio::spawn(run(identity.clone(), avisos, shared.clone(), events_tx, uplink_tx, controlador));
    log::info!("voz nova: na sala");
    Ok(Room {
        me: (identity, name),
        shared,
        client: Mutex::new(Some(client)),
        audio: Mutex::new(Some(audio)),
        events: Mutex::new(Some(events)),
        events_tx: weak_events,
        uplink,
        screen_turn: Arc::default(),
        camera_owner: AtomicU64::new(0),
    })
}

/// O que dizer quando o servidor de voz não atende; o detalhe técnico vai para o log.
const UNREACHABLE: &str =
    "o servidor de voz não respondeu. Confira sua internet e tente de novo em instantes.";

/// Por que o servidor não deu o token: o motivo que ele escreveu para a pessoa (ex.: timeout) ou,
/// se nem respondeu direito, o que fazer.
fn refusal(err: &ApiError) -> String {
    match err {
        ApiError::Api { .. } => err.to_string(),
        ApiError::Network(_) | ApiError::Status(_) => {
            log::warn!("voz nova: não recebi o token da sala ({err})");
            UNREACHABLE.to_owned()
        }
    }
}

/// Você passou a controlar `host`: o mouse sai por `controlador`, no ritmo do [`Guest::tick`].
fn start_guest(host: ParticipanteId, controlador: Controlador) -> Arc<Guest> {
    let guest = Arc::new(Guest::new(host, Box::new(move |acao| controlador.agir(acao))));
    let weak = Arc::downgrade(&guest);
    // Abrir o gancho espera a thread dele: fora da tarefa da sala, que leva a voz.
    let keys = guest.clone();
    tokio::task::spawn_blocking(move || keys.listen_keys());
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(remote::MOVE_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let Some(guest) = weak.upgrade() else { break };
            guest.tick(Instant::now());
        }
    });
    guest
}

/// A tarefa da sala: quem entra e sai, a voz que chega e quem está falando.
async fn run(
    identity: String,
    mut avisos: UnboundedReceiver<Aviso>,
    shared: Arc<Shared>,
    events: UnboundedSender<Event>,
    uplink: tokio::sync::watch::Sender<bool>,
    controlador: Controlador,
) {
    let mut me = ParticipanteId(0);
    let sound = shared.sound.clone();
    let mut listener = Listener::default();
    let mut speaking: HashSet<String> = HashSet::new();
    let mut tick = tokio::time::interval(SPEAKING_TICK);
    loop {
        let aviso = tokio::select! {
            aviso = avisos.recv() => aviso,
            _ = tick.tick() => {
                let next = match shared.people.lock() {
                    Ok(people) => listener.speaking(&sound, &identity, &people, Instant::now()),
                    Err(_) => HashSet::new(),
                };
                if next != speaking {
                    speaking = next;
                    let _ = events.send(Event::Speakers(speaking.iter().cloned().collect()));
                }
                continue;
            }
        };
        let Some(aviso) = aviso else { break };
        match aviso {
            Aviso::BemVindo { voce, participantes } => {
                me = voce;
                if let Ok(mut people) = shared.people.lock() {
                    *people = participantes;
                }
                let _ = events.send(Event::Changed);
            }
            Aviso::Entrou(person) => {
                if let Ok(mut people) = shared.people.lock() {
                    people.retain(|p| p.id != person.id);
                    people.push(person);
                }
                let _ = events.send(Event::Changed);
            }
            Aviso::Saiu(id) => {
                if let Ok(mut people) = shared.people.lock() {
                    people.retain(|p| p.id != id);
                }
                if let Ok(mut cameras) = shared.cameras.lock() {
                    cameras.remove(&id);
                }
                listener.left(&sound, id);
                let _ = events.send(Event::Changed);
            }
            Aviso::Conectado => log::info!("voz nova: mídia conectada"),
            Aviso::PodeFalar => {
                log::info!("voz nova: envio da voz aberto");
                sound.can_speak.store(true, Ordering::Relaxed);
                let _ = uplink.send(true);
            }
            Aviso::Voz { de, tempo, dados } => listener.voice(&sound, de, tempo, &dados),
            Aviso::Publicou { de, publicacao } => {
                if let Ok(mut people) = shared.people.lock()
                    && let Some(person) = people.iter_mut().find(|p| p.id == de)
                {
                    person.publicacoes.retain(|p| p.id != publicacao.id);
                    person.publicacoes.push(publicacao);
                }
                let _ = events.send(Event::Changed);
            }
            Aviso::DeixouDePublicar { de, publicacao } => {
                if let Ok(mut people) = shared.people.lock()
                    && let Some(person) = people.iter_mut().find(|p| p.id == de)
                {
                    person.publicacoes.retain(|p| p.id != publicacao);
                }
                listener.screen_ended(de);
                let _ = events.send(Event::Changed);
            }
            Aviso::PodeMostrarTela => {
                shared.keyframe.store(true, Ordering::Relaxed);
                let _ = events.send(Event::Control(News::ScreenUp));
            }
            Aviso::PedidoDeQuadroChave => shared.keyframe.store(true, Ordering::Relaxed),
            Aviso::ControleDisponivel { de, disponivel } => {
                let _ = events.send(Event::Control(News::Available(de, disponivel)));
            }
            Aviso::PedidoDeControle { convidado } => {
                let _ = events.send(Event::Control(News::Request(convidado)));
            }
            Aviso::ControleOferecido { host } => {
                let _ = events.send(Event::Control(News::Offer(host)));
            }
            Aviso::ControleLiberado { host, convidado } => {
                let news = if host == me {
                    News::Controlled(convidado)
                } else {
                    if let Ok(mut guest) = shared.guest.lock() {
                        *guest = Some(start_guest(host, controlador.clone()));
                    }
                    News::Controlling(host)
                };
                let _ = events.send(Event::Control(news));
            }
            Aviso::ControleEncerrado { host, convidado, motivo } => {
                let news = if host == me {
                    shared.end_host(Some(convidado));
                    News::HostEnded(convidado, motivo)
                } else {
                    if let Ok(mut guest) = shared.guest.lock() {
                        guest.take_if(|g| g.host == host);
                    }
                    News::GuestEnded(host, motivo)
                };
                let _ = events.send(Event::Control(news));
            }
            // Direto para a thread do mouse, sem passar pela janela do app.
            Aviso::Acao { de, acao } => {
                if let Ok(host) = shared.host.lock()
                    && let Some(host) = host.as_ref().filter(|h| h.guest == de)
                {
                    host.act(acao);
                }
            }
            Aviso::PodeTocarSomDaTela => log::info!("tela nova: envio do som aberto"),
            Aviso::PodeMostrarCamera | Aviso::PedidoDeQuadroChaveDaCamera => {
                shared.camera_keyframe.store(true, Ordering::Relaxed);
            }
            Aviso::Camera { de, dados, .. } => {
                if let Ok(cameras) = shared.cameras.lock()
                    && let Some(watcher) = cameras.get(&de)
                {
                    watcher.push(dados, Instant::now());
                }
            }
            Aviso::Tela { de, dados, chegou, .. } => {
                if let Ok(watcher) = shared.watcher.lock()
                    && let Some(watcher) = watcher.as_ref().filter(|w| w.who() == de)
                {
                    watcher.push(dados, chegou);
                }
            }
            Aviso::SomDaTela { de, tempo, dados } => {
                let watched =
                    shared.watcher.lock().is_ok_and(|w| w.as_ref().is_some_and(|w| w.who() == de));
                if watched {
                    listener.screen(&sound, de, tempo, &dados);
                }
            }
            Aviso::Removido(reason) => {
                log::warn!("voz nova: o servidor tirou você da sala ({reason})");
                shared.end_control();
                let _ = events.send(Event::Removed(reason));
                return;
            }
            Aviso::Caiu(reason) => {
                log::warn!("voz nova: a sala fechou ({reason})");
                break;
            }
        }
    }
    shared.end_control();
    let _ = events.send(Event::Disconnected);
}

/// Abre o microfone, a saída e o codificador numa thread própria (as streams do `cpal` vivem
/// nela). Soltar o `Sender` fecha tudo.
fn start_audio(
    prefs: &Prefs,
    sound: Arc<Sound>,
    falante: Falante,
) -> Result<mpsc::Sender<()>, String> {
    let (stop, stopped) = mpsc::channel::<()>();
    let (ready, started) = mpsc::channel::<Result<(), String>>();
    let (input, output) = (prefs.input.clone(), prefs.output.clone());
    std::thread::spawn(move || {
        let (frames_tx, frames) = mpsc::channel::<Vec<f32>>();
        match open(input.as_deref(), output.as_deref(), sound, frames_tx) {
            Ok(streams) => {
                let _ = ready.send(Ok(()));
                let encoder = std::thread::spawn(move || {
                    call_voice::encode(&frames, |packet, len| falante.falar_trecho(packet, len));
                });
                let _ = stopped.recv();
                drop(streams);
                let _ = encoder.join();
            }
            Err(err) => {
                let _ = ready.send(Err(err));
            }
        }
    });
    started.recv().map_err(|_| "o áudio não abriu".to_owned())??;
    Ok(stop)
}

/// O dispositivo salvo pelo id do Windows (o da lista de Voz); sumiu ou `None`, o padrão.
fn find(host: &cpal::Host, id: Option<&str>, input: bool) -> Option<cpal::Device> {
    let saved = id.and_then(|id| {
        let mut devices =
            if input { host.input_devices().ok()? } else { host.output_devices().ok()? };
        devices.find(|d| d.id().is_ok_and(|d| d.id() == id))
    });
    if id.is_some() && saved.is_none() {
        log::warn!("voz nova: o dispositivo salvo sumiu; fica o padrão do sistema");
    }
    saved.or_else(|| if input { host.default_input_device() } else { host.default_output_device() })
}

/// A configuração do dispositivo a 48 kHz, quando ele deixa (sem troca de taxa nenhuma); senão,
/// a padrão.
fn config_48k(device: &cpal::Device, input: bool) -> Result<cpal::SupportedStreamConfig, String> {
    let default =
        if input { device.default_input_config() } else { device.default_output_config() }
            .map_err(|e| e.to_string())?;
    if default.sample_rate() == RATE {
        return Ok(default);
    }
    let ranges: Vec<_> = if input {
        device.supported_input_configs().map(Iterator::collect)
    } else {
        device.supported_output_configs().map(Iterator::collect)
    }
    .unwrap_or_default();
    Ok(ranges
        .into_iter()
        .filter(|r| {
            r.channels() == default.channels()
                && r.min_sample_rate() <= RATE
                && RATE <= r.max_sample_rate()
        })
        .max_by_key(|r| r.sample_format() == SampleFormat::F32)
        .map_or(default, |r| r.with_sample_rate(RATE)))
}

fn open(
    input: Option<&str>,
    output: Option<&str>,
    sound: Arc<Sound>,
    frames: mpsc::Sender<Vec<f32>>,
) -> Result<(cpal::Stream, cpal::Stream), String> {
    let host = cpal::default_host();
    let mic = find(&host, input, true).ok_or("nenhum microfone")?;
    let out = find(&host, output, false).ok_or("nenhuma saída")?;
    let mic_config = config_48k(&mic, true)?;
    let out_config = config_48k(&out, false)?;
    let channels = usize::from(mic_config.channels());
    let capture = Capture::new(channels, mic_config.sample_rate(), true, sound.clone(), frames)?;
    let input = match mic_config.sample_format() {
        SampleFormat::F32 => input_stream::<f32>(&mic, &mic_config.config(), capture),
        SampleFormat::I16 => input_stream::<i16>(&mic, &mic_config.config(), capture),
        SampleFormat::I32 => input_stream::<i32>(&mic, &mic_config.config(), capture),
        other => return Err(format!("formato do microfone sem suporte ({other})")),
    }?;
    let channels = usize::from(out_config.channels());
    let playback = Playback::new(channels, out_config.sample_rate(), sound)?;
    let output = match out_config.sample_format() {
        SampleFormat::F32 => output_stream::<f32>(&out, &out_config.config(), playback),
        SampleFormat::I16 => output_stream::<i16>(&out, &out_config.config(), playback),
        SampleFormat::I32 => output_stream::<i32>(&out, &out_config.config(), playback),
        other => return Err(format!("formato da saída sem suporte ({other})")),
    }?;
    input.play().map_err(|e| e.to_string())?;
    output.play().map_err(|e| e.to_string())?;
    log::info!(
        "voz nova: microfone {} Hz x{}, saída {} Hz x{}",
        mic_config.sample_rate(),
        mic_config.channels(),
        out_config.sample_rate(),
        out_config.channels()
    );
    Ok((input, output))
}

fn input_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut capture: Capture,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            *config,
            move |data: &[T], _: &_| {
                let data: Vec<f32> = data.iter().map(|&s| f32::from_sample_(s)).collect();
                capture.push(&data);
            },
            |err| log::warn!("voz nova: microfone: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

fn output_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut playback: Playback,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &_| playback.fill(data, T::from_sample_),
            |err| log::warn!("voz nova: saída: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::{ErrorCode, ErrorResponse};

    #[test]
    fn a_recusa_mostra_o_motivo_do_servidor_e_esconde_a_falha_tecnica() {
        let message = "você está de timeout até 28/05/2026 20:26 (UTC)";
        let body = ErrorResponse { code: ErrorCode::Forbidden, message: message.into() };
        assert_eq!(refusal(&ApiError::Api { status: 403, body }), message);
        assert_eq!(refusal(&ApiError::Status(502)), UNREACHABLE);
    }
}
