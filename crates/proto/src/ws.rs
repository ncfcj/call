//! WebSocket: ticket de conexão e envelope de eventos.
//!
//! Formato no fio: `{"t": "<TIPO>", "d": { ... }}`.
//!
//! Fluxo: `POST /ws/ticket` (com Bearer) devolve um ticket de uso único válido por 30 s;
//! `GET /ws?ticket=...` faz o upgrade. O servidor manda `HELLO`, e o client manda `HEARTBEAT`
//! nesse intervalo e um `SUBSCRIBE` para cada servidor (guild) que quer acompanhar.

use serde::{Deserialize, Serialize};

use chrono::{DateTime, Utc};

use crate::{
    CallEndReason, ChannelId, ErrorCode, FlashId, Guild, GuildId, Member, Message, MessageId,
    MusicPlayer, Relationship, Role, SoundId, User, UserId, VoiceState,
};

/// Resposta de `POST /ws/ticket`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WsTicketResponse {
    pub ticket: String,
    /// Segundos até o ticket expirar.
    pub expires_in: u64,
}

/// Query de `GET /ws`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsQuery {
    pub ticket: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PresenceStatus {
    Online,
    Offline,
}

/// O player de música de um canal de voz; `None` quando não há mais nenhum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomMusic {
    pub channel_id: ChannelId,
    pub player: Option<MusicPlayer>,
}

