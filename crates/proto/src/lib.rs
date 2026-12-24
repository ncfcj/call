//! Contrato entre o servidor e o client.
//!
//! Este crate é compilado tanto para o servidor (nativo) quanto para o client
//! (wasm32). Mantenha-o sem dependências de runtime: só tipos e `serde`.

pub mod auth;
pub mod dm;
pub mod error;
pub mod flash;
pub mod friend;
pub mod guild;
pub mod health;
pub mod ids;
pub mod message;
pub mod sound;
pub mod soundboard;
pub mod voice;
pub mod ws;

pub use auth::{AuthResponse, LoginRequest, RegisterRequest, User};
pub use dm::{CallEndReason, Dm, OpenDmRequest};
pub use error::{ErrorCode, ErrorResponse};
pub use friend::{FriendRequest, Relation, Relationship};
pub use guild::{
    Channel, ChannelKind, ChannelRestriction, CreateChannelRequest, CreateGuildRequest,
    CreateInviteRequest, Guild, Invite, InviteDuration, Member, Moderation, RestrictionTarget,
    Role, SetRoleRequest, TimeoutDuration, TimeoutRequest, TransferOwnershipRequest,
    UpdateChannelRequest, UpdateGuildRequest, UpdateModerationRequest,
};
pub use health::{HealthResponse, HealthStatus};
pub use ids::{ChannelId, FlashId, GuildId, MessageId, SoundId, UserId};
pub use message::{
    CreateMessageRequest, MarkReadRequest, Message, MessageKind, MessagesQuery, ReadState,
};
pub use sound::{MySound, MySounds, SoundKind, UserSounds};
pub use soundboard::{GuildSound, RenameSoundRequest};
pub use voice::{VoiceState, VoiceTokenResponse};
pub use ws::{ClientEvent, PresenceStatus, ServerEvent, WsQuery, WsTicketResponse};
