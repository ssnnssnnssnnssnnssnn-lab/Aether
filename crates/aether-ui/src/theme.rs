//! Runtime Discord theme palettes (Light, Ash, Dark, Onyx) and small
//! painting/layout helpers.
//!
//! Palette values are transcribed from the official desktop/web client
//! (build 698700, `952007.c35e970d024cff5f.css`):
//! - Light -> `.theme-light`
//! - Ash -> `.theme-dark`
//! - Dark -> `.theme-darker`
//! - Onyx -> `.theme-midnight`
//!
//! The 4 palettes are stored as constants and the active base theme lives in
//! one atomic index so every view can look up semantic tokens at paint time.

use std::sync::atomic::{AtomicU8, Ordering};

use eframe::egui::{
    self, Align2, Color32, Context, FontId, Id, Painter, Pos2, Rect, Sense, Stroke, TextStyle, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemePreference {
    Light,
    Ash,
    Dark,
    Onyx,
    System,
}

impl ThemePreference {
    pub const ALL: [ThemePreference; 5] = [
        ThemePreference::Light,
        ThemePreference::Ash,
        ThemePreference::Dark,
        ThemePreference::Onyx,
        ThemePreference::System,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemePreference::Light => "Light",
            ThemePreference::Ash => "Ash",
            ThemePreference::Dark => "Dark",
            ThemePreference::Onyx => "Onyx",
            ThemePreference::System => "Sync with computer",
        }
    }

    /// Resolve the concrete palette for a system preference. Official
    /// `themePreferenceForSystemTheme`: a light OS resolves to Light and a
    /// dark OS to Dark.
    pub fn base(self, system_dark: bool) -> ThemeBase {
        match self {
            ThemePreference::Light => ThemeBase::Light,
            ThemePreference::Ash => ThemeBase::Ash,
            ThemePreference::Dark => ThemeBase::Dark,
            ThemePreference::Onyx => ThemeBase::Onyx,
            ThemePreference::System => {
                if system_dark {
                    ThemeBase::Dark
                } else {
                    ThemeBase::Light
                }
            }
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            ThemePreference::Light => "light",
            ThemePreference::Ash => "ash",
            ThemePreference::Dark => "dark",
            ThemePreference::Onyx => "onyx",
            ThemePreference::System => "system",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Some(ThemePreference::Light),
            "ash" => Some(ThemePreference::Ash),
            "dark" => Some(ThemePreference::Dark),
            "onyx" => Some(ThemePreference::Onyx),
            "system" => Some(ThemePreference::System),
            _ => None,
        }
    }
}

impl Default for ThemePreference {
    fn default() -> Self {
        ThemePreference::Ash
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeBase {
    Light,
    Ash,
    Dark,
    Onyx,
}

impl Default for ThemeBase {
    fn default() -> Self {
        ThemeBase::Ash
    }
}

impl ThemeBase {
    pub const fn index(self) -> usize {
        match self {
            ThemeBase::Light => 0,
            ThemeBase::Ash => 1,
            ThemeBase::Dark => 2,
            ThemeBase::Onyx => 3,
        }
    }

    pub fn from_index(i: usize) -> Self {
        match i {
            0 => ThemeBase::Light,
            2 => ThemeBase::Dark,
            3 => ThemeBase::Onyx,
            _ => ThemeBase::Ash,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeBase::Light => "Light",
            ThemeBase::Ash => "Ash",
            ThemeBase::Dark => "Dark",
            ThemeBase::Onyx => "Onyx",
        }
    }

    pub fn is_dark(self) -> bool {
        !matches!(self, ThemeBase::Light)
    }

    pub fn as_key(self) -> &'static str {
        self.label().to_ascii_lowercase().leak()
    }
}

/// Resolved semantic colour tokens for one official theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub background_base_low: Color32,
    pub background_base_lower: Color32,
    pub background_base_lowest: Color32,
    pub background_surface_high: Color32,
    pub background_surface_higher: Color32,
    pub background_surface_highest: Color32,
    pub background_accent: Color32,
    pub background_secondary_alt: Color32,
    pub background_mod_muted: Color32,
    pub background_mod_normal: Color32,
    pub background_mod_subtle: Color32,
    pub background_mod_strong: Color32,
    pub chat_background: Color32,
    pub chat_background_default: Color32,
    pub channel_background: Color32,
    pub channeltextarea_background: Color32,
    pub home_background: Color32,
    pub app_frame_background: Color32,
    pub text_default: Color32,
    pub text_strong: Color32,
    pub text_muted: Color32,
    pub text_subtle: Color32,
    pub text_faint: Color32,
    pub text_link: Color32,
    pub text_brand: Color32,
    pub text_positive: Color32,
    pub text_critical: Color32,
    pub text_warning: Color32,
    pub text_info: Color32,
    pub text_mention: Color32,
    pub interactive_text_default: Color32,
    pub interactive_text_hover: Color32,
    pub interactive_muted: Color32,
    pub interactive_bg_hover: Color32,
    pub interactive_bg_active: Color32,
    pub interactive_bg_selected: Color32,
    pub border_subtle: Color32,
    pub border_muted: Color32,
    pub border_normal: Color32,
    pub border_strong: Color32,
    pub input_bg: Color32,
    pub input_border: Color32,
    pub critical_feedback_bg: Color32,
    pub spoiler_hidden: Color32,
    pub scrollbar_thumb: Color32,
}

pub const fn raw(rgb: u32) -> Color32 {
    hex(rgb)
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, ((rgb >> 8) & 0xff) as u8, (rgb & 0xff) as u8)
}

/// `rgba(151,151,159,a/255)` premultiplied — official `--opacity-*` layers.
const fn modc(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        (0x97 * a as u32 / 255) as u8,
        (0x97 * a as u32 / 255) as u8,
        (0x9f * a as u32 / 255) as u8,
        a,
    )
}

const fn blackc(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(0, 0, 0, a)
}

const fn premul(rgb: u32, a: u8) -> Color32 {
    let r = ((rgb >> 16) & 0xff) as u32;
    let g = ((rgb >> 8) & 0xff) as u32;
    let b = (rgb & 0xff) as u32;
    Color32::from_rgba_premultiplied(
        (r * a as u32 / 255) as u8,
        (g * a as u32 / 255) as u8,
        (b * a as u32 / 255) as u8,
        a,
    )
}

