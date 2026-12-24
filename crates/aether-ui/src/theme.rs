//! Discord dark-theme palette and small painting/layout helpers.

use eframe::egui::{
    self, Align2, Color32, Context, FontId, Painter, Pos2, Rect, Sense, Stroke, TextStyle, Vec2,
};

pub const fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, ((rgb >> 8) & 0xff) as u8, (rgb & 0xff) as u8)
}

pub fn rgba(rgb: u32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (rgb >> 16) as u8,
        ((rgb >> 8) & 0xff) as u8,
        (rgb & 0xff) as u8,
        a,
    )
}

// ── Panels ──────────────────────────────────────────────────────────────────
pub const GUILD_BG: Color32 = c(0x1e1f22);
pub const CHANNEL_BG: Color32 = c(0x2b2d31);
pub const CHAT_BG: Color32 = c(0x313338);
pub const USER_AREA_BG: Color32 = c(0x232428);
pub const COMPOSER_BG: Color32 = c(0x383a40);
pub const LOGIN_CARD_BG: Color32 = c(0x313338);
pub const CODE_BG: Color32 = c(0x2b2d31);
pub const INPUT_BG: Color32 = c(0x1e1f22);

// ── Lines & fills ───────────────────────────────────────────────────────────
pub const DIVIDER: Color32 = c(0x35363c);
pub const CHANNEL_ACTIVE: Color32 = c(0x404249);
pub const CHANNEL_HOVER: Color32 = c(0x393c41);
pub const SETTINGS_NAV_BG: Color32 = c(0x2b2d31);

// ── Text ────────────────────────────────────────────────────────────────────
pub const TEXT_NORMAL: Color32 = c(0xdbdee1);
pub const TEXT_BRIGHT: Color32 = c(0xf2f3f5);
pub const TEXT_MUTED: Color32 = c(0x949ba4);
pub const TEXT_FAINT: Color32 = c(0x80848e);
pub const TEXT_LINK: Color32 = c(0x00a8fc);
pub const TEXT_MENTION: Color32 = c(0xc9cdfb);

// ── Accents ─────────────────────────────────────────────────────────────────
pub const BLURPLE: Color32 = c(0x5865f2);
pub const BLURPLE_HOVER: Color32 = c(0x4752c4);
pub const GREEN: Color32 = c(0x23a55a);
pub const YELLOW: Color32 = c(0xf0b232);
pub const RED: Color32 = c(0xf23f43);
pub const OFFLINE_GREY: Color32 = c(0x80848e);
pub const MENTION_BADGE: Color32 = c(0xf23f43);

// ── Presence status (official Discord dark-theme colours) ───────────────────
// Presence-dot colours: the web client's StatusIcon resolves these raw palette
// tokens (`unsafe_rawColors`) for the avatar indicator and status menu.
pub const STATUS_ONLINE: Color32 = c(0x45a366); // GREEN_NEW_38
pub const STATUS_IDLE: Color32 = c(0xffc04e); // YELLOW_NEW_30
pub const STATUS_DND: Color32 = c(0xda3e44); // RED_NEW_46
pub const STATUS_OFFLINE: Color32 = c(0x84858d); // NEUTRAL_34
pub const STATUS_STREAMING: Color32 = c(0x9147ff); // PLATFORM_TWITCH

pub const SPOILER_HIDDEN: Color32 = c(0x1e1f22);

pub fn mention_bg() -> Color32 {
    rgba(0x5865f2, 76)
}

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
    v.dark_mode = true;
    v.override_text_color = Some(TEXT_NORMAL);
    v.hyperlink_color = TEXT_LINK;
    v.selection.bg_fill = BLURPLE;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.hovered.bg_fill = CHANNEL_HOVER;
    v.widgets.active.bg_fill = CHANNEL_ACTIVE;
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_NORMAL);
    v.window_fill = CHANNEL_BG;
    v.panel_fill = CHAT_BG;
    v.extreme_bg_color = GUILD_BG;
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

/// Full-width clickable row; paints hover/active background.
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

/// A custom labelled button with hover/press states. Returns true when clicked.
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
    let fill = if resp.is_pointer_button_down_on() {
        darken(bg, 0.88)
    } else if resp.hovered() {
        darken(bg, 1.08)
    } else {
        bg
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

/// Fixed-position variant of [`clickable_row`] for overlay nav bars.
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
        round_rect(ui.painter(), rect, 4.0, CHANNEL_ACTIVE);
    } else if resp.hovered() {
        round_rect(ui.painter(), rect, 4.0, CHANNEL_HOVER);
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
