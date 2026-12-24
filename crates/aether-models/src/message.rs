use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::channel::Channel;
use crate::snowflake::{de_opt_snowflake, de_snowflake, de_snowflake_vec};
use crate::user::User;

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Message {
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    #[serde(deserialize_with = "de_snowflake")]
    pub channel_id: u64,
    pub author: User,
    pub content: String,
    pub timestamp: DateTime<Utc>,
    pub edited_timestamp: Option<DateTime<Utc>>,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub nonce: Option<u64>,
    pub pinned: bool,
    #[serde(rename = "type")]
    pub kind: u8,
    pub mention_everyone: bool,
    pub mentions: Vec<User>,
    pub attachments: Vec<Attachment>,
    pub embeds: Vec<Embed>,
    /// Reactions on this message (counts, whether we reacted, emoji).
    pub reactions: Vec<Reaction>,
    /// Set when this message replies to another message.
    pub message_reference: Option<MessageReference>,
    /// The replied-to message, when Discord included it.
    pub referenced_message: Option<Box<Message>>,
    /// Present on a message that started a thread: summary of that thread
    /// (`id`, `name`, `message_count`, `member_count`, …).
    pub thread: Option<Box<Channel>>,
    /// Stickers attached to this message (Discord default stickers or guild
    /// stickers). Sticker-only messages have an empty `content`.
    pub sticker_items: Vec<StickerItem>,
    /// Present on `type = 3` (CALL) system messages: who took part in the DM /
    /// group call, when it ended and (when Discord includes it) its duration.
    pub call: Option<MessageCall>,
}

/// The `call` object attached to a `type = 3` call system message.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MessageCall {
    #[serde(deserialize_with = "de_snowflake_vec")]
    pub participants: Vec<u64>,
    pub ended_timestamp: Option<DateTime<Utc>>,
    /// Duration in milliseconds (when the gateway includes it directly).
    #[serde(default, deserialize_with = "de_opt_millis")]
    pub duration: Option<u64>,
}

fn de_opt_millis<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Num(u64),
        Float(f64),
        Str(String),
        Null,
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(deserializer)? {
        Raw::Num(n) => Some(n),
        Raw::Float(f) => Some(f.max(0.0) as u64),
        Raw::Str(s) => s.trim().parse::<u64>().ok(),
        Raw::Null | Raw::Other(_) => None,
    })
}

/// One sticker in `message.sticker_items`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct StickerItem {
    pub id: String,
    pub name: String,
    pub format_type: u8,
}

impl Default for Message {
    fn default() -> Self {
        Self {
            id: 0,
            channel_id: 0,
            author: User::default(),
            content: String::new(),
            timestamp: Utc::now(),
            edited_timestamp: None,
            nonce: None,
            pinned: false,
            kind: 0,
            mention_everyone: false,
            mentions: Vec::new(),
            attachments: Vec::new(),
            embeds: Vec::new(),
            reactions: Vec::new(),
            message_reference: None,
            referenced_message: None,
            thread: None,
            sticker_items: Vec::new(),
            call: None,
        }
    }
}

impl Message {
    /// Discord message types that render like normal text (0 = DEFAULT, 19 = REPLY).
    pub fn is_normal(&self) -> bool {
        self.kind == 0 || self.kind == 19
    }

    /// Discord message type 3 = CALL (DM / group DM call system message).
    pub fn is_call(&self) -> bool {
        self.kind == 3
    }

    /// Call duration in milliseconds (from `call.duration` when present,
    /// otherwise derived from `call.ended_timestamp - message.timestamp`).
    pub fn call_duration_ms(&self) -> Option<u64> {
        let call = self.call.as_ref()?;
        if let Some(ms) = call.duration {
            return Some(ms);
        }
        let ended = call.ended_timestamp?;
        let ms = (ended - self.timestamp).num_milliseconds();
        Some(ms.max(0) as u64)
    }

