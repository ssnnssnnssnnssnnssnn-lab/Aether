//! Official Discord vector icons (web build 698700) rasterised from the
//! client's own SVG path data into small alpha-mask PNGs, drawn tinted at any
//! size. Used by the DM call UI, header call buttons and call system messages
//! so they match the official client's glyphs instead of hand-drawn strokes.

use eframe::egui::{self, Color32, Painter, Pos2, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficialIcon {
    PhoneCall,
    PhoneHangUp,
    Video,
    VideoSlash,
    Mic,
    MicSlash,
    Headphones,
    HeadphonesSlash,
    ScreenShare,
    Apps,
    Soundboard,
    MoreHorizontal,
    ChevronDown,
    ConnectionFine,
    Waveform,
    CallStarted,
    CallMissed,
}

impl OfficialIcon {
    pub const fn name(self) -> &'static str {
        match self {
            Self::PhoneCall => "phone_call",
            Self::PhoneHangUp => "phone_hangup",
            Self::Video => "video",
            Self::VideoSlash => "video_slash",
            Self::Mic => "mic",
            Self::MicSlash => "mic_slash",
            Self::Headphones => "headphones",
            Self::HeadphonesSlash => "headphones_slash",
            Self::ScreenShare => "screen_arrow",
            Self::Apps => "apps",
            Self::Soundboard => "soundboard",
            Self::MoreHorizontal => "more_horizontal",
            Self::ChevronDown => "chevron_down",
            Self::ConnectionFine => "connection_fine",
            Self::Waveform => "waveform",
            Self::CallStarted => "call_started",
            Self::CallMissed => "call_missed",
        }
    }

    pub const fn png(self) -> &'static [u8] {
        match self {
            Self::PhoneCall => include_bytes!("../assets/icons/phone_call.png"),
            Self::PhoneHangUp => include_bytes!("../assets/icons/phone_hangup.png"),
            Self::Video => include_bytes!("../assets/icons/video.png"),
            Self::VideoSlash => include_bytes!("../assets/icons/video_slash.png"),
            Self::Mic => include_bytes!("../assets/icons/mic.png"),
            Self::MicSlash => include_bytes!("../assets/icons/mic_slash.png"),
            Self::Headphones => include_bytes!("../assets/icons/headphones.png"),
            Self::HeadphonesSlash => include_bytes!("../assets/icons/headphones_slash.png"),
            Self::ScreenShare => include_bytes!("../assets/icons/screen_arrow.png"),
            Self::Apps => include_bytes!("../assets/icons/apps.png"),
            Self::Soundboard => include_bytes!("../assets/icons/soundboard.png"),
            Self::MoreHorizontal => include_bytes!("../assets/icons/more_horizontal.png"),
            Self::ChevronDown => include_bytes!("../assets/icons/chevron_down.png"),
            Self::ConnectionFine => include_bytes!("../assets/icons/connection_fine.png"),
            Self::Waveform => include_bytes!("../assets/icons/waveform.png"),
            Self::CallStarted => include_bytes!("../assets/icons/call_started.png"),
            Self::CallMissed => include_bytes!("../assets/icons/call_missed.png"),
        }
    }
}

fn texture(p: &Painter, icon: OfficialIcon) -> Option<egui::TextureHandle> {
    let ctx = p.ctx();
    let id = egui::Id::new(("aether-official-icon", icon.name()));
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(tex);
    }
    let img = image::load_from_memory(icon.png()).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        img.as_raw(),
    );
    let handle = ctx.load_texture(
        format!("official-icon-{}", icon.name()),
        color,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// Paint an official icon centred inside `rect`, tinted with `color`.
pub fn draw(p: &Painter, icon: OfficialIcon, rect: Rect, color: Color32) {
    if let Some(tex) = texture(p, icon) {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        p.image(tex.id(), rect, uv, color);
    }
}

/// Paint an official icon into a square of `size` px centred on `center`.
pub fn draw_at(p: &Painter, icon: OfficialIcon, center: Pos2, size: f32, color: Color32) {
    draw(
        p,
        icon,
        Rect::from_center_size(center, egui::Vec2::splat(size)),
        color,
    );
}

/// Paint any icon from the generated full official catalog by its snake_case
/// key (e.g. `"gif"`, `"sticker"`, `"reaction"`).
pub fn draw_named(p: &Painter, name: &str, rect: Rect, color: Color32) {
    let Some(asset) = crate::official_icon_catalog::find(name) else {
        return;
    };
    let ctx = p.ctx();
    let cache_id = egui::Id::new(("aether-official-catalog-icon", asset.name));
    let tex = if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(cache_id)) {
        tex
    } else {
        let Ok(img) = image::load_from_memory(asset.png) else {
            return;
        };
        let img = img.to_rgba8();
        let (w, h) = img.dimensions();
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize],
            img.as_raw(),
        );
        let handle = ctx.load_texture(
            format!("official-catalog-{}", asset.name),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        ctx.data_mut(|d| d.insert_temp(cache_id, handle.clone()));
        handle
    };
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    p.image(tex.id(), rect, uv, color);
}

/// Draw a catalog icon centred in a square of `size` px around `center`.
pub fn draw_named_at(p: &Painter, name: &str, center: Pos2, size: f32, color: Color32) {
    draw_named(
        p,
        name,
        Rect::from_center_size(center, egui::Vec2::splat(size)),
        color,
    );
}
