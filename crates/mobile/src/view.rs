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
    /// Com o fim escondido.
    pub login: String,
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
    /// O id da foto, que muda a cada troca. Ausente, valem as iniciais.
    pub photo: Option<String>,
    pub online: bool,
    /// Só diz algo de quem está online. O invisível só aparece em você.
    pub status: Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Status {
    Available,
    Away,
    Busy,
    Invisible,
}

impl From<proto::profile::Status> for Status {
    fn from(status: proto::profile::Status) -> Self {
        use proto::profile::Status as Theirs;
        match status {
            Theirs::Available => Self::Available,
            Theirs::Away => Self::Away,
            Theirs::Busy => Self::Busy,
            Theirs::Invisible => Self::Invisible,
        }
    }
}

impl From<Status> for proto::profile::Status {
    fn from(status: Status) -> Self {
        match status {
            Status::Available => Self::Available,
            Status::Away => Self::Away,
            Status::Busy => Self::Busy,
            Status::Invisible => Self::Invisible,
        }
    }
}

/// O que o cartão de alguém mostra antes de o perfil chegar, e que muda com ele aberto.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Card {
    pub person: Person,
    /// Dá para saber se ela está online: é sua amiga ou está num grupo com você.
    pub seen: bool,
    /// O cargo no grupo de onde o cartão abriu: "Dono", "Moderador" ou nada.
    pub role: Option<String>,
    pub friendship: Friendship,
}

/// O resto do perfil, que só vem quando alguém o abre.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Profile {
    pub texts: ProfileTexts,
    /// O id do banner, que muda a cada troca.
    pub banner: Option<String>,
    /// Quando a conta foi criada.
    pub since_ms: i64,
}

/// O que a pessoa escreve no perfil; vazio onde ela não escreveu.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ProfileTexts {
    pub about: String,
    pub games: Vec<String>,
    pub steam: String,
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
    pub photo: Option<String>,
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
    /// O grupo do canal; ausente numa conversa privada.
    pub guild: Option<String>,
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
    /// As imagens que vão na próxima mensagem.
    pub attached: Vec<ChatImage>,
    /// Quantas ainda cabem nela.
    pub room: u32,
}

/// Uma imagem numa mensagem. O tamanho vem junto para a conversa reservar o lugar dela.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ChatImage {
    pub id: String,
    pub width: u32,
    pub height: u32,
}

impl From<&proto::MessageImage> for ChatImage {
    fn from(image: &proto::MessageImage) -> Self {
        Self { id: image.id.to_string(), width: image.width, height: image.height }
    }
}

/// Um link no texto de uma mensagem.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ChatLink {
    /// O trecho no texto, nas unidades do Kotlin (UTF-16): de `start` até antes de `end`.
    pub start: u32,
    pub end: u32,
    /// O endereço validado, que é o que o app abre.
    pub url: String,
    /// O site de destino, quando não é o que se lê na mensagem: o app pergunta antes de abrir.
    pub real_site: Option<String>,
}

impl ChatLink {
    pub(crate) fn all(text: &str) -> Vec<Self> {
        // Anda junto com os links, que vêm na ordem: contar do começo a cada um seria refazer tudo.
        let (mut bytes, mut units) = (0, 0usize);
        let mut position = |to: usize| {
            units += text[bytes..to].encode_utf16().count();
            bytes = to;
            u32::try_from(units).unwrap_or(u32::MAX)
        };
        call_core::links::find(text)
            .into_iter()
            .map(|link| Self {
                start: position(link.range.start),
                end: position(link.range.end),
                url: link.url,
                real_site: link.real_site,
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ChatMessage {
    /// Estável enquanto a mensagem é a mesma: serve de chave da lista.
    pub id: String,
    /// De quem é a cor do avatar; vazio numa conta apagada.
    pub author_id: Option<String>,
    pub author: String,
    pub initials: String,
    /// A foto de agora, também nas mensagens antigas.
    pub photo: Option<String>,
    /// Vazio numa mensagem só com imagens.
    pub text: String,
    pub links: Vec<ChatLink>,
    pub images: Vec<ChatImage>,
    pub at_ms: i64,
    pub mine: bool,
    /// Dá para mudar o texto dela: é sua, e você pode mexer nela agora.
    pub can_edit: bool,
    pub can_delete: bool,
    /// O texto já mudou depois de enviada.
    pub edited: bool,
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
