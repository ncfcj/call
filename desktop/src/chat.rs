//! Servidores, canais e chat: o estado, as ações e as telas. A voz fica no `voice.rs`.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};

use api_client::{ApiClient, ApiError};
use call_core::{
    AutoThreshold, CallClocks, ConnState, InputKind, InputMode, MayChange, MessageLog, ReadMarks,
    Typing, VoiceControls,
    ui::{away_label, call_time_label, initials, starts_group, typing_label},
};
use iced::{
    Border, Element, Font, Length, Point, Task,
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
    TrackId, UpdateModerationRequest, User, UserId, VoiceState,
    guild::INVITE_NOTE_MAX,
    message::{MESSAGES_PAGE_DEFAULT, MESSAGES_PAGE_MAX, message_content},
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
    taskbar, theme, tray,
    video::Control,
    voice::{self, Call, Device},
};

mod account;
mod bar;
mod board;
mod card;
mod edit;
mod images;
mod list;
mod messages;
mod music;
mod people;
mod pieces;
mod profile;
mod room;
mod share;

use account::{AccountMsg, AccountPage};
use bar::Place;
use board::{Board, BoardMsg, call_panel};
use card::{CardMsg, Cards, opens_card, peeks};
use edit::EditMsg;
use images::{ImageMsg, Images, Outgoing};
use list::{SIDE_WIDTH, nav_row, side_clamp};
use music::{Music, MusicMsg};
pub(crate) use pieces::*;
use profile::{ProfileMsg, ProfilePage, role_name};
use share::SharePicker;

/// O `ApiError` não é `Clone`, e as mensagens do iced precisam ser.
pub type Res<T> = Result<T, Arc<ApiError>>;

/// Qual página do histórico uma busca trouxe.
#[derive(Debug, Clone, Copy)]
pub enum Page {
    /// A primeira, ao abrir o canal.
    Latest,
    /// `before=`: o botão de carregar as antigas.
    Older,
    /// As mais novas de novo, depois de a conexão cair, com a última que havia: traz o que chegou, e
    /// também o que foi editado e apagado.
    Refresh(Option<MessageId>),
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
    /// O que foi escrito volta para a caixa se o envio falhar.
    Sent(Outgoing, Res<Message>),
    /// As imagens das mensagens: anexar, ver e salvar.
    Image(ImageMsg),
    /// Editar e apagar as suas mensagens.
    Edit(EditMsg),
    Joined(Res<Guild>),
    ChannelCreated(GuildId, ChannelKind, Res<Channel>),
    Left(GuildId, Res<()>),
    /// Abre ou fecha um grupo na lista; o miolo não muda.
    ToggleGuild(GuildId),
    /// Abre um canal ou a página de uma sala, sem entrar nela.
    OpenChannel(GuildId, ChannelId),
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
    /// Abre o diálogo de criar uma sala ou um canal neste grupo, ou fecha.
    NewChannel(Option<(GuildId, ChannelKind)>),
    ChannelName(String),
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
    /// "Entrar mudo": entra com o microfone já fechado.
    JoinMuted(GuildId, ChannelId),
    /// Abre (`true`) ou fecha a conversa ao lado da sala ou da chamada privada.
    SideChat(bool),
    /// A lista de membros ao lado.
    ToggleMembers,
    /// Abre ou fecha o "Ir para…" (Ctrl+K).
    Jump(bool),
    JumpText(String),
    /// Enter: vai para o primeiro da lista.
    JumpFirst,
    JumpTo(Place),
    Look(theme::Look),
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
    Music(MusicMsg),
    /// A aba Conta das Configurações.
    Account(AccountMsg),
    /// O perfil: a aba, o recorte da foto, o cartão de alguém e as fotos que descem.
    Profile(ProfileMsg),
    Card(CardMsg),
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
    /// Soltou o mouse: acaba qualquer arrasto.
    DragEnd,
    /// O tamanho da janela, para os limites da coluna e da faixa da chamada.
    WindowSize(iced::Size),
    /// Botão direito numa pessoa da chamada (pela identidade): abre o menu de volume dela.
    VolumeOpen(String),
    /// Botão direito num membro da lista: abre o menu de moderação dele.
    MemberMenu(GuildId, UserId),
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
    /// O botão de atualizar da aba Sobre; o atualizador é do `main`.
    UpdateApp,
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
    /// A janela voltou: o botão novo dela na barra de tarefas nasce sem o ponto.
    RepaintDot,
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
    /// "Sair do grupo" para o dono: escolhe o novo dono antes de sair.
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
    /// Escolhe esta tela ou janela (pelo id) e mostra a imagem dela.
    ShareChoose(u64),
    /// Escolhe a de baixo (`true`) ou a de cima.
    ShareStep(bool),
    /// O que a prévia da tela ou janela (pelo id) encontrou.
    ShareSeen(u64, screen::Seen),
    /// Transmitir com o som: o da janela ou, na tela inteira, o do computador.
    ShareAudio(bool),
    /// Transmite a tela ou janela escolhida.
    Share,
    /// Resposta de compartilhar, na chamada `session`.
    Shared(u64, Result<screen::Share, String>),
    StopShare,
    /// O que passa a ir ao ar, escolhido na faixa do controle (`None`: já fechou).
    ShareInstead(Option<screen::Source>),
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
    /// Abre a pergunta para oferecer o controle do que você transmite a alguém da chamada.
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

impl Msg {
    /// Um arquivo está sendo arrastado sobre a janela, ou deixou de estar.
    pub fn dragging(over: bool) -> Self {
        Self::Image(ImageMsg::Dragging(over))
    }

    pub fn dropped(path: std::path::PathBuf) -> Self {
        Self::Image(ImageMsg::Dropped(path))
    }
}

/// De onde vem um quadro de tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feed {
    /// A tela que você assiste.
    Watched,
    /// A prévia da sua.
    Own,
    /// A tela ou janela que você está escolhendo para transmitir.
    Peek,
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
    /// A sua foto e o "sobre".
    Profile,
    /// O tema claro ou escuro.
    Look,
}

