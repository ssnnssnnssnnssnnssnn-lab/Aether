//! Official Discord animated user-panel icons (web build 698700).
//!
//! Sprite atlases in `assets/hover_anim` were rasterised frame-by-frame from
//! the official Lottie JSON payloads shipped by Discord:
//!
//! - Settings: user-panel settings button hook (`module 505312.w` -> chunk
//!   `271694`, module `29597`), marker `all` frames 0..66 @ 60fps. The gear
//!   rotates 180 degrees while the centre hole contracts from r=4 to r=3.517
//!   and back; it starts on hover and resets on leave (`stopIfPlaying`).
//! - Microphone: `Lottie_HoverOnOff_Microphone` (module `705844`).
//!   - click/mute marker `mute`: frames 0..70 @ 60fps (the slash draws over
//!     the mic from bottom-left to top-right)
//!   - click/unmute marker `unmute`: frames 100..170 @ 60fps (the slash
//!     retracts and the mic wobbles back to rest)
//! - Headphones: `Lottie_HoverOnOff_Deafen` (module `894619`).
//!   - click/deafen marker `deafen`: frames 0..70 @ 60fps
//!   - click/undeafen marker `undeafen`: frames 110..180 @ 60fps
//!
//! Base/rest frames use the first frame of each state's official Lottie
//! sequence (frames 180/240 for mic and 200/300 for headphones), which are
//! byte-for-byte the same poses as the click markers' start/end frames.
//! Click animations play once; mute/deafen state flips immediately (matching
//! the official `ICON_VOICE_MUTED` icon colour and red-glow background).

use eframe::egui::{self, Color32, Context, Id, Painter, Pos2, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimatedIcon {
    Settings,
    Mic { muted: bool },
    Deafen { deafened: bool },
}

struct Spec {
    name: &'static str,
    png: &'static [u8],
    /// Number of rasterised frames in the atlas.
    frames: usize,
    /// Number of columns in the atlas grid (16 for every atlas).
    cols: usize,
    /// Duration of the marker in Lottie frames (e.g. 70 for 0..=70).
    duration_frames: f32,
}

const FPS: f32 = 60.0;
const COLS: usize = 16;

static SETTINGS: Spec = Spec {
    name: "settings",
    png: include_bytes!("../assets/hover_anim/hover_settings.png"),
    frames: 67,
    cols: COLS,
    duration_frames: 66.0,
};

static MIC_UNMUTED: Spec = Spec {
    name: "mic_unmuted",
    png: include_bytes!("../assets/hover_anim/hover_mic_unmuted.png"),
    frames: 41,
    cols: COLS,
    duration_frames: 40.0,
};

static MIC_MUTED: Spec = Spec {
    name: "mic_muted",
    png: include_bytes!("../assets/hover_anim/hover_mic_muted.png"),
    frames: 41,
    cols: COLS,
    duration_frames: 40.0,
};

static DEAFEN_UNMUTED: Spec = Spec {
    name: "deafen_unmuted",
    png: include_bytes!("../assets/hover_anim/hover_deafen_unmuted.png"),
    frames: 71,
    cols: COLS,
    duration_frames: 70.0,
};

static DEAFEN_MUTED: Spec = Spec {
    name: "deafen_muted",
    png: include_bytes!("../assets/hover_anim/hover_deafen_muted.png"),
    frames: 71,
    cols: COLS,
    duration_frames: 70.0,
};

static CLICK_MIC_MUTE: Spec = Spec {
    name: "click_mic_mute",
    png: include_bytes!("../assets/hover_anim/click_mic_mute.png"),
    frames: 71,
    cols: COLS,
    duration_frames: 70.0,
};

static CLICK_MIC_UNMUTE: Spec = Spec {
    name: "click_mic_unmute",
    png: include_bytes!("../assets/hover_anim/click_mic_unmute.png"),
    frames: 71,
    cols: COLS,
    duration_frames: 70.0,
};

static CLICK_DEAFEN_MUTE: Spec = Spec {
    name: "click_deafen_mute",
    png: include_bytes!("../assets/hover_anim/click_deafen_mute.png"),
    frames: 71,
    cols: COLS,
    duration_frames: 70.0,
};

static CLICK_DEAFEN_UNMUTE: Spec = Spec {
    name: "click_deafen_unmute",
    png: include_bytes!("../assets/hover_anim/click_deafen_unmute.png"),
    frames: 71,
    cols: COLS,
    duration_frames: 70.0,
};

fn spec_key(icon: AnimatedIcon) -> &'static str {
    match icon {
        AnimatedIcon::Settings => SETTINGS.name,
        AnimatedIcon::Mic { muted: false } => MIC_UNMUTED.name,
        AnimatedIcon::Mic { muted: true } => MIC_MUTED.name,
        AnimatedIcon::Deafen { deafened: false } => DEAFEN_UNMUTED.name,
        AnimatedIcon::Deafen { deafened: true } => DEAFEN_MUTED.name,
    }
}

