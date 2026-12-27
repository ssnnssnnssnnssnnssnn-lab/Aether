//! Official Discord desktop splash screen (startup / updater window).
//!
//! Ported from the official Electron shell bundle (`1.0.9275` `_app.asar`):
//! - window: 300x350 on Windows/Linux (300x300 on macOS), frameless,
//!   non-resizable, centered, background `--account-grey` (#282b30);
//! - content (`splashScreenPreload.js` + `splash/index.css`): a 200x200
//!   `videos/connecting.webp` animation, followed by the 16px/500 gg sans
//!   status line shifted up 30px (`Checking for updates…`, `Starting…`, and
//!   the updater download/install/failure states) and an optional 180x8
//!   progress bar (`--grey-3` front fill, 40% buffered fill behind it);
//! - the whole window is a drag region (`-webkit-app-region: drag`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, Context, FontFamily, FontId, Id, Pos2, Rect, Sense, TextureHandle,
    TextureOptions, Vec2,
};

use aether_cache::Animation;
use crate::theme;

/// Official `videos/connecting.webp` (animated 400x400 WebP, 64 frames,
/// 1066 ms loop, white Discord Clyde mark on transparent alpha).
const CONNECTING_WEBP: &[u8] = include_bytes!("../../assets/splash/connecting.webp");

/// Official `--account-grey`.
const BG: Color32 = theme::raw(0x282b30);
/// Official `--grey-3`, used for both progress fills.
const PROGRESS_FILL: Color32 = theme::raw(0x737f8d);
/// `rgba(255, 255, 255, 0.1)` progress track.
const PROGRESS_TRACK: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);

/// Official `LOADING_WINDOW_WIDTH`.
pub const WIDTH: f32 = 300.0;
/// Official `LOADING_WINDOW_HEIGHT` (`darwin === 300`, otherwise `350`).
pub const HEIGHT: f32 = if cfg!(target_os = "macos") { 300.0 } else { 350.0 };

/// How long the startup sequence spends on "Checking for updates…" before
/// switching to "Starting…" and handing off to the main window.
const CHECK_MS: u64 = 1000;
const TOTAL_MS: u64 = 1600;

/// Splash updater states (`SplashUpdateProgress::getStatusText` /
/// `getProgressFills` in the official bundle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplashStatus {
    CheckingForUpdates,
    Downloading {
        current: u32,
        total: u32,
        downloads: f32,
        installs: f32,
    },
    Installing {
        current: u32,
        total: u32,
        downloads: f32,
        installs: f32,
    },
    UpdateFailure {
        seconds: u32,
    },
    Launching,
}

impl SplashStatus {
    /// Exact official status strings.
    pub fn text(self) -> String {
        match self {
            SplashStatus::CheckingForUpdates => "Checking for updates…".into(),
            SplashStatus::Downloading { current, total, .. } => {
                if current == 0 {
                    "Downloading updates…".into()
                } else {
                    format!("Downloading update {current} of {total}…")
                }
            }
            SplashStatus::Installing { current, total, .. } => {
                if current == 0 {
                    "Installing updates…".into()
                } else {
                    format!("Installing update {current} of {total}…")
                }
            }
            SplashStatus::UpdateFailure { seconds } => {
                format!("Update failed — retrying in {seconds} sec…")
            }
            SplashStatus::Launching => "Starting…".into(),
        }
    }

    /// `(back, front)` progress fractions: `back` is the download grant
    /// (40% opaque buffered fill), `front` is the install fill, clamped to the
    /// download grant just like the official `getProgressFills`.
    pub fn progress_fills(self) -> Option<(f32, f32)> {
        match self {
            SplashStatus::Downloading { downloads, installs, .. }
            | SplashStatus::Installing { downloads, installs, .. } => {
                Some((downloads.clamp(0.0, 1.0), installs.min(downloads).clamp(0.0, 1.0)))
            }
            _ => None,
        }
    }
}

/// Screen geometry derived from the official CSS box model:
/// - `#splash` fills the window with `padding-bottom: 10px` and flex-centers
///   `.splash-inner`;
/// - `.splash-inner` = 200px `<img>` line box (204px with baseline descent) +
///   `.splash-text` (21px status line + 10px margin + 8px progress row) =
///   243px, with `.splash-text` shifted up by `top: -30px`.
#[derive(Clone, Copy, Debug)]
pub struct SplashLayout {
    pub image: Rect,
    pub status_center: Pos2,
    pub progress: Rect,
}

