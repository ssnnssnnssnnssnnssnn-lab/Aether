//! Shared data models used by the Aether client (REST payloads, Gateway
//! events, and the UI store). Serde attributes match Discord's JSON shapes.

pub mod account;
pub mod channel;
pub mod guild;
pub mod member;
pub mod message;
pub mod presence;
pub mod profile;
pub mod relationship;
pub mod snowflake;
pub mod user;

pub use account::{
    AccountStanding, AuthSession, GuildClassificationMetadata, HarvestStatus, SafetyClassification,
    SafetyHub, SessionClientInfo,
};
pub use channel::{
    Channel, ChannelKind, PermissionOverwrite, ThreadMember, ThreadMetadata,
};
pub use guild::{Guild, Role};
pub use member::Member;
pub use message::{
    Attachment, Embed, EmbedAuthor, EmbedImage, Message, MessageCall, MessageReference, Poll,
    PollAnswer, PollAnswerCount, PollEmoji, PollMedia, PollResults, Reaction,
    ReactionCountDetails, ReactionEmoji, StickerItem,
};
pub use presence::{
    Activity, ActivityAssets, ActivityEmoji, ActivityTimestamps, CustomStatus, Presence,
    PresenceStatus,
};
pub use profile::{Badge, ConnectedAccount, MutualGuild, ProfileApplication, ProfileDetails, UserProfile};
pub use relationship::Relationship;
pub use user::{AvatarDecorationData, DisplayNameStyles, User};

/// Discord snowflake id.
pub type Id = u64;
