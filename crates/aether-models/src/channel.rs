use serde::Deserialize;

use crate::snowflake::{de_opt_snowflake, de_snowflake};
use crate::user::User;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Channel {
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub guild_id: Option<u64>,
    /// Discord's JSON field is `type` (0 text, 2 voice, 4 category, 5
    /// announcement, 1/3 DM/group DM, 15/16 forum, 13 stage…).
    #[serde(rename = "type")]
    pub kind: u8,
    /// Channel name. For a group DM this is the custom group name when set
    /// (`null`/empty means "use the recipients' names").
    #[serde(deserialize_with = "crate::snowflake::de_string_or_null")]
    pub name: String,
    /// Group DM custom icon hash (CDN path `/channel-icons/{id}/{icon}.png`).
    pub icon: Option<String>,
    pub topic: Option<String>,
    pub position: i32,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub parent_id: Option<u64>,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub owner_id: Option<u64>,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub last_message_id: Option<u64>,
    pub recipients: Vec<User>,
    /// Channel flags (1 << 17 = CHANNEL_OBFUSCATED: name is "___hidden___"
    /// because this account cannot view the channel).
    pub flags: u64,
    /// Threads only: archive state / auto-archive duration.
    pub thread_metadata: Option<ThreadMetadata>,
    /// Threads: number of messages sent in the thread.
    pub message_count: Option<u32>,
    /// Threads: number of members in the thread.
    pub member_count: Option<u32>,
    /// Present when the current user has joined this thread.
    pub thread_member: Option<ThreadMember>,
    /// Total messages ever sent (threads).
    pub total_message_sent: Option<u32>,
    /// Channel permission overwrites (role / member allow-deny bitfields).
    pub permission_overwrites: Vec<PermissionOverwrite>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct PermissionOverwrite {
    /// 0 = role, 1 = member.
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    #[serde(deserialize_with = "crate::snowflake::de_bitfield")]
    pub allow: u64,
    #[serde(deserialize_with = "crate::snowflake::de_bitfield")]
    pub deny: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ThreadMetadata {
    pub archived: bool,
    pub auto_archive_duration: u32,
    pub archive_timestamp: Option<String>,
    pub locked: bool,
    pub create_timestamp: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ThreadMember {
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub id: Option<u64>,
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub user_id: Option<u64>,
    pub join_timestamp: Option<String>,
    pub flags: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelKind {
    Text,
    Announcement,
    Voice,
    Dm,
    GroupDm,
    Category,
    Forum,
    Thread,
    Unknown,
}

impl Channel {
    pub fn kind(&self) -> ChannelKind {
        match self.kind {
            0 => ChannelKind::Text,
            5 => ChannelKind::Announcement,
            2 => ChannelKind::Voice,
            1 => ChannelKind::Dm,
            3 => ChannelKind::GroupDm,
            4 => ChannelKind::Category,
            15 | 16 => ChannelKind::Forum,
            // 10 announcement thread, 11 public thread, 12 private thread.
            10 | 11 | 12 => ChannelKind::Thread,
            _ => ChannelKind::Unknown,
        }
    }

    pub fn is_text(&self) -> bool {
        matches!(self.kind(), ChannelKind::Text | ChannelKind::Announcement)
    }

    pub fn is_thread(&self) -> bool {
        matches!(self.kind(), ChannelKind::Thread)
    }

    /// Thread is archived (read-only until unarchived); non-threads never are.
    pub fn is_archived(&self) -> bool {
        self.thread_metadata.as_ref().map(|m| m.archived).unwrap_or(false)
    }

    pub fn message_count(&self) -> u32 {
        self.message_count.or(self.total_message_sent).unwrap_or(0)
    }

    pub fn is_voice(&self) -> bool {
        // 2 = voice, 13 = stage channel (shown like voice in the sidebar).
        self.kind == 2 || self.kind == 13
    }

    pub fn is_category(&self) -> bool {
        self.kind == 4
    }

    pub fn is_dm(&self) -> bool {
        matches!(self.kind(), ChannelKind::Dm | ChannelKind::GroupDm)
    }

    /// Group DM detection: channel type 3 is authoritative, with a fallback
    /// for older/partial payloads that mark a multi-recipient private channel
    /// as type 1.
    pub fn is_group_dm(&self) -> bool {
        self.kind == 3 || (self.kind == 1 && self.recipients.len() > 2)
    }

    /// Custom group DM icon from the channel CDN, if the group has one.
    pub fn icon_url(&self, size: u32) -> Option<String> {
        if !self.is_group_dm() {
            return None;
        }
        let hash = self.icon.as_deref().filter(|h| !h.is_empty())?;
        Some(format!(
            "https://cdn.discordapp.com/channel-icons/{}/{hash}.png?size={size}",
            self.id
        ))
    }

    /// Members in a DM / group DM including ourselves. `recipients` normally
    /// excludes the current user, so the group member count is recipients + 1
    /// (without double-counting if a payload happens to include us).
    pub fn dm_member_count(&self, me_id: Option<u64>) -> usize {
        let others = self
            .recipients
            .iter()
            .filter(|u| Some(u.id) != me_id)
            .count();
        if me_id.is_some() {
            others + 1
        } else {
            others
        }
    }

    /// Discord obfuscates channels this account has no access to: their name
    /// becomes "___hidden___" and CHANNEL_OBFUSCATED (1 << 17) is set. The
    /// official client doesn't list them; neither do we.
    pub fn is_obfuscated(&self) -> bool {
        (self.flags & (1 << 17)) != 0 || self.name == "___hidden___"
    }

    /// What the sidebar displays. A one-to-one DM is named after its
    /// recipient; a group DM uses its custom name when set, otherwise the
    /// recipients' display names (Discord's default group naming).
    pub fn display_name(&self) -> String {
        if self.is_dm() {
            if self.is_group_dm() {
                let custom = self.name.trim();
                if !custom.is_empty() {
                    return custom.to_string();
                }
                let names: Vec<&str> = self
                    .recipients
                    .iter()
                    .map(|u| u.display_name())
                    .filter(|n| !n.is_empty())
                    .collect();
                if names.is_empty() {
                    return "Group DM".to_string();
                }
                return names.join(", ");
            }
            return self
                .recipients
                .first()
                .map(|u| u.display_name().to_string())
                .unwrap_or_else(|| {
                    if self.name.trim().is_empty() {
                        "Direct Message".to_string()
                    } else {
                        self.name.clone()
                    }
                });
        }
        self.name.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_discord_type_and_parent() {
        // Discord sends the channel kind as `"type"`, not `"kind"`; missing
        // that mapping turned categories into text channels and orphaned
        // every child channel (they were never shown in the sidebar).
        let cat: Channel = serde_json::from_str(
            r#"{"id":"10","type":4,"name":"talk","guild_id":"1","position":2,"parent_id":null}"#,
        )
        .unwrap();
        assert!(cat.is_category());
        assert_eq!(cat.parent_id, None);

        let text: Channel = serde_json::from_str(
            r#"{"id":"11","type":0,"name":"general","guild_id":"1","position":1,"parent_id":"10"}"#,
        )
        .unwrap();
        assert!(text.is_text());
        assert_eq!(text.parent_id, Some(10));

        let voice: Channel = serde_json::from_str(
            r#"{"id":"12","type":2,"name":"Voice","guild_id":"1","position":0,"parent_id":"10"}"#,
        )
        .unwrap();
        assert!(voice.is_voice());

        let stage: Channel = serde_json::from_str(
            r#"{"id":"13","type":13,"name":"Stage","guild_id":"1","parent_id":null}"#,
        )
        .unwrap();
        assert!(stage.is_voice());
    }

    #[test]
    fn parses_thread_channels_and_metadata() {
        let thread: Channel = serde_json::from_str(
            r#"{"id":"20","type":11,"guild_id":"1","parent_id":"11","owner_id":"5",
                "name":"bug report","last_message_id":"99","message_count":4,"member_count":2,
                "thread_metadata":{"archived":false,"auto_archive_duration":1440,"locked":false}}"#,
        )
        .unwrap();
        assert!(thread.is_thread());
        assert!(!thread.is_text());
        assert!(!thread.is_archived());
        assert_eq!(thread.parent_id, Some(11));
        assert_eq!(thread.message_count(), 4);
        assert_eq!(thread.thread_metadata.as_ref().unwrap().auto_archive_duration, 1440);

        let archived: Channel = serde_json::from_str(
            r#"{"id":"21","type":10,"name":"old","thread_metadata":{"archived":true}}"#,
        )
        .unwrap();
        assert!(archived.is_thread());
        assert!(archived.is_archived());
    }

    #[test]
    fn parses_group_dms_with_null_name_icon_and_recipient_display_names() {
        let g: Channel = serde_json::from_str(
            r#"{"id":"30","type":3,"name":null,"icon":"abc123",
                "recipients":[
                    {"id":"1","username":"alice","global_name":"Alice"},
                    {"id":"2","username":"bob","global_name":null}
                ]}"#,
        )
        .unwrap();
        assert!(g.is_dm());
        assert!(g.is_group_dm());
        assert_eq!(g.name, "");
        // Unnamed group DMs are titled with the recipients' display names.
        assert_eq!(g.display_name(), "Alice, bob");
        assert_eq!(
            g.icon_url(64).as_deref(),
            Some("https://cdn.discordapp.com/channel-icons/30/abc123.png?size=64")
        );
        // Recipients exclude ourselves, so group member count adds us back.
        assert_eq!(g.dm_member_count(Some(99)), 3);

        let mut named = g.clone();
        named.name = "design crew".into();
        assert_eq!(named.display_name(), "design crew");

        // Legacy/partial payload fallback: type 1 with >2 recipients is a group.
        let legacy = Channel {
            id: 31,
            kind: 1,
            recipients: vec![
                User { id: 1, ..Default::default() },
                User { id: 2, ..Default::default() },
                User { id: 3, ..Default::default() },
            ],
            ..Default::default()
        };
        assert!(legacy.is_group_dm());

        // One-to-one DM: recipient name, no group icon, 2 members with us.
        let dm: Channel = serde_json::from_str(
            r#"{"id":"40","type":1,"recipients":[{"id":"1","username":"alice"}]}"#,
        )
        .unwrap();
        assert!(!dm.is_group_dm());
        assert_eq!(dm.display_name(), "alice");
        assert!(dm.icon_url(64).is_none());
        assert_eq!(dm.dm_member_count(Some(99)), 2);
    }
}
