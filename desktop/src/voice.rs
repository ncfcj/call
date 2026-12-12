//! Voz pelo SDK Rust do LiveKit, como o `web/src/voice.rs`. O microfone e a saída são os do
//! Windows (WASAPI), pelo `PlatformAudio`, com o cancelamento de eco, o ganho e a redução de
//! ruído do libwebrtc. O áudio dos outros toca sozinho na saída escolhida.

use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

use api_client::ApiClient;
use call_core::{InputMode, ui::device_options};
use iced::{Subscription, futures::stream};
use livekit::{
    PlatformAudio,
    prelude::{
        LocalAudioTrack, LocalTrack, RemoteTrack, RemoteTrackPublication, RemoteVideoTrack, Room,
        RoomEvent, RoomOptions, TrackPublishOptions, TrackSource,
    },
    webrtc::{
        native::{
            capture_denoise_slow_frames, capture_level_db, set_capture_denoise, set_capture_gated,
            set_capture_threshold_db, set_noise_suppression,
        },
        prelude::RtcVideoTrack,
        stats::{DtlsTransportState, RtcStats},
    },
};
use proto::{ChannelId, GuildId};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::{camera::Camera, screen::Share};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Connected,
    Reconnecting,
    /// Na sala, ouvindo, mas a conexão de envio não abriu: ninguém te ouve.
    NoUplink,
}

/// Alguém na sala do LiveKit, com o estado do microfone.
#[derive(Debug, Clone)]
pub struct Participant {
    /// O id do usuário, como o servidor põe no token.
    pub identity: String,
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
    room: Arc<Room>,
    audio: PlatformAudio,
    /// Se o microfone saiu aberto da entrada.
    mic_open: bool,
    /// Os eventos da sala, até a subscription pegá-los.
    events: Arc<Mutex<Option<UnboundedReceiver<RoomEvent>>>>,
}

impl Handle {
    /// Fecha a sala. Sem isso, os outros veem você na chamada até o LiveKit desistir.
    pub async fn close(self) {
        let _ = self.room.close().await;
    }

