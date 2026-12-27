//! Official Discord app-boot / connecting screen.
//!
//! Ported from Discord `1.0.9275` web bundle chunk `868544`
//! (`container_oDjP9R`, `content_oDjP9R`, `text_oDjP9R`, `tipTitle_oDjP9R`,
//! `tip_oDjP9R`, `problems_oDjP9R`) and module `184886` (`AppSpinner`):
//!
//! - full-window overlay, `background: var(--background-base-lowest)` which is
//!   `#121214` in the official dark theme (`--neutral-73` = `hsl(230 6.383%
//!   18.431%)`; the same colour the desktop shell stores as
//!   `BACKGROUND_COLOR`);
//! - centered `content` column: 200x200 `app-spinner` video (dark theme
//!   `7ba7fcf2c4710bb7.webm` / fallback `209a4acf5023c4c3.png`), then the
//!   `text` block pulled up 20px: 16px/500 `Did you know` in `--text-subtle`
//!   (#abacb2), 8px gap, and a 16px/400, 20px line-height, 300px-wide tip in
//!   `--text-default` (#efeff1);
//! - the official 64-frame 60fps dark-theme spinner (1067 ms loop), rendered
//!   at 200x200 CSS pixels; while the WebP/PNG decode is in flight the official
//!   fallback PNG is shown;
//! - `data-fade=true` exit: container opacity fades over 200 ms ease-out, text
//!   and spinner fade over 150 ms ease-out, and the spinner scales to 0.5;
//! - after 10 seconds still connecting, `.problems_oDjP9R` slides up from the
//!   bottom edge over 200 ms ease-out: 14px `Connection problems? Let us know!`
//!   plus 16px/500 `Tweet Us` and `Server Status` links with 16px icons;
//! - during loading the Electron shell injects `body { -webkit-app-region:
//!   drag; }` (removed on `APP_ASYNC_INDEX_TSX_LOADED`), so the whole overlay is
//!   a drag region.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align2, Color32, Context, FontFamily, FontId, Id, Pos2, Rect, Sense, TextureHandle,
    TextureOptions, Vec2,
};

use aether_cache::Animation;
use crate::theme;

/// Official dark-theme `app-spinner` video frames captured from
/// `https://discord.com/assets/7ba7fcf2c4710bb7.webm` (400x400, 64 frames,
/// 60 fps, 1067 ms), re-encoded losslessly as an animated WebP so the existing
/// `aether-cache` animation decoder can play it on egui.
const APP_SPINNER_WEBP: &[u8] = include_bytes!("../../assets/loading/app_spinner_dark.webp");
/// Official dark-theme fallback `<img src="/assets/209a4acf5023c4c3.png">`.
const APP_SPINNER_PNG: &[u8] = include_bytes!("../../assets/loading/app_spinner_dark.png");
/// Official `p8` status icon from the connecting component (14x14 viewBox
/// circle-and-arcs glyph, rasterised white alpha mask for tinting).
const STATUS_ICON_PNG: &[u8] = include_bytes!("../../assets/loading/status_icon.png");

/// `--background-base-lowest` in the official dark theme.
#[allow(non_snake_case)]
pub fn BG() -> Color32 {
    theme::raw(0x121214)
}
/// `--text-subtle` in the official dark theme.
#[allow(non_snake_case)]
fn TITLE_COLOR() -> Color32 {
    theme::raw(0xabacb2)
}
/// `--text-default` in the official dark theme.
#[allow(non_snake_case)]
fn BODY_COLOR() -> Color32 {
    theme::raw(0xefeff1)
}
/// `--text-link` in the official dark theme.
#[allow(non_snake_case)]
fn LINK_COLOR() -> Color32 {
    theme::raw(0x4d96ee)
}

/// `.container_oDjP9R video, img { width: 200px; height: 200px }`.
pub const SPINNER_PX: f32 = 200.0;
/// `.tip_oDjP9R, .tipTitle_oDjP9R { max-width: 300px }`.
pub const TEXT_MAX_W: f32 = 300.0;
/// `.tipTitle_oDjP9R` inherits `line-height: 16px` from the reset.
pub const TITLE_LINE_H: f32 = 16.0;
/// `.tipTitle_oDjP9R { margin-bottom: 8px }`.
pub const TITLE_MARGIN_BOTTOM: f32 = 8.0;
/// `.tip_oDjP9R { line-height: 20px }`.
pub const BODY_LINE_H: f32 = 20.0;
/// Inline `<video>` baseline gap measured from the official DOM
/// (`content` height 287px = 200 video + 3 gap + 84 text at a 3-line tip).
const INLINE_GAP: f32 = 3.0;
/// `.text_oDjP9R { position: relative; top: -20px }`.
const TEXT_SHIFT_UP: f32 = 20.0;

/// Official CSS transitions: container 200ms, content/spinner 150ms.
pub const FADE_CONTAINER_MS: u64 = 200;
pub const FADE_CONTENT_MS: u64 = 150;
/// `.full-motion .container[data-fade=true] .spinner { transform: scale(.5) }`.
pub const FADE_SCALE: f32 = 0.5;

