use std::{sync::Arc, time::Duration};

use axum::http::{HeaderName, HeaderValue};
use sqlx::PgPool;

use crate::{
    auth::{jwt::JwtKeys, refresh::SuccessorKey},
    calls::Calls,
    limit::Limits,
    nexus::Nexus,
    routes::Flashbangs,
    voice::{NoRooms, RoomAdmin, Rooms},
    voice_state::VoiceStates,
    ws::{hub::Hub, ticket::Tickets},
};

/// Quanto a sala de uma chamada privada pode ficar vazia antes de a chamada acabar: o tempo de o
/// app entrar de novo depois de a internet piscar.
pub const EMPTY_ROOM_GRACE: Duration = Duration::from_secs(20);

/// Estado compartilhado entre os handlers. Clonar é barato (tudo pesado está atrás de `Arc`).
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt: Arc<JwtKeys>,
    /// Calcula o próximo refresh token, para repetir a resposta que se perdeu.
    pub refresh_key: Arc<SuccessorKey>,
    pub cookie_secure: bool,
    /// Origens aceitas no upgrade do WebSocket (as mesmas do CORS).
    pub web_origins: Arc<Vec<HeaderValue>>,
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
    pub limits: Arc<Limits>,
    /// Header com o IP do client, escrito por um proxy na frente (ver `limit.rs`).
    pub client_ip_header: Option<HeaderName>,
    /// Código exigido para criar conta. Sem ele, o cadastro é aberto.
    pub signup_code: Option<String>,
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
        web_origins: Vec<HeaderValue>,
        nexus: Option<Nexus>,
        message_ttl_days: u32,
    ) -> Self {
        Self {
            db,
            jwt: Arc::new(JwtKeys::new(jwt_secret.as_bytes())),
            refresh_key: Arc::new(SuccessorKey::new(jwt_secret.as_bytes())),
            cookie_secure,
            web_origins: Arc::new(web_origins),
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
            limits: Arc::default(),
            client_ip_header: None,
            signup_code: None,
            admin_logins: Vec::new(),
            flashbangs: Arc::default(),
            message_ttl_days,
        }
    }
}