    /// Espera a conexão de envio abrir. O `Room::connect` do SDK 0.12 só espera a de recepção, e
    /// o `publish_track` não espera nenhuma: sem esta conferência, quem não consegue enviar
    /// (firewall, antivírus, rede) via "Voz conectada" e ninguém o ouvia.
    pub async fn uplink(self) -> bool {
        for _ in 0..UPLINK_WAIT_SECS {
            if let Ok(stats) = self.room.get_stats().await
                && stats.publisher_stats.iter().any(|s| {
                    matches!(s, RtcStats::Transport(t)
                        if t.transport.dtls_state == Some(DtlsTransportState::Connected))
                })
            {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
        false
    }
}

/// Quanto o [`Handle::uplink`] espera. Numa rede boa, o envio abre em 1 ou 2 s.
const UPLINK_WAIT_SECS: u32 = 15;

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
    Reconnecting,
    Reconnected,
    Disconnected,
    /// Resposta do [`Handle::uplink`]: a conexão de envio abriu (`true`) ou não.
    Uplink(bool),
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
    /// Alguém com áudio na sala: o WebRTC só começa a tocar a saída quando chega o primeiro.
    remote_audio: bool,
    /// A saída acabou de começar a tocar e ainda não teve o dispositivo reaplicado.
    pub playout_started: bool,
    /// A sua tela no ar.
    share: Option<Share>,
    /// A sua câmera no ar.
    camera: Option<Camera>,
    /// De quem é a tela que você assiste (identidade). Só ela é baixada.
    pub watching: Option<String>,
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
            remote_audio: false,
            playout_started: false,
            share: None,
            camera: None,
            watching: None,
        }
    }

    pub fn connected(&mut self, handle: Handle, deafened: bool, volumes: &Volumes) {
        self.mic_open = handle.mic_open;
        self.handle = Some(handle);
        self.status = Status::Connected;
        self.refresh(deafened, volumes);
    }

    /// Relê quem está na sala e aplica o deaf e o volume de cada um, inclusive a quem entrou.
    pub fn refresh(&mut self, deafened: bool, volumes: &Volumes) {
        let Some(handle) = &self.handle else { return };
        // A janela compartilhada fechou: a thread já tirou a faixa.
        self.share = self.share.take().filter(Share::live);
        // A câmera parou sozinha (tirada do USB, bloqueada no Windows): idem.
        self.camera = self.camera.take().filter(Camera::live);
        let local = handle.room.local_participant();
        let mut list = vec![Participant {
            identity: local.identity().to_string(),
            name: local.name(),
            local: true,
            mic: self.mic_open,
            screen: self.share.is_some(),
            screen_audio: self.share.as_ref().is_some_and(|s| s.audio),
            camera: self.camera.is_some(),
        }];
        for remote in handle.room.remote_participants().values() {
            let mut mic = false;
            let mut screen = false;
            let mut screen_audio = false;
            let mut camera = false;
            let identity = remote.identity().to_string();
            for publication in remote.track_publications().values() {
                if publication.source() == TrackSource::Microphone && !publication.is_muted() {
                    mic = true;
                }
                let source = publication.source();
                if matches!(source, TrackSource::Screenshare | TrackSource::ScreenshareAudio) {
                    screen |= source == TrackSource::Screenshare;
                    screen_audio |= source == TrackSource::ScreenshareAudio;
                    // Só a tela assistida (e o som dela) desce. Só quando muda: cada troca gera
                    // um evento.
                    let want = self.watching.as_deref() == Some(identity.as_str());
                    if publication.is_desired() != want {
                        publication.set_subscribed(want);
                    }
                }
                if source == TrackSource::Camera {
                    camera = true;
                    // Todas as câmeras descem: cada uma aparece no bloco da pessoa.
                    if !publication.is_desired() {
                        publication.set_subscribed(true);
                    }
                }
                if let Some(RemoteTrack::Audio(track)) = publication.track() {
                    if deafened {
                        track.disable();
                    } else {
                        track.enable();
                    }
                    // O WebRTC guarda o ganho e o reaplica quando o deaf solta a faixa.
                    let key = match publication.source() {
                        TrackSource::ScreenshareAudio => stream_volume_key(&identity),
                        _ => identity.clone(),
                    };
                    track.rtc_track().set_volume(gain(volumes, &key));
                }
            }
            let name = remote.name();
            list.push(Participant {
                name: if name.is_empty() { identity.clone() } else { name },
                identity,
                local: false,
                mic,
                screen,
                screen_audio,
                camera,
            });
        }
        // Quem você assistia parou de compartilhar (ou saiu).
        if let Some(who) = &self.watching
            && !list.iter().any(|p| &p.identity == who && p.screen)
        {
            self.watching = None;
        }
        self.participants = list;
        let remote_audio = handle.room.remote_participants().values().any(|p| {
            p.track_publications()
                .values()
                .any(|t| matches!(t.track(), Some(RemoteTrack::Audio(_))))
        });
        self.playout_started |= remote_audio && !self.remote_audio;
        self.remote_audio = remote_audio;
    }

    /// Abre ou fecha o microfone pela porta do patch em `vendor/` (issue 04): a captura e a faixa
    /// ficam sempre ligadas. Mutar a faixa deixava chiando, e parar a captura deixava um chiado
    /// curto a cada volta. Os outros veem o mute pelo servidor.
    pub fn set_mic(&mut self, open: bool) {
        if self.handle.is_some() {
            set_capture_gated(!open);
            self.mic_open = open;
        }
    }

    /// A sala, para começar a compartilhar.
    pub fn room(&self) -> Option<Arc<Room>> {
        self.handle.as_ref().map(|h| h.room.clone())
    }

    pub fn sharing(&self) -> bool {
        self.share.as_ref().is_some_and(Share::live)
    }

    /// O seu compartilhamento no ar, para a prévia.
    pub fn share(&self) -> Option<&Share> {
        self.share.as_ref().filter(|s| s.live())
    }

    /// A tela começou (`Some`) ou parou: a anterior para a captura e tira a faixa.
    pub fn set_share(&mut self, share: Option<Share>) {
        if let Some(old) = std::mem::replace(&mut self.share, share) {
            old.stop();
        }
    }

    pub fn camera_on(&self) -> bool {
        self.camera.as_ref().is_some_and(Camera::live)
    }

    /// As câmeras para desenhar nos blocos: a identidade de cada pessoa, uma chave que muda com a
    /// faixa, a faixa e se aparece espelhada (só a sua).
    pub fn camera_tracks(&self) -> Vec<(String, String, RtcVideoTrack, bool)> {
        let Some(handle) = &self.handle else { return Vec::new() };
        let mut list = Vec::new();
        if let Some(camera) = self.camera.as_ref().filter(|c| c.live()) {
            let me = handle.room.local_participant().identity().to_string();
            list.push((me, format!("own-{}", camera.sid), camera.preview.rtc_track(), true));
        }
        for remote in handle.room.remote_participants().values() {
            let identity = remote.identity().to_string();
            for publication in remote.track_publications().values() {
                if publication.source() == TrackSource::Camera
                    && !publication.is_muted()
                    && let Some(RemoteTrack::Video(track)) = publication.track()
                {
                    let key = format!("{identity}-{}", publication.sid());
                    list.push((identity.clone(), key, track.rtc_track(), false));
                }
            }
        }
        list
    }

    /// A câmera ligou (`Some`) ou desligou: a anterior solta a câmera e tira a faixa.
    pub fn set_camera(&mut self, camera: Option<Camera>) {
        if let Some(old) = std::mem::replace(&mut self.camera, camera) {
            old.stop();
        }
    }

    /// A tela que você assiste, quando já chegou: a identidade da faixa (a subscription muda com
    /// ela) e a faixa.
    pub fn watched_track(&self) -> Option<(String, RemoteVideoTrack)> {
        let publication = self.watched_publication()?;
        match publication.track()? {
            RemoteTrack::Video(track) => Some((publication.sid().to_string(), track)),
            RemoteTrack::Audio(_) => None,
        }
    }

    /// A publicação da tela que você assiste: o tamanho que o host manda e a escolha da camada.
    pub fn watched_publication(&self) -> Option<RemoteTrackPublication> {
        let who = self.watching.as_deref()?;
        let handle = self.handle.as_ref()?;
        let remote = handle
            .room
            .remote_participants()
            .into_values()
            .find(|p| p.identity().as_str() == who)?;
        remote.track_publications().into_values().find(|p| {
            p.source() == TrackSource::Screenshare
                && matches!(p.track(), Some(RemoteTrack::Video(_)))
        })
    }

    pub fn audio(&self) -> Option<&PlatformAudio> {
        self.handle.as_ref().map(|h| &h.audio)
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
                    let events = key.handle.events.lock().unwrap().take();
                    stream::unfold(events, |events| async move {
                        let mut events = events?;
                        loop {
                            let event = match events.recv().await? {
                                RoomEvent::ActiveSpeakersChanged { speakers } => Event::Speakers(
                                    speakers.iter().map(|p| p.identity().to_string()).collect(),
                                ),
                                RoomEvent::Reconnecting => Event::Reconnecting,
                                RoomEvent::Reconnected => Event::Reconnected,
                                RoomEvent::Disconnected { .. } => Event::Disconnected,
                                RoomEvent::ParticipantConnected(_)
                                | RoomEvent::ParticipantDisconnected(_)
                                | RoomEvent::TrackSubscribed { .. }
                                | RoomEvent::TrackUnsubscribed { .. }
                                | RoomEvent::TrackPublished { .. }
                                | RoomEvent::TrackUnpublished { .. }
                                | RoomEvent::TrackMuted { .. }
                                | RoomEvent::TrackUnmuted { .. }
                                | RoomEvent::LocalTrackPublished { .. }
                                | RoomEvent::LocalTrackUnpublished { .. }
                                | RoomEvent::ParticipantNameChanged { .. } => Event::Changed,
                                _ => continue,
                            };
                            return Some((event, Some(events)));
                        }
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

/// O ganho que o WebRTC aplica no áudio da pessoa: 1.0 é o original.
fn gain(volumes: &Volumes, identity: &str) -> f64 {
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
    set_capture_threshold_db(f32::from(mode.gate_db()));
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

/// Liga o filtro do modo, com ou sem chamada. Barato quando nada mudou: na chamada, vale chamar a
/// cada segundo, porque o WebRTC regrava a supressão clássica quando publica o microfone.
pub fn set_noise_mode(mode: NoiseMode) {
    set_capture_denoise(mode == NoiseMode::Advanced);
    set_noise_suppression(mode == NoiseMode::Standard);
}

/// Quadros que passaram de 5 ms no RNNoise desde que o app abriu.
pub fn denoise_slow_frames() -> u32 {
    capture_denoise_slow_frames()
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
    capture_level_db()
}

/// Pede o token, abre o microfone e entra na sala.
pub async fn connect(
    api: ApiClient,
    channel: ChannelId,
    mic_open: bool,
    prefs: Prefs,
) -> Result<Handle, String> {
    let token = api.voice_token(channel).await.map_err(|err| err.to_string())?;
    let audio = PlatformAudio::new().map_err(|err| format!("sem áudio no sistema ({err})"))?;
    select_devices(&audio, &prefs);
    // Fechada antes de publicar, a porta faz entrar mudo sem vazar nada.
    set_capture_gated(!mic_open);
    let mic = LocalAudioTrack::create_audio_track("microphone", audio.rtc_source());
    log::info!("voz: entrando na sala em {}", token.url);
    // O dynacast para no host as camadas da tela que ninguém está pedindo.
    let mut options = RoomOptions::default();
    options.dynacast = true;
    let (room, events) = timeout(Box::pin(Room::connect(&token.url, &token.token, options)))
        .await?
        .map_err(|err| err.to_string())?;
    log::info!("voz: na sala; publicando o microfone");
    let publish = TrackPublishOptions { source: TrackSource::Microphone, ..Default::default() };
    let published =
        timeout(room.local_participant().publish_track(LocalTrack::Audio(mic.clone()), publish))
            .await
            .and_then(|res| res.map_err(|err| err.to_string()));
    if let Err(err) = published {
        let _ = room.close().await;
        return Err(format!("o microfone não abriu ({err})"));
    }
    log::info!("voz: conectado");
    Ok(Handle { room: Arc::new(room), audio, mic_open, events: Arc::new(Mutex::new(Some(events))) })
}

/// Sem resposta do LiveKit em 20 s, desiste em vez de ficar conectando para sempre.
async fn timeout<T>(fut: impl Future<Output = T>) -> Result<T, String> {
    tokio::time::timeout(std::time::Duration::from_secs(20), fut)
        .await
        .map_err(|_| "o servidor de voz não respondeu".to_owned())
}

/// Aplica a escolha. Um dispositivo que sumiu (fone desconectado) fica no padrão do sistema.
pub fn select_devices(audio: &PlatformAudio, prefs: &Prefs) {
    select_input(audio, prefs);
    select_output(audio, prefs);
}

/// O SDK só reinicia o dispositivo se ele já estiver rodando; antes disso, só anota a escolha, e
/// às vezes ela não pegava (issue 07). Por isso a chamada reaplica cada um quando ele começa:
/// o microfone quando o envio conecta, a saída quando chega o primeiro áudio de alguém.
pub fn select_input(audio: &PlatformAudio, prefs: &Prefs) {
    let Some(id) = &prefs.input else { return };
    match audio.recording_devices().find(|d| d.id.as_str() == id) {
        Some(device) => match audio.switch_recording_device(&device.id) {
            Ok(()) => log::info!("voz: microfone {}", device.name),
            Err(err) => log::error!("voz: o microfone {} não abriu ({err})", device.name),
        },
        None => log::warn!("voz: o microfone salvo sumiu; fica o padrão do sistema"),
    }
}

pub fn select_output(audio: &PlatformAudio, prefs: &Prefs) {
    let Some(id) = &prefs.output else { return };
    match audio.playout_devices().find(|d| d.id.as_str() == id) {
        Some(device) => match audio.switch_playout_device(&device.id) {
            Ok(()) => log::info!("voz: saída {}", device.name),
            Err(err) => log::error!("voz: a saída {} não abriu ({err})", device.name),
        },
        None => log::warn!("voz: a saída salva sumiu; fica o padrão do sistema"),
    }
}

/// Microfones e saídas, cada lista começando pelo padrão do sistema.
pub fn devices(audio: &PlatformAudio) -> (Vec<Device>, Vec<Device>) {
    let list = |items: Vec<(String, String)>, noun: &str| {
        let refs = items.iter().map(|(id, name)| (id.as_str(), name.as_str()));
        let mut out = vec![Device { id: String::new(), name: "Padrão do sistema".into() }];
        out.extend(device_options(refs, noun).into_iter().map(|(id, name)| Device { id, name }));
        out
    };
    let inputs = audio.recording_devices().map(|d| (d.id.as_str().to_owned(), d.name)).collect();
    let outputs = audio.playout_devices().map(|d| (d.id.as_str().to_owned(), d.name)).collect();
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
