//! A chamada de voz pelo Nexus ([`crate::nexus_voice`]): o microfone e a saída do sistema (pelo
//! `cpal`), com o cancelamento de eco e de ruído do `call-voice`, a tela e a câmera.

use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    hash::{Hash, Hasher},
    sync::Arc,
};

use api_client::ApiClient;
use call_core::{InputMode, ui::device_options};
use cpal::traits::{DeviceTrait, HostTrait};
use iced::{Subscription, futures::stream};
use nexus_cliente::{ParticipanteId, TipoDePublicacao};
use proto::{ChannelId, GuildId};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::{
    camera::Camera,
    nexus_voice, remote,
    screen::{Feed, Share},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Connected,
    Reconnecting,
    /// Na sala, ouvindo, mas a conexão de envio não abriu: ninguém te ouve.
    NoUplink,
}

/// Alguém na sala, com o estado do microfone.
#[derive(Debug, Clone)]
pub struct Participant {
    /// O id do usuário, como o servidor põe no token.
    pub identity: String,
    /// O número da pessoa na sala, de quando ela entrou; `None` é você.
    pub id: Option<ParticipanteId>,
    pub name: String,
    pub local: bool,
    pub mic: bool,
    /// Está compartilhando a tela.
    pub screen: bool,
    /// E o som de uma janela junto.
    pub screen_audio: bool,
    /// Está com a câmera ligada.
    pub camera: bool,
}

/// Um microfone ou uma saída na lista de escolha. `id` vazio é o padrão do sistema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

impl fmt::Display for Device {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

/// Microfone e saída escolhidos (`None` = padrão do sistema).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prefs {
    pub input: Option<String>,
    pub output: Option<String>,
}

/// A sala conectada. As mensagens do iced precisam ser `Clone`, daí o `Arc`.
#[derive(Clone)]
pub struct Handle {
    room: Arc<nexus_voice::Room>,
    /// Se o microfone saiu aberto da entrada.
    mic_open: bool,
}

impl Handle {
    /// Fecha a sala. Sem isso, os outros veem você na chamada até o Nexus perceber.
    pub async fn close(self) {
        self.room.close().await;
    }

    /// Espera a conexão de envio abrir: quem não consegue enviar (firewall, antivírus, rede) vê
    /// o aviso em vez de "Voz conectada" sem ninguém ouvi-lo.
    pub async fn uplink(self) -> bool {
        self.room.uplink().await
    }
}

impl fmt::Debug for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("voice::Handle")
    }
}

/// O que a sala avisa e a tela precisa saber.
#[derive(Debug, Clone)]
pub enum Event {
    /// Entrou ou saiu alguém, ou mudou um microfone: relê a sala.
    Changed,
    Speakers(Vec<String>),
    /// A conexão caiu sem você sair: o app entra de novo sozinho.
    Disconnected,
    /// O servidor tirou você da sala (o motivo vem junto): não volta sozinho.
    Removed(String),
    /// Resposta do [`Handle::uplink`]: a conexão de envio abriu (`true`) ou não.
    Uplink(bool),
    /// O controle remoto mudou.
    Control(remote::News),
    /// Você mudou a sua transmissão pela faixa no alto da tela.
    Change(remote::Change),
}

/// A chamada atual.
pub struct Call {
    /// O servidor do canal de voz; `None` na chamada privada.
    pub guild: Option<GuildId>,
    pub channel: ChannelId,
    pub status: Status,
    pub participants: Vec<Participant>,
    /// Identidades de quem está falando agora.
    pub speaking: HashSet<String>,
    /// Muda a cada entrada; eventos e respostas de uma sala antiga são ignorados.
    pub session: u64,
    handle: Option<Handle>,
    mic_open: bool,
    /// A sua tela no ar.
    share: Option<Share>,
    /// A barra dela no alto da tela ([`sync_bar`](Self::sync_bar)).
    bar: Option<remote::Bar>,
    /// A sua câmera no ar.
    camera: Option<Camera>,
    /// De quem é a tela que você assiste (identidade). Só ela é baixada.
    pub watching: Option<String>,
    /// A conexão com o Nexus caiu sem você sair: o app está entrando de novo sozinho.
    pub rejoin: Option<Rejoin>,
    /// O controle remoto nesta sala.
    pub control: remote::Control,
}