/// Eventos enviados pelo servidor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "d", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ServerEvent {
    /// Primeira mensagem após o upgrade: diz de quanto em quanto tempo o client manda heartbeat.
    /// Sem nenhuma mensagem do client por duas vezes esse intervalo, o servidor fecha a conexão.
    Hello {
        heartbeat_interval_ms: u64,
        user_id: UserId,
        /// Dias até o servidor apagar uma mensagem. `None` num servidor antigo, sem retenção.
        #[serde(default)]
        message_ttl_days: Option<u32>,
        /// Você é o administrador do Call: o app mostra a flashbang nos menus. Só para mostrar; o
        /// servidor confere de novo em cada pedido.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        admin: bool,
    },
    HeartbeatAck,
    /// Resposta a `SUBSCRIBE`: a partir daqui chegam os eventos do servidor. `online` lista
    /// quem tem uma conexão inscrita nele agora, incluindo você; `voice`, quem está em cada
    /// canal de voz; `music`, os players de música que já existem nele.
    Subscribed {
        guild_id: GuildId,
        online: Vec<UserId>,
        #[serde(default)]
        voice: Vec<VoiceState>,
        #[serde(default)]
        music: Vec<RoomMusic>,
    },
    /// Alguém entrou, saiu ou trocou de canal de voz, ou mudou o mute, o deaf ou a ausência.
    VoiceStateUpdate(VoiceState),
    /// Mensagem nova num canal de texto do servidor.
    MessageCreate(Message),
    /// O autor mudou o texto de uma mensagem. Chega a quem recebe o `MESSAGE_CREATE` dela. Clients
    /// antigos ignoram.
    MessageUpdate(Message),
    /// O autor apagou uma mensagem, com as imagens: tire-a da conversa. Clients antigos ignoram.
    MessageDelete {
        channel_id: ChannelId,
        message_id: MessageId,
    },
    /// Alguém começou a digitar. O client mostra o aviso por uns 8 s.
    TypingStart {
        guild_id: GuildId,
        channel_id: ChannelId,
        user_id: UserId,
    },
    /// O amigo começou a digitar na conversa privada com você.
    DmTyping {
        channel_id: ChannelId,
        user_id: UserId,
    },
    /// Você leu até esta mensagem, neste ou em outro aparelho. Chega a todas as suas conexões, sem
    /// inscrição. Clients antigos ignoram.
    ReadUpdate {
        channel_id: ChannelId,
        message_id: MessageId,
    },
    /// Alguém ficou online ou offline neste servidor.
    PresenceUpdate {
        guild_id: GuildId,
        user_id: UserId,
        status: PresenceStatus,
    },
    /// O cargo ou o timeout de um membro mudou. Clients antigos ignoram.
    GuildMemberUpdate {
        guild_id: GuildId,
        user_id: UserId,
        role: Role,
        timeout_until: Option<DateTime<Utc>>,
    },
    /// Alguém entrou no servidor por um convite: ponha na lista de membros. Clients antigos
    /// ignoram.
    GuildMemberAdd {
        guild_id: GuildId,
        member: Member,
    },
    /// Alguém saiu ou foi expulso do servidor. Chega também a quem saiu, antes de a conexão dele
    /// parar de receber os eventos de lá: com `user_id` igual ao seu, tire o servidor da lista.
    /// Clients antigos ignoram.
    GuildMemberRemove {
        guild_id: GuildId,
        user_id: UserId,
    },
    /// As restrições de um canal mudaram: peça os canais do servidor de novo para saber o que
    /// você pode fazer nele. Clients antigos ignoram.
    ChannelPermissionsUpdate {
        guild_id: GuildId,
        channel_id: ChannelId,
    },
    /// O servidor mudou (nome, dono ou interruptores dos moderadores): troque o seu por este.
    /// Clients antigos ignoram.
    GuildUpdate(Guild),
    /// O dono apagou o servidor: tire-o da lista. Depois disso, nada mais chega dele. Clients
    /// antigos ignoram.
    GuildDelete {
        guild_id: GuildId,
    },
    /// A sua relação com alguém mudou: pedido recebido ou enviado, aceito, recusado, cancelado ou
    /// amizade desfeita. Chega a todas as suas conexões, sem inscrição. Clients antigos ignoram.
    FriendUpdate(Relationship),
    /// Um amigo ficou online (abriu a primeira conexão) ou offline (fechou a última). Clients
    /// antigos ignoram.
    FriendPresence {
        user_id: UserId,
        status: PresenceStatus,
    },
    /// Um amigo está ligando na conversa privada. Chega também ao conectar, se a chamada ainda
    /// toca. Clients antigos ignoram.
    CallRing {
        channel_id: ChannelId,
        caller: User,
    },
    /// A chamada foi atendida, aos dois: peçam o token da sala (`POST /channels/{id}/voice/token`).
    /// Clients antigos ignoram.
    CallAccepted {
        channel_id: ChannelId,
    },
    /// A chamada acabou, aos dois. Clients antigos ignoram.
    CallEnded {
        channel_id: ChannelId,
        reason: CallEndReason,
    },
    /// O administrador jogou uma flashbang em você: baixe a imagem (`GET /flashbangs/{id}`) e mostre
    /// o clarão. Clients antigos ignoram.
    Flashbang {
        id: FlashId,
    },
    /// Alguém tocou um som do quadro de áudios: quem está em `channel_id` toca a sua cópia. Clients
    /// antigos ignoram.
    SoundPlay {
        guild_id: GuildId,
        channel_id: ChannelId,
        sound_id: SoundId,
        user_id: UserId,
    },
    /// O quadro de áudios do servidor mudou: peça a lista de novo. Clients antigos ignoram.
    GuildSoundsUpdate {
        guild_id: GuildId,
    },
    /// O player de música de uma sala mudou, ou acabou (`player: None`). Clients antigos ignoram.
    MusicUpdate {
        guild_id: GuildId,
        #[serde(flatten)]
        room: RoomMusic,
    },
    /// A biblioteca de músicas do servidor mudou: peça a lista de novo. Clients antigos ignoram.
    GuildMusicUpdate {
        guild_id: GuildId,
    },
    /// Alguém que você vê (de um servidor em comum, amigo ou conversa privada), ou você em outro
    /// aparelho, mudou a foto ou o status: troque a pessoa por esta onde ela aparece. Chega sem inscrição.
    /// Clients antigos ignoram.
    UserUpdate(User),
    /// Um evento do client foi recusado. A conexão continua aberta.
    Error {
        code: ErrorCode,
        message: String,
    },
}

