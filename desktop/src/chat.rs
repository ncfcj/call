//! Servidores, canais e chat: o estado, as ações e as telas. A voz fica no `voice.rs`.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};

use api_client::{ApiClient, ApiError};
use call_core::{
    AutoThreshold, CallClocks, ConnState, InputKind, InputMode, MessageLog, ReadMarks, Typing,
    VoiceControls,
    ui::{away_label, call_time_label, initials, starts_group, typing_label},
};
use iced::{
    Border, Element, Font, Length, Point, Task,
    font::Weight,
    futures::channel::mpsc::UnboundedSender,
    widget::{
        Column, Stack, button, center, checkbox, column, container, mouse_area, opaque, pick_list,
        pin, progress_bar, radio, responsive, row, scrollable, slider, space, svg, text,
        text_editor, text_input, tooltip,
    },
};
use nexus_cliente::ParticipanteId;
use proto::{
    Channel, ChannelId, ChannelKind, ChannelRestriction, ClientEvent, CreateChannelRequest,
    CreateInviteRequest, Dm, ErrorCode, Guild, GuildId, Invite, InviteDuration, Member, Message,
    MessageId, MessageKind, MessagesQuery, MySounds, PresenceStatus, ReadState, Relation,
    Relationship, RestrictionTarget, Role, ServerEvent, SoundId, SoundKind, TimeoutDuration,
    UpdateModerationRequest, User, UserId, VoiceState,
    guild::INVITE_NOTE_MAX,
    message::{MESSAGES_PAGE_DEFAULT, MESSAGES_PAGE_MAX, validate_message_content},
    sound::MAX_SECS,
};

use crate::{
    away::{self, Idle},
    camera,
    chime::{self, Chime},
    dm_call::DmCall,
    flash, friends, gateway,
    mic_test::MicTest,
    moderation::{self, Item},
    ptt::{self, Ptt},
    remote::{self, Ask, Shortcut},
    ringtone::{self, Clip, Ringer},
    screen,
    settings::{self, Alerts, Settings},
    taskbar, theme,
    video::Control,
    voice::{self, Call, Device},
};

mod board;

use board::{Board, BoardMsg};

/// O `ApiError` não é `Clone`, e as mensagens do iced precisam ser.
pub type Res<T> = Result<T, Arc<ApiError>>;

/// Qual página do histórico uma busca trouxe.
#[derive(Debug, Clone, Copy)]
pub enum Page {
    /// A primeira, ao abrir o canal.
    Latest,
    /// `before=`: o botão de carregar as antigas.
    Older,
    /// `after=`: o que chegou enquanto a conexão estava caída.
    After,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Gateway(gateway::Event),
    /// A cada segundo: vence os avisos de digitação e de erro.
    Tick,
    Guilds(Res<Vec<Guild>>),
    Channels(GuildId, Res<Vec<Channel>>),
    Members(GuildId, Res<Vec<Member>>),
    Page(ChannelId, Page, Res<Vec<Message>>),
    /// O texto volta para a caixa se o envio falhar.
    Sent(String, Res<Message>),
    Joined(Res<Guild>),
    ChannelCreated(GuildId, ChannelKind, Res<Channel>),
    Left(GuildId, Res<()>),
    SelectGuild(GuildId),
    SelectChannel(ChannelId),
    LoadOlder,
    /// Clique, arrasto ou tecla no texto de uma mensagem: só a seleção vale, nada edita.
    Select(MessageId, text_editor::Action),
    Draft(String),
    Send,
    Dialog(bool),
    GuildName(String),
    InviteCode(String),
    CreateGuild,
    JoinGuild,
    ChannelName(String),
    ChannelVoice(bool),
    CreateChannel,
    CopyInvite(String),
    /// Botão direito no ícone de um servidor: abre o menu de opções dele.
    GuildMenu(GuildId),
    /// Abre as Configurações na aba Servidor, com este servidor aberto.
    ServerSettings(GuildId),
    /// Pede confirmação antes de sair, excluir ou transferir.
    Ask(Confirm),
    Confirmed,
    CancelConfirm,
    /// Abre a lista de quem pode receber a titularidade do servidor.
    OpenTransfer(GuildId),
    /// O membro escolhido nessa lista.
    TransferTo(UserId),
    CloseTransfer,
    /// Abre a moderação do servidor: os interruptores e quem é moderador.
    OpenModeration(GuildId),
    CloseModeration,
    /// Abre o diálogo de gerar convite deste servidor.
    OpenInvite(GuildId),
    CloseInvite,
    /// Uso único (`true`) ou com prazo.
    InviteMode(bool),
    InviteLasts(Lasts),
    InviteUses(Uses),
    CreateInvite,
    InviteCreated(Res<Invite>),
    /// A observação do convite a gerar.
    InviteNote(String),
    /// O histórico de convites do servidor, para o diálogo.
    Invites(GuildId, Res<Vec<Invite>>),
    /// Revoga o convite com este código.
    RevokeInvite(String),
    InviteRevoked(String, Res<()>),
    /// Abre ou fecha o modal "Convites criados".
    InviteList(bool),
    /// O texto da busca por nome nas listas de membros dos diálogos.
    MemberFilter(String),
    Deleted(GuildId, Res<()>),
    Transferred(Res<Guild>),
    JoinVoice(GuildId, ChannelId),
    /// Resposta da entrada na chamada `session`.
    VoiceJoined(u64, Result<voice::Handle, String>),
    Voice(u64, voice::Event),
    LeaveVoice,
    ToggleMute,
    ToggleDeaf,
    /// Fica ausente ("volto logo") na chamada, ou volta.
    ToggleAway,
    /// Abre as Configurações numa seção, ou fecha (`None`).
    Settings(Option<Section>),
    Input(Device),
    Output(Device),
    /// Esperando a próxima tecla para o Push-to-Talk.
    PttCapture,
    PttKey(iced::keyboard::Event),
    /// Sempre aberto, detecção de voz ou Push-to-Talk.
    Mode(InputKind),
    Noise(voice::NoiseMode),
    /// A barra de sensibilidade mudou (desliga o automático); `ThresholdSaved` ao soltar.
    Threshold(i16),
    /// Liga ou desliga os sons de entrada e saída da sala de voz.
    /// Toca o som de entrada, para ouvir o volume.
    PreviewSound(SoundKind),
    /// Os seus sons de entrada e saída, ao abrir o app e depois de trocar um.
    MySounds(Res<MySounds>),
    PickSound(SoundKind),
    SoundPicked(SoundKind, Option<std::path::PathBuf>),
    /// O arquivo escolhido, já convertido para o formato do servidor.
    SoundPrepared(SoundKind, String, Result<Vec<u8>, String>),
    ResetSound(SoundKind),
    /// O servidor guardou (ou apagou) o som: os seus sons agora.
    SoundSaved(SoundKind, Res<MySounds>),
    /// O quadro de áudios do servidor.
    Board(BoardMsg),
    /// Um som baixado do servidor e, com `Some`, para tocar agora.
    SoundFetched(SoundId, Option<Chime>, Res<Vec<u8>>),
    ThresholdSaved,
    Auto(bool),
    /// Liga ou desliga o "Testar microfone".
    MicTest,
    /// A cada 100 ms com o medidor na tela ou o automático rodando.
    Meter,
    /// A tecla do Push-to-Talk foi apertada (`true`) ou solta.
    /// Uma tecla global (o Push-to-Talk, ou atender e recusar): o id e se apertou.
    HotKey(u32, bool),
    /// Esperando a tecla de atender (`true`) ou recusar a chamada.
    CallKeyCapture(bool),
    /// Onde está o mouse: é onde os menus do botão direito abrem.
    Cursor(Point),
    /// Começa o arrasto da borda da coluna.
    ResizeSide,
    /// Vai para onde está a voz: a conversa da chamada privada ou o servidor do canal de voz.
    GoToVoice,
    /// Começa o arrasto da borda de baixo da faixa da chamada: a altura dela e os limites.
    ResizeCall(f32, f32, f32),
    /// Soltou o mouse: acaba qualquer arrasto.
    DragEnd,
    /// O tamanho da janela, para os limites da coluna e da faixa da chamada.
    WindowSize(iced::Size),
    /// Botão direito numa pessoa da chamada (pela identidade): abre o menu de volume dela.
    VolumeOpen(String),
    /// Botão direito num membro da lista: abre o menu de moderação dele.
    MemberMenu(UserId),
    MenuStep(MenuStep),
    /// Botão direito num canal de texto: abre o menu dele (só para quem restringe).
    ChannelMenu(ChannelId),
    /// "Restrições" no menu do canal: busca a lista e abre o diálogo.
    OpenRestrictions(ChannelId),
    Restrictions(ChannelId, Res<Vec<ChannelRestriction>>),
    /// Marca ou desmarca, no diálogo, o que alguém não pode fazer (`true`: escrever).
    Deny(RestrictionTarget, bool, bool),
    SaveRestrictions,
    RestrictionsSaved(Res<Vec<ChannelRestriction>>),
    CloseRestrictions,
    /// Clique fora de um menu do botão direito.
    CloseMenu,
    Moderate(GuildId, UserId, Mod),
    Moderated(Res<()>),
    /// Um interruptor da moderação, na aba Servidor (só o dono).
    ModerationSwitch(GuildId, UpdateModerationRequest),
    ModerationSaved(Res<Guild>),
    Volume(String, u16),
    /// Soltou o controle de volume: só aí grava, e não a cada passo do arrasto.
    VolumeSaved,
    /// "Flashbang" no menu de uma pessoa (só o administrador do Call): escolhe a imagem.
    Flash(UserId),
    FlashPicked(UserId, Option<std::path::PathBuf>),
    /// A imagem escolhida, já reduzida para mandar.
    FlashPrepared(UserId, Result<Vec<u8>, String>),
    FlashSent(Res<()>),
    /// A imagem da flashbang que jogaram em você.
    FlashFetched(Res<Vec<u8>>),
    /// Uma tarefa sem resposta terminou (ex.: fechar a sala).
    Done,
    /// Tratado pelo `main`, que é quem guarda a sessão.
    Logout,
    /// "Novidades desta versão" na aba Sobre; o modal é do `main`.
    News,
    Friends(Res<Vec<Relationship>>),
    /// O primeiro item da barra da esquerda: a tela de Amigos.
    OpenFriends,
    /// Abre ou fecha o diálogo de adicionar amigo (o "+" ao lado de Amigos).
    FriendDialog(bool),
    /// O nome de usuário no diálogo de adicionar amigo.
    FriendName(String),
    /// O menu do botão direito num amigo ou pedido.
    FriendMenu(UserId),
    /// Abre a conversa com este amigo (clique na lista de mensagens diretas).
    OpenDm(UserId),
    Dms(Res<Vec<Dm>>),
    Reads(Res<Vec<ReadState>>),
    /// O servidor soube até onde você leu. Se o aviso se perder, a próxima conexão o repete.
    ReadTold,
    DmOpened(Res<Dm>),
    /// A janela ganhou (`true`) ou perdeu o foco.
    Focus(bool),
    /// Liga ou desliga os avisos de mensagem não lida (aba Notificações).
    Alerts(Alerts),
    /// Pede amizade a este nome de usuário (pela caixa ou pelo menu de um membro).
    AddFriend(String),
    FriendAdded(Res<Relationship>),
    AcceptFriend(UserId),
    FriendAccepted(Res<Relationship>),
    /// Recusa o pedido recebido ou cancela o enviado.
    CancelFriend(UserId),
    /// O pedido ou a amizade com essa pessoa acabou.
    FriendRemoved(UserId, Res<()>),
    /// Liga para o amigo desta conversa (ou atende, se ele já ligava).
    PlaceCall(ChannelId),
    AcceptCall,
    DeclineCall,
    /// Cancela a ligação ou desliga a chamada.
    EndCall,
    /// Resposta de ligar, atender, recusar ou desligar.
    CallSent(Res<()>),
    /// "Ligar" no menu de uma pessoa: abre a conversa e liga.
    CallUser(UserId),
    /// "Enviar mensagem" no menu de uma pessoa: abre a conversa com ela.
    MessageUser(UserId),
    /// "Sair do servidor" para o dono: escolhe o novo dono antes de sair.
    LeaveAsOwner(GuildId),
    /// Abre a janela do Windows para escolher o áudio do toque.
    PickRingtone,
    RingtonePicked(Option<std::path::PathBuf>),
    /// O toque decodificado (o nome do arquivo e o áudio), ou por que não serve.
    RingtoneLoaded(String, Result<Arc<Clip>, String>),
    /// Toca o som de mensagem nova, para ouvir nas Configurações.
    PreviewMessageSound,
    /// Toca ou para o toque nas Configurações.
    PreviewRingtone,
    /// Volta ao toque padrão.
    DefaultRingtone,
    /// Abre o diálogo de compartilhar a tela (e busca as telas e janelas) ou fecha.
    SharePicker(bool),
    ShareSources(Vec<screen::Source>),
    /// A miniatura de uma tela ou janela do diálogo, pelo id.
    ShareThumb(u64, iced::widget::image::Handle),
    /// A aba do diálogo: janelas (`true`) ou telas.
    ShareTab(bool),
    /// Compartilhar também o som da janela.
    ShareAudio(bool),
    /// Compartilha esta tela ou janela.
    Share(screen::Source),
    /// Resposta de compartilhar, na chamada `session`.
    Shared(u64, Result<screen::Share, String>),
    StopShare,
    /// Liga ou desliga a sua câmera na chamada.
    ToggleCamera,
    /// Amplia a câmera de alguém (pela identidade) na área grande, ou volta aos blocos.
    ZoomCamera(Option<String>),
    /// Resposta de ligar a câmera, na chamada `session`.
    CameraStarted(u64, Result<camera::Camera, String>),
    /// Assiste à tela de alguém (pela identidade) ou para (`None`).
    Watch(Option<String>),
    /// "Assistir à transmissão" no menu de alguém: entra no canal dele, se precisar, e assiste.
    WatchUser(GuildId, UserId),
    /// Um quadro novo da tela assistida ou da sua prévia, já posto para a GPU. Vem com a faixa de
    /// onde saiu e o tamanho em que chegou (antes de reduzir).
    FrameReady(Feed, String, (u32, u32)),
    /// A tela assistida ocupa a janela inteira (`true`) ou volta.
    FullScreen(bool),
    /// Esc: fecha o diálogo de cima, o menu aberto ou a tela cheia.
    Escape,
    /// A qualidade escolhida no diálogo de compartilhar.
    ShareQuality(screen::Quality),
    /// O botão da sua transmissão no ar: abre o menu de opções no cursor.
    ShareMenu,
    /// Abre ou fecha o diálogo de qualidade da transmissão no ar.
    QualityDialog(bool),
    /// Recomeça a transmissão no ar nesta qualidade.
    Restream(screen::Quality),
    /// O botão de controle da tela assistida: pede, desiste do pedido ou larga.
    ToggleControl,
    /// Abre a pergunta para oferecer o controle do seu computador a alguém da chamada.
    OfferControl(ParticipanteId),
    /// Oferece (`true`) ou desiste.
    ConfirmOffer(bool),
    /// Aceita (`true`) ou recusa o controle que ofereceram a você.
    AnswerOffer(bool),
    /// Inclui os programas de administrador no que você vai permitir.
    ControlAdmin(bool),
    /// Abre ou fecha o menu de atalhos para o computador que você controla.
    ShortcutMenu,
    SendShortcut(Shortcut),
    /// Permite (`true`) ou recusa o pedido de controle.
    AnswerControl(ParticipanteId, bool),
    /// A faixa de quem controla abriu, ou por que não, na chamada `session`.
    ControlReady(u64, ParticipanteId, Result<(), String>),
    /// O mouse entrou (`true`) ou saiu da faixa de baixo da tela cheia, onde ficam os controles.
    Hud(bool),
}

/// De onde vem um quadro de tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feed {
    /// A tela que você assiste.
    Watched,
    /// A prévia da sua.
    Own,
    /// A câmera de alguém (ou a sua), no bloco da pessoa.
    Camera,
}

/// Os quadros de uma tela na tela. Eles ficam na `slot`, que o `video::Screen` desenha direto
/// na GPU; a mensagem de cada um só faz o iced redesenhar.
///
/// Os quadros descem numa `Task`, não numa `Subscription`: assim cada quadro custa um ciclo do
/// iced (view, layout e redesenho), não dois.
#[derive(Default)]
struct Frames {
    /// Onde a faixa deixa o quadro mais novo; nova a cada faixa.
    slot: Option<std::sync::Arc<crate::video::Slot>>,
    /// O tamanho em que o quadro mostrado chegou, antes de reduzir para o bloco.
    received: Option<(u32, u32)>,
    /// A faixa descendo e a tarefa dela, que para quando o `Handle` cai.
    feed: Option<(String, iced::task::Handle)>,
    /// Quadros mostrados até agora, para o log da memória.
    count: u64,
}

impl Frames {
    /// A faixa `key` é a que está descendo aqui.
    fn playing(&self, key: &str) -> bool {
        self.feed.as_ref().is_some_and(|(k, _)| k == key)
    }

    /// O quadro para desenhar, depois que o primeiro chegou.
    fn shown(&self) -> Option<&std::sync::Arc<crate::video::Slot>> {
        self.slot.as_ref().filter(|_| self.received.is_some())
    }
}

/// O diálogo de compartilhar: as telas e janelas, as miniaturas, a aba e o som.
#[derive(Default)]
struct SharePicker {
    sources: Vec<screen::Source>,
    /// Já veio a lista (antes disso, o "procurando").
    loaded: bool,
    thumbs: HashMap<u64, iced::widget::image::Handle>,
    windows: bool,
    audio: bool,
    quality: screen::Quality,
}

/// As seções das Configurações.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Audio,
    /// Onde aparecem os avisos de mensagem nova.
    Alerts,
    /// O servidor aberto: sair, excluir, transferir e, para o dono e os moderadores, a moderação.
    Server,
    About,
    /// Quem está conectado e sair da conta.
    Account,
}

/// O que espera o "tem certeza?".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    Leave(GuildId),
    /// O dono passa o servidor para alguém e sai.
    TransferAndLeave(GuildId, UserId),
    Delete(GuildId),
    Transfer(GuildId, UserId),
    Unfriend(UserId),
    DeleteSound(GuildId, SoundId),
}

/// Uma ação de moderação sobre alguém, já escolhida no menu.
#[derive(Debug, Clone, Copy)]
pub enum Mod {
    Kick,
    Timeout(TimeoutDuration),
    ClearTimeout,
    SetRole(Role),
    RemoveFromVoice(ChannelId),
}

/// O passo do menu de um membro: as ações, a escolha do prazo ou a confirmação da expulsão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuStep {
    Actions,
    Timeout,
    ConfirmKick,
}

/// O diálogo de gerar convite: as escolhas, e os convites criados num modal por cima.
struct InviteDialog {
    guild: GuildId,
    single: bool,
    lasts: InviteDuration,
    uses: Option<u32>,
    busy: bool,
    /// O modal "Convites criados" está aberto por cima.
    listing: bool,
    /// A observação do próximo convite.
    note: String,
    /// Os convites recentes deste servidor, na ordem de [`sort_invites`].
    history: Vec<Invite>,
}

/// Um prazo de convite, como aparece na lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lasts(InviteDuration);

impl std::fmt::Display for Lasts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            InviteDuration::ThirtyMinutes => "30 minutos",
            InviteDuration::OneHour => "1 hora",
            InviteDuration::OneDay => "1 dia",
            InviteDuration::SevenDays => "7 dias",
        })
    }
}

/// Quantas entradas um convite com prazo aceita; `None` é sem limite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Uses(Option<u32>);

impl std::fmt::Display for Uses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(1) => f.write_str("1 entrada"),
            Some(n) => write!(f, "{n} entradas"),
            None => f.write_str("Sem limite"),
        }
    }
}

const USES: [Uses; 7] = [
    Uses(Some(1)),
    Uses(Some(5)),
    Uses(Some(10)),
    Uses(Some(25)),
    Uses(Some(50)),
    Uses(Some(100)),
    Uses(None),
];

/// O diálogo de restrições de um canal: a lista que vai no `PUT`, inteira.
struct RestrictionsDialog {
    channel: ChannelId,
    list: Vec<ChannelRestriction>,
    busy: bool,
}

/// O menu do botão direito aberto num membro.
struct MemberMenu {
    user: UserId,
    at: Point,
    step: MenuStep,
}

/// O diálogo de criar ou entrar num servidor e o formulário de canal novo.
#[derive(Default)]
struct Forms {
    adding: bool,
    busy: bool,
    guild_name: String,
    invite: String,
    channel_name: String,
    channel_voice: bool,
    friend_open: bool,
    friend_name: String,
    /// O erro do último pedido, mostrado no diálogo.
    friend_error: Option<String>,
}

pub struct Chat {
    me: User,
    api: ApiClient,
    guilds: Vec<Guild>,
    channels: HashMap<GuildId, Vec<Channel>>,
    members: HashMap<GuildId, Vec<Member>>,
    online: HashMap<GuildId, HashSet<UserId>>,
    logs: HashMap<ChannelId, MessageLog>,
    /// O texto selecionável de cada mensagem do canal aberto (só dele, para não pesar).
    texts: HashMap<MessageId, text_editor::Content>,
    /// Até onde você leu cada canal e conversa privada, guardado também no `config.txt`.
    marks: ReadMarks,
    /// A janela está em foco: só assim a conversa aberta conta como lida.
    focused: bool,
    /// O número no ícone da barra de tarefas (0 apagado).
    taskbar: usize,
    alerts: Alerts,
    /// Os seus sons de entrada e saída.
    my_sounds: MySounds,
    /// Os sons de entrada e saída das pessoas, já baixados, pelo id.
    sound_cache: HashMap<SoundId, Arc<Clip>>,
    /// O som sendo enviado.
    sound_busy: Option<SoundKind>,
    board: Board,
    /// O último som de entrada ou saída de cada pessoa.
    chime_throttle: chime::Throttle<UserId>,
    /// O último som de mensagem nova de cada conversa ou canal.
    message_throttle: chime::Throttle<ChannelId>,
    typing: Typing,
    selected_guild: Option<GuildId>,
    selected_channel: Option<ChannelId>,
    conn: ConnState,
    ws: Option<UnboundedSender<ClientEvent>>,
    message_ttl_days: Option<u32>,
    /// Você é o administrador do Call, segundo o servidor.
    admin: bool,
    notice: Option<(String, Instant)>,
    /// Aviso curto e bom (ex.: convite copiado), no canto de cima à direita, até o instante.
    toast: Option<(String, Instant)>,
    draft: String,
    last_typing: Option<Instant>,
    loading_older: bool,
    forms: Forms,
    /// Relógio do [`Typing`], em milissegundos desde a abertura.
    started: Instant,
    /// Um refresh foi recusado: o `main` volta para o login.
    pub expired: bool,
    call: Option<Call>,
    voice_session: u64,
    /// Mute e deaf, que valem entre chamadas, e o ausente, que acaba com ela.
    controls: VoiceControls,
    /// Desde quando você está ausente pelo botão, enquanto o `controls.away` vale.
    away_at: Instant,
    /// A ausência automática, com o computador parado.
    idle: Idle,
    prefs: voice::Prefs,
    /// Microfones e saídas, com as Configurações abertas.
    audio_dialog: Option<(Vec<Device>, Vec<Device>)>,
    section: Section,
    /// Quem está na voz em cada servidor, segundo o servidor. É o que mostra quem está num
    /// canal para quem não está nele.
    voice_states: HashMap<GuildId, HashMap<UserId, VoiceState>>,
    /// Desde quando está em andamento a chamada de cada canal de voz.
    call_clocks: CallClocks,
    /// Desde quando cada pessoa ausente está assim, no relógio do `clock_ms`.
    away_since: HashMap<UserId, i64>,
    /// Com o Push-to-Talk ligado, o microfone só abre com a tecla apertada.
    ptt: Option<Ptt>,
    capturing_key: bool,
    /// Esperando a tecla de atender (`true`) ou de recusar, na aba Notificações.
    capturing_call_key: Option<bool>,
    call_keys: settings::CallKeys,
    /// O modo de entrada; no Push-to-Talk, o `ptt` tem a tecla registrada.
    input_mode: InputMode,
    /// O cancelamento de ruído do microfone, e a vigia da volta automática para o Padrão.
    noise: voice::NoiseMode,
    overload: voice::Overload,
    auto_threshold: AutoThreshold,
    mic_test: Option<MicTest>,
    /// O nível do microfone para o medidor, com o teste ou a chamada abertos.
    mic_level: Option<f32>,
    /// Volume de cada pessoa na chamada. Só vale para você e fica guardado.
    volumes: voice::Volumes,
    /// De quem é o menu de volume aberto, e onde.
    volume_open: Option<(String, Point)>,
    member_menu: Option<MemberMenu>,
    channel_menu: Option<(ChannelId, Point)>,
    restrictions: Option<RestrictionsDialog>,
    guild_menu: Option<(GuildId, Point)>,
    confirm: Option<Confirm>,
    /// A lista de transferência aberta: o servidor e o membro escolhido.
    transfer: Option<(GuildId, Option<UserId>)>,
    /// O diálogo de moderação aberto, deste servidor.
    moderation_open: Option<GuildId>,
    invite: Option<InviteDialog>,
    member_filter: String,
    cursor: Point,
    /// A largura da coluna de canais e amigos, de `SIDE_MIN` a 35% da janela.
    side_width: f32,
    window: iced::Size,
    resizing_side: bool,
    /// A altura da faixa da chamada privada, depois de arrastada; antes, 60% da janela.
    call_height: Option<f32>,
    /// O arrasto da faixa: onde o mouse começou, a altura de então e os limites.
    call_drag: Option<(f32, f32, f32, f32)>,
    /// Amigos e pedidos (ADR 0001), e se a tela de Amigos está aberta.
    friends: Vec<Relationship>,
    friends_open: bool,
    friend_menu: Option<(UserId, Point)>,
    /// A conversa aberta na tela de Amigos; sem ela, o meio mostra os pedidos.
    dm_open: Option<UserId>,
    /// As suas conversas privadas (ADR 0001).
    dms: Vec<Dm>,
    /// A chamada privada tocando ou em andamento.
    dm_call: Option<DmCall>,
    /// Ligar para esta pessoa assim que a conversa com ela abrir.
    pending_call: Option<UserId>,
    /// A transferência aberta é para o dono poder sair.
    transfer_to_leave: bool,
    /// O toque escolhido pela pessoa (o nome do arquivo e o áudio); sem ele, o padrão.
    ringtone: Option<(String, Arc<Clip>)>,
    /// O toque tocando nas Configurações.
    preview: Option<Ringer>,
    /// O diálogo de compartilhar aberto.
    share_picker: Option<SharePicker>,
    /// A câmera está ligando: outro clique espera.
    camera_pending: bool,
    /// A tela assistida e a prévia da sua.
    watched_frames: Frames,
    own_frames: Frames,
    /// As câmeras ligadas na chamada, pela identidade de cada pessoa.
    camera_frames: HashMap<String, Frames>,
    /// A câmera ampliada (identidade). Divide a área grande com a tela assistida: uma por vez.
    zoomed_camera: Option<String>,
    /// A última anotação da memória no log, com a tela no ar ou assistindo.
    memory_log: Option<Instant>,
    /// A tela assistida toma a janela toda.
    fullscreen: bool,
    /// Assistir a esta pessoa assim que a tela dela aparecer na sala (entrou para assistir).
    pending_watch: Option<String>,
    /// A quem você está para oferecer o controle.
    control_offer: Option<remote::Person>,
    /// Marcado na pergunta: o controle alcança os programas de administrador.
    control_admin: bool,
    /// O menu de atalhos do controle remoto, aberto neste ponto.
    shortcut_menu: Option<Point>,
    /// O menu de opções da sua transmissão, aberto neste ponto.
    share_menu: Option<Point>,
    /// O diálogo de qualidade da transmissão no ar.
    quality_open: bool,
    /// Na tela cheia, o mouse está na faixa dos controles; fora dela, eles ficam até `hud_until`.
    hud_hover: bool,
    hud_until: Instant,
}

/// O aviso de digitação vale 8 s nos outros clients; reenvia um pouco antes.
const TYPING_RESEND: Duration = Duration::from_secs(7);
const NOTICE_TTL: Duration = Duration::from_secs(6);
/// De quanto em quanto tempo a memória vai para o log com a tela no ar ou assistindo.
const MEMORY_LOG_EVERY: Duration = Duration::from_secs(30);
/// Quanto os controles da tela cheia ficam depois que o mouse sai de perto deles.
const HUD_LINGER: Duration = Duration::from_secs(3);

/// Por quanto tempo o app tenta voltar para a sala do Nexus depois de a conexão cair.
/// Cobre o roteador do servidor reiniciando, que leva alguns minutos.
const REJOIN_FOR: Duration = Duration::from_secs(600);

/// A primeira espera antes de entrar de novo; dobra a cada tentativa, até 16 vezes ela.
const REJOIN_FIRST_WAIT: Duration = Duration::from_millis(500);
/// A faixa de baixo da tela cheia que mostra os controles quando o mouse chega.
const HUD_ZONE: f32 = 140.0;
/// Controlando outro computador, a beirada de cima que mostra os controles.
const HUD_EDGE: f32 = 4.0;
const TOAST_TTL: Duration = Duration::from_secs(2);
const INVITE_TOAST_TTL: Duration = Duration::from_secs(30);

impl Chat {
    pub fn new(api: ApiClient, me: User) -> (Self, Task<Msg>) {
        let saved = settings::load();
        voice::set_input_mode(saved.input_mode);
        voice::set_noise_mode(saved.noise);
        log::info!("voz: modo de entrada {}", saved.input_mode.encode());
        // A tecla salva é registrada de novo; se outro programa a pegou, fica sem PTT.
        let ptt = (saved.input_mode.kind == InputKind::PushToTalk)
            .then_some(saved.ptt.as_deref())
            .flatten()
            .and_then(|key| Ptt::new(key.parse().ok()?).ok());
        let chat = Self {
            me,
            api,
            guilds: Vec::new(),
            channels: HashMap::new(),
            members: HashMap::new(),
            online: HashMap::new(),
            logs: HashMap::new(),
            texts: HashMap::new(),
            marks: ReadMarks::restore(saved.read.clone(), BTreeMap::new()),
            focused: true,
            // Diferente de tudo: a primeira conta acerta o que uma sessão anterior deixou.
            taskbar: usize::MAX,
            alerts: saved.alerts,
            my_sounds: MySounds::default(),
            sound_cache: HashMap::new(),
            sound_busy: None,
            board: Board::default(),
            chime_throttle: chime::Throttle::default(),
            message_throttle: chime::Throttle::default(),
            typing: Typing::default(),
            selected_guild: None,
            selected_channel: None,
            conn: ConnState::Connecting,
            ws: None,
            message_ttl_days: None,
            admin: false,
            notice: None,
            toast: None,
            draft: String::new(),
            last_typing: None,
            loading_older: false,
            forms: Forms::default(),
            started: Instant::now(),
            expired: false,
            call: None,
            voice_session: 0,
            controls: VoiceControls::default(),
            away_at: Instant::now(),
            idle: Idle::new(Instant::now()),
            prefs: saved.prefs,
            audio_dialog: None,
            voice_states: HashMap::new(),
            call_clocks: CallClocks::default(),
            away_since: HashMap::new(),
            ptt,
            capturing_key: false,
            capturing_call_key: None,
            call_keys: saved.call_keys.clone(),
            input_mode: saved.input_mode,
            noise: saved.noise,
            overload: voice::Overload::default(),
            auto_threshold: AutoThreshold::default(),
            mic_test: None,
            mic_level: None,
            volumes: saved.volumes,
            volume_open: None,
            member_menu: None,
            channel_menu: None,
            restrictions: None,
            guild_menu: None,
            confirm: None,
            transfer: None,
            moderation_open: None,
            invite: None,
            member_filter: String::new(),
            section: Section::Audio,
            cursor: Point::ORIGIN,
            side_width: SIDE_MIN,
            window: iced::Size::new(1100.0, 720.0),
            resizing_side: false,
            call_height: None,
            call_drag: None,
            friends: Vec::new(),
            friends_open: false,
            friend_menu: None,
            dm_open: None,
            dms: Vec::new(),
            dm_call: None,
            pending_call: None,
            transfer_to_leave: false,
            ringtone: None,
            preview: None,
            share_picker: None,
            camera_pending: false,
            watched_frames: Frames::default(),
            own_frames: Frames::default(),
            camera_frames: HashMap::new(),
            zoomed_camera: None,
            memory_log: None,
            fullscreen: false,
            pending_watch: None,
            share_menu: None,
            control_offer: None,
            control_admin: false,
            shortcut_menu: None,
            quality_open: false,
            hud_hover: false,
            hud_until: Instant::now(),
        };
        let guilds = chat.call(|api| async move { api.my_guilds().await }, Msg::Guilds);
        let ringtone = match saved.ringtone {
            Some(name) => load_ringtone(name, None),
            None => Task::none(),
        };
        let sounds = chat.call(|api| async move { api.my_sounds().await }, Msg::MySounds);
        let task = Task::batch([guilds, chat.load_friends(), chat.load_dms(), ringtone, sounds]);
        (chat, task)
    }

    fn now_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    /// Uma chamada da API em segundo plano, com o erro embrulhado para caber numa mensagem.
    fn call<T, F>(
        &self,
        f: impl FnOnce(ApiClient) -> F,
        map: impl Fn(Res<T>) -> Msg + Send + 'static,
    ) -> Task<Msg>
    where
        F: Future<Output = Result<T, ApiError>> + Send + 'static,
        T: Send + 'static,
    {
        let fut = f(self.api.clone());
        Task::perform(async move { fut.await.map_err(Arc::new) }, map)
    }

    fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// Mostra o erro de uma ação, ou marca a sessão como encerrada.
    fn report(&mut self, err: &ApiError) {
        if err.is_unauthorized() {
            self.expired = true;
        } else {
            self.notify(err.to_string());
        }
    }

