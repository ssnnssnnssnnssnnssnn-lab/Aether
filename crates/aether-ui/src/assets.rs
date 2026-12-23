//! Bundled official Discord assets extracted from the desktop/web client:
//! - the full default emoji set (1940 emojis, 2361 shortcodes, 8 categories;
//!   72px PNGs rasterised from the client's SVG emoji files), and
//! - the 14 default sticker packs (361 animated stickers as 160px animated
//!   WebP: official APNG stickers keep their native frame delays, official
//!   Lottie stickers are rendered frame-by-frame with lottie-web and encoded
//!   with per-frame delays).
//!
//! Images are embedded into the binary by `build.rs` and referenced through
//! `bundle://…` URLs that [`crate::textures::TextureStore`] resolves without
//! touching the network.

use std::collections::HashMap;
use std::sync::OnceLock;

use eframe::egui::ColorImage;
use serde::Deserialize;

include!(concat!(env!("OUT_DIR"), "/bundled_assets.rs"));

#[derive(Deserialize)]
pub struct EmojiManifest {
    pub categories: Vec<EmojiCategory>,
}

#[derive(Deserialize)]
pub struct EmojiCategory {
    pub id: String,
    pub name: String,
    pub emojis: Vec<EmojiEntry>,
}

#[derive(Deserialize, Clone)]
pub struct EmojiEntry {
    /// Discord names / aliases, the first one is the primary shortcode.
    pub names: Vec<String>,
    /// The unicode emoji itself.
    pub unicode: String,
    /// Bundled PNG file name inside `assets/emoji`.
    pub file: String,
}

#[derive(Deserialize)]
pub struct StickerManifest {
    pub packs: Vec<StickerPack>,
}

#[derive(Deserialize, Clone)]
pub struct StickerPack {
    pub id: String,
    pub name: String,
    pub description: String,
    pub stickers: Vec<Sticker>,
}

#[derive(Deserialize, Clone)]
pub struct Sticker {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tags: String,
    /// Discord sticker format: 2 = APNG, 3 = Lottie (animated WebP here).
    pub format: u8,
    /// Bundled file name inside `assets/stickers` (animated WebP).
    pub file: String,
}

pub fn emoji_categories() -> &'static [EmojiCategory] {
    static CATS: OnceLock<Vec<EmojiCategory>> = OnceLock::new();
    CATS.get_or_init(|| {
        serde_json::from_str::<EmojiManifest>(include_str!("../assets/emoji.json"))
            .map(|m| m.categories)
            .unwrap_or_default()
    })
}

fn emoji_name_index() -> &'static HashMap<String, &'static EmojiEntry> {
    static MAP: OnceLock<HashMap<String, &'static EmojiEntry>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m: HashMap<String, &'static EmojiEntry> = HashMap::new();
        for c in emoji_categories() {
            for e in &c.emojis {
                for n in &e.names {
                    m.entry(n.to_lowercase()).or_insert(e);
                }
            }
        }
        m
    })
}

/// `:shortcode:` (without colons) → unicode emoji across every Discord alias.
pub fn shortcode_to_unicode(name: &str) -> Option<&'static str> {
    emoji_name_index()
        .get(&name.to_lowercase())
        .map(|e| e.unicode.as_str())
}

pub fn sticker_packs() -> &'static [StickerPack] {
    static PACKS: OnceLock<Vec<StickerPack>> = OnceLock::new();
    PACKS.get_or_init(|| {
        serde_json::from_str::<StickerManifest>(include_str!("../assets/stickers.json"))
            .map(|m| m.packs)
            .unwrap_or_default()
    })
}

pub fn find_sticker(id: &str) -> Option<&'static Sticker> {
    static IDX: OnceLock<HashMap<&'static str, &'static Sticker>> = OnceLock::new();
    let idx = IDX.get_or_init(|| {
        let mut m = HashMap::new();
        for p in sticker_packs() {
            for s in &p.stickers {
                m.insert(s.id.as_str(), s);
            }
        }
        m
    });
    idx.get(id).copied()
}

