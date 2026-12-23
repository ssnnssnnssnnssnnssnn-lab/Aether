use serde::Deserialize;

use crate::channel::Channel;
use crate::snowflake::{de_bitfield, de_opt_snowflake, de_snowflake};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Guild {
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    pub name: String,
    pub icon: Option<String>,
    /// Owner user id (only owners can delete other members' messages without
    /// MANAGE_MESSAGES; owners bypass every permission check).
    #[serde(deserialize_with = "de_opt_snowflake")]
    pub owner_id: Option<u64>,
    pub roles: Vec<Role>,
    /// Present in `GUILD_CREATE` payloads.
    pub channels: Vec<Channel>,
    /// Total member count (the embedded `members` list can be partial).
    pub member_count: Option<u32>,
}

impl Guild {
    pub fn icon_url(&self, size: u32) -> Option<String> {
        self.icon.as_ref().map(|hash| {
            format!(
                "https://cdn.discordapp.com/icons/{}/{}?size={}",
                self.id, hash, size
            )
        })
    }

    /// Up to three leading initials for icon-less guilds.
    pub fn initials(&self) -> String {
        let words: Vec<&str> = self
            .name
            .split_whitespace()
            .filter(|w| !w.is_empty())
            .collect();
        if words.len() >= 2 {
            let mut out = String::new();
            for w in words.iter().take(3) {
                if let Some(c) = w.chars().next() {
                    out.push(c.to_ascii_uppercase());
                }
            }
            out
        } else {
            let mut chars = self.name.chars();
            match chars.next() {
                Some(c) => c.to_ascii_uppercase().to_string(),
                None => "?".to_string(),
            }
        }
    }

    /// Highest-position colored role the member has, if any.
    pub fn role_color(&self, role_ids: &[u64]) -> Option<u32> {
        let mut best: Option<&Role> = None;
        for r in &self.roles {
            if r.color.unwrap_or(0) != 0 && role_ids.contains(&r.id) {
                best = match best {
                    Some(b) if b.position >= r.position => Some(b),
                    _ => Some(r),
                };
            }
        }
        best.map(|r| r.color.unwrap_or(0))
    }

    pub fn role_name(&self, id: u64) -> Option<&str> {
        self.roles.iter().find(|r| r.id == id).map(|r| r.name.as_str())
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Role {
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    pub name: String,
    pub color: Option<u32>,
    pub position: i32,
    pub hoist: bool,
    /// Permission bitfield (Discord sends it as a decimal string).
    #[serde(deserialize_with = "de_bitfield")]
    pub permissions: u64,
}
