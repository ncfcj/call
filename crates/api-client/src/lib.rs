//! Cliente REST e WebSocket do call-server, usado pelos apps do Windows e do Android.
//!
//! O access token fica só na memória. O refresh token fica no cookie que o servidor define, e o
//! cliente o guarda: [`ApiClient::refresh_cookie`] e [`ApiClient::restore_refresh_cookie`] o levam
//! para fora e de volta, para a sessão sobreviver a fechar o app. Quando a API responde 401, o
//! cliente tenta um refresh e repete a chamada uma vez.

pub mod ws;

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use proto::{
    Account, AuthResponse, AvatarId, ChangeDisplayNameRequest, ChangeEmailRequest,
    ChangeLoginRequest, ChangePasswordRequest, ChangeUsernameRequest, Channel, ChannelId,
    ChannelRestriction, CodeSent, CreateChannelRequest, CreateGuildRequest, CreateInviteRequest,
    CreateMessageRequest, Dm, ErrorResponse, FlashId, ForgotPasswordRequest, FriendRequest, Guild,
    GuildId, GuildSound, HealthResponse, ImageId, Invite, LoginRequest, MarkReadRequest, Member,
    Message, MessageId, MessageImage, MessagesQuery, MusicCommand, MusicTrack, MySounds,
    OpenDmRequest, Profile, ProfileDetails, ReadState, RegisterRequest, Relationship,
    RenameSoundRequest, ResendCodeRequest, ResetPasswordRequest, Role, Session, SetRoleRequest,
    SetStatusRequest, SoundId, SoundKind, Status, TimeoutDuration, TimeoutRequest, TrackId,
    TransferOwnershipRequest, UpdateMessageRequest, UpdateModerationRequest, User, UserId,
    VerifyCodeRequest, VoiceTokenResponse, WsTicketResponse, auth::DEVICE_HEADER,
};
use reqwest::{Method, StatusCode, header::HeaderValue};
use serde::{Serialize, de::DeserializeOwned};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("falha de rede: {0}")]
    Network(#[from] reqwest::Error),
    /// A API recusou o pedido; `message` é o texto para mostrar ao usuário.
    #[error("{}", .body.message)]
    Api { status: u16, body: ErrorResponse },
    #[error("a API respondeu {0}")]
    Status(u16),
}

impl ApiError {
    /// A sessão acabou (refresh recusado): a UI deve voltar para o login.
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, Self::Api { status: 401, .. } | Self::Status(401))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// O que a senha (ou o cadastro) rendeu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A sessão está aberta.
    Open(User),
    /// Falta o código que foi para o e-mail: [`ApiClient::verify`].
    Code(CodeSent),
}

/// Avisado a cada troca do cookie de refresh (ver [`ApiClient::on_session_change`]).
type SessionWatcher = Arc<dyn Fn(Option<String>) + Send + Sync>;

/// Quanto esperar para conectar, e por mais um pedaço da resposta. Sem isto, uma rede que some no
/// meio de um pedido o deixa esperando para sempre.
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
/// Num envio, a espera da resposta conta desde o começo do corpo: uma música de 10 min (9,6 MB)
/// precisa de folga numa internet lenta.
const UPLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// Onde [`ApiClient::video_title`] pergunta.
pub const YOUTUBE: &str = "https://www.youtube.com";

#[derive(Clone)]
pub struct ApiClient {
    base_url: String,
    http: reqwest::Client,
    uploads: reqwest::Client,
    token: Arc<Mutex<Option<String>>>,
    /// Um refresh por vez: dois com o mesmo cookie fazem o servidor recusar o segundo, e a sessão
    /// cairia sem motivo quando o access token vence com vários pedidos no ar.
    refreshing: Arc<futures::lock::Mutex<()>>,
    cookies: Arc<reqwest::cookie::Jar>,
    session_watcher: Arc<Mutex<Option<SessionWatcher>>>,
    email_required: Arc<AtomicBool>,
    device: Option<HeaderValue>,
}

/// Só o endereço: o token e os cookies não vão para nenhum log.
impl std::fmt::Debug for ApiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiClient").field("base_url", &self.base_url).finish_non_exhaustive()
    }
}