/// Eventos enviados pelo client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "d", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ClientEvent {
    Heartbeat,
    /// Passa a receber os eventos de um servidor do qual você é membro.
    Subscribe {
        guild_id: GuildId,
    },
    /// Você começou a digitar num canal de texto. Mande de novo a cada ~8 s enquanto digita.
    TypingStart {
        channel_id: ChannelId,
    },
    /// Seu estado de voz: em que canal está (ou `None`) e o mute e o deaf. Mande ao conectar e a
    /// cada mudança. A presença no canal também vem do Nexus (os avisos de entrou e saiu), que é
    /// quem decide a saída; o aviso do client serve para o servidor saber, depois de reiniciar,
    /// quem já estava numa chamada.
    VoiceStateUpdate {
        channel_id: Option<ChannelId>,
        muted: bool,
        deafened: bool,
        /// Compartilhando a tela. Ausente num client antigo: não.
        #[serde(default)]
        screen: bool,
        /// Com a câmera ligada. Ausente num client antigo: não.
        #[serde(default)]
        camera: bool,
        /// Ausente ("volto logo") há tantos milissegundos. `None`, ou um client antigo: presente.
        #[serde(default)]
        away_ms: Option<u64>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn hello_wire_format() {
        let user_id = UserId(Uuid::nil());
        let json = serde_json::to_string(&ServerEvent::Hello {
            heartbeat_interval_ms: 30_000,
            user_id,
            message_ttl_days: Some(30),
            admin: false,
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"t":"HELLO","d":{"heartbeat_interval_ms":30000,"user_id":"00000000-0000-0000-0000-000000000000","message_ttl_days":30}}"#
        );
        let old = json.replace(r#","message_ttl_days":30"#, "");
        assert!(matches!(
            serde_json::from_str::<ServerEvent>(&old).unwrap(),
            ServerEvent::Hello { message_ttl_days: None, admin: false, .. }
        ));
    }

    #[test]
    fn client_events_roundtrip() {
        let json = r#"{"t":"HEARTBEAT"}"#;
        assert_eq!(serde_json::from_str::<ClientEvent>(json).unwrap(), ClientEvent::Heartbeat);

        let json = r#"{"t":"SUBSCRIBE","d":{"guild_id":"00000000-0000-0000-0000-000000000000"}}"#;
        assert_eq!(
            serde_json::from_str::<ClientEvent>(json).unwrap(),
            ClientEvent::Subscribe { guild_id: GuildId(Uuid::nil()) }
        );
    }

    #[test]
    fn voice_state_wire_format() {
        let json =
            r#"{"t":"VOICE_STATE_UPDATE","d":{"channel_id":null,"muted":true,"deafened":false}}"#;
        assert_eq!(
            serde_json::from_str::<ClientEvent>(json).unwrap(),
            ClientEvent::VoiceStateUpdate {
                channel_id: None,
                muted: true,
                deafened: false,
                screen: false,
                camera: false,
                away_ms: None,
            }
        );
        let json = r#"{"t":"VOICE_STATE_UPDATE","d":{"channel_id":null,"muted":false,"deafened":false,"screen":false,"camera":true}}"#;
        assert!(matches!(
            serde_json::from_str::<ClientEvent>(json).unwrap(),
            ClientEvent::VoiceStateUpdate { camera: true, away_ms: None, .. }
        ));
        // Um SUBSCRIBED de um servidor antigo, sem `voice` nem `music`, ainda é lido.
        let json = r#"{"t":"SUBSCRIBED","d":{"guild_id":"00000000-0000-0000-0000-000000000000","online":[]}}"#;
        assert!(matches!(
            serde_json::from_str::<ServerEvent>(json).unwrap(),
            ServerEvent::Subscribed { voice, music, .. } if voice.is_empty() && music.is_empty()
        ));
    }

    #[test]
    fn presence_wire_format() {
        let event = ServerEvent::PresenceUpdate {
            guild_id: GuildId(Uuid::nil()),
            user_id: UserId(Uuid::nil()),
            status: PresenceStatus::Online,
        };
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["t"], "PRESENCE_UPDATE");
        assert_eq!(json["d"]["status"], "online");
    }
}