const LIGHT: Palette = Palette {
    is_dark: false,
    background_base_low: hex(0xfbfbfb),
    background_base_lower: hex(0xfbfbfb),
    background_base_lowest: hex(0xf3f3f4),
    background_surface_high: hex(0xffffff),
    background_surface_higher: hex(0xffffff),
    background_surface_highest: hex(0xffffff),
    background_accent: hex(0x6d6f78),
    background_secondary_alt: hex(0xebedef),
    background_mod_muted: modc(20),
    background_mod_normal: modc(41),
    background_mod_subtle: modc(31),
    background_mod_strong: modc(61),
    chat_background: hex(0xffffff),
    chat_background_default: hex(0xffffff),
    channel_background: hex(0xfbfbfb),
    channeltextarea_background: hex(0xebedef),
    home_background: hex(0xf9f9f9),
    app_frame_background: hex(0xe8e8ea),
    text_default: hex(0x2e2e34),
    text_strong: hex(0x28282d),
    text_muted: hex(0x6c6d76),
    text_subtle: hex(0x595a63),
    text_faint: hex(0x666770),
    text_link: hex(0x006dd4),
    text_brand: hex(0x525fe0),
    text_positive: hex(0x01713a),
    text_critical: hex(0xb92733),
    text_warning: hex(0x945300),
    text_info: hex(0x0361bc),
    text_mention: hex(0x2e3c88),
    interactive_text_default: hex(0x595a63),
    interactive_text_hover: hex(0x28282d),
    interactive_muted: hex(0xc4c9ce),
    interactive_bg_hover: modc(31),
    interactive_bg_active: modc(41),
    interactive_bg_selected: modc(61),
    border_subtle: modc(71),
    border_muted: modc(51),
    border_normal: modc(102),
    border_strong: modc(133),
    input_bg: blackc(5),
    input_border: modc(102),
    critical_feedback_bg: premul(0xd22d39, 20),
    spoiler_hidden: hex(0x8f9097),
    scrollbar_thumb: hex(0x8b8c94),
};

const ASH: Palette = Palette {
    is_dark: true,
    background_base_low: hex(0x36373e),
    background_base_lower: hex(0x323339),
    background_base_lowest: hex(0x2c2d32),
    background_surface_high: hex(0x393a41),
    background_surface_higher: hex(0x3c3d45),
    background_surface_highest: hex(0x3f4048),
    background_accent: hex(0x41434a),
    background_secondary_alt: hex(0x232428),
    background_mod_muted: modc(20),
    background_mod_normal: modc(41),
    background_mod_subtle: modc(31),
    background_mod_strong: modc(51),
    chat_background: hex(0x313338),
    chat_background_default: hex(0x393a41),
    channel_background: hex(0x323339),
    channeltextarea_background: hex(0x383a40),
    home_background: hex(0x282a2e),
    app_frame_background: hex(0x25262a),
    text_default: hex(0xf3f3f4),
    text_strong: hex(0xffffff),
    text_muted: hex(0xabacb2),
    text_subtle: hex(0xc5c6ca),
    text_faint: hex(0x999aa1),
    text_link: hex(0x76aff6),
    text_brand: hex(0x94a8ff),
    text_positive: hex(0x7ecb94),
    text_critical: hex(0xffa09b),
    text_warning: hex(0xfcb529),
    text_info: hex(0x8ebefa),
    text_mention: hex(0xcdd7ff),
    interactive_text_default: hex(0xc5c6ca),
    interactive_text_hover: hex(0xffffff),
    interactive_muted: hex(0x4e5058),
    interactive_bg_hover: modc(31),
    interactive_bg_active: modc(41),
    interactive_bg_selected: modc(51),
    border_subtle: modc(31),
    border_muted: modc(10),
    border_normal: modc(51),
    border_strong: modc(112),
    input_bg: blackc(20),
    input_border: modc(51),
    critical_feedback_bg: premul(0xd22d39, 20),
    spoiler_hidden: hex(0x7d7e87),
    scrollbar_thumb: hex(0x767780),
};

const DARK: Palette = Palette {
    is_dark: true,
    background_base_low: hex(0x202024),
    background_base_lower: hex(0x1a1a1e),
    background_base_lowest: hex(0x121214),
    background_surface_high: hex(0x242429),
    background_surface_higher: hex(0x28282d),
    background_surface_highest: hex(0x2c2d32),
    background_accent: hex(0x383a43),
    background_secondary_alt: hex(0x383a43),
    background_mod_muted: modc(20),
    background_mod_normal: modc(41),
    background_mod_subtle: modc(31),
    background_mod_strong: modc(51),
    chat_background: hex(0x31323b),
    chat_background_default: hex(0x222327),
    channel_background: hex(0x1a1a1e),
    channeltextarea_background: hex(0x383a43),
    home_background: hex(0x26272f),
    app_frame_background: hex(0x070709),
    text_default: hex(0xefeff1),
    text_strong: hex(0xfbfbfb),
    text_muted: hex(0x96979e),
    text_subtle: hex(0xabacb2),
    text_faint: hex(0x81828a),
    text_link: hex(0x4d96ee),
    text_brand: hex(0x798df9),
    text_positive: hex(0x5eb479),
    text_critical: hex(0xf87e7a),
    text_warning: hex(0xea9800),
    text_info: hex(0x66a5f3),
    text_mention: hex(0xa9bbff),
    interactive_text_default: hex(0xabacb2),
    interactive_text_hover: hex(0xfbfbfb),
    interactive_muted: hex(0x4d505b),
    interactive_bg_hover: modc(31),
    interactive_bg_active: modc(41),
    interactive_bg_selected: modc(51),
    border_subtle: modc(31),
    border_muted: modc(10),
    border_normal: modc(51),
    border_strong: modc(112),
    input_bg: blackc(31),
    input_border: modc(51),
    critical_feedback_bg: premul(0xd22d39, 20),
    spoiler_hidden: hex(0x666770),
    scrollbar_thumb: hex(0x5f606a),
};