/// A volta para a sala do Nexus depois de a conexão cair. A chamada continua na tela, como
/// "reconectando", até a sala nova abrir.
#[derive(Debug)]
pub struct Rejoin {
    /// Quando caiu a primeira vez.
    pub since: std::time::Instant,
    /// Quantas tentativas já foram.
    pub attempt: u32,
    /// A tela que estava no ar (fonte, com som, qualidade), para voltar a transmitir.
    pub share: Option<(crate::screen::Source, bool, crate::screen::Quality)>,
    /// A câmera estava ligada: liga de novo.
    pub camera: bool,
}

impl Call {
    pub fn new(guild: Option<GuildId>, channel: ChannelId, session: u64) -> Self {
        Self {
            guild,
            channel,
            status: Status::Connecting,
            participants: Vec::new(),
            speaking: HashSet::new(),
            session,
            handle: None,
            mic_open: false,
            share: None,
            bar: None,
            camera: None,
            watching: None,
            rejoin: None,
            control: remote::Control::default(),
        }
    }

    /// A conexão caiu sem você sair: solta a sala antiga (a tela dela para) e espera a da sessão
    /// `session`, com a chamada ainda na tela. Devolve o fechamento da sala antiga.
    pub fn drop_room(&mut self, session: u64) -> impl Future<Output = ()> + Send + 'static {
        self.session = session;
        self.status = Status::Reconnecting;
        self.speaking.clear();
        self.set_share(None);
        self.set_camera(None);
        self.control = remote::Control::default();
        let handle = self.handle.take();
        async move {
            if let Some(handle) = handle {
                handle.close().await;
            }
        }
    }

    pub fn connected(&mut self, handle: Handle, deafened: bool, volumes: &Volumes) {
        self.mic_open = handle.mic_open;
        self.handle = Some(handle);
        self.status = Status::Connected;
        self.refresh(deafened, volumes);
    }

    /// Relê quem está na sala e aplica o deaf e o volume de cada um, inclusive a quem entrou. O
    /// microfone dos outros sempre aparece aberto (o Nexus ainda não conta o mute).
    pub fn refresh(&mut self, deafened: bool, volumes: &Volumes) {
        let Some(room) = self.nexus_room() else { return };
        // A janela compartilhada fechou: a thread já tirou a tela.
        self.share = self.share.take().filter(Share::live);
        // A câmera parou sozinha (tirada do USB, bloqueada no Windows): idem.
        self.camera = self.camera.take().filter(Camera::live);
        room.set_gains(deafened, |key| gain(volumes, key));
        let (identity, name) = room.me();
        let mut list = vec![Participant {
            identity,
            id: None,
            name,
            local: true,
            mic: self.mic_open,
            screen: self.share.is_some(),
            screen_audio: self.share.as_ref().is_some_and(|s| s.audio),
            camera: self.camera_on(),
        }];
        list.extend(room.people().into_iter().map(|p| {
            let has = |tipo| p.publicacoes.iter().any(|x| x.tipo == tipo);
            Participant {
                screen: has(TipoDePublicacao::Tela),
                camera: has(TipoDePublicacao::Camera),
                screen_audio: has(TipoDePublicacao::SomDaTela),
                name: if p.nome.is_empty() { p.identidade.clone() } else { p.nome },
                identity: p.identidade,
                id: Some(p.id),
                local: false,
                mic: true,
            }
        }));
        // Quem você assistia parou de compartilhar (ou saiu).
        if let Some(who) = &self.watching
            && !list.iter().any(|p| &p.identity == who && p.screen)
        {
            self.watching = None;
        }
        self.participants = list;
    }

    /// A sala do Nexus, para compartilhar e filmar por ela.
    pub fn nexus_room(&self) -> Option<Arc<nexus_voice::Room>> {
        self.handle.as_ref().map(|h| h.room.clone())
    }

    /// De onde descem os quadros da tela que você assiste, com uma chave que muda quando a
    /// fonte muda. Também liga o decodificador (só o da tela assistida trabalha) e avisa o Nexus
    /// de quem você assiste: só essa tela desce.
    pub fn watched_feed(&self) -> Option<(String, Feed)> {
        let room = self.nexus_room()?;
        let tap = room.watch(self.watching.as_deref());
        let who = self.watching.clone()?;
        Some((format!("nexus-{who}"), Feed::Tap(tap?)))
    }

    /// Abre ou fecha o microfone: a captura fica sempre ligada (parar e voltar deixava um
    /// chiado curto). Os outros veem o mute pelo servidor.
    pub fn set_mic(&mut self, open: bool) {
        let Some(room) = self.nexus_room() else { return };
        room.set_mic(open);
        self.mic_open = open;
    }

    /// Aplica o microfone e a saída escolhidos na chamada de agora.
    pub fn set_devices(&self, prefs: &Prefs) {
        if let Some(room) = self.nexus_room() {
            room.set_devices(prefs);
        }
    }

    /// Toca um som do quadro de áudios, só aqui.
    pub fn play_sound(&self, samples: Arc<[f32]>) {
        if let Some(room) = self.nexus_room() {
            room.play_sound(samples);
        }
    }

    /// Se dá para compartilhar a tela agora: conectado.
    pub fn can_share(&self) -> bool {
        self.handle.is_some()
    }

    pub fn sharing(&self) -> bool {
        self.share.as_ref().is_some_and(Share::live)
    }

    /// O seu compartilhamento no ar, para a prévia.
    pub fn share(&self) -> Option<&Share> {
        self.share.as_ref().filter(|s| s.live())
    }

    /// A tela começou (`Some`) ou parou: a anterior para a captura e sai da sala.
    pub fn set_share(&mut self, share: Option<Share>) {
        let target = |s: &Option<Share>| s.as_ref().map(|s| s.source.target());
        let same = self.share.is_some() && target(&self.share) == target(&share);
        if !same {
            self.control.withdraw_offer();
        }
        if let Some(room) = self.nexus_room() {
            // O controle vai junto com a troca. Se ele ainda estava abrindo, a permissão era para o
            // que estava no ar.
            let follows = share.as_ref().is_some_and(|s| room.show_on_air(s.on_air()));
            if self.control.hosting() && !same && !follows {
                room.take_back();
            }
        }
        if let Some(old) = std::mem::replace(&mut self.share, share) {
            old.stop();
        }
        self.announce_control();
    }

    /// Abre, atualiza ou fecha a barra da transmissão, que a muda ou para sem abrir o app. Com
    /// alguém controlando, quem está no alto da tela é a faixa do controle.
    pub fn sync_bar(&mut self) {
        let on_air = self.share().filter(|_| !self.control.hosting()).map(Share::on_air);
        match (on_air, &self.bar) {
            (Some(on_air), Some(bar)) => bar.show_on_air(on_air),
            (Some(on_air), None) => self.bar = self.nexus_room().map(|room| room.bar(on_air)),
            (None, _) => self.bar = None,
        }
    }

    /// O que você tem no ar, para outra pessoa controlar.
    pub fn shared_target(&self) -> Option<remote::Target> {
        self.share().map(|s| s.source.target())
    }

    /// Diz à sala que a sua tela ou janela pode ser controlada.
    pub fn announce_control(&self) {
        if self.share().is_some()
            && let Some(room) = self.nexus_room()
        {
            room.set_controllable(true);
        }
    }

    /// Quem é `id` na sala, pelo nome.
    pub fn name_of(&self, id: ParticipanteId) -> String {
        let person = self.participants.iter().find(|p| p.id == Some(id));
        person.map_or_else(|| "alguém".to_owned(), |p| p.name.clone())
    }

    /// De quem é a tela que você assiste.
    pub fn watched(&self) -> Option<&Participant> {
        let who = self.watching.as_ref()?;
        self.participants.iter().find(|p| &p.identity == who)
    }

    /// Quem leva o seu mouse, se você controla o computador da tela que assiste.
    pub fn guest(&self) -> Option<Arc<remote::Guest>> {
        let host = self.watched()?.id?;
        self.control.controls(host).then(|| self.nexus_room()?.guest()).flatten()
    }

    /// Dá para ligar a câmera: conectado.
    pub fn can_film(&self) -> bool {
        self.handle.is_some()
    }

    pub fn camera_on(&self) -> bool {
        self.camera.as_ref().is_some_and(Camera::live)
    }

    /// As câmeras para desenhar nos blocos: a identidade de cada pessoa, uma chave que muda com a
    /// câmera, de onde descem os quadros e se é a sua (espelhada). Também liga os decodificadores
    /// das câmeras dos outros.
    pub fn camera_tracks(&self) -> Vec<(String, String, Feed, bool)> {
        let Some(room) = self.nexus_room() else { return Vec::new() };
        let mut list = Vec::new();
        if let Some(camera) = self.camera.as_ref().filter(|c| c.live()) {
            let (me, _) = room.me();
            list.push((me, format!("own-{}", camera.sid), camera.preview.feed(), true));
        }
        for (identity, id, tap) in room.cameras() {
            let key = format!("nexus-{identity}-{id}");
            list.push((identity, key, Feed::Tap(tap), false));
        }
        list
    }

    /// A câmera ligou (`Some`) ou desligou: a anterior solta a câmera e sai da sala.
    pub fn set_camera(&mut self, camera: Option<Camera>) {
        if let Some(old) = std::mem::replace(&mut self.camera, camera) {
            old.stop();
        }
    }

    pub fn close(self) -> impl Future<Output = ()> + Send + 'static {
        if let Some(share) = &self.share {
            share.stop();
        }
        if let Some(camera) = &self.camera {
            camera.stop();
        }
        let handle = self.handle;
        async move {
            if let Some(handle) = handle {
                handle.close().await;
            }
        }
    }

    pub fn subscription(&self) -> Subscription<Event> {
        match &self.handle {
            Some(handle) => Subscription::run_with(
                Key { session: self.session, handle: handle.clone() },
                |key| {
                    stream::unfold(key.handle.room.take_events(), |events| async move {
                        let mut events: UnboundedReceiver<Event> = events?;
                        let event = events.recv().await?;
                        Some((event, Some(events)))
                    })
                },
            ),
            None => Subscription::none(),
        }
    }
}