    fn send_ws(&self, event: ClientEvent) {
        if let Some(tx) = &self.ws {
            let _ = tx.unbounded_send(event);
        }
    }

    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        let task = self.handle(msg);
        // Quem você assistia parou (ou você saiu da voz): a tela cheia acaba junto.
        let windowed = self.set_fullscreen(self.fullscreen);
        let feeds = self.follow_screens();
        let task = Task::batch([task, self.sync_read(), windowed, feeds]);
        let messages = self
            .selected_channel
            .and_then(|c| self.logs.get(&c))
            .map(MessageLog::messages)
            .unwrap_or_default();
        sync_texts(&mut self.texts, messages);
        task
    }

    fn handle(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Gateway(event) => return self.on_gateway(event),
            Msg::Tick => {
                self.typing.prune(self.now_ms());
                if self.notice.as_ref().is_some_and(|(_, at)| at.elapsed() >= NOTICE_TTL) {
                    self.notice = None;
                }
                if self.toast.as_ref().is_some_and(|(_, until)| *until <= Instant::now()) {
                    self.toast = None;
                }
                if self.call.is_some() {
                    // O WebRTC regrava a supressão clássica ao publicar o microfone.
                    voice::set_noise_mode(self.noise);
                    if self.noise == voice::NoiseMode::Advanced
                        && self.overload.check(Instant::now(), voice::denoise_slow_frames())
                    {
                        log::warn!("voz: o RNNoise atrasou o áudio; voltando para o Padrão");
                        self.noise = voice::NoiseMode::Standard;
                        voice::set_noise_mode(self.noise);
                        self.save_settings();
                        self.notify(
                            "O cancelamento de ruído Avançado deixou o áudio lento neste computador. Voltei para o Padrão.",
                        );
                    }
                }
                self.check_idle();
                self.log_memory();
                if self.refuse_late_requests() {
                    return attention(false);
                }
            }
            Msg::Noise(mode) => {
                self.noise = mode;
                self.overload = voice::Overload::default();
                voice::set_noise_mode(mode);
                self.save_settings();
                log::info!("voz: cancelamento de ruído {}", mode.encode());
            }
            Msg::Guilds(Ok(guilds)) => {
                self.guilds = guilds;
                for guild in &self.guilds {
                    self.send_ws(ClientEvent::Subscribe { guild_id: guild.id });
                }
                // Os canais de todos: sem eles, uma mensagem de um servidor ainda não aberto não
                // tem como ser reconhecida (nem marca o ícone dele).
                let mut tasks: Vec<_> =
                    self.guilds.iter().skip(1).map(|g| self.load_channels(g.id)).collect();
                if let Some(first) = self.guilds.first() {
                    tasks.push(self.select_guild(first.id));
                }
                return Task::batch(tasks);
            }
            Msg::Channels(guild, Ok(channels)) => {
                self.channels.insert(guild, channels);
                if self.selected_guild == Some(guild) {
                    return self.select_first_text(guild);
                }
            }
            Msg::Members(guild, Ok(members)) => {
                self.members.insert(guild, members);
            }
            Msg::Page(channel, page, Ok(messages)) => return self.on_page(channel, page, messages),
            Msg::Sent(_, Ok(message)) => {
                if let Some(log) = self.logs.get_mut(&message.channel_id) {
                    log.merge([message]);
                }
            }
            Msg::Sent(content, Err(err)) => {
                if self.draft.is_empty() {
                    self.draft = content;
                }
                self.report(&err);
            }
            Msg::Joined(Ok(guild)) => {
                self.forms = Forms::default();
                let id = guild.id;
                if !self.guilds.iter().any(|g| g.id == id) {
                    self.guilds.push(guild);
                }
                self.send_ws(ClientEvent::Subscribe { guild_id: id });
                return self.select_guild(id);
            }
            Msg::Joined(Err(err)) => {
                self.forms.busy = false;
                match &*err {
                    ApiError::Api { body, .. } if body.code == ErrorCode::NotFound => {
                        self.notify("Convite não encontrado, vencido ou esgotado.");
                    }
                    other => self.report(other),
                }
            }
            Msg::ChannelCreated(guild, kind, Ok(channel)) => {
                let id = channel.id;
                self.channels.entry(guild).or_default().push(channel);
                self.forms.channel_name.clear();
                if kind == ChannelKind::Text {
                    return self.select_channel(id);
                }
            }
            Msg::Left(guild, Ok(())) => return self.forget_guild(guild),
            Msg::Page(_, page, Err(err)) => {
                if matches!(page, Page::Older) {
                    self.loading_older = false;
                }
                self.report(&err);
            }
            Msg::Guilds(Err(err))
            | Msg::Channels(_, Err(err))
            | Msg::Members(_, Err(err))
            | Msg::ChannelCreated(_, _, Err(err))
            | Msg::Moderated(Err(err))
            | Msg::Restrictions(_, Err(err))
            | Msg::ModerationSaved(Err(err))
            | Msg::Deleted(_, Err(err))
            | Msg::Transferred(Err(err))
            | Msg::Left(_, Err(err))
            | Msg::Friends(Err(err))
            | Msg::FriendAccepted(Err(err))
            | Msg::FriendRemoved(_, Err(err))
            | Msg::Dms(Err(err))
            | Msg::DmOpened(Err(err)) => self.report(&err),
            Msg::Dms(Ok(list)) => {
                self.dms = list;
                return self.call(|api| async move { api.reads().await }, Msg::Reads);
            }
            Msg::Reads(res) => {
                match res {
                    Ok(list) => self.marks.sync(&list),
                    // Um servidor antigo não guarda as marcas: vale o que este PC sabe.
                    Err(err)
                        if matches!(
                            &*err,
                            ApiError::Api { status: 404, .. } | ApiError::Status(404)
                        ) => {}
                    Err(err) => self.report(&err),
                }
                return self.load_unread();
            }
            Msg::ReadTold => {}
            Msg::Focus(focused) => {
                self.focused = focused;
            }
            Msg::Alerts(alerts) => {
                self.alerts = alerts;
                self.save_settings();
            }
            Msg::DmOpened(Ok(dm)) => {
                let (user, channel) = (dm.user.id, dm.channel_id);
                self.dms.retain(|d| d.channel_id != channel);
                self.dms.push(dm);
                if self.friends_open && self.dm_open == Some(user) {
                    let select = self.select_channel(channel);
                    let place = match self.pending_call.take_if(|u| *u == user) {
                        Some(_) => self.place_call(channel),
                        None => Task::none(),
                    };
                    return Task::batch([select, place]);
                }
            }
            Msg::Friends(Ok(list)) => self.friends = list,
            Msg::OpenFriends => {
                self.friends_open = true;
                self.dm_open = None;
                self.forms.adding = false;
                self.member_menu = None;
                self.selected_guild = None;
                self.selected_channel = None;
            }
            Msg::FriendDialog(open) => {
                self.forms.friend_open = open;
                self.forms.friend_name.clear();
                self.forms.friend_error = None;
            }
            Msg::FriendName(value) => {
                self.forms.friend_name = value;
                self.forms.friend_error = None;
            }
            Msg::OpenDm(user) => {
                self.friend_menu = None;
                self.dm_open = Some(user);
                self.draft.clear();
                if let Some(dm) = self.dms.iter().find(|d| d.user.id == user) {
                    return self.select_channel(dm.channel_id);
                }
                self.selected_channel = None;
                return self.call(move |api| async move { api.open_dm(user).await }, Msg::DmOpened);
            }
            Msg::FriendMenu(user) => {
                self.volume_open = None;
                self.member_menu = None;
                self.channel_menu = None;
                self.friend_menu = Some((user, self.cursor));
            }
            Msg::AddFriend(username) => {
                self.member_menu = None;
                return self.call(
                    move |api| async move { api.request_friend(&username).await },
                    Msg::FriendAdded,
                );
            }
            Msg::FriendAdded(Ok(rel)) => {
                self.forms.friend_open = false;
                self.forms.friend_name.clear();
                let toast = match rel.relation {
                    Relation::Friend => {
                        format!("Agora você e {} são amigos", rel.user.display_name)
                    }
                    _ => "Pedido de amizade enviado".to_owned(),
                };
                self.toast = Some((toast, Instant::now() + TOAST_TTL));
                friends::upsert(&mut self.friends, rel);
            }
            Msg::FriendAdded(Err(err)) => {
                let not_found =
                    matches!(&*err, ApiError::Api { body, .. } if body.code == ErrorCode::NotFound);
                let message = if not_found {
                    "Ninguém com esse nome de usuário.".to_owned()
                } else {
                    err.to_string()
                };
                if self.forms.friend_open && !err.is_unauthorized() {
                    self.forms.friend_error = Some(message);
                } else if not_found {
                    self.notify(message);
                } else {
                    self.report(&err);
                }
            }
            Msg::AcceptFriend(user) => {
                self.friend_menu = None;
                return self.call(
                    move |api| async move { api.accept_friend(user).await },
                    Msg::FriendAccepted,
                );
            }
            Msg::FriendAccepted(Ok(rel)) => friends::upsert(&mut self.friends, rel),
            Msg::CancelFriend(user) => {
                self.friend_menu = None;
                self.member_menu = None;
                return self.call(
                    move |api| async move { api.cancel_friend_request(user).await },
                    move |res| Msg::FriendRemoved(user, res),
                );
            }
            Msg::FriendRemoved(user, Ok(())) => self.friends.retain(|r| r.user.id != user),
            Msg::SelectGuild(guild) => {
                // Trocar de servidor desiste de criar ou entrar num.
                self.forms.adding = false;
                return self.select_guild(guild);
            }
            Msg::SelectChannel(channel) => return self.select_channel(channel),
            Msg::LoadOlder => return self.load_older(),
            Msg::Select(id, action) => {
                if let Some(content) = self.texts.get_mut(&id) {
                    select(content, action);
                }
            }
            Msg::Draft(value) => {
                self.draft = value;
                // Avisa que está digitando no máximo a cada 7 s.
                if let Some(channel) = self.selected_channel
                    && !self.draft.is_empty()
                    && self.last_typing.is_none_or(|at| at.elapsed() > TYPING_RESEND)
                {
                    self.last_typing = Some(Instant::now());
                    self.send_ws(ClientEvent::TypingStart { channel_id: channel });
                }
            }
            Msg::Send => return self.send_message(),
            Msg::Dialog(open) => self.forms.adding = open,
            Msg::GuildName(value) => self.forms.guild_name = value,
            Msg::InviteCode(value) => self.forms.invite = value,
            Msg::CreateGuild => {
                let name = self.forms.guild_name.trim().to_owned();
                if !name.is_empty() && !self.forms.busy {
                    self.forms.busy = true;
                    return self.call(
                        move |api| async move { api.create_guild(&name).await },
                        Msg::Joined,
                    );
                }
            }
            Msg::JoinGuild => {
                let code = self.forms.invite.trim().to_owned();
                if !code.is_empty() && !self.forms.busy {
                    self.forms.busy = true;
                    return self
                        .call(move |api| async move { api.join_invite(&code).await }, Msg::Joined);
                }
            }
            Msg::ChannelName(value) => self.forms.channel_name = value,
            Msg::ChannelVoice(voice) => self.forms.channel_voice = voice,
            Msg::CreateChannel => {
                let name = self.forms.channel_name.trim().to_owned();
                let Some(guild) = self.selected_guild else { return Task::none() };
                if name.is_empty() {
                    return Task::none();
                }
                let kind =
                    if self.forms.channel_voice { ChannelKind::Voice } else { ChannelKind::Text };
                let req = CreateChannelRequest { name, kind };
                return self.call(
                    move |api| async move { api.create_channel(guild, &req).await },
                    move |res| Msg::ChannelCreated(guild, kind, res),
                );
            }
            Msg::CopyInvite(code) => {
                self.toast = Some(("Convite copiado".to_owned(), Instant::now() + TOAST_TTL));
                return iced::clipboard::write(code);
            }
            Msg::GuildMenu(guild) => {
                self.volume_open = None;
                self.member_menu = None;
                self.channel_menu = None;
                self.guild_menu = Some((guild, self.cursor));
            }
            Msg::ServerSettings(guild) => {
                let _ = self.handle(Msg::CloseMenu);
                let select = if self.selected_guild == Some(guild) {
                    Task::none()
                } else {
                    self.select_guild(guild)
                };
                let open = self.handle(Msg::Settings(Some(Section::Server)));
                return Task::batch([select, open]);
            }
            Msg::Ask(confirm) => {
                self.guild_menu = None;
                self.friend_menu = None;
                self.confirm = Some(confirm);
            }
            Msg::CancelConfirm => self.confirm = None,
            Msg::Confirmed => return self.confirmed(),
            Msg::OpenTransfer(guild) => {
                self.member_filter.clear();
                self.transfer = Some((guild, None));
                self.transfer_to_leave = false;
            }
            Msg::OpenModeration(guild) => {
                self.member_filter.clear();
                self.moderation_open = Some(guild);
            }
            Msg::CloseModeration => self.moderation_open = None,
            Msg::OpenInvite(guild) => {
                self.invite = Some(InviteDialog {
                    guild,
                    single: true,
                    lasts: InviteDuration::OneDay,
                    uses: Some(10),
                    busy: false,
                    listing: false,
                    note: String::new(),
                    history: Vec::new(),
                });
                return self.call(
                    move |api| async move { api.invites(guild).await },
                    move |res| Msg::Invites(guild, res),
                );
            }
            Msg::Invites(guild, res) => match res {
                Ok(list) => {
                    if let Some(d) = self.invite.as_mut().filter(|d| d.guild == guild) {
                        d.history = list;
                    }
                }
                Err(err) => self.report(&err),
            },
            Msg::RevokeInvite(code) => {
                let Some(guild) = self.invite.as_ref().map(|d| d.guild) else {
                    return Task::none();
                };
                return self.call(
                    {
                        let code = code.clone();
                        move |api| async move { api.revoke_invite(guild, &code).await }
                    },
                    move |res| Msg::InviteRevoked(code.clone(), res),
                );
            }
            Msg::InviteRevoked(code, res) => {
                // 404: já tinha vencido ou outro moderador revogou; some da lista do mesmo jeito.
                let gone = match &res {
                    Ok(()) => true,
                    Err(err) => {
                        matches!(&**err, ApiError::Api { body, .. } if body.code == ErrorCode::NotFound)
                    }
                };
                if !gone {
                    if let Err(err) = res {
                        self.report(&err);
                    }
                    return Task::none();
                }
                if let Some(d) = &mut self.invite {
                    let now = chrono::Utc::now();
                    for invite in d.history.iter_mut().filter(|i| i.code == code) {
                        invite.revoked = true;
                        invite.expires_at = invite.expires_at.min(now);
                    }
                    sort_invites(&mut d.history, now);
                }
                self.toast = Some(("Convite revogado".to_owned(), Instant::now() + TOAST_TTL));
            }
            Msg::CloseInvite => self.invite = None,
            Msg::InviteList(open) => {
                if let Some(d) = &mut self.invite {
                    d.listing = open;
                }
            }
            Msg::InviteMode(single) => {
                if let Some(d) = &mut self.invite {
                    d.single = single;
                }
            }
            Msg::InviteLasts(Lasts(lasts)) => {
                if let Some(d) = &mut self.invite {
                    d.lasts = lasts;
                }
            }
            Msg::InviteUses(Uses(uses)) => {
                if let Some(d) = &mut self.invite {
                    d.uses = uses;
                }
            }
            Msg::InviteNote(note) => {
                if let Some(d) = &mut self.invite {
                    d.note = note.chars().take(INVITE_NOTE_MAX).collect();
                }
            }
            Msg::CreateInvite => {
                let Some(d) = &mut self.invite else { return Task::none() };
                d.busy = true;
                let guild = d.guild;
                let base = if d.single {
                    CreateInviteRequest::single_use()
                } else {
                    CreateInviteRequest { expires_in: d.lasts, max_uses: d.uses, note: None }
                };
                let req = CreateInviteRequest { note: Some(d.note.clone()), ..base };
                return self.call(
                    move |api| async move { api.create_invite(guild, &req).await },
                    Msg::InviteCreated,
                );
            }
            Msg::InviteCreated(res) => {
                if let Some(d) = &mut self.invite {
                    d.busy = false;
                }
                match res {
                    Ok(invite) => {
                        let code = invite.code.clone();
                        if let Some(d) = &mut self.invite {
                            d.note.clear();
                            d.history.push(invite);
                            sort_invites(&mut d.history, chrono::Utc::now());
                        }
                        // Fica mais tempo: é o jeito de ver o código gerado.
                        self.toast = Some((
                            format!("Convite {code} criado e copiado"),
                            Instant::now() + INVITE_TOAST_TTL,
                        ));
                        return iced::clipboard::write(code);
                    }
                    Err(err) => self.report(&err),
                }
            }
            Msg::MemberFilter(value) => self.member_filter = value,
            Msg::TransferTo(user) => {
                if let Some((_, chosen)) = &mut self.transfer {
                    *chosen = Some(user);
                }
            }
            Msg::CloseTransfer => self.transfer = None,
            Msg::Deleted(guild, Ok(())) => {
                self.audio_dialog = None;
                self.transfer = None;
                self.moderation_open = None;
                return self.forget_guild(guild);
            }
            Msg::Transferred(Ok(guild)) => {
                self.transfer = None;
                self.moderation_open = None;
                let owner = self.display_name(guild.id, guild.owner_id);
                self.notify(format!("{owner} agora é o dono de {}.", guild.name));
                return self.guild_updated(guild);
            }
            // Uma voz por vez: entrar num canal de servidor encerra a chamada privada.
            Msg::JoinVoice(guild, channel) => {
                let end = self.end_dm_call();
                let open = self.open_voice_page(guild, channel);
                return Task::batch([end, self.join_voice(Some(guild), channel), open]);
            }
            Msg::VoiceJoined(session, result) => {
                let current = self.call.as_mut().filter(|c| c.session == session);
                match (current, result) {
                    (Some(call), Ok(handle)) => {
                        let uplink = handle.clone().uplink();
                        let rejoin = call.rejoin.take();
                        // Entrou para assistir: a tela já entra na primeira leitura da sala.
                        if let Some(who) = &self.pending_watch {
                            call.watching = Some(who.clone());
                        }
                        call.connected(handle, self.controls.deafened, &self.volumes);
                        if call.watching.is_some() {
                            self.pending_watch = None;
                        }
                        self.send_voice_state();
                        // O mute ou a tecla podem ter mudado enquanto conectava.
                        self.apply_mic();
                        let uplink = Task::perform(uplink, move |ok| {
                            Msg::Voice(session, voice::Event::Uplink(ok))
                        });
                        // Voltou depois de a conexão cair: a tela e a câmera que estavam no ar
                        // voltam junto.
                        let Some(rejoin) = rejoin else { return uplink };
                        log::info!("voz nova: reconectou na tentativa {}", rejoin.attempt);
                        let share = match rejoin.share {
                            Some((source, audio, quality)) => {
                                self.start_share(source, audio, quality)
                            }
                            None => Task::none(),
                        };
                        let camera = if rejoin.camera { self.start_camera() } else { Task::none() };
                        return Task::batch([uplink, share, camera]);
                    }
                    (Some(call), Err(err)) if call.rejoin.is_some() => {
                        log::warn!("voz nova: a reconexão falhou ({err})");
                        return self.rejoin();
                    }
                    (Some(_), Err(err)) => {
                        self.call = None;
                        self.notify(format!("Não consegui entrar na chamada: {err}"));
                    }
                    // Saiu (ou trocou de canal) enquanto conectava.
                    (None, Ok(handle)) => return Task::perform(handle.close(), |()| Msg::Done),
                    (None, Err(_)) => {}
                }
            }
            Msg::Voice(session, event) => {
                let Some(call) = self.call.as_mut().filter(|c| c.session == session) else {
                    return Task::none();
                };
                match event {
                    voice::Event::Changed => {
                        let sharing = call.sharing();
                        // Entrou para assistir: pede a tela nesta mesma leitura. Pedir depois
                        // tirava e recolocava a inscrição da faixa, e a imagem não chegava.
                        if let Some(who) = &self.pending_watch {
                            call.watching = Some(who.clone());
                        }
                        call.refresh(self.controls.deafened, &self.volumes);
                        if call.watching.is_some() {
                            self.pending_watch = None;
                        }
                        // A janela compartilhada fechou: os outros param de ver o AO VIVO.
                        if sharing != call.sharing() {
                            self.send_voice_state();
                        }
                    }
                    voice::Event::Speakers(ids) => {
                        call.speaking = ids.into_iter().collect();
                        if call.speaking.contains(&self.me.id.to_string())
                            && self.idle.active(Instant::now())
                        {
                            self.send_voice_state();
                        }
                    }
                    voice::Event::Uplink(true) => log::info!("voz: envio do áudio conectado"),
                    // Reconectando, o estado e o aviso ficam com a reconexão.
                    voice::Event::Uplink(false) if call.status == voice::Status::Connected => {
                        log::error!(
                            "voz: a conexão de envio não abriu em 15 s; os outros não te ouvem \
                             (firewall, antivírus ou rede bloqueando o WebRTC?)"
                        );
                        call.status = voice::Status::NoUplink;
                        self.notify(
                            "Os outros não estão te ouvindo: a conexão de envio do áudio não abriu. \
                             Veja o log em %APPDATA%\\Call\\log.txt.",
                        );
                    }
                    voice::Event::Uplink(false) => {}
                    voice::Event::Control(news) => return self.on_control(news),
                    // A sala caiu sem você sair: entra de novo sozinho (a chamada só acaba quando
                    // você sai, fecha o app ou fica sem internet).
                    voice::Event::Disconnected => return self.rejoin(),
                    // O servidor tirou você (saiu por outra janela, o canal foi apagado, perdeu
                    // a permissão): não volta. A chamada privada acaba pelo aviso do servidor.
                    voice::Event::Removed(reason) => {
                        let task = self.leave_voice();
                        self.notify(format!("Você saiu da chamada de voz: {reason}."));
                        return task;
                    }
                }
            }
            Msg::LeaveVoice => return self.leave_voice(),
            Msg::SharePicker(true) => {
                self.share_menu = None;
                // Trocando o que transmite: começa com a qualidade e o som de agora.
                let now = self.call.as_ref().and_then(Call::share);
                self.share_picker = Some(SharePicker {
                    quality: now.map_or_else(screen::Quality::default, |s| s.quality),
                    audio: now.is_some_and(|s| s.audio),
                    ..SharePicker::default()
                });
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(screen::sources).await.unwrap_or_default()
                    },
                    Msg::ShareSources,
                );
            }
            Msg::SharePicker(false) => self.share_picker = None,
            Msg::ShareSources(list) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.sources.clone_from(&list);
                    picker.loaded = true;
                    return Task::run(screen::thumbnails(list), |(id, thumb)| {
                        Msg::ShareThumb(id, thumb)
                    });
                }
            }
            Msg::ShareThumb(id, thumb) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.thumbs.insert(id, thumb);
                }
            }
            Msg::ShareTab(windows) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.windows = windows;
                }
            }
            Msg::ShareAudio(on) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.audio = on;
                }
            }
            Msg::ShareQuality(quality) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.quality = quality;
                }
            }
            Msg::Share(source) => {
                let picker = self.share_picker.take().unwrap_or_default();
                return self.start_share(source, picker.audio, picker.quality);
            }
            Msg::ShareMenu => {
                let _ = self.handle(Msg::CloseMenu);
                self.share_menu = Some(self.cursor);
            }
            Msg::QualityDialog(open) => {
                self.share_menu = None;
                self.quality_open = open;
            }
            Msg::Restream(quality) => {
                self.quality_open = false;
                let Some(share) = self.call.as_ref().and_then(Call::share).cloned() else {
                    return Task::none();
                };
                if share.quality != quality {
                    return self.start_share(share.source, share.audio, quality);
                }
            }
            Msg::Hud(inside) => {
                self.hud_hover = inside;
                if !inside {
                    self.hud_until = Instant::now() + HUD_LINGER;
                }
            }
            Msg::Shared(session, res) => {
                match (self.call.as_mut().filter(|c| c.session == session), res) {
                    (Some(call), Ok(share)) => {
                        call.set_share(Some(share));
                        self.quality_open = false;
                        call.refresh(self.controls.deafened, &self.volumes);
                        self.own_frames = Frames::default();
                        self.send_voice_state();
                    }
                    // Saiu da voz enquanto começava.
                    (None, Ok(share)) => share.stop(),
                    (_, Err(err)) => {
                        log::error!("tela: não começou ({err})");
                        self.notify(format!("Não consegui compartilhar a tela: {err}"));
                    }
                }
            }
            Msg::StopShare => {
                self.share_menu = None;
                if let Some(call) = &mut self.call {
                    call.set_share(None);
                    call.refresh(self.controls.deafened, &self.volumes);
                    self.send_voice_state();
                }
            }
            Msg::ToggleControl => {
                let Some(call) = &mut self.call else { return Task::none() };
                let Some(room) = call.nexus_room() else { return Task::none() };
                let Some((id, name)) = call.watched().and_then(|p| Some((p.id?, p.name.clone())))
                else {
                    return Task::none();
                };
                match call.control.ask(id) {
                    Ask::Unavailable => {}
                    Ask::Request => {
                        room.ask_control(id);
                        self.toast = Some((
                            format!("Pedido enviado. Esperando {name} permitir."),
                            Instant::now() + NOTICE_TTL,
                        ));
                        call.control.asked(remote::Person { id, name });
                    }
                    Ask::Cancel | Ask::Release => room.release_control(id),
                }
            }
            Msg::OfferControl(guest) => {
                self.volume_open = None;
                self.control_admin = false;
                self.control_offer = self
                    .call
                    .as_ref()
                    .map(|call| remote::Person { id: guest, name: call.name_of(guest) });
            }
            Msg::ConfirmOffer(confirm) => {
                let admin = std::mem::take(&mut self.control_admin);
                let Some(guest) = self.control_offer.take().filter(|_| confirm) else {
                    return Task::none();
                };
                let Some(call) = &mut self.call else { return Task::none() };
                let Some(room) = call.nexus_room() else { return Task::none() };
                room.offer_control(guest.id);
                self.toast = Some((
                    format!("Controle oferecido. Esperando {} aceitar.", guest.name),
                    Instant::now() + NOTICE_TTL,
                ));
                call.control.offered(guest, admin, Instant::now());
            }
            Msg::AnswerOffer(accept) => {
                let Some(call) = &mut self.call else { return Task::none() };
                let Some(host) = call.control.take_offer().filter(|_| accept) else {
                    return attention(false);
                };
                return Task::batch([attention(false), self.accept_offer(host)]);
            }
            Msg::ControlAdmin(on) => self.control_admin = on,
            Msg::ShortcutMenu => {
                let _ = self.handle(Msg::CloseMenu);
                self.shortcut_menu = Some(self.cursor);
            }
            Msg::SendShortcut(shortcut) => {
                self.shortcut_menu = None;
                if let Some(guest) = self.call.as_ref().and_then(Call::guest) {
                    guest.shortcut(shortcut, Instant::now());
                }
            }
            Msg::AnswerControl(guest, allow) => {
                let admin = std::mem::take(&mut self.control_admin);
                let Some(call) = &mut self.call else { return Task::none() };
                let Some(room) = call.nexus_room() else { return Task::none() };
                let monitor = call.shared_monitor().filter(|_| allow);
                let Some(person) = call.control.answered(guest, monitor.is_some()) else {
                    return Task::none();
                };
                let Some(monitor) = monitor else {
                    room.refuse_control(guest);
                    return attention(false);
                };
                let session = call.session;
                let grant = remote::Grant { guest, name: person.name, monitor, admin };
                if admin {
                    self.toast = Some((
                        "Confirme no aviso do Windows para incluir os programas de administrador."
                            .to_owned(),
                        Instant::now() + NOTICE_TTL,
                    ));
                }
                let start = Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || room.allow_control(&grant))
                            .await
                            .unwrap_or_else(|err| Err(err.to_string()))
                    },
                    move |res| Msg::ControlReady(session, guest, res),
                );
                return Task::batch([attention(false), start]);
            }
            Msg::ControlReady(session, guest, res) => {
                // Saiu da chamada enquanto a faixa abria: ela fechou com a sala.
                let Some(call) = self.call.as_mut().filter(|c| c.session == session) else {
                    return Task::none();
                };
                match res {
                    // A pessoa desistiu, ou a tela mudou, enquanto a faixa abria.
                    Ok(()) if !call.control.expects(guest) => {
                        if let Some(room) = call.nexus_room() {
                            room.forget_guest(guest);
                        }
                    }
                    Ok(()) => {}
                    Err(err) => {
                        call.control.failed();
                        log::error!("controle remoto: não começou ({err})");
                        self.notify(format!("Não deu para liberar o controle: {err}."));
                    }
                }
            }
            Msg::ToggleCamera => {
                let Some(call) = self.call.as_mut() else { return Task::none() };
                if call.camera_on() {
                    call.set_camera(None);
                    call.refresh(self.controls.deafened, &self.volumes);
                    self.send_voice_state();
                    return Task::none();
                }
                return self.start_camera();
            }
            Msg::CameraStarted(session, res) => {
                self.camera_pending = false;
                match (self.call.as_mut().filter(|c| c.session == session), res) {
                    (Some(call), Ok(camera)) => {
                        call.set_camera(Some(camera));
                        call.refresh(self.controls.deafened, &self.volumes);
                        self.send_voice_state();
                    }
                    // Saiu da voz enquanto ligava.
                    (None, Ok(camera)) => camera.stop(),
                    (_, Err(err)) => {
                        log::error!("câmera: não ligou ({err})");
                        self.notify(format!("Não consegui ligar a câmera: {err}"));
                    }
                }
            }
            Msg::ZoomCamera(who) => {
                // Tela e câmera dividem a área grande: ampliar a câmera para de assistir.
                if who.is_some() && self.call.as_ref().is_some_and(|c| c.watching.is_some()) {
                    let _ = self.handle(Msg::Watch(None));
                }
                self.zoomed_camera = who;
            }
            Msg::Watch(who) => {
                if who.is_some() {
                    self.zoomed_camera = None;
                }
                self.watched_frames = Frames::default();
                self.pending_watch = None;
                if let Some(call) = &mut self.call {
                    call.watching = who;
                    call.refresh(self.controls.deafened, &self.volumes);
                }
            }
            Msg::WatchUser(guild, user) => {
                self.member_menu = None;
                self.volume_open = None;
                let identity = user.to_string();
                let here = self.call.as_ref().filter(|c| {
                    c.guild == Some(guild) && c.participants.iter().any(|p| p.identity == identity)
                });
                if let Some(channel) = here.map(|c| c.channel) {
                    let open = self.open_voice_page(guild, channel);
                    return Task::batch([open, self.handle(Msg::Watch(Some(identity)))]);
                }
                let channel = self
                    .voice_states
                    .get(&guild)
                    .and_then(|states| states.get(&user))
                    .and_then(|s| s.channel_id);
                if let Some(channel) = channel {
                    let join = self.handle(Msg::JoinVoice(guild, channel));
                    // Assiste quando a sala conectar e a tela dele aparecer.
                    self.pending_watch = Some(identity);
                    return join;
                }
            }
            Msg::FrameReady(feed, key, received) => {
                let frames = match feed {
                    Feed::Watched => Some(&mut self.watched_frames),
                    Feed::Own => Some(&mut self.own_frames),
                    Feed::Camera => self.camera_frames.values_mut().find(|f| f.playing(&key)),
                };
                if let Some(frames) = frames.filter(|f| f.playing(&key)) {
                    frames.received = Some(received);
                    frames.count += 1;
                }
            }
            Msg::FullScreen(on) => return self.set_fullscreen(on),
            Msg::Escape => return self.escape(),
            Msg::PlaceCall(channel) => return self.place_call(channel),
            Msg::AcceptCall => {
                let Some(call) = self.dm_call.as_mut().filter(|c| c.ringing_me()) else {
                    return Task::none();
                };
                call.mine = true;
                call.stop_ringing();
                let (channel, peer) = (call.channel, call.peer.id);
                // Uma voz por vez: atender sai do canal de voz do servidor.
                let leave = self.leave_voice();
                let accept = self
                    .call(move |api| async move { api.accept_call(channel).await }, Msg::CallSent);
                // Atendeu de qualquer tela (ou pela tecla): vai para a conversa, onde fica a chamada.
                let open = self.handle(Msg::MessageUser(peer));
                return Task::batch([leave, accept, open, attention(false)]);
            }
            Msg::DeclineCall => {
                let Some(call) = self.dm_call.take() else { return Task::none() };
                let channel = call.channel;
                let decline = self
                    .call(move |api| async move { api.decline_call(channel).await }, Msg::CallSent);
                return Task::batch([decline, attention(false)]);
            }
            Msg::EndCall => return self.end_dm_call(),
            Msg::PickRingtone => {
                self.preview = None;
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Toque da chamada")
                            .add_filter("Áudio", &ringtone::EXTENSIONS)
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    Msg::RingtonePicked,
                );
            }
            Msg::RingtonePicked(None) => {}
            Msg::RingtonePicked(Some(path)) => {
                let name =
                    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                return load_ringtone(name, Some(path));
            }
            Msg::RingtoneLoaded(name, Ok(clip)) => {
                // Escolhido nas Configurações (e não o salvo, lido ao abrir o app): grava e avisa.
                let picked = self.audio_dialog.is_some();
                self.ringtone = Some((name, clip));
                if picked {
                    self.save_settings();
                    self.toast =
                        Some(("Toque da chamada trocado".to_owned(), Instant::now() + TOAST_TTL));
                }
            }
            Msg::RingtoneLoaded(name, Err(err)) => {
                if self.audio_dialog.is_some() {
                    self.notify(format!("{name} não serve de toque: {err}."));
                } else {
                    // O salvo não abriu mais: fica o padrão até a pessoa escolher outro.
                    log::warn!("chamada: o toque {name} não abriu ({err})");
                }
            }
            Msg::PreviewRingtone => {
                if self.preview.take().is_none() {
                    let clip = self.ringtone.as_ref().map(|(_, c)| c.clone());
                    match Ringer::start(self.prefs.output.clone(), clip) {
                        Ok(ringer) => self.preview = Some(ringer),
                        Err(err) => self.notify(format!("O toque não tocou ({err}).")),
                    }
                }
            }
            Msg::DefaultRingtone => {
                self.preview = None;
                self.ringtone = None;
                self.save_settings();
            }
            Msg::MessageUser(user) => {
                self.member_menu = None;
                let _ = self.handle(Msg::OpenFriends);
                return self.handle(Msg::OpenDm(user));
            }
            Msg::CallUser(user) => {
                let open = self.handle(Msg::MessageUser(user));
                if let Some(dm) = self.dms.iter().find(|d| d.user.id == user) {
                    let place = self.place_call(dm.channel_id);
                    return Task::batch([open, place]);
                }
                self.pending_call = Some(user);
                return open;
            }
            Msg::LeaveAsOwner(guild) => {
                self.guild_menu = None;
                self.member_filter.clear();
                self.transfer = Some((guild, None));
                self.transfer_to_leave = true;
                return self.load_members(guild);
            }
            Msg::CallSent(Err(err)) => {
                // A chamada que não saiu não fica pendurada na tela.
                if let Some(call) = self.dm_call.take() {
                    let leave = if call.active() { self.leave_voice() } else { Task::none() };
                    self.report(&err);
                    return Task::batch([leave, attention(false)]);
                }
                self.report(&err);
            }
            Msg::CallSent(Ok(())) => {}
            Msg::ToggleMute => {
                self.controls.toggle_mute();
                self.apply_controls();
            }
            Msg::ToggleDeaf => {
                self.controls.toggle_deaf();
                self.apply_controls();
            }
            Msg::ToggleAway => {
                self.controls.toggle_away();
                self.away_at = Instant::now();
                // Ninguém para ver: a câmera desliga, e só liga de novo se você quiser. A tela
                // fica, porque alguém pode estar assistindo.
                if self.controls.away
                    && let Some(call) = &mut self.call
                {
                    call.set_camera(None);
                }
                self.apply_controls();
            }
            Msg::Settings(section) => {
                self.audio_dialog = None;
                self.preview = None;
                self.mic_test = None;
                self.mic_level = None;
                self.board.close_edit();
                if let Some(section) = section {
                    self.section = section;
                    self.audio_dialog = Some(voice::devices());
                    if let (Section::Server, Some(guild)) = (section, self.selected_guild) {
                        return self.load_board(guild);
                    }
                }
            }
            Msg::Input(device) => {
                self.prefs.input = Some(device.id).filter(|id| !id.is_empty());
                self.apply_devices();
                self.save_settings();
                self.restart_mic_test();
            }
            Msg::Output(device) => {
                self.prefs.output = Some(device.id).filter(|id| !id.is_empty());
                self.apply_devices();
                self.save_settings();
                self.restart_mic_test();
            }
            Msg::PttCapture => {
                self.capturing_call_key = None;
                self.capturing_key = true;
            }
            Msg::CallKeyCapture(accept) => {
                self.capturing_key = false;
                self.capturing_call_key = Some(accept);
            }
            Msg::PttKey(event) => {
                if let (Some(accept), Some(code)) = (self.capturing_call_key, ptt::code_of(&event))
                {
                    self.capturing_call_key = None;
                    // Esc tira o atalho.
                    let key =
                        (code != global_hotkey::hotkey::Code::Escape).then(|| code.to_string());
                    let other =
                        if accept { &self.call_keys.decline } else { &self.call_keys.accept };
                    let ptt = self.ptt.as_ref().map(|p| &p.label);
                    if key.is_some() && (key.as_ref() == other.as_ref() || key.as_ref() == ptt) {
                        self.notify(format!("A tecla {code} já é um atalho do Call."));
                        return Task::none();
                    }
                    if accept {
                        self.call_keys.accept = key;
                    } else {
                        self.call_keys.decline = key;
                    }
                    self.save_settings();
                    return Task::none();
                }
                if let Some(code) = ptt::code_of(&event).filter(|_| self.capturing_key) {
                    self.capturing_key = false;
                    if code != global_hotkey::hotkey::Code::Escape {
                        // Solta a tecla antiga antes: pode ser a mesma.
                        self.ptt = None;
                        match Ptt::new(code) {
                            Ok(ptt) => self.ptt = Some(ptt),
                            Err(err) => self.notify(format!("Push-to-Talk: {err}.")),
                        }
                        self.apply_mic();
                        self.save_settings();
                    }
                }
            }
            Msg::Mode(kind) => {
                self.input_mode.kind = kind;
                self.capturing_key = false;
                if kind != InputKind::PushToTalk {
                    self.ptt = None;
                } else if self.ptt.is_none() {
                    // A tecla de antes volta; sem ela, espera a pessoa escolher.
                    let saved = settings::load().ptt.and_then(|key| key.parse().ok());
                    match saved.map(Ptt::new) {
                        Some(Ok(ptt)) => self.ptt = Some(ptt),
                        Some(Err(err)) => self.notify(format!("Push-to-Talk: {err}.")),
                        None => self.capturing_key = true,
                    }
                }
                self.apply_input_mode();
                self.save_settings();
                log::info!("voz: modo de entrada {}", self.input_mode.encode());
            }
            Msg::Threshold(db) => {
                self.input_mode.auto = false;
                self.input_mode.threshold_db = db;
                self.apply_input_mode();
            }
            Msg::PreviewMessageSound => self.play_clip(chime::message_clip()),
            Msg::PreviewSound(kind) => {
                let chime = if kind == SoundKind::Join { Chime::Join } else { Chime::Leave };
                return self.play_sound(chime, self.my_sounds.get(kind).map(|s| s.id));
            }
            Msg::MySounds(Ok(sounds)) => self.my_sounds = sounds,
            // Um servidor antigo, sem a rota: os sons ficam no padrão.
            Msg::MySounds(Err(err)) => log::warn!("sons: não li os meus ({err})"),
            Msg::PickSound(kind) => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Som de até 3 segundos")
                            .add_filter("Áudio", &ringtone::EXTENSIONS)
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    move |path| Msg::SoundPicked(kind, path),
                );
            }
            Msg::SoundPicked(_, None) => {}
            Msg::SoundPicked(kind, Some(path)) => {
                self.sound_busy = Some(kind);
                let name =
                    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || chime::prepare(&path, MAX_SECS))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    move |res| Msg::SoundPrepared(kind, name, res),
                );
            }
            Msg::SoundPrepared(kind, name, Ok(pcm)) => {
                return self.call(
                    move |api| async move { api.upload_sound(kind, &name, pcm).await },
                    move |res| Msg::SoundSaved(kind, res),
                );
            }
            Msg::SoundPrepared(_, _, Err(err)) => {
                self.sound_busy = None;
                self.notify(format!("Esse arquivo não serve: {err}."));
            }
            Msg::ResetSound(kind) => {
                return self.call(
                    move |api| async move { api.reset_sound(kind).await },
                    move |res| Msg::SoundSaved(kind, res),
                );
            }
            Msg::SoundSaved(kind, res) => {
                self.sound_busy = None;
                match res {
                    Ok(sounds) => {
                        self.my_sounds = sounds;
                        let which = if kind == SoundKind::Join { "entrada" } else { "saída" };
                        self.toast =
                            Some((format!("Som de {which} trocado"), Instant::now() + TOAST_TTL));
                    }
                    Err(err) => self.report(&err),
                }
            }
            Msg::Board(msg) => return self.on_board(msg),
            Msg::SoundFetched(id, chime, res) => {
                let clip = match res {
                    Ok(pcm) => Some(Arc::new(chime::from_pcm(&pcm))),
                    Err(err) => {
                        log::warn!("som {id}: não baixou ({err})");
                        None
                    }
                };
                if let Some(clip) = &clip {
                    self.sound_cache.insert(id, clip.clone());
                }
                if let Some(chime) = chime {
                    self.play_clip(clip.unwrap_or_else(|| chime.clip()));
                }
            }
            Msg::ThresholdSaved => {
                self.save_settings();
                log::info!("voz: modo de entrada {}", self.input_mode.encode());
            }
            Msg::Auto(on) => {
                self.input_mode.auto = on;
                self.auto_threshold = AutoThreshold::default();
                self.save_settings();
            }
            Msg::MicTest => {
                if self.mic_test.take().is_none() {
                    self.restart_mic_test_now();
                } else {
                    self.mic_level = None;
                }
            }
            Msg::Meter => {
                self.mic_level = match &self.mic_test {
                    Some(test) => Some(test.level_db()),
                    None => self.call.is_some().then(voice::mic_level_db),
                };
                if let Some(level) = self.mic_level
                    && self.input_mode.kind == InputKind::Voice
                    && self.input_mode.auto
                {
                    let db = self.auto_threshold.push(level);
                    if db != self.input_mode.threshold_db {
                        self.input_mode.threshold_db = db;
                        self.apply_input_mode();
                    }
                }
            }
            Msg::HotKey(id, pressed) => {
                if let Some(ptt) = self.ptt.as_mut().filter(|p| p.id() == id) {
                    ptt.held = pressed;
                    self.apply_mic();
                } else if pressed {
                    let key =
                        self.dm_call.as_ref().and_then(|c| c.keys.iter().find(|k| k.0.id() == id));
                    if let Some(&(_, accept)) = key {
                        return Task::done(if accept { Msg::AcceptCall } else { Msg::DeclineCall });
                    }
                }
            }
            Msg::Cursor(at) => {
                self.cursor = at;
                if self.resizing_side {
                    self.side_width = side_clamp(at.x - SIDE_LEFT, self.window.width);
                }
                if let Some((from, height, min, max)) = self.call_drag {
                    self.call_height = Some((height + at.y - from).clamp(min, max));
                }
            }
            Msg::ResizeSide => self.resizing_side = true,
            Msg::GoToVoice => {
                if let Some((guild, channel)) =
                    self.call.as_ref().and_then(|c| Some((c.guild?, c.channel)))
                {
                    return self.open_voice_page(guild, channel);
                }
                if let Some(peer) = self.dm_call.as_ref().map(|c| c.peer.id) {
                    let _ = self.update(Msg::OpenFriends);
                    return self.update(Msg::OpenDm(peer));
                }
            }
            Msg::ResizeCall(height, min, max) => {
                self.call_drag = Some((self.cursor.y, height, min, max));
            }
            Msg::DragEnd => {
                self.resizing_side = false;
                self.call_drag = None;
            }
            Msg::WindowSize(size) => {
                self.window = size;
                self.side_width = side_clamp(self.side_width, size.width);
            }
            Msg::VolumeOpen(identity) => {
                self.member_menu = None;
                self.volume_open = Some((identity, self.cursor));
            }
            Msg::ChannelMenu(channel) => {
                self.volume_open = None;
                self.member_menu = None;
                self.channel_menu = Some((channel, self.cursor));
            }
            Msg::OpenRestrictions(channel) => {
                self.channel_menu = None;
                return self.call(
                    move |api| async move { api.restrictions(channel).await },
                    move |res| Msg::Restrictions(channel, res),
                );
            }
            Msg::Restrictions(channel, Ok(list)) => {
                self.restrictions = Some(RestrictionsDialog { channel, list, busy: false });
            }
            Msg::Deny(target, send, value) => {
                if let Some(dialog) = &mut self.restrictions {
                    moderation::set_deny(&mut dialog.list, target, send, value);
                }
            }
            Msg::SaveRestrictions => {
                if let Some(dialog) = self.restrictions.as_mut().filter(|d| !d.busy) {
                    dialog.busy = true;
                    let (channel, list) = (dialog.channel, dialog.list.clone());
                    return self.call(
                        move |api| async move { api.set_restrictions(channel, &list).await },
                        Msg::RestrictionsSaved,
                    );
                }
            }
            // Os canais voltam pelo CHANNEL_PERMISSIONS_UPDATE, que chega a todos.
            Msg::RestrictionsSaved(Ok(_)) | Msg::CloseRestrictions => self.restrictions = None,
            Msg::RestrictionsSaved(Err(err)) => {
                if let Some(dialog) = &mut self.restrictions {
                    dialog.busy = false;
                }
                self.report(&err);
            }
            Msg::Flash(user) => {
                self.member_menu = None;
                self.friend_menu = None;
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("A imagem que aparece depois do clarão")
                            .add_filter("Imagem", &flash::EXTENSIONS)
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    move |path| Msg::FlashPicked(user, path),
                );
            }
            Msg::FlashPicked(_, None) => {}
            Msg::FlashPicked(user, Some(path)) => {
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || flash::prepare(&path))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    move |res| Msg::FlashPrepared(user, res),
                );
            }
            Msg::FlashPrepared(user, Ok(image)) => {
                return self.call(
                    move |api| async move { api.throw_flashbang(user, image).await },
                    Msg::FlashSent,
                );
            }
            Msg::FlashPrepared(_, Err(err)) => {
                self.notify(format!("Essa imagem não serve: {err}."));
            }
            Msg::FlashSent(Ok(())) => {
                self.toast = Some(("Flashbang enviada".to_owned(), Instant::now() + TOAST_TTL));
            }
            Msg::FlashSent(Err(err)) => self.report(&err),
            Msg::FlashFetched(Ok(image)) => flash::show(image),
            Msg::FlashFetched(Err(err)) => log::warn!("flashbang: não baixei a imagem ({err})"),
            Msg::MemberMenu(user) => {
                self.volume_open = None;
                self.channel_menu = None;
                self.member_menu =
                    Some(MemberMenu { user, at: self.cursor, step: MenuStep::Actions });
            }
            Msg::MenuStep(step) => {
                if let Some(menu) = &mut self.member_menu {
                    menu.step = step;
                }
            }
            Msg::CloseMenu => {
                self.share_menu = None;
                self.shortcut_menu = None;
                self.guild_menu = None;
                self.volume_open = None;
                self.member_menu = None;
                self.channel_menu = None;
                self.friend_menu = None;
                self.board.panel = None;
            }
            Msg::Moderate(guild, user, action) => {
                self.volume_open = None;
                self.member_menu = None;
                // A lista muda pelos eventos do servidor (GUILD_MEMBER_UPDATE e _REMOVE).
                return self.call(
                    move |api| async move {
                        match action {
                            Mod::Kick => api.kick(guild, user).await,
                            Mod::Timeout(d) => api.set_timeout(guild, user, d).await.map(drop),
                            Mod::ClearTimeout => api.clear_timeout(guild, user).await.map(drop),
                            Mod::SetRole(role) => api.set_role(guild, user, role).await.map(drop),
                            Mod::RemoveFromVoice(channel) => {
                                api.remove_from_voice(channel, user).await
                            }
                        }
                    },
                    Msg::Moderated,
                );
            }
            Msg::Moderated(Ok(())) => {}
            Msg::ModerationSwitch(guild, req) => {
                return self.call(
                    move |api| async move { api.update_moderation(guild, &req).await },
                    Msg::ModerationSaved,
                );
            }
            Msg::ModerationSaved(Ok(guild)) => return self.guild_updated(guild),
            Msg::Volume(identity, volume) => {
                if volume == 100 {
                    self.volumes.remove(&identity);
                } else {
                    self.volumes.insert(identity, volume.min(voice::VOLUME_MAX));
                }
                if let Some(call) = &mut self.call {
                    call.refresh(self.controls.deafened, &self.volumes);
                }
            }
            Msg::VolumeSaved => self.save_settings(),
            Msg::Done | Msg::Logout | Msg::News => {}
        }
        Task::none()
    }

    // --- Voz --------------------------------------------------------------------------------

    /// Entra na sala de `channel`: um canal de voz de `guild`, ou a conversa privada (`None`).
    fn join_voice(&mut self, guild: Option<GuildId>, channel: ChannelId) -> Task<Msg> {
        if self.call.as_ref().is_some_and(|c| c.channel == channel) {
            return Task::none();
        }
        let leave = self.leave_voice();
        // O teste usa o mesmo microfone; a chamada tem o medidor dela.
        self.mic_test = None;
        self.idle = Idle::new(Instant::now());
        self.voice_session += 1;
        let session = self.voice_session;
        self.call = Some(Call::new(guild, channel, session));
        let (api, mic_open, prefs) = (self.api.clone(), self.mic_live(), self.prefs.clone());
        let (identity, name) = (self.me.id.to_string(), self.me.display_name.clone());
        let join = Task::perform(
            voice::connect(api, channel, mic_open, prefs, identity, name),
            move |res| Msg::VoiceJoined(session, res),
        );
        let board = guild.map_or_else(Task::none, |guild| self.load_board(guild));
        Task::batch([leave, join, board])
    }

    /// A conexão com o Nexus caiu (ou a volta falhou): solta a sala antiga e tenta entrar de novo,
    /// com espera crescente. A chamada só acaba depois de [`REJOIN_FOR`] sem conseguir: aí a
    /// internet caiu de vez ou o servidor está fora do ar.
    fn rejoin(&mut self) -> Task<Msg> {
        let (mic_open, prefs, api) = (self.mic_live(), self.prefs.clone(), self.api.clone());
        let (identity, name) = (self.me.id.to_string(), self.me.display_name.clone());
        let Some(call) = self.call.as_mut() else { return Task::none() };
        let share = call.share().map(|s| (s.source.clone(), s.audio, s.quality));
        let camera = call.camera_on();
        let rejoin = call.rejoin.get_or_insert_with(|| voice::Rejoin {
            since: Instant::now(),
            attempt: 0,
            share: None,
            camera: false,
        });
        if share.is_some() {
            rejoin.share = share;
        }
        rejoin.camera |= camera;
        if rejoin.since.elapsed() > REJOIN_FOR {
            log::error!("voz nova: {} tentativas sem voltar; saindo da chamada", rejoin.attempt);
            let task = if call.guild.is_none() { self.end_dm_call() } else { self.leave_voice() };
            self.notify("A chamada caiu: sem conexão com o servidor de voz há 10 minutos.");
            return task;
        }
        let wait = REJOIN_FIRST_WAIT * (1 << rejoin.attempt.min(4));
        rejoin.attempt += 1;
        log::warn!(
            "voz nova: a conexão caiu; entrando de novo em {wait:?} (tentativa {})",
            rejoin.attempt
        );
        self.voice_session += 1;
        let session = self.voice_session;
        let close = call.drop_room(session);
        self.control_offer = None;
        self.control_admin = false;
        let channel = call.channel;
        self.send_voice_state();
        let join = Task::perform(
            async move {
                tokio::time::sleep(wait).await;
                voice::connect(api, channel, mic_open, prefs, identity, name).await
            },
            move |res| Msg::VoiceJoined(session, res),
        );
        Task::batch([Task::perform(close, |()| Msg::Done), join])
    }

    /// Uma novidade do controle remoto: atualiza o estado e avisa.
    fn on_control(&mut self, news: remote::News) -> Task<Msg> {
        let Some(call) = &mut self.call else { return Task::none() };
        if news == remote::News::ScreenUp {
            call.announce_control();
        }
        let mut control = std::mem::take(&mut call.control);
        let notice = control.apply(news, Instant::now(), |id| call.name_of(id));
        // O pedido é o aceite da sua oferta: você já permitiu.
        let accepted = match news {
            remote::News::Request(guest) => control.accepted(guest).map(|admin| (guest, admin)),
            _ => None,
        };
        call.control = control;
        match (notice, news) {
            // O seu controle acabou sem você querer.
            (Some(notice), remote::News::GuestEnded(..)) => self.notify(notice),
            (Some(notice), _) => self.toast = Some((notice, Instant::now() + NOTICE_TTL)),
            (None, _) => {}
        }
        if let Some((guest, admin)) = accepted {
            self.control_admin = admin;
            return self.handle(Msg::AnswerControl(guest, true));
        }
        match news {
            // Espera 30 s: pisca na barra de tarefas para quem está em outro app.
            remote::News::Request(_) | remote::News::Offer(_) => attention(true),
            remote::News::HostEnded(..) => {
                // A marca era para quem pedia: não fica para o próximo.
                self.control_admin = false;
                attention(false)
            }
            _ => Task::none(),
        }
    }

    /// Recusa os pedidos de controle que ninguém respondeu. `true` se houve algum.
    fn refuse_late_requests(&mut self) -> bool {
        let Some(call) = &mut self.call else { return false };
        let late = call.control.expired(Instant::now());
        let asked = call.control.offer().is_some();
        let ignored = call.control.expired_offer(Instant::now());
        let closed = !late.is_empty() || (asked && call.control.offer().is_none());
        if let Some(room) = call.nexus_room() {
            for person in &late {
                room.refuse_control(person.id);
            }
        }
        if closed {
            self.control_admin = false;
        }
        if let Some(guest) = ignored {
            self.toast = Some((
                format!("{} não aceitou o controle.", guest.name),
                Instant::now() + NOTICE_TTL,
            ));
        }
        closed
    }

    /// Liga a câmera na sala de agora.
    fn start_camera(&mut self) -> Task<Msg> {
        let Some(call) = self.call.as_ref() else { return Task::none() };
        if self.camera_pending {
            return Task::none();
        }
        let session = call.session;
        let Some(link) = call.nexus_room().and_then(|room| room.camera_link()) else {
            return Task::none();
        };
        self.camera_pending = true;
        Task::perform(camera::start_nexus(link, None), move |res| Msg::CameraStarted(session, res))
    }

    pub fn in_call(&self) -> bool {
        self.call.is_some()
    }

    /// Sai da chamada, se estiver numa. Também chamado pelo `main` no logout.
    pub fn leave_voice(&mut self) -> Task<Msg> {
        let Some(call) = self.call.take() else { return Task::none() };
        self.controls.away = false;
        self.volume_open = None;
        self.board.panel = None;
        self.control_offer = None;
        self.control_admin = false;
        self.pending_watch = None;
        self.watched_frames = Frames::default();
        self.prune_call_clocks();
        self.send_voice_state();
        Task::perform(call.close(), |()| Msg::Done)
    }

    /// Aceitou o controle que `host` ofereceu: abre a tela dele, se ainda não está aberta, e pede.
    /// Ele já permitiu ao oferecer, e o controle começa sozinho.
    fn accept_offer(&mut self, host: remote::Person) -> Task<Msg> {
        let Some(call) = &self.call else { return Task::none() };
        let here = self.selected_channel == Some(call.channel);
        let screen = call.participants.iter().find(|p| p.id == Some(host.id) && p.screen);
        let Some(identity) = screen.map(|p| p.identity.clone()) else {
            self.notify(format!("{} não está mais compartilhando a tela.", host.name));
            return Task::none();
        };
        let mut tasks = Vec::new();
        if self.audio_dialog.is_some() {
            tasks.push(self.handle(Msg::Settings(None)));
        }
        if !here {
            tasks.push(self.handle(Msg::GoToVoice));
        }
        if self.call.as_ref().is_some_and(|c| c.watching.as_ref() != Some(&identity)) {
            tasks.push(self.handle(Msg::Watch(Some(identity))));
        }
        if let Some(call) = &mut self.call {
            // Assiste já, sem esperar a próxima leitura: o servidor só aceita o pedido de quem
            // assiste à tela.
            let _ = call.watched_feed();
            if let Some(room) = call.nexus_room() {
                room.ask_control(host.id);
                call.control.asked(host);
            }
        }
        Task::batch(tasks)
    }

    /// Abre a página do canal de voz `channel`: a faixa da chamada e o chat dele.
    fn open_voice_page(&mut self, guild: GuildId, channel: ChannelId) -> Task<Msg> {
        self.forms.adding = false;
        let open = self.select_guild(guild);
        Task::batch([open, self.select_channel(channel)])
    }

    /// Compartilha `source` na chamada. Já no ar, a nova substitui a de agora quando começar.
    fn start_share(
        &mut self,
        source: screen::Source,
        audio: bool,
        quality: screen::Quality,
    ) -> Task<Msg> {
        let Some(call) = self.call.as_ref() else { return Task::none() };
        let session = call.session;
        let Some(link) =
            call.nexus_room().and_then(|room| room.screen_link(audio && source.window))
        else {
            return Task::none();
        };
        Task::perform(screen::start_nexus(link, source, audio, quality), move |res| {
            Msg::Shared(session, res)
        })
    }

    /// Com a tela no ar ou assistindo, anota a memória do app no log a cada [`MEMORY_LOG_EVERY`],
    /// com os quadros mostrados: um vazamento aparece no `log.txt` de quem reclamar.
    fn log_memory(&mut self) {
        let busy = self.call.as_ref().is_some_and(|c| c.share().is_some() || c.watching.is_some());
        if !busy {
            self.memory_log = None;
            return;
        }
        let now = Instant::now();
        let Some(last) = self.memory_log else {
            self.memory_log = Some(now);
            return;
        };
        if now.duration_since(last) < MEMORY_LOG_EVERY {
            return;
        }
        self.memory_log = Some(now);
        let mb = crate::memory::private_bytes().map_or(0, crate::memory::mb);
        log::info!(
            "memória: {mb} MB (quadros mostrados: prévia {}, assistida {})",
            self.own_frames.count,
            self.watched_frames.count
        );
    }

    /// Liga, troca ou para a descida dos quadros da tela assistida e da sua prévia, conforme a
    /// chamada. Roda a cada ciclo; só faz algo quando a faixa muda.
    fn follow_screens(&mut self) -> Task<Msg> {
        let call = self.call.as_ref();
        let watched = call.and_then(Call::watched_feed);
        let own = call
            .and_then(Call::share)
            .map(|share| (format!("own-{}", share.sid), share.preview.feed()));
        Task::batch([
            follow(&mut self.watched_frames, Feed::Watched, watched),
            follow(&mut self.own_frames, Feed::Own, own),
            self.follow_cameras(),
        ])
    }

    /// Liga e para a descida das câmeras: uma por pessoa com a câmera ligada na chamada, até
    /// 1080p (o shader encaixa no bloco); a sua, espelhada.
    fn follow_cameras(&mut self) -> Task<Msg> {
        let wanted = self.call.as_ref().map(Call::camera_tracks).unwrap_or_default();
        self.camera_frames.retain(|who, _| wanted.iter().any(|(w, ..)| w == who));
        // A câmera ampliada desligou (ou a pessoa saiu): volta aos blocos.
        if self.zoomed_camera.as_ref().is_some_and(|z| !wanted.iter().any(|(w, ..)| w == z)) {
            self.zoomed_camera = None;
        }
        let tasks: Vec<Task<Msg>> = wanted
            .into_iter()
            .map(|(who, key, track, _mine)| {
                let frames = self.camera_frames.entry(who).or_default();
                follow(frames, Feed::Camera, Some((key, track)))
            })
            .collect();
        Task::batch(tasks)
    }

    /// Liga ou desliga a tela cheia da tela assistida (a janela do app também fica cheia).
    fn set_fullscreen(&mut self, on: bool) -> Task<Msg> {
        let on = on && self.call.as_ref().is_some_and(|c| c.watching.is_some());
        if self.fullscreen == on {
            return Task::none();
        }
        self.fullscreen = on;
        // Os controles aparecem ao entrar e somem se o mouse não for até eles.
        self.hud_hover = false;
        self.hud_until = Instant::now() + HUD_LINGER;
        let mode = if on { iced::window::Mode::Fullscreen } else { iced::window::Mode::Windowed };
        iced::window::oldest().and_then(move |id| iced::window::set_mode::<Msg>(id, mode))
    }

    /// Liga para o amigo da conversa. Se ele já ligava, o servidor junta as duas e atende.
    fn place_call(&mut self, channel: ChannelId) -> Task<Msg> {
        if self.dm_call.as_ref().is_some_and(|c| c.channel != channel || c.i_called()) {
            return Task::none();
        }
        if let Some(call) = &mut self.dm_call {
            call.mine = true;
            call.stop_ringing();
        } else {
            let Some(dm) = self.dms.iter().find(|d| d.channel_id == channel) else {
                return Task::none();
            };
            self.dm_call = Some(DmCall::outgoing(self.me.id, channel, dm.user.clone()));
        }
        // Uma voz por vez: ligar sai do canal de voz do servidor.
        let leave = self.leave_voice();
        let place =
            self.call(move |api| async move { api.place_call(channel).await }, Msg::CallSent);
        Task::batch([leave, place])
    }

    /// Cancela ou desliga a chamada privada, se houver, e sai da sala dela.
    fn end_dm_call(&mut self) -> Task<Msg> {
        let Some(call) = self.dm_call.take() else { return Task::none() };
        let channel = call.channel;
        let leave = if self.call.as_ref().is_some_and(|c| c.channel == channel) {
            self.leave_voice()
        } else {
            Task::none()
        };
        let end = self.call(move |api| async move { api.end_call(channel).await }, Msg::CallSent);
        Task::batch([leave, end])
    }

    /// Um amigo está ligando: o diálogo, o toque e, fora de foco, o botão piscando na barra.
    fn on_ring(&mut self, channel: ChannelId, caller: User) -> Task<Msg> {
        // A sua própria ligação (desta ou de outra janela), ou já em outra chamada.
        if caller.id == self.me.id || self.dm_call.is_some() {
            return Task::none();
        }
        let mut call = DmCall::incoming(self.me.id, channel, caller);
        match Ringer::start(
            self.prefs.output.clone(),
            self.ringtone.as_ref().map(|(_, c)| c.clone()),
        ) {
            Ok(ringer) => call.ringer = Some(ringer),
            Err(err) => log::warn!("chamada: o toque não abriu ({err})"),
        }
        let keys = [(&self.call_keys.accept, true), (&self.call_keys.decline, false)];
        for (key, accept) in keys {
            let Some(code) = key.as_deref().and_then(|k| k.parse().ok()) else { continue };
            match Ptt::new(code) {
                Ok(hotkey) => call.keys.push((hotkey, accept)),
                Err(err) => log::warn!("chamada: atalho sem efeito ({err})"),
            }
        }
        self.dm_call = Some(call);
        let raise = if self.alerts.call_on_top { on_top() } else { Task::none() };
        Task::batch([raise, if self.focused { Task::none() } else { attention(true) }])
    }

    /// O relógio dos contadores de chamada, em ms desde a abertura.
    fn clock_ms(&self) -> i64 {
        i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    /// Guarda os tempos que vieram num estado de voz: o da chamada e o de quem está ausente.
    fn hear_times(&mut self, state: &VoiceState) {
        let now = self.clock_ms();
        match state.away_ms {
            Some(ms) => self.away_since.insert(state.user_id, now.saturating_sub_unsigned(ms)),
            None => self.away_since.remove(&state.user_id),
        };
        if let (Some(channel), Some(ms)) = (state.channel_id, state.call_ms) {
            self.call_clocks.heard(state.guild_id, channel, ms, now);
        }
    }

    /// Esquece o começo das chamadas dos canais que ficaram vazios. A sua fica mesmo com você fora
    /// da lista: a conexão pode ter caído e estar voltando.
    fn prune_call_clocks(&mut self) {
        let mine = self.call.as_ref().map(|c| c.channel);
        let states = &self.voice_states;
        self.call_clocks.retain(|guild, channel| {
            mine == Some(channel)
                || states
                    .get(&guild)
                    .is_some_and(|s| s.values().any(|v| v.channel_id == Some(channel)))
        });
    }

    /// O contador da chamada de um canal de voz, ou da chamada privada da conversa.
    fn call_time(&self, channel: ChannelId) -> Option<String> {
        let now = self.clock_ms();
        let private = self.dm_call.as_ref().filter(|c| c.channel == channel && c.active());
        let elapsed = match private {
            Some(call) => now.unsigned_abs().saturating_sub(call.state.since_ms),
            None => self.call_clocks.elapsed_ms(channel, now)?,
        };
        Some(call_time_label(elapsed))
    }

    /// Desde quando você está ausente, pelo botão ou pelo computador parado. Só nos canais de
    /// servidor: na chamada privada, o servidor não repassa o estado de ninguém.
    fn my_away(&self) -> Option<Instant> {
        self.call.as_ref()?.guild?;
        if self.controls.away { Some(self.away_at) } else { self.idle.since() }
    }

    /// "Ausente há 5 min", se `user` está ausente na voz.
    fn away_text(&self, user: UserId) -> Option<String> {
        let ms = if user == self.me.id && self.call.is_some() {
            u64::try_from(self.my_away()?.elapsed().as_millis()).unwrap_or(u64::MAX)
        } else {
            let since = self.away_since.get(&user)?;
            u64::try_from(self.clock_ms().saturating_sub(*since)).unwrap_or(0)
        };
        Some(away_label(ms))
    }

    /// Confere se o computador está parado e avisa quando você passa a ausente, ou volta.
    fn check_idle(&mut self) {
        let Some(call) = &self.call else { return };
        let now = Instant::now();
        let changed = match away::input_idle() {
            // Quem assiste a uma tela passa muito tempo sem mexer em nada.
            Some(input) if self.alerts.auto_away && call.watching.is_none() => {
                self.idle.check(now, input)
            }
            _ => self.idle.active(now),
        };
        if changed {
            self.send_voice_state();
        }
    }

    /// Avisa o servidor do canal de voz (só depois de conectado à sala), do mute, do deaf e da
    /// ausência.
    fn send_voice_state(&self) {
        // A sala da conversa privada não é de servidor: o servidor sabe dela pela chamada.
        let channel_id = self
            .call
            .as_ref()
            .filter(|c| c.status != voice::Status::Connecting && c.guild.is_some())
            .map(|c| c.channel);
        self.send_ws(ClientEvent::VoiceStateUpdate {
            channel_id,
            // Um app antigo não conhece a ausência: mostra pelo menos que você não fala.
            muted: self.controls.muted || self.controls.away,
            deafened: self.controls.deafened,
            screen: self.call.as_ref().is_some_and(Call::sharing),
            camera: self.call.as_ref().is_some_and(Call::camera_on),
            away_ms: self
                .my_away()
                .map(|since| u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)),
        });
    }

    /// Toca o som `id` de alguém, ou o padrão de `chime`. Um som ainda não baixado toca quando
    /// chega (ou o padrão, se não chegar).
    fn play_sound(&self, chime: Chime, id: Option<SoundId>) -> Task<Msg> {
        let Some(id) = id else {
            self.play_clip(chime.clip());
            return Task::none();
        };
        match self.sound_cache.get(&id) {
            Some(clip) => {
                self.play_clip(clip.clone());
                Task::none()
            }
            None => self.fetch_sound(id, Some(chime)),
        }
    }

    fn fetch_sound(&self, id: SoundId, play: Option<Chime>) -> Task<Msg> {
        self.call(
            move |api| async move { api.user_sound(id).await },
            move |res| Msg::SoundFetched(id, play, res),
        )
    }

    /// Baixa antes os sons de `states` que faltam, para tocarem sem esperar.
    fn prefetch_sounds<'a>(&self, states: impl IntoIterator<Item = &'a VoiceState>) -> Task<Msg> {
        let ids: HashSet<SoundId> = states
            .into_iter()
            .flat_map(|s| [s.join_sound, s.leave_sound])
            .flatten()
            .filter(|id| !self.sound_cache.contains_key(id))
            .collect();
        Task::batch(ids.into_iter().map(|id| self.fetch_sound(id, None)))
    }

    /// O som de mensagem nova, se esta for para tocar.
    fn message_sound(&mut self, message: &Message, mine: bool) {
        let channel = message.channel_id;
        // Um canal desconhecido é a conversa que um amigo acabou de abrir, ou um canal de servidor
        // criado há pouco.
        let private = self.dms.iter().any(|d| d.channel_id == channel)
            || (self.guild_of(channel).is_none()
                && message.author.as_ref().is_some_and(|a| {
                    friends::relation_with(&self.friends, a.id) == Relation::Friend
                }));
        let incoming = chime::Incoming {
            mine,
            text: message.kind == MessageKind::Text,
            private,
            // A tela cheia de quem você assiste cobre a conversa.
            on_screen: self.focused && !self.fullscreen && self.selected_channel == Some(channel),
            deafened: self.controls.deafened,
        };
        if chime::message_sounds(self.alerts, incoming)
            && self.message_throttle.allow(channel, Instant::now())
        {
            self.play_clip(chime::message_clip());
        }
    }

    fn play_clip(&self, clip: Arc<Clip>) {
        ringtone::play_once(self.prefs.output.clone(), clip, 1.0);
    }

    fn apply_controls(&mut self) {
        self.send_voice_state();
        self.apply_mic();
    }

    /// O microfone abre sem mute e sem deaf e, no Push-to-Talk, só com a tecla apertada (sem
    /// tecla escolhida, fica fechado).
    fn mic_live(&self) -> bool {
        self.controls.mic_open()
            && (self.input_mode.kind != InputKind::PushToTalk
                || self.ptt.as_ref().is_some_and(|p| p.held))
    }

    /// O limiar vai para a porta da chamada e para a do teste, e o microfone reabre ou fecha.
    fn apply_input_mode(&mut self) {
        voice::set_input_mode(self.input_mode);
        if let Some(test) = &self.mic_test {
            test.set_threshold(self.input_mode.gate_db());
        }
        self.apply_mic();
    }

    /// Reabre o teste com o microfone e a saída escolhidos, se ele estiver rodando.
    fn restart_mic_test(&mut self) {
        if self.mic_test.take().is_some() {
            self.restart_mic_test_now();
        }
    }

    fn restart_mic_test_now(&mut self) {
        self.auto_threshold = AutoThreshold::default();
        match MicTest::start(&self.prefs, self.input_mode.gate_db()) {
            Ok(test) => self.mic_test = Some(test),
            Err(err) => self.notify(format!("O teste do microfone não abriu ({err}).")),
        }
    }

    fn apply_mic(&mut self) {
        let open = self.mic_live();
        if let Some(call) = &mut self.call {
            call.set_mic(open);
            call.refresh(self.controls.deafened, &self.volumes);
        }
    }

    fn save_settings(&self) {
        let saved = settings::load();
        settings::save(&Settings {
            prefs: self.prefs.clone(),
            // Fora do Push-to-Talk a tecla fica guardada para quando ele voltar.
            ptt: self.ptt.as_ref().map(|p| p.label.clone()).or(saved.ptt.clone()),
            input_mode: self.input_mode,
            noise: self.noise,
            volumes: self.volumes.clone(),
            read: self.marks.read().clone(),
            alerts: self.alerts,
            ringtone: self.ringtone.as_ref().map(|(name, _)| name.clone()),
            call_keys: self.call_keys.clone(),
            // A versão vista é do `main`; aqui só não pode se perder.
            ..saved
        });
    }

    fn apply_devices(&self) {
        if let Some(call) = &self.call {
            call.set_devices(&self.prefs);
        }
    }

    /// Esc fecha o que está por cima, na ordem das camadas do
    /// [`Chat::view`]. A chamada recebida não fecha: ela se atende ou se recusa.
    fn escape(&mut self) -> Task<Msg> {
        let close = if self.dm_call.as_ref().is_some_and(|c| c.ringing_me() && !c.mine) {
            return Task::none();
        } else if let Some(guest) = self.control_request() {
            Msg::AnswerControl(guest.id, false)
        } else if self.control_offered().is_some() {
            Msg::AnswerOffer(false)
        } else if self.control_offer.is_some() {
            Msg::ConfirmOffer(false)
        } else if self.quality_open {
            Msg::QualityDialog(false)
        } else if self.share_picker.is_some() {
            Msg::SharePicker(false)
        } else if self.confirm.is_some() {
            Msg::CancelConfirm
        } else if self.forms.friend_open {
            Msg::FriendDialog(false)
        } else if self.invite.as_ref().is_some_and(|d| d.listing) {
            Msg::InviteList(false)
        } else if self.invite.is_some() {
            Msg::CloseInvite
        } else if self.moderation_open.is_some() {
            Msg::CloseModeration
        } else if self.transfer.is_some() {
            Msg::CloseTransfer
        } else if self.audio_dialog.is_some() {
            Msg::Settings(None)
        } else if self.restrictions.is_some() {
            Msg::CloseRestrictions
        } else if self.forms.adding {
            Msg::Dialog(false)
        } else if self.fullscreen && self.board.panel.is_none() {
            Msg::FullScreen(false)
        } else {
            Msg::CloseMenu
        };
        self.handle(close)
    }

    pub fn voice_subscription(&self) -> iced::Subscription<Msg> {
        let call = match &self.call {
            Some(call) => call.subscription().with(call.session).map(|(s, e)| Msg::Voice(s, e)),
            None => iced::Subscription::none(),
        };
        let ring_keys = self.dm_call.as_ref().is_some_and(|c| !c.keys.is_empty());
        let held = match self.ptt.is_some() || ring_keys {
            true => ptt::events().map(|(id, pressed)| Msg::HotKey(id, pressed)),
            false => iced::Subscription::none(),
        };
        let capture = match self.capturing_key || self.capturing_call_key.is_some() {
            true => iced::keyboard::listen().map(Msg::PttKey),
            false => iced::Subscription::none(),
        };
        let auto = self.input_mode.kind == InputKind::Voice && self.input_mode.auto;
        let measuring = self.mic_test.is_some()
            || (self.call.is_some() && (self.audio_dialog.is_some() || auto));
        let meter = match measuring {
            true => iced::time::every(Duration::from_millis(100)).map(|_| Msg::Meter),
            false => iced::Subscription::none(),
        };
        // Esperando uma tecla de atalho, o Esc é dela (tira o atalho).
        let escape = match self.capturing_key || self.capturing_call_key.is_some() {
            true => iced::Subscription::none(),
            false => iced::event::listen_with(escape_key),
        };
        iced::Subscription::batch([call, held, capture, meter, escape])
    }

    // --- WebSocket --------------------------------------------------------------------------

    fn on_gateway(&mut self, event: gateway::Event) -> Task<Msg> {
        match event {
            gateway::Event::Connected(tx) => {
                self.ws = Some(tx);
                self.conn = ConnState::Connected;
                return self.on_connected();
            }
            gateway::Event::Server(event) => return self.apply(event),
            gateway::Event::Disconnected => {
                // Sem conexão, não dá para saber quem está online.
                self.ws = None;
                self.online.clear();
                for friend in &mut self.friends {
                    friend.online = false;
                }
                self.typing = Typing::default();
                self.conn = ConnState::Connecting;
            }
            gateway::Event::Reconnecting { in_secs } => {
                self.conn = ConnState::Reconnecting { in_secs };
            }
            gateway::Event::Unauthorized => self.expired = true,
        }
        Task::none()
    }

    /// Conectou (ou reconectou): inscreve em todos os servidores e recupera o que perdeu.
    fn on_connected(&mut self) -> Task<Msg> {
        for guild in &self.guilds {
            self.send_ws(ClientEvent::Subscribe { guild_id: guild.id });
        }
        self.online.clear();
        // Diz ao servidor onde está na voz (se ele reiniciou, é assim que fica sabendo).
        self.send_voice_state();
        let catch_up = self.logs.keys().map(|&channel| self.catch_up(channel));
        // Quem entrou nos servidores enquanto a conexão estava caída.
        let members = self.members.keys().map(|&guild| self.load_members(guild));
        // A presença dos amigos e os pedidos que chegaram com a conexão caída.
        let friends = [self.load_friends(), self.load_dms()].into_iter();
        let tasks: Vec<_> = catch_up.chain(members).chain(friends).collect();
        Task::batch([Task::batch(tasks), self.reload_boards()])
    }

    fn apply(&mut self, event: ServerEvent) -> Task<Msg> {
        match event {
            ServerEvent::Hello { message_ttl_days, admin, .. } => {
                self.message_ttl_days = message_ttl_days;
                self.admin = admin;
            }
            // A imagem desce antes: o clarão e ela aparecem sem espera no meio.
            ServerEvent::Flashbang { id } => {
                return self
                    .call(move |api| async move { api.flashbang(id).await }, Msg::FlashFetched);
            }
            ServerEvent::SoundPlay { guild_id, channel_id, sound_id, user_id } => {
                return self.sound_played(guild_id, channel_id, sound_id, user_id);
            }
            ServerEvent::GuildSoundsUpdate { guild_id } => return self.board_changed(guild_id),
            ServerEvent::CallRing { channel_id, caller } => {
                return self.on_ring(channel_id, caller);
            }
            ServerEvent::CallAccepted { channel_id } => {
                // O contador da chamada começa aqui, para os dois.
                let now_ms = self.clock_ms().unsigned_abs();
                let Some(call) = self.dm_call.as_mut().filter(|c| c.channel == channel_id) else {
                    return Task::none();
                };
                if !call.mine {
                    // Outra janela sua atendeu.
                    self.dm_call = None;
                    return attention(false);
                }
                call.stop_ringing();
                let callee = call.state.callee;
                let _ = call.state.accept(callee, now_ms);
                return Task::batch([self.join_voice(None, channel_id), attention(false)]);
            }
            ServerEvent::CallEnded { channel_id, reason } => {
                let Some(call) = self.dm_call.take_if(|c| c.channel == channel_id) else {
                    return Task::none();
                };
                if let Some(notice) =
                    call_core::ended_notice(reason, call.i_called(), &call.peer.display_name)
                {
                    self.notify(notice);
                }
                let leave = if self.call.as_ref().is_some_and(|c| c.channel == channel_id) {
                    self.leave_voice()
                } else {
                    Task::none()
                };
                return Task::batch([leave, attention(false)]);
            }
            ServerEvent::Subscribed { guild_id, online, voice } => {
                self.online.insert(guild_id, online.into_iter().collect());
                let mut tasks: Vec<_> =
                    voice.iter().map(|state| self.ensure_member(guild_id, state.user_id)).collect();
                tasks.push(self.prefetch_sounds(&voice));
                // Com a conexão caída, uma chamada pode ter acabado e outra começado. A sua
                // continua: o servidor pode ter reiniciado e perdido o começo dela.
                let mine = self.call.as_ref().map(|c| c.channel);
                self.call_clocks.retain(|g, c| g != guild_id || mine == Some(c));
                for state in &voice {
                    self.hear_times(state);
                }
                self.voice_states
                    .insert(guild_id, voice.into_iter().map(|s| (s.user_id, s)).collect());
                return Task::batch(tasks);
            }
            ServerEvent::VoiceStateUpdate(state) => {
                let mine = self
                    .call
                    .as_ref()
                    .filter(|c| c.guild == Some(state.guild_id))
                    .map(|c| c.channel);
                let guild = self.voice_states.entry(state.guild_id).or_default();
                let old = guild.get(&state.user_id).and_then(|s| s.channel_id);
                match state.channel_id {
                    Some(_) => guild.insert(state.user_id, state),
                    None => guild.remove(&state.user_id),
                };
                self.prune_call_clocks();
                self.hear_times(&state);
                let me = self.me.id == state.user_id;
                let mut tasks = vec![self.prefetch_sounds([&state])];
                if let Some(chime) = chime::chime_for(me, mine, old, state.channel_id)
                    && !self.controls.deafened
                    // Os seus não contam: trocar de servidor toca a saída e logo a entrada.
                    && (me || self.chime_throttle.allow(state.user_id, Instant::now()))
                {
                    let id = match chime {
                        Chime::Join => state.join_sound,
                        Chime::Leave => state.leave_sound,
                    };
                    tasks.push(self.play_sound(chime, id));
                }
                if state.channel_id.is_some() {
                    tasks.push(self.ensure_member(state.guild_id, state.user_id));
                }
                return Task::batch(tasks);
            }
            ServerEvent::PresenceUpdate { guild_id, user_id, status } => {
                let set = self.online.entry(guild_id).or_default();
                match status {
                    PresenceStatus::Online => set.insert(user_id),
                    PresenceStatus::Offline => set.remove(&user_id),
                };
                return self.ensure_member(guild_id, user_id);
            }
            ServerEvent::MessageCreate(message) => {
                let channel = message.channel_id;
                let mut task = Task::none();
                if let Some(author) = &message.author {
                    self.typing.stop(channel, author.id);
                    // Autor que entrou no servidor sem abrir um WebSocket (sem presença).
                    if let Some(guild) = self.guild_of(channel) {
                        task = self.ensure_member(guild, author.id);
                    }
                }
                let mine = message.author.as_ref().is_some_and(|a| a.id == self.me.id);
                self.message_sound(&message, mine);
                if !mine {
                    self.marks.arrived(channel, message.id);
                }
                if let Some(dm) = self.dms.iter_mut().find(|d| d.channel_id == channel) {
                    dm.last_message_id = dm.last_message_id.max(Some(message.id));
                    // Sem a conversa carregada, a página traz esta e as outras não lidas.
                    if !mine && !self.logs.contains_key(&channel) {
                        task = Task::batch([task, self.load_unread()]);
                    }
                } else if self.guild_of(channel).is_none() {
                    // Uma conversa que o amigo acabou de abrir com você.
                    task = Task::batch([task, self.load_dms()]);
                }
                if let Some(log) = self.logs.get_mut(&channel) {
                    log.merge([message]);
                }
                return task;
            }
            ServerEvent::ReadUpdate { channel_id, message_id } => {
                self.marks.told_elsewhere(channel_id, message_id);
            }
            ServerEvent::TypingStart { channel_id, user_id, .. }
            | ServerEvent::DmTyping { channel_id, user_id } => {
                self.typing.start(channel_id, user_id, self.now_ms());
            }
            ServerEvent::GuildMemberUpdate { guild_id, user_id, role, timeout_until } => {
                let member = self
                    .members
                    .get_mut(&guild_id)
                    .and_then(|list| list.iter_mut().find(|m| m.user.id == user_id));
                if let Some(member) = member {
                    member.role = role;
                    member.timeout_until = timeout_until;
                }
                // O cargo muda o que você pode em cada canal.
                if user_id == self.me.id {
                    return self.load_channels(guild_id);
                }
            }
            ServerEvent::GuildUpdate(guild) => return self.guild_updated(guild),
            ServerEvent::GuildDelete { guild_id } => {
                // Quem excluiu já tirou o servidor da lista pela resposta, ou tira agora: sem aviso.
                if let Some(guild) = self.guilds.iter().find(|g| g.id == guild_id)
                    && guild.owner_id != self.me.id
                {
                    let name = guild.name.clone();
                    self.notify(format!("O servidor {name} foi excluído pelo dono."));
                }
                return self.forget_guild(guild_id);
            }
            ServerEvent::ChannelPermissionsUpdate { guild_id, .. } => {
                return self.load_channels(guild_id);
            }
            ServerEvent::GuildMemberAdd { guild_id, member } => {
                if let Some(list) = self.members.get_mut(&guild_id)
                    && !list.iter().any(|m| m.user.id == member.user.id)
                {
                    list.push(member);
                }
            }
            ServerEvent::GuildMemberRemove { guild_id, user_id } => {
                if user_id == self.me.id {
                    // Quem sai pelo botão já tirou o servidor da lista; aqui só chega a expulsão.
                    if let Some(name) =
                        self.guilds.iter().find(|g| g.id == guild_id).map(|g| g.name.clone())
                    {
                        self.notify(format!("Você foi removido do servidor {name}."));
                    }
                    return self.forget_guild(guild_id);
                }
                if let Some(list) = self.members.get_mut(&guild_id) {
                    list.retain(|m| m.user.id != user_id);
                }
            }
            ServerEvent::FriendUpdate(rel) => friends::upsert(&mut self.friends, rel),
            ServerEvent::FriendPresence { user_id, status } => {
                friends::set_online(&mut self.friends, user_id, status == PresenceStatus::Online);
            }
            // O servidor recusar um evento não muda a tela.
            ServerEvent::HeartbeatAck | ServerEvent::Error { .. } => {}
        }
        Task::none()
    }

    // --- Servidores e canais ----------------------------------------------------------------

    /// O "tem certeza?" foi confirmado: faz a ação.
    fn confirmed(&mut self) -> Task<Msg> {
        match self.confirm.take() {
            Some(Confirm::Leave(guild)) => self.call(
                move |api| async move { api.leave_guild(guild).await },
                move |res| Msg::Left(guild, res),
            ),
            Some(Confirm::Delete(guild)) => self.call(
                move |api| async move { api.delete_guild(guild).await },
                move |res| Msg::Deleted(guild, res),
            ),
            Some(Confirm::TransferAndLeave(guild, user)) => {
                self.transfer = None;
                self.call(
                    move |api| async move {
                        api.transfer_ownership(guild, user).await?;
                        api.leave_guild(guild).await
                    },
                    move |res| Msg::Left(guild, res),
                )
            }
            Some(Confirm::Transfer(guild, user)) => self.call(
                move |api| async move { api.transfer_ownership(guild, user).await },
                Msg::Transferred,
            ),
            Some(Confirm::Unfriend(user)) => self.call(
                move |api| async move { api.unfriend(user).await },
                move |res| Msg::FriendRemoved(user, res),
            ),
            Some(Confirm::DeleteSound(guild, sound)) => self.delete_sound(guild, sound),
            None => Task::none(),
        }
    }

    /// O servidor mudou (nome, dono ou interruptores). Com dono novo, os cargos e o que cada um
    /// pode nos canais mudam também: pede os membros e os canais de novo.
    fn guild_updated(&mut self, guild: Guild) -> Task<Msg> {
        let Some(old) = self.guilds.iter_mut().find(|g| g.id == guild.id) else {
            return Task::none();
        };
        let new_owner = old.owner_id != guild.owner_id;
        let id = guild.id;
        *old = guild;
        if new_owner {
            Task::batch([self.load_members(id), self.load_channels(id)])
        } else {
            Task::none()
        }
    }

    /// Saiu ou foi expulso: o servidor some da lista, e a chamada nele acaba.
    fn forget_guild(&mut self, guild: GuildId) -> Task<Msg> {
        if !self.guilds.iter().any(|g| g.id == guild) {
            return Task::none();
        }
        self.guilds.retain(|g| g.id != guild);
        self.online.remove(&guild);
        self.members.remove(&guild);
        self.voice_states.remove(&guild);
        let leave = if self.call.as_ref().is_some_and(|c| c.guild == Some(guild)) {
            self.leave_voice()
        } else {
            Task::none()
        };
        let select = match (self.selected_guild == Some(guild), self.guilds.first().map(|g| g.id)) {
            (false, _) => Task::none(),
            (true, next) => {
                self.selected_channel = None;
                self.selected_guild = None;
                next.map_or_else(Task::none, |g| self.select_guild(g))
            }
        };
        Task::batch([leave, select, self.forget_board(guild)])
    }

    fn guild_of(&self, channel: ChannelId) -> Option<GuildId> {
        self.channels
            .iter()
            .find(|(_, list)| list.iter().any(|c| c.id == channel))
            .map(|(guild, _)| *guild)
    }

    fn load_friends(&self) -> Task<Msg> {
        self.call(|api| async move { api.friends().await }, Msg::Friends)
    }

    fn load_dms(&self) -> Task<Msg> {
        self.call(|api| async move { api.dms().await }, Msg::Dms)
    }

    /// Carrega a página mais recente das conversas com mensagem depois da última lida, para
    /// contar as não lidas.
    fn load_unread(&self) -> Task<Msg> {
        let q = MessagesQuery { limit: Some(MESSAGES_PAGE_DEFAULT), ..Default::default() };
        Task::batch(
            self.dms
                .iter()
                .filter(|d| !self.logs.contains_key(&d.channel_id))
                .filter(|d| d.last_message_id > self.marks.last_read(d.channel_id))
                .map(|d| self.fetch(d.channel_id, Page::Latest, q.clone())),
        )
    }

    /// As não lidas da conversa, contadas na página carregada.
    fn dm_unread(&self, channel: ChannelId) -> usize {
        self.logs.get(&channel).map_or(0, |log| {
            call_core::unread_count(log.messages(), self.marks.last_read(channel), self.me.id)
        })
    }

    /// O canal ou a conversa na tela, com a janela em foco, fica lido aqui e nos seus outros
    /// aparelhos; e o ponto da barra de tarefas mostra quantas sobraram.
    fn sync_read(&mut self) -> Task<Msg> {
        let open = self.selected_channel.filter(|c| {
            let dm = self.dms.iter().any(|d| d.channel_id == *c);
            self.focused && self.friends_open == dm
        });
        if let Some(channel) = open
            // Só depois de carregado: antes, não há o que ler na tela.
            && let Some(log) = self.logs.get(&channel)
        {
            let before = self.marks.last_read(channel);
            self.marks.saw(channel, log.newest_id());
            if self.marks.last_read(channel) != before {
                self.save_settings();
            }
        }
        let tell: Vec<_> = self
            .marks
            .take_untold()
            .into_iter()
            .map(|(channel, message)| {
                self.call(
                    move |api| async move { api.mark_read(channel, message).await },
                    |_| Msg::ReadTold,
                )
            })
            .collect();
        let tell = Task::batch(tell);
        let shown = if self.alerts.taskbar { self.dm_unread_total() } else { 0 };
        if shown == self.taskbar {
            return tell;
        }
        self.taskbar = shown;
        Task::batch([tell, taskbar::set_dot(shown)])
    }

    /// As não lidas de todas as conversas da lista. Só as dos amigos: a de um ex-amigo não
    /// aparece, e não tem como ser lida.
    fn dm_unread_total(&self) -> usize {
        self.dms
            .iter()
            .filter(|d| friends::relation_with(&self.friends, d.user.id) == Relation::Friend)
            .map(|d| self.dm_unread(d.channel_id))
            .sum()
    }

    fn select_guild(&mut self, guild: GuildId) -> Task<Msg> {
        self.friends_open = false;
        self.selected_guild = Some(guild);
        self.member_menu = None;
        let channels = if self.channels.contains_key(&guild) {
            self.select_first_text(guild)
        } else {
            self.load_channels(guild)
        };
        Task::batch([channels, self.load_members(guild)])
    }

    fn load_channels(&self, guild: GuildId) -> Task<Msg> {
        self.call(
            move |api| async move { api.channels(guild).await },
            move |res| Msg::Channels(guild, res),
        )
    }

    fn select_first_text(&mut self, guild: GuildId) -> Task<Msg> {
        let channels = self.channels.get(&guild).map(Vec::as_slice).unwrap_or_default();
        if self.selected_channel.is_some_and(|c| channels.iter().any(|ch| ch.id == c)) {
            return Task::none();
        }
        match channels.iter().find(|c| c.kind == ChannelKind::Text).map(|c| c.id) {
            Some(channel) => self.select_channel(channel),
            None => {
                self.selected_channel = None;
                Task::none()
            }
        }
    }

    fn load_members(&self, guild: GuildId) -> Task<Msg> {
        self.call(
            move |api| async move { api.members(guild).await },
            move |res| Msg::Members(guild, res),
        )
    }

    /// Recarrega os membros se `user` ainda não está na lista (entrou depois que ela foi carregada).
    fn ensure_member(&self, guild: GuildId, user: UserId) -> Task<Msg> {
        let known =
            self.members.get(&guild).is_none_or(|list| list.iter().any(|m| m.user.id == user));
        if known { Task::none() } else { self.load_members(guild) }
    }

    /// `user` transmite a tela na voz de `guild` e não é você nem quem você já assiste.
    fn streaming(&self, guild: GuildId, user: UserId) -> bool {
        let identity = user.to_string();
        if user == self.me.id
            || self.call.as_ref().is_some_and(|c| c.watching.as_deref() == Some(&identity))
        {
            return false;
        }
        let in_call = self
            .call
            .as_ref()
            .filter(|c| c.guild == Some(guild))
            .is_some_and(|c| c.participants.iter().any(|p| p.identity == identity && p.screen));
        in_call
            || self.voice_states.get(&guild).and_then(|s| s.get(&user)).is_some_and(|s| s.screen)
    }

    fn member(&self, guild: GuildId, user: UserId) -> Option<&Member> {
        self.members.get(&guild)?.iter().find(|m| m.user.id == user)
    }

    fn my_role(&self, guild: GuildId) -> Role {
        self.member(guild, self.me.id).map_or(Role::Member, |m| m.role)
    }

    /// Até quando você está de timeout no servidor, enquanto ele vale.
    fn my_timeout(&self, guild: GuildId) -> Option<chrono::DateTime<chrono::Utc>> {
        moderation::timed_out(self.member(guild, self.me.id)?, chrono::Utc::now())
    }

    /// Os itens do menu de moderação de `user` no servidor, para quem vê.
    fn menu_items(&self, guild: GuildId, user: UserId) -> Vec<Item> {
        let (Some(g), Some(target)) =
            (self.guilds.iter().find(|g| g.id == guild), self.member(guild, user))
        else {
            return Vec::new();
        };
        moderation::menu(g, self.me.id, self.my_role(guild), target, chrono::Utc::now())
    }

    /// Você pode mudar a linha de `target` nas restrições dos canais do servidor?
    fn restrict_allowed(&self, guild: GuildId, target: RestrictionTarget) -> bool {
        let Some(g) = self.guilds.iter().find(|g| g.id == guild) else { return false };
        let members = self.members.get(&guild).map(Vec::as_slice).unwrap_or_default();
        moderation::can_restrict(g, self.me.id, self.my_role(guild), target, members)
    }

    fn display_name(&self, guild: GuildId, user: UserId) -> String {
        self.members
            .get(&guild)
            .and_then(|list| list.iter().find(|m| m.user.id == user))
            .map_or_else(|| "alguém".to_owned(), |m| m.user.display_name.clone())
    }

    // --- Mensagens --------------------------------------------------------------------------

    fn fetch(&self, channel: ChannelId, page: Page, q: MessagesQuery) -> Task<Msg> {
        self.call(
            move |api| async move { api.messages(channel, &q).await },
            move |res| Msg::Page(channel, page, res),
        )
    }

    fn select_channel(&mut self, channel: ChannelId) -> Task<Msg> {
        self.selected_channel = Some(channel);
        if self.logs.contains_key(&channel) {
            return Task::none();
        }
        let q = MessagesQuery { limit: Some(MESSAGES_PAGE_DEFAULT), ..Default::default() };
        self.fetch(channel, Page::Latest, q)
    }

    fn load_older(&mut self) -> Task<Msg> {
        let Some(channel) = self.selected_channel else { return Task::none() };
        let Some(before) = self.logs.get(&channel).and_then(MessageLog::oldest_id) else {
            return Task::none();
        };
        if self.loading_older {
            return Task::none();
        }
        self.loading_older = true;
        let q =
            MessagesQuery { before: Some(before), limit: Some(MESSAGES_PAGE_DEFAULT), after: None };
        self.fetch(channel, Page::Older, q)
    }

    /// Busca, página a página, tudo o que chegou depois da última mensagem carregada.
    fn catch_up(&self, channel: ChannelId) -> Task<Msg> {
        let Some(after) = self.logs.get(&channel).and_then(MessageLog::newest_id) else {
            return Task::none();
        };
        let q = MessagesQuery { after: Some(after), limit: Some(MESSAGES_PAGE_MAX), before: None };
        self.fetch(channel, Page::After, q)
    }

    fn on_page(&mut self, channel: ChannelId, page: Page, messages: Vec<Message>) -> Task<Msg> {
        let len = messages.len();
        match page {
            Page::Latest => {
                let full = len == MESSAGES_PAGE_DEFAULT as usize;
                // Um MESSAGE_CREATE pode ter chegado durante a busca.
                match self.logs.get_mut(&channel) {
                    Some(log) => {
                        log.merge(messages);
                    }
                    None => {
                        self.logs.insert(channel, MessageLog::from_latest(messages, full));
                    }
                }
            }
            Page::Older => {
                self.loading_older = false;
                if let Some(log) = self.logs.get_mut(&channel) {
                    log.merge_older(messages, len == MESSAGES_PAGE_DEFAULT as usize);
                }
            }
            Page::After => {
                if let Some(log) = self.logs.get_mut(&channel) {
                    log.merge(messages);
                }
                if len == MESSAGES_PAGE_MAX as usize {
                    return self.catch_up(channel);
                }
            }
        }
        Task::none()
    }

    fn send_message(&mut self) -> Task<Msg> {
        let Some(channel) = self.selected_channel else { return Task::none() };
        if let Err(msg) = validate_message_content(&self.draft) {
            if !self.draft.trim().is_empty() {
                self.notify(msg);
            }
            return Task::none();
        }
        let content = std::mem::take(&mut self.draft);
        self.last_typing = None;
        let retry = content.clone();
        self.call(
            move |api| async move { api.send_message(channel, &content).await },
            move |res| Msg::Sent(retry.clone(), res),
        )
    }

    // --- Tela -------------------------------------------------------------------------------

    /// O pedido de controle para responder agora.
    fn control_request(&self) -> Option<&remote::Person> {
        self.call.as_ref()?.control.request()
    }

    /// Quem ofereceu o controle a você, para responder agora.
    fn control_offered(&self) -> Option<&remote::Person> {
        self.call.as_ref()?.control.offer()
    }

    pub fn view(&self) -> Element<'_, Msg> {
        // Na tela cheia, a tela assistida ocupa tudo; os menus e diálogos continuam por cima.
        let base = match self.fullscreen.then(|| self.screen_view(true)).flatten() {
            Some(screen) => screen,
            None => self.app_view(),
        };
        // O mouse é seguido para os menus do botão direito abrirem no cursor (e para o arrasto).
        let base = mouse_area(base).on_move(Msg::Cursor).on_release(Msg::DragEnd);
        // Os diálogos ficam por cima do app, um sobre o outro: Configurações, a lista de
        // transferência e o "tem certeza?".
        let mut layers: Vec<Element<'_, Msg>> = vec![base.into()];
        if self.forms.adding {
            layers.push(modal(self.add_guild_dialog()));
        }
        if let Some(dialog) = &self.restrictions {
            layers.push(modal(self.restrictions_dialog(dialog)));
        }
        if let Some((inputs, outputs)) = &self.audio_dialog {
            layers.push(modal(self.settings_dialog(inputs, outputs)));
        }
        if let Some((guild, chosen)) = self.transfer {
            layers.push(modal(self.transfer_dialog(guild, chosen)));
        }
        if let Some(guild) = self.moderation_open {
            layers.push(modal(self.moderation_dialog(guild)));
        }
        if let Some(dialog) = &self.invite {
            layers.push(modal(self.invite_dialog(dialog)));
            if dialog.listing {
                layers.push(modal(created_invites_dialog(dialog)));
            }
        }
        if self.forms.friend_open {
            layers.push(modal(self.add_friend_dialog()));
        }
        if let Some(confirm) = self.confirm {
            layers.push(modal(self.confirm_dialog(confirm)));
        }
        if let Some(picker) = &self.share_picker {
            layers.push(modal(share_dialog(picker)));
        }
        if let Some(share) = self.quality_open.then(|| self.call.as_ref()?.share()).flatten() {
            layers.push(modal(quality_dialog(share.quality, share.source_size)));
        }
        if let Some(guest) = self.control_request() {
            layers.push(modal(control_dialog(guest, self.control_admin, false)));
        } else if let Some(host) = self.control_offered() {
            layers.push(modal(offered_dialog(host)));
        } else if let Some(guest) = self.control_offer.as_ref().filter(|_| self.call.is_some()) {
            layers.push(modal(control_dialog(guest, self.control_admin, true)));
        }
        // Atendido aqui, o diálogo some enquanto a sala conecta.
        if let Some(call) = self.dm_call.as_ref().filter(|c| c.ringing_me() && !c.mine) {
            layers.push(modal(incoming_call(call)));
        }
        let menu = self
            .guild_menu_view()
            .or_else(|| self.member_menu_view())
            .or_else(|| self.channel_menu_view())
            .or_else(|| self.friend_menu_view())
            .or_else(|| self.volume_menu())
            .or_else(|| self.share_menu_view())
            .or_else(|| self.shortcut_menu_view())
            .or_else(|| self.board_panel());
        if layers.len() == 1
            && let Some(menu) = menu
        {
            let close = mouse_area(space().width(Length::Fill).height(Length::Fill))
                .on_press(Msg::CloseMenu)
                .on_right_press(Msg::CloseMenu);
            layers.push(opaque(close));
            layers.push(menu);
        }
        // Os avisos ficam no canto de cima, à direita, por cima de tudo (até dos diálogos): o erro e,
        // embaixo dele, o verde. Abaixo da faixa do título, para não cobrir o "Entrar na chamada".
        let mut toasts = Column::new().spacing(8).align_x(iced::Alignment::End);
        if let Some((notice, _)) = &self.notice {
            toasts = toasts.push(alert_card(notice));
        }
        if let Some((message, _)) = &self.toast {
            toasts = toasts.push(toast_card(message));
        }
        layers.push(
            container(toasts)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(iced::Padding::new(16.0).top(64))
                .align_right(Length::Fill)
                .align_top(Length::Fill)
                .into(),
        );
        Stack::with_children(layers).into()
    }

    /// O app de sempre: a barra dos servidores, a coluna dos canais e o meio.
    fn app_view(&self) -> Element<'_, Msg> {
        let content: Element<'_, Msg> = if self.friends_open {
            self.friends_page()
        } else if self.selected_guild.is_some() {
            row![self.message_pane(), self.member_list()].into()
        } else {
            center(
                column![
                    text("Você ainda não está em nenhum servidor."),
                    button("Criar ou entrar num servidor").on_press(Msg::Dialog(true)),
                ]
                .spacing(16)
                .align_x(iced::Alignment::Center),
            )
            .into()
        };
        let line =
            container(space()).width(1).height(Length::Fill).style(|_| panel(theme::DIVIDER));
        // A borda direita da coluna arrasta para os lados.
        let grip = mouse_area(container(space()).width(4).height(Length::Fill))
            .interaction(iced::mouse::Interaction::ResizingHorizontally)
            .on_press(Msg::ResizeSide);
        row![self.guild_bar(), line, self.channel_sidebar(), grip, content]
            .height(Length::Fill)
            .into()
    }

    /// O menu do botão direito numa pessoa da chamada, como o do Discord: o volume dela, de 0% a
    /// 200%, só para você, e "Remover da chamada" para quem pode.
    fn volume_menu(&self) -> Option<Element<'_, Msg>> {
        let call = self.call.as_ref()?;
        let (identity, at) = self.volume_open.clone()?;
        let name = call.participants.iter().find(|p| p.identity == identity)?.name.clone();
        let remove = identity.parse().ok().map(UserId).and_then(|user| {
            let gid = call.guild?;
            let guild = self.guilds.iter().find(|g| g.id == gid)?;
            let target = self.member(gid, user)?;
            let action = moderation::Action::RemoveFromVoice;
            moderation::can(guild, self.me.id, self.my_role(gid), action, target)
                .then_some(Msg::Moderate(gid, user, Mod::RemoveFromVoice(call.channel)))
        });
        let watch = call
            .participants
            .iter()
            .any(|p| p.identity == identity && p.screen)
            .then_some(())
            .filter(|()| call.watching.as_deref() != Some(identity.as_str()))
            .map(|()| Msg::Watch(Some(identity.clone())));
        // O som da transmissão dela tem o volume dele, como no Discord.
        let stream = call
            .participants
            .iter()
            .any(|p| p.identity == identity && p.screen_audio && !p.local)
            .then(|| voice::stream_volume_key(&identity));
        // Com a sua tela inteira no ar, dá para oferecer o controle dela.
        let offer = call
            .participants
            .iter()
            .find(|p| p.identity == identity)
            .and_then(|p| p.id)
            .filter(|_| call.shared_monitor().is_some() && !call.control.hosting())
            .map(Msg::OfferControl);
        let items = [remove.is_some(), watch.is_some(), offer.is_some()];
        let height = 96.0
            + 34.0 * f32::from(items.into_iter().map(u8::from).sum::<u8>())
            + if stream.is_some() { 52.0 } else { 0.0 };
        let level = |key: &str| self.volumes.get(key).copied().unwrap_or(100);
        let volume = level(&identity);
        let stream = stream.map(|key| (level(&key), key));
        Some(menu_at(at, height, move || {
            let mut col = column![
                text(name.clone()).font(bold()),
                heading("Volume do usuário"),
                volume_slider(identity.clone(), volume),
            ]
            .spacing(4);
            if let Some((level, key)) = &stream {
                col = col
                    .push(heading("Volume da transmissão"))
                    .push(volume_slider(key.clone(), *level));
            }
            if let Some(msg) = watch.clone() {
                col = col.push(watch_entry(msg));
            }
            if let Some(msg) = offer.clone() {
                col = col.push(menu_entry(
                    icon(POINTER, 16.0, Some(iced::Color::WHITE)),
                    "Oferecer o controle",
                    msg,
                    None,
                ));
            }
            if let Some(msg) = remove.clone() {
                col = col.push(menu_entry(
                    icon(HANGUP, 16.0, Some(theme::DANGER_TEXT)),
                    "Remover da chamada",
                    msg,
                    Some(theme::DANGER_TEXT),
                ));
            }
            col.into()
        }))
    }

    /// Os atalhos que o Windows costuma guardar para si, para mandar ao computador controlado.
    fn shortcut_menu_view(&self) -> Option<Element<'_, Msg>> {
        let at = self.shortcut_menu?;
        self.call.as_ref()?.guest()?;
        Some(menu_at(at, 60.0 + 30.0 * Shortcut::ALL.len() as f32, move || {
            let mut col = column![text("Enviar atalho").font(bold())].spacing(2);
            for shortcut in Shortcut::ALL {
                let send = Msg::SendShortcut(shortcut);
                col = col.push(menu_item(shortcut.label(), send, false));
            }
            col.into()
        }))
    }

    /// O menu do botão da sua transmissão: a qualidade, trocar o que transmite e parar.
    fn share_menu_view(&self) -> Option<Element<'_, Msg>> {
        let at = self.share_menu?;
        let share = self.call.as_ref()?.share()?;
        let quality = share.quality.to_string();
        Some(menu_at(at, 150.0, move || {
            column![
                text("Sua transmissão").font(bold()),
                text(quality.clone()).size(12).color(theme::MUTED),
                menu_entry(
                    icon(GEAR, 16.0, Some(iced::Color::WHITE)),
                    "Qualidade da transmissão",
                    Msg::QualityDialog(true),
                    None,
                ),
                menu_entry(
                    icon(SCREEN, 16.0, Some(iced::Color::WHITE)),
                    "Mudar o que transmite",
                    Msg::SharePicker(true),
                    None,
                ),
                menu_entry(
                    icon(SCREEN_OFF, 16.0, Some(theme::DANGER_TEXT)),
                    "Parar de transmitir",
                    Msg::StopShare,
                    Some(theme::DANGER_TEXT),
                ),
            ]
            .spacing(2)
            .into()
        }))
    }

    /// O menu do botão direito num membro da lista: as ações de moderação que você pode fazer,
    /// a escolha do prazo do timeout ou a confirmação da expulsão.
    fn member_menu_view(&self) -> Option<Element<'_, Msg>> {
        let menu = self.member_menu.as_ref()?;
        let guild = self.selected_guild?;
        let name = self.member(guild, menu.user)?.user.display_name.clone();
        let (user, step) = (menu.user, menu.step);
        let items = self.menu_items(guild, user);
        let add = friends::can_add(&self.friends, self.me.id, user)
            .then(|| self.member(guild, user).map(|m| m.user.username.clone()))
            .flatten();
        let cancel = friends::relation_with(&self.friends, user) == Relation::Outgoing;
        let friend = friends::relation_with(&self.friends, user) == Relation::Friend;
        let can_call = friend && self.can_call(user);
        let admin = self.admin;
        let watch = self.streaming(guild, user).then_some(Msg::WatchUser(guild, user));
        let moderate = move |action| Msg::Moderate(guild, user, action);
        let rows = match step {
            MenuStep::Actions => {
                items.len()
                    + usize::from(watch.is_some())
                    + usize::from(add.is_some())
                    + usize::from(cancel)
                    + usize::from(friend)
                    + usize::from(can_call)
                    + usize::from(admin)
            }
            MenuStep::Timeout => TIMEOUTS.len() + 1,
            MenuStep::ConfirmKick => 3,
        };
        Some(menu_at(menu.at, 44.0 + 30.0 * rows as f32, move || {
            let mut col = column![text(name.clone()).font(bold())].spacing(2);
            match step {
                MenuStep::Actions => {
                    if let Some(msg) = watch.clone() {
                        col = col.push(watch_entry(msg));
                    }
                    if friend {
                        col = col.push(person_items(user, can_call));
                    }
                    if let Some(username) = &add {
                        col = col.push(menu_entry(
                            icon(PERSON_PLUS, 16.0, Some(iced::Color::WHITE)),
                            "Adicionar amigo",
                            Msg::AddFriend(username.clone()),
                            None,
                        ));
                    }
                    if cancel {
                        col = col.push(menu_entry(
                            icon(X_SQUARE, 16.0, None),
                            "Cancelar pedido",
                            Msg::CancelFriend(user),
                            Some(theme::DANGER_TEXT),
                        ));
                    }
                    for item in &items {
                        col = col.push(match item {
                            Item::Kick => menu_entry(
                                icon(BOOT, 16.0, Some(theme::DANGER_TEXT)),
                                "Expulsar",
                                Msg::MenuStep(MenuStep::ConfirmKick),
                                Some(theme::DANGER_TEXT),
                            ),
                            Item::Timeout => menu_entry(
                                icon(CLOCK, 16.0, Some(iced::Color::WHITE)),
                                "Dar timeout",
                                Msg::MenuStep(MenuStep::Timeout),
                                None,
                            ),
                            Item::ClearTimeout => menu_entry(
                                icon(CLOCK, 16.0, Some(iced::Color::WHITE)),
                                "Tirar timeout",
                                moderate(Mod::ClearTimeout),
                                None,
                            ),
                            Item::Promote => menu_entry(
                                icon(CROWN, 16.0, Some(iced::Color::WHITE)),
                                "Nomear moderador",
                                moderate(Mod::SetRole(Role::Moderator)),
                                None,
                            ),
                            Item::Demote => menu_entry(
                                icon(CROWN, 16.0, Some(iced::Color::WHITE)),
                                "Destituir moderador",
                                moderate(Mod::SetRole(Role::Member)),
                                None,
                            ),
                        });
                    }
                    if admin {
                        col = col.push(flash_entry(user));
                    }
                }
                MenuStep::Timeout => {
                    col = col.push(heading("Timeout por"));
                    for (label, duration) in TIMEOUTS {
                        col = col.push(menu_item(label, moderate(Mod::Timeout(duration)), false));
                    }
                }
                MenuStep::ConfirmKick => {
                    col = col
                        .push(
                            text("Expulsar do servidor? Um convite novo traz de volta.")
                                .size(12)
                                .color(theme::MUTED),
                        )
                        .push(
                            row![
                                button(text("Expulsar").size(13))
                                    .on_press(moderate(Mod::Kick))
                                    .style(theme::danger_button),
                                button(text("Cancelar").size(13))
                                    .on_press(Msg::CloseMenu)
                                    .style(theme::secondary_button),
                            ]
                            .spacing(8),
                        );
                }
            }
            col.into()
        }))
    }

    /// O menu do botão direito num canal de texto.
    fn channel_menu_view(&self) -> Option<Element<'_, Msg>> {
        let (channel, at) = self.channel_menu?;
        Some(menu_at(at, 44.0, move || {
            menu_item("Restrições", Msg::OpenRestrictions(channel), false)
        }))
    }

    /// O diálogo de restrições de um canal: uma tabela para os cargos e outra para as pessoas,
    /// com o que não podem fazer ali. Quem você não pode mudar aparece com as caixas desligadas.
    fn restrictions_dialog<'a>(&'a self, dialog: &'a RestrictionsDialog) -> Element<'a, Msg> {
        let guild = self.guild_of(dialog.channel);
        let name = guild
            .and_then(|g| self.channels.get(&g))
            .and_then(|list| list.iter().find(|c| c.id == dialog.channel))
            .map_or("", |c| c.name.as_str());
        let row_of = |label: String, target: RestrictionTarget| {
            let row = dialog.list.iter().find(|r| r.target == target);
            let (send, modify) = row.map_or((false, false), |r| (r.deny_send, r.deny_modify));
            let editable = guild.is_some_and(|g| self.restrict_allowed(g, target));
            let check = |on: bool, is_send: bool| {
                let check = checkbox(on);
                let check = if editable {
                    check.on_toggle(move |value| Msg::Deny(target, is_send, value))
                } else {
                    check
                };
                container(check).width(90)
            };
            let label = text(label).color_maybe((!editable).then_some(theme::MUTED));
            Element::from(
                row![label.width(Length::Fill), check(send, true), check(modify, false)]
                    .padding([6, 12])
                    .align_y(iced::Alignment::Center),
            )
        };
        let roles = restriction_table(
            "CARGO",
            vec![
                row_of("Membros".into(), RestrictionTarget::Role(Role::Member)),
                row_of("Moderadores".into(), RestrictionTarget::Role(Role::Moderator)),
            ],
        );
        let members =
            guild.and_then(|g| self.members.get(&g)).map(Vec::as_slice).unwrap_or_default();
        let mut people: Vec<_> = members
            .iter()
            .filter(|m| !m.is_owner)
            .map(|m| row_of(m.user.display_name.clone(), RestrictionTarget::User(m.user.id)))
            .collect();
        if people.is_empty() {
            let empty = text("Ninguém além do dono.").size(12).color(theme::MUTED);
            people.push(container(empty).padding([6, 12]).into());
        }
        let people = restriction_table("PESSOA", people);
        container(
            column![
                text!("Restrições de # {name}").size(20).font(bold()),
                text("Ler continua liberado. O dono nunca é restringido.")
                    .size(12)
                    .color(theme::MUTED),
                roles,
                scrollable(people).height(Length::Fill),
                row![
                    button("Salvar")
                        .on_press_maybe((!dialog.busy).then_some(Msg::SaveRestrictions)),
                    button("Cancelar")
                        .on_press(Msg::CloseRestrictions)
                        .style(theme::secondary_button),
                ]
                .spacing(8),
            ]
            .spacing(12),
        )
        .padding(20)
        .width(480)
        .height(480)
        .style(|_| card_style())
        .into()
    }

    fn guild_bar(&self) -> Element<'_, Msg> {
        let mut bar = Column::new().spacing(8).padding(12).width(72);
        bar = bar.push(bar_tip(self.friends_button(), "Amigos"));
        // Em chamada privada, um atalho direto para a página dela.
        if self.dm_call.as_ref().is_some_and(|c| c.active() || c.i_called()) {
            let go = button(center(icon(PHONE, 22.0, Some(iced::Color::WHITE))))
                .width(48)
                .height(48)
                .on_press(Msg::GoToVoice)
                .style(theme::success_button);
            bar = bar.push(bar_tip(go, "Ir para a chamada"));
        }
        // Uma linha separa Amigos (e a chamada) dos servidores.
        bar = bar.push(
            container(container(space()).width(32).height(2).style(|_| panel(theme::DIVIDER)))
                .center_x(48),
        );
        for guild in &self.guilds {
            let active = self.selected_guild == Some(guild.id);
            let icon = button(text(initials(&guild.name)).center().width(Length::Fill))
                .width(48)
                .height(48)
                .on_press(Msg::SelectGuild(guild.id))
                .style(if active { button::primary } else { theme::secondary_button });
            let icon = mouse_area(icon).on_right_press(Msg::GuildMenu(guild.id));
            let unread = self.alerts.servers
                && self
                    .channels
                    .get(&guild.id)
                    .is_some_and(|list| list.iter().any(|c| self.marks.is_unread(c.id)));
            let icon = if unread { corner(icon, red_dot()) } else { icon.into() };
            bar = bar.push(bar_tip(icon, &guild.name));
        }
        let add = button(text("+").center().width(Length::Fill))
            .width(48)
            .height(48)
            .on_press(Msg::Dialog(true))
            .style(theme::secondary_button);
        bar = bar.push(bar_tip(add, "Criar ou entrar num servidor"));
        let gear = svg(svg::Handle::from_memory(include_bytes!("../assets/gear.svg")))
            .width(24)
            .height(24)
            .style(|_, _| svg::Style { color: Some(iced::Color::WHITE) });
        let settings = button(center(gear))
            .width(48)
            .height(48)
            .on_press(Msg::Settings(Some(Section::Audio)))
            .style(theme::secondary_button);
        let settings = bar_tip(settings, "Configurações");
        // A engrenagem fica presa embaixo, mesmo com muitos servidores rolando acima.
        let body = column![scrollable(bar).height(Length::Fill), container(settings).padding(12)];
        container(body).height(Length::Fill).style(|_| panel(theme::SURFACE_DARK)).into()
    }

    fn channel_sidebar(&self) -> Element<'_, Msg> {
        let mut side = Column::new().spacing(6).padding(12);
        let guild = self.selected_guild.and_then(|id| self.guilds.iter().find(|g| g.id == id));
        if let Some(guild) = guild {
            let mut title = row![text(&guild.name).size(18).font(bold()).width(Length::Fill)]
                .spacing(8)
                .align_y(iced::Alignment::Center);
            // Só o dono e os moderadores geram convites; o código fixo não aparece mais.
            if guild.owner_id == self.me.id || self.my_role(guild.id) == Role::Moderator {
                title = title.push(
                    button(text("Convite").size(12))
                        .padding([4, 10])
                        .on_press(Msg::OpenInvite(guild.id))
                        .style(theme::secondary_button),
                );
            }
            side = side.push(title);
            let channels = self.channels.get(&guild.id).map(Vec::as_slice).unwrap_or_default();
            side = side.push(heading("Canais de texto"));
            let restricts = self.restrict_allowed(guild.id, RestrictionTarget::Role(Role::Member));
            for channel in channels.iter().filter(|c| c.kind == ChannelKind::Text) {
                let active = self.selected_channel == Some(channel.id);
                // Não lido: o nome em negrito e na cor cheia, sem ponto; lido: atenuado.
                let label = text!("# {}", channel.name);
                let label = if self.marks.is_unread(channel.id) {
                    label.font(bold())
                } else if active {
                    label
                } else {
                    label.color(theme::MUTED)
                };
                let line = button(label)
                    .width(Length::Fill)
                    .on_press(Msg::SelectChannel(channel.id))
                    .style(if active { theme::secondary_button } else { button::text });
                // O menu do canal só tem "Restrições": abre para quem restringe membros.
                side = side.push(if restricts {
                    Element::from(mouse_area(line).on_right_press(Msg::ChannelMenu(channel.id)))
                } else {
                    line.into()
                });
            }
            side = side.push(heading("Canais de voz"));
            let timeout = self.my_timeout(guild.id);
            for channel in channels.iter().filter(|c| c.kind == ChannelKind::Voice) {
                let here = self.call.as_ref().is_some_and(|c| c.channel == channel.id);
                let open = self.selected_channel == Some(channel.id);
                let tip = match (here, timeout) {
                    (true, _) => "Você está nesta chamada".to_owned(),
                    (false, Some(until)) => {
                        format!("Você está de timeout até {}", until_label(until))
                    }
                    (false, None) => "Entrar na chamada".to_owned(),
                };
                let enter = tooltip(
                    button(
                        row![text!("> {}", channel.name).width(Length::Fill)]
                            // Na cor do botão: o cinza some no canal aberto.
                            .push(self.call_time(channel.id).map(|t| text(t).size(12)))
                            .spacing(6)
                            .align_y(iced::Alignment::Center),
                    )
                    .width(Length::Fill)
                    // Na chamada, o clique só abre a página dela.
                    .on_press_maybe(if here {
                        Some(Msg::SelectChannel(channel.id))
                    } else {
                        timeout.is_none().then_some(Msg::JoinVoice(guild.id, channel.id))
                    })
                    .style(if open {
                        theme::secondary_button
                    } else {
                        button::text
                    }),
                    text(tip).size(12),
                    tooltip::Position::Right,
                )
                .style(container::rounded_box);
                // O chat do canal de voz, sem entrar na chamada.
                let chat = tooltip(
                    button(icon(CHAT, 14.0, Some(iced::Color::WHITE)))
                        .padding(5)
                        .on_press(Msg::SelectChannel(channel.id))
                        .style(theme::secondary_button),
                    text("Abrir o chat sem entrar na chamada").size(12),
                    tooltip::Position::Right,
                )
                .style(container::rounded_box);
                side = side.push(
                    row![container(enter).width(Length::Fill), chat]
                        .spacing(4)
                        .align_y(iced::Alignment::Center),
                );
                for row in self.voice_rows(guild.id, channel.id) {
                    let line = voice_member(&row);
                    side = side.push(match (row.remote, row.member) {
                        (Some(identity), _) => Element::from(
                            mouse_area(line).on_right_press(Msg::VolumeOpen(identity)),
                        ),
                        (None, Some(user)) => {
                            mouse_area(line).on_right_press(Msg::MemberMenu(user)).into()
                        }
                        (None, None) => line,
                    });
                }
            }
            if guild.owner_id == self.me.id {
                side = side.push(
                    row![
                        text_input("Novo canal", &self.forms.channel_name)
                            .on_input(Msg::ChannelName)
                            .on_submit(Msg::CreateChannel)
                            .padding(6),
                        checkbox(self.forms.channel_voice)
                            .label("voz")
                            .on_toggle(Msg::ChannelVoice),
                        button("+").on_press(Msg::CreateChannel),
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                );
            }
        } else if self.friends_open {
            side = side.push(self.friends_sidebar());
        }
        let (status, color) = match self.conn {
            // Quem volta e esquece do botão falaria sozinho.
            ConnState::Connected if self.controls.away => {
                ("Ausente, com o microfone fechado".to_owned(), theme::AWAY)
            }
            ConnState::Connected => ("Conectado".to_owned(), theme::ONLINE),
            ConnState::Connecting => ("Conectando...".to_owned(), theme::MUTED),
            ConnState::Reconnecting { in_secs } => {
                (format!("Sem conexão. Tentando em {in_secs} s"), theme::DANGER_TEXT)
            }
        };
        let user =
            column![text(&self.me.display_name).font(bold()), text(status).size(12).color(color)];
        let [mic, sound] = voice_toggles(self.controls, 32.0);
        let away = self
            .call
            .as_ref()
            .filter(|c| c.guild.is_some())
            .map(|c| away_button(self.controls.away, c.can_share(), 32.0));
        let buttons = row![mic, sound].push(away).spacing(6);
        let mut bottom = Column::new();
        if let Some(call) = &self.call {
            bottom = bottom
                .push(
                    container(self.voice_panel(call))
                        .padding(12)
                        .width(Length::Fill)
                        .style(|_| panel(theme::PANEL_VOICE)),
                )
                .push(divider());
        }
        bottom = bottom.push(
            container(column![user, buttons].spacing(8))
                .padding(12)
                .width(Length::Fill)
                .style(|_| panel(theme::PANEL_USER)),
        );
        let side = column![scrollable(side).height(Length::Fill), bottom]
            .width(self.side_width)
            .height(Length::Fill);
        // Um tom abaixo do chat, para a barra de canais se separar dele.
        container(side).style(|_| panel(theme::SURFACE_CARD)).into()
    }

    /// Quem está na sua chamada está mudo? E sem som? Na privada (sem `guild`), o servidor não
    /// conta o "sem som" do outro.
    fn quiet(&self, guild: Option<GuildId>, p: &voice::Participant) -> (bool, bool) {
        if p.local {
            return (!self.mic_live(), self.controls.deafened);
        }
        let state = guild.and_then(|guild| {
            let user = p.identity.parse().ok().map(UserId)?;
            self.voice_states.get(&guild)?.get(&user)
        });
        let (muted, deafened) = state.map_or((false, false), |s| (s.muted, s.deafened));
        (muted || !p.mic, deafened)
    }

    /// Quem está num canal de voz: na chamada, a sala (com quem está falando); fora
    /// dela, o que o servidor sabe.
    fn voice_rows(&self, guild: GuildId, channel: ChannelId) -> Vec<VoiceRow> {
        if let Some(call) = self.call.as_ref().filter(|c| c.channel == channel) {
            return call
                .participants
                .iter()
                .map(|p| {
                    let (muted, deafened) = self.quiet(call.guild, p);
                    VoiceRow {
                        name: p.name.clone(),
                        speaking: call.speaking.contains(&p.identity),
                        muted,
                        deafened,
                        remote: (!p.local).then(|| p.identity.clone()),
                        member: None,
                        screen: p
                            .screen
                            .then(|| (!p.local).then(|| Msg::Watch(Some(p.identity.clone())))),
                        camera: p.camera,
                        away: p.identity.parse().ok().and_then(|id| self.away_text(UserId(id))),
                    }
                })
                .collect();
        }
        let mut rows: Vec<VoiceRow> = self
            .voice_states
            .get(&guild)
            .map(|states| {
                states
                    .values()
                    .filter(|s| s.channel_id == Some(channel))
                    .map(|s| {
                        let other = s.user_id != self.me.id;
                        VoiceRow {
                            name: self.display_name(guild, s.user_id),
                            speaking: false,
                            muted: s.muted,
                            deafened: s.deafened,
                            remote: None,
                            member: other.then_some(s.user_id),
                            // Fora da chamada, assistir entra no canal antes.
                            screen: s
                                .screen
                                .then(|| other.then_some(Msg::WatchUser(guild, s.user_id))),
                            camera: s.camera,
                            away: self.away_text(s.user_id),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        rows.sort_by(|a, b| a.name.cmp(&b.name));
        rows
    }

    /// A tela que você assiste, com de quem é. Na tela cheia (`full`), ocupa a janela, com o
    /// botão de sair dela.
    /// A câmera ampliada no lugar dos blocos, com o nome e o X de voltar. Clicar nela também volta.
    fn camera_view(&self) -> Option<Element<'_, Msg>> {
        let who = self.zoomed_camera.as_deref()?;
        let slot = self.camera_frames.get(who)?.shown()?;
        let call = self.call.as_ref()?;
        let name = call.participants.iter().find(|p| p.identity == who).map_or("", |p| &p.name);
        let top = row![
            text!("Câmera de {name}").size(16).font(bold()),
            space().width(Length::Fill),
            round_button(
                X,
                "Voltar aos blocos",
                Msg::ZoomCamera(None),
                theme::secondary_button,
                32.0
            ),
        ]
        .align_y(iced::Alignment::Center);
        let body = mouse_area(screen_picture(slot))
            .on_press(Msg::ZoomCamera(None))
            .interaction(iced::mouse::Interaction::Pointer);
        Some(column![top, body].spacing(12).height(Length::Fill).into())
    }

    fn screen_view(&self, full: bool) -> Option<Element<'_, Msg>> {
        let call = self.call.as_ref()?;
        let who = call.watching.as_deref()?;
        let name = call.participants.iter().find(|p| p.identity == who).map_or("", |p| &p.name);
        let latency = call.nexus_room().and_then(|room| room.watched_latency_ms());
        let latency = latency.map_or(String::new(), |ms| format!("  ·  {ms} ms de atraso"));
        let frames = &self.watched_frames;
        let body: Element<'_, Msg> =
            match frames.slot.as_ref().filter(|_| frames.received.is_some()) {
                Some(slot) => {
                    let control = call.guest().zip(frames.received);
                    screen_widget(slot, control.map(|(guest, size)| Control { guest, size }))
                }
                None => center(text("Carregando a tela...").color(theme::MUTED)).into(),
            };
        // O botão direito na transmissão abre o volume dela (e o da voz de quem transmite).
        let body: Element<'_, Msg> =
            mouse_area(body).on_right_press(Msg::VolumeOpen(who.to_owned())).into();
        let guest = call.guest();
        let controlling = guest.is_some();
        let typing = guest.is_some_and(|g| g.typing());
        // A borda diz para onde vão as teclas.
        let body: Element<'_, Msg> = match controlling {
            true => container(body)
                .padding(2)
                .style(move |_| container::Style {
                    border: Border {
                        color: if typing { theme::ONLINE } else { theme::DIVIDER },
                        width: 2.0,
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into(),
            false => body,
        };
        let hint = match (controlling, typing) {
            (false, _) => String::new(),
            (true, false) => "  ·  você controla; clique na imagem para usar o teclado".to_owned(),
            (true, true) => {
                format!("  ·  você controla, com o teclado; {} o solta", remote::RELEASE_KEYS)
            }
        };
        if !full {
            let top = row![
                text!("Tela de {name}").size(16).font(bold()),
                text(latency).size(12).color(theme::MUTED),
                text(hint).size(13),
            ]
            .align_y(iced::Alignment::Center);
            return Some(column![top, body].spacing(12).height(Length::Fill).into());
        }
        // A tela cheia: só a imagem, e os controles da chamada embaixo, que somem sozinhos e
        // voltam quando o mouse chega perto.
        let picture = container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| panel(iced::Color::BLACK));
        let controls: Element<'_, Msg> = if self.hud_hover || Instant::now() < self.hud_until {
            let (leave, tip) = match call.guild {
                Some(_) => (Msg::LeaveVoice, "Sair da voz"),
                None => (Msg::EndCall, "Desligar"),
            };
            let bar = column![
                text!(
                    "Tela de {name}{latency}{}",
                    if controlling { hint } else { "  ·  Esc sai da tela cheia".to_owned() }
                )
                .size(12)
                .color(theme::MUTED),
                self.call_controls(Some(call), leave, tip),
            ]
            .spacing(8)
            .align_x(iced::Alignment::Center);
            opaque(container(bar).padding(12).style(|_| float_style()))
        } else {
            space().into()
        };
        let zone = container(controls).width(Length::Fill).center_x(Length::Fill);
        // Controlando, eles vão para o alto e só aparecem com o mouse encostado na borda: embaixo
        // fica a barra de tarefas do outro computador.
        let shown = self.hud_hover || Instant::now() < self.hud_until;
        let zone = match (controlling, shown) {
            (true, true) => zone.padding(16).height(HUD_ZONE).align_top(HUD_ZONE),
            (true, false) => zone.height(HUD_EDGE),
            (false, _) => zone.padding(16).height(HUD_ZONE).align_bottom(HUD_ZONE),
        };
        let zone = mouse_area(zone).on_enter(Msg::Hud(true)).on_exit(Msg::Hud(false));
        let hud = match controlling {
            true => column![zone, space().height(Length::Fill)],
            false => column![space().height(Length::Fill), zone],
        };
        Some(Stack::with_children([picture.into(), hud.into()]).into())
    }

    /// Os controles embaixo da faixa da chamada, iguais na privada e na do servidor: mudo, som,
    /// compartilhar, parar de assistir e tela cheia (assistindo) e o telefone vermelho.
    fn call_controls<'a>(&self, call: Option<&Call>, leave: Msg, tip: &'a str) -> Element<'a, Msg> {
        let [mic, sound] = voice_toggles(self.controls, 44.0);
        let sharing = call.is_some_and(Call::sharing);
        let share = share_button(sharing, call.is_some_and(Call::can_share), 44.0);
        let camera_ok = call.is_some_and(Call::can_film);
        let camera = camera_button(call.is_some_and(Call::camera_on), camera_ok, 44.0);
        let mut controls = row![mic, sound, camera, share].spacing(8);
        // Uma conversa privada não é de servidor nenhum, e a ausência e o quadro são.
        if let Some(call) = call.filter(|c| c.guild.is_some()) {
            controls = controls.push(away_button(self.controls.away, call.can_share(), 44.0));
            controls = controls.push(round_button(
                SOUNDBOARD,
                "Quadro de áudios",
                Msg::Board(BoardMsg::Open),
                theme::secondary_button,
                44.0,
            ));
        }
        if let Some(ask) = call.and_then(|c| Some(c.control.ask(c.watched()?.id?))) {
            controls = controls.push(control_button(ask, 44.0));
            if ask == Ask::Release {
                controls = controls.push(round_button(
                    KEYBOARD,
                    "Enviar um atalho, como Ctrl+Shift+Esc",
                    Msg::ShortcutMenu,
                    theme::secondary_button,
                    44.0,
                ));
            }
        }
        if call.is_some_and(|c| c.watching.is_some()) {
            controls = controls
                .push(round_button(
                    SCREEN_OFF,
                    "Parar de assistir",
                    Msg::Watch(None),
                    theme::secondary_button,
                    44.0,
                ))
                .push(if self.fullscreen {
                    round_button(
                        FULLSCREEN_EXIT,
                        "Sair da tela cheia",
                        Msg::FullScreen(false),
                        theme::secondary_button,
                        44.0,
                    )
                } else {
                    round_button(
                        FULLSCREEN,
                        "Tela cheia",
                        Msg::FullScreen(true),
                        theme::secondary_button,
                        44.0,
                    )
                });
        }
        controls.push(hang_up(leave, tip, 44.0)).into()
    }

    /// A faixa da chamada, como a do Discord: o título, um bloco por pessoa (ou a tela assistida
    /// no lugar deles), o estado da voz quando não está certo e os controles colados embaixo.
    /// `width` é a largura que os blocos têm para se arrumar.
    #[allow(clippy::too_many_arguments)]
    fn stage<'a>(
        &'a self,
        title: Element<'a, Msg>,
        seats: Vec<Seat>,
        voice: Option<&'a Call>,
        status: Option<String>,
        controls: Element<'a, Msg>,
        height: f32,
        width: f32,
    ) -> Element<'a, Msg> {
        let (cols, tile_w, tile_h) = tile_size(height, width, seats.len());
        let tile = |seat: Seat| -> Element<'a, Msg> {
            let lit = voice.is_some_and(|c| c.speaking.contains(&seat.identity));
            let person = voice.and_then(|c| {
                let p = c.participants.iter().find(|p| p.identity == seat.identity)?;
                Some((c.guild, p))
            });
            let sharing = person.is_some_and(|(_, p)| p.screen);
            let label = text(seat.name.clone()).size(13);
            let label = if seat.here { label } else { label.color(theme::MUTED) };
            let away = seat.away.clone().map(away_line);
            // Ausente diz mais que o mudo, que vem junto.
            let quiet = person.filter(|_| away.is_none()).and_then(|(guild, p)| {
                let (muted, deafened) = self.quiet(guild, p);
                quiet_icon(muted, deafened)
            });
            let label = row![].push(quiet).push(label).spacing(6).align_y(iced::Alignment::Center);
            let badge =
                sharing.then(|| live((!seat.me).then(|| Msg::Watch(Some(seat.identity.clone())))));
            // A sua tela no ar aparece no seu bloco, como prévia; senão, a câmera da pessoa.
            let preview = self
                .own_frames
                .shown()
                .filter(|_| seat.me && voice.is_some_and(|c| c.share().is_some()))
                .or_else(|| self.camera_frames.get(&seat.identity).and_then(Frames::shown));
            let inner: Element<'a, Msg> = match preview {
                Some(frame) => {
                    let mut name =
                        row![label].push(away).spacing(8).align_y(iced::Alignment::Center);
                    if let Some(badge) = badge {
                        name = name.push(badge);
                    }
                    column![screen_picture(frame), name,]
                        .spacing(6)
                        .padding(8)
                        .align_x(iced::Alignment::Center)
                        .into()
                }
                None => {
                    let side = (tile_h * 0.3).max(48.0);
                    let ring = if lit { theme::ONLINE } else { iced::Color::TRANSPARENT };
                    let mut col = column![avatar_sized(&seat.name, ring, side), label]
                        .push(away)
                        .spacing(8)
                        .align_x(iced::Alignment::Center);
                    if let Some(badge) = badge {
                        col = col.push(badge);
                    }
                    col.into()
                }
            };
            let block = container(inner).center_x(tile_w).center_y(tile_h).style(move |_| {
                container::Style {
                    background: Some(theme::SURFACE_CARD.into()),
                    border: Border {
                        color: if lit {
                            theme::ONLINE
                        } else {
                            iced::Color { a: 0.06, ..iced::Color::WHITE }
                        },
                        width: if lit { 3.0 } else { 1.0 },
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                }
            });
            // Botão direito no bloco de outra pessoa na sala: o volume dela (e assistir).
            let in_room = person.is_some();
            // Clicar na câmera de alguém a amplia.
            let camera =
                self.camera_frames.get(&seat.identity).is_some_and(|f| f.shown().is_some());
            let mut area = mouse_area(block);
            if camera {
                area = area
                    .on_press(Msg::ZoomCamera(Some(seat.identity.clone())))
                    .interaction(iced::mouse::Interaction::Pointer);
            }
            if in_room && !seat.me {
                area = area.on_right_press(Msg::VolumeOpen(seat.identity));
            }
            area.into()
        };
        let tiles: Element<'a, Msg> = match self.screen_view(false).or_else(|| self.camera_view()) {
            Some(screen) => screen,
            None => {
                let mut grid = Column::new().spacing(8).align_x(iced::Alignment::Center);
                let mut seats = seats.into_iter().peekable();
                while seats.peek().is_some() {
                    let line: Vec<Element<'a, Msg>> =
                        seats.by_ref().take(cols).map(&tile).collect();
                    grid = grid.push(iced::widget::Row::with_children(line).spacing(8));
                }
                grid.into()
            }
        };
        let mut center_col = column![tiles].spacing(16).align_x(iced::Alignment::Center);
        if let Some(status) = status {
            center_col = center_col.push(text(status).size(13).color(theme::MUTED));
        }
        let controls = container(controls).center_x(Length::Fill);
        container(column![title, container(center_col).center(Length::Fill), controls].spacing(16))
            .padding(iced::Padding { top: 16.0, right: 24.0, bottom: 16.0, left: 24.0 })
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| panel(theme::SURFACE_DARK))
            .into()
    }

    /// A faixa da chamada com a alça de arrastar a altura embaixo.
    fn band<'a>(&self, stage: impl FnOnce(f32) -> Element<'a, Msg>) -> Element<'a, Msg> {
        let (height, min, max) = call_band(self.call_height, self.window.height);
        let grip = mouse_area(
            container(space()).width(Length::Fill).height(4).style(|_| panel(theme::SURFACE_DARK)),
        )
        .interaction(iced::mouse::Interaction::ResizingVertically)
        .on_press(Msg::ResizeCall(height, min, max));
        column![container(stage(height)).height(height), grip].into()
    }

    /// A página de um canal de voz: na chamada, a faixa com um bloco por pessoa; fora dela, o
    /// nome e o botão de entrar. Embaixo, o chat do canal. A lista de membros fica ao lado.
    fn voice_page<'a>(&'a self, guild: GuildId, channel: &'a Channel) -> Element<'a, Msg> {
        let timeout = self.my_timeout(guild);
        let call = self.call.as_ref().filter(|c| c.channel == channel.id);
        let top = match call {
            Some(call) => self.band(|height| {
                let title = row![
                    icon(HEADSET, 20.0, Some(iced::Color::WHITE)),
                    text(channel.name.as_str()).size(16).font(bold()),
                ]
                .push(self.call_time(channel.id).map(time_text))
                .push(self.board.played().map(|played| text(played).size(13)))
                .spacing(8)
                .align_y(iced::Alignment::Center);
                let seats = call
                    .participants
                    .iter()
                    .map(|p| Seat {
                        name: p.name.clone(),
                        identity: p.identity.clone(),
                        me: p.local,
                        here: true,
                        away: p.identity.parse().ok().and_then(|id| self.away_text(UserId(id))),
                    })
                    .collect();
                let status = match call.status {
                    voice::Status::Connected => None,
                    voice::Status::Connecting => Some("Conectando à voz...".to_owned()),
                    voice::Status::Reconnecting => Some("Voz reconectando...".to_owned()),
                    voice::Status::NoUplink => Some("Seu áudio não sai".to_owned()),
                };
                // A largura do meio: a janela menos a barra, a coluna, a alça, a lista de membros
                // e as margens.
                let width = self.window.width - SIDE_LEFT - self.side_width - 4.0 - 240.0 - 48.0;
                let controls = self.call_controls(Some(call), Msg::LeaveVoice, "Sair da voz");
                self.stage(title.into(), seats, Some(call), status, controls, height, width)
            }),
            None => {
                let join = button(
                    row![
                        icon(HEADSET, 16.0, Some(iced::Color::WHITE)),
                        text("Entrar na chamada").size(13)
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .padding([6, 14])
                .on_press_maybe(timeout.is_none().then_some(Msg::JoinVoice(guild, channel.id)))
                .style(theme::success_button);
                container(
                    row![
                        icon(HEADSET, 20.0, Some(iced::Color::WHITE)),
                        text(channel.name.as_str()).size(18).font(bold()),
                        space().width(Length::Fill),
                        join,
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .padding([12, 16])
                .into()
            }
        };
        let blocked = match timeout {
            Some(until) => Some(format!("Você está de timeout até {}", until_label(until))),
            None if !channel.can_send => Some("Você não pode escrever neste canal".to_owned()),
            None => None,
        };
        self.conversation(top, channel.id, |u| self.display_name(guild, u), blocked)
    }

    fn voice_panel(&self, call: &Call) -> Element<'_, Msg> {
        let (label, color) = match call.status {
            voice::Status::Connecting => ("Conectando à voz...", theme::MUTED),
            voice::Status::Connected => ("Voz conectada", theme::ONLINE),
            voice::Status::Reconnecting => ("Voz reconectando...", theme::DANGER_TEXT),
            voice::Status::NoUplink => ("Seu áudio não sai", theme::DANGER_TEXT),
        };
        let name = match call.guild {
            Some(guild) => self
                .channels
                .get(&guild)
                .and_then(|list| list.iter().find(|c| c.id == call.channel))
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            None => self
                .dm_call
                .as_ref()
                .map(|d| format!("Em chamada com {}", d.peer.display_name))
                .unwrap_or_default(),
        };
        // No lugar do nome do canal, por uns segundos.
        let name = self.board.played().map_or(name, str::to_owned);
        let (leave, msg) = if call.guild.is_some() {
            ("Sair da voz", Msg::LeaveVoice)
        } else {
            ("Desligar", Msg::EndCall)
        };
        // O tempo numa linha só dele: ao lado do estado não cabe na coluna mais estreita.
        // O nome de um áudio pode não ter espaço onde quebrar, e passaria da coluna.
        let name = text(name).size(12).wrapping(text::Wrapping::WordOrGlyph);
        let mut info = column![text(label).size(12).color(color).font(bold()), name]
            .push(self.call_time(call.channel).map(time_text));
        if call.sharing() {
            info = info.push(text("Compartilhando a tela").size(12).color(theme::ONLINE));
        }
        let go = button(info)
            .width(Length::Fill)
            .padding([4, 6])
            .on_press(Msg::GoToVoice)
            .style(|t, s| row_button(t, s, false));
        let go = tip(
            go,
            if call.guild.is_some() { "Ir para o servidor" } else { "Ir para a chamada" },
            tooltip::Position::Top,
        );
        let share = share_button(call.sharing(), call.can_share(), 32.0);
        let camera = camera_button(call.camera_on(), call.can_film(), 32.0);
        // Os botões embaixo: ao lado deles, na coluna mais estreita, o "Voz reconectando..." não cabe.
        let buttons = row![camera, share, hang_up(msg, leave, 32.0)].spacing(6);
        column![go, buttons].spacing(8).into()
    }

    /// As Configurações: as abas das seções, a seção aberta e o botão de fechar.
    fn settings_dialog<'a>(
        &'a self,
        inputs: &'a [Device],
        outputs: &'a [Device],
    ) -> Element<'a, Msg> {
        let tab = |label, section| {
            button(text(label).size(12))
                .padding([4, 10])
                .on_press(Msg::Settings(Some(section)))
                .style(if self.section == section {
                    button::primary
                } else {
                    theme::secondary_button
                })
        };
        let open = self.selected_guild.and_then(|id| self.guilds.iter().find(|g| g.id == id));
        let mut tabs = row![
            tab("Conta", Section::Account),
            tab("Áudio", Section::Audio),
            tab("Notificações", Section::Alerts),
        ]
        .spacing(4);
        if open.is_some() {
            tabs = tabs.push(tab("Servidor", Section::Server));
        }
        tabs = tabs.push(tab("Sobre", Section::About));
        let body = match (self.section, open) {
            (Section::Server, Some(guild)) => self.server_settings(guild),
            (Section::Audio | Section::Server, _) => self.audio_settings(inputs, outputs),
            (Section::Alerts, _) => self.alerts_settings(),
            (Section::Account, _) => column![
                text(&self.me.display_name).size(18).font(bold()),
                text!("@{}", self.me.username).size(13).color(theme::MUTED),
                button(
                    row![
                        icon(DOOR, 16.0, Some(iced::Color::WHITE)),
                        text("Sair da conta").size(13)
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .padding([6, 12])
                .on_press(Msg::Logout)
                .style(theme::danger_button),
            ]
            .spacing(8)
            .into(),
            (Section::About, _) => column![
                text("Call").size(18).font(bold()),
                text!("Versão {}", env!("CARGO_PKG_VERSION")),
                button("Novidades desta versão").on_press(Msg::News).style(theme::secondary_button),
            ]
            .spacing(8)
            .into(),
        };
        container(
            column![
                text("Configurações").size(20).font(bold()),
                tabs,
                container(body).height(Length::Fill),
                button("Fechar").on_press(Msg::Settings(None)),
            ]
            .spacing(12),
        )
        .padding(24)
        // Mesmo tamanho em todas as abas, encolhendo numa janela menor; o conteúdo rola.
        .width(Length::Fill)
        .max_width(680)
        .height(Length::Fill)
        .max_height(680)
        .style(|_| card_style())
        .into()
    }

    /// A aba Notificações: onde aparece o aviso de mensagem não lida.
    fn alerts_settings(&self) -> Element<'_, Msg> {
        let a = self.alerts;
        let switch = |label, on: bool, set: fn(&mut Alerts, bool)| {
            checkbox(on).label(label).size(16).text_size(14).on_toggle(move |value| {
                let mut alerts = a;
                set(&mut alerts, value);
                Msg::Alerts(alerts)
            })
        };
        let current = self.ringtone.as_ref().map_or("Padrão", |(name, _)| name.as_str());
        let mut ring = row![
            button(text("Escolher arquivo").size(13)).padding([6, 12]).on_press(Msg::PickRingtone),
            button(text(if self.preview.is_some() { "Parar" } else { "Ouvir" }).size(13))
                .padding([6, 12])
                .on_press(Msg::PreviewRingtone)
                .style(theme::secondary_button),
        ]
        .spacing(8);
        if self.ringtone.is_some() {
            ring = ring.push(
                button(text("Usar o padrão").size(13))
                    .padding([6, 12])
                    .on_press(Msg::DefaultRingtone)
                    .style(theme::secondary_button),
            );
        }
        let key_row = |label: &'static str, key: &Option<String>, accept: bool| {
            let waiting = self.capturing_call_key == Some(accept);
            row![
                text!("{label}: {}", key.as_deref().unwrap_or("sem atalho")).size(13).width(200),
                button(
                    text(if waiting { "Aperte uma tecla (Esc tira)..." } else { "Escolher tecla" })
                        .size(13),
                )
                .padding([6, 12])
                .on_press(Msg::CallKeyCapture(accept))
                .style(theme::secondary_button),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center)
        };
        let content = column![
            text("Chamadas").size(16).font(bold()),
            switch("Mostrar a chamada recebida por cima dos outros apps", a.call_on_top, |a, v| {
                a.call_on_top = v;
            },),
            text("Atalhos que valem com o Call em segundo plano, só enquanto uma chamada toca.")
                .size(12)
                .color(theme::MUTED),
            key_row("Atender", &self.call_keys.accept, true),
            key_row("Recusar", &self.call_keys.decline, false),
            switch(
                "Aparecer como ausente depois de 10 minutos sem mexer no computador nem falar",
                a.auto_away,
                |a, v| {
                    a.auto_away = v;
                }
            ),
            space().height(8),
            text("Toque da chamada").size(16).font(bold()),
            text!("Atual: {current}").size(13),
            text!("Um áudio seu, em mp3, wav, ogg, opus ou flac, de até {} s.", ringtone::MAX_SECS)
                .size(12)
                .color(theme::MUTED),
            ring,
            space().height(8),
            text("Mensagem não lida").size(16).font(bold()),
            switch("Mensagens de canais de texto em servidores", a.servers, |a, v| a.servers = v),
            switch("Mensagens privadas no botão de Amigos", a.friends, |a, v| a.friends = v,),
            switch("Mensagens privadas no ícone da barra de tarefas", a.taskbar, |a, v| a
                .taskbar =
                v,),
            space().height(8),
            text("Som de mensagem nova").size(16).font(bold()),
            text("Não toca na conversa que você está vendo, nem com o som desligado.")
                .size(12)
                .color(theme::MUTED),
            switch("Tocar nas mensagens privadas", a.sound_private, |a, v| a.sound_private = v),
            switch("Tocar nos canais de texto em servidores", a.sound_servers, |a, v| {
                a.sound_servers = v;
            }),
            button(text("Ouvir").size(13))
                .padding([6, 12])
                .on_press(Msg::PreviewMessageSound)
                .style(theme::secondary_button),
        ]
        .spacing(12);
        scrollable(content).width(Length::Fill).spacing(12).into()
    }

    /// A aba Servidor: o nome, os botões que abrem a transferência (o dono) e a moderação (o
    /// dono e os moderadores) e, embaixo deles, sair ou excluir.
    fn server_settings<'a>(&'a self, guild: &'a Guild) -> Element<'a, Msg> {
        let id = guild.id;
        let owner = guild.owner_id == self.me.id;
        let (label, ask) = if owner {
            ("Excluir servidor", Confirm::Delete(id))
        } else {
            ("Sair do servidor", Confirm::Leave(id))
        };
        let header = column![
            text(&guild.name).size(20).font(bold()),
            text!("Dono: {}", self.display_name(id, guild.owner_id)).size(12).color(theme::MUTED),
        ]
        .spacing(2);
        let mut options = row![].spacing(8);
        if owner {
            options = options.push(
                button(text("Transferir titularidade").size(13))
                    .padding([6, 12])
                    .on_press(Msg::OpenTransfer(id))
                    .style(theme::secondary_button),
            );
        }
        if owner || self.my_role(id) == Role::Moderator {
            options = options.push(
                button(text("Moderação").size(13))
                    .padding([6, 12])
                    .on_press(Msg::OpenModeration(id))
                    .style(theme::secondary_button),
            );
        }
        let mut col = column![header].spacing(8);
        if owner || self.my_role(id) == Role::Moderator {
            col = col.push(heading("Opções")).push(options);
        }
        // Sair (e, para o dono, excluir) fica logo abaixo das outras opções, com um respiro antes.
        let mut danger = row![].spacing(8);
        if owner {
            danger = danger.push(
                button(text("Sair do servidor").size(13))
                    .padding([6, 12])
                    .on_press(Msg::LeaveAsOwner(id))
                    .style(theme::danger_button),
            );
        }
        danger = danger.push(
            button(text(label).size(13))
                .padding([6, 12])
                .on_press(Msg::Ask(ask))
                .style(theme::danger_button),
        );
        let content = col.push(self.board_settings(guild)).push(space().height(8)).push(danger);
        scrollable(content).spacing(12).into()
    }

    /// Os membros de `guild` (menos o dono) cujo nome bate com a busca.
    fn filtered_members(&self, guild: GuildId) -> (bool, Vec<&Member>) {
        let members = self.members.get(&guild).map(Vec::as_slice).unwrap_or_default();
        let others: Vec<&Member> = members.iter().filter(|m| !m.is_owner).collect();
        let any = !others.is_empty();
        let found = others
            .into_iter()
            .filter(|m| moderation::name_matches(&m.user.display_name, &self.member_filter))
            .collect();
        (any, found)
    }

    /// A moderação do servidor: o que os moderadores podem e quem eles são. Só o dono muda; os
    /// moderadores veem tudo desligado.
    fn moderation_dialog(&self, guild: GuildId) -> Element<'_, Msg> {
        let Some(g) = self.guilds.iter().find(|g| g.id == guild) else { return space().into() };
        let editable = g.owner_id == self.me.id;
        let m = g.moderation;
        let switch = |label, on: bool, set: fn(&mut UpdateModerationRequest, bool)| {
            let check = checkbox(on).label(label).size(16).text_size(14).width(Length::Fill);
            if !editable {
                return check;
            }
            check.on_toggle(move |value| {
                let mut req = UpdateModerationRequest::default();
                set(&mut req, value);
                Msg::ModerationSwitch(guild, req)
            })
        };
        let switches = container(
            column![
                row![
                    switch("Expulsar membros", m.kick, |r, v| r.kick = Some(v)),
                    switch("Dar timeout", m.timeout, |r, v| r.timeout = Some(v)),
                ]
                .spacing(12),
                row![
                    switch("Remover da chamada", m.remove_from_voice, |r, v| {
                        r.remove_from_voice = Some(v);
                    }),
                    switch("Restringir canais", m.restrict_channels, |r, v| {
                        r.restrict_channels = Some(v);
                    }),
                ]
                .spacing(12),
                switch("Renomear e apagar os áudios dos outros", m.manage_sounds, |r, v| {
                    r.manage_sounds = Some(v);
                }),
            ]
            .spacing(12),
        )
        .padding(14)
        .width(Length::Fill)
        .style(|_| section_style());
        let (any, found) = self.filtered_members(guild);
        let rows = found.into_iter().map(|member| {
            let user = member.user.id;
            let (label, role) = match member.role {
                Role::Member => ("Nomear moderador", Role::Moderator),
                Role::Moderator => ("Destituir", Role::Member),
            };
            let action: Option<Element<'_, Msg>> = editable.then(|| {
                button(text(label).size(12))
                    .padding([4, 10])
                    .on_press(Msg::Moderate(guild, user, Mod::SetRole(role)))
                    .style(theme::secondary_button)
                    .into()
            });
            let badge = (member.role == Role::Moderator).then_some("moderador");
            container(person(&member.user.display_name, badge, action)).padding([6, 10]).into()
        });
        let subtitle = if editable {
            "Escolha o que os moderadores podem fazer e quem é moderador."
        } else {
            "Só o dono muda estas opções."
        };
        dialog_card(
            560,
            560,
            column![
                text("Moderação").size(20).font(bold()),
                text(subtitle).size(13).color(theme::MUTED),
                heading("Os moderadores podem"),
                switches,
                heading("Membros"),
                search_box(&self.member_filter),
                member_rows(any, rows.collect()),
                row![
                    space().width(Length::Fill),
                    button("Fechar").padding([6, 14]).on_press(Msg::CloseModeration),
                ],
            ]
            .spacing(10),
        )
    }

    /// O menu do botão direito no ícone de um servidor.
    fn guild_menu_view(&self) -> Option<Element<'_, Msg>> {
        let (id, at) = self.guild_menu?;
        let guild = self.guilds.iter().find(|g| g.id == id)?;
        let owner = guild.owner_id == self.me.id;
        let name = guild.name.clone();
        let rows = if owner { 3 } else { 2 };
        Some(menu_at(at, 44.0 + 30.0 * rows as f32, move || {
            let mut col = column![text(name.clone()).font(bold())].spacing(2);
            col = col.push(menu_entry(
                icon(GEAR, 16.0, Some(iced::Color::WHITE)),
                "Configurações do servidor",
                Msg::ServerSettings(id),
                None,
            ));
            let leave = if owner { Msg::LeaveAsOwner(id) } else { Msg::Ask(Confirm::Leave(id)) };
            col = col.push(menu_entry(
                icon(DOOR, 16.0, Some(theme::DANGER_TEXT)),
                "Sair do servidor",
                leave,
                Some(theme::DANGER_TEXT),
            ));
            if owner {
                col = col.push(menu_entry(
                    icon(X_SQUARE, 16.0, None),
                    "Excluir servidor",
                    Msg::Ask(Confirm::Delete(id)),
                    Some(theme::DANGER_TEXT),
                ));
            }
            col.into()
        }))
    }

    /// Gerar convite: uso único ou com prazo (quanto tempo e quantas entradas) e a observação. O
    /// código gerado vai direto para a área de transferência.
    fn invite_dialog<'a>(&'a self, d: &'a InviteDialog) -> Element<'a, Msg> {
        let name = self.guilds.iter().find(|g| g.id == d.guild).map_or("", |g| g.name.as_str());
        let mode = |label, hint, single: bool| {
            let selected = d.single == single;
            button(
                column![
                    text(label).size(14).font(bold()),
                    text(hint).size(12).color(theme::MUTED),
                ]
                .spacing(2),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .on_press(Msg::InviteMode(single))
            .style(move |theme, status| row_button(theme, status, selected))
        };
        let mut col = column![
            text!("Convidar para {name}").size(20).font(bold()),
            text("Gere um convite e mande o código para quem você quer chamar.")
                .size(13)
                .color(theme::MUTED),
            row![
                mode("Uso único", "Uma pessoa entra. Vence em 7 dias.", true),
                mode("Com prazo", "Vale por um tempo, para várias entradas.", false),
            ]
            .spacing(8),
        ]
        .spacing(14);
        if !d.single {
            let lasts =
                pick_list(InviteDuration::ALL.map(Lasts), Some(Lasts(d.lasts)), Msg::InviteLasts)
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(dropdown)
                    .menu_style(dropdown_menu);
            let uses = pick_list(USES, Some(Uses(d.uses)), Msg::InviteUses)
                .width(Length::Fill)
                .padding([8, 10])
                .style(dropdown)
                .menu_style(dropdown_menu);
            let field = |label, control: Element<'a, Msg>| {
                column![text(label).size(12).color(theme::MUTED), control]
                    .spacing(6)
                    .width(Length::Fill)
            };
            col = col.push(
                container(
                    row![field("Vale por", lasts.into()), field("Entradas", uses.into())]
                        .spacing(12),
                )
                .padding(14)
                .width(Length::Fill)
                .style(|_| section_style()),
            );
        }
        col = col.push(
            column![
                text("Observação (opcional)").size(12).color(theme::MUTED),
                text_input("Para quem é, ou de onde veio", &d.note)
                    .on_input(Msg::InviteNote)
                    .on_submit(Msg::CreateInvite)
                    .padding([8, 12])
                    .style(field_style),
            ]
            .spacing(6),
        );
        col = col.push(
            button(text(if d.busy { "Gerando..." } else { "Gerar convite" }).size(14))
                .padding([8, 18])
                .on_press_maybe((!d.busy).then_some(Msg::CreateInvite)),
        );
        container(col.push(row![
            button(text!("Convites criados ({})", d.history.len()))
                .padding([6, 14])
                .on_press(Msg::InviteList(true))
                .style(theme::secondary_button),
            space().width(Length::Fill),
            button("Fechar").padding([6, 14]).on_press(Msg::CloseInvite),
        ]))
        .padding(24)
        .width(460)
        .style(|_| card_style())
        .into()
    }

    /// A lista de quem pode receber o servidor, com busca: escolhe um e clica em Transferir.
    fn transfer_dialog(&self, guild: GuildId, chosen: Option<UserId>) -> Element<'_, Msg> {
        let name = self.guilds.iter().find(|g| g.id == guild).map_or("", |g| g.name.as_str());
        let (any, found) = self.filtered_members(guild);
        let leaving = self.transfer_to_leave;
        let (title, hint, action) = if leaving {
            (
                "Sair do servidor",
                format!("Você é o dono de {name}: escolha quem fica com ele antes de sair."),
                "Transferir e sair",
            )
        } else {
            (
                "Transferir titularidade",
                format!("Escolha o novo dono de {name}. Você vira membro comum."),
                "Transferir",
            )
        };
        let rows = found.into_iter().map(|m| {
            let id = m.user.id;
            let selected = chosen == Some(id);
            let badge = (m.role == Role::Moderator).then_some("moderador");
            button(person(&m.user.display_name, badge, None))
                .width(Length::Fill)
                .padding([6, 10])
                .on_press(Msg::TransferTo(id))
                .style(move |theme, status| row_button(theme, status, selected))
                .into()
        });
        dialog_card(
            440,
            520,
            column![
                text(title).size(20).font(bold()),
                text(hint).size(13).color(theme::MUTED),
                search_box(&self.member_filter),
                member_rows(any, rows.collect()),
                row![
                    space().width(Length::Fill),
                    button("Cancelar")
                        .padding([6, 14])
                        .on_press(Msg::CloseTransfer)
                        .style(theme::secondary_button),
                    button(action)
                        .padding([6, 14])
                        .on_press_maybe(chosen.map(|u| {
                            Msg::Ask(if leaving {
                                Confirm::TransferAndLeave(guild, u)
                            } else {
                                Confirm::Transfer(guild, u)
                            })
                        }))
                        .style(theme::danger_button),
                ]
                .spacing(8),
            ]
            .spacing(12),
        )
    }

    /// O "tem certeza?" de sair, excluir ou transferir, no meio da tela.
    fn confirm_dialog(&self, confirm: Confirm) -> Element<'_, Msg> {
        let name = |guild: GuildId| {
            self.guilds.iter().find(|g| g.id == guild).map_or("", |g| g.name.as_str()).to_owned()
        };
        let (title, body, action) = match confirm {
            Confirm::Leave(g) => (
                format!("Sair de {}?", name(g)),
                "Você pode voltar com um convite.".to_owned(),
                "Sair",
            ),
            Confirm::Delete(g) => (
                format!("Excluir {}?", name(g)),
                "Os canais e as mensagens somem para todos. Não dá para desfazer.".to_owned(),
                "Excluir",
            ),
            Confirm::TransferAndLeave(g, user) => {
                let who = self.display_name(g, user);
                (
                    format!("Passar {} para {who} e sair?", name(g)),
                    format!(
                        "{who} vira dono, e você sai do servidor. Para voltar, só com um convite."
                    ),
                    "Transferir e sair",
                )
            }
            Confirm::Transfer(g, user) => {
                let who = self.display_name(g, user);
                (
                    format!("Passar {} para {who}?", name(g)),
                    format!(
                        "{who} vira dono, e você vira membro comum. Só o novo dono pode desfazer."
                    ),
                    "Transferir",
                )
            }
            Confirm::Unfriend(user) => {
                let who = self
                    .friends
                    .iter()
                    .find(|r| r.user.id == user)
                    .map_or("essa pessoa", |r| r.user.display_name.as_str());
                (
                    format!("Desfazer a amizade com {who}?"),
                    "Vocês deixam de ver a presença um do outro. Para voltar, um dos dois pede \
                     de novo."
                        .to_owned(),
                    "Desfazer",
                )
            }
            Confirm::DeleteSound(guild, sound) => {
                let (title, body) = self.delete_sound_text(guild, sound);
                (title, body, "Apagar")
            }
        };
        container(
            column![
                text(title).size(18).font(bold()),
                text(body).size(13).color(theme::MUTED),
                row![
                    button(text(action).size(13))
                        .on_press(Msg::Confirmed)
                        .style(theme::danger_button),
                    button(text("Cancelar").size(13))
                        .on_press(Msg::CancelConfirm)
                        .style(theme::secondary_button),
                ]
                .spacing(8),
            ]
            .spacing(12),
        )
        .padding(24)
        .max_width(400)
        .style(|_| card_style())
        .into()
    }

    fn audio_settings<'a>(
        &'a self,
        inputs: &'a [Device],
        outputs: &'a [Device],
    ) -> Element<'a, Msg> {
        let chosen = |list: &'a [Device], id: &Option<String>| {
            let id = id.as_deref().unwrap_or("");
            list.iter().find(|d| d.id == id).or(list.first()).cloned()
        };
        // Cada opção é o rótulo junto do controle; entre uma opção e outra, mais espaço.
        let option = |label, control: Element<'a, Msg>| {
            column![text(label).color(theme::MUTED), control].spacing(6)
        };
        let mode = self.input_mode;
        let choice = |label, kind| radio(label, kind, Some(mode.kind), Msg::Mode).size(16);
        let mut input = column![
            choice("Sempre aberto", InputKind::Open),
            choice("Detecção de voz", InputKind::Voice),
            choice("Apertar para falar", InputKind::PushToTalk),
        ]
        .spacing(8);
        input = input.push(match mode.kind {
            InputKind::Open => {
                Element::from(text("Tudo o que o microfone capta vai para a chamada.").size(13))
            }
            InputKind::Voice => column![
                checkbox(mode.auto)
                    .label("Ajustar automaticamente pelo ruído de fundo")
                    .on_toggle(Msg::Auto),
                text!("Sensibilidade: {} dB", mode.threshold_db).size(13),
                self.mic_meter(),
                slider(-100..=0, mode.threshold_db, Msg::Threshold).on_release(Msg::ThresholdSaved),
                text("Só passa o som acima da barra. Fale e veja o medidor ficar verde; o teclado e o ruído devem ficar abaixo.")
                    .size(12)
                    .color(theme::MUTED),
            ]
            .spacing(6)
            .into(),
            InputKind::PushToTalk => row![
                text(match &self.ptt {
                    Some(ptt) => format!("Tecla: {}", ptt.label),
                    None => "Escolha uma tecla: até lá, o microfone fica fechado.".to_owned(),
                })
                .width(Length::Fill),
                button(if self.capturing_key { "Aperte uma tecla..." } else { "Escolher tecla" })
                    .on_press(Msg::PttCapture),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into(),
        });
        let noise = self.noise;
        let mut denoise =
            column(voice::NoiseMode::ALL.map(|mode| {
                radio(mode.to_string(), mode, Some(noise), Msg::Noise).size(16).into()
            }))
            .spacing(8);
        denoise = denoise.push(
            text(match noise {
                voice::NoiseMode::Off => {
                    "O microfone vai como está. Bom para música e instrumentos."
                }
                voice::NoiseMode::Standard => {
                    "O filtro clássico: tira chiado e ventilador, mas o teclado passa."
                }
                voice::NoiseMode::Advanced => {
                    "Uma rede neural (RNNoise) tira também o teclado e outros ruídos repentinos. Não tira vozes de fundo."
                }
            })
            .size(12)
            .color(theme::MUTED),
        );
        let in_call = self.call.is_some();
        let test = row![
            button(if self.mic_test.is_some() { "Parar o teste" } else { "Testar microfone" })
                .on_press_maybe((!in_call).then_some(Msg::MicTest)),
            text(if in_call {
                "Na chamada, o medidor mostra o microfone ao vivo; o teste é fora dela."
            } else if self.mic_test.is_some() {
                "Fale: você se ouve na saída como os outros ouviriam, já com o limiar."
            } else {
                "Use fone, para o som da saída não voltar no microfone."
            })
            .size(12)
            .color(theme::MUTED),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center);
        let content = column![
            option(
                "Microfone",
                pick_list(inputs, chosen(inputs, &self.prefs.input), Msg::Input)
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(dropdown)
                    .menu_style(dropdown_menu)
                    .into(),
            ),
            option(
                "Saída",
                pick_list(outputs, chosen(outputs, &self.prefs.output), Msg::Output)
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(dropdown)
                    .menu_style(dropdown_menu)
                    .into(),
            ),
            option("Modo de entrada", input.into()),
            option("Cancelamento de ruído", denoise.into()),
            option("Seus sons de entrada e saída", self.sounds_settings()),
            option("Volume do quadro de áudios", self.board_volume()),
            option("Teste", test.into()),
        ]
        .spacing(24)
        // Um pouco mais estreito que a aba, com um respiro antes da barra de rolagem.
        .max_width(600);
        // A barra de rolagem fica ao lado dos campos, não por cima deles.
        scrollable(content).spacing(12).into()
    }

    /// Os seus sons de entrada e saída: o que os outros ouvem quando você entra ou sai de uma
    /// sala de voz, em qualquer servidor.
    fn sounds_settings(&self) -> Element<'_, Msg> {
        let line = |label: &'static str, kind: SoundKind| {
            let mine = self.my_sounds.get(kind);
            let custom = mine.is_some();
            let current = if self.sound_busy == Some(kind) {
                "enviando..."
            } else {
                mine.map_or("Padrão", |s| s.name.as_str())
            };
            let mut line = row![
                text!("{label}: {current}").size(13).width(Length::Fill),
                button(text("Ouvir").size(13))
                    .padding([6, 12])
                    .on_press(Msg::PreviewSound(kind))
                    .style(theme::secondary_button),
                button(text("Escolher arquivo").size(13))
                    .padding([6, 12])
                    .on_press_maybe(self.sound_busy.is_none().then_some(Msg::PickSound(kind))),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center);
            if custom {
                line = line.push(
                    button(text("Usar o padrão").size(13))
                        .padding([6, 12])
                        .on_press_maybe(self.sound_busy.is_none().then_some(Msg::ResetSound(kind)))
                        .style(theme::secondary_button),
                );
            }
            line
        };
        column![
            text("Os outros ouvem quando você entra ou sai de uma sala de voz, em qualquer servidor. Até 3 segundos.")
                .size(12)
                .color(theme::MUTED),
            line("Entrada", SoundKind::Join),
            line("Saída", SoundKind::Leave),
        ]
        .spacing(8)
        .into()
    }

    /// O nível do microfone de -100 a 0 dB, verde quando passa do limiar.
    fn mic_meter(&self) -> Element<'_, Msg> {
        let level = self.mic_level.unwrap_or(-100.0);
        let passes = level >= f32::from(self.input_mode.threshold_db);
        progress_bar(-100.0..=0.0, level)
            .girth(8)
            .style(move |_| progress_bar::Style {
                background: theme::SURFACE_HIGH.into(),
                bar: if passes { theme::ONLINE } else { theme::MUTED }.into(),
                border: Border { radius: 4.0.into(), ..Border::default() },
            })
            .into()
    }

    /// Criar um servidor ou entrar num por convite: duas seções, separadas por um "ou".
    fn add_guild_dialog<'a>(&'a self) -> Element<'a, Msg> {
        let busy = self.forms.busy;
        let section = |title, hint, field: Element<'a, Msg>, action: Element<'a, Msg>| {
            container(
                column![
                    text(title).size(12).font(bold()).color(theme::MUTED),
                    text(hint).size(13).color(theme::MUTED),
                    row![field, action].spacing(8).align_y(iced::Alignment::Center),
                ]
                .spacing(8),
            )
            .padding(16)
            .width(Length::Fill)
            .style(|_| section_style())
        };
        let ready = |value: &str| (!busy && !value.trim().is_empty()).then_some(());
        let create = section(
            "CRIAR UM SERVIDOR",
            "Você vira o dono e pode chamar quem quiser.",
            text_input("Nome do servidor", &self.forms.guild_name)
                .on_input(Msg::GuildName)
                .on_submit(Msg::CreateGuild)
                .padding([8, 12])
                .style(field_style)
                .into(),
            button(text("Criar").size(14))
                .padding([8, 18])
                .on_press_maybe(ready(&self.forms.guild_name).map(|()| Msg::CreateGuild))
                .into(),
        );
        let join = section(
            "ENTRAR COM UM CONVITE",
            "Cole o código que recebeu, ex.: hCXDYXjN.",
            text_input("Código do convite", &self.forms.invite)
                .on_input(Msg::InviteCode)
                .on_submit(Msg::JoinGuild)
                .padding([8, 12])
                .style(field_style)
                .into(),
            button(text("Entrar").size(14))
                .padding([8, 18])
                .on_press_maybe(ready(&self.forms.invite).map(|()| Msg::JoinGuild))
                .into(),
        );
        let line = || {
            container(space()).height(1).width(Length::Fill).style(|_| panel(theme::SURFACE_HIGH))
        };
        let or = row![line(), text("ou").size(12).color(theme::MUTED), line()]
            .spacing(10)
            .align_y(iced::Alignment::Center);
        container(
            column![
                text("Adicionar um servidor").size(20).font(bold()),
                text("Crie o seu ou entre num que já existe.").size(13).color(theme::MUTED),
                create,
                or,
                join,
                row![
                    space().width(Length::Fill),
                    button("Cancelar")
                        .padding([6, 14])
                        .on_press(Msg::Dialog(false))
                        .style(theme::secondary_button),
                ],
            ]
            .spacing(14),
        )
        .padding(24)
        .width(480)
        .style(|_| card_style())
        .into()
    }

    fn message_pane(&self) -> Element<'_, Msg> {
        let (Some(guild), Some(channel_id)) = (self.selected_guild, self.selected_channel) else {
            return center(text("Este servidor não tem canal de texto.").color(theme::MUTED))
                .into();
        };
        let channel = self.channels.get(&guild).and_then(|l| l.iter().find(|c| c.id == channel_id));
        if let Some(voice) = channel.filter(|c| c.kind == ChannelKind::Voice) {
            return self.voice_page(guild, voice);
        }
        let name = channel.map(|c| c.name.as_str()).unwrap_or_default();
        let can_send = channel.is_none_or(|c| c.can_send);
        let blocked = match self.my_timeout(guild) {
            Some(until) => Some(format!("Você está de timeout até {}", until_label(until))),
            None if !can_send => Some("Você não pode escrever neste canal".to_owned()),
            None => None,
        };
        let header = container(text!("# {name}").size(18).font(bold())).padding([12, 16]).into();
        self.conversation(header, channel_id, |u| self.display_name(guild, u), blocked)
    }

    /// O histórico, o "digitando" e a caixa de texto de um canal ou de uma conversa privada.
    /// `blocked` é o aviso na caixa desligada.
    /// `top` vai acima das mensagens como veio, sem margem: a faixa da chamada ocupa a largura toda.
    fn conversation<'a>(
        &'a self,
        top: Element<'a, Msg>,
        channel_id: ChannelId,
        name_of: impl Fn(UserId) -> String,
        blocked: Option<String>,
    ) -> Element<'a, Msg> {
        let log = self.logs.get(&channel_id);

        let mut list = Column::new().spacing(2).padding([8, 16]);
        if log.is_some_and(|l| l.has_older) {
            list = list.push(
                button(text("Carregar mensagens antigas").size(13))
                    .on_press_maybe((!self.loading_older).then_some(Msg::LoadOlder))
                    .style(theme::secondary_button),
            );
        } else if let Some(days) = self.message_ttl_days.filter(|_| log.is_some()) {
            // Só no começo do histórico: antes disso, ainda há o que carregar.
            let unit = if days == 1 { "dia" } else { "dias" };
            list = list.push(
                text!("Mensagens com mais de {days} {unit} são apagadas.")
                    .size(12)
                    .color(theme::MUTED),
            );
        }
        let messages = log.map(MessageLog::messages).unwrap_or_default();
        for (i, message) in messages.iter().enumerate() {
            let time = message.created_at.with_timezone(&chrono::Local).format("%H:%M");
            if message.kind != MessageKind::Text {
                // Na conversa privada, `name_of` dá sempre o nome da outra pessoa.
                let (glyph, color, line) = match message.kind {
                    MessageKind::CallEnded => (
                        HANGUP,
                        theme::ONLINE,
                        format!("Chamada finalizada com {}", name_of(self.me.id)),
                    ),
                    _ => (PHONE, theme::DANGER_TEXT, message.content.clone()),
                };
                list = list.push(
                    container(
                        row![
                            icon(glyph, 14.0, Some(color)),
                            text(line).size(13).color(theme::MUTED),
                            text(time.to_string()).size(12).color(theme::MUTED),
                        ]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                    )
                    .center_x(Length::Fill)
                    .padding([8, 0]),
                );
                continue;
            }
            let prev = i.checked_sub(1).map(|p| &messages[p]);
            // Depois de um registro de chamada, o nome do autor volta.
            if prev.is_some_and(|p| p.kind != MessageKind::Text) || starts_group(prev, message) {
                let author =
                    message.author.as_ref().map_or("conta apagada", |a| a.display_name.as_str());
                list = list.push(
                    row![
                        text(author).font(bold()),
                        text(time.to_string()).size(12).color(theme::MUTED),
                    ]
                    .spacing(8)
                    .padding(iced::Padding { top: 10.0, ..iced::Padding::ZERO })
                    .align_y(iced::Alignment::Center),
                );
            }
            let id = message.id;
            list = list.push(match self.texts.get(&id) {
                Some(content) => text_editor(content)
                    .on_action(move |action| Msg::Select(id, action))
                    .padding(0)
                    .style(message_text_style)
                    .into(),
                None => Element::from(text(&message.content)),
            });
        }

        let typing: Vec<String> = self
            .typing
            .active(channel_id, self.now_ms())
            .into_iter()
            .filter(|u| *u != self.me.id)
            .map(&name_of)
            .collect();

        column![
            top,
            // Ancorado embaixo: mensagem nova aparece, e carregar as antigas não pula a leitura.
            scrollable(list).anchor_bottom().height(Length::Fill).width(Length::Fill),
            container(text(typing_label(&typing).unwrap_or_default()).size(12).color(theme::MUTED))
                .padding([0, 16])
                .height(18),
            container(match blocked {
                // Sem `on_input`, a caixa fica desligada.
                Some(hint) => text_input(&hint, &self.draft).padding(12),
                None => text_input("Mensagem (Enter envia)", &self.draft)
                    .on_input(Msg::Draft)
                    .on_submit(Msg::Send)
                    .padding(12),
            })
            .padding(iced::Padding {
                top: 0.0,
                right: 16.0,
                bottom: 16.0,
                left: 16.0
            }),
        ]
        .width(Length::Fill)
        .into()
    }

    /// O primeiro item da barra: a tela de Amigos, com o número de mensagens não lidas e de
    /// pedidos recebidos.
    fn friends_button(&self) -> Element<'_, Msg> {
        let icon = svg(svg::Handle::from_memory(include_bytes!("../assets/friends.svg")))
            .width(24)
            .height(24)
            .style(|_, _| svg::Style { color: Some(iced::Color::WHITE) });
        let button = button(center(icon))
            .width(48)
            .height(48)
            .on_press(Msg::OpenFriends)
            .style(if self.friends_open { button::primary } else { theme::secondary_button });
        if !self.alerts.friends {
            return button.into();
        }
        // Mensagens não lidas mais pedidos recebidos.
        let incoming = self.friends.iter().filter(|r| r.relation == Relation::Incoming).count();
        match self.dm_unread_total() + incoming {
            0 => button.into(),
            count => corner(button, count_badge(count)),
        }
    }

    /// A tela de Amigos: adicionar pelo nome de usuário, os pedidos e os amigos, os online
    /// primeiro e em destaque.
    fn friends_page(&self) -> Element<'_, Msg> {
        if let Some(page) = self.dm_open.and_then(|user| self.dm_page(user)) {
            return page;
        }
        let col = column![
            text("Amigos").size(20).font(bold()),
            text("Escolha uma conversa em Mensagens diretas, ou use o + ao lado de Amigos.")
                .size(13)
                .color(theme::MUTED),
        ]
        .spacing(10);
        container(scrollable(container(col).padding(24).max_width(640)))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// A conversa com `user`: o cabeçalho com a pessoa e o mesmo painel dos canais. Desfeita a
    /// amizade, o histórico fica e a caixa de texto desliga.
    fn dm_page(&self, user: UserId) -> Option<Element<'_, Msg>> {
        let dm = self.dms.iter().find(|d| d.user.id == user);
        let friend = self.friends.iter().find(|r| r.user.id == user);
        let person = dm.map(|d| &d.user).or(friend.map(|r| &r.user))?;
        let online = friend.is_some_and(|r| r.relation == Relation::Friend && r.online);
        let ring = if online { theme::ONLINE } else { iced::Color::TRANSPARENT };
        let header = row![
            avatar(&person.display_name, ring),
            text(person.display_name.as_str()).size(16).font(bold()),
            text!("@{}", person.username).size(12).color(theme::MUTED),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        let Some(dm) = dm else {
            return Some(
                column![
                    container(header).padding([12, 16]),
                    center(text("Abrindo a conversa...").color(theme::MUTED)),
                ]
                .into(),
            );
        };
        let friends = friend.is_some_and(|r| r.relation == Relation::Friend);
        // Em chamada (ou chamando), a faixa com os dois e os controles toma o lugar do cabeçalho.
        let stage = self
            .dm_call
            .as_ref()
            .filter(|c| c.channel == dm.channel_id && (c.active() || c.i_called()))
            .map(|c| self.band(|height| self.call_stage(c, height)));
        let top = stage.unwrap_or_else(|| {
            container(
                row![header, space().width(Length::Fill), self.call_button(dm, friends)]
                    .align_y(iced::Alignment::Center),
            )
            .padding([12, 16])
            .into()
        });
        let blocked = (!friends).then(|| "Vocês não são mais amigos".to_owned());
        let name = person.display_name.clone();
        Some(self.conversation(top, dm.channel_id, move |_| name.clone(), blocked))
    }

    /// O botão verde do telefone no cabeçalho da conversa. Tocando para você nesta conversa,
    /// ligar atende.
    /// Não faz sentido ligar de novo para quem já está em chamada (ou chamando) com você.
    fn can_call(&self, user: UserId) -> bool {
        self.dm_call.as_ref().is_none_or(|c| c.peer.id != user)
    }

    fn call_button(&self, dm: &Dm, friends: bool) -> Element<'_, Msg> {
        let free =
            self.dm_call.as_ref().is_none_or(|c| c.channel == dm.channel_id && c.ringing_me());
        tip(
            button(center(icon(PHONE, 18.0, Some(iced::Color::WHITE))))
                .width(36)
                .height(32)
                .padding(0)
                .on_press_maybe((friends && free).then_some(Msg::PlaceCall(dm.channel_id)))
                .style(theme::success_button),
            "Ligar",
            tooltip::Position::Bottom,
        )
    }

    /// A faixa da chamada privada, com `height` de altura: os dois blocos, o estado e os botões.
    /// Chamando, só o cancelar.
    fn call_stage(&self, call: &DmCall, height: f32) -> Element<'_, Msg> {
        // A largura da faixa: a janela menos a barra de servidores, a coluna, a alça e as margens.
        let width = self.window.width - SIDE_LEFT - self.side_width - 4.0 - 48.0;
        let voice = self.call.as_ref().filter(|c| c.guild.is_none() && c.channel == call.channel);
        // Conectada, a voz não precisa de aviso: só o que ainda não está certo aparece.
        let status = match (call.active(), voice.map(|c| c.status)) {
            (false, _) => Some(format!("Chamando {}...", call.peer.display_name)),
            (true, Some(voice::Status::Connected)) => None,
            (true, Some(voice::Status::Reconnecting)) => Some("Voz reconectando...".to_owned()),
            (true, Some(voice::Status::NoUplink)) => Some("Seu áudio não sai".to_owned()),
            (true, _) => Some("Conectando à voz...".to_owned()),
        };
        let controls = if call.active() {
            self.call_controls(voice, Msg::EndCall, "Desligar")
        } else {
            button(
                row![icon(HANGUP, 18.0, Some(iced::Color::WHITE)), text("Desligar").size(13),]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
            )
            .padding([8, 14])
            .on_press(Msg::EndCall)
            .style(theme::danger_button)
            .into()
        };
        let title = row![
            avatar_sized(&call.peer.display_name, iced::Color::TRANSPARENT, 24.0),
            text(call.peer.display_name.clone()).size(16).font(bold()),
        ]
        .push(self.call_time(call.channel).map(time_text))
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let seats = vec![
            Seat {
                name: self.me.display_name.clone(),
                identity: self.me.id.to_string(),
                me: true,
                here: true,
                away: None,
            },
            Seat {
                name: call.peer.display_name.clone(),
                identity: call.peer.id.to_string(),
                me: false,
                here: call.active(),
                away: None,
            },
        ];
        self.stage(title.into(), seats, voice, status, controls, height, width)
    }

    /// A barra lateral com Amigos aberto, como a das mensagens diretas do Discord: o item Amigos
    /// (com os pedidos recebidos), o "+" de adicionar e os amigos.
    fn friends_sidebar(&self) -> Element<'_, Msg> {
        let lists = friends::groups(&self.friends);
        let mut label =
            row![text("Amigos").font(bold()).width(Length::Fill)].align_y(iced::Alignment::Center);
        if !lists.incoming.is_empty() {
            label = label.push(count_badge(lists.incoming.len()));
        }
        // "Amigos" sai da conversa aberta. Sem fundo nem borda,
        // nem no hover: só o ponteiro do mouse mostra que é clicável.
        let label =
            button(label).width(Length::Fill).padding([6, 4]).on_press(Msg::OpenFriends).style(
                |t: &iced::Theme, _| button::Style {
                    text_color: t.palette().text,
                    ..button::Style::default()
                },
            );
        let top = row![
            label,
            bar_tip(
                // Um ícone, não o caractere "+": a fonte deixa o sinal fora do centro.
                button(center(
                    svg(svg::Handle::from_memory(include_bytes!("../assets/plus.svg")))
                        .width(14)
                        .height(14)
                        .style(|_, _| svg::Style { color: Some(iced::Color::WHITE) }),
                ))
                .width(28)
                .height(28)
                .padding(0)
                .on_press(Msg::FriendDialog(true)),
                "Adicionar amigo",
            ),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        let mut col = column![top].spacing(4);
        // Os pedidos de amizade ficam no alto da coluna, antes das mensagens diretas, com ícones
        // em vez de texto, na frente do nome.
        let pick = |bytes, label, msg, style: fn(&iced::Theme, button::Status) -> button::Style| {
            tip(
                button(center(icon(bytes, 16.0, Some(iced::Color::WHITE))))
                    .width(28)
                    .height(28)
                    .padding(0)
                    .on_press(msg)
                    .style(style),
                label,
                tooltip::Position::Top,
            )
        };
        if !lists.incoming.is_empty() {
            col = col.push(heading_count("Recebidos", lists.incoming.len()));
            for r in &lists.incoming {
                let id = r.user.id;
                let actions = row![
                    pick(PERSON_PLUS, "Aceitar", Msg::AcceptFriend(id), theme::success_button),
                    pick(X, "Recusar", Msg::CancelFriend(id), theme::danger_button),
                ]
                .spacing(6);
                col = col
                    .push(mouse_area(friend_row(r, actions)).on_right_press(Msg::FriendMenu(id)));
            }
        }
        if !lists.outgoing.is_empty() {
            col = col.push(heading_count("Enviados", lists.outgoing.len()));
            for r in &lists.outgoing {
                let id = r.user.id;
                let actions = pick(X, "Remover", Msg::CancelFriend(id), theme::danger_button);
                col = col
                    .push(mouse_area(friend_row(r, actions)).on_right_press(Msg::FriendMenu(id)));
            }
        }
        col = col.push(heading("Mensagens diretas"));
        if lists.friends.is_empty() {
            col = col.push(text("Seus amigos aparecem aqui.").size(12).color(theme::MUTED));
        }
        for r in friends::by_recent(lists.friends, &self.dms) {
            let ring = if r.online { theme::ONLINE } else { iced::Color::TRANSPARENT };
            let unread = self
                .dms
                .iter()
                .find(|d| d.user.id == r.user.id)
                .map_or(0, |d| self.dm_unread(d.channel_id));
            let full = r.user.display_name.as_str();
            let color = if r.online { None } else { Some(theme::MUTED) };
            let name = one_line(full.to_owned(), full, 16.0, Font::DEFAULT, color);
            let mut line =
                row![avatar(full, ring), name].spacing(10).align_y(iced::Alignment::Center);
            if unread > 0 {
                line = line.push(count_badge(unread));
            }
            let open = self.dm_open == Some(r.user.id);
            let line = button(line)
                .width(Length::Fill)
                .padding([4, 8])
                .on_press(Msg::OpenDm(r.user.id))
                .style(move |t, s| row_button(t, s, open));
            col = col.push(mouse_area(line).on_right_press(Msg::FriendMenu(r.user.id)));
        }
        col.into()
    }

    /// O "+" ao lado de Amigos: pedir amizade pelo nome de usuário.
    fn add_friend_dialog(&self) -> Element<'_, Msg> {
        let name = self.forms.friend_name.trim().to_owned();
        let send = (!name.is_empty()).then(|| Msg::AddFriend(name));
        let mut col = column![
            text("Adicionar amigo").size(20).font(bold()),
            text("Peça amizade pelo nome de usuário. Só amigos conversam em particular.")
                .size(13)
                .color(theme::MUTED),
            text_input("Nome de usuário", &self.forms.friend_name)
                .on_input(Msg::FriendName)
                .on_submit_maybe(send.clone())
                .padding([8, 12])
                .style(field_style),
        ]
        .spacing(12);
        if let Some(error) = &self.forms.friend_error {
            col = col.push(text(error).size(13).style(text::danger));
        }
        col = col.push(
            row![
                space().width(Length::Fill),
                button("Cancelar")
                    .padding([6, 14])
                    .on_press(Msg::FriendDialog(false))
                    .style(theme::secondary_button),
                button("Enviar pedido").padding([6, 14]).on_press_maybe(send),
            ]
            .spacing(8),
        );
        container(col).padding(24).width(440).style(|_| card_style()).into()
    }

    /// O menu do botão direito num amigo (desfazer a amizade) ou num pedido (aceitar, recusar
    /// ou cancelar).
    fn friend_menu_view(&self) -> Option<Element<'_, Msg>> {
        let (user, at) = self.friend_menu?;
        let r = self.friends.iter().find(|r| r.user.id == user)?;
        let (name, relation) = (r.user.display_name.clone(), r.relation);
        let can_call = self.can_call(user);
        // Só em amigo: um pedido ainda é de alguém que a pessoa não conhece.
        let flash = self.admin && relation == Relation::Friend;
        let rows = match relation {
            Relation::Incoming => 2.0,
            Relation::Friend if can_call => 3.0,
            Relation::Friend => 2.0,
            _ => 1.0,
        };
        Some(menu_at(at, 44.0 + 30.0 * (rows + f32::from(u8::from(flash))), move || {
            let mut col = column![text(name.clone()).font(bold())].spacing(2);
            match relation {
                Relation::Friend => {
                    col = col.push(person_items(user, can_call));
                    if flash {
                        col = col.push(flash_entry(user));
                    }
                    col = col.push(menu_entry(
                        icon(X_SQUARE, 16.0, None),
                        "Desfazer amizade",
                        Msg::Ask(Confirm::Unfriend(user)),
                        Some(theme::DANGER_TEXT),
                    ));
                }
                Relation::Outgoing => {
                    col = col.push(menu_entry(
                        icon(X_SQUARE, 16.0, None),
                        "Cancelar pedido",
                        Msg::CancelFriend(user),
                        Some(theme::DANGER_TEXT),
                    ));
                }
                Relation::Incoming => {
                    col = col
                        .push(menu_entry(
                            icon(PERSON_PLUS, 16.0, Some(iced::Color::WHITE)),
                            "Aceitar pedido",
                            Msg::AcceptFriend(user),
                            None,
                        ))
                        .push(menu_entry(
                            icon(X_SQUARE, 16.0, None),
                            "Recusar pedido",
                            Msg::CancelFriend(user),
                            Some(theme::DANGER_TEXT),
                        ));
                }
                Relation::None => {}
            }
            col.into()
        }))
    }

    fn member_list<'a>(&'a self) -> Element<'a, Msg> {
        let Some(guild) = self.selected_guild else { return column![].into() };
        let online = self.online.get(&guild);
        let (on, off): (Vec<&Member>, Vec<&Member>) = self
            .members
            .get(&guild)
            .map(|list| list.iter().partition(|m| online.is_some_and(|o| o.contains(&m.user.id))))
            .unwrap_or_default();
        let now = chrono::Utc::now();
        let row_of = |member: &'a Member, is_online: bool| -> Element<'a, Msg> {
            let ring = if is_online { theme::ONLINE } else { iced::Color::TRANSPARENT };
            let timeout = moderation::timed_out(member, now);
            let faded = timeout.is_some() || !is_online;
            let name = member.user.display_name.as_str();
            let color = faded.then_some(theme::MUTED);
            let name = one_line(name.to_owned(), name, 16.0, Font::DEFAULT, color);
            let mut line = row![avatar(&member.user.display_name, ring), name].spacing(8);
            let badge = match (member.is_owner, member.role) {
                (true, _) => Some("dono"),
                (false, Role::Moderator) => Some("moderador"),
                (false, Role::Member) => None,
            };
            if let Some(label) = badge {
                line = line.push(pill(label));
            }
            let line: Element<'_, Msg> = match timeout {
                Some(until) => column![
                    line.align_y(iced::Alignment::Center),
                    text!("timeout até {}", until_label(until)).size(11).color(theme::MUTED),
                ]
                .into(),
                None => line.align_y(iced::Alignment::Center).into(),
            };
            // Só abre menu quem tem o que fazer com essa pessoa.
            let relation = friends::relation_with(&self.friends, member.user.id);
            if self.menu_items(guild, member.user.id).is_empty()
                && !self.streaming(guild, member.user.id)
                && !friends::can_add(&self.friends, self.me.id, member.user.id)
                && !matches!(relation, Relation::Outgoing | Relation::Friend)
            {
                line
            } else {
                mouse_area(line).on_right_press(Msg::MemberMenu(member.user.id)).into()
            }
        };
        let mut col = Column::new().spacing(6).padding(12);
        col = col.push(heading_count("Online", on.len()));
        for member in on {
            col = col.push(row_of(member, true));
        }
        col = col.push(heading_count("Offline", off.len()));
        for member in off {
            col = col.push(row_of(member, false));
        }
        container(scrollable(col))
            .width(240)
            .height(Length::Fill)
            .style(|_| panel(theme::SURFACE_CARD))
            .into()
    }
}

