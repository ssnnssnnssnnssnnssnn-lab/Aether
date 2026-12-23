//! Discord relationship (friend / blocked / pending friend request), as
//! returned by `GET /users/@me/relationships` and the gateway's
//! `RELATIONSHIP_ADD` / `RELATIONSHIP_UPDATE` / `RELATIONSHIP_REMOVE` events.

use serde::Deserialize;

use crate::snowflake::de_snowflake;
use crate::user::User;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Relationship {
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    #[serde(rename = "type")]
    pub kind: u8,
    pub nickname: Option<String>,
    pub user: Option<User>,
    /// The target user has been ignored by the current user.
    pub user_ignored: bool,
    pub is_spam_request: bool,
    pub since: Option<String>,
}

pub const REL_NONE: u8 = 0;
pub const REL_FRIEND: u8 = 1;
pub const REL_BLOCKED: u8 = 2;
pub const REL_INCOMING: u8 = 3;
pub const REL_OUTGOING: u8 = 4;

impl Relationship {
    pub fn user(&self) -> Option<&User> {
        self.user.as_ref()
    }

    pub fn display_name(&self) -> String {
        if let Some(nick) = self.nickname.as_deref().filter(|n| !n.trim().is_empty()) {
            return nick.to_string();
        }
        self.user
            .as_ref()
            .map(|u| u.display_name().to_string())
            .unwrap_or_else(|| format!("User {}", self.id))
    }

    pub fn is_friend(&self) -> bool {
        self.kind == REL_FRIEND
    }

    pub fn is_incoming(&self) -> bool {
        self.kind == REL_INCOMING
    }

    pub fn is_outgoing(&self) -> bool {
        self.kind == REL_OUTGOING
    }

    pub fn is_blocked(&self) -> bool {
        self.kind == REL_BLOCKED
    }
}