const ONYX: Palette = Palette {
    is_dark: true,
    background_base_low: hex(0x000000),
    background_base_lower: hex(0x000000),
    background_base_lowest: hex(0x000000),
    background_surface_high: hex(0x0a0a0c),
    background_surface_higher: hex(0x121214),
    background_surface_highest: hex(0x17181b),
    background_accent: hex(0x2c2d35),
    background_secondary_alt: hex(0x2c2d35),
    background_mod_muted: modc(20),
    background_mod_normal: modc(51),
    background_mod_subtle: modc(31),
    background_mod_strong: modc(61),
    chat_background: hex(0x000000),
    chat_background_default: hex(0x101013),
    channel_background: hex(0x000000),
    channeltextarea_background: hex(0x131318),
    home_background: hex(0x26272f),
    app_frame_background: hex(0x000000),
    text_default: hex(0xd4d5d8),
    text_strong: hex(0xdcdcdf),
    text_muted: hex(0x81828a),
    text_subtle: hex(0x96979e),
    text_faint: hex(0x7a7b83),
    text_link: hex(0x2781e7),
    text_brand: hex(0x6374f4),
    text_positive: hex(0x41a063),
    text_critical: hex(0xeb5f5e),
    text_warning: hex(0xce8100),
    text_info: hex(0x4591ec),
    text_mention: hex(0x8ca0fd),
    interactive_text_default: hex(0x96979e),
    interactive_text_hover: hex(0xdcdcdf),
    interactive_muted: hex(0x4d505b),
    interactive_bg_hover: modc(31),
    interactive_bg_active: modc(51),
    interactive_bg_selected: modc(61),
    border_subtle: modc(51),
    border_muted: modc(41),
    border_normal: modc(61),
    border_strong: modc(112),
    input_bg: blackc(31),
    input_border: modc(61),
    critical_feedback_bg: premul(0xd22d39, 20),
    spoiler_hidden: hex(0x595a63),
    scrollbar_thumb: hex(0x595a63),
};

const PALETTES: [Palette; 4] = [LIGHT, ASH, DARK, ONYX];
static ACTIVE_THEME: AtomicU8 = AtomicU8::new(1); // Ash
static DARK_SIDEBAR: AtomicU8 = AtomicU8::new(0);

/// Official Appearance → "Dark sidebar" toggle: only has an effect while the
/// Light theme is selected and darkens the main left sidebars.
pub fn set_dark_sidebar(enabled: bool) {
    DARK_SIDEBAR.store(enabled as u8, Ordering::Release);
}

pub fn dark_sidebar_enabled() -> bool {
    DARK_SIDEBAR.load(Ordering::Acquire) != 0
}

fn sidebar_palette() -> Palette {
    if active_theme_base() == ThemeBase::Light && dark_sidebar_enabled() {
        ASH
    } else {
        palette()
    }
}

/// Sidebar-scoped tokens: when the Light theme has "Dark sidebar" enabled,
/// the main sidebars use the Ash palette while the chat/content stays light.
pub fn sidebar_text_normal() -> Color32 {
    sidebar_palette().text_default
}
pub fn sidebar_text_bright() -> Color32 {
    sidebar_palette().text_strong
}
pub fn sidebar_text_muted() -> Color32 {
    sidebar_palette().text_muted
}
pub fn sidebar_text_subtle() -> Color32 {
    sidebar_palette().text_subtle
}
pub fn sidebar_text_faint() -> Color32 {
    sidebar_palette().text_faint
}
pub fn sidebar_text_link() -> Color32 {
    sidebar_palette().text_link
}
pub fn sidebar_interactive_text_default() -> Color32 {
    sidebar_palette().interactive_text_default
}
pub fn sidebar_interactive_text_hover() -> Color32 {
    sidebar_palette().interactive_text_hover
}
/// Icon colour for glyphs/initials painted on `sidebar_surface()`.
pub fn sidebar_icon_on_surface() -> Color32 {
    let sp = sidebar_palette();
    if sp.is_dark {
        Color32::WHITE
    } else {
        sp.text_default
    }
}
pub fn sidebar_card_bg() -> Color32 {
    sidebar_palette().background_base_low
}
pub fn sidebar_secondary_bg() -> Color32 {
    sidebar_palette().background_secondary_alt
}
pub fn sidebar_surface() -> Color32 {
    sidebar_palette().background_base_low
}
pub fn sidebar_hover_bg() -> Color32 {
    sidebar_palette().interactive_bg_hover
}
pub fn sidebar_selected_bg() -> Color32 {
    sidebar_palette().interactive_bg_selected
}
pub fn sidebar_btn_bg() -> Color32 {
    sidebar_palette().interactive_bg_active
}
pub fn sidebar_btn_hover() -> Color32 {
    sidebar_palette().background_surface_highest
}
pub fn sidebar_border_subtle() -> Color32 {
    sidebar_palette().border_subtle
}

pub fn set_theme_base(base: ThemeBase) {
    ACTIVE_THEME.store(base.index() as u8, Ordering::Release);
}

pub fn active_theme_base() -> ThemeBase {
    ThemeBase::from_index(ACTIVE_THEME.load(Ordering::Acquire) as usize)
}

pub fn palette_for(base: ThemeBase) -> Palette {
    PALETTES[base.index()]
}

pub fn palette() -> Palette {
    palette_for(active_theme_base())
}

/// Resolved OS dark-mode preference, used by "Sync with computer".
pub fn system_prefers_dark() -> bool {
    static SYSTEM_DARK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SYSTEM_DARK.get_or_init(|| {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            if let Ok(out) = std::process::Command::new("reg")
                .args([
                    "query",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                    "/v",
                    "AppsUseLightTheme",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = text.lines().find(|l| l.contains("AppsUseLightTheme")) {
                    if let Some(v) = line.split_whitespace().last() {
                        // 0x0 = dark mode, 0x1 = light mode.
                        return v.trim() == "0x0";
                    }
                }
            }
            true
        }
        #[cfg(not(windows))]
        {
            true
        }
    })
}

/// Refresh the OS theme preference (egui calls this when the setting is
/// re-selected / refreshed).
pub fn current_system_theme_dark() -> bool {
    system_prefers_dark()
}