/// Uma pessoa da tela de Amigos: o círculo (verde se online), o nome em destaque se for um
/// amigo online, o `@usuário` embaixo e as ações à direita.
/// Um pedido de amizade na coluna: os botões na frente do nome.
fn friend_row<'a>(r: &'a Relationship, actions: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    let online = r.relation == Relation::Friend && r.online;
    let ring = if online { theme::ONLINE } else { iced::Color::TRANSPARENT };
    let name = r.user.display_name.as_str();
    let name = if online {
        one_line(name.to_owned(), name, 16.0, bold(), None)
    } else {
        one_line(name.to_owned(), name, 16.0, Font::DEFAULT, Some(theme::MUTED))
    };
    let user = one_line(
        format!("@{}", r.user.username),
        &r.user.username,
        11.0,
        Font::DEFAULT,
        Some(theme::MUTED),
    );
    let line = row![
        avatar(&r.user.display_name, ring),
        column![name, user].width(Length::Fill),
        actions.into()
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);
    container(line).padding([4, 8]).into()
}

/// Um texto numa linha só, do tamanho do espaço que sobrar: sem espaço, termina em "..." e
/// mostra `full` na dica do mouse.
fn one_line<'a>(
    shown: String,
    full: impl text::IntoFragment<'a>,
    size: f32,
    font: Font,
    color: Option<iced::Color>,
) -> Element<'a, Msg> {
    let height = (size * 1.3).ceil();
    let full = full.into_fragment();
    responsive(move |room| {
        let (label, cut) = ellipsize(&shown, room.width, |s| text_width(s, size, font));
        let mut label = text(label).size(size).font(font).wrapping(text::Wrapping::None);
        if let Some(color) = color {
            label = label.color(color);
        }
        if cut { tip(label, full.clone(), tooltip::Position::Bottom) } else { label.into() }
    })
    .height(height)
    .into()
}

