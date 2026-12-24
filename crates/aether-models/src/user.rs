use serde::{Deserialize, Deserializer};

use crate::snowflake::de_snowflake;


#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AvatarDecorationData {
    /// CDN hash under `/avatar-decoration-presets/{asset}.png`.
    pub asset: Option<String>,
}

/// Nitro Display Name Style (`display_name_styles` on user objects /
/// `user_profile`). Raw API uses `font_id`, `effect_id`, `colors`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DisplayNameStyles {
    #[serde(alias = "fontId")]
    pub font_id: Option<u32>,
    #[serde(alias = "effectId")]
    pub effect_id: Option<u32>,
    #[serde(default, deserialize_with = "de_display_name_colors")]
    pub colors: Vec<u32>,
}

/// Raw `display_name_styles.colors` can contain nulls/non-color placeholders;
/// the official client filters them with `colors.filter(Number.isInteger)`.
fn de_display_name_colors<'de, D>(deserializer: D) -> Result<Vec<u32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Vec::<Option<u32>>::deserialize(deserializer).unwrap_or_default();
    Ok(raw
        .into_iter()
        .flatten()
        .filter(|c| *c <= 0xFF_FFFF)
        .collect())
}

impl DisplayNameStyles {
    pub fn font_id(&self) -> u32 {
        self.font_id.unwrap_or(11) // DEFAULT
    }

    pub fn effect_id(&self) -> u32 {
        self.effect_id.unwrap_or(1) // SOLID
    }

    pub fn has_effect(&self) -> bool {
        self.effect_id.is_some() || !self.colors.is_empty() || self.font_id.is_some()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct User {
    #[serde(deserialize_with = "de_snowflake")]
    pub id: u64,
    pub username: String,
    pub global_name: Option<String>,
    pub discriminator: Option<String>,
    pub avatar: Option<String>,
    /// Nitro avatar decoration (`avatar_decoration_data` in the user payload).
    pub avatar_decoration_data: Option<AvatarDecorationData>,
    /// Nitro Display Name Style (font / effect / colors).
    pub display_name_styles: Option<DisplayNameStyles>,
    pub banner: Option<String>,
    pub banner_color: Option<String>,
    pub accent_color: Option<u32>,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub bot: bool,
    /// Present on the current user from `/users/@me` and READY.
    pub email: Option<String>,
    pub phone: Option<String>,
    pub verified: bool,
    pub mfa_enabled: bool,
    pub premium_type: Option<u8>,
}

impl User {
    /// Name shown in chat / member list.
    pub fn display_name(&self) -> &str {
        self.global_name.as_deref().unwrap_or(&self.username)
    }

    /// `user#1234` style tag (legacy discriminators only).
    pub fn tag(&self) -> String {
        match self.discriminator.as_deref() {
            Some(d) if !d.is_empty() && d != "0" => format!("{}#{}", self.username, d),
            _ => self.username.clone(),
        }
    }

    pub fn avatar_url(&self, size: u32) -> Option<String> {
        self.avatar.as_ref().map(|hash| {
            format!(
                "https://cdn.discordapp.com/avatars/{}/{}?size={}",
                self.id, hash, size
            )
        })
    }

    /// Nitro avatar decoration overlay URL. Matches the official client's
    /// `getAvatarDecorationURL`: `/avatar-decoration-presets/{asset}.png` with
    /// `size` and `passthrough=false` query parameters.
    pub fn avatar_decoration_url(&self, size: u32) -> Option<String> {
        let asset = self.avatar_decoration_data.as_ref()?.asset.as_deref()?;
        if asset.is_empty() {
            return None;
        }
        Some(format!(
            "https://cdn.discordapp.com/avatar-decoration-presets/{asset}.png?size={size}&passthrough=false"
        ))
    }

    pub fn mention(&self) -> String {
        format!("<@{}>", self.id)
    }
}

/// One of Discord's five default-avatar accent colors, chosen by user id.
pub fn default_accent(id: u64) -> u32 {
    const COLORS: [u32; 5] = [0x5865f2, 0x3ba55d, 0xfaa81a, 0xed4245, 0x9b59b6];
    COLORS[(id as usize) % COLORS.len()]
}