/// Raw theme-independent colour (or mapped legacy dark-theme literal).
pub fn c(rgb: u32) -> Color32 {
    let p = palette();
    match rgb {
        0x1e1f22 => p.background_base_lowest,
        0x2b2d31 => p.background_base_lower,
        0x313338 => p.background_base_low,
        0x232428 => p.background_secondary_alt,
        0x36373e => p.background_base_low,
        0x323339 => p.background_base_lower,
        0x2c2d32 => p.background_base_lowest,
        0x393b41 | 0x393a41 => p.background_surface_high,
        0x3f4148 => p.background_surface_highest,
        0x34363b => p.background_base_low,
        0x121214 => p.background_base_lowest,
        0x35363c | 0x35373c | 0x26272b => p.border_subtle,
        0x393c41 | 0x3a3c42 | 0x44474e | 0x46474e | 0x4b4d55 => p.interactive_bg_hover,
        0x404249 => p.interactive_bg_selected,
        0x4e5058 => p.interactive_muted,
        0xc5c6ca | 0xb5bac1 => p.interactive_text_default,
        0xdbdee1 | 0xefeff1 | 0xf3f3f4 => p.text_default,
        0xf2f3f5 => p.text_strong,
        0xabacb2 | 0xa9abb4 | 0x9b9fa8 | 0x6d6f78 => p.text_muted,
        0x80848e | 0x5d6069 => p.text_faint,
        0x76aff6 | 0x4d96ee => p.text_link,
        0xffa09b | 0xffb3b5 => p.text_critical,
        0x7ecb94 => p.text_positive,
        _ => hex(rgb),
    }
}

pub fn rgba(rgb: u32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (rgb >> 16) as u8,
        ((rgb >> 8) & 0xff) as u8,
        (rgb & 0xff) as u8,
        a,
    )
}

// ── Runtime semantic tokens (official build 698700) ─────────────────────────
// These keep the original uppercase constant spelling as functions so existing
// views can simply call `theme::TOKEN()` and automatically follow the active
// palette.

#[allow(non_snake_case)]
pub fn GUILD_BG() -> Color32 {
    sidebar_palette().background_base_lowest
}
#[allow(non_snake_case)]
pub fn CHANNEL_BG() -> Color32 {
    sidebar_palette().background_base_lower
}
#[allow(non_snake_case)]
pub fn CHAT_BG() -> Color32 {
    palette().background_base_low
}
#[allow(non_snake_case)]
pub fn USER_AREA_BG() -> Color32 {
    sidebar_palette().background_secondary_alt
}
#[allow(non_snake_case)]
pub fn COMPOSER_BG() -> Color32 {
    palette().channeltextarea_background
}
#[allow(non_snake_case)]
pub fn LOGIN_CARD_BG() -> Color32 {
    palette().background_base_low
}
#[allow(non_snake_case)]
pub fn CODE_BG() -> Color32 {
    palette().background_base_lower
}
#[allow(non_snake_case)]
pub fn INPUT_BG() -> Color32 {
    palette().background_base_lowest
}
#[allow(non_snake_case)]
pub fn DIVIDER() -> Color32 {
    palette().border_subtle
}
#[allow(non_snake_case)]
pub fn CHANNEL_ACTIVE() -> Color32 {
    palette().interactive_bg_selected
}
#[allow(non_snake_case)]
pub fn CHANNEL_HOVER() -> Color32 {
    palette().interactive_bg_hover
}
#[allow(non_snake_case)]
pub fn SETTINGS_NAV_BG() -> Color32 {
    palette().background_base_lower
}
#[allow(non_snake_case)]
pub fn TEXT_NORMAL() -> Color32 {
    palette().text_default
}
#[allow(non_snake_case)]
pub fn TEXT_BRIGHT() -> Color32 {
    palette().text_strong
}
#[allow(non_snake_case)]
pub fn TEXT_MUTED() -> Color32 {
    palette().text_muted
}
#[allow(non_snake_case)]
pub fn TEXT_FAINT() -> Color32 {
    palette().text_faint
}
#[allow(non_snake_case)]
pub fn TEXT_LINK() -> Color32 {
    palette().text_link
}
#[allow(non_snake_case)]
pub fn TEXT_MENTION() -> Color32 {
    palette().text_mention
}
#[allow(non_snake_case)]
pub fn SPOILER_HIDDEN() -> Color32 {
    palette().spoiler_hidden
}

// ── Accents (raw official palette tokens, constant across base themes) ──────
pub const BLURPLE: Color32 = hex(0x5865f2);
pub const BLURPLE_HOVER: Color32 = hex(0x4752c4);
pub const GREEN: Color32 = hex(0x23a55a);
pub const YELLOW: Color32 = hex(0xf0b232);
pub const RED: Color32 = hex(0xf23f43);
pub const OFFLINE_GREY: Color32 = hex(0x80848e);
pub const MENTION_BADGE: Color32 = hex(0xf23f43);

// ── Presence status (raw official palette tokens) ───────────────────────────
pub const STATUS_ONLINE: Color32 = hex(0x45a366); // GREEN_NEW_38
pub const STATUS_IDLE: Color32 = hex(0xffc04e); // YELLOW_NEW_30
pub const STATUS_DND: Color32 = hex(0xda3e44); // RED_NEW_46
pub const STATUS_OFFLINE: Color32 = hex(0x84858d); // NEUTRAL_34
pub const STATUS_STREAMING: Color32 = hex(0x9147ff); // PLATFORM_TWITCH

pub fn mention_bg() -> Color32 {
    rgba(0x5865f2, 76)
}

// Static layout constants that do not depend on the theme.
pub const FONT_BODY: f32 = 14.0;
pub const FONT_SMALL: f32 = 11.5;
pub const FONT_MESSAGE: f32 = 16.0;
/// Discord cozy message line-height (1.375rem = 22px at the default scale).
pub const MESSAGE_LINE_HEIGHT: f32 = 22.0;

/// Height of Aether's login notice bar above the embedded login page.
pub const LOGIN_BAR_H: f32 = 36.0;