#[derive(Clone, Copy, Default)]
struct HoverState {
    was_hovered: bool,
    playing: bool,
    start_time: f64,
    elapsed: f32,
}

/// One-shot hover animation used by the settings gear (official marker `all`).
fn hover_frame(ctx: &Context, id: Id, spec: &Spec, hovered: bool) -> usize {
    let now = ctx.input(|i| i.time);
    let mut state = ctx
        .data_mut(|d| *d.get_temp_mut_or_insert_with(id, HoverState::default));

    if !hovered {
        if state.was_hovered || state.playing || state.elapsed > 0.0 {
            ctx.data_mut(|d| d.insert_temp(id, HoverState::default()));
            ctx.request_repaint();
        }
        return 0;
    }

    if !state.was_hovered {
        state.playing = true;
        state.start_time = now;
        state.elapsed = 0.0;
    }
    state.was_hovered = true;

    let duration = spec.duration_frames / FPS;
    if state.playing {
        let elapsed = ((now - state.start_time) as f32).max(0.0);
        if elapsed >= duration {
            state.playing = false;
            state.elapsed = duration;
        } else {
            state.elapsed = elapsed;
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    let frame = ((state.elapsed * FPS).round() as usize).min(spec.frames - 1);
    ctx.data_mut(|d| d.insert_temp(id, state));
    frame
}

#[derive(Clone, Copy, Default)]
struct ToggleState {
    initialized: bool,
    last_state: bool,
    clicking: bool,
    start_time: f64,
    elapsed: f32,
}

/// Official mute/unmute (mic) and deafen/undeafen (headphones) press
/// animation. The logical state flips immediately; the click marker plays
/// once from its start frame and resets to the resting icon when finished.
fn toggle_frame(
    ctx: &Context,
    id: Id,
    state: bool,
    base_spec: &'static Spec,
    click_spec: &'static Spec,
) -> (&'static Spec, usize) {
    let now = ctx.input(|i| i.time);
    let mut st = ctx
        .data_mut(|d| *d.get_temp_mut_or_insert_with(id, ToggleState::default));

    if !st.initialized {
        st.initialized = true;
        st.last_state = state;
    }

    if state != st.last_state {
        st.last_state = state;
        st.clicking = true;
        st.start_time = now;
        st.elapsed = 0.0;
        ctx.request_repaint();
    }

    if st.clicking {
        let duration = click_spec.duration_frames / FPS;
        let elapsed = ((now - st.start_time) as f32).max(0.0);
        if elapsed >= duration {
            st.clicking = false;
            st.elapsed = duration;
            ctx.data_mut(|d| d.insert_temp(id, st));
            return (base_spec, 0);
        }
        st.elapsed = elapsed;
        let frame = ((elapsed * FPS).round() as usize).min(click_spec.frames - 1);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
        ctx.data_mut(|d| d.insert_temp(id, st));
        return (click_spec, frame);
    }

    ctx.data_mut(|d| d.insert_temp(id, st));
    (base_spec, 0)
}

fn texture(ctx: &Context, spec: &'static Spec) -> Option<egui::TextureHandle> {
    let cache_id = Id::new(("aether-hover-atlas", spec.name));
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(cache_id)) {
        return Some(tex);
    }
    let img = image::load_from_memory(spec.png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let color_image =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    let handle = ctx.load_texture(
        format!("hover-atlas-{}", spec.name),
        color_image,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(cache_id, handle.clone()));
    Some(handle)
}

fn paint_spec_frame(
    ctx: &Context,
    painter: &Painter,
    spec: &'static Spec,
    frame: usize,
    rect: Rect,
    color: Color32,
) {
    let Some(tex) = texture(ctx, spec) else {
        return;
    };
    let total_rows = spec.frames.div_ceil(spec.cols);
    let col = frame % spec.cols;
    let row = frame / spec.cols;
    let uv = Rect::from_min_max(
        Pos2::new(
            col as f32 / spec.cols as f32,
            row as f32 / total_rows as f32,
        ),
        Pos2::new(
            (col + 1) as f32 / spec.cols as f32,
            (row + 1) as f32 / total_rows as f32,
        ),
    );
    painter.image(tex.id(), rect, uv, color);
}

/// Paint an official animated icon. `rect` is the 24x24 design square; the
/// Lottie frames already include the client's optical padding.
pub fn draw(
    ctx: &Context,
    painter: &Painter,
    icon: AnimatedIcon,
    widget_id: Id,
    rect: Rect,
    color: Color32,
    hovered: bool,
) {
    match icon {
        AnimatedIcon::Settings => {
            let anim_id = widget_id.with(("hover-anim", spec_key(icon)));
            let frame = hover_frame(ctx, anim_id, &SETTINGS, hovered);
            paint_spec_frame(ctx, painter, &SETTINGS, frame, rect, color);
        }
        AnimatedIcon::Mic { muted } => {
            let (base, click) = if muted {
                (&MIC_MUTED, &CLICK_MIC_MUTE)
            } else {
                (&MIC_UNMUTED, &CLICK_MIC_UNMUTE)
            };
            let anim_id = widget_id.with(("toggle-anim", "mic"));
            let (spec, frame) = toggle_frame(ctx, anim_id, muted, base, click);
            paint_spec_frame(ctx, painter, spec, frame, rect, color);
        }
        AnimatedIcon::Deafen { deafened } => {
            let (base, click) = if deafened {
                (&DEAFEN_MUTED, &CLICK_DEAFEN_MUTE)
            } else {
                (&DEAFEN_UNMUTED, &CLICK_DEAFEN_UNMUTE)
            };
            let anim_id = widget_id.with(("toggle-anim", "deafen"));
            let (spec, frame) = toggle_frame(ctx, anim_id, deafened, base, click);
            paint_spec_frame(ctx, painter, spec, frame, rect, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_atlases_cover_every_marker_frame() {
        for spec in [
            &SETTINGS,
            &MIC_UNMUTED,
            &MIC_MUTED,
            &DEAFEN_UNMUTED,
            &DEAFEN_MUTED,
            &CLICK_MIC_MUTE,
            &CLICK_MIC_UNMUTE,
            &CLICK_DEAFEN_MUTE,
            &CLICK_DEAFEN_UNMUTE,
        ] {
            assert_eq!(
                spec.frames as f32,
                spec.duration_frames + 1.0,
                "{} marker is inclusive of start and end frame",
                spec.name
            );
            let img = image::load_from_memory(spec.png)
                .unwrap_or_else(|_| panic!("{} atlas decodes", spec.name))
                .to_rgba8();
            assert_eq!(img.width() as usize, spec.cols * 72, "{}", spec.name);
            assert_eq!(
                img.height() as usize,
                spec.frames.div_ceil(spec.cols) * 72,
                "{}",
                spec.name
            );
        }
    }

    #[test]
    fn official_marker_durations_match_lottie() {
        assert!((SETTINGS.duration_frames / FPS - 1.1).abs() < 1e-6);
        assert!((MIC_UNMUTED.duration_frames / FPS - 2.0 / 3.0).abs() < 1e-6);
        assert!((DEAFEN_UNMUTED.duration_frames / FPS - 7.0 / 6.0).abs() < 1e-6);
        for spec in [
            &CLICK_MIC_MUTE,
            &CLICK_MIC_UNMUTE,
            &CLICK_DEAFEN_MUTE,
            &CLICK_DEAFEN_UNMUTE,
        ] {
            assert!((spec.duration_frames / FPS - 7.0 / 6.0).abs() < 1e-6);
        }
    }
}
