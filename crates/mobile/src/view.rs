//! Os retratos que a tela desenha. Ids vão como texto, e horas em milissegundos desde 1970.

/// Que parte do app aparece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Stage {
    /// Entrar ou cadastrar.
    Entrance,
    /// Há uma sessão salva, mas nada guardado para mostrar ainda.
    Opening,
    /// A conta está aberta, e falta confirmar um e-mail para usar o app.
    Email,
    Home,
}

/// Um código foi para o e-mail, e a tela o pede.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CodeRequest {
    /// Devolva com o código.
    pub challenge: String,
    /// O endereço, com o meio escondido. Ausente quando dizê-lo revelaria se a conta existe.
    pub email: Option<String>,
    pub digits: u32,
    /// Quanto esperar para pedir outro.
    pub resend_secs: u32,
}

/// O que só você vê da sua conta.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AccountPage {
    /// Com o meio escondido. Ausente se o servidor não manda e-mails.
    pub email: Option<String>,
    /// Este aparelho vem primeiro.
    pub sessions: Vec<OpenSession>,
}

/// Um aparelho com a conta aberta.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct OpenSession {
    pub id: String,
    pub device: String,
    /// "Usado há 3 dias".
    pub used: String,
    /// É este aparelho.
    pub current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Connection {
    Connecting,
    Online,
    /// Caiu; tenta de novo em `in_secs`.
    Waiting {
        in_secs: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub username: String,
    pub initials: String,
    pub online: bool,
}

/// A aba Conversas, e o que as outras abas mostram de fora.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Home {
    pub me: Person,
    pub connection: Connection,
    /// Da mais recente para a mais antiga.
    pub conversations: Vec<Conversation>,
    /// Em ordem de nome, com quem está online antes.
    pub friends: Vec<Person>,
    /// Pedidos de amizade recebidos e enviados.
    pub incoming: Vec<Person>,
    pub outgoing: Vec<Person>,
    pub guilds: Vec<GuildItem>,
    /// Mensagens privadas não lidas e pedidos a responder.
    pub pending: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Conversation {
    pub channel: String,
    pub person: Person,
    /// A última mensagem numa linha; vazia numa conversa nova.
    pub preview: String,
    pub preview_mine: bool,
    pub at_ms: Option<i64>,
    pub unread: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildItem {
    pub id: String,
    pub name: String,
    pub initials: String,
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildPage {
    pub id: String,
    pub name: String,
    /// O dono não sai: antes, passa o servidor para alguém (no desktop).
    pub mine: bool,
    pub text: Vec<TextChannel>,
    pub voice: Vec<VoiceChannel>,
    /// Quem está online antes, e em ordem de nome.
    pub members: Vec<GuildMember>,
    /// Os canais já chegaram.
    pub loaded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TextChannel {
    pub id: String,
    pub name: String,
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VoiceChannel {
    pub id: String,
    pub name: String,
    /// Quem está na sala agora.
    pub people: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildMember {
    pub person: Person,
    /// "Dono", "Moderador" ou nada.
    pub role: Option<String>,
    pub friendship: Friendship,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Friendship {
    Myself,
    Friend,
    Incoming,
    Outgoing,
    Stranger,
}

/// A chamada em que você está, entrando nela ou com ela tocando.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Call {
    pub channel: String,
    /// O nome da outra pessoa ou o do canal de voz.
    pub title: String,
    /// O servidor do canal de voz; vazio na chamada privada.
    pub place: String,
    /// A outra pessoa, na chamada privada.
    pub person: Option<Person>,
    pub phase: CallPhase,
    /// Desde quando a chamada está em andamento, se já se sabe.
    pub since_ms: Option<i64>,
    /// Você antes, e os outros em ordem de nome.
    pub people: Vec<CallPerson>,
    pub muted: bool,
    pub deafened: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CallPhase {
    /// Você liga, e do outro lado ainda toca.
    Outgoing,
    /// Entrando na sala.
    Joining,
    Live,
    /// Uma ligação da operadora tomou o lugar: ninguém se ouve até ela acabar.
    Held,
    /// A conexão caiu, e o app tenta voltar.
    Reconnecting,
    /// O celular está sem rede nenhuma.
    Offline,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CallPerson {
    pub id: String,
    pub name: String,
    pub initials: String,
    pub me: bool,
    pub speaking: bool,
    pub muted: bool,
    pub deafened: bool,
    /// Avisou que volta logo, ou o computador dela está parado.
    pub away: bool,
    /// O volume da voz dela para você, de 0 a 200.
    pub volume: u32,
    /// O volume do som da tela dela para você, de 0 a 200.
    pub screen_volume: u32,
    /// Mostra a tela do computador.
    pub screen: bool,
    /// A tela vem com som.
    pub screen_sound: bool,
    /// A sua fica ligada também enquanto pausa fora do app.
    pub camera: bool,
}

/// Uma conversa aberta, privada ou de canal.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Chat {
    pub channel: String,
    pub title: String,
    /// A outra pessoa, numa conversa privada.
    pub person: Option<Person>,
    /// Da mais antiga para a mais nova, com as que ainda não saíram do celular no fim.
    pub messages: Vec<ChatMessage>,
    /// Já chegou alguma página (vazia, talvez).
    pub loaded: bool,
    pub has_older: bool,
    pub typing: Option<String>,
    /// Por que você não pode escrever aqui, se não pode.
    pub blocked: Option<String>,
    pub draft: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ChatMessage {
    /// Estável enquanto a mensagem é a mesma: serve de chave da lista.
    pub id: String,
    /// De quem é a cor do avatar; vazio numa conta apagada.
    pub author_id: Option<String>,
    pub author: String,
    pub initials: String,
    pub text: String,
    pub at_ms: i64,
    pub mine: bool,
    /// Mostra o autor e a hora: mudou quem fala, ou passou um tempo.
    pub starts_group: bool,
    pub kind: Kind,
    pub delivery: Delivery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Kind {
    Text,
    /// A linha de uma chamada privada que acabou.
    Call,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Delivery {
    Sent,
    Sending,
    /// Não chegou ao servidor: dá para tentar de novo.
    Failed,
}