/// Blend two opaque colours (simple sRGB component interpolation).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Composite a (possibly translucent, premultiplied) colour over an opaque
/// background. egui paints translucent tokens like `CHANNEL_ACTIVE()` and
/// `CHANNEL_HOVER()` with normal alpha blending, but places that need to
/// *erase* or cover what's underneath (avatar status cutouts, hover fills used
/// as avatar backgrounds) need the equivalent opaque colour.
pub fn over(fg: Color32, bg: Color32) -> Color32 {
    let a = fg.a() as u32;
    let inv = 255 - a;
    let blend = |f: u8, b: u8| (f as u32 + (b as u32 * inv + 127) / 255).min(255) as u8;
    Color32::from_rgb(
        blend(fg.r(), bg.r()),
        blend(fg.g(), bg.g()),
        blend(fg.b(), bg.b()),
    )
}

/// Fill `rect` with a rounded-rectangle vertical gradient: solid `top` until
/// `stop_y`, then a linear gradient to `bottom` at the rect's bottom edge.
/// Implemented as a triangle fan with per-vertex colours so rounded corners
/// stay antialiased/smooth (no rectangular gradient overhang).
pub fn rounded_vertical_gradient(
    p: &Painter,
    rect: Rect,
    radius: f32,
    stop_y: f32,
    top: Color32,
    bottom: Color32,
) {
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let span = (rect.bottom() - stop_y).max(1.0);
    let color_at = |y: f32| {
        if y <= stop_y {
            top
        } else {
            mix(top, bottom, ((y - stop_y) / span).clamp(0.0, 1.0))
        }
    };
    let mut boundary: Vec<Pos2> = Vec::new();
    let arc = |cx: f32, cy: f32, a0: f32, a1: f32, n: usize, out: &mut Vec<Pos2>| {
        for i in 0..=n {
            let a = a0 + (a1 - a0) * (i as f32 / n as f32);
            out.push(Pos2::new(cx + radius * a.cos(), cy + radius * a.sin()));
        }
    };
    use std::f32::consts::PI;
    // Clockwise starting at the top-left arc (angles in screen coords, y down).
    arc(rect.left() + radius, rect.top() + radius, PI, 1.5 * PI, 6, &mut boundary);
    arc(rect.right() - radius, rect.top() + radius, 1.5 * PI, 2.0 * PI, 6, &mut boundary);
    // Right edge: add a vertex right at the gradient stop for an exact crease.
    let sy = stop_y.clamp(rect.top() + radius, rect.bottom() - radius);
    boundary.push(Pos2::new(rect.right(), sy));
    arc(rect.right() - radius, rect.bottom() - radius, 0.0, 0.5 * PI, 6, &mut boundary);
    arc(rect.left() + radius, rect.bottom() - radius, 0.5 * PI, PI, 6, &mut boundary);
    boundary.push(Pos2::new(rect.left(), sy));

    let center = Pos2::new(rect.center().x, stop_y.clamp(rect.top() + 1.0, rect.bottom() - 1.0));
    let center_col = color_at(center.y);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, center_col);
    for pt in &boundary {
        mesh.colored_vertex(*pt, color_at(pt.y));
    }
    let n = boundary.len() as u32;
    for i in 0..n {
        let a = 1 + i;
        let b = 1 + ((i + 1) % n);
        mesh.add_triangle(0, a, b);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Fill `rect` with a rounded vertical multi-stop gradient (used for the
/// official Color Themes preset swatches).
pub fn rounded_vertical_stops(p: &Painter, rect: Rect, radius: f32, stops: &[(f32, Color32)]) {
    if stops.is_empty() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let norm_color = |y: f32| -> Color32 {
        let t = ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        if t <= stops[0].0 {
            return stops[0].1;
        }
        for w in stops.windows(2) {
            let (t0, c0) = w[0];
            let (t1, c1) = w[1];
            if t <= t1 {
                let k = if (t1 - t0).abs() < 1e-4 {
                    1.0
                } else {
                    (t - t0) / (t1 - t0)
                };
                return mix(c0, c1, k);
            }
        }
        stops.last().map(|s| s.1).unwrap_or(Color32::BLACK)
    };
    use std::f32::consts::PI;
    let mut boundary: Vec<Pos2> = Vec::new();
    let arc = |cx: f32, cy: f32, a0: f32, a1: f32, n: usize, out: &mut Vec<Pos2>| {
        for i in 0..=n {
            let a = a0 + (a1 - a0) * (i as f32 / n as f32);
            out.push(Pos2::new(cx + radius * a.cos(), cy + radius * a.sin()));
        }
    };
    arc(rect.left() + radius, rect.top() + radius, PI, 1.5 * PI, 6, &mut boundary);
    arc(rect.right() - radius, rect.top() + radius, 1.5 * PI, 2.0 * PI, 6, &mut boundary);
    boundary.push(Pos2::new(rect.right(), rect.bottom() - radius));
    arc(rect.right() - radius, rect.bottom() - radius, 0.0, 0.5 * PI, 6, &mut boundary);
    arc(rect.left() + radius, rect.bottom() - radius, 0.5 * PI, PI, 6, &mut boundary);
    boundary.push(Pos2::new(rect.left(), rect.top() + radius));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), norm_color(rect.center().y));
    for pt in &boundary {
        mesh.colored_vertex(*pt, norm_color(pt.y));
    }
    let n = boundary.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % n));
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Paint the official Nitro profile theme background
/// (`custom-user-profile-theme` from build 698700):
/// - outer 2px frame: raw `[primary, secondary]` gradient (solid primary for
///   the banner height, then to secondary),
/// - inner fill: the same gradient under the dark-theme
///   `--profile-gradient-overlay-color` (black 60% -> rgb * 0.4).
/// Returns `(dark_primary, dark_secondary)` for callers that need matching
/// surfaces (buttons, status cutouts, avatar backdrop).
pub fn paint_profile_theme(
    p: &Painter,
    rect: Rect,
    radius: f32,
    colors: [u32; 2],
    banner_h: f32,
) -> (Color32, Color32) {
    let raw_top = c(colors[0]);
    let raw_bottom = c(colors[1]);
    let dark_top = mix(raw_top, Color32::BLACK, 0.6);
    let dark_bottom = mix(raw_bottom, Color32::BLACK, 0.6);
    let stop = rect.top() + banner_h;
    rounded_vertical_gradient(p, rect, radius, stop, raw_top, raw_bottom);
    let inner = rect.shrink(2.0);
    if inner.width() > 2.0 && inner.height() > 2.0 {
        rounded_vertical_gradient(
            p,
            inner,
            (radius - 2.0).max(0.0),
            stop,
            dark_top,
            dark_bottom,
        );
    }
    (dark_top, dark_bottom)
}

