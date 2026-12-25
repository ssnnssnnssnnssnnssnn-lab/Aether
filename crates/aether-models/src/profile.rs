//! Full user profile from `GET /users/{id}/profile` (what the official client
//! calls when opening a profile popout or a DM profile panel).

use serde::Deserialize;

use crate::snowflake::de_snowflake;
use crate::user::{AvatarDecorationData, DisplayNameStyles, User};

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
    /// Nitro profile theme colors `[primary, secondary]` (top-level fallback).
    pub theme_colors: Option<Vec<u32>>,
    /// Nitro avatar decoration (top-level fallback).
    pub avatar_decoration_data: Option<AvatarDecorationData>,
    /// Nitro Display Name Style (top-level fallback).
    pub display_name_styles: Option<DisplayNameStyles>,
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
    pub avatar_decoration_data: Option<AvatarDecorationData>,
    pub display_name_styles: Option<DisplayNameStyles>,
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

    /// Nitro profile theme colors `[primary, secondary]` from
    /// `user_profile.theme_colors` (or the top-level fallback). Only complete
    /// pairs enable the official profile gradient theme.
    pub fn theme_colors(&self) -> Option<[u32; 2]> {
        let pick = |v: &Option<Vec<u32>>| {
            v.as_ref().and_then(|colors| {
                if colors.len() >= 2 {
                    Some([colors[0], colors[1]])
                } else {
                    None
                }
            })
        };
        self.user_profile
            .as_ref()
            .and_then(|d| pick(&d.theme_colors))
            .or_else(|| pick(&self.theme_colors))
    }

    pub fn avatar_decoration_data(&self) -> Option<AvatarDecorationData> {
        self.user
            .as_ref()
            .and_then(|u| u.avatar_decoration_data.clone())
            .or_else(|| {
                self.user_profile
                    .as_ref()
                    .and_then(|d| d.avatar_decoration_data.clone())
            })
            .or_else(|| self.avatar_decoration_data.clone())
    }

    /// Nitro Display Name Style from the profile payload. Profile-specific
    /// fields (`user_profile`, top-level) are preferred over the embedded
    /// user record, which may be a stale copy from READY.
    pub fn display_name_styles(&self) -> Option<DisplayNameStyles> {
        self.user_profile
            .as_ref()
            .and_then(|d| d.display_name_styles.clone())
            .or_else(|| self.display_name_styles.clone())
            .or_else(|| {
                self.user
                    .as_ref()
                    .and_then(|u| u.display_name_styles.clone())
            })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_theme_colors_and_avatar_decoration_parse() {
        let profile: UserProfile = serde_json::from_str(
            r#"{
                "user": {
                    "id": "123456789012345678",
                    "username": "mr",
                    "avatar": "hash",
                    "avatar_decoration_data": { "asset": "a_decoasset", "sku_id": "999" }
                },
                "user_profile": {
                    "bio": "hi",
                    "theme_colors": [10906623, 7031429]
                },
                "premium_type": 2
            }"#,
        )
        .unwrap();
        assert_eq!(profile.theme_colors(), Some([0xa66bff, 0x6b4a85]));
        let user = profile.user.unwrap();
        assert_eq!(
            user.avatar_decoration_url(256).as_deref(),
            Some("https://cdn.discordapp.com/avatar-decoration-presets/a_decoasset.png?size=256&passthrough=false")
        );
    }

    #[test]
    fn display_name_styles_parse_from_user_and_profile_payloads() {
        let user: User = serde_json::from_str(
            r#"{
                "id": "123456789012345678",
                "username": "jolly",
                "display_name_styles": {
                    "font_id": 4,
                    "effect_id": 2,
                    "colors": [16752098, null, 10906623]
                }
            }"#,
        )
        .unwrap();
        let styles = user.display_name_styles.unwrap();
        assert_eq!(styles.font_id(), 4);
        assert_eq!(styles.effect_id(), 2);
        assert_eq!(styles.colors, vec![0xff9de2, 0xa66bff]);

        let profile: UserProfile = serde_json::from_str(
            r#"{
                "user": { "id": "123456789012345678", "username": "jolly" },
                "user_profile": {
                    "display_name_styles": { "font_id": 8, "effect_id": 5, "colors": [2949343] }
                }
            }"#,
        )
        .unwrap();
        let styles = profile.display_name_styles().unwrap();
        assert_eq!(styles.font_id(), 8);
        assert_eq!(styles.effect_id(), 5);
        assert_eq!(styles.colors, vec![2949343]);
    }
}