/// Official `setTimeout(() => this.setState({problems: true}), 1e4)`.
pub const PROBLEMS_DELAY_MS: u64 = 10_000;
/// `.full-motion .problems_oDjP9R { transition: transform .2s ease-out }`.
pub const PROBLEMS_SLIDE_MS: u64 = 200;
/// `.problems_oDjP9R { padding-bottom: 32px }`.
pub const PROBLEMS_PAD_BOTTOM: f32 = 32.0;
/// `.problemsText_oDjP9R { font-size: 14px; margin-bottom: 8px }` and the
/// official reset line-height (14px), measured 14px in Chrome.
pub const PROBLEMS_TEXT_H: f32 = 14.0;
pub const PROBLEMS_TEXT_MB: f32 = 8.0;
/// Anchor line box height in `.problems_oDjP9R > div` at 16px/500 with the
/// 16px inline icon, measured 17.234px in Chrome.
pub const PROBLEMS_ROW_H: f32 = 17.234;
/// Total `.problems_oDjP9R` height, measured 71.234px in Chrome at 1400x860.
pub const PROBLEMS_H: f32 =
    PROBLEMS_PAD_BOTTOM + PROBLEMS_TEXT_H + PROBLEMS_TEXT_MB + PROBLEMS_ROW_H;
/// `.links_oDjP9R { font-size: 16px; font-weight: 500; line-height: 16px }`.
pub const PROBLEMS_LINK_SIZE: f32 = 16.0;
/// `.icon_oDjP9R { width: 16px; margin-inline-end: 4px }`.
pub const PROBLEMS_ICON_PX: f32 = 16.0;
pub const PROBLEMS_ICON_GAP: f32 = 4.0;
/// `.links_oDjP9R:before { display:inline-block; margin-inline-end:6px }` is a
/// zero-width inline-block that adds a 6px leading gap to each link box.
pub const PROBLEMS_LINK_PREFIX: f32 = 6.0;
/// `.statusLink_oDjP9R { margin-inline-start: 20px }`.
pub const PROBLEMS_LINK_GAP: f32 = 20.0;

/// Official English strings from locale keys `AG2zPM`, `KlyTbj`, `AgXXyy`.
pub const PROBLEMS_TEXT: &str = "Connection problems? Let us know!";
pub const PROBLEMS_TWEET: &str = "Tweet Us";
pub const PROBLEMS_STATUS: &str = "Server Status";
/// Official `V.qF7.TWITTER_SUPPORT` and `V.qF7.STATUS` link targets.
pub const TWITTER_SUPPORT_URL: &str = "https://twitter.com/discord_support";
pub const STATUS_URL: &str = "https://discordstatus.com";

/// How long the boot screen stays fully opaque before the official 200ms fade
/// begins. The real client shows it while the gateway connection is attempted;
/// Aether's startup uses a short deterministic boot interval.
const DEFAULT_MS: u64 = 1200;

/// Official English loader tips (`_loadingText` in module `OU`, keys in the
/// exact order the client shuffles them). Markup placeholders (`<kbd>`,
/// `$b`, `$del`, formatting placeholders) are flattened to their visible
/// labels for the Windows client.
pub const TIPS: &[&str] = &[
    "Pick light or dark theme in Appearance Settings.",
    "Turn off animations with Reduced Motion in Accessibility Settings.",
    "Change Text-to-Speech speed in Accessibility Settings.",
    "Make images accessible to everyone. Add a description on upload.",
    "Make roles with unique colors easier to read in Accessibility Settings.",
    "No mouse? Use Keyboard Mode to get around. Tab to get started.",
    "Adjust color saturation in Accessibility Settings.",
    "Jump to different sections of Discord with F6. Tab to get started.",
    "Scale chat font size in Accessibility Settings.",
    "No keyboard? Enable the Send Message button in Appearance Settings to chat.",
    "Discord was almost called Bonfire before we picked our name. It was meant to be nice and cozy.",
    "Discord was almost called Wyvern before we picked our name. Not too proud of that one.",
    "There are a bunch of hidden \"Easter Eggs\" in the app that happen when you click certain things...",
    "Discord started as a game company making a mobile game called Fates Forever.",
    "Discord\u{2019}s official birthday is May 13, 2015.",
    "We came up with the idea of Discord Nitro over morning breakfast potatoes.",
    "Our mascot, Wumpus, was originally created as a character with no friends :(",
    "In Discord's early days, light theme was the only theme. Dark theme didn't arrive until August 2015.",
    "In the ancient days, Discord started as a browser-only app.",
    "The character on our 404 page is a robot hamster named Nelly.",
    "You can play our version of the Snake game on our 404 page by pressing a secret button.",
    "There's a very small\u{2014}and we mean small\u{2014}chance you can get a secret ringtone when calling someone. Good luck!",
    "Our old Partner mascot was an elf named Springle. He recently retired.",
    "You can use Streamer Mode to hide personal details while streaming.",
    "You can type /tableflip and /unflip to spice up your messages.",
    "Characters like @, #, !, and * will narrow Quick Switcher results.",
    "Click a server name in the emoji picker to hide that server's emoji.",
    "Hover a GIF and click the star to save it to your favorites.",
    "The top-most role for a user defines that user's color.",
    "A red mic icon means that person has been muted by a server admin.",
    "You can temporarily mute a server or channel by right-clicking it.",
    "Click your avatar in the lower-left corner to set a custom status.",
    "Group DMs can have up to ten members.",
    "Click the compass in your server list to find new servers.",
    "Drag and drop servers on top of each other to create server folders.",
    "Type /gif + anything to find a GIF for that topic!",
    "Share what you're playing by using the Game Activity settings.",
    "Highlight text in your chat bar to bold, use italics, and more.",
    "Hide muted channels in a server by right clicking the server name.",
    "Customize Discord's appearance in the user settings menu.",
    "Link your favorite social media accounts in the connections settings.",
    "You can create channel categories to group and organize your channels.",
    "You can join up to 100 servers, and up to 200 with Nitro!",
    "You can drag and drop files onto Discord to upload them.",
    "Change each participant's volume by right-clicking them in a call.",
    "Right click to pin messages in a channel or DM to save them for later.",
    "Type a plus sign before an emoji name to turn it into a reaction.",
    "You can type /nick to quickly change your nickname in a server.",
    "You can type / to view bot commands and other built-in commands",
    "You can type ** around your words to make them bold.",
    "Ctrl+K to quickly find a previous conversation or channel.",
    "Alt+Click a message to mark it as unread.",
    "Shift+Esc to mark an entire server as read.",
    "Shift+Alt+Up or Down will navigate between unread channels",
    "Use Ctrl+/ to bring up the list of keyboard shortcuts.",
    "Shift+Enter to make a new line without sending your message.",
    "Holding Shift while clicking emoji allows you to send multiple emoji.",
    "You can press Up to quickly edit your most recent message.",
    "Statistically speaking, the majority of Discord users believe that pineapple and pizza is the most cursed food combo. Thank our Polls feature launch for this Discord Fact\u{2122}.",
];