/// A largura de verdade de um texto numa linha, como o iced desenha.
fn text_width(content: &str, size: f32, font: Font) -> f32 {
    use iced::advanced::text::{self as core_text, Paragraph as _};
    type Paragraph = <iced::Renderer as core_text::Renderer>::Paragraph;
    Paragraph::with_text(core_text::Text {
        content,
        bounds: iced::Size::INFINITE,
        size: size.into(),
        line_height: core_text::LineHeight::default(),
        font,
        align_x: core_text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: core_text::Shaping::default(),
        wrapping: core_text::Wrapping::None,
    })
    .min_width()
}

/// A coluna começa depois da barra de servidores (72) e da linha (1).
const SIDE_LEFT: f32 = 73.0;
/// A largura de sempre da coluna, o mínimo do arrasto.
const SIDE_MIN: f32 = 240.0;

/// A faixa da chamada privada: a altura (65% da janela até ser arrastada), a mínima (o que os
/// blocos e os controles pedem) e a máxima (sobra lugar para as mensagens e o campo).
fn call_band(dragged: Option<f32>, window: f32) -> (f32, f32, f32) {
    const MIN: f32 = 320.0;
    let max = (window - 200.0).max(MIN);
    (dragged.unwrap_or(window * 0.65).clamp(MIN, max), MIN, max)
}