impl ApiClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        let base_url = base_url.into().trim_end_matches('/').to_owned();
        let cookies = Arc::new(reqwest::cookie::Jar::default());
        let client = |read_timeout| {
            let http = reqwest::Client::builder()
                .cookie_provider(cookies.clone())
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(read_timeout);
            #[cfg(target_os = "android")]
            let http = http.tls_certs_only(
                webpki_root_certs::TLS_SERVER_ROOT_CERTS
                    .iter()
                    .filter_map(|der| reqwest::Certificate::from_der(der).ok()),
            );
            http.build().expect("cliente HTTP com a configuração padrão")
        };
        Self {
            base_url,
            http: client(READ_TIMEOUT),
            uploads: client(UPLOAD_TIMEOUT),
            token: Arc::default(),
            refreshing: Arc::default(),
            cookies,
            session_watcher: Arc::default(),
            email_required: Arc::default(),
            device: None,
        }
    }

    /// O nome deste aparelho, que a pessoa vê na lista de sessões da conta.
    #[must_use]
    pub fn with_device(mut self, name: &str) -> Self {
        self.device = HeaderValue::from_bytes(name.as_bytes()).ok();
        self
    }

    fn auth_url(&self) -> Option<reqwest::Url> {
        format!("{}/auth/refresh", self.base_url).parse().ok()
    }

    /// O cookie de refresh atual (`refresh_token=...`), para guardar fora do app. `None` sem
    /// sessão: o logout e um refresh recusado o apagam.
    pub fn refresh_cookie(&self) -> Option<String> {
        use reqwest::cookie::CookieStore;
        let value = self.cookies.cookies(&self.auth_url()?)?;
        value.to_str().ok().map(str::to_owned)
    }

    /// Devolve ao cliente um cookie lido de [`Self::refresh_cookie`]; depois, chame
    /// [`Self::refresh`].
    pub fn restore_refresh_cookie(&self, cookie: &str) {
        if let Some(url) = self.auth_url() {
            self.cookies.add_cookie_str(&format!("{cookie}; Path=/auth"), &url);
        }
    }

    /// `watcher` recebe o cookie de refresh logo depois de cada troca (entrar, renovar e sair, com
    /// `None`), antes de a chamada que o trocou devolver. O servidor derruba a sessão se um cookie
    /// já usado reaparecer, então quem o guarda precisa guardar o novo na hora.
    pub fn on_session_change(&self, watcher: impl Fn(Option<String>) + Send + Sync + 'static) {
        *self.session_watcher.lock().unwrap() = Some(Arc::new(watcher));
    }

    /// O cookie pode ter mudado: avisa quem o guarda.
    fn session_changed(&self) {
        let watcher = self.session_watcher.lock().unwrap().clone();
        if let Some(watcher) = watcher {
            watcher(self.refresh_cookie());
        }
    }

    /// Já entrou nesta execução. Com o cookie de uma sessão salva, só depois do
    /// [`Self::refresh`].
    pub fn signed_in(&self) -> bool {
        self.token().is_some()
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn set_token(&self, token: Option<String>) {
        *self.token.lock().unwrap() = token;
    }

    fn token(&self) -> Option<String> {
        self.token.lock().unwrap().clone()
    }

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        let req = self.http.request(method, format!("{}{path}", self.base_url));
        match &self.device {
            Some(device) if path.starts_with("/auth/") => req.header(DEVICE_HEADER, device),
            _ => req,
        }
    }

    /// Envia e devolve a resposta bruta. Erros HTTP viram `ApiError::Api`.
    async fn send_once(
        &self,
        method: Method,
        path: &str,
        body: Option<&(impl Serialize + ?Sized)>,
    ) -> ApiResult<reqwest::Response> {
        let mut req = self.request(method.clone(), path);
        if let Some(token) = self.token() {
            req = req.bearer_auth(token);
        }
        if let Some(body) = body {
            req = req.json(body);
        }
        answer(&method, path, req).await
    }

    /// Como o [`Self::send`], com o corpo bruto (o PCM de um som, uma música).
    async fn send_bytes(
        &self,
        method: Method,
        path: &str,
        body: Vec<u8>,
    ) -> ApiResult<reqwest::Response> {
        self.retrying(|| {
            let mut req = self.uploads.request(method.clone(), format!("{}{path}", self.base_url));
            if let Some(token) = self.token() {
                req = req.bearer_auth(token);
            }
            let req = req
                .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
                .body(body.clone());
            answer(&method, path, req)
        })
        .await
    }

    /// Chamada autenticada: num 401, tenta um refresh e repete uma vez.
    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&(impl Serialize + ?Sized)>,
    ) -> ApiResult<reqwest::Response> {
        self.retrying(|| self.send_once(method.clone(), path, body)).await
    }

    /// Faz `attempt`; num 401 com sessão, renova o token e faz de novo, uma vez.
    async fn retrying<F, Fut>(&self, attempt: F) -> ApiResult<reqwest::Response>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = ApiResult<reqwest::Response>>,
    {
        let used = self.token();
        match attempt().await {
            Err(err) if err.is_unauthorized() && used.is_some() => {
                let _one_at_a_time = self.refreshing.lock().await;
                // Outro pedido já renovou enquanto este esperava: só repete com o token novo.
                if self.token() == used {
                    self.refresh().await?;
                }
                attempt().await
            }
            other => other,
        }
    }

    async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&(impl Serialize + ?Sized)>,
    ) -> ApiResult<T> {
        Ok(self.send(method, path, body).await?.json().await?)
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> ApiResult<T> {
        self.json(Method::GET, path, None::<&()>).await
    }

    /// `GET /health`
    pub async fn health(&self) -> ApiResult<HealthResponse> {
        self.get("/health").await
    }

    // --- Autenticação -----------------------------------------------------------------------

    /// Guarda a sessão da resposta e avisa do cookie novo.
    async fn open_session(&self, resp: reqwest::Response) -> ApiResult<User> {
        self.session_changed();
        let auth: AuthResponse = resp.json().await?;
        self.set_token(Some(auth.access_token));
        self.email_required.store(auth.email_required, Ordering::Relaxed);
        Ok(auth.user)
    }

    /// A conta não tem e-mail e o servidor pede um, pela última resposta de entrar ou renovar.
    pub fn email_required(&self) -> bool {
        self.email_required.load(Ordering::Relaxed)
    }

    async fn enter(&self, path: &str, req: &impl Serialize) -> ApiResult<Entry> {
        let resp = self.send_once(Method::POST, path, Some(req)).await?;
        if resp.status() == StatusCode::ACCEPTED {
            return Ok(Entry::Code(resp.json().await?));
        }
        self.open_session(resp).await.map(Entry::Open)
    }

    /// `POST /auth/register`
    pub async fn register(&self, req: &RegisterRequest) -> ApiResult<Entry> {
        self.enter("/auth/register", req).await
    }

    /// `POST /auth/login`
    pub async fn login(&self, req: &LoginRequest) -> ApiResult<Entry> {
        self.enter("/auth/login", req).await
    }

    /// `POST /auth/verify`: o código de [`Entry::Code`] abre a sessão.
    pub async fn verify(&self, req: &VerifyCodeRequest) -> ApiResult<User> {
        let resp = self.send_once(Method::POST, "/auth/verify", Some(req)).await?;
        self.open_session(resp).await
    }

    /// `POST /auth/resend`: outro código para o mesmo desafio.
    pub async fn resend_code(&self, req: &ResendCodeRequest) -> ApiResult<()> {
        self.send_once(Method::POST, "/auth/resend", Some(req)).await.map(drop)
    }

    /// `POST /auth/password/forgot`: a resposta é a mesma, exista a conta ou não.
    pub async fn forgot_password(&self, req: &ForgotPasswordRequest) -> ApiResult<CodeSent> {
        Ok(self.send_once(Method::POST, "/auth/password/forgot", Some(req)).await?.json().await?)
    }

    /// `POST /auth/password/reset`: troca a senha e entra.
    pub async fn reset_password(&self, req: &ResetPasswordRequest) -> ApiResult<User> {
        let resp = self.send_once(Method::POST, "/auth/password/reset", Some(req)).await?;
        self.open_session(resp).await
    }

    /// `POST /auth/refresh`: troca o cookie por um access token novo. Ao abrir o app, é o que
    /// diz se ainda existe uma sessão.
    pub async fn refresh(&self) -> ApiResult<User> {
        let path = "/auth/refresh";
        let failed = |err: &ApiError| log_failure(&Method::POST, path, err);
        let sent = self.request(Method::POST, path).send().await;
        let resp = sent.map_err(ApiError::from).inspect_err(failed)?;
        if resp.status().is_success() {
            return self.open_session(resp).await;
        }
        self.session_changed();
        if resp.status() == StatusCode::UNAUTHORIZED {
            self.set_token(None);
        }
        Err(ApiError::Status(resp.status().as_u16())).inspect_err(failed)
    }

    /// `POST /auth/logout`
    pub async fn logout(&self) -> ApiResult<()> {
        let result = self.send_once(Method::POST, "/auth/logout", None::<&()>).await;
        self.set_token(None);
        self.session_changed();
        result.map(drop)
    }

    // --- Conta ------------------------------------------------------------------------------

    /// `GET /users/@me/account`
    pub async fn account(&self) -> ApiResult<Account> {
        self.get("/users/@me/account").await
    }

    /// `PUT /users/@me/display-name`
    pub async fn change_display_name(&self, req: &ChangeDisplayNameRequest) -> ApiResult<User> {
        self.json(Method::PUT, "/users/@me/display-name", Some(req)).await
    }

    /// `PUT /users/@me/username`: o `@`.
    pub async fn change_username(&self, req: &ChangeUsernameRequest) -> ApiResult<User> {
        self.json(Method::PUT, "/users/@me/username", Some(req)).await
    }

    /// `PUT /users/@me/login`
    pub async fn change_login(&self, req: &ChangeLoginRequest) -> ApiResult<Account> {
        self.json(Method::PUT, "/users/@me/login", Some(req)).await
    }

    /// `PUT /users/@me/email`: manda o código para o endereço novo.
    pub async fn change_email(&self, req: &ChangeEmailRequest) -> ApiResult<CodeSent> {
        self.json(Method::PUT, "/users/@me/email", Some(req)).await
    }

    /// `POST /users/@me/email/verify`: o e-mail novo passa a valer.
    pub async fn verify_email(&self, req: &VerifyCodeRequest) -> ApiResult<Account> {
        let account = self.json(Method::POST, "/users/@me/email/verify", Some(req)).await?;
        self.email_required.store(false, Ordering::Relaxed);
        Ok(account)
    }

    /// `PUT /users/@me/password`: as outras sessões acabam.
    pub async fn change_password(&self, req: &ChangePasswordRequest) -> ApiResult<()> {
        self.send(Method::PUT, "/users/@me/password", Some(req)).await.map(drop)
    }

    /// `GET /users/@me/sessions`
    pub async fn sessions(&self) -> ApiResult<Vec<Session>> {
        self.get("/users/@me/sessions").await
    }

    /// `DELETE /users/@me/sessions/{id}`
    pub async fn end_session(&self, session: Uuid) -> ApiResult<()> {
        let path = format!("/users/@me/sessions/{session}");
        self.send(Method::DELETE, &path, None::<&()>).await.map(drop)
    }

    /// `DELETE /users/@me/sessions`: encerra todas, menos esta.
    pub async fn end_other_sessions(&self) -> ApiResult<()> {
        self.send(Method::DELETE, "/users/@me/sessions", None::<&()>).await.map(drop)
    }

    // --- Servidores e canais ----------------------------------------------------------------

    pub async fn my_guilds(&self) -> ApiResult<Vec<Guild>> {
        self.get("/users/@me/guilds").await
    }

    pub async fn create_guild(&self, name: &str) -> ApiResult<Guild> {
        let body = CreateGuildRequest { name: name.to_owned() };
        self.json(Method::POST, "/guilds", Some(&body)).await
    }

    pub async fn join_invite(&self, code: &str) -> ApiResult<Guild> {
        self.json(Method::POST, &format!("/invites/{}", code.trim()), None::<&()>).await
    }

    /// `POST /guilds/{id}/invites`: gera um convite (só o dono e os moderadores).
    pub async fn create_invite(
        &self,
        guild: GuildId,
        req: &CreateInviteRequest,
    ) -> ApiResult<Invite> {
        self.json(Method::POST, &format!("/guilds/{guild}/invites"), Some(req)).await
    }

    // --- Sons de entrada e saída -------------------------------------------------------------

    /// `GET /users/@me/sounds`
    pub async fn my_sounds(&self) -> ApiResult<MySounds> {
        self.get("/users/@me/sounds").await
    }

    /// `PUT /users/@me/sounds/{kind}`: `pcm` no formato de `proto::sound`, e o nome do arquivo.
    pub async fn upload_sound(
        &self,
        kind: SoundKind,
        name: &str,
        pcm: Vec<u8>,
    ) -> ApiResult<MySounds> {
        let path = format!("/users/@me/sounds/{}?name={}", kind.as_str(), encode(name));
        Ok(self.send_bytes(Method::PUT, &path, pcm).await?.json().await?)
    }

    /// `DELETE /users/@me/sounds/{kind}`: volta ao padrão.
    pub async fn reset_sound(&self, kind: SoundKind) -> ApiResult<MySounds> {
        let path = format!("/users/@me/sounds/{}", kind.as_str());
        self.json(Method::DELETE, &path, None::<&()>).await
    }

    /// `GET /user-sounds/{id}`: o PCM do som.
    pub async fn user_sound(&self, id: SoundId) -> ApiResult<Vec<u8>> {
        let resp = self.send(Method::GET, &format!("/user-sounds/{id}"), None::<&()>).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    // --- Perfil -------------------------------------------------------------------------------

    /// `PUT /users/@me/avatar`: `rgb` no formato de `proto::profile`.
    pub async fn set_avatar(&self, rgb: Vec<u8>) -> ApiResult<User> {
        Ok(self.send_bytes(Method::PUT, "/users/@me/avatar", rgb).await?.json().await?)
    }

    /// `DELETE /users/@me/avatar`: volta às iniciais.
    pub async fn remove_avatar(&self) -> ApiResult<User> {
        self.json(Method::DELETE, "/users/@me/avatar", None::<&()>).await
    }

    /// `GET /avatars/{id}`: o JPEG da foto.
    pub async fn avatar(&self, id: AvatarId) -> ApiResult<Vec<u8>> {
        let resp = self.send(Method::GET, &format!("/avatars/{id}"), None::<&()>).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// `PUT /users/@me/banner`: `rgb` no tamanho do banner.
    pub async fn set_banner(&self, rgb: Vec<u8>) -> ApiResult<Profile> {
        Ok(self.send_bytes(Method::PUT, "/users/@me/banner", rgb).await?.json().await?)
    }

    /// `DELETE /users/@me/banner`
    pub async fn remove_banner(&self) -> ApiResult<Profile> {
        self.json(Method::DELETE, "/users/@me/banner", None::<&()>).await
    }

    /// `GET /banners/{id}`: o JPEG do banner.
    pub async fn banner(&self, id: AvatarId) -> ApiResult<Vec<u8>> {
        let resp = self.send(Method::GET, &format!("/banners/{id}"), None::<&()>).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// `GET /users/{id}/profile`
    pub async fn profile(&self, user: UserId) -> ApiResult<Profile> {
        self.get(&format!("/users/{user}/profile")).await
    }

    /// `PATCH /users/@me/profile`
    pub async fn update_profile(&self, details: &ProfileDetails) -> ApiResult<Profile> {
        self.json(Method::PATCH, "/users/@me/profile", Some(details)).await
    }

    /// `PUT /users/@me/status`
    pub async fn set_status(&self, status: Status) -> ApiResult<User> {
        self.json(Method::PUT, "/users/@me/status", Some(&SetStatusRequest { status })).await
    }

    // --- Quadro de áudios ---------------------------------------------------------------------

    /// `GET /guilds/{id}/sounds`: os sons do quadro, em ordem alfabética.
    pub async fn guild_sounds(&self, guild: GuildId) -> ApiResult<Vec<GuildSound>> {
        self.get(&format!("/guilds/{guild}/sounds")).await
    }

    /// `POST /guilds/{id}/sounds?name=`: `pcm` no formato de `proto::sound`.
    pub async fn add_guild_sound(
        &self,
        guild: GuildId,
        name: &str,
        pcm: Vec<u8>,
    ) -> ApiResult<GuildSound> {
        let path = format!("/guilds/{guild}/sounds?name={}", encode(name));
        Ok(self.send_bytes(Method::POST, &path, pcm).await?.json().await?)
    }

    /// `PATCH /guilds/{id}/sounds/{som}`
    pub async fn rename_guild_sound(
        &self,
        guild: GuildId,
        sound: SoundId,
        name: String,
    ) -> ApiResult<GuildSound> {
        let path = format!("/guilds/{guild}/sounds/{sound}");
        self.json(Method::PATCH, &path, Some(&RenameSoundRequest { name })).await
    }

    /// `DELETE /guilds/{id}/sounds/{som}`
    pub async fn delete_guild_sound(&self, guild: GuildId, sound: SoundId) -> ApiResult<()> {
        let path = format!("/guilds/{guild}/sounds/{sound}");
        self.send(Method::DELETE, &path, None::<&()>).await.map(drop)
    }

    /// `GET /guilds/{id}/sounds/{som}`: o PCM.
    pub async fn guild_sound(&self, guild: GuildId, sound: SoundId) -> ApiResult<Vec<u8>> {
        let path = format!("/guilds/{guild}/sounds/{sound}");
        let resp = self.send(Method::GET, &path, None::<&()>).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// `POST /guilds/{id}/sounds/{som}/play`: toca para todos no canal de voz em que você está.
    pub async fn play_guild_sound(&self, guild: GuildId, sound: SoundId) -> ApiResult<()> {
        let path = format!("/guilds/{guild}/sounds/{sound}/play");
        self.send(Method::POST, &path, None::<&()>).await.map(drop)
    }

    // --- Música na sala -----------------------------------------------------------------------

    /// `GET /guilds/{id}/music`: as faixas da biblioteca, em ordem alfabética.
    pub async fn music(&self, guild: GuildId) -> ApiResult<Vec<MusicTrack>> {
        self.get(&format!("/guilds/{guild}/music")).await
    }

    /// `POST /guilds/{id}/music?title=&artist=`: `track` no formato de `proto::music`.
    pub async fn add_music(
        &self,
        guild: GuildId,
        title: &str,
        artist: Option<&str>,
        track: Vec<u8>,
    ) -> ApiResult<MusicTrack> {
        let mut path = format!("/guilds/{guild}/music?title={}", encode(title));
        if let Some(artist) = artist {
            path = format!("{path}&artist={}", encode(artist));
        }
        Ok(self.send_bytes(Method::POST, &path, track).await?.json().await?)
    }

    /// `DELETE /guilds/{id}/music/{faixa}`
    pub async fn delete_music(&self, guild: GuildId, track: TrackId) -> ApiResult<()> {
        let path = format!("/guilds/{guild}/music/{track}");
        self.send(Method::DELETE, &path, None::<&()>).await.map(drop)
    }

    /// `GET /guilds/{id}/music/{faixa}?from=`: um pedaço da faixa, a partir do pacote `from`.
    pub async fn music_chunk(
        &self,
        guild: GuildId,
        track: TrackId,
        from: u32,
    ) -> ApiResult<Vec<u8>> {
        let path = format!("/guilds/{guild}/music/{track}?from={from}");
        let resp = self.send(Method::GET, &path, None::<&()>).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// `POST /guilds/{id}/music/player`: manda no player da sala em que você está.
    pub async fn music_command(&self, guild: GuildId, command: &MusicCommand) -> ApiResult<()> {
        let path = format!("/guilds/{guild}/music/player");
        self.send(Method::POST, &path, Some(command)).await.map(drop)
    }

    /// O título de um vídeo do YouTube, pelo serviço público dele (oEmbed). Sai por uma conexão à parte: os
    /// cookies e o token do Call não vão, e os do YouTube não ficam. `youtube` é [`YOUTUBE`], menos nos testes.
    pub async fn video_title(youtube: &str, id: &str) -> ApiResult<String> {
        #[derive(serde::Deserialize)]
        struct About {
            title: String,
        }
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()?;
        let video = encode(&format!("{YOUTUBE}/watch?v={id}"));
        let url = format!("{youtube}/oembed?format=json&url={video}");
        let resp = http.get(url).send().await?;
        if !resp.status().is_success() {
            return Err(ApiError::Status(resp.status().as_u16()));
        }
        Ok(resp.json::<About>().await?.title)
    }

    // --- Convites, membros e o servidor -------------------------------------------------------

    /// `GET /guilds/{id}/invites`: os convites que ainda valem (só o dono e os moderadores).
    pub async fn invites(&self, guild: GuildId) -> ApiResult<Vec<Invite>> {
        self.get(&format!("/guilds/{guild}/invites")).await
    }

    /// `DELETE /guilds/{id}/invites/{code}`: revoga um convite (só o dono e os moderadores).
    pub async fn revoke_invite(&self, guild: GuildId, code: &str) -> ApiResult<()> {
        let path = format!("/guilds/{guild}/invites/{code}");
        self.send(Method::DELETE, &path, None::<&()>).await.map(drop)
    }

    /// `DELETE /guilds/{id}`: apaga o servidor (só o dono).
    pub async fn delete_guild(&self, guild: GuildId) -> ApiResult<()> {
        self.send(Method::DELETE, &format!("/guilds/{guild}"), None::<&()>).await.map(drop)
    }

    /// `PUT /guilds/{id}/owner`: passa o servidor para outro membro (só o dono).
    pub async fn transfer_ownership(&self, guild: GuildId, user: UserId) -> ApiResult<Guild> {
        let body = TransferOwnershipRequest { user_id: user };
        self.json(Method::PUT, &format!("/guilds/{guild}/owner"), Some(&body)).await
    }

    pub async fn leave_guild(&self, guild: GuildId) -> ApiResult<()> {
        self.send(Method::DELETE, &format!("/guilds/{guild}/members/@me"), None::<&()>)
            .await
            .map(drop)
    }

    pub async fn members(&self, guild: GuildId) -> ApiResult<Vec<Member>> {
        self.get(&format!("/guilds/{guild}/members")).await
    }

    // --- Amigos -------------------------------------------------------------------------------

    /// `GET /friends`: os amigos e os pedidos recebidos e enviados.
    pub async fn friends(&self) -> ApiResult<Vec<Relationship>> {
        self.get("/friends").await
    }

    /// `POST /friends/requests`: pede amizade pelo nome de usuário.
    pub async fn request_friend(&self, username: &str) -> ApiResult<Relationship> {
        let body = FriendRequest { username: username.to_owned() };
        self.json(Method::POST, "/friends/requests", Some(&body)).await
    }

    /// `POST /friends/requests/{user}/accept`
    pub async fn accept_friend(&self, user: UserId) -> ApiResult<Relationship> {
        self.json(Method::POST, &format!("/friends/requests/{user}/accept"), None::<&()>).await
    }

    /// `DELETE /friends/requests/{user}`: recusa o pedido recebido ou cancela o enviado.
    pub async fn cancel_friend_request(&self, user: UserId) -> ApiResult<()> {
        self.send(Method::DELETE, &format!("/friends/requests/{user}"), None::<&()>).await.map(drop)
    }

    /// `DELETE /friends/{user}`: desfaz a amizade.
    pub async fn unfriend(&self, user: UserId) -> ApiResult<()> {
        self.send(Method::DELETE, &format!("/friends/{user}"), None::<&()>).await.map(drop)
    }

    // --- Conversas privadas -------------------------------------------------------------------

    /// `GET /dms`: as suas conversas, da mais recente para a mais antiga.
    pub async fn dms(&self) -> ApiResult<Vec<Dm>> {
        self.get("/dms").await
    }

    /// `POST /dms`: abre (ou devolve) a conversa com um amigo.
    pub async fn open_dm(&self, user: UserId) -> ApiResult<Dm> {
        self.json(Method::POST, "/dms", Some(&OpenDmRequest { user_id: user })).await
    }

    /// `GET /users/@me/reads`: até onde você leu cada canal e conversa. Um servidor antigo
    /// responde 404.
    pub async fn reads(&self) -> ApiResult<Vec<ReadState>> {
        self.get("/users/@me/reads").await
    }

    /// `PUT /channels/{id}/read`: você leu até `message_id`.
    pub async fn mark_read(&self, channel: ChannelId, message_id: MessageId) -> ApiResult<()> {
        let path = format!("/channels/{channel}/read");
        self.send(Method::PUT, &path, Some(&MarkReadRequest { message_id })).await.map(drop)
    }

    /// `POST /dms/{id}/call{action}`: liga (`""`), atende (`"/accept"`), recusa (`"/decline"`)
    /// ou desliga (`"/end"`). O resto chega pelo WebSocket.
    async fn dm_call(&self, channel: ChannelId, action: &str) -> ApiResult<()> {
        self.send(Method::POST, &format!("/dms/{channel}/call{action}"), None::<&()>)
            .await
            .map(drop)
    }

    /// Liga para o amigo da conversa. Se ele já ligava para você, a chamada é atendida.
    pub async fn place_call(&self, channel: ChannelId) -> ApiResult<()> {
        self.dm_call(channel, "").await
    }

    pub async fn accept_call(&self, channel: ChannelId) -> ApiResult<()> {
        self.dm_call(channel, "/accept").await
    }

    pub async fn decline_call(&self, channel: ChannelId) -> ApiResult<()> {
        self.dm_call(channel, "/decline").await
    }

    /// Desliga; antes de atenderem, cancela.
    pub async fn end_call(&self, channel: ChannelId) -> ApiResult<()> {
        self.dm_call(channel, "/end").await
    }

    // --- Flashbang ----------------------------------------------------------------------------

    /// `POST /flashbangs/{user}`: `image` em JPEG ou PNG (só o administrador do Call).
    pub async fn throw_flashbang(&self, user: UserId, image: Vec<u8>) -> ApiResult<()> {
        self.send_bytes(Method::POST, &format!("/flashbangs/{user}"), image).await.map(drop)
    }

    /// `GET /flashbangs/{id}`: a imagem da que jogaram em você.
    pub async fn flashbang(&self, id: FlashId) -> ApiResult<Vec<u8>> {
        let resp = self.send(Method::GET, &format!("/flashbangs/{id}"), None::<&()>).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    // --- Moderação ---------------------------------------------------------------------------

    /// `DELETE /guilds/{id}/members/{user}`: expulsa.
    pub async fn kick(&self, guild: GuildId, user: UserId) -> ApiResult<()> {
        self.send(Method::DELETE, &format!("/guilds/{guild}/members/{user}"), None::<&()>)
            .await
            .map(drop)
    }

    /// `PUT /guilds/{id}/members/{user}/role`: nomeia ou destitui um moderador (só o dono).
    pub async fn set_role(&self, guild: GuildId, user: UserId, role: Role) -> ApiResult<Member> {
        let path = format!("/guilds/{guild}/members/{user}/role");
        self.json(Method::PUT, &path, Some(&SetRoleRequest { role })).await
    }

    /// `PUT /guilds/{id}/members/{user}/timeout`
    pub async fn set_timeout(
        &self,
        guild: GuildId,
        user: UserId,
        duration: TimeoutDuration,
    ) -> ApiResult<Member> {
        let path = format!("/guilds/{guild}/members/{user}/timeout");
        self.json(Method::PUT, &path, Some(&TimeoutRequest { duration })).await
    }

    /// `DELETE /guilds/{id}/members/{user}/timeout`
    pub async fn clear_timeout(&self, guild: GuildId, user: UserId) -> ApiResult<Member> {
        let path = format!("/guilds/{guild}/members/{user}/timeout");
        self.json(Method::DELETE, &path, None::<&()>).await
    }

    /// `PATCH /guilds/{id}/moderation`: os interruptores do dono.
    pub async fn update_moderation(
        &self,
        guild: GuildId,
        req: &UpdateModerationRequest,
    ) -> ApiResult<Guild> {
        self.json(Method::PATCH, &format!("/guilds/{guild}/moderation"), Some(req)).await
    }

    /// `DELETE /channels/{id}/voice/participants/{user}`: tira alguém da chamada.
    pub async fn remove_from_voice(&self, channel: ChannelId, user: UserId) -> ApiResult<()> {
        let path = format!("/channels/{channel}/voice/participants/{user}");
        self.send(Method::DELETE, &path, None::<&()>).await.map(drop)
    }

    /// `GET /channels/{id}/restrictions`
    pub async fn restrictions(&self, channel: ChannelId) -> ApiResult<Vec<ChannelRestriction>> {
        self.get(&format!("/channels/{channel}/restrictions")).await
    }

    /// `PUT /channels/{id}/restrictions`: troca a lista inteira e devolve a que ficou guardada.
    pub async fn set_restrictions(
        &self,
        channel: ChannelId,
        list: &[ChannelRestriction],
    ) -> ApiResult<Vec<ChannelRestriction>> {
        self.json(Method::PUT, &format!("/channels/{channel}/restrictions"), Some(list)).await
    }

    pub async fn channels(&self, guild: GuildId) -> ApiResult<Vec<Channel>> {
        self.get(&format!("/guilds/{guild}/channels")).await
    }

    pub async fn create_channel(
        &self,
        guild: GuildId,
        req: &CreateChannelRequest,
    ) -> ApiResult<Channel> {
        self.json(Method::POST, &format!("/guilds/{guild}/channels"), Some(req)).await
    }

    // --- Mensagens --------------------------------------------------------------------------

    pub async fn messages(&self, channel: ChannelId, q: &MessagesQuery) -> ApiResult<Vec<Message>> {
        self.get(&messages_path(channel, q)).await
    }

    pub async fn send_message(&self, channel: ChannelId, content: &str) -> ApiResult<Message> {
        self.send_with_images(channel, content, Vec::new()).await
    }

    /// Uma mensagem com imagens já enviadas por [`Self::upload_image`].
    pub async fn send_with_images(
        &self,
        channel: ChannelId,
        content: &str,
        images: Vec<ImageId>,
    ) -> ApiResult<Message> {
        let body = CreateMessageRequest { content: content.to_owned(), images };
        self.json(Method::POST, &format!("/channels/{channel}/messages"), Some(&body)).await
    }

    /// Troca o texto de uma mensagem sua.
    pub async fn edit_message(
        &self,
        channel: ChannelId,
        message: MessageId,
        content: &str,
    ) -> ApiResult<Message> {
        let body = UpdateMessageRequest { content: content.to_owned() };
        let path = format!("/channels/{channel}/messages/{message}");
        self.json(Method::PATCH, &path, Some(&body)).await
    }

    /// Apaga uma mensagem sua, com as imagens. Se outro aparelho já a apagou, tanto melhor.
    pub async fn delete_message(&self, channel: ChannelId, message: MessageId) -> ApiResult<()> {
        let path = format!("/channels/{channel}/messages/{message}");
        match self.send(Method::DELETE, &path, None::<&()>).await {
            // Num servidor antigo, sem a rota, o 404 vem sem corpo, e continua sendo erro.
            Ok(_) | Err(ApiError::Api { status: 404, .. }) => Ok(()),
            Err(err) => Err(err),
        }
    }

    /// `POST /channels/{id}/images`: `jpeg` no formato de `proto::image`.
    pub async fn upload_image(&self, channel: ChannelId, jpeg: Vec<u8>) -> ApiResult<MessageImage> {
        let path = format!("/channels/{channel}/images");
        Ok(self.send_bytes(Method::POST, &path, jpeg).await?.json().await?)
    }

    /// `GET /images/{id}`: a imagem inteira, em JPEG.
    pub async fn image(&self, id: ImageId) -> ApiResult<Vec<u8>> {
        let resp = self.send(Method::GET, &format!("/images/{id}"), None::<&()>).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// `GET /images/{id}/thumb`: a miniatura, em JPEG.
    pub async fn image_thumb(&self, id: ImageId) -> ApiResult<Vec<u8>> {
        let resp = self.send(Method::GET, &format!("/images/{id}/thumb"), None::<&()>).await?;
        Ok(resp.bytes().await?.to_vec())
    }

    // --- WebSocket --------------------------------------------------------------------------

    // --- Voz ---------------------------------------------------------------------------------

    /// `POST /channels/{id}/voice/nexus-token`: a entrada na sala do Nexus.
    pub async fn nexus_token(&self, channel: ChannelId) -> ApiResult<VoiceTokenResponse> {
        self.json(Method::POST, &format!("/channels/{channel}/voice/nexus-token"), None::<&()>)
            .await
    }

    /// `POST /ws/ticket`
    pub async fn ws_ticket(&self) -> ApiResult<WsTicketResponse> {
        self.json(Method::POST, "/ws/ticket", None::<&()>).await
    }

    /// URL do WebSocket com o ticket: `http` vira `ws` e `https` vira `wss`.
    pub fn ws_url(&self, ticket: &str) -> String {
        let base = self.base_url.replacen("http", "ws", 1);
        format!("{base}/ws?ticket={ticket}")
    }
}

/// `/channels/{id}/messages` com a query só dos campos presentes.
fn messages_path(channel: ChannelId, q: &MessagesQuery) -> String {
    let mut params = Vec::new();
    if let Some(before) = q.before {
        params.push(format!("before={before}"));
    }
    if let Some(after) = q.after {
        params.push(format!("after={after}"));
    }
    if let Some(limit) = q.limit {
        params.push(format!("limit={limit}"));
    }
    let path = format!("/channels/{channel}/messages");
    if params.is_empty() { path } else { format!("{path}?{}", params.join("&")) }
}

/// `value` pronto para a query string: letras, números e `-._~` passam; o resto vira `%XX`.
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Manda o pedido. Se falhar, a falha vai para o log do app.
async fn answer(
    method: &Method,
    path: &str,
    req: reqwest::RequestBuilder,
) -> ApiResult<reqwest::Response> {
    let result = match req.send().await {
        Ok(resp) => checked(resp).await,
        Err(err) => Err(err.into()),
    };
    if let Err(err) = &result {
        log_failure(method, path, err);
    }
    result
}

/// O 401 fica de fora: é o access token que venceu, e o cliente o renova sozinho.
fn log_failure(method: &Method, path: &str, err: &ApiError) {
    if !err.is_unauthorized() {
        log::warn!("{method} {}: {}", route(path), cause(err));
    }
}

/// O erro para o log. O texto do `reqwest` traz a URL, e a mensagem da API é para a tela: nenhum
/// dos dois entra.
fn cause(err: &ApiError) -> String {
    match err {
        ApiError::Api { status, body } => format!("{status} ({:?})", body.code),
        ApiError::Status(status) => format!("{status}, sem o motivo"),
        ApiError::Network(err) if err.is_timeout() => "o prazo acabou".to_owned(),
        ApiError::Network(err) if err.is_connect() => "não conectou".to_owned(),
        ApiError::Network(_) => "a conexão falhou no meio".to_owned(),
    }
}

/// O caminho sem o que é de alguém: a query (nomes de arquivo), os ids e o código do convite.
fn route(path: &str) -> String {
    let path = path.split_once('?').map_or(path, |(path, _)| path);
    let mut last = "";
    let segments = path.split('/').map(|segment| {
        let fixed =
            last != "invites" && segment.bytes().all(|b| matches!(b, b'a'..=b'z' | b'-' | b'@'));
        last = segment;
        if fixed { segment } else { "{}" }
    });
    segments.collect::<Vec<_>>().join("/")
}

/// A resposta, ou o erro da API nela.
async fn checked(resp: reqwest::Response) -> ApiResult<reqwest::Response> {
    if resp.status().is_success() {
        return Ok(resp);
    }
    let status = resp.status().as_u16();
    match resp.json::<ErrorResponse>().await {
        Ok(body) => Err(ApiError::Api { status, body }),
        Err(_) => Err(ApiError::Status(status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ws_url_follows_the_api_scheme() {
        assert_eq!(
            ApiClient::new("http://localhost:3000/").ws_url("t"),
            "ws://localhost:3000/ws?ticket=t"
        );
        assert_eq!(ApiClient::new("https://api.x.dev").ws_url("t"), "wss://api.x.dev/ws?ticket=t");
    }

    #[test]
    fn base_url_loses_the_trailing_slash() {
        assert_eq!(ApiClient::new("http://x:3000///").base_url(), "http://x:3000");
    }

    #[test]
    fn messages_path_has_only_the_given_fields() {
        let channel = ChannelId(uuid::Uuid::nil());
        let base = "/channels/00000000-0000-0000-0000-000000000000/messages";
        assert_eq!(messages_path(channel, &MessagesQuery::default()), base);
        let id = proto::MessageId(uuid::Uuid::from_u128(1));
        let q = MessagesQuery { before: Some(id), after: None, limit: Some(50) };
        assert_eq!(
            messages_path(channel, &q),
            format!("{base}?before=00000000-0000-0000-0000-000000000001&limit=50")
        );
        let q = MessagesQuery { before: None, after: Some(id), limit: None };
        assert_eq!(
            messages_path(channel, &q),
            format!("{base}?after=00000000-0000-0000-0000-000000000001")
        );
    }

    #[test]
    fn only_401_means_the_session_ended() {
        let api = |status, code| ApiError::Api {
            status,
            body: ErrorResponse { code, message: "x".into() },
        };
        assert!(api(401, proto::ErrorCode::Unauthorized).is_unauthorized());
        assert!(ApiError::Status(401).is_unauthorized());
        assert!(!api(403, proto::ErrorCode::Forbidden).is_unauthorized());
        assert!(!ApiError::Status(500).is_unauthorized());
    }

    #[test]
    fn the_logged_route_has_no_ids_codes_or_names() {
        let id = Uuid::from_u128(1);
        assert_eq!(route(&format!("/flashbangs/{id}")), "/flashbangs/{}");
        assert_eq!(route(&format!("/guilds/{id}/members/@me")), "/guilds/{}/members/@me");
        assert_eq!(route(&format!("/guilds/{id}/music?title=segredo")), "/guilds/{}/music");
        // Um código só de letras minúsculas parece uma palavra da rota.
        assert_eq!(route("/invites/abcdefgh"), "/invites/{}");
        assert_eq!(route("/ws/ticket"), "/ws/ticket");
    }

    #[tokio::test]
    async fn the_logged_cause_tells_a_slow_server_from_a_broken_connection() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());

        // Ninguém atende: a conexão fica na fila do sistema.
        let limit = std::time::Duration::from_millis(50);
        let http = reqwest::Client::builder().timeout(limit).build().unwrap();
        let slow = http.get(url.as_str()).send().await.unwrap_err();
        assert_eq!(cause(&slow.into()), "o prazo acabou");

        // Atende e desliga sem responder.
        tokio::spawn(async move { while listener.accept().await.is_ok() {} });
        let broken = reqwest::get(url).await.unwrap_err();
        assert_eq!(cause(&broken.into()), "a conexão falhou no meio");
    }

    #[test]
    fn query_values_are_percent_encoded() {
        assert_eq!(encode("meu som & é.mp3"), "meu%20som%20%26%20%C3%A9.mp3");
    }

    #[test]
    fn api_error_shows_the_server_message() {
        let err = ApiError::Api {
            status: 422,
            body: ErrorResponse {
                code: proto::ErrorCode::Validation,
                message: "nome curto".into(),
            },
        };
        assert_eq!(err.to_string(), "nome curto");
        assert_eq!(ApiError::Status(502).to_string(), "a API respondeu 502");
    }
}