/// Volume de cada pessoa, em %, pela identidade (o id do usuário). Quem não está aqui fica em
/// 100%.
pub type Volumes = BTreeMap<String, u16>;

pub const VOLUME_MAX: u16 = 200;

/// O volume do som da transmissão de alguém fica no mesmo mapa, separado do da voz.
pub fn stream_volume_key(identity: &str) -> String {
    format!("{identity}:tela")
}

/// O volume do quadro de áudios no mesmo mapa; só ele para em 100%.
pub const BOARD_VOLUME_KEY: &str = "quadro";
/// Idem, a da música da sala.
pub const MUSIC_VOLUME_KEY: &str = "musica";

/// O ganho aplicado no áudio da pessoa: 1.0 é o original.
pub fn gain(volumes: &Volumes, identity: &str) -> f64 {
    f64::from(volumes.get(identity).copied().unwrap_or(100).min(VOLUME_MAX)) / 100.0
}

/// Uma subscription por sala.
struct Key {
    session: u64,
    handle: Handle,
}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.session.hash(state);
    }
}

/// Aplica o limiar do modo na porta do microfone (spec `limiar-do-microfone`). Abaixo dele os
/// quadros são descartados; sempre aberto e no Push-to-Talk, tudo passa.
pub fn set_input_mode(mode: InputMode) {
    call_voice::set_threshold_db(mode.gate_db());
}