/// Os blocos de `count` pessoas na faixa da chamada, em 16:10 e em grade (2 por linha até 4, 3
/// até 9...): quantos por linha e o tamanho de cada um. A altura é o que sobra da faixa (`band`)
/// depois do título, dos controles e dos espaços, sem a linha passar da largura (`width`). Fica
/// entre 60 e 320 px de altura.
// Contagens pequenas (pessoas numa chamada): nada a perder nas conversões.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
fn tile_size(band: f32, width: f32, count: usize) -> (usize, f32, f32) {
    let count = count.max(1);
    let cols = (count as f32).sqrt().ceil() as usize;
    let rows = count.div_ceil(cols);
    let by_width = (width - 8.0 * (cols - 1) as f32) / cols as f32 / 1.6;
    let by_band = (band - 170.0 - 8.0 * (rows - 1) as f32) / rows as f32;
    let height = by_band.min(by_width).clamp(60.0, 320.0);
    (cols, height * 1.6, height)
}

/// Uma pessoa na faixa da chamada. `here`: já entrou (na chamada privada, o outro ainda não
/// atendeu).
struct Seat {
    name: String,
    identity: String,
    me: bool,
    here: bool,
    /// "Ausente há 5 min", se está.
    away: Option<String>,
}

/// Entre `SIDE_MIN` e 35% da janela.
fn side_clamp(width: f32, window: f32) -> f32 {
    width.clamp(SIDE_MIN, (window * 0.35).max(SIDE_MIN))
}