fn emoji_unicode_index() -> &'static HashMap<String, &'static EmojiEntry> {
    static IDX: OnceLock<HashMap<String, &'static EmojiEntry>> = OnceLock::new();
    IDX.get_or_init(|| {
        let mut m: HashMap<String, &'static EmojiEntry> = HashMap::new();
        for c in emoji_categories() {
            for e in &c.emojis {
                m.entry(e.unicode.clone()).or_insert(e);
                // Variation selector-16 is optional in reactions / typed text.
                let stripped = e.unicode.replace('\u{fe0f}', "");
                m.entry(stripped).or_insert(e);
            }
        }
        m
    })
}

/// Resolve a unicode emoji (as typed, sent in a reaction, or picked) to its
/// bundled entry so it can be painted as the official PNG sprite.
pub fn emoji_for_unicode(unicode: &str) -> Option<&'static EmojiEntry> {
    let idx = emoji_unicode_index();
    idx.get(unicode)
        .or_else(|| idx.get(&unicode.replace('\u{fe0f}', "")))
        .copied()
}

/// Image source for a message's `sticker_items` entry: bundled animated WebP
/// for the official default stickers, Discord's media CDN for custom guild
/// stickers (APNG / PNG, animated when the CDN returns an APNG). Lottie
/// stickers outside the bundled default packs have no static URL and return
/// `None` (the message then falls back to the sticker name).
pub fn sticker_render_url(item: &aether_models::StickerItem) -> Option<String> {
    if find_sticker(&item.id).is_some() {
        return Some(sticker_url(&item.id));
    }
    match item.format_type {
        // Official format types: 1 = PNG, 2 = APNG, 3 = Lottie, 4 = GIF.
        // The media CDN serves PNG/APNG as `.png` and GIF stickers as `.gif`.
        4 => Some(format!(
            "https://media.discordapp.net/stickers/{}.gif?size=160",
            item.id
        )),
        0 | 1 | 2 => Some(format!(
            "https://media.discordapp.net/stickers/{}.png?size=160",
            item.id
        )),
        // Lottie stickers are served as JSON and rasterized client-side.
        3 => Some(format!(
            "https://media.discordapp.net/stickers/{}.json?size=160",
            item.id
        )),
        _ => None,
    }
}

/// CDN URL for a custom guild emoji token (`<:name:id>` / `<a:name:id>`).
pub fn custom_emoji_url(id: &str, animated: bool) -> String {
    format!(
        "https://cdn.discordapp.com/emojis/{}.{}?size=64",
        id,
        if animated { "gif" } else { "png" }
    )
}

/// `bundle://` URL for an emoji PNG.
pub fn emoji_url(file: &str) -> String {
    format!("bundle://emoji/{file}")
}

/// `bundle://` URL for a bundled sticker (animated WebP from the manifest).
pub fn sticker_url(id: &str) -> String {
    match find_sticker(id) {
        Some(s) => format!("bundle://stickers/{}", s.file),
        None => format!("bundle://stickers/{id}.webp"),
    }
}

/// Official client's default group DM avatar selection: one of the 8 bundled
/// colored group tiles, indexed by the channel snowflake's timestamp modulo 8
/// (`getChannelIconURL` → `DEFAULT_GROUP_DM_AVATARS[extractTimestamp(id) %
/// length]`). Used when a group DM has no custom channel icon and is not drawn
/// as a two-recipient diagonal facepile.
pub fn group_dm_avatar_url(channel_id: u64) -> String {
    let timestamp = (channel_id >> 22).saturating_add(1_420_070_400_000);
    format!("bundle://group_dm/{}.png", timestamp % 8)
}

pub fn is_bundle_url(url: &str) -> bool {
    url.starts_with("bundle://")
}

/// Resolve a `bundle://…` URL to its embedded PNG bytes.
pub fn bundled_bytes(url: &str) -> Option<&'static [u8]> {
    let rel = url.strip_prefix("bundle://")?;
    BUNDLED
        .binary_search_by(|(k, _)| k.cmp(&rel))
        .ok()
        .map(|i| BUNDLED[i].1)
}

/// Decode a bundled PNG into an egui image at native size (emoji 72px).
/// Returns `None` for non-bundle or unknown URLs.
pub fn load_bundle_image(url: &str) -> Option<ColorImage> {
    let bytes = bundled_bytes(url)?;
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        &rgba.into_raw(),
    ))
}