/// O cancelamento de ruído do microfone (spec `cancelamento-de-ruido`), `noise=` no config.txt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NoiseMode {
    Off,
    /// A supressão clássica do WebRTC.
    Standard,
    /// O RNNoise, depois do cancelamento de eco, no lugar da clássica.
    #[default]
    Advanced,
}

impl NoiseMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::Standard, Self::Advanced];

    pub fn encode(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Standard => "standard",
            Self::Advanced => "advanced",
        }
    }

    pub fn decode(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.encode() == value)
    }
}

impl fmt::Display for NoiseMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Off => "Desligado",
            Self::Standard => "Padrão",
            Self::Advanced => "Avançado",
        })
    }
}

/// Liga o filtro do modo, com ou sem chamada. Barato quando nada mudou.
pub fn set_noise_mode(mode: NoiseMode) {
    call_voice::set_noise(match mode {
        NoiseMode::Off => call_voice::Noise::Off,
        NoiseMode::Standard => call_voice::Noise::Standard,
        NoiseMode::Advanced => call_voice::Noise::Advanced,
    });
}

/// Quadros que passaram de 5 ms no RNNoise desde que o app abriu.
pub fn denoise_slow_frames() -> u32 {
    call_voice::slow_frames()
}

/// Decide a volta automática para o Padrão: o RNNoise atrasando a thread de áudio em
/// [`Overload::LIMIT`] quadros dentro de [`Overload::WINDOW`].
#[derive(Debug, Default)]
pub struct Overload {
    /// A contagem de quadros lentos a cada verificação, da mais antiga à mais nova.
    marks: std::collections::VecDeque<(std::time::Instant, u32)>,
}