/// O maior começo de `name` que, com "...", cabe em `room` (pela medida `width`). Diz se cortou.
fn ellipsize(name: &str, room: f32, width: impl Fn(&str) -> f32) -> (String, bool) {
    if width(name) <= room {
        return (name.to_owned(), false);
    }
    let chars: Vec<char> = name.chars().collect();
    let cut = |n: usize| format!("{}...", chars[..n].iter().collect::<String>().trim_end());
    // Busca binária: o maior n que ainda cabe.
    let (mut low, mut high) = (0, chars.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        if width(&cut(mid)) <= room {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    (cut(low), true)
}

/// Uma pessoa na lista de um canal de voz.
struct VoiceRow {
    name: String,
    speaking: bool,
    muted: bool,
    deafened: bool,
    /// Outra pessoa na sua chamada, pela identidade: dá para mudar o volume dela.
    remote: Option<String>,
    /// Outra pessoa num canal em que você não está: o botão direito abre o menu dela.
    member: Option<UserId>,
    /// Está compartilhando a tela: o que o "AO VIVO" faz (nada, no seu).
    screen: Option<Option<Msg>>,
    /// Está com a câmera ligada.
    camera: bool,
    /// "Ausente há 5 min", se está.
    away: Option<String>,
}

pub fn bold() -> Font {
    Font { weight: Weight::Bold, ..Font::DEFAULT }
}

/// Um aviso (ponto ou número) no canto de cima, à direita, de um botão da barra.
fn corner<'a>(item: impl Into<Element<'a, Msg>>, mark: Element<'a, Msg>) -> Element<'a, Msg> {
    let mark = container(mark)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Right)
        .align_y(iced::alignment::Vertical::Top);
    Stack::with_children([item.into(), mark.into()]).into()
}

fn red_dot<'a>() -> Element<'a, Msg> {
    container(space())
        .width(12)
        .height(12)
        .style(|_| container::Style {
            background: Some(theme::DANGER.into()),
            border: Border { color: theme::SURFACE_DARK, width: 2.0, radius: 6.0.into() },
            ..container::Style::default()
        })
        .into()
}

/// O número em vermelho: pedidos recebidos ou mensagens não lidas.
fn count_badge<'a>(count: usize) -> Element<'a, Msg> {
    container(text(count.to_string()).size(11).font(bold()))
        .padding([1, 7])
        .style(|_| container::Style {
            background: Some(theme::DANGER_FILL.into()),
            text_color: Some(iced::Color::WHITE),
            border: Border { radius: 9.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

/// O cabeçalho de uma seção: em negrito, 13px e atenuado, sem caixa alta.
fn heading<'a>(label: impl text::IntoFragment<'a>) -> Element<'a, Msg> {
    container(text(label).size(13).font(bold()).color(theme::MUTED))
        .padding(iced::Padding { top: 12.0, ..iced::Padding::ZERO })
        .into()
}

/// O cabeçalho com uma contagem: o nome da seção e, à direita, o número atenuado.
fn heading_count<'a>(label: &'a str, count: usize) -> Element<'a, Msg> {
    let line = row![
        text(label).size(13).font(bold()).color(theme::MUTED).width(Length::Fill),
        text(count.to_string()).size(13).color(theme::MUTED),
    ]
    .align_y(iced::Alignment::Center);
    container(line).padding(iced::Padding { top: 12.0, ..iced::Padding::ZERO }).into()
}

/// Os prazos de timeout do menu de um membro.
const TIMEOUTS: [(&str, TimeoutDuration); 4] = [
    ("5 minutos", TimeoutDuration::FiveMinutes),
    ("1 hora", TimeoutDuration::OneHour),
    ("1 dia", TimeoutDuration::OneDay),
    ("1 semana", TimeoutDuration::OneWeek),
];

const MENU_WIDTH: f32 = 220.0;

/// Um menu do botão direito: abre no cursor, mas sem sair da janela (`height` é a altura
/// estimada do conteúdo).
fn menu_at<'a>(
    at: Point,
    height: f32,
    content: impl Fn() -> Element<'a, Msg> + 'a,
) -> Element<'a, Msg> {
    responsive(move |area| {
        let card = container(content()).padding(8).width(MENU_WIDTH).style(|_| float_style());
        let x = at.x.min(area.width - MENU_WIDTH).max(0.0);
        let y = at.y.min(area.height - height).max(0.0);
        pin(opaque(card)).x(x).y(y).into()
    })
    .into()
}