/// Loading overlay should run after the startup splash. `--demo` skips it so
/// automated demo screenshots stay deterministic unless a loading review flag
/// is set (`AETHER_DEBUG_UI=...,loading`, `AETHER_LOADING_HOLD=1`,
/// `AETHER_LOADING_STATE=problems` or `AETHER_LOADING_TIP=...`).
/// `AETHER_NO_LOADING=1` disables it everywhere.
pub fn should_show(start_demo: bool) -> bool {
    if std::env::var("AETHER_NO_LOADING").as_deref() == Ok("1") {
        return false;
    }
    if !start_demo {
        return true;
    }
    let ui = std::env::var("AETHER_DEBUG_UI").unwrap_or_default();
    ui.split(',').any(|f| f == "loading")
        || std::env::var("AETHER_LOADING_HOLD").as_deref() == Ok("1")
        || std::env::var("AETHER_LOADING_STATE").is_ok()
        || std::env::var("AETHER_LOADING_TIP").is_ok()
}

/// Pure geometry matching the official CSS at a given tip line count.
/// `content` is flex-centered in the viewport; the text block is then pulled
/// up 20px by `position: relative; top: -20px` without affecting centering.
#[derive(Clone, Copy, Debug)]
pub struct LoadingLayout {
    pub content: Rect,
    pub spinner: Rect,
    pub title_center: Pos2,
    pub body_top: f32,
    pub body_center_x: f32,
    pub body_lines: usize,
}

pub fn layout(screen: Rect, body_lines: usize) -> LoadingLayout {
    let lines = body_lines.max(1);
    let body_h = lines as f32 * BODY_LINE_H;
    let content_h = SPINNER_PX + INLINE_GAP + TITLE_LINE_H + TITLE_MARGIN_BOTTOM + body_h;
    let content = Rect::from_min_size(
        Pos2::new(
            screen.center().x - TEXT_MAX_W / 2.0,
            screen.top() + (screen.height() - content_h) / 2.0,
        ),
        Vec2::new(TEXT_MAX_W, content_h),
    );
    let spinner = Rect::from_min_size(
        Pos2::new(content.center().x - SPINNER_PX / 2.0, content.top()),
        Vec2::splat(SPINNER_PX),
    );
    let title_top = content.top() + SPINNER_PX + INLINE_GAP - TEXT_SHIFT_UP;
    let title_center = Pos2::new(content.center().x, title_top + TITLE_LINE_H / 2.0);
    let body_top = title_top + TITLE_LINE_H + TITLE_MARGIN_BOTTOM;
    LoadingLayout {
        content,
        spinner,
        title_center,
        body_top,
        body_center_x: content.center().x,
        body_lines: lines,
    }
}

/// CSS `ease-out` = `cubic-bezier(0, 0, 0.58, 1)`.
fn css_ease_out(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let x = x.clamp(0.0, 1.0);
    let sample = |s: f32, p1: f32, p2: f32| {
        let inv = 1.0 - s;
        3.0 * inv * inv * s * p1 + 3.0 * inv * s * s * p2 + s * s * s
    };
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        if sample(mid, 0.0, 0.58) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    sample((lo + hi) * 0.5, 0.0, 1.0)
}

/// Official `data-fade=true` phase at `elapsed_ms` after the fade starts:
/// `(container_alpha, content_alpha, spinner_scale)`.
pub fn fade_state(elapsed_ms: u64) -> (f32, f32, f32) {
    let t = elapsed_ms as f32;
    let container = 1.0 - css_ease_out(t / FADE_CONTAINER_MS as f32);
    let content = 1.0 - css_ease_out(t / FADE_CONTENT_MS as f32);
    let scale = 1.0 - (1.0 - FADE_SCALE) * css_ease_out(t / FADE_CONTENT_MS as f32);
    (container, content * container, scale)
}

