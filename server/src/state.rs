use std::{sync::Arc, time::Duration};

use axum::http::HeaderName;
use sqlx::PgPool;
use tokio::sync::Semaphore;

use crate::{
    auth::{code::CodeKey, jwt::JwtKeys, refresh::SuccessorKey},
    calls::Calls,
    config::Caps,
    error::{AppError, AppResult},
    limit::Limits,
    mail::Mailer,
    music::Players,
    nexus::Nexus,
    routes::Flashbangs,
    voice::{NoRooms, RoomAdmin, Rooms},
    voice_state::VoiceStates,
    ws::{hub::Hub, ticket::Tickets},
};

/// Quanto a sala de uma chamada privada pode ficar vazia antes de a chamada acabar: o tempo de o
/// app entrar de novo depois de a internet piscar.
pub const EMPTY_ROOM_GRACE: Duration = Duration::from_secs(20);

/// Quantas músicas o servidor recebe ao mesmo tempo: cada uma ocupa até 9,6 MB de memória.
const MUSIC_UPLOADS: usize = 3;

/// Quantos envios de arquivo pequenos (sons, quadro de áudios, flashbang) o servidor recebe ao
/// mesmo tempo. Cada corpo fica inteiro na memória enquanto chega (no máximo 2 MB, a flashbang),
/// então o pior caso é este número vezes o maior corpo. Ver [`crate::upload`].
const FILE_UPLOADS: usize = 8;

/// Quantas fotos de perfil e banners o servidor recebe ao mesmo tempo: cada um ocupa até 576 KB
/// antes de virar JPEG.
const PICTURE_UPLOADS: usize = 8;

/// Quantas imagens das mensagens o servidor recebe ao mesmo tempo: cada uma ocupa até 5 MB
/// ao chegar, e outro tanto ao ser guardada.
const IMAGE_UPLOADS: usize = 4;

/// Estado compartilhado entre os handlers. Clonar é barato (tudo pesado está atrás de `Arc`).
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt: Arc<JwtKeys>,
    /// Calcula o próximo refresh token, para repetir a resposta que se perdeu.
    pub refresh_key: Arc<SuccessorKey>,
    /// Confere os códigos mandados por e-mail.
    pub code_key: Arc<CodeKey>,
    /// Quem leva os e-mails. Sem ele, as contas funcionam só com a senha, sem código nem e-mail.
    pub mailer: Option<Arc<dyn Mailer>>,
    pub cookie_secure: bool,
    pub tickets: Arc<Tickets>,
    pub hub: Arc<Hub>,
    /// O Nexus (voz, tela e câmera). Sem ele, não há chamada.
    pub nexus: Option<Arc<Nexus>>,
    /// Quem tira as pessoas das salas: o próprio Nexus, ou um de mentira nos testes.
    pub rooms: Arc<dyn RoomAdmin>,
    /// Quem está em cada sala do Nexus (canais de voz e chamadas privadas).
    pub rooms_presence: Arc<Rooms>,
    /// Por quanto tempo a sala de uma chamada privada pode ficar vazia antes de a chamada acabar.
    pub empty_room_grace: Duration,
    pub voice_states: Arc<VoiceStates>,
    /// Chamadas privadas tocando ou atendidas.
    pub calls: Arc<Calls>,
    /// O player de música de cada canal de voz.
    pub players: Arc<Players>,
    /// As vagas de envio de música.
    pub music_uploads: Arc<Semaphore>,
    /// As vagas de envio de arquivo pequeno (sons, quadro de áudios, flashbang): bufferizar o corpo
    /// de um envio exige uma vaga, para a memória não estourar com muitos envios ao mesmo tempo.
    pub uploads: Arc<Semaphore>,
    /// As vagas para receber uma foto de perfil ou um banner.
    pub picture_uploads: Arc<Semaphore>,
    /// As vagas para receber uma imagem de mensagem.
    pub image_uploads: Arc<Semaphore>,
    /// A vez de refazer uma imagem: uma só, que ocupa dezenas de MB.
    pub image_turn: Arc<Semaphore>,
    pub limits: Arc<Limits>,
    /// Quantos servidores e canais cada pessoa pode ter, e o espaço das músicas.
    pub caps: Caps,
    /// Header com o IP do client, escrito por um proxy na frente (ver `limit.rs`).
    pub client_ip_header: Option<HeaderName>,
    /// Os logins dos administradores do Call. Vazia, ninguém é.
    pub admin_logins: Vec<String>,
    /// As imagens das flashbangs esperando o download.
    pub flashbangs: Arc<Flashbangs>,
    /// Prazo das mensagens, para o client avisar até onde vai o histórico.
    pub message_ttl_days: u32,
}

impl AppState {
    pub fn new(
        db: PgPool,
        jwt_secret: &str,
        cookie_secure: bool,
        nexus: Option<Nexus>,
        message_ttl_days: u32,
    ) -> Self {
        Self {
            db,
            jwt: Arc::new(JwtKeys::new(jwt_secret.as_bytes())),
            refresh_key: Arc::new(SuccessorKey::new(jwt_secret.as_bytes())),
            code_key: Arc::new(CodeKey::new(jwt_secret.as_bytes())),
            mailer: None,
            cookie_secure,
            tickets: Arc::new(Tickets::new()),
            hub: Arc::new(Hub::new()),
            rooms: match &nexus {
                Some(nexus) => Arc::new(nexus.clone()),
                None => Arc::new(NoRooms),
            },
            nexus: nexus.map(Arc::new),
            rooms_presence: Arc::default(),
            empty_room_grace: EMPTY_ROOM_GRACE,
            voice_states: Arc::new(VoiceStates::new()),
            calls: Arc::default(),
            players: Arc::default(),
            music_uploads: Arc::new(Semaphore::new(MUSIC_UPLOADS)),
            uploads: Arc::new(Semaphore::new(FILE_UPLOADS)),
            picture_uploads: Arc::new(Semaphore::new(PICTURE_UPLOADS)),
            image_uploads: Arc::new(Semaphore::new(IMAGE_UPLOADS)),
            image_turn: Arc::new(Semaphore::new(1)),
            limits: Arc::default(),
            caps: Caps::default(),
            client_ip_header: None,
            admin_logins: Vec::new(),
            flashbangs: Arc::default(),
            message_ttl_days,
        }
    }

    /// Quem manda os e-mails, para o que não funciona sem eles.
    pub fn mailer(&self) -> AppResult<&Arc<dyn Mailer>> {
        self.mailer.as_ref().ok_or(AppError::Validation("este servidor ainda não manda e-mails"))
    }
}
