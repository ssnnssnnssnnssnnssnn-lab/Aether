//! Full user profile from `GET /users/{id}/profile` (what the official client
//! calls when opening a profile popout or a DM profile panel).

use serde::Deserialize;

use crate::snowflake::de_snowflake;
use crate::user::User;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct UserProfile {
    /// Complete user record (banner, accent_color, bio, pronouns, … — richer
    /// than the partial user objects in READY/GUILD_CREATE).
    pub user: Option<User>,
    pub user_profile: Option<ProfileDetails>,
    pub connected_accounts: Vec<ConnectedAccount>,
    pub mutual_guilds: Vec<MutualGuild>,
    pub mutual_friends: Vec<User>,
    pub mutual_friends_count: Option<u32>,
    pub premium_type: Option<u32>,
    pub premium_since: Option<String>,
    pub badges: Vec<Badge>,
    pub legacy_username: Option<String>,
    pub application: Option<ProfileApplication>,
    // Older/alternate top-level fallbacks.
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub accent_color: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProfileDetails {
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub accent_color: Option<u32>,
    pub banner: Option<String>,
    pub theme_colors: Option<Vec<u32>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ConnectedAccount {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    pub name: String,
    pub verified: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MutualGuild {
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    pub nick: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Badge {
    pub id: String,
    pub description: String,
    #[serde(default)]
    pub simple_icon_url: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProfileApplication {
    #[serde(default)]
    pub id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub verified: bool,
}

impl UserProfile {
    fn nonempty(s: Option<&str>) -> Option<String> {
        s.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
    }

    /// Bio: `user_profile.bio`, falling back to top-level `bio` and the
    /// embedded user's `bio`.
    pub fn bio(&self) -> Option<String> {
        let details = self
            .user_profile
            .as_ref()
            .and_then(|d| Self::nonempty(d.bio.as_deref()));
        details
            .or_else(|| Self::nonempty(self.bio.as_deref()))
            .or_else(|| Self::nonempty(self.user.as_ref().and_then(|u| u.bio.as_deref())))
    }

    pub fn pronouns(&self) -> Option<String> {
        let details = self
            .user_profile
            .as_ref()
            .and_then(|d| Self::nonempty(d.pronouns.as_deref()));
        details
            .or_else(|| Self::nonempty(self.pronouns.as_deref()))
            .or_else(|| Self::nonempty(self.user.as_ref().and_then(|u| u.pronouns.as_deref())))
    }

    pub fn accent_color(&self) -> Option<u32> {
        self.user_profile
            .as_ref()
            .and_then(|d| d.accent_color)
            .or(self.accent_color)
            .or_else(|| self.user.as_ref().and_then(|u| u.accent_color))
    }

    /// Banner hash (animated banners start with `a_`).
    pub fn banner(&self) -> Option<String> {
        self.user_profile
            .as_ref()
            .and_then(|d| Self::nonempty(d.banner.as_deref()))
            .or_else(|| Self::nonempty(self.user.as_ref().and_then(|u| u.banner.as_deref())))
    }

    pub fn banner_url(&self, user_id: u64) -> Option<String> {
        let hash = self.banner()?;
        Some(format!(
            "https://cdn.discordapp.com/banners/{user_id}/{hash}.png?size=600"
        ))
    }

    pub fn mutual_friends_count(&self) -> usize {
        self.mutual_friends_count
            .map(|c| c as usize)
            .unwrap_or(self.mutual_friends.len())
            .max(self.mutual_friends.len())
    }

    pub fn is_nitro(&self) -> bool {
        self.premium_type.unwrap_or(0) > 0
    }
}