impl Section {
    /// Na ordem em que aparecem.
    const ALL: [Self; 7] = [
        Self::Account,
        Self::Profile,
        Self::Audio,
        Self::Alerts,
        Self::Look,
        Self::Server,
        Self::About,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Account => "Conta",
            Self::Profile => "Perfil",
            Self::Audio => "Áudio",
            Self::Alerts => "Notificações",
            Self::Look => "Aparência",
            Self::Server => "Grupo",
            Self::About => "Sobre",
        }
    }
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
    DeleteTrack(GuildId, TrackId),
    DeleteMessage(ChannelId, MessageId),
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
    guild: GuildId,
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
    /// O diálogo de criar sala ou canal está aberto, para este grupo.
    channel: Option<(GuildId, ChannelKind)>,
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
    /// A mensagem sua que você está mudando.
    editing: Option<edit::Editing>,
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
    music: Music,
    account: AccountPage,
    profile: ProfilePage,
    /// O cartão de perfil aberto e o mini perfil.
    cards: Cards,
    /// O último som de entrada ou saída de cada pessoa.
    chime_throttle: chime::Throttle<UserId>,
    /// O último som de mensagem nova de cada conversa ou canal.
    message_throttle: chime::Throttle<ChannelId>,
    typing: Typing,
    selected_guild: Option<GuildId>,
    selected_channel: Option<ChannelId>,
    /// Os grupos abertos na lista.
    open_guilds: HashSet<GuildId>,
    /// A conversa ao lado da sala, depois de a pessoa abrir ou fechar.
    side_chat: Option<bool>,
    members_open: bool,
    /// Onde começam as mensagens novas da conversa aberta: a última lida quando ela abriu, ou
    /// quando a janela perdeu o foco.
    new_from: Option<(ChannelId, Option<MessageId>)>,
    /// O "Ir para…" aberto, com o que foi digitado.
    jump: Option<String>,
    look: theme::Look,
    conn: ConnState,
    ws: Option<UnboundedSender<ClientEvent>>,
    message_ttl_days: Option<u32>,
    /// Você é o administrador do Call, segundo o servidor.
    admin: bool,
    notice: Option<(String, Instant)>,
    /// Aviso curto e bom (ex.: convite copiado), no canto de cima à direita, até o instante.
    toast: Option<(String, Instant)>,
    draft: String,
    images: Images,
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
    /// A prévia da janela de escolher o que transmitir.
    peek_frames: Frames,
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
        crate::photos::clear();
        crate::photos::learn([&me]);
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
            editing: None,
            marks: ReadMarks::restore(saved.read.clone(), BTreeMap::new()),
            focused: true,
            // Diferente de tudo: a primeira conta acerta o que uma sessão anterior deixou.
            taskbar: usize::MAX,
            alerts: saved.alerts,
            my_sounds: MySounds::default(),
            sound_cache: HashMap::new(),
            sound_busy: None,
            board: Board::default(),
            music: Music::default(),
            account: AccountPage::default(),
            profile: ProfilePage::default(),
            cards: Cards::default(),
            chime_throttle: chime::Throttle::default(),
            message_throttle: chime::Throttle::default(),
            typing: Typing::default(),
            selected_guild: None,
            selected_channel: None,
            open_guilds: HashSet::new(),
            side_chat: None,
            members_open: false,
            new_from: None,
            jump: None,
            look: saved.look,
            conn: ConnState::Connecting,
            ws: None,
            message_ttl_days: None,
            admin: false,
            notice: None,
            toast: None,
            draft: String::new(),
            images: Images::default(),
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
            side_width: SIDE_WIDTH,
            window: iced::Size::new(1100.0, 720.0),
            resizing_side: false,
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
            peek_frames: Frames::default(),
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
        profile::learn_photos(&msg);
        let task = self.handle(msg);
        self.check_editing();
        // Quem você assistia parou (ou você saiu da voz): a tela cheia acaba junto.
        let windowed = self.set_fullscreen(self.fullscreen);
        let feeds = self.follow_screens();
        let task = Task::batch([task, self.sync_read(), windowed, feeds]);
        self.sync_video_volume();
        if let Some(call) = &mut self.call {
            call.sync_bar();
        }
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
                // tem como ser reconhecida (nem marca o ícone dele). E os membros: é deles que vem o
                // seu cargo, que decide se o grupo mostra o "+" de convidar.
                let mut tasks: Vec<_> = self
                    .guilds
                    .iter()
                    .skip(1)
                    .flat_map(|g| [self.load_channels(g.id), self.load_members(g.id)])
                    .collect();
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
            Msg::Image(msg) => return self.on_image(msg),
            Msg::Edit(msg) => return self.on_edit(msg),
            Msg::Sent(sent, Ok(message)) => {
                self.images.sent(&sent);
                if let Some(log) = self.logs.get_mut(&message.channel_id) {
                    log.merge([message]);
                }
            }
            Msg::Sent(sent, Err(err)) => {
                self.images.failed(&sent, self.selected_channel);
                if self.draft.is_empty() {
                    self.draft = sent.text;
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
                self.forms.channel = None;
                if kind == ChannelKind::Text {
                    return self.open_channel(guild, id);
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
                return self.load_reads();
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
            Msg::RepaintDot => return taskbar::set_dot(self.taskbar),
            Msg::Focus(focused) => {
                self.focused = focused;
                // O que chegar enquanto você está em outra janela aparece como novo na volta.
                if !focused && let Some(channel) = self.selected_channel {
                    self.new_from = Some((channel, self.marks.last_read(channel)));
                }
                if focused && self.taskbar > 0 {
                    // O Windows cria o botão pouco depois de mostrar a janela.
                    let created = tokio::time::sleep(Duration::from_millis(500));
                    return Task::perform(created, |()| Msg::RepaintDot);
                }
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
                self.images.detach();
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
                self.volume_open = None;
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
                self.volume_open = None;
                return self.call(
                    move |api| async move { api.cancel_friend_request(user).await },
                    move |res| Msg::FriendRemoved(user, res),
                );
            }
            Msg::FriendRemoved(user, Ok(())) => self.friends.retain(|r| r.user.id != user),
            Msg::ToggleGuild(guild) => {
                if self.open_guilds.remove(&guild) {
                    return Task::none();
                }
                self.open_guilds.insert(guild);
                // Os nomes de quem está nas salas vêm da lista de membros.
                if !self.members.contains_key(&guild) {
                    return self.load_members(guild);
                }
            }
            Msg::OpenChannel(guild, channel) => return self.open_channel(guild, channel),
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
            Msg::NewChannel(what) => {
                self.forms.channel = what;
                self.forms.channel_name.clear();
                if what.is_some() {
                    return iced::widget::operation::focus(list::CHANNEL_FIELD);
                }
            }
            Msg::CreateChannel => {
                let name = self.forms.channel_name.trim().to_owned();
                let Some((guild, kind)) = self.forms.channel else { return Task::none() };
                if name.is_empty() {
                    return Task::none();
                }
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
                self.guild_menu = None;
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
            Msg::JoinMuted(guild, channel) => {
                self.controls.muted = true;
                return self.handle(Msg::JoinVoice(guild, channel));
            }
            Msg::SideChat(open) => {
                self.side_chat = Some(open);
                // Um painel por vez ao lado.
                self.members_open = false;
            }
            Msg::ToggleMembers => self.members_open = !self.members_open,
            Msg::Jump(open) => {
                // Com o teclado no computador de outra pessoa, o Ctrl+K é dela.
                let typing =
                    self.call.as_ref().and_then(Call::guest).is_some_and(|guest| guest.typing());
                self.jump = (open && !typing).then(String::new);
                if self.jump.is_some() {
                    let _ = self.handle(Msg::CloseMenu);
                    return iced::widget::operation::focus(bar::JUMP_FIELD);
                }
            }
            Msg::JumpText(value) => self.jump = Some(value),
            Msg::JumpFirst => {
                let place = self.jump.as_deref().and_then(|query| self.first_match(query));
                if let Some(place) = place {
                    return self.handle(Msg::JumpTo(place));
                }
            }
            Msg::JumpTo(place) => {
                self.jump = None;
                let windowed = self.set_fullscreen(false);
                let open = match place {
                    Place::Channel(guild, channel) => self.open_channel(guild, channel),
                    Place::Person(user) => self.handle(Msg::MessageUser(user)),
                };
                return Task::batch([windowed, open]);
            }
            Msg::Look(look) => {
                self.look = look;
                theme::set_look(look);
                self.save_settings();
            }
            Msg::JoinVoice(guild, channel) => {
                let end = self.end_dm_call();
                let open = self.open_channel(guild, channel);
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
                        let uplink = Task::batch([uplink, self.sync_music()]);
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
                    voice::Event::Change(change) => return self.change_share(change),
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
                let now = self.call.as_ref().and_then(Call::share);
                self.share_picker = Some(SharePicker::opening(
                    now.map(|s| (&s.source, s.audio, s.quality.raised(s.source_size))),
                ));
                let list = Task::perform(
                    async {
                        tokio::task::spawn_blocking(screen::sources).await.unwrap_or_default()
                    },
                    Msg::ShareSources,
                );
                // O Enter daqui não pode enviar a mensagem que estava sendo escrita.
                let quiet = iced::advanced::widget::operate(
                    iced::advanced::widget::operation::focusable::unfocus(),
                );
                return Task::batch([list, quiet]);
            }
            Msg::SharePicker(false) => self.share_picker = None,
            Msg::ShareSources(list) => {
                if let Some(picker) = &mut self.share_picker {
                    return picker.list(list);
                }
            }
            Msg::ShareThumb(id, thumb) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.thumb(id, thumb);
                }
            }
            Msg::ShareChoose(id) => {
                if let Some(picker) = &mut self.share_picker {
                    return picker.choose(id);
                }
            }
            Msg::ShareStep(down) => {
                if let Some(picker) = &mut self.share_picker {
                    return picker.step(down);
                }
            }
            Msg::ShareSeen(id, seen) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.saw(id, seen);
                }
            }
            Msg::ShareAudio(on) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.set_audio(on);
                }
            }
            Msg::ShareQuality(quality) => {
                if let Some(picker) = &mut self.share_picker {
                    picker.set_quality(quality);
                }
            }
            Msg::Share => {
                let ready = self.share_picker.as_ref().and_then(SharePicker::ready);
                if let Some((source, audio, quality)) = ready {
                    self.share_picker = None;
                    return self.start_share(source, audio, quality);
                }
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
            Msg::ShareInstead(source) => {
                let Some(now) = self.call.as_ref().and_then(Call::share) else {
                    return Task::none();
                };
                let Some(source) = source else {
                    self.notify("O que você escolheu para transmitir já fechou.");
                    return Task::none();
                };
                if source.target() != now.source.target() {
                    let (audio, quality) = (now.audio, now.quality.raised(now.source_size));
                    return self.start_share(source, audio, quality);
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
                let share = call.share().filter(|_| allow);
                let share = share.map(screen::Share::on_air);
                let Some(person) = call.control.answered(guest, share.is_some()) else {
                    return Task::none();
                };
                let Some(on_air) = share else {
                    room.refuse_control(guest);
                    return attention(false);
                };
                let session = call.session;
                let grant = remote::Grant { guest, name: person.name, on_air, admin };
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
                    let open = self.open_channel(guild, channel);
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
                    Feed::Peek => Some(&mut self.peek_frames),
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
                self.volume_open = None;
                self.cards.close();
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
                self.account.close_edit();
                self.profile.close_edit();
                self.cards.close();
                if let Some(section) = section {
                    self.section = section;
                    self.audio_dialog = Some(voice::devices());
                    if let (Section::Server, Some(guild)) = (section, self.selected_guild) {
                        return self.load_board(guild);
                    }
                    if section == Section::Account {
                        return self.on_account(AccountMsg::Load);
                    }
                    if section == Section::Profile {
                        return self.load_my_profile();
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
            Msg::Music(msg) => return self.on_music(msg),
            Msg::Account(msg) => return self.on_account(msg),
            Msg::Profile(msg) => return self.on_profile(msg),
            Msg::Card(msg) => return self.on_card(msg),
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
                self.cards.moved();
                if self.resizing_side {
                    self.side_width = side_clamp(at.x, self.window.width);
                }
            }
            Msg::ResizeSide => self.resizing_side = true,
            Msg::GoToVoice => {
                if let Some((guild, channel)) =
                    self.call.as_ref().and_then(|c| Some((c.guild?, c.channel)))
                {
                    return self.open_channel(guild, channel);
                }
                if let Some(peer) = self.dm_call.as_ref().map(|c| c.peer.id) {
                    let _ = self.update(Msg::OpenFriends);
                    return self.update(Msg::OpenDm(peer));
                }
            }
            Msg::DragEnd => self.resizing_side = false,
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
                self.volume_open = None;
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
            Msg::MemberMenu(guild, user) => {
                self.volume_open = None;
                self.channel_menu = None;
                self.member_menu =
                    Some(MemberMenu { guild, user, at: self.cursor, step: MenuStep::Actions });
            }
            Msg::MenuStep(step) => {
                if let Some(menu) = &mut self.member_menu {
                    menu.step = step;
                } else if let Some((identity, at)) = self.volume_open.take() {
                    // No menu de alguém da chamada, o passo seguinte abre no lugar dele.
                    let guild = self.call.as_ref().and_then(|c| c.guild);
                    self.member_menu = guild
                        .zip(identity.parse().ok().map(UserId))
                        .map(|(guild, user)| MemberMenu { guild, user, at, step });
                }
            }
            Msg::CloseMenu => {
                self.cards.close();
                self.share_menu = None;
                self.shortcut_menu = None;
                self.guild_menu = None;
                self.volume_open = None;
                self.member_menu = None;
                self.channel_menu = None;
                self.friend_menu = None;
                self.board.panel = None;
                self.music.panel = None;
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
            Msg::Done | Msg::Logout | Msg::News | Msg::UpdateApp => {}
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
        let lists = guild.map_or_else(Task::none, |guild| {
            Task::batch([self.load_board(guild), self.load_music(guild)])
        });
        Task::batch([leave, join, lists])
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

    /// O que o ícone ao lado do relógio mostra. O número segue o da barra de tarefas.
    pub fn tray_status(&self) -> tray::Status {
        tray::Status { user: Some(self.me.username.clone()), unread: self.taskbar }
    }

    /// Esconde a janela, saindo antes da tela cheia: ela volta no tamanho normal.
    pub fn hide(&mut self) -> Task<Msg> {
        self.set_fullscreen(false).chain(tray::hide())
    }

    /// Sai da chamada, se estiver numa. Também chamado pelo `main` no logout.
    pub fn leave_voice(&mut self) -> Task<Msg> {
        let Some(call) = self.call.take() else { return Task::none() };
        self.controls.away = false;
        self.volume_open = None;
        self.board.panel = None;
        self.music.panel = None;
        let music = self.sync_music();
        self.control_offer = None;
        self.control_admin = false;
        self.pending_watch = None;
        self.watched_frames = Frames::default();
        self.prune_call_clocks();
        self.send_voice_state();
        Task::batch([music, Task::perform(call.close(), |()| Msg::Done)])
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

    /// Abre um canal, ou a página de uma sala, no miolo.
    fn open_channel(&mut self, guild: GuildId, channel: ChannelId) -> Task<Msg> {
        self.forms.adding = false;
        self.friends_open = false;
        self.member_menu = None;
        let members = if self.selected_guild == Some(guild) {
            Task::none()
        } else {
            self.load_members(guild)
        };
        self.selected_guild = Some(guild);
        self.open_guilds.insert(guild);
        Task::batch([members, self.select_channel(channel)])
    }

    /// O que você pediu na faixa do controle remoto, sem abrir o app.
    fn change_share(&mut self, change: remote::Change) -> Task<Msg> {
        match change {
            remote::Change::Stop => self.handle(Msg::StopShare),
            remote::Change::Quality(quality) => self.handle(Msg::Restream(quality)),
            remote::Change::Source(target) => Task::perform(
                async move {
                    let find = move || screen::sources().into_iter().find(|s| s.target() == target);
                    tokio::task::spawn_blocking(find).await.unwrap_or_default()
                },
                Msg::ShareInstead,
            ),
        }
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
        let Some(link) = call.nexus_room().and_then(|room| room.screen_link(audio)) else {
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
        let peek = self.share_picker.as_ref().and_then(SharePicker::feed);
        Task::batch([
            follow(&mut self.watched_frames, Feed::Watched, watched),
            follow(&mut self.own_frames, Feed::Own, own),
            follow(&mut self.peek_frames, Feed::Peek, peek),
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
            on_screen: self.focused
                && !self.fullscreen
                && self.selected_channel == Some(channel)
                && self.chat_visible(channel),
            deafened: self.controls.deafened,
            busy: self.me.status == proto::profile::Status::Busy,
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
            look: self.look,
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
        } else if self.jump.is_some() {
            Msg::Jump(false)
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
        } else if self.profile.cropping() {
            Msg::Profile(ProfileMsg::CancelCrop)
        } else if self.audio_dialog.is_some() {
            Msg::Settings(None)
        } else if self.restrictions.is_some() {
            Msg::CloseRestrictions
        } else if self.forms.channel.is_some() {
            Msg::NewChannel(None)
        } else if self.forms.adding {
            Msg::Dialog(false)
        } else if self.images.viewing() {
            Msg::Image(ImageMsg::Close)
        } else if self.editing.is_some() && !self.fullscreen {
            Msg::Edit(EditMsg::Cancel)
        } else if self.fullscreen && self.board.panel.is_none() && self.music.panel.is_none() {
            Msg::FullScreen(false)
        } else {
            Msg::CloseMenu
        };
        self.handle(close)
    }

    /// Algum diálogo está por cima da conversa.
    fn dialog_open(&self) -> bool {
        self.dm_call.as_ref().is_some_and(|c| c.ringing_me() && !c.mine)
            || self.control_request().is_some()
            || self.control_offered().is_some()
            || self.control_offer.is_some()
            || self.jump.is_some()
            || self.quality_open
            || self.share_picker.is_some()
            || self.confirm.is_some()
            || self.forms.friend_open
            || self.invite.is_some()
            || self.moderation_open.is_some()
            || self.transfer.is_some()
            || self.audio_dialog.is_some()
            || self.restrictions.is_some()
            || self.forms.channel.is_some()
            || self.forms.adding
            || self.images.viewing()
    }

    /// A janela de escolher o que transmitir está por cima de tudo: o teclado é dela.
    fn choosing_screen(&self) -> bool {
        self.share_picker.is_some()
            && self.jump.is_none()
            && self.control_request().is_none()
            && self.control_offered().is_none()
            && !self.dm_call.as_ref().is_some_and(|c| c.ringing_me() && !c.mine)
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
            false => iced::event::listen_with(shortcut_key),
        };
        let share = match self.choosing_screen() {
            true => iced::event::listen_with(share_key),
            false => iced::Subscription::none(),
        };
        let photos = iced::Subscription::run(crate::photos::wanted)
            .map(|()| Msg::Profile(ProfileMsg::PhotosWanted));
        iced::Subscription::batch([call, held, capture, meter, escape, share, photos])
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
        let missed = self.logs.iter().map(|(&channel, log)| self.refresh(channel, log));
        // Quem entrou nos servidores enquanto a conexão estava caída.
        let members = self.members.keys().map(|&guild| self.load_members(guild));
        // A presença dos amigos e os pedidos que chegaram com a conexão caída.
        let friends = [self.load_friends(), self.load_dms()].into_iter();
        let tasks: Vec<_> = missed.chain(members).chain(friends).collect();
        Task::batch([Task::batch(tasks), self.reload_boards(), self.reload_music()])
    }

    fn apply(&mut self, event: ServerEvent) -> Task<Msg> {
        match event {
            ServerEvent::Hello { message_ttl_days, admin, .. } => {
                self.message_ttl_days = message_ttl_days;
                self.admin = admin;
            }
            // A foto nova já foi aprendida no `learn_photos`.
            ServerEvent::UserUpdate(user) => self.update_user(&user),
            // A imagem desce antes: o clarão e ela aparecem sem espera no meio.
            ServerEvent::Flashbang { id } => {
                return self
                    .call(move |api| async move { api.flashbang(id).await }, Msg::FlashFetched);
            }
            ServerEvent::SoundPlay { guild_id, channel_id, sound_id, user_id } => {
                return self.sound_played(guild_id, channel_id, sound_id, user_id);
            }
            ServerEvent::GuildSoundsUpdate { guild_id } => return self.board_changed(guild_id),
            ServerEvent::MusicUpdate { guild_id, room } => {
                return self.player_changed(guild_id, room);
            }
            ServerEvent::GuildMusicUpdate { guild_id } => return self.library_changed(guild_id),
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
            ServerEvent::Subscribed { guild_id, online, voice, music } => {
                self.online.insert(guild_id, online.into_iter().collect());
                let mut tasks: Vec<_> =
                    voice.iter().map(|state| self.ensure_member(guild_id, state.user_id)).collect();
                tasks.push(self.prefetch_sounds(&voice));
                tasks.push(self.players_listed(guild_id, music));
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
            ServerEvent::MessageUpdate(message) => self.message_edited(message),
            ServerEvent::MessageDelete { channel_id, message_id } => {
                return self.message_deleted(channel_id, message_id);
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
                    self.notify(format!("O grupo {name} foi excluído pelo dono."));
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
                        self.notify(format!("Você foi removido do grupo {name}."));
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
            Some(Confirm::DeleteTrack(guild, track)) => self.delete_track(guild, track),
            Some(Confirm::DeleteMessage(channel, message)) => self.delete_message(channel, message),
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
        self.forget_music(guild);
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

    fn load_reads(&mut self) -> Task<Msg> {
        self.marks.before_sync();
        self.call(|api| async move { api.reads().await }, Msg::Reads)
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
            self.focused && self.friends_open == dm && self.chat_visible(*c)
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

    /// A conversa do canal aberto está à vista? Na sala e na chamada privada, ela fica ao lado e
    /// pode estar fechada.
    fn chat_visible(&self, channel: ChannelId) -> bool {
        let is_room = self
            .channels
            .values()
            .flatten()
            .any(|c| c.id == channel && c.kind == ChannelKind::Voice);
        let private = self
            .dm_call
            .as_ref()
            .is_some_and(|c| c.channel == channel && (c.active() || c.i_called()));
        if is_room {
            !self.members_open && self.side_chat_open(false)
        } else {
            !private || self.side_chat_open(true)
        }
    }

    /// Quem gera convites: o dono e os moderadores.
    fn can_invite(&self, guild: GuildId) -> bool {
        let owner = self.guilds.iter().any(|g| g.id == guild && g.owner_id == self.me.id);
        owner || self.my_role(guild) == Role::Moderator
    }

    /// O botão de convidar no topo da sala e do canal, para quem gera convites.
    fn invite_button(&self, guild: GuildId) -> Option<Element<'_, Msg>> {
        self.can_invite(guild)
            .then(|| action(PERSON_PLUS, "Convidar", Some(Msg::OpenInvite(guild)), Tone::Ghost))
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
        self.open_guilds.insert(guild);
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
        if self.selected_channel != Some(channel) {
            self.new_from = Some((channel, self.marks.last_read(channel)));
        }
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

    /// Busca de novo as mensagens mais novas de uma conversa já carregada.
    fn refresh(&self, channel: ChannelId, log: &MessageLog) -> Task<Msg> {
        let q = MessagesQuery { limit: Some(MESSAGES_PAGE_MAX), ..Default::default() };
        self.fetch(channel, Page::Refresh(log.newest_id()), q)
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
            Page::Refresh(newest) => {
                if let Some(log) = self.logs.get_mut(&channel) {
                    log.refresh(messages, len == MESSAGES_PAGE_MAX as usize, newest);
                }
                self.renew_texts(channel);
            }
        }
        Task::none()
    }

    fn send_message(&mut self) -> Task<Msg> {
        let Some(channel) = self.selected_channel else { return Task::none() };
        if self.images.preparing() {
            self.notify("As imagens ainda estão abrindo. Tente de novo em um instante.");
            return Task::none();
        }
        if let Err(msg) = message_content(&self.draft, self.images.attached()) {
            if !self.draft.trim().is_empty() {
                self.notify(msg);
            }
            return Task::none();
        }
        let text = std::mem::take(&mut self.draft);
        let sending = self.images.take(channel, text);
        self.last_typing = None;
        // Quem responde já viu as novas.
        self.new_from = None;
        let retry = sending.clone();
        self.call(move |api| images::send(api, sending), move |res| Msg::Sent(retry.clone(), res))
    }

    // --- Tela -------------------------------------------------------------------------------

    /// O pedido de controle para responder agora.
    fn control_request(&self) -> Option<&remote::Person> {
        self.call.as_ref()?.control.request()
    }

    /// Até onde vai o controle, com o que está no ar.
    fn control_reach(&self) -> Reach {
        match self.call.as_ref().and_then(Call::shared_target) {
            Some(remote::Target::Window(_)) => Reach::Window,
            _ => Reach::Computer(self.control_admin),
        }
    }

    /// Quem ofereceu o controle a você, para responder agora.
    fn control_offered(&self) -> Option<&remote::Person> {
        self.call.as_ref()?.control.offer()
    }

    /// `update` é o que a aba Sobre mostra do atualizador.
    /// `covered`: o `main` mostra um diálogo por cima.
    pub fn view(&self, update: UpdateStatus, covered: bool) -> Element<'_, Msg> {
        // Na tela cheia, a tela assistida ocupa tudo; os menus e diálogos continuam por cima.
        let base = match self.fullscreen.then(|| self.full_screen_view()).flatten() {
            Some(screen) => screen,
            None => self.app_view(),
        };
        // O mouse é seguido para os menus do botão direito abrirem no cursor (e para o arrasto).
        let base = mouse_area(base)
            .on_move(Msg::Cursor)
            .on_exit(Msg::Card(CardMsg::Left))
            .on_release(Msg::DragEnd);
        // Os diálogos ficam por cima do app, um sobre o outro: Configurações, a lista de
        // transferência e o "tem certeza?".
        let mut layers: Vec<Element<'_, Msg>> = vec![base.into()];
        layers.extend(self.images.viewer());
        if self.forms.adding {
            layers.push(modal(self.add_guild_dialog()));
        }
        if let Some((guild, kind)) = self.forms.channel {
            layers.push(modal(self.new_channel_dialog(guild, kind)));
        }
        if let Some(dialog) = &self.restrictions {
            layers.push(modal(self.restrictions_dialog(dialog)));
        }
        if let Some((inputs, outputs)) = &self.audio_dialog {
            layers.push(modal(self.settings_dialog(inputs, outputs, update)));
        }
        layers.extend(self.crop_layer());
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
            layers.push(modal(picker.view(self.peek_frames.shown())));
        }
        if let Some(share) = self.quality_open.then(|| self.call.as_ref()?.share()).flatten() {
            layers.push(modal(quality_dialog(share.quality, share.source_size)));
        }
        if let Some(guest) = self.control_request() {
            layers.push(modal(control_dialog(guest, self.control_reach(), false)));
        } else if let Some(host) = self.control_offered() {
            layers.push(modal(offered_dialog(host)));
        } else if let Some(guest) = self.control_offer.as_ref().filter(|_| self.call.is_some()) {
            layers.push(modal(control_dialog(guest, self.control_reach(), true)));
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
            .or_else(|| self.board_panel())
            .or_else(|| self.card_view());
        // O vídeo fica por cima de tudo na janela: some enquanto algo que não seja o painel dele abre.
        let panel = menu.is_none().then(|| self.music_panel()).flatten();
        let small = panel.is_none() && menu.is_none() && !self.fullscreen;
        let clear = !covered && layers.len() == 1 && self.jump.is_none();
        self.music.cover_video(!(clear && (panel.is_some() || small)));
        let menu = menu.or(panel);
        if layers.len() == 1
            && let Some(menu) = menu
        {
            let close = mouse_area(space().width(Length::Fill).height(Length::Fill))
                .on_press(Msg::CloseMenu)
                .on_right_press(Msg::CloseMenu);
            layers.push(opaque(close));
            layers.push(menu);
        }
        if layers.len() == 1 {
            layers.extend(self.peek_view());
        }
        if let Some(query) = &self.jump {
            layers.push(dismissible_modal(self.jump_dialog(query), Msg::Jump(false)));
        }
        // Os avisos ficam no canto de cima, à direita, por cima de tudo (até dos diálogos): o erro e,
        // embaixo dele, o verde. Abaixo da barra e do cabeçalho, para não cobrir os botões deles.
        let mut toasts = Column::new().spacing(8).align_x(iced::Alignment::End);
        if let Some((notice, _)) = &self.notice {
            toasts = toasts.push(alert_card(notice));
        }
        if let Some((message, _)) = &self.toast {
            toasts = toasts.push(toast_card(message));
        }
        let toasts = container(toasts).padding(iced::Padding::new(16.0).top(108));
        let toasts = toasts.align_right(Length::Fill);
        // Com o vídeo no painel, que os cobriria, vão para o pé da tela.
        layers.push(match self.music.panel.is_some() && self.music.watching() {
            true => toasts.align_bottom(Length::Fill).into(),
            false => toasts.align_top(Length::Fill).into(),
        });
        Stack::with_children(layers).into()
    }

    /// O app de sempre: a barra de cima, a lista e o miolo.
    fn app_view(&self) -> Element<'_, Msg> {
        let content: Element<'_, Msg> = if self.friends_open {
            self.conversations_page()
        } else if let Some(guild) = self.selected_guild {
            self.group_page(guild)
        } else {
            center(
                column![
                    text("Você ainda não está em nenhum grupo").size(20).font(theme::TITLE),
                    text("Crie o seu e chame a turma, ou entre com um convite.")
                        .color(theme::c().muted),
                    action(
                        PLUS,
                        "Criar ou entrar num grupo",
                        Some(Msg::Dialog(true)),
                        Tone::Primary,
                    ),
                ]
                .spacing(12)
                .align_x(iced::Alignment::Center),
            )
            .into()
        };
        // A borda direita da lista arrasta para os lados.
        let grip = mouse_area(container(side_line()).width(4))
            .interaction(iced::mouse::Interaction::ResizingHorizontally)
            .on_press(Msg::ResizeSide);
        let body = row![self.side_list(), grip, container(content).width(Length::Fill)]
            .height(Length::Fill);
        column![self.top_bar(), body].into()
    }

    /// O menu do botão direito numa pessoa da chamada, como o do Discord: o volume dela, de 0% a
    /// 200%, só para você, e as mesmas ações da lista de membros, com "Remover da chamada" para
    /// quem pode.
    fn volume_menu(&self) -> Option<Element<'_, Msg>> {
        let call = self.call.as_ref()?;
        let (identity, at) = self.volume_open.clone()?;
        let name = call.participants.iter().find(|p| p.identity == identity)?.name.clone();
        let user = identity.parse().ok().map(UserId);
        let remove = user.and_then(|user| {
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
        // Com a sua tela ou janela no ar, dá para oferecer o controle dela.
        let offer = call
            .participants
            .iter()
            .find(|p| p.identity == identity)
            .and_then(|p| p.id)
            .filter(|_| call.shared_target().is_some() && !call.control.hosting())
            .map(Msg::OfferControl);
        let mut entries = Vec::new();
        entries.extend(watch.map(watch_entry));
        entries.extend(offer.map(|msg| Entry::new(POINTER, "Oferecer o controle", msg)));
        entries.extend(user.map(|user| self.social_entries(call.guild, user)).unwrap_or_default());
        entries.extend(remove.map(|msg| Entry::danger(HANGUP, "Remover da chamada", msg)));
        if let Some((guild, user)) = call.guild.zip(user) {
            entries.extend(self.moderation_entries(guild, user));
        }
        entries.extend(user.filter(|_| self.admin).map(flash_entry));
        let height = 96.0
            + (MENU_ROW + 4.0) * entries.len() as f32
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
            col.extend(entries.iter().map(Entry::view)).into()
        }))
    }

    /// Os atalhos que o Windows costuma guardar para si, para mandar ao computador controlado.
    fn shortcut_menu_view(&self) -> Option<Element<'_, Msg>> {
        let at = self.shortcut_menu?;
        self.call.as_ref()?.guest()?;
        Some(menu_at(at, 78.0 + (MENU_ROW + 2.0) * Shortcut::ALL.len() as f32, move || {
            let mut col = column![
                text("Enviar atalho").font(bold()),
                text("Só valem com a tela inteira no ar.").size(12).color(theme::c().muted),
            ]
            .spacing(2);
            for shortcut in Shortcut::ALL {
                let send = Msg::SendShortcut(shortcut);
                col = col.push(menu_item(shortcut.label(), send));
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
                text(quality.clone()).size(12).color(theme::c().muted),
                menu_entry(SETTINGS, "Qualidade da transmissão", Msg::QualityDialog(true), false),
                menu_entry(SCREEN, "Mudar o que transmite", Msg::SharePicker(true), false),
                menu_entry(SCREEN_OFF, "Parar de transmitir", Msg::StopShare, true),
            ]
            .spacing(2)
            .into()
        }))
    }

    /// O que os menus de uma pessoa oferecem entre vocês dois: ligar, conversar e a amizade.
    /// `guild` é o servidor em comum; numa chamada privada, não há.
    fn social_entries(&self, guild: Option<GuildId>, user: UserId) -> Vec<Entry> {
        let member = guild.and_then(|guild| self.member(guild, user));
        social_entries(
            user,
            friends::relation_with(&self.friends, user),
            self.can_call(user),
            member
                .filter(|_| friends::can_add(&self.friends, self.me.id, user))
                .map(|m| m.user.username.as_str()),
        )
    }

    /// As ações de moderação que você pode fazer sobre `user` no servidor.
    fn moderation_entries(&self, guild: GuildId, user: UserId) -> Vec<Entry> {
        let moderate = |action| Msg::Moderate(guild, user, action);
        self.menu_items(guild, user)
            .into_iter()
            .map(|item| match item {
                Item::Kick => Entry::danger(BOOT, "Expulsar", Msg::MenuStep(MenuStep::ConfirmKick)),
                Item::Timeout => Entry::new(CLOCK, "Dar timeout", Msg::MenuStep(MenuStep::Timeout)),
                Item::ClearTimeout => {
                    Entry::new(CLOCK, "Tirar timeout", moderate(Mod::ClearTimeout))
                }
                Item::Promote => {
                    Entry::new(CROWN, "Nomear moderador", moderate(Mod::SetRole(Role::Moderator)))
                }
                Item::Demote => {
                    Entry::new(CROWN, "Destituir moderador", moderate(Mod::SetRole(Role::Member)))
                }
            })
            .collect()
    }

    /// O menu do botão direito num membro da lista: as ações de moderação que você pode fazer,
    /// a escolha do prazo do timeout ou a confirmação da expulsão.
    fn member_menu_view(&self) -> Option<Element<'_, Msg>> {
        let menu = self.member_menu.as_ref()?;
        let guild = menu.guild;
        let name = self.member(guild, menu.user)?.user.display_name.clone();
        let (user, step) = (menu.user, menu.step);
        let mut entries = Vec::new();
        if step == MenuStep::Actions {
            let watch = self.streaming(guild, user).then_some(Msg::WatchUser(guild, user));
            entries.extend(watch.map(watch_entry));
            entries.extend(self.social_entries(Some(guild), user));
            entries.extend(self.moderation_entries(guild, user));
            entries.extend(self.admin.then(|| flash_entry(user)));
        }
        let moderate = move |action| Msg::Moderate(guild, user, action);
        let rows = match step {
            MenuStep::Actions => entries.len(),
            MenuStep::Timeout => TIMEOUTS.len() + 1,
            MenuStep::ConfirmKick => 3,
        };
        Some(menu_at(menu.at, 44.0 + (MENU_ROW + 2.0) * rows as f32, move || {
            let mut col = column![text(name.clone()).font(bold())].spacing(2);
            match step {
                MenuStep::Actions => col = col.extend(entries.iter().map(Entry::view)),
                MenuStep::Timeout => {
                    col = col.push(heading("Timeout por"));
                    for (label, duration) in TIMEOUTS {
                        col = col.push(menu_item(label, moderate(Mod::Timeout(duration))));
                    }
                }
                MenuStep::ConfirmKick => {
                    col = col
                        .push(
                            text("Expulsar do grupo? Um convite novo traz de volta.")
                                .size(12)
                                .color(theme::c().muted),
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
        Some(menu_at(at, 44.0, move || menu_item("Restrições", Msg::OpenRestrictions(channel))))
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
            let label = text(label).color_maybe((!editable).then_some(theme::c().muted));
            Element::from(
                row![label.width(Length::Fill), check(send, true), check(modify, false)]
                    .padding([6, 12])
                    .align_y(iced::Alignment::Center),
            )
        };
        let roles = restriction_table(
            "Cargo",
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
            let empty = text("Ninguém além do dono.").size(12).color(theme::c().muted);
            people.push(container(empty).padding([6, 12]).into());
        }
        let people = restriction_table("Pessoa", people);
        container(
            column![
                text!("Restrições de # {name}").size(20).font(theme::TITLE),
                text("Ler continua liberado. O dono nunca é restringido.")
                    .size(12)
                    .color(theme::c().muted),
                roles,
                scroll(people).height(Length::Fill),
                row![
                    button("Salvar")
                        .on_press_maybe((!dialog.busy).then_some(Msg::SaveRestrictions))
                        .style(theme::primary_button),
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

    /// As Configurações: as seções à esquerda e a aberta à direita.
    fn settings_dialog<'a>(
        &'a self,
        inputs: &'a [Device],
        outputs: &'a [Device],
        update: UpdateStatus,
    ) -> Element<'a, Msg> {
        let open = self.selected_guild.and_then(|id| self.guilds.iter().find(|g| g.id == id));
        // Sem grupo aberto, a seção Grupo não existe.
        let (section, body): (Section, Element<'a, Msg>) = match (self.section, open) {
            (Section::Server, Some(guild)) => (Section::Server, self.server_settings(guild)),
            (Section::Audio | Section::Server, _) => {
                (Section::Audio, self.audio_settings(inputs, outputs))
            }
            (Section::Alerts, _) => (Section::Alerts, self.alerts_settings()),
            (Section::Look, _) => (Section::Look, self.look_settings()),
            (Section::Account, _) => (Section::Account, self.account_settings()),
            (Section::Profile, _) => (Section::Profile, self.profile_settings()),
            (Section::About, _) => (Section::About, about_settings(update)),
        };
        let mut nav = column![
            container(text("Configurações").size(18).font(theme::TITLE))
                .padding(iced::Padding::ZERO.left(14).bottom(12)),
        ]
        .spacing(2)
        .padding(iced::Padding::new(8.0).top(24))
        .width(200)
        .height(Length::Fill);
        for one in Section::ALL {
            if one == Section::Server && open.is_none() {
                continue;
            }
            nav = nav.push(nav_row(one.name(), one == section, Msg::Settings(Some(one))));
        }
        // Só a esquerda do cartão é arredondada, para acompanhar os cantos dele.
        let nav = container(nav).style(|_| container::Style {
            border: Border::default().rounded(iced::border::left(theme::RADIUS_BIG)),
            ..panel(theme::c().background)
        });
        let title = row![
            text(section.name()).size(18).font(theme::TITLE).width(Length::Fill),
            icon_button(X, "Fechar", Some(Msg::Settings(None)), Tone::Ghost),
        ]
        .align_y(iced::Alignment::Center);
        let page = column![title, container(body).height(Length::Fill)]
            .spacing(8)
            .padding(iced::Padding { top: 16.0, right: 16.0, bottom: 16.0, left: 24.0 });
        container(row![nav, page])
            // O mesmo tamanho em todas as seções, encolhendo numa janela menor; o conteúdo rola.
            .padding(1)
            .width(Length::Fill)
            .max_width(800)
            .height(Length::Fill)
            .max_height(580)
            .style(|_| card_style())
            .into()
    }

    /// A aba Aparência: o tema.
    fn look_settings(&self) -> Element<'_, Msg> {
        let choice = |label, hint, look| {
            let selected = self.look == look;
            button(
                column![text(label).font(bold()), text(hint).size(12).color(theme::c().muted)]
                    .spacing(2),
            )
            .width(Length::Fill)
            .padding([12, 14])
            .on_press(Msg::Look(look))
            .style(move |theme, status| choice_button(theme, status, selected))
        };
        column![
            settings_title("Tema"),
            row![
                choice("Escuro", "Grafite e brasa", theme::Look::Dark),
                choice("Claro", "Névoa e brasa", theme::Look::Light),
            ]
            .spacing(8),
        ]
        .spacing(8)
        .into()
    }

    /// A aba Notificações: os sons e as marcas de mensagem nova, e a chamada recebida.
    fn alerts_settings(&self) -> Element<'_, Msg> {
        let a = self.alerts;
        let switch = |label, hint, on: bool, set: fn(&mut Alerts, bool)| {
            let toggle = move |value| {
                let mut alerts = a;
                set(&mut alerts, value);
                Msg::Alerts(alerts)
            };
            switch_row(label, hint, on, Some(toggle))
        };
        let current = self.ringtone.as_ref().map_or("Padrão do Call", |(name, _)| name.as_str());
        let playing = self.preview.is_some();
        let ring_hint = format!(
            "{current}. Aceita mp3, wav, ogg, opus ou flac, de até {} s.",
            ringtone::MAX_SECS
        );
        let ring = row![]
            .push(
                self.ringtone
                    .is_some()
                    .then(|| small_button("Usar o padrão", Some(Msg::DefaultRingtone))),
            )
            .push(small_button(if playing { "Parar" } else { "Ouvir" }, Some(Msg::PreviewRingtone)))
            .push(small_button("Escolher arquivo", Some(Msg::PickRingtone)))
            .spacing(8);
        let key_row = |label: &'static str, key: &Option<String>, accept: bool| {
            let waiting = self.capturing_call_key == Some(accept);
            let button = if waiting { "Aperte uma tecla (Esc tira)…" } else { "Escolher tecla" };
            setting(
                label,
                key.clone().unwrap_or_else(|| "Sem atalho".to_owned()),
                small_button(button, Some(Msg::CallKeyCapture(accept))),
            )
        };
        let content = column![
            settings_title("Som de mensagem nova"),
            switch(
                "Conversas privadas",
                Some("Não toca na conversa que você está vendo, nem com o som desligado."),
                a.sound_private,
                |a, v| {
                    a.sound_private = v;
                },
            ),
            switch("Canais dos grupos", None, a.sound_servers, |a, v| {
                a.sound_servers = v;
            }),
            row![small_button("Ouvir o som", Some(Msg::PreviewMessageSound))],
            settings_title("Marca de não lida"),
            switch("Canais dos grupos", None, a.servers, |a, v| {
                a.servers = v;
            }),
            switch("Conversas privadas, na lista", None, a.friends, |a, v| {
                a.friends = v;
            }),
            switch("Conversas privadas, no ícone da barra de tarefas", None, a.taskbar, |a, v| {
                a.taskbar = v;
            },),
            settings_title("Chamadas"),
            switch(
                "Mostrar a chamada recebida por cima dos outros apps",
                None,
                a.call_on_top,
                |a, v| {
                    a.call_on_top = v;
                },
            ),
            switch(
                "Aparecer como ausente sozinho",
                Some("Depois de 10 minutos sem mexer no computador nem falar."),
                a.auto_away,
                |a, v| {
                    a.auto_away = v;
                },
            ),
            setting("Toque", ring_hint, ring),
            key_row("Tecla de atender", &self.call_keys.accept, true),
            key_row("Tecla de recusar", &self.call_keys.decline, false),
            text("As teclas valem com o Call em segundo plano, só enquanto uma chamada toca.")
                .size(12)
                .color(theme::c().muted),
            settings_title("Ao fechar a janela"),
            switch(
                "Continuar aberto ao lado do relógio",
                Some(
                    "O X só esconde a janela, e as mensagens e chamadas continuam \
                     chegando. Para fechar de vez, use o botão direito no ícone.",
                ),
                a.stay_open,
                |a, v| {
                    a.stay_open = v;
                },
            ),
        ]
        .spacing(4);
        scroll(content).width(Length::Fill).spacing(12).into()
    }

    /// A aba Grupo: o nome, os botões que abrem a transferência (o dono) e a moderação (o
    /// dono e os moderadores) e, embaixo deles, sair ou excluir.
    fn server_settings<'a>(&'a self, guild: &'a Guild) -> Element<'a, Msg> {
        let id = guild.id;
        let owner = guild.owner_id == self.me.id;
        let header = column![
            text(&guild.name).size(20).font(theme::TITLE),
            text!("Dono: {}", self.display_name(id, guild.owner_id))
                .size(12)
                .color(theme::c().muted),
        ]
        .spacing(2);
        let moderator = owner || self.my_role(id) == Role::Moderator;
        let options = row![]
            .push(moderator.then(|| small_button("Moderação", Some(Msg::OpenModeration(id)))))
            .push(
                owner.then(|| small_button("Transferir titularidade", Some(Msg::OpenTransfer(id)))),
            )
            .spacing(8);
        // Sair e, para o dono, excluir ficam no fim, com um respiro antes.
        let danger = |label, msg| {
            button(text(label).color(theme::c().danger))
                .padding([6, 12])
                .on_press(msg)
                .style(theme::ghost_button)
        };
        let leave = if owner { Msg::LeaveAsOwner(id) } else { Msg::Ask(Confirm::Leave(id)) };
        let ending = row![danger("Sair do grupo", leave)]
            .push(owner.then(|| danger("Excluir grupo", Msg::Ask(Confirm::Delete(id)))))
            .spacing(8);
        let content = column![header]
            .push(moderator.then_some(options))
            .push(self.board_settings(guild))
            .push(space().height(8))
            .push(ending)
            .spacing(12);
        scroll(content).width(Length::Fill).spacing(12).into()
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
            container(person(&member.user, badge, action)).padding([6, 10]).into()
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
                text("Moderação").size(20).font(theme::TITLE),
                text(subtitle).size(13).color(theme::c().muted),
                heading("Os moderadores podem"),
                switches,
                heading("Membros"),
                search_box(&self.member_filter),
                member_rows(any, rows.collect()),
                row![
                    space().width(Length::Fill),
                    button("Fechar")
                        .padding([8, 14])
                        .on_press(Msg::CloseModeration)
                        .style(theme::secondary_button),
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
        let invites = self.can_invite(id);
        let rows = 2 + u8::from(owner) + u8::from(invites);
        Some(menu_at(at, 44.0 + (MENU_ROW + 2.0) * f32::from(rows), move || {
            let mut col = column![text(name.clone()).font(bold())].spacing(2);
            if invites {
                col = col.push(menu_entry(PERSON_PLUS, "Convidar", Msg::OpenInvite(id), false));
            }
            col = col.push(menu_entry(
                SETTINGS,
                "Configurações do grupo",
                Msg::ServerSettings(id),
                false,
            ));
            let leave = if owner { Msg::LeaveAsOwner(id) } else { Msg::Ask(Confirm::Leave(id)) };
            col = col.push(menu_entry(DOOR, "Sair do grupo", leave, true));
            if owner {
                col = col.push(menu_entry(
                    TRASH,
                    "Excluir grupo",
                    Msg::Ask(Confirm::Delete(id)),
                    true,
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
                    text(hint).size(12).color(theme::c().muted),
                ]
                .spacing(2),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .on_press(Msg::InviteMode(single))
            .style(move |theme, status| choice_button(theme, status, selected))
        };
        let mut col = column![
            text!("Convidar para {name}").size(20).font(theme::TITLE),
            text("Gere um convite e mande o código para quem você quer chamar.")
                .size(13)
                .color(theme::c().muted),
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
                column![text(label).size(12).color(theme::c().muted), control]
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
                text("Observação (opcional)").size(12).color(theme::c().muted),
                text_input("Para quem é, ou de onde veio", &d.note)
                    .on_input(Msg::InviteNote)
                    .on_submit(Msg::CreateInvite)
                    .padding([8, 12])
                    .style(field_style),
            ]
            .spacing(6),
        );
        col = col.push(
            button(text(if d.busy { "Gerando…" } else { "Gerar convite" }).size(14))
                .padding([8, 18])
                .on_press_maybe((!d.busy).then_some(Msg::CreateInvite))
                .style(theme::primary_button),
        );
        container(col.push(row![
                button(text!("Convites criados ({})", d.history.len()))
                    .padding([8, 14])
                    .on_press(Msg::InviteList(true))
                    .style(theme::secondary_button),
                space().width(Length::Fill),
                button("Fechar")
                    .padding([8, 14])
                    .on_press(Msg::CloseInvite)
                    .style(theme::secondary_button),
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
                "Sair do grupo",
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
            button(person(&m.user, badge, None))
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
                text(title).size(20).font(theme::TITLE),
                text(hint).size(13).color(theme::c().muted),
                search_box(&self.member_filter),
                member_rows(any, rows.collect()),
                row![
                    space().width(Length::Fill),
                    button("Cancelar")
                        .padding([8, 14])
                        .on_press(Msg::CloseTransfer)
                        .style(theme::secondary_button),
                    button(action)
                        .padding([8, 14])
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
                        "{who} vira dono, e você sai do grupo. Para voltar, só com um convite."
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
            Confirm::DeleteTrack(guild, track) => {
                let (title, body) = self.delete_track_text(guild, track);
                (title, body, "Apagar")
            }
            Confirm::DeleteMessage(..) => (
                "Apagar a mensagem?".to_owned(),
                "Ela some para todos. Não dá para desfazer.".to_owned(),
                "Apagar",
            ),
        };
        container(
            column![
                text(title).size(18).font(theme::TITLE),
                text(body).size(13).color(theme::c().muted),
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
            column![text(label).color(theme::c().muted), control].spacing(6)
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
                switch_row(
                    "Ajustar automaticamente pelo ruído de fundo",
                    None,
                    mode.auto,
                    Some(Msg::Auto),
                ),
                text!("Sensibilidade: {} dB", mode.threshold_db).size(13),
                self.mic_meter(),
                slider(-100..=0, mode.threshold_db, Msg::Threshold).on_release(Msg::ThresholdSaved),
                text("Só passa o som acima da barra. Fale e veja o medidor ficar verde; o teclado e o ruído devem ficar abaixo.")
                    .size(12)
                    .color(theme::c().muted),
            ]
            .spacing(6)
            .into(),
            InputKind::PushToTalk => row![
                text(match &self.ptt {
                    Some(ptt) => format!("Tecla: {}", ptt.label),
                    None => "Escolha uma tecla: até lá, o microfone fica fechado.".to_owned(),
                })
                .width(Length::Fill),
                button(if self.capturing_key { "Aperte uma tecla…" } else { "Escolher tecla" })
                    .on_press(Msg::PttCapture)
                    .style(theme::secondary_button),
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
            .color(theme::c().muted),
        );
        let in_call = self.call.is_some();
        let test = row![
            button(if self.mic_test.is_some() { "Parar o teste" } else { "Testar microfone" })
                .on_press_maybe((!in_call).then_some(Msg::MicTest))
                .style(theme::secondary_button),
            text(if in_call {
                "Na chamada, o medidor mostra o microfone ao vivo; o teste é fora dela."
            } else if self.mic_test.is_some() {
                "Fale: você se ouve na saída como os outros ouviriam, já com o limiar."
            } else {
                "Use fone, para o som da saída não voltar no microfone."
            })
            .size(12)
            .color(theme::c().muted),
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
            option("Volume da música", self.music_volume()),
            option("Teste", test.into()),
        ]
        .spacing(24)
        // Um pouco mais estreito que a aba, com um respiro antes da barra de rolagem.
        .max_width(600);
        // A barra de rolagem fica ao lado dos campos, não por cima deles.
        scroll(content).spacing(12).into()
    }

    /// Os seus sons de entrada e saída: o que os outros ouvem quando você entra ou sai de uma
    /// sala, em qualquer grupo.
    fn sounds_settings(&self) -> Element<'_, Msg> {
        let line = |label: &'static str, kind: SoundKind| {
            let mine = self.my_sounds.get(kind);
            let custom = mine.is_some();
            let current = if self.sound_busy == Some(kind) {
                "enviando…"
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
                    .on_press_maybe(self.sound_busy.is_none().then_some(Msg::PickSound(kind)))
                    .style(theme::secondary_button),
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
            text("Os outros ouvem quando você entra ou sai de uma sala, em qualquer grupo. Até 3 segundos.")
                .size(12)
                .color(theme::c().muted),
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
                background: theme::c().high.into(),
                bar: if passes { theme::c().speaking } else { theme::c().muted }.into(),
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
                    text(title).font(bold()),
                    text(hint).size(13).color(theme::c().muted),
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
            "Criar um grupo",
            "Você vira o dono e pode chamar quem quiser.",
            text_input("Nome do grupo", &self.forms.guild_name)
                .on_input(Msg::GuildName)
                .on_submit(Msg::CreateGuild)
                .padding([8, 12])
                .style(field_style)
                .into(),
            button(text("Criar").size(14))
                .padding([8, 18])
                .on_press_maybe(ready(&self.forms.guild_name).map(|()| Msg::CreateGuild))
                .style(theme::primary_button)
                .into(),
        );
        let join = section(
            "Entrar com um convite",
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
                .style(theme::primary_button)
                .into(),
        );
        let line =
            || container(space()).height(1).width(Length::Fill).style(|_| panel(theme::c().high));
        let or = row![line(), text("ou").size(12).color(theme::c().muted), line()]
            .spacing(10)
            .align_y(iced::Alignment::Center);
        container(
            column![
                text("Adicionar um grupo").size(20).font(theme::TITLE),
                text("Crie o seu ou entre num que já existe.").size(13).color(theme::c().muted),
                create,
                or,
                join,
                row![
                    space().width(Length::Fill),
                    button("Cancelar")
                        .padding([8, 14])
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

    /// O "+" ao lado de Amigos: pedir amizade pelo nome de usuário.
    fn add_friend_dialog(&self) -> Element<'_, Msg> {
        let name = self.forms.friend_name.trim().to_owned();
        let send = (!name.is_empty()).then(|| Msg::AddFriend(name));
        let mut col = column![
            text("Adicionar amigo").size(20).font(theme::TITLE),
            text("Peça amizade pelo nome de usuário. Só amigos conversam em particular.")
                .size(13)
                .color(theme::c().muted),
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
                    .padding([8, 14])
                    .on_press(Msg::FriendDialog(false))
                    .style(theme::secondary_button),
                button("Enviar pedido")
                    .padding([8, 14])
                    .on_press_maybe(send)
                    .style(theme::primary_button),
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
            Relation::Friend if can_call => 4.0,
            Relation::Friend => 3.0,
            _ => 1.0,
        };
        Some(menu_at(
            at,
            44.0 + (MENU_ROW + 2.0) * (rows + f32::from(u8::from(flash))),
            move || {
                let mut col = column![text(name.clone()).font(bold())].spacing(2);
                match relation {
                    Relation::Friend => {
                        let talk = social_entries(user, relation, can_call, None);
                        col = col.extend(talk.iter().map(Entry::view));
                        col = col.push(menu_entry(
                            PEOPLE,
                            "Ver perfil",
                            Msg::Card(CardMsg::Open(user)),
                            false,
                        ));
                        if flash {
                            col = col.push(flash_entry(user).view());
                        }
                        col = col.push(menu_entry(
                            X,
                            "Desfazer amizade",
                            Msg::Ask(Confirm::Unfriend(user)),
                            true,
                        ));
                    }
                    Relation::Outgoing => {
                        col = col.push(menu_entry(
                            X,
                            "Cancelar pedido",
                            Msg::CancelFriend(user),
                            true,
                        ));
                    }
                    Relation::Incoming => {
                        col = col
                            .push(menu_entry(
                                PERSON_PLUS,
                                "Aceitar pedido",
                                Msg::AcceptFriend(user),
                                false,
                            ))
                            .push(menu_entry(X, "Recusar pedido", Msg::CancelFriend(user), true));
                    }
                    Relation::None => {}
                }
                col.into()
            },
        ))
    }
}

/// Os prazos de timeout do menu de um membro.
const TIMEOUTS: [(&str, TimeoutDuration); 4] = [
    ("5 minutos", TimeoutDuration::FiveMinutes),
    ("1 hora", TimeoutDuration::OneHour),
    ("1 dia", TimeoutDuration::OneDay),
    ("1 semana", TimeoutDuration::OneWeek),
];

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
            text("Qualidade da transmissão").size(20).font(theme::TITLE),
            text(hint).size(13).color(theme::c().muted),
            scroll(list).height(Length::Fill),
            row![
                space().width(Length::Fill),
                button("Cancelar")
                    .padding([8, 14])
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

/// Um item do menu de uma pessoa. A lista deles dá também a altura do menu.
struct Entry {
    glyph: &'static [u8],
    label: &'static str,
    msg: Msg,
    danger: bool,
}

impl Entry {
    fn new(glyph: &'static [u8], label: &'static str, msg: Msg) -> Self {
        Self { glyph, label, msg, danger: false }
    }

    /// O que tira algo de alguém ou não tem volta.
    fn danger(glyph: &'static [u8], label: &'static str, msg: Msg) -> Self {
        Self { danger: true, ..Self::new(glyph, label, msg) }
    }

    fn view<'a>(&self) -> Element<'a, Msg> {
        menu_entry(self.glyph, self.label, self.msg.clone(), self.danger)
    }
}

/// "Ligar" (sem ele, se já estão em chamada) e "Enviar mensagem" para um amigo; para quem não é,
/// pedir amizade (`add` é o nome de usuário, se dá para pedir) ou cancelar o pedido.
fn social_entries(
    user: UserId,
    relation: Relation,
    can_call: bool,
    add: Option<&str>,
) -> Vec<Entry> {
    let mut entries = Vec::new();
    if relation == Relation::Friend {
        if can_call {
            entries.push(Entry::new(PHONE, "Ligar", Msg::CallUser(user)));
        }
        entries.push(Entry::new(CHAT, "Enviar mensagem", Msg::MessageUser(user)));
    }
    if let Some(username) = add {
        let msg = Msg::AddFriend(username.to_owned());
        entries.push(Entry::new(PERSON_PLUS, "Adicionar amigo", msg));
    }
    if relation == Relation::Outgoing {
        entries.push(Entry::danger(X, "Cancelar pedido", Msg::CancelFriend(user)));
    }
    entries
}

/// "Assistir à transmissão", com o monitor, no menu de quem compartilha a tela.
fn watch_entry(msg: Msg) -> Entry {
    Entry::new(SCREEN, "Assistir à transmissão", msg)
}

/// "Flashbang…", no menu de uma pessoa, só para o administrador do Call.
fn flash_entry(user: UserId) -> Entry {
    Entry::new(FLASH, "Flashbang…", Msg::Flash(user))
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
    let column = |label| text(label).size(12).font(bold()).color(theme::c().muted).width(90);
    let header = container(
        row![
            text(title).font(bold()).width(Length::Fill),
            column("Não escreve"),
            column("Não modifica"),
        ]
        .padding([6, 12]),
    )
    .width(Length::Fill)
    .style(|_| container::Style {
        border: Border::default().rounded(iced::border::top(8)),
        ..panel(theme::c().high)
    });
    container(column![header, Column::with_children(rows).spacing(2).padding([4, 0])])
        .width(Length::Fill)
        .style(|_| container::Style {
            border: Border { color: theme::c().high, width: 1.0, radius: 8.0.into() },
            ..container::Style::default()
        })
        .into()
}

/// As linhas de uma lista de membros, rolando, num bloco; sem ninguém, o porquê.
fn member_rows(any: bool, rows: Vec<Element<'_, Msg>>) -> Element<'_, Msg> {
    let body: Element<'_, Msg> = if rows.is_empty() {
        let why = if any { "Ninguém com esse nome." } else { "Ninguém além do dono no grupo." };
        container(text(why).size(13).color(theme::c().muted)).padding(14).into()
    } else {
        scroll(Column::with_children(rows).spacing(2).padding(6)).into()
    };
    container(body).width(Length::Fill).height(Length::Fill).style(|_| section_style()).into()
}

/// Alguém ofereceu o controle do computador dele.
fn offered_dialog(host: &remote::Person) -> Element<'_, Msg> {
    let name = host.name.as_str();
    container(
        column![
            text!("{name} oferece para controlar a tela").size(18).font(theme::TITLE),
            text!("Se você aceitar, o seu mouse e o seu teclado passam a mexer no que {name} transmite: o computador ou só uma janela. A tela abre sozinha, se ainda não estiver aberta.")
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
        button(no).padding([8, 14]).on_press(on_no).style(theme::danger_button),
        button(yes).padding([8, 14]).on_press(on_yes).style(theme::primary_button),
    ]
    .spacing(8)
    .into()
}

/// Até onde vai o controle que você está para permitir.
#[derive(Clone, Copy)]
enum Reach {
    /// O computador todo; o `bool` inclui os programas de administrador.
    Computer(bool),
    /// Só a janela que você transmite. Se ela for de administrador, a faixa oferece liberar.
    Window,
}

/// Alguém quer controlar o que você transmite ou, com `offering`, você vai oferecer. Diz com todas
/// as letras o que isso deixa fazer.
fn control_dialog(guest: &remote::Person, reach: Reach, offering: bool) -> Element<'_, Msg> {
    let name = guest.name.as_str();
    let title = match (reach, offering) {
        (Reach::Computer(_), true) => format!("Oferecer o controle do seu computador a {name}?"),
        (Reach::Computer(_), false) => format!("{name} quer controlar o seu computador"),
        (Reach::Window, true) => format!("Oferecer o controle da sua janela a {name}?"),
        (Reach::Window, false) => format!("{name} quer controlar a janela que você transmite"),
    };
    let what = match reach {
        Reach::Computer(_) => format!(
            "{name} vai poder abrir, apagar e mudar qualquer coisa, como se estivesse aí. Só \
             permita se você conhece a pessoa e combinou isso com ela. Se você trocar o que \
             transmite, o controle vai junto."
        ),
        Reach::Window => format!(
            "{name} vai poder usar essa janela e as que ela abrir, e fazer tudo o que o programa \
             faz: numa pasta ou num terminal, por exemplo, isso inclui abrir e apagar coisas. O \
             mouse e o teclado não vão para os outros programas. Só permita se você conhece a \
             pessoa e combinou isso com ela. Se você trocar o que transmite, o controle vai \
             junto: na tela inteira, ele vale para o computador todo."
        ),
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
    let admin = match reach {
        Reach::Computer(admin) => Some(
            column![
                checkbox(admin)
                    .label("Incluir programas de administrador")
                    .on_toggle(Msg::ControlAdmin),
                text(
                    "Sem isso, janelas como a do Gerenciador de Tarefas não respondem; dá para \
                     liberar depois, pela faixa. O Windows pede a sua confirmação, que vale só \
                     para este controle, e os avisos de permissão dele continuam só com você."
                )
                .size(13)
                .color(theme::c().muted),
            ]
            .spacing(12),
        ),
        Reach::Window => None,
    };
    container(
        column![
            text(title).size(18).font(theme::TITLE),
            text(what).size(14),
            text!(
                "Para parar, use {} ou o botão da faixa no alto da tela. Ela some depois de alguns \
                 segundos e volta quando você encosta o mouse na beirada de cima.",
                remote::CUT_KEYS
            )
            .size(13)
            .color(theme::c().muted),
            admin,
            answers,
        ]
        .spacing(12),
    )
    .padding(24)
    .width(440)
    .style(|_| card_style())
    .into()
}

/// O atualizador na aba Sobre: o que está acontecendo e o botão.
#[derive(Debug, PartialEq, Eq)]
pub struct UpdateStatus {
    pub text: String,
    pub failed: bool,
    pub button: &'static str,
    /// Dá para clicar no botão agora?
    pub enabled: bool,
}

/// A aba Sobre.
fn about_settings<'a>(update: UpdateStatus) -> Element<'a, Msg> {
    let c = theme::c();
    let status = text(update.text).size(13).color(if update.failed { c.danger } else { c.muted });
    column![
        text("Call").size(28).font(theme::TITLE),
        text!("Versão {}", env!("CARGO_PKG_VERSION")).color(c.muted),
        row![small_button("Novidades desta versão", Some(Msg::News))],
        column![
            text("Atualização").font(bold()),
            status,
            button(update.button)
                .on_press_maybe(update.enabled.then_some(Msg::UpdateApp))
                .style(theme::primary_button),
        ]
        .spacing(8)
        .padding(iced::Padding::ZERO.top(16)),
    ]
    .spacing(8)
    .padding([12, 0])
    .into()
}

/// "Fulano está ligando", com Atender e Recusar, no estilo dos outros diálogos.
fn incoming_call(call: &DmCall) -> Element<'_, Msg> {
    let peer = &call.peer;
    let name = peer.display_name.as_str();
    container(
        column![
            avatar(peer.id, name, 72.0, false),
            text!("{name} está ligando").size(20).font(theme::TITLE),
            text!("@{}", peer.username).size(13).color(theme::c().muted),
            row![
                action(PHONE, "Atender", Some(Msg::AcceptCall), Tone::Primary),
                action(HANGUP, "Recusar", Some(Msg::DeclineCall), Tone::Danger),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .width(Length::Fill)
        .align_x(iced::Alignment::Center),
    )
    .padding(24)
    .width(340)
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
            tray::unhide(id).chain(window::minimize(id, false)),
            window::set_level(id, window::Level::AlwaysOnTop),
        ])
    })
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

/// Acompanha o canal aberto: cria o texto das mensagens novas e solta o das que saíram.
fn sync_texts(texts: &mut HashMap<MessageId, text_editor::Content>, messages: &[Message]) {
    if messages.len() == texts.len() && messages.iter().all(|m| texts.contains_key(&m.id)) {
        return;
    }
    texts.retain(|id, _| messages.iter().any(|m| m.id == *id));
    for message in messages {
        texts.entry(message.id).or_insert_with(|| text_editor::Content::with_text(message.text()));
    }
}

/// Só a seleção vale no texto de uma mensagem: digitar, colar ou apagar não muda nada.
fn select(content: &mut text_editor::Content, action: text_editor::Action) {
    if !action.is_edit() {
        content.perform(action);
    }
}

/// Convites criados: os ativos, para copiar ou revogar, e o histórico de 30 dias.
fn created_invites_dialog(d: &InviteDialog) -> Element<'_, Msg> {
    let mut col = column![text("Convites criados").size(20).font(theme::TITLE)].spacing(14);
    if d.history.is_empty() {
        col =
            col.push(text("Nenhum convite nos últimos 30 dias.").size(13).color(theme::c().muted));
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
                info.push(text(invite_summary(invite)).size(12).color(theme::c().muted))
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
                container(scroll(Column::with_children(rows)))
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
            cell("CÓDIGO".into(), 100.0, Some(theme::c().muted)),
            cell("Vencimento".into(), 150.0, Some(theme::c().muted)),
            cell("Restam".into(), 90.0, Some(theme::c().muted)),
            text("Observação").size(12).color(theme::c().muted),
        ]
        .padding([6, 12]);
        let rows = d.history.iter().map(|invite| {
            let on = invite.active(now);
            let faded = (!on).then_some(theme::c().muted);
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
                    scroll(Column::with_children(rows)).height(Length::Shrink)
                ])
                .max_height(220.0)
                .style(|_| section_style()),
            ]
            .spacing(6),
        );
    }
    container(col.push(row![
            space().width(Length::Fill),
            button("Fechar")
                    .padding([8, 14])
                .on_press(Msg::InviteList(false))
                .style(theme::secondary_button),
        ]))
    .padding(24)
    .width(620)
    .style(|_| card_style())
    .into()
}

/// O Esc e o Ctrl+K, mesmo com um campo em foco: no Esc, o campo só perderia o foco, e o diálogo
/// fecharia no segundo.
#[allow(
    clippy::needless_pass_by_value,
    reason = "o listen_with do iced entrega o evento por valor"
)]
fn shortcut_key(event: iced::Event, _: iced::event::Status, _: iced::window::Id) -> Option<Msg> {
    use iced::keyboard::{Event, Key, key::Named};
    match event {
        iced::Event::Keyboard(Event::KeyPressed { key: Key::Named(Named::Escape), .. }) => {
            Some(Msg::Escape)
        }
        iced::Event::Keyboard(Event::KeyPressed {
            key: Key::Character(key), modifiers, ..
        }) if modifiers.command() && !modifiers.shift() && !modifiers.alt() && key == "k" => {
            Some(Msg::Jump(true))
        }
        iced::Event::Keyboard(Event::KeyPressed {
            key: Key::Character(key), modifiers, ..
        }) if modifiers.command() && !modifiers.shift() && !modifiers.alt() && key == "v" => {
            Some(Msg::Image(ImageMsg::Paste))
        }
        _ => None,
    }
}

/// As teclas da janela de escolher o que transmitir: as setas escolhem e o Enter confirma.
#[allow(clippy::needless_pass_by_value, reason = "a assinatura é a do `listen_with`")]
fn share_key(event: iced::Event, _: iced::event::Status, _: iced::window::Id) -> Option<Msg> {
    use iced::keyboard::{Event, Key, key::Named};
    match event {
        iced::Event::Keyboard(Event::KeyPressed { key: Key::Named(key), repeat, .. }) => {
            match key {
                Named::ArrowDown => Some(Msg::ShareStep(true)),
                Named::ArrowUp => Some(Msg::ShareStep(false)),
                Named::Enter if !repeat => Some(Msg::Share),
                _ => None,
            }
        }
        _ => None,
    }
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
    fn text_width_measures_the_real_letters() {
        let wide = super::text_width("WWWW", 16.0, super::theme::BODY);
        let narrow = super::text_width("iiii", 16.0, super::theme::BODY);
        assert!(narrow > 0.0 && wide > narrow * 2.0, "{narrow} {wide}");
    }

    #[test]
    fn long_names_end_in_ellipsis() {
        // Cada caractere com 10 px, o "…" inclusive.
        let width = |s: &str| s.chars().count() as f32 * 10.0;
        let name = "aaaaaaaabbbbbbbbbbbbbbcccccccccc";
        assert_eq!(super::ellipsize(name, 150.0, width), ("aaaaaaaabbbbbb…".to_owned(), true));
        assert_eq!(super::ellipsize("ana", 30.0, width), ("ana".to_owned(), false));
        // Não sobra espaço antes do "…", e nem um caractere cabe: só ele.
        assert_eq!(super::ellipsize("ana maria", 50.0, width), ("ana…".to_owned(), true));
        assert_eq!(super::ellipsize("joão", 10.0, width), ("…".to_owned(), true));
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
            images: Vec::new(),
        }
    }

    #[test]
    fn a_person_menu_offers_what_the_relation_allows() {
        let labels = |relation, can_call, add| {
            let entries = social_entries(UserId(Uuid::nil()), relation, can_call, add);
            entries.iter().map(|e| e.label).collect::<Vec<_>>()
        };
        assert_eq!(labels(Relation::Friend, true, None), ["Ligar", "Enviar mensagem"]);
        // Já em chamada privada com a pessoa.
        assert_eq!(labels(Relation::Friend, false, None), ["Enviar mensagem"]);
        assert_eq!(labels(Relation::None, true, Some("marcos")), ["Adicionar amigo"]);
        assert_eq!(labels(Relation::Outgoing, true, None), ["Cancelar pedido"]);
        assert!(labels(Relation::Incoming, true, None).is_empty());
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