pub fn layout(screen: Rect) -> SplashLayout {
    // Chrome's getBoundingClientRect() on the official splash DOM at 300x350:
    // `.splash-inner` = 243px tall (200px image line box 204px + 39px text
    // block), `.splash-status` line box = 21px, progress row starts 10px below.
    const INNER_H: f32 = 243.0;
    const IMAGE_LINE_H: f32 = 204.0;
    const STATUS_LINE_H: f32 = 21.0;
    let inner_top = screen.top() + (screen.height() - 10.0 - INNER_H) / 2.0;
    let cx = screen.center().x;
    let image = Rect::from_min_size(Pos2::new(cx - 100.0, inner_top), Vec2::splat(200.0));
    let text_top = inner_top + IMAGE_LINE_H - 30.0;
    let status_center = Pos2::new(cx, text_top + STATUS_LINE_H / 2.0);
    let progress = Rect::from_min_size(
        Pos2::new(cx - 90.0, text_top + STATUS_LINE_H + 10.0),
        Vec2::new(180.0, 8.0),
    );
    SplashLayout { image, status_center, progress }
}

/// Splash window should be shown for normal launches. `--demo` skips it so
/// automated UI screenshots stay deterministic, unless a splash review flag
/// is set (`AETHER_DEBUG_UI=...,splash` or `AETHER_SPLASH_HOLD=1` /
/// `AETHER_SPLASH_STATE=...`). `AETHER_NO_SPLASH=1` disables it everywhere.
pub fn should_show(start_demo: bool) -> bool {
    if std::env::var("AETHER_NO_SPLASH").as_deref() == Ok("1") {
        return false;
    }
    if !start_demo {
        return true;
    }
    let ui = std::env::var("AETHER_DEBUG_UI").unwrap_or_default();
    ui.split(',').any(|f| f == "splash")
        || std::env::var("AETHER_SPLASH_HOLD").as_deref() == Ok("1")
        || std::env::var("AETHER_SPLASH_STATE").is_ok()
}

pub enum SplashAction {
    /// Keep showing the splash; a repaint is already scheduled.
    Continue,
    /// Splash finished this frame: resize the root viewport to the main window.
    StartClosing,
    /// The viewport has been resized; switch to the normal app UI this frame.
    Finished,
}

pub struct SplashState {
    started: Instant,
    closing: bool,
    closing_since: Option<Instant>,
    hold: bool,
    check_ms: u64,
    total_ms: u64,
    forced: Option<SplashStatus>,
    anim_rx: Option<flume::Receiver<Result<Animation, String>>>,
    anim: Option<Arc<Animation>>,
    texture: Option<TextureHandle>,
    current: usize,
    anim_started: Instant,
}