/// Official `.problems_oDjP9R` slide-in progress at `elapsed_ms` since the
/// overlay mounted: `0` until the 10 second timeout, then `0..=1` over the
/// 200 ms ease-out transform transition. `AETHER_LOADING_STATE=problems`
/// forces it fully visible for review/screenshots.
pub fn problems_progress(elapsed_ms: u64, forced: bool) -> f32 {
    if forced {
        return 1.0;
    }
    if elapsed_ms < PROBLEMS_DELAY_MS {
        return 0.0;
    }
    css_ease_out((elapsed_ms - PROBLEMS_DELAY_MS) as f32 / PROBLEMS_SLIDE_MS as f32)
}

/// Geometry of the bottom-anchored `.problems_oDjP9R` block at 1400x860.
#[derive(Clone, Copy, Debug)]
pub struct ProblemsLayout {
    /// Top edge when fully slid in (`screen.bottom() - 71.234`).
    pub top: f32,
    pub center_x: f32,
    /// Centre of the 14px `.problemsText_oDjP9R` line.
    pub text_center_y: f32,
    /// Top and centre of the `.links_oDjP9R` row line box.
    pub row_top: f32,
    pub row_center_y: f32,
}

pub fn problems_layout(screen: Rect) -> ProblemsLayout {
    let top = screen.bottom() - PROBLEMS_H;
    let text_center_y = top + PROBLEMS_TEXT_H / 2.0;
    let row_top = top + PROBLEMS_TEXT_H + PROBLEMS_TEXT_MB;
    ProblemsLayout {
        top,
        center_x: screen.center().x,
        text_center_y,
        row_top,
        row_center_y: row_top + PROBLEMS_ROW_H / 2.0,
    }
}

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Greedy word wrap at the official 300px max width, using the same gg sans
/// advance widths as the rendered labels. The official DOM wraps at spaces;
/// explicit newlines are preserved as hard breaks.
pub fn wrap_lines(ctx: &Context, text: &str, max_w: f32) -> Vec<String> {
    let font = FontId::new(16.0, FontFamily::Name(Arc::from("gg_sans_400")));
    // epaint quantizes gg sans to whole-pixel raster scales; 16px layout lands
    // ~1.8% narrower than Chrome's 16px DOM advance (e.g. the Bonfire tip's
    // first line is 272.97px here vs 277.65px in Chrome). Calibrate the wrap
    // measurement so line breaks match the official 300px max-width.
    const WRAP_SCALE: f32 = 1.018;
    let measure = |s: &str| -> f32 {
        ctx.fonts(|f| {
            f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
                * WRAP_SCALE
        })
    };
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if current.is_empty() || measure(&candidate) <= max_w {
                current = candidate;
            } else {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
            }
        }
        if !current.is_empty() || paragraph.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn pick_tip() -> String {
    if let Ok(v) = std::env::var("AETHER_LOADING_TIP") {
        if let Ok(i) = v.parse::<usize>() {
            if let Some(tip) = TIPS.get(i) {
                return (*tip).to_string();
            }
        }
        if !v.is_empty() {
            return v;
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0);
    let seed = nanos ^ (std::process::id() as usize).wrapping_mul(0x9e37_79b9);
    TIPS[seed % TIPS.len()].to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingAction {
    /// Still fully opaque (or held); overlay was painted by the caller.
    Continue,
    /// `data-fade=true`: paint the normal UI underneath, then the overlay with
    /// this fade elapsed time on top.
    Fading { elapsed_ms: u64 },
    /// The 200 ms fade has finished; switch to the saved next mode.
    Finished,
}

pub struct LoadingState {
    started: Instant,
    loading_ms: u64,
    hold: bool,
    /// When set, keep the connecting screen up until the gateway delivers
    /// READY (used after an in-app sign-in / password reset).
    wait_ready: bool,
    force_problems: bool,
    tip: String,
    body_lines: Vec<String>,
    anim_rx: Option<flume::Receiver<Result<Animation, String>>>,
    anim: Option<Arc<Animation>>,
    texture: Option<TextureHandle>,
    fallback: Option<TextureHandle>,
    fallback_failed: bool,
    status_icon: Option<TextureHandle>,
    current: usize,
    anim_started: Instant,
}

impl LoadingState {
    pub fn new(_ctx: &Context) -> Self {
        let hold = std::env::var("AETHER_LOADING_HOLD").as_deref() == Ok("1");
        let force_problems = std::env::var("AETHER_LOADING_STATE")
            .map(|v| v.eq_ignore_ascii_case("problems"))
            .unwrap_or(false);
        let loading_ms = std::env::var("AETHER_LOADING_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&v| v > 0)
            .unwrap_or(DEFAULT_MS);
        let tip = pick_tip();

        // Decode the 64-frame official spinner off the UI thread; the official
        // fallback PNG is painted until the animation is ready.
        let (tx, rx) = flume::bounded(1);
        std::thread::Builder::new()
            .name("aether-loading".into())
            .spawn(move || {
                let res = aether_cache::decode_animation(APP_SPINNER_WEBP, 400);
                let _ = tx.send(res);
            })
            .ok();

        Self {
            started: Instant::now(),
            loading_ms,
            hold,
            wait_ready: false,
            force_problems,
            tip,
            // Measured on the first paint frame: egui fonts are unavailable
            // during `AetherApp::new` (before the first Context::run).
            body_lines: Vec::new(),
            anim_rx: Some(rx),
            anim: None,
            texture: None,
            fallback: None,
            fallback_failed: false,
            status_icon: None,
            current: 0,
            anim_started: Instant::now(),
        }
    }

    pub fn tip(&self) -> &str {
        &self.tip
    }

    /// Keep the connecting screen visible until the caller marks the session
    /// ready (gateway READY); the usual minimum display time still applies.
    pub fn wait_for_ready(&mut self) {
        self.wait_ready = true;
    }

    /// The session is ready: allow the normal fade/exit once the minimum
    /// display time has elapsed.
    pub fn mark_ready(&mut self) {
        self.wait_ready = false;
    }

    pub fn is_waiting_for_ready(&self) -> bool {
        self.wait_ready
    }

    /// Poll the decode thread and advance the looping official spinner.
    fn update_animation(&mut self, ctx: &Context) -> Option<u64> {
        if self.fallback.is_none() && !self.fallback_failed {
            match aether_cache::decode_animation(APP_SPINNER_PNG, 400) {
                Ok(still) => {
                    self.fallback = Some(ctx.load_texture(
                        "loading-spinner-fallback",
                        still.frames[0].clone(),
                        TextureOptions::LINEAR,
                    ));
                }
                Err(e) => {
                    self.fallback_failed = true;
                    tracing::warn!("loading fallback decode failed: {e}");
                }
            }
        }
        if let Some(rx) = &self.anim_rx {
            if let Ok(res) = rx.try_recv() {
                self.anim_rx = None;
                match res {
                    Ok(anim) => {
                        let handle = ctx.load_texture(
                            "loading-spinner",
                            anim.frames[0].clone(),
                            TextureOptions::LINEAR,
                        );
                        self.anim = Some(Arc::new(anim));
                        self.texture = Some(handle);
                        self.current = 0;
                        self.anim_started = Instant::now();
                    }
                    Err(e) => tracing::warn!("loading spinner decode failed: {e}"),
                }
            }
        }
        let (anim, handle) = (self.anim.as_ref()?, self.texture.as_mut()?);
        let total = anim.total_ms().max(1);
        let t = (self.anim_started.elapsed().as_millis() as u64) % total;
        let mut acc = 0u64;
        let mut idx = anim.frames.len() - 1;
        let mut remaining = 1u64;
        for (i, &d) in anim.delays_ms.iter().enumerate() {
            let d = d.max(1) as u64;
            if t < acc + d {
                idx = i;
                remaining = acc + d - t;
                break;
            }
            acc += d;
        }
        if idx != self.current && idx < anim.frames.len() {
            self.current = idx;
            handle.set(anim.frames[idx].clone(), TextureOptions::LINEAR);
        }
        Some(remaining.clamp(1, 16))
    }

    fn phase_at(&self, elapsed_ms: u64) -> LoadingAction {
        if self.hold || self.wait_ready || elapsed_ms < self.loading_ms {
            return LoadingAction::Continue;
        }
        let fade_ms = elapsed_ms - self.loading_ms;
        if fade_ms >= FADE_CONTAINER_MS {
            LoadingAction::Finished
        } else {
            LoadingAction::Fading {
                elapsed_ms: fade_ms,
            }
        }
    }

    /// Advance the lifecycle without painting, so the caller can draw the
    /// faded-through UI underneath during the exit transition.
    pub fn tick(&mut self, ctx: &Context) -> LoadingAction {
        self.update_animation(ctx);
        let elapsed_ms = self.started.elapsed().as_millis() as u64;
        self.phase_at(elapsed_ms)
    }

    /// Paint the overlay. Pass `Some(fade_ms)` during the 200 ms exit fade so
    /// the container, text and spinner animate with the official CSS timing.
    pub fn paint(&mut self, ctx: &Context, fade_ms: Option<u64>) {
        if self.body_lines.is_empty() {
            self.body_lines = wrap_lines(ctx, &self.tip, TEXT_MAX_W);
        }
        let wait_ms = self.update_animation(ctx);
        let elapsed_ms = self.started.elapsed().as_millis() as u64;
        let (container_a, content_a, scale) = match fade_ms {
            Some(ms) => fade_state(ms),
            None => (1.0, 1.0, 1.0),
        };
        let screen = ctx.screen_rect();
        let lay = layout(screen, self.body_lines.len());
        // Official CSS is 16px; unlike the splash's 500-weight status line,
        // epaint's 16px advances match Chrome's gg sans 16px wrapping width
        // (299.84px for the Bonfire tip's second line).
        let title_font = FontId::new(16.0, FontFamily::Name(Arc::from("gg_sans_500")));
        let body_font = FontId::new(16.0, FontFamily::Name(Arc::from("gg_sans_400")));
        let link_font = FontId::new(16.0, FontFamily::Name(Arc::from("gg_sans_500")));
        let problems_font = FontId::new(14.0, FontFamily::Name(Arc::from("gg_sans_400")));

        if self.status_icon.is_none() {
            if let Ok(img) = image::load_from_memory(STATUS_ICON_PNG) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    rgba.as_raw(),
                );
                self.status_icon = Some(ctx.load_texture(
                    "loading-status-icon",
                    color_image,
                    TextureOptions::LINEAR,
                ));
            }
        }

        let problems_p = problems_progress(elapsed_ms, self.force_problems);
        let show_problems = problems_p > 0.001 && container_a > 0.001;
        let mut clicked_url: Option<&'static str> = None;

        // Use a foreground Area rather than another CentralPanel: during the
        // exit fade the caller has already drawn the destination screen, and
        // this layer sits over it with the official translucent background.
        egui::Area::new(Id::new("loading-overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                ui.set_min_size(screen.size());
                let p = ui.painter().with_clip_rect(screen);
                let bg = if fade_ms.is_some() {
                    with_alpha(BG(), container_a)
                } else {
                    BG()
                };
                p.rect_filled(screen, 0.0, bg);

                // Electron shell: `body { -webkit-app-region: drag }` while the
                // app boot screen owns the window.
                if fade_ms.is_none() {
                    let drag = ui.interact(screen, Id::new("loading-drag"), Sense::drag());
                    if drag.drag_started() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                }

                // Official spinner: 200x200, fades 150ms and scales to 0.5.
                let image_rect = if (scale - 1.0).abs() > f32::EPSILON {
                    Rect::from_center_size(lay.spinner.center(), lay.spinner.size() * scale)
                } else {
                    lay.spinner
                };
                let tint = Color32::from_white_alpha(
                    (content_a.clamp(0.0, 1.0) * 255.0).round() as u8,
                );
                if content_a > 0.001 {
                    if let Some(tex) = &self.texture {
                        p.image(
                            tex.id(),
                            image_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            tint,
                        );
                    } else if let Some(tex) = &self.fallback {
                        p.image(
                            tex.id(),
                            image_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            tint,
                        );
                    }

                    // Official `.tipTitle`: 16px/500, #abacb2, 8px gap below.
                    p.text(
                        lay.title_center,
                        Align2::CENTER_CENTER,
                        "Did you know",
                        title_font.clone(),
                        with_alpha(TITLE_COLOR(), content_a),
                    );
                    // Official `.tip`: 16px/400, 20px line-height, 300px wide.
                    for (i, line) in self.body_lines.iter().enumerate() {
                        let center = Pos2::new(
                            lay.body_center_x,
                            lay.body_top + i as f32 * BODY_LINE_H + BODY_LINE_H / 2.0,
                        );
                        p.text(
                            center,
                            Align2::CENTER_CENTER,
                            line,
                            body_font.clone(),
                            with_alpha(BODY_COLOR(), content_a),
                        );
                    }
                }

                // Official `.problems_oDjP9R.slideIn_oDjP9R`: bottom-anchored
                // footer that slides up 100% -> 0 over 200ms ease-out after
                // the 10s connection timeout.
                if show_problems {
                    let pl = problems_layout(screen);
                    let slide_y = (1.0 - problems_p) * PROBLEMS_H;
                    let footer_alpha = container_a.clamp(0.0, 1.0);
                    p.text(
                        Pos2::new(pl.center_x, pl.text_center_y + slide_y),
                        Align2::CENTER_CENTER,
                        PROBLEMS_TEXT,
                        problems_font.clone(),
                        with_alpha(BODY_COLOR(), footer_alpha),
                    );

                    let measure = |s: &str| -> f32 {
                        ctx.fonts(|f| {
                            f.layout_no_wrap(s.to_string(), link_font.clone(), Color32::WHITE)
                                .size()
                                .x
                        })
                    };
                    let w1 = PROBLEMS_LINK_PREFIX
                        + PROBLEMS_ICON_PX
                        + PROBLEMS_ICON_GAP
                        + measure(PROBLEMS_TWEET);
                    let w2 = PROBLEMS_LINK_PREFIX
                        + PROBLEMS_ICON_PX
                        + PROBLEMS_ICON_GAP
                        + measure(PROBLEMS_STATUS);
                    let total = w1 + PROBLEMS_LINK_GAP + w2;
                    let x0 = pl.center_x - total / 2.0;
                    let row_cy = pl.row_center_y + slide_y;
                    let links = [
                        (x0, w1, PROBLEMS_TWEET, TWITTER_SUPPORT_URL, false),
                        (
                            x0 + w1 + PROBLEMS_LINK_GAP,
                            w2,
                            PROBLEMS_STATUS,
                            STATUS_URL,
                            true,
                        ),
                    ];
                    for (lx, lw, label, url, is_status) in links {
                        let rect = Rect::from_min_size(
                            Pos2::new(lx, pl.row_top + slide_y),
                            Vec2::new(lw, PROBLEMS_ROW_H),
                        );
                        let resp = ui.interact(rect, Id::new(("loading-link", url)), Sense::click());
                        let hover = fade_ms.is_none() && resp.hovered();
                        let alpha = footer_alpha * if hover { 0.8 } else { 1.0 };
                        let color = with_alpha(LINK_COLOR(), alpha);
                        if hover {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if fade_ms.is_none() && resp.clicked() {
                            clicked_url = Some(url);
                        }
                        let icon_rect = Rect::from_min_size(
                            Pos2::new(lx + PROBLEMS_LINK_PREFIX, row_cy - PROBLEMS_ICON_PX / 2.0),
                            Vec2::splat(PROBLEMS_ICON_PX),
                        );
                        if is_status {
                            if let Some(tex) = &self.status_icon {
                                p.image(
                                    tex.id(),
                                    icon_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    color,
                                );
                            }
                        } else {
                            crate::official_icons::draw_named(&p, "x_neutral", icon_rect, color);
                        }
                        p.text(
                            Pos2::new(icon_rect.right() + PROBLEMS_ICON_GAP, row_cy),
                            Align2::LEFT_CENTER,
                            label,
                            link_font.clone(),
                            color,
                        );
                    }
                }
            });

        if let Some(url) = clicked_url {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }

        if let Some(ms) = wait_ms {
            if fade_ms.is_none() {
                ctx.request_repaint_after(Duration::from_millis(ms));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_tip_catalog_is_complete_and_nul_free() {
        assert_eq!(TIPS.len(), 59);
        assert!(TIPS.iter().any(|t| t.starts_with("Discord was almost called Bonfire")));
        assert!(TIPS.iter().any(|t| t.contains("Discord\u{2019}s official birthday")));
        assert!(TIPS.iter().any(|t| t.contains("Discord Fact\u{2122}")));
        assert!(TIPS.iter().all(|t| !t.contains('\0')));
        assert!(TIPS.iter().all(|t| !t.is_empty()));
    }

    #[test]
    fn layout_matches_official_css_at_1400x860() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 860.0));
        let lay = layout(screen, 3);
        // Chrome getBoundingClientRect() at 1400x860:
        // content = 300x287 at (550, 286.5), video 200x200 at (600, 286.5),
        // text top = 469.5 (normal 489.5 shifted -20), tip top = 493.5.
        assert!((lay.content.min.x - 550.0).abs() < 0.01);
        assert!((lay.content.min.y - 286.5).abs() < 0.01);
        assert!((lay.content.width() - 300.0).abs() < 0.01);
        assert!((lay.content.height() - 287.0).abs() < 0.01);
        assert_eq!(lay.spinner.min, Pos2::new(600.0, 286.5));
        assert_eq!(lay.spinner.size(), Vec2::new(200.0, 200.0));
        assert!((lay.title_center.x - 700.0).abs() < 0.01);
        assert!((lay.title_center.y - 477.5).abs() < 0.01);
        assert!((lay.body_top - 493.5).abs() < 0.01);

        // Longer tips grow the centered content column and move both blocks.
        let tall = layout(screen, 5);
        let expected_h = 200.0 + 3.0 + 16.0 + 8.0 + 100.0;
        assert!((tall.content.height() - expected_h).abs() < 0.01);
        assert!((tall.content.top() - (860.0 - expected_h) / 2.0).abs() < 0.01);
        assert_eq!(tall.spinner.top(), tall.content.top());
        assert!((tall.body_top - (tall.content.top() + 200.0 + 3.0 - 20.0 + 24.0)).abs() < 0.01);
    }

    #[test]
    fn official_fade_timing_matches_css() {
        let (c, t, s) = fade_state(0);
        assert!((c - 1.0).abs() < 0.001);
        assert!((t - 1.0).abs() < 0.001);
        assert!((s - 1.0).abs() < 0.001);

        let (c, t, s) = fade_state(FADE_CONTENT_MS);
        assert!(c > 0.0 && c < 1.0);
        assert!(t.abs() < 0.001);
        assert!((s - FADE_SCALE).abs() < 0.001);

        let (c, t, s) = fade_state(FADE_CONTAINER_MS);
        assert!(c.abs() < 0.001);
        assert!(t.abs() < 0.001);
        assert!((s - FADE_SCALE).abs() < 0.001);
    }

    #[test]
    fn problems_footer_matches_official_geometry_at_1400x860() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 860.0));
        let pl = problems_layout(screen);
        // Chrome getBoundingClientRect() measurements of .problems_oDjP9R,
        // .problemsText_oDjP9R and the links row at 1400x860:
        // problems y=788.766 h=71.234; text y=788.766 h=14;
        // links wrap y=810.766 h=17.234, bottom = 860 - 32 padding.
        assert!((pl.top - 788.766).abs() < 0.01);
        assert!((pl.center_x - 700.0).abs() < 0.01);
        assert!((pl.text_center_y - 795.766).abs() < 0.01);
        assert!((pl.row_top - 810.766).abs() < 0.01);
        assert!((pl.row_center_y - 819.383).abs() < 0.01);
        assert!((pl.top + PROBLEMS_H - PROBLEMS_PAD_BOTTOM - (screen.bottom() - 32.0)).abs() < 0.01);
        assert!((PROBLEMS_H - 71.234).abs() < 0.001);
    }

    #[test]
    fn problems_footer_waits_10s_and_slides_in_200ms() {
        assert_eq!(problems_progress(0, false), 0.0);
        assert_eq!(problems_progress(PROBLEMS_DELAY_MS - 1, false), 0.0);
        assert_eq!(problems_progress(PROBLEMS_DELAY_MS, false), 0.0);
        let mid = problems_progress(PROBLEMS_DELAY_MS + PROBLEMS_SLIDE_MS / 2, false);
        assert!(mid > 0.5 && mid < 1.0, "ease-out midpoint should be >0.5, got {mid}");
        assert!((problems_progress(
            PROBLEMS_DELAY_MS + PROBLEMS_SLIDE_MS,
            false
        ) - 1.0)
            .abs()
            < 0.001);
        assert_eq!(problems_progress(0, true), 1.0);
        assert_eq!(PROBLEMS_DELAY_MS, 10_000);
        assert_eq!(PROBLEMS_SLIDE_MS, 200);
    }

    #[test]
    fn problems_strings_urls_and_icon_are_official() {
        assert_eq!(PROBLEMS_TEXT, "Connection problems? Let us know!");
        assert_eq!(PROBLEMS_TWEET, "Tweet Us");
        assert_eq!(PROBLEMS_STATUS, "Server Status");
        assert_eq!(TWITTER_SUPPORT_URL, "https://twitter.com/discord_support");
        assert_eq!(STATUS_URL, "https://discordstatus.com");
        let icon = image::load_from_memory(STATUS_ICON_PNG)
            .expect("decode official status icon")
            .to_rgba8();
        assert_eq!(icon.dimensions(), (112, 112));
        assert_eq!(icon.get_pixel(0, 0).0[3], 0);
        assert!(icon.pixels().any(|p| p.0[3] > 200 && p.0[0] == 255));
        // LINK_COLOR() = --text-link computed from official dark theme oklab.
        assert_eq!((LINK_COLOR().r(), LINK_COLOR().g(), LINK_COLOR().b()), (0x4d, 0x96, 0xee));
    }

    #[test]
    fn loading_waits_for_ready_gate_after_minimum_time() {
        let ctx = Context::default();
        let mut state = LoadingState::new(&ctx);
        state.loading_ms = 10;
        assert_eq!(state.phase_at(0), LoadingAction::Continue);
        state.wait_for_ready();
        assert!(state.is_waiting_for_ready());
        assert_eq!(state.phase_at(10_000), LoadingAction::Continue);
        state.mark_ready();
        assert!(!state.is_waiting_for_ready());
        assert_eq!(
            state.phase_at(10),
            LoadingAction::Fading { elapsed_ms: 0 }
        );
        assert_eq!(
            state.phase_at(10 + FADE_CONTAINER_MS / 2),
            LoadingAction::Fading {
                elapsed_ms: FADE_CONTAINER_MS / 2
            }
        );
        assert_eq!(
            state.phase_at(10 + FADE_CONTAINER_MS),
            LoadingAction::Finished
        );
    }

    #[test]
    fn loading_state_constructs_before_first_context_run() {
        // AetherApp::new constructs LoadingState before egui's first
        // Context::run, when fonts are not available yet; construction must
        // defer tip measurement to paint instead of panicking.
        let ctx = Context::default();
        let state = LoadingState::new(&ctx);
        assert!(!state.tip().is_empty());
        assert!(state.body_lines.is_empty());
    }

    #[test]
    fn bundled_spinner_animation_is_official_asset() {
        let anim = aether_cache::decode_animation(APP_SPINNER_WEBP, 400)
            .expect("decode official dark app-spinner");
        assert_eq!(anim.frames.len(), 64);
        assert_eq!(anim.frames[0].size, [400, 400]);
        assert_eq!(anim.total_ms(), 1067);
        assert!(anim.frames.iter().skip(1).any(|f| f != &anim.frames[0]));
        // Transparent animation: corners are clear, centre pixels include the
        // opaque white Clyde mark.
        assert_eq!(anim.frames[0].pixels[0].a(), 0);
        assert!(anim.frames[0]
            .pixels
            .iter()
            .any(|p| p.a() == 255 && p.r() == 255 && p.g() == 255 && p.b() == 255));
    }

    #[test]
    fn bundled_fallback_png_is_official_asset() {
        let still = aether_cache::decode_animation(APP_SPINNER_PNG, 400)
            .expect("decode official fallback PNG");
        assert_eq!(still.frames.len(), 1);
        assert_eq!(still.frames[0].size, [400, 400]);
        assert_eq!(still.frames[0].pixels[0].a(), 0);
        assert!(still.frames[0]
            .pixels
            .iter()
            .any(|p| p.a() == 255 && p.r() == 255 && p.g() == 255 && p.b() == 255));
    }

    #[test]
    fn official_tip_wraps_within_300px_and_breaks_into_three_lines() {
        let ctx = Context::default();
        crate::display_name::install_fonts(&ctx);
        let mut lines = Vec::new();
        let _ = ctx.run(Default::default(), |ctx| {
            let tip = TIPS[10]; // Bonfire tip shown in the official DOM capture.
            lines = wrap_lines(ctx, tip, TEXT_MAX_W);
        });
        assert_eq!(
            lines,
            vec![
                "Discord was almost called Bonfire before",
                "we picked our name. It was meant to be nice",
                "and cozy."
            ]
        );
    }
}
