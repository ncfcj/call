//! A voz, a tela e a câmera pelo Nexus, a nossa mídia. A tela e a câmera ficam em [`crate::nexus_screen`]
//! (o decodificador) e no [`crate::camera`] (a captura); aqui chegam os quadros delas e o som da
//! tela, que entra na mistura em estéreo, com volume próprio. O microfone passa pelo cancelamento de eco e de ruído de
//! [`crate::mic_cleaner`], com a mistura tocada como referência do eco.
//!
//! A voz vai em Opus CELT em banda cheia (até 20 kHz) a 128 kbps, e cada pacote leva também uma
//! cópia do quadro anterior (CELT a 64 kbps): um pacote perdido sai do seguinte. No total,
//! ~192 kbps por pessoa falando. Quem recebe também toca o formato das versões anteriores (o
//! híbrido com a cópia em SILK, de ~47 kbps, e o Opus puro).
//!
//! O microfone e a saída são do `cpal` (abertos a 48 kHz quando o dispositivo deixa), o Opus é o
//! `ruopus`, a troca de taxa é o `rubato` (FFT) e a sala é o `nexus-cliente`:
//! - captura: mono, em 48 kHz, em quadros do tamanho do pacote; a porta do limiar e o mute
//!   decidem o que passa; uma thread codifica e manda;
//! - recepção: cada pessoa tem a sua fila (60 ms antes de começar a tocar); a saída soma as
//!   filas, com o volume de cada um, e converte para a taxa do dispositivo.