impl SplashState {
    pub fn new() -> Self {
        let forced = debug_forced_state();
        let hold = match std::env::var("AETHER_SPLASH_HOLD").as_deref() {
            Ok("1") => true,
            Ok("0") => false,
            _ => forced.is_some(),
        };
        let total_ms = std::env::var("AETHER_SPLASH_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&v| v > 0)
            .unwrap_or(TOTAL_MS);
        let check_ms = CHECK_MS.min(total_ms.saturating_sub(100));

        // Decode the 64-frame official WebP off the UI thread so the splash
        // window paints immediately; the status text and background are
        // visible while the animation decodes.
        let (tx, rx) = flume::bounded(1);
        std::thread::Builder::new()
            .name("aether-splash".into())
            .spawn(move || {
                let res = aether_cache::decode_animation(CONNECTING_WEBP, 400);
                let _ = tx.send(res);
            })
            .ok();

        Self {
            started: Instant::now(),
            closing: false,
            closing_since: None,
            hold,
            check_ms,
            total_ms,
            forced,
            anim_rx: Some(rx),
            anim: None,
            texture: None,
            current: 0,
            anim_started: Instant::now(),
        }
    }

    fn current_status(&self, elapsed_ms: u64) -> SplashStatus {
        if let Some(forced) = self.forced {
            return forced;
        }
        if elapsed_ms < self.check_ms {
            SplashStatus::CheckingForUpdates
        } else {
            SplashStatus::Launching
        }
    }

    /// Poll the decode thread and advance the looping official animation.
    fn update_animation(&mut self, ctx: &Context) -> Option<u64> {
        if let Some(rx) = &self.anim_rx {
            if let Ok(res) = rx.try_recv() {
                self.anim_rx = None;
                match res {
                    Ok(anim) => {
                        let handle = ctx.load_texture(
                            "splash-connecting",
                            anim.frames[0].clone(),
                            TextureOptions::LINEAR,
                        );
                        self.anim = Some(Arc::new(anim));
                        self.texture = Some(handle);
                        self.current = 0;
                        self.anim_started = Instant::now();
                    }
                    Err(e) => tracing::warn!("splash animation decode failed: {e}"),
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

    fn paint(&mut self, ctx: &Context, elapsed_ms: u64) {
        let wait_ms = self.update_animation(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG))
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                // Official CSS: body { -webkit-app-region: drag } - the whole
                // splash window can be dragged.
                let drag = ui.interact(screen, Id::new("splash-drag"), Sense::click_and_drag());
                if drag.drag_started() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                let lay = layout(screen);
                let p = ui.painter();
                if let Some(tex) = &self.texture {
                    p.image(
                        tex.id(),
                        lay.image,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }

                let status = self.current_status(elapsed_ms);
                // Official `.splash-status`: 16px gg sans 500, white.
                // epaint scales by the font's hhea height (1334/1000) and
                // quantizes the raster scale to whole physical pixels; 16.5
                // lands on the 22px scale that measures 170px for
                // "Installing update 1 of 2…", matching Chrome's official
                // 16px DOM advance width.
                let font = FontId::new(
                    16.5,
                    FontFamily::Name(Arc::from("gg_sans_500")),
                );
                p.text(
                    lay.status_center,
                    Align2::CENTER_CENTER,
                    status.text(),
                    font,
                    Color32::WHITE,
                );

                if let Some((back, front)) = status.progress_fills() {
                    let bar = lay.progress;
                    p.rect_filled(bar, 4.0, PROGRESS_TRACK);
                    if back > 0.0 {
                        let w = (bar.width() * back).clamp(0.0, bar.width());
                        if w > 0.5 {
                            p.rect_filled(
                                Rect::from_min_size(bar.min, Vec2::new(w, bar.height())),
                                4.0,
                                Color32::from_rgba_unmultiplied(0x73, 0x7f, 0x8d, 102),
                            );
                        }
                    }
                    if front > 0.0 {
                        let w = (bar.width() * front).clamp(0.0, bar.width());
                        if w > 0.5 {
                            let fill =
                                Rect::from_min_size(bar.min, Vec2::new(w, bar.height()));
                            // Official `.complete` box-shadow:
                            // 0 2px 4px 0 rgba(0, 0, 0, 0.1)
                            let shadow = egui::epaint::Shadow {
                                offset: [0, 2],
                                blur: 4,
                                spread: 0,
                                color: Color32::from_rgba_unmultiplied(0, 0, 0, 26),
                            };
                            p.add(shadow.as_shape(fill, 4.0));
                            p.rect_filled(fill, 4.0, PROGRESS_FILL);
                            // inset 0 1px 0 0 rgba(255, 255, 255, 0.1)
                            if fill.width() > 8.0 {
                                p.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(fill.left() + 4.0, fill.top()),
                                        Vec2::new(fill.width() - 8.0, 1.0),
                                    ),
                                    0.0,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                                );
                            }
                        }
                    }
                }
            });
        ctx.request_repaint_after(Duration::from_millis(wait_ms.unwrap_or(8)));
    }

    /// Paint the splash and drive its lifecycle. Called once per frame while
    /// `store.mode == Mode::Splash`.
    pub fn update(&mut self, ctx: &Context) -> SplashAction {
        if self.closing {
            let timed_out = self
                .closing_since
                .is_some_and(|t| t.elapsed() > Duration::from_millis(500));
            if ctx.screen_rect().width() >= 900.0 || timed_out {
                return SplashAction::Finished;
            }
            // Keep painting the splash at its original size until winit has
            // processed the resize command, so the login/main UI never flashes
            // in the tiny 300x350 window for a frame.
            self.paint(ctx, self.total_ms);
            ctx.request_repaint_after(Duration::from_millis(16));
            return SplashAction::Continue;
        }

        let elapsed_ms = self.started.elapsed().as_millis() as u64;
        let done = !self.hold && elapsed_ms >= self.total_ms;
        self.paint(ctx, elapsed_ms);
        if done {
            self.closing = true;
            self.closing_since = Some(Instant::now());
            ctx.request_repaint();
            SplashAction::StartClosing
        } else {
            SplashAction::Continue
        }
    }
}

/// Optional review states for visual verification:
/// `AETHER_SPLASH_STATE=downloading|installing|failure|launching|checking`
/// mirrors the official updater states (and holds the splash on screen).
fn debug_forced_state() -> Option<SplashStatus> {
    let value = std::env::var("AETHER_SPLASH_STATE").ok()?;
    match value.as_str() {
        "checking" | "checking-for-updates" => Some(SplashStatus::CheckingForUpdates),
        "downloading" | "downloading-updates" => Some(SplashStatus::Downloading {
            current: 1,
            total: 2,
            downloads: 0.42,
            installs: 0.10,
        }),
        "installing" | "installing-updates" => Some(SplashStatus::Installing {
            current: 1,
            total: 2,
            downloads: 1.0,
            installs: 0.62,
        }),
        "failure" | "update-failure" => Some(SplashStatus::UpdateFailure { seconds: 2 }),
        "launching" | "starting" => Some(SplashStatus::Launching),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_status_strings_and_progress_fills() {
        assert_eq!(
            SplashStatus::CheckingForUpdates.text(),
            "Checking for updates…"
        );
        assert_eq!(
            SplashStatus::Downloading { current: 0, total: 2, downloads: 0.0, installs: 0.0 }
                .text(),
            "Downloading updates…"
        );
        assert_eq!(
            SplashStatus::Downloading { current: 1, total: 2, downloads: 0.5, installs: 0.25 }
                .text(),
            "Downloading update 1 of 2…"
        );
        assert_eq!(
            SplashStatus::Installing { current: 2, total: 3, downloads: 1.0, installs: 0.5 }
                .text(),
            "Installing update 2 of 3…"
        );
        assert_eq!(
            SplashStatus::UpdateFailure { seconds: 2 }.text(),
            "Update failed — retrying in 2 sec…"
        );
        assert_eq!(SplashStatus::Launching.text(), "Starting…");
        assert_eq!(SplashStatus::CheckingForUpdates.progress_fills(), None);
        // Buffered (download) grant behind, install fill clamped to it.
        assert_eq!(
            SplashStatus::Installing { current: 1, total: 1, downloads: 1.0, installs: 0.4 }
                .progress_fills(),
            Some((1.0, 0.4))
        );
        assert_eq!(
            SplashStatus::Downloading { current: 1, total: 1, downloads: 0.4, installs: 0.8 }
                .progress_fills(),
            Some((0.4, 0.4))
        );
    }

    #[test]
    fn official_layout_matches_css_for_300x350() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 350.0));
        let lay = layout(screen);
        assert_eq!(lay.image.min, Pos2::new(50.0, 48.5));
        assert_eq!(lay.image.size(), Vec2::new(200.0, 200.0));
        assert_eq!(lay.status_center.x, 150.0);
        assert!((lay.status_center.y - 233.0).abs() < 0.01);
        assert_eq!(lay.progress.min, Pos2::new(60.0, 253.5));
        assert_eq!(lay.progress.size(), Vec2::new(180.0, 8.0));
        // macOS 300x300 splash keeps the same centered flex geometry.
        let small = layout(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 300.0)));
        assert_eq!(small.image.min.x, 50.0);
        assert_eq!(small.image.center().x, 150.0);
    }

    #[test]
    fn bundled_connecting_animation_is_official_asset() {
        let anim = aether_cache::decode_animation(CONNECTING_WEBP, 200)
            .expect("decode official connecting.webp");
        assert_eq!(anim.frames.len(), 64);
        assert_eq!(anim.frames[0].size, [200, 200]);
        assert!(anim.total_ms() >= 1000 && anim.total_ms() <= 1100);
        assert!(anim.frames.iter().skip(1).any(|f| f != &anim.frames[0]));
    }
}