/// "Ligar" no menu de uma pessoa, em verde claro.
const PHONE: &[u8] = include_bytes!("../assets/phone.svg");
const PHONE_BADGE: &[u8] = include_bytes!("../assets/phone-badge.svg");
const HANGUP: &[u8] = include_bytes!("../assets/hangup.svg");
const MIC: &[u8] = include_bytes!("../assets/mic.svg");
const POINTER: &[u8] = include_bytes!("../assets/pointer.svg");
const KEYBOARD: &[u8] = include_bytes!("../assets/keyboard.svg");
const SCREEN: &[u8] = include_bytes!("../assets/screen.svg");
const SCREEN_OFF: &[u8] = include_bytes!("../assets/screen-off.svg");
const CAMERA: &[u8] = include_bytes!("../assets/camera.svg");
const CAMERA_OFF: &[u8] = include_bytes!("../assets/camera-off.svg");
const SOUNDBOARD: &[u8] = include_bytes!("../assets/soundboard.svg");
const FULLSCREEN: &[u8] = include_bytes!("../assets/fullscreen.svg");
const FULLSCREEN_EXIT: &[u8] = include_bytes!("../assets/fullscreen-exit.svg");
const MUG: &[u8] = include_bytes!("../assets/mug.svg");
const MIC_OFF: &[u8] = include_bytes!("../assets/mic-off.svg");
const HEADSET: &[u8] = include_bytes!("../assets/headset.svg");
const HEADSET_OFF: &[u8] = include_bytes!("../assets/headset-off.svg");
const DOOR: &[u8] = include_bytes!("../assets/door.svg");
const GEAR: &[u8] = include_bytes!("../assets/gear.svg");
const MAIL: &[u8] = include_bytes!("../assets/mail.svg");
const CHAT: &[u8] = include_bytes!("../assets/chat.svg");
const X_SQUARE: &[u8] = include_bytes!("../assets/x-square.svg");
const CLOCK: &[u8] = include_bytes!("../assets/clock.svg");
const FLASH: &[u8] = include_bytes!("../assets/flash.svg");
const CROWN: &[u8] = include_bytes!("../assets/crown.svg");
const BOOT: &[u8] = include_bytes!("../assets/boot.svg");
const PERSON_PLUS: &[u8] = include_bytes!("../assets/person-plus.svg");
const X: &[u8] = include_bytes!("../assets/x.svg");

/// Um ícone dos `assets`, tingido de `color`. Os de duas cores (o fundo quadrado) vão sem tinta.
fn icon<'a>(bytes: &'static [u8], side: f32, color: Option<iced::Color>) -> svg::Svg<'a> {
    svg(svg::Handle::from_memory(bytes))
        .width(side)
        .height(side)
        .style(move |_, _| svg::Style { color })
}

/// O contador de tempo de uma chamada.
fn time_text<'a>(time: String) -> iced::widget::Text<'a> {
    text(time).size(12).color(theme::MUTED).wrapping(text::Wrapping::None)
}

/// Microfone e som: ícone branco no cinza, ou cortado no vermelho quando desligado. O que cada
/// um faz é o mesmo de sempre; só o desenho mostra o estado.
fn voice_toggles<'a>(c: VoiceControls, side: f32) -> [Element<'a, Msg>; 2] {
    let toggle = |glyph, off: bool, msg, tip| {
        bar_tip(
            button(center(icon(glyph, side * 0.5, Some(iced::Color::WHITE))))
                .width(side)
                .height(side)
                .padding(0)
                .on_press(msg)
                .style(if off { theme::danger_button } else { theme::secondary_button }),
            tip,
        )
    };
    let muted = c.mic_shown_muted();
    [
        toggle(
            if muted { MIC_OFF } else { MIC },
            muted,
            Msg::ToggleMute,
            if muted { "Ativar microfone" } else { "Silenciar" },
        ),
        toggle(
            if c.deafened { HEADSET_OFF } else { HEADSET },
            c.deafened,
            Msg::ToggleDeaf,
            if c.deafened { "Ativar som" } else { "Desativar som" },
        ),
    ]
}

/// Ficar ausente ("volto logo") ou, ausente (destacado), voltar. Desligado até a voz conectar.
fn away_button<'a>(away: bool, enabled: bool, side: f32) -> Element<'a, Msg> {
    bar_tip(
        button(center(icon(MUG, side * 0.5, Some(iced::Color::WHITE))))
            .width(side)
            .height(side)
            .padding(0)
            .on_press_maybe(enabled.then_some(Msg::ToggleAway))
            .style(if away { theme::success_button } else { theme::secondary_button }),
        if away { "Voltar" } else { "Volto logo: fecha o microfone e avisa os outros" },
    )
}

/// A caneca e "Ausente há 5 min", embaixo do nome no bloco da chamada.
fn away_line<'a>(label: String) -> Element<'a, Msg> {
    row![icon(MUG, 14.0, Some(theme::AWAY)), text(label).size(12).color(theme::AWAY)]
        .spacing(4)
        .align_y(iced::Alignment::Center)
        .into()
}

/// O telefone deitado, vermelho: desligar a chamada ou sair do canal de voz.
fn hang_up<'a>(msg: Msg, tip: &'a str, side: f32) -> Element<'a, Msg> {
    bar_tip(
        button(center(icon(HANGUP, side * 0.55, Some(iced::Color::WHITE))))
            .width(side * 1.25)
            .height(side)
            .padding(0)
            .on_press(msg)
            .style(theme::danger_button),
        tip,
    )
}

/// Compartilhar a tela (verde), ou, no ar (vermelho), o menu de opções da transmissão.
/// Desligado até a voz conectar.
fn share_button<'a>(sharing: bool, enabled: bool, side: f32) -> Element<'a, Msg> {
    let msg = if sharing { Msg::ShareMenu } else { Msg::SharePicker(true) };
    bar_tip(
        button(center(icon(SCREEN, side * 0.5, Some(iced::Color::WHITE))))
            .width(side)
            .height(side)
            .padding(0)
            .on_press_maybe(enabled.then_some(msg))
            .style(if sharing { theme::danger_button } else { theme::success_button }),
        if sharing { "Opções da transmissão" } else { "Compartilhar a tela" },
    )
}

/// Ligar a câmera, ou, ligada (destacada), desligar. Desligado até a voz conectar.
fn camera_button<'a>(on: bool, enabled: bool, side: f32) -> Element<'a, Msg> {
    bar_tip(
        button(center(icon(
            if on { CAMERA } else { CAMERA_OFF },
            side * 0.5,
            Some(iced::Color::WHITE),
        )))
        .width(side)
        .height(side)
        .padding(0)
        .on_press_maybe(enabled.then_some(Msg::ToggleCamera))
        .style(if on { theme::success_button } else { theme::secondary_button }),
        if on { "Desligar a câmera" } else { "Ligar a câmera" },
    )
}

/// Pedir o controle da tela assistida, desistir do pedido ou largar o controle.
fn control_button<'a>(ask: Ask, side: f32) -> Element<'a, Msg> {
    let (style, tip): (fn(&iced::Theme, button::Status) -> button::Style, _) = match ask {
        Ask::Unavailable => (
            theme::secondary_button,
            "Para dar o controle, a pessoa precisa compartilhar a tela inteira",
        ),
        Ask::Request => (theme::secondary_button, "Pedir controle"),
        Ask::Cancel => (theme::success_button, "Cancelar o pedido de controle"),
        Ask::Release => (theme::danger_button, "Parar de controlar"),
    };
    bar_tip(
        button(center(icon(POINTER, side * 0.5, Some(iced::Color::WHITE))))
            .width(side)
            .height(side)
            .padding(0)
            .on_press_maybe((ask != Ask::Unavailable).then_some(Msg::ToggleControl))
            .style(style),
        tip,
    )
}

/// Um botão quadrado só com o ícone, com a dica ao lado.
fn round_button<'a>(
    glyph: &'static [u8],
    label: &'a str,
    msg: Msg,
    style: fn(&iced::Theme, button::Status) -> button::Style,
    side: f32,
) -> Element<'a, Msg> {
    bar_tip(
        button(center(icon(glyph, side * 0.5, Some(iced::Color::WHITE))))
            .width(side)
            .height(side)
            .padding(0)
            .on_press(msg)
            .style(style),
        label,
    )
}

/// O selo "AO VIVO" de quem compartilha a tela. Com `watch`, é o botão de assistir; o seu é só
/// o aviso.
fn live<'a>(watch: Option<Msg>) -> Element<'a, Msg> {
    let label = text("AO VIVO").size(11).font(bold()).color(iced::Color::WHITE);
    match watch {
        Some(msg) => tip(
            button(label).padding([1, 6]).on_press(msg).style(theme::danger_button),
            "Assistir à tela",
            tooltip::Position::Top,
        ),
        None => container(label)
            .padding([1, 6])
            .style(|_| container::Style {
                background: Some(theme::DANGER_FILL.into()),
                border: Border { radius: 4.0.into(), ..Border::default() },
                ..container::Style::default()
            })
            .into(),
    }
}

/// O diálogo de compartilhar: as abas Telas e Janelas, cada fonte com a miniatura do que vai
/// aparecer, e, nas janelas, a opção de levar o som junto. Clicar numa já compartilha.
fn share_dialog<'a>(picker: &'a SharePicker) -> Element<'a, Msg> {
    const COLS: usize = 3;
    let tab = |label, windows: bool| {
        let selected = picker.windows == windows;
        button(text(label).size(14).font(bold()))
            .padding([6, 16])
            .on_press(Msg::ShareTab(windows))
            .style(move |t, st| row_button(t, st, selected))
    };
    let tabs = row![tab("Telas", false), tab("Janelas", true)].spacing(6);
    let card = |s: &'a screen::Source| -> Element<'a, Msg> {
        let thumb: Element<'a, Msg> = match picker.thumbs.get(&s.id) {
            Some(handle) => iced::widget::image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(iced::ContentFit::Contain)
                .into(),
            None => center(icon(SCREEN, 32.0, Some(theme::MUTED))).into(),
        };
        let preview = container(thumb).width(Length::Fill).height(96).style(|_| container::Style {
            border: Border { radius: 6.0.into(), ..Border::default() },
            ..panel(iced::Color::BLACK)
        });
        button(
            column![preview, one_line(s.title.clone(), &s.title, 13.0, Font::DEFAULT, None)]
                .spacing(6),
        )
        .width(Length::FillPortion(1))
        .padding(8)
        .on_press(Msg::Share(s.clone()))
        .style(|t, st| row_button(t, st, false))
        .into()
    };
    let shown: Vec<&screen::Source> =
        picker.sources.iter().filter(|s| s.window == picker.windows).collect();
    let body: Element<'_, Msg> = if !picker.loaded {
        container(text("Procurando telas e janelas...").size(13).color(theme::MUTED))
            .padding(14)
            .into()
    } else if shown.is_empty() {
        let none = if picker.windows { "Nenhuma janela aberta." } else { "Nenhuma tela." };
        container(text(none).size(13).color(theme::MUTED)).padding(14).into()
    } else {
        let mut grid = Column::new().spacing(8).padding(8);
        for line in shown.chunks(COLS) {
            let mut cards: Vec<Element<'_, Msg>> = line.iter().map(|s| card(s)).collect();
            // A última linha completa com vazios, para os cartões não esticarem.
            cards.extend((line.len()..COLS).map(|_| space().width(Length::FillPortion(1)).into()));
            grid = grid.push(iced::widget::Row::with_children(cards).spacing(8));
        }
        scrollable(grid).into()
    };
    let mut bottom = row![
        text("Qualidade").size(13),
        pick_list(screen::QUALITIES, Some(picker.quality), Msg::ShareQuality).text_size(13),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    if picker.windows {
        bottom = bottom.push(
            checkbox(picker.audio)
                .label("Compartilhar também o som da janela")
                .on_toggle(Msg::ShareAudio),
        );
    }
    bottom = bottom.push(space().width(Length::Fill)).push(
        button("Cancelar")
            .padding([6, 14])
            .on_press(Msg::SharePicker(false))
            .style(theme::secondary_button),
    );
    dialog_card(
        720,
        600,
        column![
            text("Compartilhar a tela").size(20).font(bold()),
            text("Escolha uma tela inteira ou uma janela. Quem está na chamada pode assistir.")
                .size(13)
                .color(theme::MUTED),
            tabs,
            container(body).width(Length::Fill).height(Length::Fill).style(|_| section_style()),
            bottom,
        ]
        .spacing(12),
    )
}