use std::{
    collections::{HashMap, HashSet, VecDeque, hash_map::Entry},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI16, AtomicI32, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use api_client::ApiClient;
use audioadapter_buffers::direct::InterleavedSlice;
use call_core::{Gate, level_db};
use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use nexus_cliente::{
    Aviso, Banda, Cliente, Controlador, Espectador, Falante, Filmadora, Opcoes, Participante,
    ParticipanteId, Projetor, Relogio, TipoDePublicacao,
};
use proto::ChannelId;
use rubato::{Fft, FixedSync, Resampler as _};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::{
    mic_cleaner::{Cleaner, FarEnd},
    nexus_screen::Watcher,
    remote::{self, Grant, Guest, Host, News},
    voice::{Event, Prefs, stream_volume_key},
};

/// A taxa da voz e da mistura.
const RATE: u32 = 48_000;
/// 20 ms a 48 kHz: o pacote do Opus.
const FRAME: usize = 960;
/// O começo do pacote com redundância: `RED_MAGIC`, o tamanho da cópia do quadro anterior (u16
/// LE), a cópia e o quadro atual. O nosso Opus é mono, e um pacote Opus mono nunca começa com
/// 0xFF (o bit de estéreo do primeiro byte é o 0x04), então não há como confundir.
pub const RED_MAGIC: [u8; 2] = [0xFF, 0x52];
/// A taxa do quadro principal: Opus CELT em banda cheia (até 20 kHz), 320 bytes a cada 20 ms.
const MAIN_BITRATE: u32 = 128_000;
/// A taxa da cópia do quadro anterior: CELT em banda cheia, 160 bytes.
const BACKUP_BITRATE: u32 = 64_000;
/// O pacote inteiro nunca passa disso: 484 bytes a cada 20 ms, ~194 kbps.
///
/// Medido em 16/12 com fala (a do PESQ, 9 s) e PESQ-WB (de 1 a 4,64), perda aleatória:
///
/// | combinação                   | kbps | sem perda | 5%   | 10%  | 20%  |
/// |------------------------------|------|-----------|------|------|------|
/// | 32 híbrido + 16 SILK (antes) | 48   | 4,07      | 3,89 | 3,51 | 3,21 |
/// | 128 CELT, sem cópia          | 128  | 4,58      | 2,70 | 2,17 | 1,47 |
/// | 128 CELT + 64 híbrido        | 193  | 4,58      | 2,74 | 2,22 | 1,52 |
/// | **128 CELT + 64 CELT**       | 192  | 4,58      | 4,21 | 3,78 | 3,28 |
/// | 144 CELT + 48 CELT           | 192  | 4,57      | 4,20 | 3,74 | 3,20 |
/// | 96 CELT + 96 CELT            | 192  | 4,53      | 4,15 | 3,77 | 3,28 |
///
/// A cópia em SILK ou híbrido não serve depois de um CELT: o decodificador troca de modo no meio
/// e o quadro recuperado sai ruim. O PESQ-WB só olha até 8 kHz; acima disso, só o CELT em banda
/// cheia guarda os agudos.
const MAX_PACKET: usize = 4 + bytes(MAIN_BITRATE) + bytes(BACKUP_BITRATE);
/// Até quantos quadros perdidos seguidos inventar (a ocultação do Opus); mais que isso, silêncio.
const MAX_CONCEAL: u64 = 5;
/// Quanto juntar de alguém antes de começar a tocar: segura a variação de chegada da rede.
const PREFILL: usize = FRAME * 3;
/// Mais que isso na fila de alguém, o mais velho sai (a voz atrasou demais).
const MAX_QUEUE: usize = FRAME * 15;
/// Acima disso, a pessoa está falando (o anel verde).
const SPEAKING_DB: f32 = -45.0;
/// Quanto tempo depois do último trecho alto a pessoa ainda conta como falando.
const SPEAKING_HOLD: Duration = Duration::from_millis(400);
/// De quanto em quanto tempo rever quem está falando: o anel acende junto com a voz.
const SPEAKING_TICK: Duration = Duration::from_millis(50);

/// O limiar da porta do microfone em dB (pelo `voice::set_input_mode`).
static THRESHOLD_DB: AtomicI16 = AtomicI16::new(i16::MIN);
/// O nível do microfone na chamada, em centésimos de dBFS, para o medidor.
static LEVEL: AtomicI32 = AtomicI32::new(-10_000);
pub fn set_threshold_db(db: i16) {
    THRESHOLD_DB.store(db, Ordering::Relaxed);
}

pub fn mic_level_db() -> f32 {
    #[allow(clippy::cast_precision_loss)] // de -10000 a 0
    let level = LEVEL.load(Ordering::Relaxed) as f32 / 100.0;
    level
}

/// O que a captura, a saída e a tarefa da sala dividem.
#[derive(Default)]
struct Shared {
    mic_open: AtomicBool,
    /// A sua voz saiu alta desde a última olhada da tarefa da sala: o seu anel verde.
    my_voice: AtomicBool,
    /// A sala já aceita a voz (o Nexus abriu a faixa): antes disso, nada é codificado.
    can_speak: AtomicBool,
    deafened: AtomicBool,
    /// Quem mais está na sala.
    people: Mutex<Vec<Participante>>,
    mixer: Mutex<Mixer>,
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
    /// O que sai na caixa de som, para o cancelamento de eco.
    far: FarEnd,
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
    /// Avisa o [`Room::uplink`] quando a voz pode sair.
    uplink: tokio::sync::watch::Receiver<bool>,
    /// Muda a cada tela começada: a captura de uma tela substituída não tira a nova do ar.
    screen_owner: AtomicU64,
    /// O mesmo para a câmera.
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
        self.shared.mic_open.store(open, Ordering::Relaxed);
    }

    /// Aplica o deaf e o volume (pela chave do volume, 1.0 = original) de cada um: o da voz pela
    /// identidade e o do som da tela pela [`stream_volume_key`].
    pub fn set_gains(&self, deafened: bool, gain: impl Fn(&str) -> f64) {
        self.shared.deafened.store(deafened, Ordering::Relaxed);
        let people = self.people();
        if let Ok(mut mixer) = self.shared.mixer.lock() {
            for person in people {
                #[allow(clippy::cast_possible_truncation)] // de 0 a 2
                let voice = gain(&person.identidade) as f32;
                #[allow(clippy::cast_possible_truncation)]
                let screen = gain(&stream_volume_key(&person.identidade)) as f32;
                mixer.gains.insert(person.id, voice);
                mixer.screen_gains.insert(person.id, screen);
            }
        }
    }

    /// Publica a sua tela (e, com `audio`, o som dela) e devolve o que a captura precisa. Ao
    /// parar, tira a tela da sala, a não ser que outra já a tenha substituído.
    pub fn screen_link(self: &Arc<Self>, audio: bool) -> Option<crate::screen::NexusLink> {
        let (projetor, clock, budget, owner) = self.publish_screen(audio)?;
        let room = Arc::downgrade(self);
        Some(crate::screen::NexusLink {
            projetor,
            clock,
            budget,
            keyframe: self.shared.keyframe.clone(),
            on_end: Box::new(move || {
                if let Some(room) = room.upgrade() {
                    room.unpublish_screen(owner);
                }
            }),
        })
    }

    /// Começa a publicar a sua tela (e, com `audio`, o som dela), ou passa a ser dona da que já
    /// está no ar (trocar de janela não republica). O [`Projetor`] manda os quadros; o número
    /// é o da dona, para o [`unpublish_screen`](Self::unpublish_screen).
    fn publish_screen(&self, audio: bool) -> Option<(Projetor, Relogio, Banda, u64)> {
        let client = self.client.lock().ok()?;
        let client = client.as_ref()?;
        let (projetor, clock, budget) =
            (client.publicar_tela(audio), client.relogio(), client.banda());
        let owner = self.screen_owner.fetch_add(1, Ordering::Relaxed) + 1;
        // A tela nova (ou a mesma, com outra janela) começa por um quadro-chave.
        self.shared.keyframe.store(true, Ordering::Relaxed);
        Some((projetor, clock, budget, owner))
    }

    /// Para de publicar a sua tela e o som dela, se `owner` ainda é a dona.
    fn unpublish_screen(&self, owner: u64) {
        if self.screen_owner.load(Ordering::Relaxed) != owner {
            return;
        }
        if let Ok(client) = self.client.lock()
            && let Some(client) = client.as_ref()
        {
            client.parar_tela();
        }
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
            if let Ok(mut mixer) = self.shared.mixer.lock() {
                mixer.screen.retain(|id, _| Some(*id) == who);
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
        let room = Arc::downgrade(self);
        let on_cut = move || {
            if let Some(room) = room.upgrade() {
                room.take_back();
            }
        };
        match Host::grant(grant, on_cut) {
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
        match start_audio(prefs, self.shared.clone(), falante) {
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

    /// Os dois lados do controle acabam: a sala fechou.
    fn end_control(&self) {
        self.end_host(None);
        self.guest.lock().ok().and_then(|mut g| g.take());
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.shared.end_control();
        LEVEL.store(-10_000, Ordering::Relaxed);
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
    let token = api.nexus_token(channel).await.map_err(|err| err.to_string())?;
    log::info!("voz nova: entrando na sala em {}", token.url);
    let options = Opcoes {
        url: token.url,
        token: token.token,
        publicar: true,
        recebe_tela: true,
        recebe_camera: true,
        // Só a tela que você assiste desce: o [`Room::watch`] avisa o Nexus de qual é.
        escolhe_telas: true,
        controle: true,
    };
    let (client, avisos) = tokio::time::timeout(Duration::from_secs(20), Cliente::entrar(options))
        .await
        .map_err(|_| "o servidor de voz não respondeu".to_owned())?
        .map_err(|err| err.to_string())?;
    let shared = Arc::new(Shared::default());
    shared.mic_open.store(mic_open, Ordering::Relaxed);
    let audio = start_audio(&prefs, shared.clone(), client.falante())?;
    let (events_tx, events) = unbounded_channel();
    let (uplink_tx, uplink) = tokio::sync::watch::channel(false);
    let controlador = client.controlador();
    tokio::spawn(run(identity.clone(), avisos, shared.clone(), events_tx, uplink_tx, controlador));
    log::info!("voz nova: na sala");
    Ok(Room {
        me: (identity, name),
        shared,
        client: Mutex::new(Some(client)),
        audio: Mutex::new(Some(audio)),
        events: Mutex::new(Some(events)),
        uplink,
        screen_owner: AtomicU64::new(0),
        camera_owner: AtomicU64::new(0),
    })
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
    let mut incoming: HashMap<ParticipanteId, Incoming> = HashMap::new();
    let mut screen_sound: HashMap<ParticipanteId, Incoming> = HashMap::new();
    let mut loud: HashMap<ParticipanteId, Instant> = HashMap::new();
    let mut my_loud: Option<Instant> = None;
    let mut speaking: HashSet<String> = HashSet::new();
    let mut tick = tokio::time::interval(SPEAKING_TICK);
    loop {
        let aviso = tokio::select! {
            aviso = avisos.recv() => aviso,
            _ = tick.tick() => {
                let now = Instant::now();
                if shared.my_voice.swap(false, Ordering::Relaxed) {
                    my_loud = Some(now);
                }
                let next = match shared.people.lock() {
                    Ok(people) => who_speaks((&identity, my_loud), &people, &loud, now),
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
                if let Ok(mut mixer) = shared.mixer.lock() {
                    mixer.queues.remove(&id);
                    mixer.screen.remove(&id);
                }
                if let Ok(mut cameras) = shared.cameras.lock() {
                    cameras.remove(&id);
                }
                incoming.remove(&id);
                screen_sound.remove(&id);
                loud.remove(&id);
                let _ = events.send(Event::Changed);
            }
            Aviso::Conectado => log::info!("voz nova: mídia conectada"),
            Aviso::PodeFalar => {
                log::info!("voz nova: envio da voz aberto");
                shared.can_speak.store(true, Ordering::Relaxed);
                let _ = uplink.send(true);
            }
            Aviso::Voz { de, tempo, dados } => {
                let samples = incoming.entry(de).or_default().receive(tempo, &dados);
                if samples.is_empty() {
                    continue;
                }
                if level_db(&samples) > SPEAKING_DB {
                    loud.insert(de, Instant::now());
                }
                if let Ok(mut mixer) = shared.mixer.lock() {
                    mixer.push(de, &samples);
                }
            }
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
                screen_sound.remove(&de);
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
                if !watched {
                    continue;
                }
                let samples = screen_sound
                    .entry(de)
                    .or_insert_with(|| Incoming::new(2))
                    .receive(tempo, &dados);
                if let Ok(mut mixer) = shared.mixer.lock() {
                    mixer.push_screen(de, &samples);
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

/// As filas de cada um, somadas na saída.
#[derive(Default)]
struct Mixer {
    /// A voz de cada um (mono).
    queues: HashMap<ParticipanteId, Queue>,
    /// O volume da voz de cada um; quem não está aqui, 1.0.
    gains: HashMap<ParticipanteId, f32>,
    /// O som da tela assistida (estéreo intercalado), com volume próprio.
    screen: HashMap<ParticipanteId, Queue>,
    screen_gains: HashMap<ParticipanteId, f32>,
}

#[derive(Default)]
struct Queue {
    samples: VecDeque<f32>,
    /// Juntou o [`PREFILL`] e está tocando; esvaziou, junta de novo.
    playing: bool,
}

impl Mixer {
    fn push(&mut self, from: ParticipanteId, samples: &[f32]) {
        let queue = self.queues.entry(from).or_default();
        queue.samples.extend(samples);
        let excess = queue.samples.len().saturating_sub(MAX_QUEUE);
        queue.samples.drain(..excess);
    }

    /// O som da tela de `from` (estéreo intercalado), com as mesmas regras da voz.
    fn push_screen(&mut self, from: ParticipanteId, samples: &[f32]) {
        let queue = self.screen.entry(from).or_default();
        queue.samples.extend(samples);
        let excess = queue.samples.len().saturating_sub(MAX_QUEUE * 2);
        queue.samples.drain(..excess);
    }

    /// O próximo par (esquerda, direita) da mistura: a voz no meio e o som da tela em estéreo.
    fn next_stereo(&mut self) -> (f32, f32) {
        let voice = self.next();
        let (mut left, mut right) = (voice, voice);
        for (id, queue) in &mut self.screen {
            if !queue.playing {
                if queue.samples.len() < PREFILL * 2 {
                    continue;
                }
                queue.playing = true;
            }
            let gain = self.screen_gains.get(id).copied().unwrap_or(1.0);
            match (queue.samples.pop_front(), queue.samples.pop_front()) {
                (Some(l), Some(r)) => {
                    left += l * gain;
                    right += r * gain;
                }
                _ => queue.playing = false,
            }
        }
        (left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0))
    }

    /// A próxima amostra da voz, a 48 kHz.
    fn next(&mut self) -> f32 {
        let mut sum = 0.0;
        for (id, queue) in &mut self.queues {
            if !queue.playing {
                if queue.samples.len() < PREFILL {
                    continue;
                }
                queue.playing = true;
            }
            match queue.samples.pop_front() {
                Some(s) => sum += s * self.gains.get(id).copied().unwrap_or(1.0),
                None => queue.playing = false,
            }
        }
        sum.clamp(-1.0, 1.0)
    }
}

/// Abre o microfone, a saída e o codificador numa thread própria (as streams do `cpal` vivem
/// nela). Soltar o `Sender` fecha tudo.
fn start_audio(
    prefs: &Prefs,
    shared: Arc<Shared>,
    falante: Falante,
) -> Result<mpsc::Sender<()>, String> {
    let (stop, stopped) = mpsc::channel::<()>();
    let (ready, started) = mpsc::channel::<Result<(), String>>();
    let (input, output) = (prefs.input.clone(), prefs.output.clone());
    std::thread::spawn(move || {
        let (frames_tx, frames) = mpsc::channel::<Vec<f32>>();
        match open(input.as_deref(), output.as_deref(), shared, frames_tx) {
            Ok(streams) => {
                let _ = ready.send(Ok(()));
                let encoder = std::thread::spawn(move || encode(&frames, &falante));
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

/// Codifica cada quadro e manda. Termina quando a captura fecha.
fn encode(frames: &mpsc::Receiver<Vec<f32>>, falante: &Falante) {
    let mut encoder = Encoder::new();
    for frame in frames {
        if let Some(packet) = encoder.encode(&frame) {
            falante.falar_trecho(packet, frame.len() as u64);
        }
    }
}

/// O Opus de quem fala: o quadro em CELT de banda cheia e, junto, a cópia mais leve do anterior.
struct Encoder {
    main: ruopus::OpusEncoder,
    backup: ruopus::OpusEncoder,
    /// A cópia do quadro anterior, que vai no próximo pacote.
    previous: Vec<u8>,
}

impl Encoder {
    fn new() -> Self {
        Self { main: main_opus(), backup: backup_opus(), previous: Vec::new() }
    }

    /// O pacote do quadro, ou `None` se o Opus falhou nele (o quadro fica de fora).
    fn encode(&mut self, frame: &[f32]) -> Option<Vec<u8>> {
        // O `ruopus` documenta um pânico se o pacote não couber no orçamento; não aconteceu com
        // nenhum sinal medido (ruído cheio, estouro, silêncio), mas, se acontecer, perde-se um
        // quadro e não a chamada.
        let (main, backup) = (&mut self.main, &mut self.backup);
        let coded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Ok::<_, ruopus::EncodeError>((
                main.encode(frame, bytes(MAIN_BITRATE))?,
                backup.encode(frame, bytes(BACKUP_BITRATE))?,
            ))
        }));
        let (current, copy) = match coded {
            Ok(Ok(coded)) => coded,
            Ok(Err(err)) => {
                log::warn!("voz nova: o Opus recusou um quadro ({err:?})");
                return None;
            }
            Err(_) => {
                log::warn!("voz nova: o Opus falhou num quadro; recomeçando o codificador");
                *self = Self::new();
                return None;
            }
        };
        let previous = std::mem::replace(&mut self.previous, copy);
        let mut packet = Vec::with_capacity(MAX_PACKET);
        packet.extend_from_slice(&RED_MAGIC);
        packet.extend_from_slice(&u16::try_from(previous.len()).unwrap_or(0).to_le_bytes());
        packet.extend_from_slice(&previous);
        packet.extend_from_slice(&current);
        Some(packet)
    }
}

/// O orçamento de um quadro de 20 ms à taxa `bitrate`.
const fn bytes(bitrate: u32) -> usize {
    (bitrate / 400) as usize
}

fn main_opus() -> ruopus::OpusEncoder {
    celt(MAIN_BITRATE)
}

fn backup_opus() -> ruopus::OpusEncoder {
    celt(BACKUP_BITRATE)
}

fn celt(bitrate: u32) -> ruopus::OpusEncoder {
    let mut opus = ruopus::OpusEncoder::new(1);
    opus.set_application(ruopus::Application::Audio);
    opus.set_bitrate(Some(bitrate));
    opus.set_bandwidth(ruopus::Bandwidth::FullBand);
    opus
}

/// Separa um pacote com redundância em (anterior, atual); `None` se não for um.
fn split_red(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let body = data.strip_prefix(&RED_MAGIC)?;
    let (len, rest) = body.split_first_chunk::<2>()?;
    let len = usize::from(u16::from_le_bytes(*len));
    (len < rest.len()).then(|| rest.split_at(len))
}

/// O áudio que chega de uma pessoa (a voz, mono, ou o som da tela, estéreo): o decodificador e
/// onde o relógio dela parou.
struct Incoming {
    channels: usize,
    decoder: Option<ruopus::OpusDecoder>,
    /// O relógio (48 kHz) do último quadro tocado.
    last: Option<u64>,
}

impl Default for Incoming {
    fn default() -> Self {
        Self::new(1)
    }
}

impl Incoming {
    fn new(channels: usize) -> Self {
        Self { channels, decoder: None, last: None }
    }

    /// As amostras a tocar por este pacote: os quadros que faltavam (do pacote anterior que veio
    /// junto, ou inventados pelo Opus) e o dele. Vazio se o pacote atrasou ou não presta.
    fn receive(&mut self, tempo: u64, data: &[u8]) -> Vec<f32> {
        let (previous, current) = split_red(data).unwrap_or((&[], data));
        let frame = FRAME as u64;
        let missing = match self.last {
            Some(last) if tempo <= last => return Vec::new(),
            Some(last) => (tempo - last) / frame - 1,
            None => 0,
        };
        let channels = self.channels;
        let decoder = self.decoder.get_or_insert_with(|| ruopus::OpusDecoder::new(channels));
        let mut out = Vec::new();
        if (1..=MAX_CONCEAL).contains(&missing) {
            for _ in 1..missing {
                out.extend(decoder.decode_lost(FRAME));
            }
            if previous.is_empty() {
                out.extend(decoder.decode_lost(FRAME));
            } else {
                match decoder.decode_packet(previous) {
                    Ok(samples) => out.extend(samples),
                    Err(_) => out.extend(decoder.decode_lost(FRAME)),
                }
            }
        }
        match decoder.decode_packet(current) {
            Ok(samples) => out.extend(samples),
            Err(err) => {
                log::debug!("voz nova: pacote ruim ({err:?})");
                return out;
            }
        }
        self.last = Some(tempo);
        out
    }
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
    shared: Arc<Shared>,
    frames: mpsc::Sender<Vec<f32>>,
) -> Result<(cpal::Stream, cpal::Stream), String> {
    let host = cpal::default_host();
    let mic = find(&host, input, true).ok_or("nenhum microfone")?;
    let out = find(&host, output, false).ok_or("nenhuma saída")?;
    let mic_config = config_48k(&mic, true)?;
    let out_config = config_48k(&out, false)?;
    let capture = Capture {
        channels: usize::from(mic_config.channels()),
        converter: Converter::new(mic_config.sample_rate(), RATE)?,
        cleaner: Cleaner::new(),
        converted: Vec::new(),
        cleaned: Vec::new(),
        frame: Vec::with_capacity(FRAME),
        frame_len: FRAME,
        gate: Gate::default(),
        shared: shared.clone(),
        frames,
    };
    let input = match mic_config.sample_format() {
        SampleFormat::F32 => input_stream::<f32>(&mic, &mic_config.config(), capture),
        SampleFormat::I16 => input_stream::<i16>(&mic, &mic_config.config(), capture),
        SampleFormat::I32 => input_stream::<i32>(&mic, &mic_config.config(), capture),
        other => return Err(format!("formato do microfone sem suporte ({other})")),
    }?;
    let playback = Playback {
        channels: usize::from(out_config.channels()),
        converter: Converter::with_channels(RATE, out_config.sample_rate(), 2)?,
        ready: VecDeque::new(),
        shared,
    };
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

/// Troca de taxa em fluxo, mono, pelo `rubato` (FFT: a mesma qualidade do sinc, mais barata).
/// Na mesma taxa, passa direto, sem tocar nas amostras. A linear de antes perdia os agudos:
/// medido em 16/12, 15 dB de relação sinal-ruído de 44,1 para 48 kHz; o FFT dá 51 dB.
struct Converter {
    fft: Option<Fft<f32>>,
    channels: usize,
    input: Vec<f32>,
}

impl Converter {
    fn new(from: u32, to: u32) -> Result<Self, String> {
        Self::with_channels(from, to, 1)
    }

    /// Com `channels` canais intercalados (a saída é estéreo, pelo som da tela).
    fn with_channels(from: u32, to: u32, channels: usize) -> Result<Self, String> {
        let fft = if from == to {
            None
        } else {
            let (from, to) = (from as usize, to as usize);
            Some(Fft::new(from, to, 480, channels, FixedSync::Input).map_err(|e| e.to_string())?)
        };
        Ok(Self { fft, channels, input: Vec::new() })
    }

    /// Empurra as amostras de `input` e põe em `out` as que já saíram.
    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let Some(fft) = &mut self.fft else {
            out.extend_from_slice(input);
            return;
        };
        self.input.extend_from_slice(input);
        let channels = self.channels;
        loop {
            let n = fft.input_frames_next();
            if self.input.len() < n * channels {
                break;
            }
            let Ok(chunk) = InterleavedSlice::new(&self.input[..n * channels], channels, n) else {
                break;
            };
            match fft.process(&chunk, None) {
                Ok(done) => out.extend(done.take_data()),
                Err(err) => log::warn!("voz nova: troca de taxa ({err})"),
            }
            self.input.drain(..n * channels);
        }
    }
}

/// O lado da captura: mono, 48 kHz, quadros de 20 ms, medidor, porta e mute.
struct Capture {
    channels: usize,
    converter: Converter,
    cleaner: Cleaner,
    /// A voz convertida e a limpa, reaproveitadas a cada chamada.
    converted: Vec<f32>,
    cleaned: Vec<f32>,
    frame: Vec<f32>,
    frame_len: usize,
    gate: Gate,
    shared: Arc<Shared>,
    frames: mpsc::Sender<Vec<f32>>,
}

impl Capture {
    fn push(&mut self, data: &[f32]) {
        #[allow(clippy::cast_precision_loss)] // 1 ou 2 canais
        let mono: Vec<f32> = data
            .chunks(self.channels.max(1))
            .map(|c| c.iter().sum::<f32>() / c.len() as f32)
            .collect();
        let mut converted = std::mem::take(&mut self.converted);
        let mut cleaned = std::mem::take(&mut self.cleaned);
        converted.clear();
        cleaned.clear();
        self.converter.push(&mono, &mut converted);
        self.cleaner.push(&converted, &self.shared.far, &mut cleaned);
        for &sample in &cleaned {
            self.frame.push(sample);
            if self.frame.len() == self.frame_len {
                let frame = std::mem::replace(&mut self.frame, Vec::with_capacity(self.frame_len));
                self.frame_ready(frame);
            }
        }
        self.converted = converted;
        self.cleaned = cleaned;
    }

    fn frame_ready(&mut self, frame: Vec<f32>) {
        let level = level_db(&frame);
        #[allow(clippy::cast_possible_truncation)] // de -100 a 0 dB
        LEVEL.store((level * 100.0) as i32, Ordering::Relaxed);
        let threshold = THRESHOLD_DB.load(Ordering::Relaxed);
        let open = self.gate.pass(level, threshold, self.frame_len, RATE);
        if open
            && self.shared.mic_open.load(Ordering::Relaxed)
            && self.shared.can_speak.load(Ordering::Relaxed)
        {
            if level > SPEAKING_DB {
                self.shared.my_voice.store(true, Ordering::Relaxed);
            }
            let _ = self.frames.send(frame);
        }
    }
}

/// O lado da saída: a mistura em estéreo, reamostrada para o dispositivo. Num dispositivo mono,
/// a média dos dois lados; com mais de dois canais, os outros ficam em silêncio.
struct Playback {
    channels: usize,
    converter: Converter,
    /// Já na taxa do dispositivo, esperando a vez.
    ready: VecDeque<f32>,
    shared: Arc<Shared>,
}

impl Playback {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]) {
        let deafened = self.shared.deafened.load(Ordering::Relaxed);
        let mixer = self.shared.mixer.lock();
        let Ok(mut mixer) = mixer else {
            data.fill(T::from_sample_(0.0));
            return;
        };
        let mut chunk = Vec::with_capacity(960);
        let mut converted = Vec::new();
        for frame in data.chunks_mut(self.channels.max(1)) {
            while self.ready.len() < 2 {
                chunk.clear();
                for _ in 0..480 {
                    let (l, r) = mixer.next_stereo();
                    chunk.extend([l, r]);
                }
                // A referência do eco é o que sai de fato: em silêncio quando ensurdecido.
                let gain = if deafened { 0.0 } else { 0.5 };
                self.shared.far.push(chunk.as_chunks::<2>().0.iter().map(|[l, r]| (l + r) * gain));
                converted.clear();
                self.converter.push(&chunk, &mut converted);
                self.ready.extend(&converted);
            }
            let (l, r) =
                (self.ready.pop_front().unwrap_or(0.0), self.ready.pop_front().unwrap_or(0.0));
            let (l, r) = if deafened { (0.0, 0.0) } else { (l, r) };
            match frame {
                [mono] => *mono = T::from_sample_((l + r) / 2.0),
                [left, right, rest @ ..] => {
                    *left = T::from_sample_(l);
                    *right = T::from_sample_(r);
                    rest.fill(T::from_sample_(0.0));
                }
                [] => {}
            }
        }
    }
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
            move |data: &mut [T], _: &_| playback.fill(data),
            |err| log::warn!("voz nova: saída: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_converter_keeps_the_rate_and_the_highs() {
        // 44,1 para 48 kHz, em pedaços do tamanho do callback do cpal: um tom de 15 kHz chega
        // com o mesmo nível (a linear de antes perdia uns 10 dB aqui).
        let mut up = Converter::new(44_100, 48_000).unwrap();
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..44_100)
            .map(|i| 0.3 * (i as f32 * 15_000.0 * std::f32::consts::TAU / 44_100.0).sin())
            .collect();
        let mut out = Vec::new();
        for chunk in tone.chunks(441) {
            up.push(chunk, &mut out);
        }
        assert!(out.len().abs_diff(48_000) <= 960, "{}", out.len());
        let (sent, got) = (level_db(&tone[4410..]), level_db(&out[4800..out.len() - 960]));
        assert!((sent - got).abs() < 0.5, "{sent} dB, {got} dB");

        let mut same = Converter::new(48_000, 48_000).unwrap();
        let mut out = Vec::new();
        same.push(&[0.1, -0.2, 0.3], &mut out);
        assert_eq!(out, [0.1, -0.2, 0.3], "na mesma taxa, passa igual");
    }

    #[test]
    fn the_packet_never_looks_like_plain_opus() {
        // O nosso Opus é mono: o primeiro byte nunca tem o bit de estéreo, e nunca é 0xFF.
        let mut encoder = Encoder::new();
        let packet = encoder.encode(&[0.1; FRAME]).unwrap();
        let (previous, current) = split_red(&packet).unwrap();
        assert!(previous.is_empty(), "o primeiro não tem anterior");
        assert_eq!(current[0] & 0x04, 0);
        assert!(split_red(current).is_none());
    }

    /// Um tom em quadros de 20 ms.
    fn tone(hz: f32) -> Vec<Vec<f32>> {
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (0..FRAME * 25)
            .map(|i| 0.3 * (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin())
            .collect();
        tone.chunks(FRAME).map(<[f32]>::to_vec).collect()
    }

    /// Codifica `frames`, entrega só os pacotes que `arrives` deixa e devolve o que tocou.
    fn through(frames: &[Vec<f32>], arrives: impl Fn(usize) -> bool) -> Vec<f32> {
        let mut encoder = Encoder::new();
        let mut incoming = Incoming::default();
        let mut out = Vec::new();
        for (i, frame) in frames.iter().enumerate() {
            let packet = encoder.encode(frame).unwrap();
            assert!(packet.len() <= MAX_PACKET, "{} bytes: mais de ~194 kbps", packet.len());
            let current = split_red(&packet).unwrap().1;
            let toc = ruopus::Toc::new(current[0]);
            assert_eq!(toc.bandwidth(), ruopus::Bandwidth::FullBand, "banda cheia");
            if arrives(i) {
                out.extend(incoming.receive((i * FRAME) as u64 + 7, &packet));
            }
        }
        out
    }

    #[test]
    fn a_voice_waits_60_ms_then_plays_and_waits_again_when_it_runs_dry() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push(id, &[0.1; FRAME * 2]);
        assert!((mixer.next()).abs() < f32::EPSILON, "40 ms ainda não toca");
        mixer.push(id, &[0.1; FRAME]);
        assert!((mixer.next() - 0.1).abs() < 1e-6, "com 60 ms, toca");
        for _ in 1..PREFILL {
            mixer.next();
        }
        assert!(mixer.next().abs() < f32::EPSILON, "esvaziou: silêncio");
        mixer.push(id, &[0.1; FRAME]);
        assert!(mixer.next().abs() < f32::EPSILON, "e junta de novo antes de tocar");
    }

    #[test]
    fn the_mix_sums_with_each_volume_and_clips() {
        let (a, b) = (ParticipanteId(1), ParticipanteId(2));
        let mut mixer = Mixer::default();
        mixer.gains.insert(b, 0.5);
        mixer.push(a, &[0.2; PREFILL]);
        mixer.push(b, &[0.2; PREFILL]);
        assert!((mixer.next() - 0.3).abs() < 1e-6);
        mixer.gains.insert(a, 2.0);
        mixer.push(a, &[0.9; PREFILL]);
        mixer.queues.get_mut(&a).unwrap().samples.retain(|s| *s > 0.5);
        assert!((mixer.next() - 1.0).abs() < f32::EPSILON, "estoura em 1.0");
    }

    #[test]
    fn the_voice_survives_the_opus_round_trip() {
        let frames = tone(440.0);
        let out = through(&frames, |_| true);
        let sent = frames.concat();
        assert_eq!(out.len(), sent.len());
        let (sent, got) = (level_db(&sent[FRAME * 5..]), level_db(&out[FRAME * 5..]));
        assert!((sent - got).abs() < 3.0, "{sent} dB enviados, {got} dB recebidos");
    }

    #[test]
    fn a_lost_packet_comes_back_from_the_next_one() {
        let frames = tone(440.0);
        let whole = through(&frames, |_| true);
        let level = |out: &[f32]| level_db(&out[FRAME * 10..FRAME * 11]);
        let lost_one = through(&frames, |i| i != 10);
        assert_eq!(lost_one.len(), whole.len());
        let (got, want) = (level(&lost_one), level(&whole));
        assert!((got - want).abs() < 1.0, "o 10 veio dentro do 11: {got} dB, {want} dB");
        // Dois seguidos: o primeiro o Opus inventa, o segundo vem no seguinte; o tempo não anda.
        let lost_two = through(&frames, |i| i != 10 && i != 11);
        assert_eq!(lost_two.len(), whole.len());
        let (got, want) = (level_db(&lost_two[FRAME * 10..]), level_db(&whole[FRAME * 10..]));
        assert!((got - want).abs() < 1.0, "{got} dB, {want} dB");
    }

    #[test]
    fn late_packets_are_dropped_and_old_opus_still_plays() {
        let mut encoder = Encoder::new();
        let mut incoming = Incoming::default();
        let first = encoder.encode(&[0.1; FRAME]).unwrap();
        let second = encoder.encode(&[0.1; FRAME]).unwrap();
        assert_eq!(incoming.receive(1920, &second).len(), FRAME);
        assert!(incoming.receive(960, &first).is_empty(), "chegou atrasado");
        // As versões anteriores mandam o Opus sem a redundância.
        let plain = main_opus().encode_hybrid(&[0.1; FRAME], bytes(MAIN_BITRATE)).unwrap();
        assert_eq!(Incoming::default().receive(0, &plain).len(), FRAME);
    }

    #[test]
    fn the_highs_are_not_cut() {
        // Um tom de 14 kHz (o brilho do "s") chega inteiro; o híbrido cortava em 12 kHz e o
        // banda-larga em 8 kHz, e a voz ficava abafada.
        let frames = tone(14_000.0);
        let out = through(&frames, |_| true);
        let tone = frames.concat();
        let (sent, got) = (level_db(&tone[FRAME * 5..]), level_db(&out[FRAME * 5..]));
        assert!((sent - got).abs() < 3.0, "{sent} dB enviados, {got} dB recebidos");
    }

    #[test]
    fn the_screen_sound_plays_in_stereo_with_its_own_volume() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.gains.insert(id, 0.0);
        mixer.screen_gains.insert(id, 0.5);
        mixer.push(id, &[0.4; PREFILL]);
        // Esquerda 0,2 e direita -0,2: o estéreo não vira mono no caminho.
        let stereo: Vec<f32> = (0..PREFILL).flat_map(|_| [0.2, -0.2]).collect();
        mixer.push_screen(id, &stereo);
        let (l, r) = mixer.next_stereo();
        assert!((l - 0.1).abs() < 1e-6 && (r + 0.1).abs() < 1e-6, "{l} {r}");
        // Voz a 100% e tela muda: só a voz, igual nos dois lados.
        mixer.gains.insert(id, 1.0);
        mixer.screen_gains.insert(id, 0.0);
        let (l, r) = mixer.next_stereo();
        assert!((l - 0.4).abs() < 1e-6 && (r - 0.4).abs() < 1e-6, "{l} {r}");
    }

    #[test]
    fn the_screen_sound_survives_the_round_trip_in_stereo() {
        // Um tom só na esquerda chega só na esquerda.
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let pcm: Vec<i16> = (0..FRAME * 10)
            .flat_map(|i| {
                let s = (0.3
                    * (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin()
                    * 32_767.0) as i16;
                [s, 0]
            })
            .collect();
        let mut encoder = ruopus::OpusEncoder::new(2);
        encoder.set_application(ruopus::Application::Audio);
        encoder.set_bitrate(Some(128_000));
        encoder.set_bandwidth(ruopus::Bandwidth::FullBand);
        let mut incoming = Incoming::new(2);
        let mut out = Vec::new();
        for (n, chunk) in pcm.chunks(FRAME * 2).enumerate() {
            let frame: Vec<f32> = chunk.iter().map(|s| f32::from(*s) / 32_768.0).collect();
            let packet = encoder.encode(&frame, 320).unwrap();
            assert!(packet.len() <= 320);
            out.extend(incoming.receive(n as u64 * FRAME as u64, &packet));
        }
        assert_eq!(out.len(), pcm.len());
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        let right: Vec<f32> = out.iter().skip(1).step_by(2).copied().collect();
        let (l, r) = (level_db(&left[FRAME * 2..]), level_db(&right[FRAME * 2..]));
        assert!(l > -15.0 && r < l - 30.0, "esquerda {l} dB, direita {r} dB");
    }

    #[test]
    fn the_stereo_converter_keeps_the_sides_apart() {
        let mut down = Converter::with_channels(48_000, 44_100, 2).unwrap();
        let input: Vec<f32> = (0..48_000).flat_map(|_| [0.5, 0.0]).collect();
        let mut out = Vec::new();
        for chunk in input.chunks(960) {
            down.push(chunk, &mut out);
        }
        let right: f32 = out.iter().skip(1).step_by(2).map(|s| s.abs()).sum();
        let left: f32 = out.iter().step_by(2).skip(1000).take(1000).sum::<f32>() / 1000.0;
        assert!((left - 0.5).abs() < 0.01, "esquerda {left}");
        assert!(right < 1.0, "vazou para a direita: {right}");
    }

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

    #[test]
    fn only_a_voice_that_goes_out_lights_you_up() {
        let shared = Arc::new(Shared::default());
        let (frames, sent) = mpsc::channel();
        let mut capture = Capture {
            channels: 1,
            converter: Converter::new(RATE, RATE).unwrap(),
            cleaner: Cleaner::new(),
            converted: Vec::new(),
            cleaned: Vec::new(),
            frame: Vec::new(),
            frame_len: FRAME,
            gate: Gate::default(),
            shared: shared.clone(),
            frames,
        };
        let mut lights = |sample| {
            capture.frame_ready(vec![sample; FRAME]);
            shared.my_voice.swap(false, Ordering::Relaxed)
        };
        shared.can_speak.store(true, Ordering::Relaxed);
        assert!(!lights(0.1), "mudo");
        shared.mic_open.store(true, Ordering::Relaxed);
        assert!(lights(0.1), "falando");
        assert!(!lights(0.0001), "em silêncio");
        shared.can_speak.store(false, Ordering::Relaxed);
        assert!(!lights(0.1), "sem a conexão de envio, ninguém ouve");
        assert_eq!(sent.try_iter().count(), 2);
    }

    #[test]
    fn a_late_voice_drops_the_oldest() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push(id, &vec![0.1; MAX_QUEUE]);
        mixer.push(id, &[0.2; FRAME]);
        let queue = &mixer.queues[&id];
        assert_eq!(queue.samples.len(), MAX_QUEUE);
        assert!((queue.samples.back().unwrap() - 0.2).abs() < f32::EPSILON);
    }
}