/// Apply the global dark style to the context.
pub fn install(ctx: &Context) {
    crate::display_name::install_fonts(ctx);
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(FONT_SMALL)),
        (TextStyle::Body, FontId::proportional(FONT_BODY)),
        (TextStyle::Button, FontId::proportional(FONT_BODY)),
        (TextStyle::Heading, FontId::proportional(20.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    let v = &mut style.visuals;
    let pal = palette();
    v.dark_mode = pal.is_dark;
    v.override_text_color = Some(TEXT_NORMAL());
    v.hyperlink_color = TEXT_LINK();
    v.selection.bg_fill = BLURPLE;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.hovered.bg_fill = CHANNEL_HOVER();
    v.widgets.active.bg_fill = CHANNEL_ACTIVE();
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_NORMAL());
    v.window_fill = CHANNEL_BG();
    v.panel_fill = CHAT_BG();
    v.extreme_bg_color = GUILD_BG();
    v.window_stroke = Stroke::NONE;
    v.window_shadow = Default::default();
    style.spacing.item_spacing = Vec2::ZERO;
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.menu_margin = egui::Margin::same(8);
    ctx.set_style(style);
}

// ── Painting helpers ────────────────────────────────────────────────────────

/// Rounded filled rect.
pub fn round_rect(p: &Painter, r: Rect, radius: f32, fill: Color32) {
    p.rect_filled(r, radius, fill);
}

/// Rounded outline drawn as four line segments with round caps.
pub fn stroke_rect(p: &Painter, r: Rect, radius: f32, stroke: Stroke) {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let (min, max) = (r.min, r.max);
    p.line_segment(
        [Pos2::new(min.x + rad, min.y), Pos2::new(max.x - rad, min.y)],
        stroke,
    );
    p.line_segment(
        [Pos2::new(min.x + rad, max.y), Pos2::new(max.x - rad, max.y)],
        stroke,
    );
    p.line_segment(
        [Pos2::new(min.x, min.y + rad), Pos2::new(min.x, max.y - rad)],
        stroke,
    );
    p.line_segment(
        [Pos2::new(max.x, min.y + rad), Pos2::new(max.x, max.y - rad)],
        stroke,
    );
}

pub fn measure(p: &Painter, text: &str, font: FontId) -> Vec2 {
    p.layout_no_wrap(text.to_string(), font, Color32::WHITE).size()
}

/// Truncate `text` with a trailing ellipsis so it fits inside `max_width`.
/// Used anywhere a single-line label shares a row with other content, so long
/// names/activities never spill over adjacent columns.
pub fn fit_text(p: &Painter, text: &str, font: &FontId, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let width = |s: &str| p.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x;
    if width(text) <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if width(&candidate) <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    out
}

/// Draw `text` anchored at `pos`, truncated with an ellipsis to `max_width`.
pub fn text_fit(
    p: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
    color: Color32,
    max_width: f32,
) -> Rect {
    let font = FontId::proportional(size);
    let fitted = fit_text(p, text, &font, max_width);
    p.text(pos, anchor, fitted, font, color)
}

pub fn text_at(p: &Painter, pos: Pos2, anchor: Align2, text: &str, size: f32, color: Color32) -> Rect {
    p.text(pos, anchor, text, FontId::proportional(size), color)
}

/// Vertical divider line.
pub fn vdivider(p: &Painter, x: f32, y0: f32, y1: f32, color: Color32) {
    p.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], Stroke::new(1.0_f32, color));
}

pub fn hdivider(p: &Painter, y: f32, x0: f32, x1: f32, color: Color32) {
    p.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(1.0_f32, color));
}

// ── Official CSS transitions ────────────────────────────────────────────────

/// CSS timing functions used by Discord's interactive elements.
#[derive(Clone, Copy)]
pub enum Easing {
    Linear,
    Ease,
    EaseOut,
    EaseInOut,
    /// Official Discord icon-hover spring: cubic-bezier(.16,1,.3,1).
    Spring,
}

impl Easing {
    fn control_points(self) -> (f32, f32, f32, f32) {
        match self {
            Easing::Linear => (0.0, 0.0, 1.0, 1.0),
            // CSS `ease` = cubic-bezier(0.25, 0.1, 0.25, 1).
            Easing::Ease => (0.25, 0.1, 0.25, 1.0),
            Easing::EaseOut => (0.0, 0.0, 0.58, 1.0),
            Easing::EaseInOut => (0.42, 0.0, 0.58, 1.0),
            Easing::Spring => (0.16, 1.0, 0.3, 1.0),
        }
    }
}

/// Evaluate a CSS cubic-bezier timing function at progress `x`.
pub fn cubic_bezier(x: f32, easing: Easing) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let (p1x, p1y, p2x, p2y) = easing.control_points();
    if matches!(easing, Easing::Linear) {
        return x;
    }
    let sample = |t: f32, a: f32, b: f32| {
        let inv = 1.0 - t;
        3.0 * inv * inv * t * a + 3.0 * inv * t * t * b + t * t * t
    };
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..20 {
        let mid = (lo + hi) * 0.5;
        if sample(mid, p1x, p2x) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    sample((lo + hi) * 0.5, p1y, p2y)
}

fn color_components(c: Color32) -> [f32; 4] {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    [r as f32, g as f32, b as f32, a as f32]
}

fn color_from_components(v: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(
        v[0].clamp(0.0, 255.0).round() as u8,
        v[1].clamp(0.0, 255.0).round() as u8,
        v[2].clamp(0.0, 255.0).round() as u8,
        v[3].clamp(0.0, 255.0).round() as u8,
    )
}