/// A qualidade da transmissão no ar: escolher uma recomeça a transmissão nela. As que passam
/// da fonte (`source`, quando medida) ficam desligadas: dariam a mesma imagem.
fn quality_dialog<'a>(now: screen::Quality, source: Option<(u32, u32)>) -> Element<'a, Msg> {
    let mut list = Column::new().spacing(4);
    for quality in screen::QUALITIES {
        let selected = quality == now;
        let above = source.is_some_and(|s| quality.capped(s) != quality);
        list = list.push(
            button(text(quality.to_string()).size(14))
                .width(Length::Fill)
                .padding([8, 12])
                .on_press_maybe((!above).then_some(Msg::Restream(quality)))
                .style(move |t, st| row_button(t, st, selected)),
        );
    }
    let hint = match source {
        Some((w, h)) => format!(
            "A fonte é {w}x{h}: as qualidades acima dela ficam desligadas. Mais alta pesa mais na rede de todos."
        ),
        None => {
            "A resolução nunca passa a da tela. Mais alta pesa mais na rede de todos.".to_owned()
        }
    };
    dialog_card(
        360,
        500,
        column![
            text("Qualidade da transmissão").size(20).font(bold()),
            text(hint).size(13).color(theme::MUTED),
            scrollable(list).height(Length::Fill),
            row![
                space().width(Length::Fill),
                button("Cancelar")
                    .padding([6, 14])
                    .on_press(Msg::QualityDialog(false))
                    .style(theme::secondary_button),
            ],
        ]
        .spacing(12),
    )
}

/// O controle de volume de 0% a 200% do menu de uma pessoa, pela chave no mapa de volumes.
fn volume_slider<'a>(key: String, volume: u16) -> Element<'a, Msg> {
    row![
        slider(0..=voice::VOLUME_MAX, volume, move |v| Msg::Volume(key.clone(), v))
            .step(5u16)
            .on_release(Msg::VolumeSaved),
        text!("{volume}%").size(12).width(40),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

/// Item de menu com ícone. `color` pinta o texto (vermelho no que é perigoso).
fn menu_entry<'a>(
    glyph: svg::Svg<'a>,
    label: &'a str,
    msg: Msg,
    color: Option<iced::Color>,
) -> Element<'a, Msg> {
    let label = text(label).size(13);
    let label = match color {
        Some(c) => label.color(c),
        None => label,
    };
    button(row![glyph, label].spacing(8).align_y(iced::Alignment::Center))
        .width(Length::Fill)
        .padding([4, 8])
        .on_press(msg)
        .style(button::text)
        .into()
}

/// "Ligar" (sem ele, se já estão em chamada) e "Enviar mensagem", no menu de um amigo.
fn person_items<'a>(user: UserId, can_call: bool) -> Element<'a, Msg> {
    let mut col = Column::new().spacing(2);
    if can_call {
        col = col.push(menu_entry(
            icon(PHONE_BADGE, 16.0, None),
            "Ligar",
            Msg::CallUser(user),
            Some(theme::CALL),
        ));
    }
    col.push(menu_entry(
        icon(MAIL, 16.0, Some(iced::Color::WHITE)),
        "Enviar mensagem",
        Msg::MessageUser(user),
        None,
    ))
    .into()
}

/// "Assistir à transmissão", com o monitor, no menu de quem compartilha a tela.
fn watch_entry<'a>(msg: Msg) -> Element<'a, Msg> {
    menu_entry(icon(SCREEN, 16.0, Some(iced::Color::WHITE)), "Assistir à transmissão", msg, None)
}

/// "Flashbang...", no menu de uma pessoa, só para o administrador do Call.
fn flash_entry<'a>(user: UserId) -> Element<'a, Msg> {
    menu_entry(icon(FLASH, 16.0, Some(iced::Color::WHITE)), "Flashbang...", Msg::Flash(user), None)
}

fn menu_item(label: &str, msg: Msg, danger: bool) -> Element<'_, Msg> {
    let label = text(label).size(13);
    let label = if danger { label.style(text::danger) } else { label };
    button(label).width(Length::Fill).padding([4, 8]).on_press(msg).style(button::text).into()
}

/// O que um convite gerado aceita e até quando, numa linha.
/// A ordem do histórico de convites: primeiro os que ainda valem, do que vence antes ao último;
/// depois os outros, do que venceu por último ao mais antigo. A mesma do servidor.
fn sort_invites(list: &mut [Invite], now: chrono::DateTime<chrono::Utc>) {
    list.sort_by_key(|i| {
        let active = i.active(now);
        let at = i.expires_at.timestamp_millis();
        (!active, if active { at } else { -at })
    });
}

/// A coluna de vencimento do histórico.
fn expiry_label(invite: &Invite, now: chrono::DateTime<chrono::Utc>) -> String {
    let at = until_label(invite.expires_at);
    if invite.revoked {
        format!("Revogado em {at}")
    } else if invite.expires_at <= now {
        format!("Venceu em {at}")
    } else {
        format!("Vence em {at}")
    }
}

/// A coluna de usos restantes do histórico.
fn remaining_label(invite: &Invite) -> String {
    match invite.remaining() {
        None => "Sem limite".to_owned(),
        Some(0) => "Esgotado".to_owned(),
        Some(1) => "1 uso".to_owned(),
        Some(n) => format!("{n} usos"),
    }
}

fn invite_summary(invite: &Invite) -> String {
    let until = until_label(invite.expires_at);
    match invite.max_uses {
        Some(1) => format!("Uso único · vale até {until}"),
        Some(n) => format!("{} de {n} entradas · vale até {until}", invite.uses),
        None if invite.uses == 1 => format!("1 entrada, sem limite · vale até {until}"),
        None => format!("{} entradas, sem limite · vale até {until}", invite.uses),
    }
}

/// O fim de um timeout, na hora local: só a hora se for hoje, com o dia se não.
fn until_label(until: chrono::DateTime<chrono::Utc>) -> String {
    let local = until.with_timezone(&chrono::Local);
    let format = if local.date_naive() == chrono::Local::now().date_naive() {
        "%H:%M"
    } else {
        "%d/%m %H:%M"
    };
    local.format(format).to_string()
}

/// Uma tabela do diálogo de restrições: o cabeçalho (`title` e as duas colunas) numa faixa e as
/// linhas embaixo, numa moldura.
fn restriction_table<'a>(title: &'a str, rows: Vec<Element<'a, Msg>>) -> Element<'a, Msg> {
    let column = |label| text(label).size(12).font(bold()).color(theme::MUTED).width(90);
    let header = container(
        row![
            text(title).size(12).font(bold()).color(theme::MUTED).width(Length::Fill),
            column("NÃO ESCREVE"),
            column("NÃO MODIFICA"),
        ]
        .padding([6, 12]),
    )
    .width(Length::Fill)
    .style(|_| container::Style {
        border: Border::default().rounded(iced::border::top(8)),
        ..panel(theme::SURFACE_HIGH)
    });
    container(column![header, Column::with_children(rows).spacing(2).padding([4, 0])])
        .width(Length::Fill)
        .style(|_| container::Style {
            border: Border { color: theme::SURFACE_HIGH, width: 1.0, radius: 8.0.into() },
            ..container::Style::default()
        })
        .into()
}

/// O nome de um botão da barra de servidores: numa caixa da cor da barra, em branco e negrito.
fn bar_tip<'a>(content: impl Into<Element<'a, Msg>>, label: &'a str) -> Element<'a, Msg> {
    tip(content, label, tooltip::Position::Right)
}

/// A dica do mouse: pequena, num fundo próprio com borda, a uns pixels do botão.
fn tip<'a>(
    content: impl Into<Element<'a, Msg>>,
    label: impl text::IntoFragment<'a>,
    position: tooltip::Position,
) -> Element<'a, Msg> {
    let label = text(label).size(13).font(bold()).color(iced::Color::WHITE);
    tooltip(content, container(label).padding([4, 8]), position)
        .gap(6)
        .style(|_| container::Style {
            border: Border { radius: 4.0.into(), width: 1.0, color: theme::DIVIDER },
            shadow: shadow(8.0),
            ..panel(theme::TOOLTIP)
        })
        .into()
}

/// Botão com ícone e texto branco, como os do diálogo da chamada.
fn labeled<'a>(
    glyph: &'static [u8],
    label: &'a str,
    msg: Msg,
    style: fn(&iced::Theme, button::Status) -> button::Style,
) -> Element<'a, Msg> {
    button(
        row![icon(glyph, 16.0, Some(iced::Color::WHITE)), text(label).size(13)]
            .spacing(8)
            .align_y(iced::Alignment::Center),
    )
    .padding([6, 14])
    .on_press(msg)
    .style(style)
    .into()
}

/// O ícone de quem está sem som ou mudo, com a palavra na dica. Sem som já fecha o microfone:
/// aparece só ele.
fn quiet_icon<'a>(muted: bool, deafened: bool) -> Option<Element<'a, Msg>> {
    let (glyph, label) = match (muted, deafened) {
        (_, true) => (HEADSET_OFF, "Sem som"),
        (true, false) => (MIC_OFF, "Mudo"),
        (false, false) => return None,
    };
    Some(tip(icon(glyph, 14.0, Some(theme::MUTED)), label, tooltip::Position::Top))
}

/// Uma pessoa no canal de voz: a bolinha no lugar da foto, com o
/// anel verde enquanto fala, e o nome, em cinza e com o ícone quando mudo ou sem som.
fn voice_member<'a>(row: &VoiceRow) -> Element<'a, Msg> {
    let speaking = row.speaking;
    let dot = container(space()).width(18).height(18).style(move |_| container::Style {
        background: Some(theme::SURFACE_HIGH.into()),
        border: Border {
            color: if speaking { theme::ONLINE } else { iced::Color::TRANSPARENT },
            width: 2.0,
            radius: 9.0.into(),
        },
        ..container::Style::default()
    });
    // Ausente diz mais que o mudo, que vem junto.
    let quiet = if row.away.is_some() { None } else { quiet_icon(row.muted, row.deafened) };
    let faded = quiet.is_some() || row.away.is_some();
    let color = faded.then_some(theme::MUTED);
    let name = one_line(row.name.clone(), row.name.clone(), 14.0, Font::DEFAULT, color);
    let mut line = row![dot, name].push(quiet).spacing(7).align_y(iced::Alignment::Center);
    if let Some(away) = &row.away {
        line =
            line.push(tip(away_line("Ausente".to_owned()), away.clone(), tooltip::Position::Top));
    }
    if row.camera {
        line = line.push(tip(
            icon(CAMERA, 14.0, Some(theme::MUTED)),
            "Câmera ligada",
            tooltip::Position::Top,
        ));
    }
    if let Some(watch) = &row.screen {
        line = line.push(live(watch.clone()));
    }
    container(line).padding(iced::Padding::ZERO.left(24).top(2).bottom(2)).into()
}

fn panel(color: iced::Color) -> container::Style {
    container::Style { background: Some(color.into()), ..container::Style::default() }
}

pub fn card_style() -> container::Style {
    container::Style {
        background: Some(theme::SURFACE_CARD.into()),
        border: Border { color: theme::SURFACE_HIGH, width: 1.0, radius: 12.0.into() },
        shadow: shadow(24.0),
        ..container::Style::default()
    }
}

fn shadow(blur: f32) -> iced::Shadow {
    iced::Shadow {
        color: iced::Color { a: 0.45, ..iced::Color::BLACK },
        offset: iced::Vector::new(0.0, 8.0),
        blur_radius: blur,
    }
}

/// Menus do botão direito: mais escuros que tudo atrás deles.
fn float_style() -> container::Style {
    container::Style {
        background: Some(theme::SURFACE_FLOAT.into()),
        border: Border { color: theme::SURFACE_HIGH, width: 1.0, radius: 8.0.into() },
        shadow: shadow(16.0),
        ..container::Style::default()
    }
}

/// Um bloco dentro de um diálogo (ex.: os interruptores da moderação).
fn section_style() -> container::Style {
    container::Style {
        background: Some(theme::SURFACE_DARK.into()),
        border: Border { radius: 8.0.into(), ..Border::default() },
        ..container::Style::default()
    }
}

fn dropdown(theme: &iced::Theme, status: pick_list::Status) -> pick_list::Style {
    let hovered = !matches!(status, pick_list::Status::Active);
    pick_list::Style {
        background: theme::SURFACE_DARK.into(),
        border: Border {
            color: if hovered { theme.palette().primary } else { theme::SURFACE_HIGH },
            width: 1.0,
            radius: 6.0.into(),
        },
        ..pick_list::default(theme, status)
    }
}

fn dropdown_menu(theme: &iced::Theme) -> iced::overlay::menu::Style {
    iced::overlay::menu::Style {
        background: theme::SURFACE_FLOAT.into(),
        border: Border { color: theme::SURFACE_HIGH, width: 1.0, radius: 6.0.into() },
        selected_background: theme::SURFACE_HIGH.into(),
        shadow: shadow(16.0),
        ..iced::overlay::menu::default(theme)
    }
}

/// Uma linha clicável de uma lista: realça ao passar o mouse e, escolhida, ganha a borda da cor
/// principal.
fn row_button(theme: &iced::Theme, status: button::Status, selected: bool) -> button::Style {
    let primary = theme.palette().primary;
    let background = match (selected, status) {
        (true, _) => Some(iced::Color { a: 0.25, ..primary }.into()),
        (false, button::Status::Hovered | button::Status::Pressed) => {
            Some(theme::SURFACE_HIGH.into())
        }
        _ => None,
    };
    button::Style {
        background,
        text_color: theme.palette().text,
        border: Border {
            color: if selected { primary } else { iced::Color::TRANSPARENT },
            width: 1.0,
            radius: 8.0.into(),
        },
        ..button::Style::default()
    }
}

/// O círculo com as iniciais de alguém; `ring` em volta (verde quando online).
fn avatar<'a>(name: &str, ring: iced::Color) -> Element<'a, Msg> {
    avatar_sized(name, ring, 28.0)
}

/// O avatar com o lado `side` (o texto cresce junto), como os grandes da página da chamada.
fn avatar_sized<'a>(name: &str, ring: iced::Color, side: f32) -> Element<'a, Msg> {
    container(text(initials(name)).size(side * 0.4).font(bold()))
        .center(side)
        .style(move |_| container::Style {
            background: Some(theme::SURFACE_HIGH.into()),
            border: Border {
                color: ring,
                width: (side / 14.0).max(2.0),
                radius: (side / 2.0).into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// Um selo pequeno, como "dono" ou "moderador".
fn pill<'a>(label: &'a str) -> Element<'a, Msg> {
    container(text(label).size(11).color(theme::MUTED))
        .padding([1, 7])
        .style(|_| container::Style {
            background: Some(theme::SURFACE_HIGH.into()),
            border: Border { radius: 9.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

/// Uma pessoa numa lista de diálogo: o círculo, o nome, o selo e, à direita, uma ação.
fn person<'a>(
    name: &str,
    badge: Option<&'a str>,
    action: Option<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    let mut line = row![avatar(name, iced::Color::TRANSPARENT), text(name.to_owned()).size(14)]
        .spacing(10)
        .align_y(iced::Alignment::Center);
    if let Some(label) = badge {
        line = line.push(pill(label));
    }
    line = line.push(space().width(Length::Fill));
    if let Some(action) = action {
        line = line.push(action);
    }
    line.into()
}

/// A caixa de busca por nome das listas de membros.
fn search_box(value: &str) -> Element<'_, Msg> {
    text_input("Buscar pelo nome", value)
        .on_input(Msg::MemberFilter)
        .padding([8, 12])
        .style(field_style)
        .into()
}

/// As caixas de texto dos diálogos: escuras, com a borda da cor principal quando em foco.
fn field_style(theme: &iced::Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: theme::SURFACE_DARK.into(),
        border: Border {
            color: match status {
                text_input::Status::Focused { .. } => theme.palette().primary,
                _ => theme::SURFACE_HIGH,
            },
            width: 1.0,
            radius: 6.0.into(),
        },
        ..text_input::default(theme, status)
    }
}

/// As linhas de uma lista de membros, rolando, num bloco; sem ninguém, o porquê.
fn member_rows(any: bool, rows: Vec<Element<'_, Msg>>) -> Element<'_, Msg> {
    let body: Element<'_, Msg> = if rows.is_empty() {
        let why =
            if any { "Ninguém com esse nome." } else { "Ninguém além do dono no servidor." };
        container(text(why).size(13).color(theme::MUTED)).padding(14).into()
    } else {
        scrollable(Column::with_children(rows).spacing(2).padding(6)).into()
    };
    container(body).width(Length::Fill).height(Length::Fill).style(|_| section_style()).into()
}

/// "Fulano está ligando", com Atender e Recusar, no estilo dos outros diálogos.
/// Alguém ofereceu o controle do computador dele.
fn offered_dialog(host: &remote::Person) -> Element<'_, Msg> {
    let name = host.name.as_str();
    container(
        column![
            text!("{name} oferece para controlar a tela").size(18).font(bold()),
            text!("Se você aceitar, o seu mouse e o seu teclado passam a mexer no computador de {name}. A tela abre sozinha, se ainda não estiver aberta.")
                .size(14),
            answer_buttons("Recusar", Msg::AnswerOffer(false), "Aceitar", Msg::AnswerOffer(true)),
        ]
        .spacing(12),
    )
    .padding(24)
    .width(440)
    .style(|_| card_style())
    .into()
}

/// Não em vermelho e sim em verde, à direita.
fn answer_buttons<'a>(no: &'a str, on_no: Msg, yes: &'a str, on_yes: Msg) -> Element<'a, Msg> {
    row![
        space().width(Length::Fill),
        button(no).padding([6, 14]).on_press(on_no).style(theme::danger_button),
        button(yes).padding([6, 14]).on_press(on_yes).style(theme::success_button),
    ]
    .spacing(8)
    .into()
}

/// Alguém quer controlar o seu computador ou, com `offering`, você vai oferecer. Diz com todas as
/// letras o que isso deixa fazer.
fn control_dialog(guest: &remote::Person, admin: bool, offering: bool) -> Element<'_, Msg> {
    let name = guest.name.as_str();
    let title = match offering {
        true => format!("Oferecer o controle do seu computador a {name}?"),
        false => format!("{name} quer controlar o seu computador"),
    };
    let answers = match offering {
        true => answer_buttons(
            "Cancelar",
            Msg::ConfirmOffer(false),
            "Oferecer",
            Msg::ConfirmOffer(true),
        ),
        false => answer_buttons(
            "Recusar",
            Msg::AnswerControl(guest.id, false),
            "Permitir",
            Msg::AnswerControl(guest.id, true),
        ),
    };
    container(
        column![
            text(title).size(18).font(bold()),
            text!(
                "{name} vai poder abrir, apagar e mudar qualquer coisa, como se estivesse aí. Só \
                 permita se você conhece a pessoa e combinou isso com ela."
            )
            .size(14),
            text!(
                "Para parar, use o botão da faixa que aparece no alto da tela ou {}.",
                remote::CUT_KEYS
            )
            .size(13)
            .color(theme::MUTED),
            checkbox(admin)
                .label("Incluir programas de administrador")
                .on_toggle(Msg::ControlAdmin),
            text(
                "Sem isso, janelas como a do Gerenciador de Tarefas não respondem; dá para liberar \
                 depois, pela faixa. O Windows pede a sua confirmação, que vale só para este \
                 controle, e os avisos de permissão dele continuam só com você."
            )
            .size(13)
            .color(theme::MUTED),
            answers,
        ]
        .spacing(12),
    )
    .padding(24)
    .width(440)
    .style(|_| card_style())
    .into()
}

fn incoming_call(call: &DmCall) -> Element<'_, Msg> {
    let name = call.peer.display_name.as_str();
    container(
        column![
            avatar_sized(name, theme::ONLINE, 64.0),
            text!("{name} está ligando").size(18).font(bold()),
            text!("@{}", call.peer.username).size(13).color(theme::MUTED),
            row![
                labeled(PHONE, "Atender", Msg::AcceptCall, theme::success_button),
                labeled(HANGUP, "Recusar", Msg::DeclineCall, theme::danger_button),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .width(Length::Fill)
        .align_x(iced::Alignment::Center),
    )
    .padding(24)
    .width(320)
    .style(|_| card_style())
    .into()
}

/// Decodifica o toque fora da thread da tela. Com `source` (escolhido agora), copia para a pasta
/// do app; sem ele, lê a cópia já salva.
fn load_ringtone(name: String, source: Option<std::path::PathBuf>) -> Task<Msg> {
    let job = {
        let name = name.clone();
        move || -> Result<Arc<Clip>, String> {
            let saved = settings::ringtone_path(&name).ok_or("formato de arquivo não aceito")?;
            let path = source.as_deref().unwrap_or(&saved);
            let clip = ringtone::decode(path)?;
            if source.is_some() {
                for ext in ringtone::EXTENSIONS {
                    let _ = std::fs::remove_file(saved.with_extension(ext));
                }
                if let Some(dir) = saved.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                std::fs::copy(path, &saved).map_err(|e| format!("não copiei o arquivo ({e})"))?;
            }
            Ok(Arc::new(clip))
        }
    };
    Task::perform(
        async move { tokio::task::spawn_blocking(job).await.unwrap_or_else(|e| Err(e.to_string())) },
        move |res| Msg::RingtoneLoaded(name, res),
    )
}

/// Pisca o botão do Call na barra de tarefas (e a janela) até ela ganhar o foco, ou para.
/// Ao parar, a janela também deixa de ficar por cima dos outros apps ([`on_top`]).
fn attention(on: bool) -> Task<Msg> {
    use iced::window;
    let level = on.then_some(window::UserAttention::Critical);
    window::oldest().and_then(move |id| {
        let flash = window::request_user_attention(id, level);
        if on { flash } else { Task::batch([flash, window::set_level(id, window::Level::Normal)]) }
    })
}

/// A chamada recebida traz o Call (com o diálogo de atender) para cima dos outros apps, até
/// parar de tocar.
fn on_top() -> Task<Msg> {
    use iced::window;
    window::oldest().and_then(|id| {
        Task::batch([
            window::minimize(id, false),
            window::set_level(id, window::Level::AlwaysOnTop),
        ])
    })
}

/// Um diálogo do tamanho dado, com o estilo dos cartões.
fn dialog_card<'a>(
    width: u32,
    height: u32,
    content: impl Into<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    container(content).padding(24).width(width).height(height).style(|_| card_style()).into()
}

/// O aviso curto no canto de cima à direita, em verde claro. Não pega cliques.
/// Um erro: vermelho, no canto de cima. Some sozinho depois de uns segundos.
fn alert_card(message: &str) -> Element<'_, Msg> {
    container(text(message).size(14).color(iced::Color::WHITE))
        .padding([10, 16])
        .max_width(560)
        .style(|_| container::Style {
            background: Some(theme::DANGER_BG.into()),
            border: Border { radius: 8.0.into(), width: 1.0, color: theme::DANGER },
            shadow: shadow(12.0),
            ..container::Style::default()
        })
        .into()
}

/// A linha de um pixel entre as áreas da tela.
fn divider<'a>() -> Element<'a, Msg> {
    container(space()).width(Length::Fill).height(1).style(|_| panel(theme::DIVIDER)).into()
}

fn toast_card(message: &str) -> Element<'_, Msg> {
    container(text(message).size(14).font(bold()).color(theme::TOAST_TEXT))
        .padding([10, 16])
        .style(|_| container::Style {
            background: Some(theme::TOAST_BG.into()),
            border: Border { radius: 8.0.into(), ..Border::default() },
            shadow: shadow(12.0),
            ..container::Style::default()
        })
        .into()
}

/// Faz `frames` seguir a fonte `wanted` (a chave e de onde descem os quadros): a mesma segue
/// descendo; outra para a de antes e começa a nova. Cada quadro vai para a `slot` e vira um
/// `FrameReady`; quem produz guarda só o mais novo até a GPU receber este.
fn follow(frames: &mut Frames, feed: Feed, wanted: Option<(String, screen::Feed)>) -> Task<Msg> {
    let running = frames.feed.as_ref().map(|(key, _)| key.as_str());
    if running == wanted.as_ref().map(|(key, _)| key.as_str()) {
        return Task::none();
    }
    // Largar o `Handle` para a descida de antes, e a slot com o último quadro dela.
    frames.feed = None;
    frames.slot = None;
    frames.received = None;
    let Some((key, source)) = wanted else { return Task::none() };
    let tag = key.clone();
    let slot = crate::video::Slot::new();
    // Quem produz pelo `Tap` já entrega o quadro pronto (reduzido e espelhado, se for o caso).
    let screen::Feed::Tap(tap) = source;
    let stream = tap.attach(slot.clone());
    let (task, handle) =
        Task::run(stream, move |received| Msg::FrameReady(feed, tag.clone(), received)).abortable();
    frames.feed = Some((key, handle.abort_on_drop()));
    frames.slot = Some(slot);
    task
}

/// A tela de uma `slot`, desenhada pela GPU, ocupando o bloco sem distorcer.
fn screen_picture<'a>(slot: &std::sync::Arc<crate::video::Slot>) -> Element<'a, Msg> {
    screen_widget(slot, None)
}

/// A imagem de uma tela; com `control`, o mouse sobre ela vai para o computador de lá.
fn screen_widget<'a>(
    slot: &std::sync::Arc<crate::video::Slot>,
    control: Option<Control>,
) -> Element<'a, Msg> {
    iced::widget::shader(crate::video::Screen { slot: slot.clone(), control })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Acompanha o canal aberto: cria o texto das mensagens novas e solta o das que saíram.
fn sync_texts(texts: &mut HashMap<MessageId, text_editor::Content>, messages: &[Message]) {
    if messages.len() == texts.len() && messages.iter().all(|m| texts.contains_key(&m.id)) {
        return;
    }
    texts.retain(|id, _| messages.iter().any(|m| m.id == *id));
    for message in messages {
        texts
            .entry(message.id)
            .or_insert_with(|| text_editor::Content::with_text(&message.content));
    }
}

/// Só a seleção vale no texto de uma mensagem: digitar, colar ou apagar não muda nada.
fn select(content: &mut text_editor::Content, action: text_editor::Action) {
    if !action.is_edit() {
        content.perform(action);
    }
}

/// O texto de uma mensagem: parece texto comum, mas dá para selecionar e copiar.
fn message_text_style(theme: &iced::Theme, status: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: iced::Color::TRANSPARENT.into(),
        border: Border::default(),
        ..text_editor::default(theme, status)
    }
}

/// Convites criados: os ativos, para copiar ou revogar, e o histórico de 30 dias.
fn created_invites_dialog(d: &InviteDialog) -> Element<'_, Msg> {
    let mut col = column![text("Convites criados").size(20).font(bold())].spacing(14);
    if d.history.is_empty() {
        col = col.push(text("Nenhum convite nos últimos 30 dias.").size(13).color(theme::MUTED));
    }
    let now = chrono::Utc::now();
    let active: Vec<_> = d.history.iter().filter(|i| i.active(now)).collect();
    if !active.is_empty() {
        let rows = active.into_iter().map(|invite| {
            let mut info = column![text(invite.code.clone()).size(14).font(bold())].spacing(2);
            if let Some(note) = &invite.note {
                info = info.push(text(note.clone()).size(12));
            }
            row![
                info.push(text(invite_summary(invite)).size(12).color(theme::MUTED))
                    .width(Length::Fill),
                button(text("Copiar").size(12))
                    .padding([4, 10])
                    .on_press(Msg::CopyInvite(invite.code.clone()))
                    .style(theme::secondary_button),
                button(text("Revogar").size(12))
                    .padding([4, 10])
                    .on_press(Msg::RevokeInvite(invite.code.clone()))
                    .style(theme::danger_button),
            ]
            .spacing(8)
            .padding([6, 12])
            .align_y(iced::Alignment::Center)
            .into()
        });
        col = col.push(
            column![
                heading("Convites ativos"),
                container(scrollable(Column::with_children(rows)))
                    .max_height(170.0)
                    .style(|_| section_style()),
            ]
            .spacing(6),
        );
    }
    if !d.history.is_empty() {
        let cell = |value: String, width: f32, color: Option<iced::Color>| {
            container(text(value).size(12).color_maybe(color)).width(width)
        };
        let head = row![
            cell("CÓDIGO".into(), 100.0, Some(theme::MUTED)),
            cell("VENCIMENTO".into(), 150.0, Some(theme::MUTED)),
            cell("RESTAM".into(), 90.0, Some(theme::MUTED)),
            text("OBSERVAÇÃO").size(12).color(theme::MUTED),
        ]
        .padding([6, 12]);
        let rows = d.history.iter().map(|invite| {
            let on = invite.active(now);
            let faded = (!on).then_some(theme::MUTED);
            row![
                cell(invite.code.clone(), 100.0, faded),
                cell(expiry_label(invite, now), 150.0, faded),
                cell(remaining_label(invite), 90.0, faded),
                text(invite.note.clone().unwrap_or_default()).size(12).color_maybe(faded),
            ]
            .padding([4, 12])
            .into()
        });
        col = col.push(
            column![
                heading("Histórico (30 dias)"),
                container(column![
                    head,
                    scrollable(Column::with_children(rows)).height(Length::Shrink)
                ])
                .max_height(220.0)
                .style(|_| section_style()),
            ]
            .spacing(6),
        );
    }
    container(col.push(row![
        space().width(Length::Fill),
        button("Fechar").padding([6, 14]).on_press(Msg::InviteList(false)),
    ]))
    .padding(24)
    .width(620)
    .style(|_| card_style())
    .into()
}

/// O Esc, mesmo com um campo em foco: o campo só perde o foco, e o diálogo fecharia no segundo.
#[allow(
    clippy::needless_pass_by_value,
    reason = "o listen_with do iced entrega o evento por valor"
)]
fn escape_key(event: iced::Event, _: iced::event::Status, _: iced::window::Id) -> Option<Msg> {
    use iced::keyboard::{Event, Key, key::Named};
    match event {
        iced::Event::Keyboard(Event::KeyPressed { key: Key::Named(Named::Escape), .. }) => {
            Some(Msg::Escape)
        }
        _ => None,
    }
}

/// Um diálogo no meio da tela, sobre uma sombra que deixa ver o app e bloqueia os cliques nele.
fn modal(card: Element<'_, Msg>) -> Element<'_, Msg> {
    opaque(
        container(center(card))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| panel(iced::Color { a: 0.6, ..iced::Color::BLACK })),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn invite_history_puts_the_active_first_and_the_last_expired_next() {
        let now = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let invite = |code: &str, secs: i64, max_uses, uses| proto::Invite {
            code: code.into(),
            guild_id: proto::GuildId(uuid::Uuid::nil()),
            expires_at: now + chrono::TimeDelta::seconds(secs),
            max_uses,
            uses,
            note: None,
            revoked: false,
        };
        let mut list = vec![
            invite("venceu-antes", -600, None, 0),
            invite("vence-depois", 7200, None, 0),
            invite("esgotado", 3600, Some(1), 1),
            invite("venceu-agora", -60, None, 0),
            invite("vence-antes", 600, Some(5), 2),
        ];
        super::sort_invites(&mut list, now);
        let codes: Vec<_> = list.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(
            codes,
            ["vence-antes", "vence-depois", "esgotado", "venceu-agora", "venceu-antes"]
        );
        assert_eq!(super::remaining_label(&list[0]), "3 usos");
        assert_eq!(super::remaining_label(&list[2]), "Esgotado");
        assert!(super::expiry_label(&list[3], now).starts_with("Venceu em"));
    }

    #[test]
    fn the_call_band_starts_at_65_percent_and_keeps_room_for_messages() {
        assert_eq!(super::call_band(None, 1000.0), (650.0, 320.0, 800.0));
        assert_eq!(super::call_band(Some(900.0), 1000.0).0, 800.0);
        assert_eq!(super::call_band(Some(100.0), 1000.0).0, 320.0);
        // Janela baixa: o mínimo ganha.
        assert_eq!(super::call_band(None, 400.0), (320.0, 320.0, 320.0));
    }

    #[test]
    fn tiles_grow_with_the_band_up_to_a_limit() {
        assert_eq!(super::tile_size(320.0, 2000.0, 2), (2, 240.0, 150.0));
        assert_eq!(super::tile_size(400.0, 2000.0, 2), (2, 368.0, 230.0));
        assert_eq!(super::tile_size(2000.0, 2000.0, 2), (2, 512.0, 320.0));
        // Cinco pessoas: três por linha, em duas linhas que dividem a altura.
        assert_eq!(super::tile_size(500.0, 2000.0, 5), (3, 257.6, 161.0));
    }

    #[test]
    fn two_tiles_always_fit_the_width_and_keep_the_same_size() {
        // Faixa alta numa janela estreita: a largura manda, e os dois cabem lado a lado.
        let (_, w, h) = super::tile_size(700.0, 600.0, 2);
        assert!(w * 2.0 + 8.0 <= 600.0, "{w}");
        assert!((w / h - 1.6).abs() < 1e-3);
    }

    #[test]
    fn side_stays_between_the_minimum_and_35_percent() {
        assert_eq!(super::side_clamp(100.0, 1100.0), super::SIDE_MIN);
        assert_eq!(super::side_clamp(300.0, 1100.0), 300.0);
        assert_eq!(super::side_clamp(900.0, 1000.0), 350.0);
        // Numa janela estreita, o mínimo ganha dos 35%.
        assert_eq!(super::side_clamp(300.0, 600.0), super::SIDE_MIN);
    }

    #[test]
    fn text_width_measures_the_real_letters() {
        let wide = super::text_width("WWWW", 16.0, iced::Font::DEFAULT);
        let narrow = super::text_width("iiii", 16.0, iced::Font::DEFAULT);
        assert!(narrow > 0.0 && wide > narrow * 2.0, "{narrow} {wide}");
    }

    #[test]
    fn long_names_end_in_ellipsis() {
        // Cada caractere com 10 px, os "..." inclusive.
        let width = |s: &str| s.chars().count() as f32 * 10.0;
        let name = "aaaaaaaabbbbbbbbbbbbbbcccccccccc";
        assert_eq!(super::ellipsize(name, 170.0, width), ("aaaaaaaabbbbbb...".to_owned(), true));
        assert_eq!(super::ellipsize("ana", 30.0, width), ("ana".to_owned(), false));
        // Não sobra espaço antes do "...", e nem um caractere cabe: só os pontos.
        assert_eq!(super::ellipsize("ana maria", 60.0, width), ("ana...".to_owned(), true));
        assert_eq!(super::ellipsize("joão", 20.0, width), ("...".to_owned(), true));
    }

    use super::*;
    use iced::widget::text_editor::{Action, Edit};
    use proto::ChannelId;
    use uuid::Uuid;

    fn msg(n: u128) -> Message {
        Message {
            id: MessageId(Uuid::from_u128(n)),
            channel_id: ChannelId(Uuid::nil()),
            author: None,
            content: format!("mensagem {n}"),
            created_at: chrono::Utc::now(),
            edited_at: None,
            kind: Default::default(),
        }
    }

    #[test]
    fn texts_follow_the_open_channel() {
        let mut texts = HashMap::new();
        sync_texts(&mut texts, &[msg(1), msg(2)]);
        assert_eq!(texts[&msg(2).id].text(), "mensagem 2");
        // Outra página chegou e a 1 saiu (troca de canal): cria a 3 e solta a 1.
        sync_texts(&mut texts, &[msg(2), msg(3)]);
        let mut ids: Vec<_> = texts.keys().copied().collect();
        ids.sort();
        assert_eq!(ids, [msg(2).id, msg(3).id]);
        sync_texts(&mut texts, &[]);
        assert!(texts.is_empty());
    }

    #[test]
    fn message_text_can_be_selected_but_not_edited() {
        let mut content = text_editor::Content::with_text("olá mundo");
        select(&mut content, Action::Edit(Edit::Insert('x')));
        select(&mut content, Action::Edit(Edit::Delete));
        assert_eq!(content.text(), "olá mundo");
        select(&mut content, Action::SelectAll);
        assert_eq!(content.selection().as_deref(), Some("olá mundo"));
    }
}
