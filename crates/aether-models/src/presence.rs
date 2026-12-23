use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PresenceStatus {
    #[default]
    Offline,
    Online,
    Idle,
    Dnd,
    /// Only ever set by yourself (gateway op 3); other clients see you as
    /// offline. The official client keeps it as a distinct status value.
    Invisible,
}

impl PresenceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            PresenceStatus::Offline => "offline",
            PresenceStatus::Online => "online",
            PresenceStatus::Idle => "idle",
            PresenceStatus::Dnd => "dnd",
            PresenceStatus::Invisible => "invisible",
        }
    }

    pub fn is_online(self) -> bool {
        !matches!(self, PresenceStatus::Offline | PresenceStatus::Invisible)
    }

    pub fn label(self) -> &'static str {
        match self {
            PresenceStatus::Offline => "Offline",
            PresenceStatus::Online => "Online",
            PresenceStatus::Idle => "Idle",
            PresenceStatus::Dnd => "Do Not Disturb",
            PresenceStatus::Invisible => "Invisible",
        }
    }
}

/// Custom status (gateway activity type 4): free text plus an optional emoji
/// (custom emoji id or a unicode character in `name`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomStatus {
    pub text: Option<String>,
    pub emoji: Option<ActivityEmoji>,
}

impl CustomStatus {
    /// "😀 text" / "😀" / "text"; `None` when empty.
    pub fn line(&self) -> Option<String> {
        let emoji = self.emoji.as_ref().and_then(|e| e.display());
        let text = self.text.as_deref().map(str::trim).filter(|t| !t.is_empty());
        match (emoji, text) {
            (Some(e), Some(t)) => Some(format!("{e} {t}")),
            (Some(e), None) => Some(e),
            (None, Some(t)) => Some(t.to_string()),
            (None, None) => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ActivityEmoji {
    pub name: Option<String>,
    pub id: Option<String>,
    pub animated: bool,
}

impl ActivityEmoji {
    /// Unicode glyph for unicode emojis, or the `:name:` placeholder for
    /// custom emojis (the image itself is available via [`Self::image_url`]).
    pub fn display(&self) -> Option<String> {
        match (&self.name, &self.id) {
            (Some(name), None) => Some(name.clone()),
            (Some(name), Some(_)) => Some(format!(":{name}:")),
            (None, Some(id)) => Some(format!(":{}:", &id[..id.len().min(8)])),
            (None, None) => None,
        }
    }

    /// `https://cdn.discordapp.com/emojis/{id}.png` for custom emojis.
    pub fn image_url(&self) -> Option<String> {
        let id = self.id.as_deref()?;
        if id.is_empty() {
            return None;
        }
        let ext = if self.animated { "gif" } else { "png" };
        Some(format!("https://cdn.discordapp.com/emojis/{id}.{ext}?size=48"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ActivityAssets {
    pub large_image: Option<String>,
    pub large_text: Option<String>,
    pub small_image: Option<String>,
    pub small_text: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ActivityTimestamps {
    /// Unix milliseconds.
    pub start: Option<u64>,
    pub end: Option<u64>,
}

/// A rich presence activity (Playing / Streaming / Listening / Watching /
/// Competing). The parseable subset of Discord's activity object that the UI
/// uses.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Activity {
    /// 0 Playing, 1 Streaming, 2 Listening, 3 Watching, 5 Competing.
    #[serde(rename = "type")]
    pub kind: u8,
    pub name: String,
    pub details: Option<String>,
    pub state: Option<String>,
    pub url: Option<String>,
    pub application_id: Option<String>,
    pub assets: Option<ActivityAssets>,
    pub timestamps: Option<ActivityTimestamps>,
    pub emoji: Option<ActivityEmoji>,
    pub sync_id: Option<String>,
    pub flags: Option<u64>,
}

impl Activity {
    pub fn is_spotify(&self) -> bool {
        self.kind == 2 && self.name.eq_ignore_ascii_case("spotify")
    }

    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            1 => "Streaming",
            2 => "Listening to",
            3 => "Watching",
            5 => "Competing in",
            _ => "Playing",
        }
    }

    /// One-line status, e.g. "Playing Visual Studio Code" or
    /// "Listening to Spotify".
    pub fn line(&self) -> String {
        if self.is_spotify() {
            "Listening to Spotify".to_string()
        } else {
            format!("{} {}", self.kind_label(), self.name)
        }
    }

    /// Uppercase section heading used on profile cards, following Discord's
    /// wording: PLAYING A GAME, LISTENING TO SPOTIFY, WATCHING, STREAMING…
    pub fn section_heading(&self) -> &'static str {
        if self.is_spotify() {
            "LISTENING TO SPOTIFY"
        } else {
            match self.kind {
                1 => "STREAMING",
                2 => "LISTENING TO",
                3 => "WATCHING",
                5 => "COMPETING IN",
                _ => "PLAYING A GAME",
            }
        }
    }

    fn asset_url(&self, image: &str) -> Option<String> {
        if image.is_empty() {
            return None;
        }
        if let Some(rest) = image.strip_prefix("spotify:") {
            return Some(format!("https://i.scdn.co/image/{rest}"));
        }
        if let Some(rest) = image.strip_prefix("mp:external/") {
            // mp:external/<hash>/https/<host>/<path>
            if let Some(idx) = rest.find("/https/") {
                return Some(format!("https://{}", &rest[idx + 7..]));
            }
            return None;
        }
        if image.starts_with("http://") || image.starts_with("https://") {
            return Some(image.to_string());
        }
        // External CDN prefixes we can't resolve directly (twitch:, youtube:,
        // twitter: …) are skipped rather than requesting a broken URL.
        if image.contains(':') {
            return None;
        }
        let app = self.application_id.as_deref()?;
        Some(format!("https://cdn.discordapp.com/app-assets/{app}/{image}.png"))
    }

    pub fn large_image_url(&self) -> Option<String> {
        let assets = self.assets.as_ref()?;
        self.asset_url(assets.large_image.as_deref()?)
    }

    /// Small badge image (e.g. the little app icon on Spotify, or the small
    /// overlay on game icons). Custom emoji ids can also land here.
    pub fn small_image_url(&self) -> Option<String> {
        let assets = self.assets.as_ref()?;
        let small = assets.small_image.as_deref()?;
        if let Some(url) = self.asset_url(small) {
            return Some(url);
        }
        // small_image can also be a raw emoji id
        if !small.contains(':') {
            return Some(format!("https://cdn.discordapp.com/emojis/{small}.png?size=48"));
        }
        None
    }

    pub fn large_text(&self) -> Option<&str> {
        self.assets.as_ref().and_then(|a| a.large_text.as_deref())
    }

    /// Progress / elapsed label for the presence card.
    pub fn time_label(&self, now_ms: u64) -> Option<String> {
        let ts = self.timestamps.as_ref()?;
        let fmt = |ms: u64| -> String {
            let s = ms / 1000;
            let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
            if h > 0 {
                format!("{h}:{m:02}:{sec:02}")
            } else {
                format!("{m}:{sec:02}")
            }
        };
        match (ts.start, ts.end) {
            (Some(start), Some(end)) if end > start && self.is_spotify() => {
                let pos = now_ms.saturating_sub(start).min(end - start);
                Some(format!("{} / {}", fmt(pos), fmt(end - start)))
            }
            (Some(start), _) if now_ms > start => Some(format!("{} elapsed", fmt(now_ms - start))),
            (Some(start), Some(end)) if end > start => {
                Some(format!("{} / {}", fmt(now_ms.saturating_sub(start).min(end - start)), fmt(end - start)))
            }
            _ => None,
        }
    }

    /// Text lines shown next to the image on the profile card:
    /// (title, details, state, time).
    pub fn card_lines(&self, now_ms: u64) -> (String, Option<String>, Option<String>, Option<String>) {
        let title = if self.is_spotify() {
            "Spotify".to_string()
        } else {
            self.name.clone()
        };
        let details = self.details.clone().filter(|s| !s.is_empty());
        let state = self.state.clone().filter(|s| !s.is_empty());
        let time = self.time_label(now_ms);
        (title, details, state, time)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Presence {
    pub status: PresenceStatus,
    /// Optional custom status (text + emoji).
    pub custom_status: Option<CustomStatus>,
    /// Rich activities (custom status excluded), in Discord's order.
    pub activities: Vec<Activity>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invisible_is_offline_for_grouping_but_keeps_its_own_wire_value() {
        assert!(!PresenceStatus::Invisible.is_online());
        assert!(PresenceStatus::Dnd.is_online());
        assert!(PresenceStatus::Idle.is_online());
        assert_eq!(PresenceStatus::Invisible.as_str(), "invisible");
        assert_eq!(PresenceStatus::Invisible.label(), "Invisible");
        assert_eq!(PresenceStatus::Dnd.label(), "Do Not Disturb");
        let json = serde_json::to_string(&PresenceStatus::Invisible).unwrap();
        assert_eq!(json, "\"invisible\"");
    }
}