impl Overload {
    const LIMIT: u32 = 20;
    const WINDOW: std::time::Duration = std::time::Duration::from_secs(10);

    /// `slow` é o total de [`denoise_slow_frames`] agora. `true`: hora de voltar para o Padrão.
    pub fn check(&mut self, now: std::time::Instant, slow: u32) -> bool {
        while self.marks.front().is_some_and(|(at, _)| now.duration_since(*at) > Self::WINDOW) {
            self.marks.pop_front();
        }
        self.marks.push_back((now, slow));
        let oldest = self.marks.front().map_or(slow, |(_, n)| *n);
        if slow.saturating_sub(oldest) >= Self::LIMIT {
            self.marks.clear();
            return true;
        }
        false
    }
}

/// O nível do microfone na chamada, em dBFS, medido na porta (antes do mute e do limiar).
pub fn mic_level_db() -> f32 {
    call_voice::mic_level_db()
}

/// Pede o token, abre o microfone e a saída e entra na sala do Nexus. Quem você é vai na lista
/// da chamada (o Nexus só conta os outros).
pub async fn connect(
    api: ApiClient,
    channel: ChannelId,
    mic_open: bool,
    prefs: Prefs,
    identity: String,
    name: String,
) -> Result<Handle, String> {
    let room = nexus_voice::connect(api, channel, mic_open, prefs, identity, name).await?;
    Ok(Handle { room: Arc::new(room), mic_open })
}

/// Microfones e saídas, cada lista começando pelo padrão do sistema. O id é o do Windows, o
/// mesmo que a chamada e o teste do microfone procuram.
pub fn devices() -> (Vec<Device>, Vec<Device>) {
    let list = |items: Vec<(String, String)>, noun: &str| {
        let refs = items.iter().map(|(id, name)| (id.as_str(), name.as_str()));
        let mut out = vec![Device { id: String::new(), name: "Padrão do sistema".into() }];
        out.extend(device_options(refs, noun).into_iter().map(|(id, name)| Device { id, name }));
        out
    };
    let named = |d: cpal::Device| {
        let id = d.id().ok()?.id().to_owned();
        let name = d.description().map(|d| d.name().to_owned()).unwrap_or_default();
        Some((id, name))
    };
    let host = cpal::default_host();
    let inputs = host.input_devices().map(|d| d.filter_map(named).collect()).unwrap_or_default();
    let outputs = host.output_devices().map(|d| d.filter_map(named).collect()).unwrap_or_default();
    (list(inputs, "Microfone"), list(outputs, "Saída"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_is_the_volume_over_100_and_stops_at_200() {
        let volumes: Volumes =
            [("a".to_owned(), 0), ("b".to_owned(), 150), ("c".to_owned(), 900)].into();
        assert!((gain(&volumes, "a") - 0.0).abs() < f64::EPSILON);
        assert!((gain(&volumes, "b") - 1.5).abs() < f64::EPSILON);
        assert!((gain(&volumes, "c") - 2.0).abs() < f64::EPSILON);
        assert!((gain(&volumes, "ninguém") - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn noise_mode_round_trips() {
        for mode in NoiseMode::ALL {
            assert_eq!(NoiseMode::decode(mode.encode()), Some(mode));
        }
        assert_eq!(NoiseMode::decode("x"), None);
        assert_eq!(NoiseMode::default(), NoiseMode::Advanced);
    }

    #[test]
    fn overload_needs_20_slow_frames_within_10_s() {
        let t0 = std::time::Instant::now();
        let at = |s: u64| t0 + std::time::Duration::from_secs(s);
        let mut o = Overload::default();
        assert!(!o.check(at(0), 100), "o que já tinha antes não conta");
        assert!(!o.check(at(5), 119));
        assert!(o.check(at(10), 120), "20 em 10 s");
        assert!(!o.check(at(11), 120), "recomeça depois de voltar");

        let mut o = Overload::default();
        assert!(!o.check(at(0), 0));
        assert!(!o.check(at(11), 19));
        assert!(!o.check(at(22), 38), "19 a cada 11 s não chega lá");
    }
}
