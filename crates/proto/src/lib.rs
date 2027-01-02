//! Contrato entre o servidor e o client.
//!
//! Este crate é compilado para o servidor e para os apps (Windows e Android). Mantenha-o sem
//! dependências de runtime: só tipos e `serde`.

pub mod auth;
pub mod dm;
pub mod error;
pub mod flash;
pub mod friend;
pub mod guild;
pub mod health;
pub mod ids;
pub mod image;
pub mod message;
pub mod music;
pub mod profile;
pub mod sound;
pub mod soundboard;
pub mod voice;
pub mod ws;

pub use auth::{
    Account, AuthResponse, ChangeDisplayNameRequest, ChangeEmailRequest, ChangeLoginRequest,
    ChangePasswordRequest, ChangeUsernameRequest, CodeSent, ForgotPasswordRequest, LoginRequest,
    RegisterRequest, ResendCodeRequest, ResetPasswordRequest, Session, User, VerifyCodeRequest,
};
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
pub use ids::{
    AvatarId, ChannelId, FlashId, GuildId, ImageId, MessageId, SoundId, TrackId, UserId,
};
pub use image::MessageImage;
pub use message::{
    CreateMessageRequest, MarkReadRequest, Message, MessageKind, MessagesQuery, ReadState,
    UpdateMessageRequest,
};
pub use music::{MusicCommand, MusicPlayer, MusicTrack, QueueItem, Video};
pub use profile::{Profile, ProfileDetails, SetStatusRequest, Status};
pub use sound::{MySound, MySounds, SoundKind, UserSounds};
pub use soundboard::{GuildSound, RenameSoundRequest};
pub use voice::{VoiceState, VoiceTokenResponse};
pub use ws::{ClientEvent, PresenceStatus, RoomMusic, ServerEvent, WsQuery, WsTicketResponse};