    /// Whether the call this system message belongs to has already ended.
    pub fn call_ended(&self) -> bool {
        self.call
            .as_ref()
            .is_some_and(|c| c.ended_timestamp.is_some() || c.duration.is_some())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Reaction {
    pub count: u32,
    /// Whether the current user reacted with this emoji.
    #[serde(rename = "me")]
    pub me: bool,
    pub emoji: ReactionEmoji,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReactionEmoji {
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub id: Option<u64>,
    pub name: Option<String>,
    pub animated: bool,
}

impl ReactionEmoji {
    /// How the emoji is displayed / keyed: a unicode emoji is its text, a
    /// custom emoji is `name:id`.
    pub fn key(&self) -> String {
        match (self.id, self.name.as_deref()) {
            (Some(id), Some(name)) => format!("{name}:{id}"),
            (Some(id), None) => id.to_string(),
            (None, Some(name)) => name.to_string(),
            (None, None) => String::new(),
        }
    }

    pub fn display(&self) -> String {
        match (self.id, self.name.as_deref()) {
            (None, Some(name)) => name.to_string(),
            (Some(_), Some(name)) => format!(":{name}:"),
            (Some(id), None) => format!(":{id}:"),
            (None, None) => "?".to_string(),
        }
    }

    pub fn image_url(&self) -> Option<String> {
        let id = self.id?;
        let ext = if self.animated { "gif" } else { "png" };
        Some(format!("https://cdn.discordapp.com/emojis/{id}.{ext}?size=64"))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MessageReference {
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub channel_id: Option<u64>,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub guild_id: Option<u64>,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub message_id: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Attachment {
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    pub filename: String,
    pub url: String,
    pub proxy_url: Option<String>,
    pub size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub content_type: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Embed {
    /// Embed type: `rich`, `image`, `video`, `gifv`, `article`, `link`, ...
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub color: Option<u32>,
    pub image: Option<EmbedImage>,
    pub thumbnail: Option<EmbedImage>,
    pub author: Option<EmbedAuthor>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct EmbedImage {
    pub url: Option<String>,
    pub proxy_url: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct EmbedAuthor {
    pub name: Option<String>,
    pub icon_url: Option<String>,
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_system_message_parses_and_computes_duration() {
        let raw = r#"{
            "id": "950000000000000001",
            "channel_id": "940000000000000001",
            "author": {"id": "800000000000000001", "username": "aetherian", "discriminator": "0"},
            "content": "",
            "timestamp": "2026-12-24T18:04:00.000Z",
            "type": 3,
            "call": {
                "participants": ["800000000000000001", "800000000000000101"],
                "ended_timestamp": "2026-12-24T18:04:03.250Z"
            }
        }"#;
        let m: Message = serde_json::from_str(raw).expect("call message parses");
        assert!(m.is_call());
        assert!(!m.is_normal());
        let call = m.call.as_ref().expect("call object");
        assert_eq!(call.participants, vec![800_000_000_000_000_001, 800_000_000_000_000_101]);
        assert!(m.call_ended());
        assert_eq!(m.call_duration_ms(), Some(3250));
    }

    #[test]
    fn active_call_message_has_no_duration_and_accepts_direct_duration() {
        let active: Message = serde_json::from_str(
            r#"{
                "id": "1",
                "channel_id": "2",
                "author": {"id": "3", "username": "a", "discriminator": "0"},
                "content": "",
                "timestamp": "2026-12-24T18:04:00.000Z",
                "type": 3,
                "call": {"participants": ["3"], "ended_timestamp": null}
            }"#,
        )
        .unwrap();
        assert!(!active.call_ended());
        assert_eq!(active.call_duration_ms(), None);

        let direct: Message = serde_json::from_str(
            r#"{
                "id": "1",
                "channel_id": "2",
                "author": {"id": "3", "username": "a", "discriminator": "0"},
                "content": "",
                "timestamp": "2026-12-24T18:04:00.000Z",
                "type": 3,
                "call": {"participants": ["3"], "duration": 12000}
            }"#,
        )
        .unwrap();
        assert_eq!(direct.call_duration_ms(), Some(12000));
    }
}