#[derive(Clone, Copy)]
struct ColorAnimation {
    current: [f32; 4],
    from: [f32; 4],
    target: [f32; 4],
    elapsed: f32,
    duration: f32,
    initialized: bool,
}

#[derive(Clone, Copy)]
struct FloatAnimation {
    current: f32,
    from: f32,
    target: f32,
    elapsed: f32,
    duration: f32,
    initialized: bool,
}

/// Animate a colour with exact CSS `transition` semantics: when the target
/// changes, a new transition starts from the currently displayed value and
/// runs for `duration_ms` using the official timing function.
pub fn animate_color(
    ctx: &Context,
    id: Id,
    target: Color32,
    duration_ms: f32,
    easing: Easing,
) -> Color32 {
    let now_target = color_components(target);
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
    let duration = (duration_ms / 1000.0).max(0.0);
    let (out, animating) = ctx.data_mut(|d| {
        let s = d.get_temp_mut_or_insert_with(id, || ColorAnimation {
            current: now_target,
            from: now_target,
            target: now_target,
            elapsed: duration,
            duration,
            initialized: false,
        });
        if !s.initialized {
            s.current = now_target;
            s.from = now_target;
            s.target = now_target;
            s.elapsed = duration;
            s.duration = duration;
            s.initialized = true;
        }
        let changed = (0..4).any(|i| (s.target[i] - now_target[i]).abs() > 0.01);
        if changed {
            s.from = s.current;
            s.target = now_target;
            s.elapsed = 0.0;
            s.duration = duration;
        }
        let done = (0..4).all(|i| (s.current[i] - s.target[i]).abs() < 0.01);
        if !done {
            s.elapsed += dt;
            let t = if s.duration <= 0.0 {
                1.0
            } else {
                (s.elapsed / s.duration).clamp(0.0, 1.0)
            };
            let k = cubic_bezier(t, easing);
            for i in 0..4 {
                s.current[i] = if t >= 1.0 {
                    s.target[i]
                } else {
                    s.from[i] + (s.target[i] - s.from[i]) * k
                };
            }
        }
        let animating = (0..4).any(|i| (s.current[i] - s.target[i]).abs() >= 0.01);
        (color_from_components(s.current), animating)
    });
    if animating {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
    out
}

/// Scalar variant of [`animate_color`].
pub fn animate_f32(
    ctx: &Context,
    id: Id,
    target: f32,
    duration_ms: f32,
    easing: Easing,
) -> f32 {
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
    let duration = (duration_ms / 1000.0).max(0.0);
    let (out, animating) = ctx.data_mut(|d| {
        let s = d.get_temp_mut_or_insert_with(id, || FloatAnimation {
            current: target,
            from: target,
            target,
            elapsed: duration,
            duration,
            initialized: false,
        });
        if !s.initialized {
            s.current = target;
            s.from = target;
            s.target = target;
            s.elapsed = duration;
            s.duration = duration;
            s.initialized = true;
        }
        if (s.target - target).abs() > 1e-4 {
            s.from = s.current;
            s.target = target;
            s.elapsed = 0.0;
            s.duration = duration;
        }
        if (s.current - s.target).abs() >= 1e-4 {
            s.elapsed += dt;
            let t = if s.duration <= 0.0 {
                1.0
            } else {
                (s.elapsed / s.duration).clamp(0.0, 1.0)
            };
            let k = cubic_bezier(t, easing);
            s.current = if t >= 1.0 {
                s.target
            } else {
                s.from + (s.target - s.from) * k
            };
        }
        (s.current, (s.current - s.target).abs() >= 1e-4)
    });
    if animating {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
    out
}

/// Animate an icon/button scale on hover (1.0 -> `max_scale`). Used for the
/// official guild-rail `.childWrapperHoverScale` rule (`scale: 1.1`,
/// `.15s ease-out`); other buttons use the official Lottie icon animations in
/// `crate::hover_anim` or CSS colour transitions only.
pub fn hover_scale(
    ctx: &Context,
    id: Id,
    hovered: bool,
    max_scale: f32,
    duration_ms: f32,
    easing: Easing,
) -> f32 {
    animate_f32(
        ctx,
        id,
        if hovered { max_scale } else { 1.0 },
        duration_ms,
        easing,
    )
}

/// Scale a rect around its centre by `scale`.
pub fn scale_rect(rect: Rect, scale: f32) -> Rect {
    Rect::from_center_size(rect.center(), rect.size() * scale)
}

/// Full-width clickable row; paints the hover/active background instantly.
/// Official DM/channel sidebar rows do not animate or trail their hover fill
/// when the pointer moves between rows.
pub fn clickable_row(
    ui: &mut egui::Ui,
    height: f32,
    horizontal_margin: f32,
    active: bool,
    hover_bg: Color32,
    active_bg: Color32,
) -> (Rect, egui::Response) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + horizontal_margin, rect.top()),
        Pos2::new(rect.right() - horizontal_margin, rect.bottom()),
    );
    if active {
        round_rect(ui.painter(), inner, 4.0, active_bg);
    } else if resp.hovered() {
        round_rect(ui.painter(), inner, 4.0, hover_bg);
    }
    (inner, resp)
}

/// A custom labelled button with animated hover/press states. Returns true
/// when clicked. Official `.button_F7qvhY:hover` uses 150ms ease-out.
pub fn button(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    bg: Color32,
    fg: Color32,
    radius: f32,
    font_size: f32,
) -> bool {
    let resp = ui.allocate_rect(rect, Sense::click());
    let target = if resp.is_pointer_button_down_on() {
        2.0
    } else if resp.hovered() {
        1.0
    } else {
        0.0
    };
    let level = animate_f32(
        ui.ctx(),
        resp.id.with("btn-state"),
        target,
        150.0,
        Easing::EaseOut,
    );
    let hover = darken(bg, 1.08);
    let pressed = darken(bg, 0.88);
    let fill = if level <= 1.0 {
        lerp_color(bg, hover, level)
    } else {
        lerp_color(hover, pressed, level - 1.0)
    };
    round_rect(ui.painter(), rect, radius, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(font_size),
        fg,
    );
    resp.clicked()
}

