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
//! - recepção: cada pessoa tem a sua fila, que espera de 40 a 160 ms antes de tocar, conforme a
//!   rede dela ([`Arrivals`]); a saída soma as filas, com o volume de cada um, e converte para a
//!   taxa do dispositivo.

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
    ParticipanteId, TipoDePublicacao,
};
use proto::ChannelId;
use rubato::{Fft, FixedSync, Resampler as _};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::{
    mic_cleaner::{Cleaner, FarEnd},
    nexus_screen::Watcher,
    remote::{self, Grant, Guest, Host, News},
    turn::Turn,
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
///
/// Refeito em 24/12 com o ViSQOL (de 1 a 5, banda cheia), que tomou o lugar do PESQ, em duas falas e
/// duas músicas, até 20% de perda: 128 + 64 continua a melhor, empatada com 144 + 48. Sem a cópia, a
/// fala cai de 4,50 para 4,30 com 5% de perda, e de 4,25 para 3,50 com 20%.
const MAX_PACKET: usize = 4 + bytes(MAIN_BITRATE) + bytes(BACKUP_BITRATE);
/// Até quantos quadros perdidos seguidos inventar (a ocultação do Opus); mais que isso, silêncio.
const MAX_CONCEAL: u64 = 5;
/// Quanto juntar do som da tela antes de começar a tocar: segura a variação de chegada da rede.
const PREFILL: usize = FRAME * 3;
/// O menos e o mais que a voz de alguém junta antes de tocar; entre os dois, a rede decide.
///
/// Medido em 24/12 numa rede simulada (20 min de fala com pausas em cada uma), contra os 60 ms fixos
/// de antes. As falhas são por minuto de fala, e o atraso é a média do que a fila acrescenta:
///
/// | rede                        | 60 ms fixos      | de 40 a 160 ms     |
/// |-----------------------------|------------------|--------------------|
/// | cabo                        | 0 falha, 50 ms   | 0 falha, 30 ms     |
/// | Wi-Fi bom                   | 1,1 falha, 50 ms | 0,7 falha, 58 ms   |
/// | 4G, engasgos de 40 a 120 ms | 21 falhas, 78 ms | 1,4 falha, 134 ms  |
/// | Wi-Fi ruim, de 60 a 180 ms  | 16 falhas, 88 ms | 4,1 falhas, 153 ms |
const VOICE_PREFILL: (usize, usize) = (FRAME * 2, FRAME * 8);
/// Por quanto tempo um atraso conta para a espera da voz.
const LATE_MEMORY: Duration = Duration::from_secs(20);
/// Até quando um pacote que chega na hora mostra que os anteriores se atrasaram.
const LATE_WINDOW: Duration = Duration::from_secs(1);
/// Mais que isso na fila de alguém, o mais velho sai (a voz atrasou demais).
const MAX_QUEUE: usize = FRAME * 15;
/// De quanto em quanto tempo de som ver se a fila de alguém tem mais do que precisa. Depois de um
/// engasgo da rede, o que se atrasou chega de uma vez e a fila fica grande: um som contínuo (o da
/// tela) seguia até 300 ms atrás da imagem até o fim. O que sobrou por esse tempo todo não faz falta;
/// numa rede que engasga mais vezes que isso, a fila seca de novo antes, e a folga fica.
const SPARE_CHECK: usize = RATE as usize * 10;
/// A emenda quando a fila encurta: 10 ms de um trecho no outro, para não estalar.
const SPLICE: usize = FRAME / 2;
/// Quanto do corte do limitador resta de uma amostra para a outra: o volume volta em uns 0,2 s.
const RELEASE: f32 = 0.9999;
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
        match Host::grant(grant, self.on_cut(), on_release) {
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

    /// O corte pela faixa ou pelo atalho.
    fn on_cut(self: &Arc<Self>) -> impl Fn() + Send + 'static {
        let room = Arc::downgrade(self);
        move || {
            if let Some(room) = room.upgrade() {
                room.take_back();
            }
        }
    }

    /// A pessoa clicou em Liberar: inclui os programas de administrador no controle que já está
    /// em andamento. Se ela não confirmar, ele segue como estava.
    fn release_admin(self: &Arc<Self>, grant: &Grant) {
        let ready = || self.shared.close_host(grant.guest);
        let released = Host::release(grant, ready, self.on_cut());
        let Ok(mut slot) = self.shared.host.lock() else { return };
        // Sem o de antes, o controle acabou enquanto isso: o novo, se abriu, fecha aqui.
        let Some(host) = slot.as_mut().filter(|h| h.guest == grant.guest) else { return };
        match released {
            Ok(new) if host.closed() => *host = new,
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
        screen_turn: Arc::default(),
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
                let incoming = incoming.entry(de).or_default();
                let samples = incoming.receive(tempo, &dados);
                if let Some(losses) = incoming.losses() {
                    log::info!("voz nova: a voz de {}: {losses}", de.0);
                }
                if samples.is_empty() {
                    continue;
                }
                if level_db(&samples) > SPEAKING_DB {
                    loud.insert(de, Instant::now());
                }
                if let Ok(mut mixer) = shared.mixer.lock() {
                    mixer.push(de, &samples, tempo, Instant::now());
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
                let sound = screen_sound.entry(de).or_insert_with(|| Incoming::new(2));
                let samples = sound.receive(tempo, &dados);
                if let Some(losses) = sound.losses() {
                    log::info!("tela nova: o som dela: {losses}");
                }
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
    /// A voz de cada um (mono), e como ela chega.
    queues: HashMap<ParticipanteId, (Queue<1>, Arrivals)>,
    /// O volume da voz de cada um; quem não está aqui, 1.0.
    gains: HashMap<ParticipanteId, f32>,
    /// O som da tela assistida (estéreo), com volume próprio.
    screen: HashMap<ParticipanteId, Queue<2>>,
    screen_gains: HashMap<ParticipanteId, f32>,
    /// Quanto o limitador tira do volume agora: 0 não mexe.
    cut: f32,
}

/// O quanto a voz de alguém chega fora de hora, para saber quanto juntar antes de tocar.
///
/// O relógio da voz não anda no silêncio: uma pausa e um engasgo da rede começam iguais, com a
/// chegada se afastando do relógio. Só no engasgo ela volta, com os pacotes seguintes chegando na
/// hora. O atraso de um pacote é o quanto ela voltou depois dele.
struct Arrivals {
    start: Instant,
    /// A chegada menos o relógio da voz, em amostras, no último [`LATE_WINDOW`].
    recent: VecDeque<(Instant, i64)>,
    /// Os atrasos dos últimos [`LATE_MEMORY`], em amostras.
    late: VecDeque<(Instant, i64)>,
}

impl Arrivals {
    fn new(start: Instant) -> Self {
        Self { start, recent: VecDeque::new(), late: VecDeque::new() }
    }

    /// Chegou o som que começa em `tempo`; devolve quanto juntar antes de tocar.
    fn arrived(&mut self, tempo: u64, now: Instant) -> usize {
        let forget = |list: &mut VecDeque<(Instant, i64)>, after: Duration| {
            while list.front().is_some_and(|(at, _)| now.duration_since(*at) > after) {
                list.pop_front();
            }
        };
        forget(&mut self.recent, LATE_WINDOW);
        forget(&mut self.late, LATE_MEMORY);
        let elapsed = now.duration_since(self.start).as_micros() * u128::from(RATE) / 1_000_000;
        let lag = i64::try_from(elapsed).unwrap_or(i64::MAX).saturating_sub_unsigned(tempo);
        let late = self.recent.iter().map(|(_, before)| before.saturating_sub(lag)).max();
        self.recent.push_back((now, lag));
        if let Some(late) = late.filter(|late| *late > 0) {
            self.late.push_back((now, late));
        }
        let worst = self.late.iter().map(|(_, late)| *late).max().unwrap_or(0);
        let worst = usize::try_from(worst).unwrap_or(0).min(VOICE_PREFILL.1);
        (FRAME + worst.next_multiple_of(FRAME)).clamp(VOICE_PREFILL.0, VOICE_PREFILL.1)
    }
}

/// O som de alguém esperando a vez de tocar, em `N` canais intercalados.
struct Queue<const N: usize> {
    samples: VecDeque<f32>,
    /// Quanto juntar antes de tocar.
    prefill: usize,
    /// Juntou o `prefill` e está tocando; esvaziou, junta de novo.
    playing: bool,
    /// Quanto chegou desde a última olhada na sobra, e o menos que a fila teve nesse tempo.
    arrived: usize,
    floor: usize,
}

impl<const N: usize> Queue<N> {
    fn new(prefill: usize) -> Self {
        Self { samples: VecDeque::new(), prefill, playing: false, arrived: 0, floor: 0 }
    }

    fn push(&mut self, samples: &[f32]) {
        self.floor = self.floor.min(self.samples.len() / N);
        self.samples.extend(samples);
        self.arrived += samples.len() / N;
        if self.arrived >= SPARE_CHECK {
            // O normal é restar o `prefill` menos o quadro que acabou de chegar.
            let spare = self.floor.saturating_sub(self.prefill - FRAME);
            if spare >= FRAME {
                self.shorten(spare);
            }
            self.watch();
        }
        let excess = self.samples.len().saturating_sub(MAX_QUEUE * N);
        self.samples.drain(..excess);
    }

    /// Recomeça a conta da sobra.
    fn watch(&mut self) {
        self.arrived = 0;
        self.floor = usize::MAX;
    }

    /// Pula `spare` quadros de som, passando de um trecho ao outro aos poucos.
    fn shorten(&mut self, spare: usize) {
        let skip = spare * N;
        if self.samples.len() < skip + SPLICE * N {
            return;
        }
        for i in 0..SPLICE * N {
            #[allow(clippy::cast_precision_loss)] // até 480
            let new = (i / N) as f32 / SPLICE as f32;
            self.samples[i + skip] = self.samples[i] * (1.0 - new) + self.samples[i + skip] * new;
        }
        self.samples.drain(..skip);
        log::info!(
            "voz nova: um som estava {} ms atrasado à toa, e pulou",
            spare * 1000 / RATE as usize
        );
    }

    /// A próxima amostra de cada canal; `None` enquanto junta o começo.
    fn next(&mut self) -> Option<[f32; N]> {
        if !self.playing {
            if self.samples.len() < self.prefill * N {
                return None;
            }
            self.playing = true;
            self.watch();
        }
        if self.samples.len() < N {
            self.playing = false;
            return None;
        }
        Some(std::array::from_fn(|_| self.samples.pop_front().unwrap_or_default()))
    }
}

impl Mixer {
    /// A voz de `from` que chegou `now`, de um pacote no horário `tempo` do relógio dela.
    fn push(&mut self, from: ParticipanteId, samples: &[f32], tempo: u64, now: Instant) {
        let (queue, arrivals) = self
            .queues
            .entry(from)
            .or_insert_with(|| (Queue::new(VOICE_PREFILL.0), Arrivals::new(now)));
        // Os quadros recuperados deviam ter chegado antes do pacote que os trouxe.
        let recovered = samples.len().saturating_sub(FRAME) as u64;
        let prefill = arrivals.arrived(tempo.saturating_sub(recovered), now);
        if prefill != queue.prefill {
            log::info!(
                "voz nova: a voz de {} espera {} ms",
                from.0,
                prefill * 1000 / RATE as usize
            );
            queue.prefill = prefill;
        }
        queue.push(samples);
    }

    /// O som da tela de `from` (estéreo intercalado). A espera dele é fixa: ele acompanha a imagem,
    /// que mostra sempre o quadro mais novo.
    fn push_screen(&mut self, from: ParticipanteId, samples: &[f32]) {
        self.screen.entry(from).or_insert_with(|| Queue::new(PREFILL)).push(samples);
    }

    /// O próximo par (esquerda, direita) da mistura: a voz no meio e o som da tela em estéreo.
    fn next_stereo(&mut self) -> (f32, f32) {
        let (mut left, mut right) = (0.0, 0.0);
        for (id, (queue, _)) in &mut self.queues {
            if let Some([voice]) = queue.next() {
                let voice = voice * self.gains.get(id).copied().unwrap_or(1.0);
                left += voice;
                right += voice;
            }
        }
        for (id, queue) in &mut self.screen {
            if let Some([l, r]) = queue.next() {
                let gain = self.screen_gains.get(id).copied().unwrap_or(1.0);
                left += l * gain;
                right += r * gain;
            }
        }
        self.limit(left, right)
    }

    /// Abaixa tudo por um instante quando a soma passa do máximo (um jogo alto e alguém falando), em
    /// vez de cortar o topo da onda, que sai rachado.
    fn limit(&mut self, left: f32, right: f32) -> (f32, f32) {
        let peak = left.abs().max(right.abs());
        self.cut = (self.cut * RELEASE).max(1.0 - 1.0 / peak.max(1.0));
        let gain = 1.0 - self.cut;
        ((left * gain).clamp(-1.0, 1.0), (right * gain).clamp(-1.0, 1.0))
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
    /// Desde o último resumo no log: os quadros que deviam tocar, os que não chegaram e, destes, os
    /// que nem a cópia salvou.
    expected: u64,
    missed: u64,
    invented: u64,
}

/// De quantos em quantos quadros resumir as perdas no log: 30 s.
const LOSS_REPORT: u64 = 1500;

impl Default for Incoming {
    fn default() -> Self {
        Self::new(1)
    }
}

impl Incoming {
    fn new(channels: usize) -> Self {
        Self { channels, decoder: None, last: None, expected: 0, missed: 0, invented: 0 }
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
        self.expected += missing + 1;
        self.missed += missing;
        let mut saved = 0;
        let mut out = Vec::new();
        if (1..=MAX_CONCEAL).contains(&missing) {
            for _ in 1..missing {
                out.extend(decoder.decode_lost(FRAME));
            }
            if previous.is_empty() {
                out.extend(decoder.decode_lost(FRAME));
            } else {
                match decoder.decode_packet(previous) {
                    Ok(samples) => {
                        saved = 1;
                        out.extend(samples);
                    }
                    Err(_) => out.extend(decoder.decode_lost(FRAME)),
                }
            }
        }
        self.invented += missing - saved;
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

    /// A cada 30 s de som com perda, o resumo dela para o log.
    fn losses(&mut self) -> Option<String> {
        if self.expected < LOSS_REPORT {
            return None;
        }
        let (expected, missed, invented) = (self.expected, self.missed, self.invented);
        (self.expected, self.missed, self.invented) = (0, 0, 0);
        (missed > 0).then(|| {
            format!(
                "de {expected} quadros, {missed} não chegaram, {invented} deles sem recuperação"
            )
        })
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

    /// Tira uma amostra da mistura; a voz sai igual dos dois lados.
    fn next(mixer: &mut Mixer) -> f32 {
        mixer.next_stereo().0
    }

    #[test]
    fn a_voice_waits_40_ms_then_plays_and_waits_again_when_it_runs_dry() {
        let (id, now) = (ParticipanteId(1), Instant::now());
        let mut mixer = Mixer::default();
        mixer.push(id, &[0.1; FRAME], 0, now);
        assert!(next(&mut mixer).abs() < f32::EPSILON, "20 ms ainda não toca");
        mixer.push(id, &[0.1; FRAME], 960, now + PACKET);
        assert!((next(&mut mixer) - 0.1).abs() < 1e-6, "com 40 ms, toca");
        for _ in 1..FRAME * 2 {
            next(&mut mixer);
        }
        assert!(next(&mut mixer).abs() < f32::EPSILON, "esvaziou: silêncio");
        mixer.push(id, &[0.1; FRAME], 1920, now + PACKET * 2);
        assert!(next(&mut mixer).abs() < f32::EPSILON, "e junta de novo antes de tocar");
    }

    /// Um pacote de voz.
    const PACKET: Duration = Duration::from_millis(20);

    /// Quanto juntar da voz, em ms, depois de `packets` pacotes que chegam na hora.
    fn on_time(arrivals: &mut Arrivals, tempo: &mut u64, now: &mut Instant, packets: u32) -> usize {
        let mut prefill = 0;
        for _ in 0..packets {
            *now += PACKET;
            prefill = arrivals.arrived(*tempo, *now);
            *tempo += FRAME as u64;
        }
        prefill * 1000 / RATE as usize
    }

    #[test]
    fn the_voice_waits_more_only_while_the_network_chokes() {
        let mut now = Instant::now();
        let (mut arrivals, mut tempo) = (Arrivals::new(now), 0);
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 50), 40);
        // 90 ms sem chegar nada, e os quatro que faltavam de uma vez.
        now += Duration::from_millis(90);
        for _ in 0..4 {
            arrivals.arrived(tempo, now);
            tempo += FRAME as u64;
        }
        now -= Duration::from_millis(10);
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 1), 100, "cobre o engasgo");
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 900), 100, "e lembra dele");
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 200), 40, "20 s depois, esquece");
    }

    #[test]
    fn a_pause_in_the_speech_is_not_a_late_packet() {
        let mut now = Instant::now();
        let (mut arrivals, mut tempo) = (Arrivals::new(now), 0);
        for pause in [30, 100, 300, 700, 5000] {
            assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 50), 40, "antes de {pause}");
            now += Duration::from_millis(pause);
        }
        assert_eq!(on_time(&mut arrivals, &mut tempo, &mut now, 50), 40);
    }

    #[test]
    fn a_frame_recovered_from_the_next_packet_counts_as_late() {
        let (id, start) = (ParticipanteId(1), Instant::now());
        let mut mixer = Mixer::default();
        let mut push = |packet: u32, frames: usize| {
            let samples = vec![0.1; FRAME * frames];
            // O segundo chega 5 ms depois da hora, com o que faltava.
            let late = Duration::from_millis(if frames > 1 { 5 } else { 0 });
            mixer.push(id, &samples, u64::from(packet) * 960, start + PACKET * packet + late);
            mixer.queues[&id].0.prefill
        };
        assert_eq!(push(0, 1), FRAME * 2);
        push(2, 2);
        assert_eq!(push(3, 1), FRAME * 3);
    }

    #[test]
    fn the_mix_sums_with_each_volume() {
        let (a, b) = (ParticipanteId(1), ParticipanteId(2));
        let mut mixer = Mixer::default();
        mixer.gains.insert(b, 0.5);
        mixer.push(a, &[0.2; PREFILL], 0, Instant::now());
        mixer.push(b, &[0.2; PREFILL], 0, Instant::now());
        assert!((next(&mut mixer) - 0.3).abs() < 1e-6);
    }

    /// Um jogo no máximo e uma voz: a onda abaixa inteira, sem perder o topo, e o volume volta.
    #[test]
    fn a_loud_mix_turns_down_instead_of_clipping() {
        let mut mixer = Mixer::default();
        let wave: Vec<f32> = tone(440.0).concat().iter().map(|s| s * 1.6 / 0.3).collect();
        let out: Vec<f32> = wave.iter().map(|s| mixer.limit(*s, 0.0).0).collect();
        let worst = wave.iter().zip(&out).skip(FRAME);
        let worst = worst.map(|(w, o)| (w / 1.6 - o).abs()).fold(0.0, f32::max);
        assert!(worst < 0.02, "a onda mudou de forma: {worst}");
        for _ in 0..RATE {
            mixer.limit(0.5, 0.5);
        }
        assert!(
            (mixer.limit(0.5, 0.5).0 - 0.5).abs() < 0.01,
            "um segundo depois, o volume é o de antes"
        );
    }

    /// Toca `packets` pacotes de 20 ms que chegam na hora; devolve quanto resta na fila, em ms.
    fn play(mixer: &mut Mixer, id: ParticipanteId, packets: usize) -> usize {
        for _ in 0..packets {
            mixer.push_screen(id, &[0.1; FRAME * 2]);
            for _ in 0..FRAME {
                let (l, _) = mixer.next_stereo();
                assert!((l - 0.1).abs() < 1e-3, "o som não falha: {l}");
            }
        }
        mixer.screen[&id].samples.len() / 2 * 1000 / RATE as usize
    }

    #[test]
    fn the_screen_sound_catches_up_after_the_network_chokes() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push_screen(id, &[0.1; FRAME * 4]);
        assert_eq!(play(&mut mixer, id, 50), 40, "no normal, espera 40 ms");
        // 300 ms sem chegar nada, e tudo de uma vez.
        for _ in 0..FRAME * 15 {
            mixer.next_stereo();
        }
        mixer.push_screen(id, &[0.1; FRAME * 2 * 14]);
        assert_eq!(play(&mut mixer, id, 50), 280, "atrasado");
        assert_eq!(play(&mut mixer, id, 500), 40, "10 s depois, de volta ao normal");
    }

    #[test]
    fn a_network_that_keeps_choking_keeps_the_slack() {
        let id = ParticipanteId(1);
        let mut mixer = Mixer::default();
        mixer.push_screen(id, &[0.1; FRAME * 2 * 14]);
        for _ in 0..5 {
            assert_eq!(play(&mut mixer, id, 250), 280);
            // Mais um engasgo, de 240 ms: a folga o cobre, e o som não falha.
            for _ in 0..FRAME * 12 {
                assert!(mixer.next_stereo().0 > 0.0);
            }
            mixer.push_screen(id, &[0.1; FRAME * 2 * 12]);
        }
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
    fn the_log_tells_what_was_lost() {
        let mut encoder = Encoder::new();
        let mut incoming = Incoming::default();
        let mut report = None;
        for i in 0..1500 {
            let packet = encoder.encode(&[0.0; FRAME]).unwrap();
            // Um sozinho, que a cópia salva, e dois seguidos, que perdem o primeiro.
            if !matches!(i, 10 | 20 | 21) {
                incoming.receive((i * FRAME) as u64, &packet);
                report = report.or_else(|| incoming.losses());
            }
        }
        let report = report.unwrap();
        assert_eq!(report, "de 1500 quadros, 3 não chegaram, 1 deles sem recuperação");
        assert_eq!(incoming.losses(), None, "recomeça a conta");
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
        mixer.push(id, &[0.4; PREFILL], 0, Instant::now());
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
        mixer.push(id, &vec![0.1; MAX_QUEUE], 0, Instant::now());
        mixer.push(id, &[0.2; FRAME], 960, Instant::now());
        let queue = &mixer.queues[&id].0;
        assert_eq!(queue.samples.len(), MAX_QUEUE);
        assert!((queue.samples.back().unwrap() - 0.2).abs() < f32::EPSILON);
    }
}