/// Decode a bundled asset into an [`aether_cache::Animation`]: emoji come back
/// as a still image, stickers as their full animated frame sequence (animated
/// WebP). Returns `None` for non-bundle or unknown URLs.
pub fn load_bundle_animation(url: &str) -> Option<aether_cache::Animation> {
    let bytes = bundled_bytes(url)?;
    aether_cache::decode_animation(bytes, 160).ok()
}

/// Search the emoji set by shortcode substring (or literal unicode).
pub fn search_emojis(query: &str, limit: usize) -> Vec<&'static EmojiEntry> {
    let raw = query.trim();
    let q = raw.to_lowercase().replace(' ', "_");
    if q.is_empty() {
        return Vec::new();
    }
    let mut prefix: Vec<&'static EmojiEntry> = Vec::new();
    let mut contains: Vec<&'static EmojiEntry> = Vec::new();
    for c in emoji_categories() {
        for e in &c.emojis {
            let hit_prefix = e.names.iter().any(|n| n.to_lowercase().starts_with(&q));
            let hit_any = hit_prefix
                || (!raw.is_empty() && e.unicode.contains(raw))
                || (q.chars().count() >= 2
                    && e.names.iter().any(|n| n.to_lowercase().contains(&q)));
            if hit_prefix {
                prefix.push(e);
            } else if hit_any {
                contains.push(e);
            }
        }
    }
    prefix.extend(contains);
    prefix.truncate(limit);
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundles_the_full_default_emoji_set() {
        let cats = emoji_categories();
        assert_eq!(cats.len(), 8);
        let total: usize = cats.iter().map(|c| c.emojis.len()).sum();
        assert_eq!(total, 1940);
        assert_eq!(cats[0].id, "people");
        assert_eq!(cats[7].id, "flags");
        // Every emoji has its PNG embedded and decodable.
        for e in cats[0].emojis.iter().take(5) {
            let url = emoji_url(&e.file);
            let bytes = bundled_bytes(&url).expect("bundled emoji png");
            assert!(bytes.len() > 100);
            let img = load_bundle_image(&url).expect("decode emoji png");
            assert_eq!(img.size, [72, 72]);
        }
        // Aliases resolve to the same unicode emoji.
        assert_eq!(shortcode_to_unicode("grinning"), Some("\u{1F600}"));
        assert_eq!(shortcode_to_unicode("grinning_face"), Some("\u{1F600}"));
        assert_eq!(shortcode_to_unicode("+1"), Some("\u{1F44D}"));
        assert!(shortcode_to_unicode("definitely_not_a_real_shortcode").is_none());
        let hits = search_emojis("rocket", 5);
        assert!(hits.iter().any(|e| e.names.iter().any(|n| n == "rocket")));
    }

    #[test]
    fn bundles_all_default_sticker_packs() {
        let packs = sticker_packs();
        assert_eq!(packs.len(), 14);
        let total: usize = packs.iter().map(|p| p.stickers.len()).sum();
        assert_eq!(total, 361);
        let wumpus = packs.iter().find(|p| p.name == "Wumpus Beyond").expect("wumpus");
        assert_eq!(wumpus.stickers.len(), 31);
        for (i, s) in wumpus.stickers.iter().enumerate() {
            let url = sticker_url(&s.id);
            assert_eq!(url, format!("bundle://stickers/{}.webp", s.id));
            let bytes = bundled_bytes(&url).expect("bundled sticker webp");
            assert!(bytes.len() > 500);
            if i < 4 {
                let anim = load_bundle_animation(&url).expect("sticker decode");
                assert_eq!(anim.frames[0].size, [160, 160]);
                assert!(anim.is_animated(), "{} should animate", s.name);
                assert_eq!(anim.frames.len(), anim.delays_ms.len());
                assert!(anim.total_ms() >= 500);
            }
        }
        // A Lottie sticker (Mallow Happy: 60 fps, 120 frames / 2 s) comes back
        // as a 24 fps animated WebP with real frame progression.
        let mallow = find_sticker("796140620111544330").expect("mallow happy");
        assert_eq!(mallow.format, 3);
        let anim = load_bundle_animation(&sticker_url("796140620111544330")).expect("mallow decode");
        assert_eq!(anim.frames.len(), 48);
        assert_eq!(anim.total_ms(), 2000);
        // A looping animation returns to its opening pose at the half-way
        // frame, but intermediate frames are real distinct drawings.
        assert!(anim.frames.iter().skip(1).any(|f| f != &anim.frames[0]));
        assert_ne!(anim.frames[0], anim.frames[12]);
        // An APNG sticker keeps its native timing: Cursed's 50 zero-delay
        // frames play at Blink's 100 ms default (5 s total); the WebP encoder
        // may merge consecutive identical frames while preserving the delay.
        let cursed = load_bundle_animation(&sticker_url("1228092333061443654")).expect("cursed decode");
        assert!(cursed.frames.len() >= 40, "got {}", cursed.frames.len());
        assert_eq!(cursed.total_ms(), 5000);
        assert!(find_sticker(&wumpus.stickers[0].id).is_some());
        assert!(find_sticker("0").is_none());
        // Default stickers render from the bundle; custom static/APNG stickers
        // resolve through the media CDN (original APNG when animated);
        // unknown Lottie stickers return None.
        let bundled = aether_models::StickerItem {
            id: wumpus.stickers[0].id.clone(),
            name: wumpus.stickers[0].name.clone(),
            format_type: wumpus.stickers[0].format,
        };
        assert_eq!(
            sticker_render_url(&bundled).as_deref(),
            Some(sticker_url(&bundled.id).as_str())
        );
        let custom = aether_models::StickerItem {
            id: "123".into(),
            name: "custom".into(),
            format_type: 2,
        };
        assert!(sticker_render_url(&custom)
            .unwrap()
            .starts_with("https://media.discordapp.net/stickers/123.png"));
        let custom_gif = aether_models::StickerItem {
            id: "123".into(),
            name: "gif sticker".into(),
            format_type: 4,
        };
        assert!(sticker_render_url(&custom_gif)
            .unwrap()
            .starts_with("https://media.discordapp.net/stickers/123.gif"));
        let custom_lottie = aether_models::StickerItem {
            format_type: 3,
            ..custom
        };
        assert!(sticker_render_url(&custom_lottie)
            .unwrap()
            .ends_with(".json?size=160"));
    }

    #[test]
    fn unicode_lookup_matches_bundled_sprites() {
        let thumbs = emoji_for_unicode("\u{1F44D}").expect("thumbs up");
        assert_eq!(thumbs.file, "1f44d.png");
        assert_eq!(emoji_url(&thumbs.file), "bundle://emoji/1f44d.png");
        // Variation selector-16 is tolerated (reactions often include it).
        let heart = emoji_for_unicode("\u{2764}\u{FE0F}").expect("red heart");
        assert_eq!(emoji_for_unicode("\u{2764}").map(|e| &e.file), Some(&heart.file));
        assert!(emoji_for_unicode("not an emoji").is_none());
    }

    #[test]
    fn bundles_official_default_group_dm_avatars() {
        // All 8 official default group DM tiles are embedded and decodable;
        // the channel snowflake timestamp picks the index modulo 8.
        for i in 0..8u64 {
            let url = format!("bundle://group_dm/{i}.png");
            let bytes = bundled_bytes(&url).expect("bundled group dm avatar");
            assert!(bytes.len() > 100);
            let img = load_bundle_image(&url).expect("decode group dm avatar");
            assert_eq!(img.size, [96, 96]);
        }
        // Snowflake id 1 has timestamp 0 => Discord epoch (divisible by 8);
        // incrementing the timestamp bits advances the tile index by one.
        assert_eq!(group_dm_avatar_url(1), "bundle://group_dm/0.png");
        assert_eq!(group_dm_avatar_url(1u64 << 22), "bundle://group_dm/1.png");
        let ids: std::collections::HashSet<String> =
            (0..64u64).map(|i| group_dm_avatar_url(i << 22)).collect();
        assert_eq!(ids.len(), 8);
    }
}