/// Fixed-position variant of [`clickable_row`] for overlay nav bars. Hover
/// fill is instant (no trailing animation when moving over rows).
pub fn clickable_row_at(
    ui: &mut egui::Ui,
    x: f32,
    width: f32,
    top: f32,
    height: f32,
    active: bool,
) -> Rect {
    let rect = Rect::from_min_size(Pos2::new(x, top), Vec2::new(width, height));
    let resp = ui.allocate_rect(rect, Sense::click());
    if active {
        round_rect(ui.painter(), rect, 4.0, CHANNEL_ACTIVE());
    } else if resp.hovered() {
        round_rect(ui.painter(), rect, 4.0, CHANNEL_HOVER());
    }
    rect
}

pub fn darken(color: Color32, factor: f32) -> Color32 {
    let f = |v: u8| ((v as f32 * factor).min(255.0)) as u8;
    Color32::from_rgb(f(color.r()), f(color.g()), f(color.b()))
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

// ── Local UI settings persistence (`%LOCALAPPDATA%\Aether\ui-settings.json`) ──

pub fn ui_settings_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .map(|d| d.join("Aether").join("ui-settings.json"))
}

pub fn load_ui_settings() -> serde_json::Value {
    ui_settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

pub fn save_ui_settings(value: &serde_json::Value) {
    let Some(path) = ui_settings_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(value) {
        let _ = std::fs::write(path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_cubic_bezier_matches_official_timing_functions() {
        assert_eq!(cubic_bezier(0.0, Easing::Ease), 0.0);
        assert_eq!(cubic_bezier(1.0, Easing::Ease), 1.0);
        assert!((cubic_bezier(0.5, Easing::Linear) - 0.5).abs() < 1e-6);
        // CSS `ease` = cubic-bezier(.25,.1,.25,1)
        assert!((cubic_bezier(0.5, Easing::Ease) - 0.8024).abs() < 0.002);
        // CSS `ease-out` = cubic-bezier(0,0,.58,1)
        assert!((cubic_bezier(0.5, Easing::EaseOut) - 0.6847).abs() < 0.002);
        // CSS `ease-in-out` = cubic-bezier(.42,0,.58,1)
        assert!((cubic_bezier(0.5, Easing::EaseInOut) - 0.5).abs() < 0.002);
    }

    fn rgb(c: Color32) -> u32 {
        ((c.r() as u32) << 16) | ((c.g() as u32) << 8) | c.b() as u32
    }

    #[test]
    fn official_theme_palettes_match_build_698700_tokens() {
        let light = palette_for(ThemeBase::Light);
        assert_eq!(rgb(light.background_base_low), 0xfbfbfb);
        assert_eq!(rgb(light.background_base_lower), 0xfbfbfb);
        assert_eq!(rgb(light.background_base_lowest), 0xf3f3f4);
        assert_eq!(rgb(light.text_default), 0x2e2e34);
        assert_eq!(rgb(light.text_strong), 0x28282d);
        assert_eq!(rgb(light.text_link), 0x006dd4);
        assert!(!light.is_dark);

        let ash = palette_for(ThemeBase::Ash);
        assert_eq!(rgb(ash.background_base_low), 0x36373e);
        assert_eq!(rgb(ash.background_base_lower), 0x323339);
        assert_eq!(rgb(ash.background_base_lowest), 0x2c2d32);
        assert_eq!(rgb(ash.text_default), 0xf3f3f4);
        assert_eq!(rgb(ash.text_strong), 0xffffff);
        assert_eq!(rgb(ash.text_link), 0x76aff6);
        assert!(ash.is_dark);

        let dark = palette_for(ThemeBase::Dark);
        assert_eq!(rgb(dark.background_base_low), 0x202024);
        assert_eq!(rgb(dark.background_base_lower), 0x1a1a1e);
        assert_eq!(rgb(dark.background_base_lowest), 0x121214);
        assert_eq!(rgb(dark.text_default), 0xefeff1);
        assert_eq!(rgb(dark.text_link), 0x4d96ee);

        let onyx = palette_for(ThemeBase::Onyx);
        assert_eq!(rgb(onyx.background_base_low), 0x000000);
        assert_eq!(rgb(onyx.background_base_lower), 0x000000);
        assert_eq!(rgb(onyx.background_base_lowest), 0x000000);
        assert_eq!(rgb(onyx.text_default), 0xd4d5d8);
        assert_eq!(rgb(onyx.text_link), 0x2781e7);
    }

    #[test]
    fn theme_preference_order_labels_and_system_resolution() {
        assert_eq!(
            ThemePreference::ALL.map(|p| p.label()),
            ["Light", "Ash", "Dark", "Onyx", "Sync with computer"]
        );
        assert_eq!(ThemeBase::Light.label(), "Light");
        assert_eq!(ThemeBase::Onyx.label(), "Onyx");
        assert_eq!(ThemePreference::Light.base(true), ThemeBase::Light);
        assert_eq!(ThemePreference::System.base(true), ThemeBase::Dark);
        assert_eq!(ThemePreference::System.base(false), ThemeBase::Light);
        assert_eq!(ThemePreference::from_key("onyx"), Some(ThemePreference::Onyx));
        assert_eq!(ThemePreference::System.as_key(), "system");
    }

    #[test]
    fn over_composites_premultiplied_overlays_to_opaque_colors() {
        let bg = Color32::from_rgb(0x32, 0x33, 0x39);
        // Transparent leaves the background untouched.
        assert_eq!(over(Color32::TRANSPARENT, bg), bg);
        // Opaque foreground replaces the background.
        let fg = Color32::from_rgb(0x10, 0x20, 0x30);
        assert_eq!(over(fg, bg), fg);
        // Premultiplied translucent grey over dark bg: out = fg + bg*(1-a).
        let layer = modc(61);
        let out = over(layer, bg);
        assert_eq!(out.a(), 255);
        let inv = 255u32 - 61;
        let expect = |f: u8, b: u8| (f as u32 + (b as u32 * inv + 127) / 255) as u8;
        assert_eq!(out.r(), expect(layer.r(), 0x32));
        assert_eq!(out.g(), expect(layer.g(), 0x33));
        assert_eq!(out.b(), expect(layer.b(), 0x39));
        assert_ne!(out, bg);
    }
}
