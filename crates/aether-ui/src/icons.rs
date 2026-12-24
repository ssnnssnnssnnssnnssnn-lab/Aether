//! Hand-drawn vector icons (no external assets, no trademarked art).
//! Each icon is painted into the given rect with simple primitives.

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    Hash,
    Speaker,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    ChevronLeft,
    Plus,
    Gear,
    Mic,
    MicOff,
    Headphones,
    HeadphonesOff,
    Search,
    Bell,
    Pin,
    Users,
    Inbox,
    Help,
    Threads,
    Gif,
    Emoji,
    Attach,
    Close,
    Key,
    Qr,
    Compass,
    Dm,
    Check,
    Logout,
    Send,
    Esc,
    Discord,
    Phone,
    Video,
    AddUser,
    Reply,
    Trash,
    Sticker,
    Pencil,
    Shield,
    Palette,
    User,
    // Settings sidebar glyphs (2025 settings redesign).
    Gem,
    Gift,
    Card,
    Accessibility,
    Language,
    Gamepad,
    Link,
    Window,
    /// Three horizontal dots (hover bar "More").
    More,
    /// Two overlapping rounded rectangles (Copy Text / Copy Link).
    Copy,
    /// Chat bubble with an unread dot (Mark Unread).
    MarkUnread,
}

/// Discord's Clyde mark: rounded controller-face with two eyes and bottom
/// prongs. Painted with `fg` on a `bg` background so the eyes read as holes.
pub fn draw_clyde(p: &Painter, rect: Rect, fg: Color32, bg: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    // body
    p.rect_filled(
        Rect::from_center_size(Pos2::new(c.x, c.y - 0.03 * s), Vec2::new(0.86 * s, 0.64 * s)),
        0.25 * s,
        fg,
    );
    // bottom side prongs
    for sx in [-1.0f32, 1.0] {
        p.rect_filled(
            Rect::from_center_size(
                Pos2::new(c.x + sx * 0.30 * s, c.y + 0.27 * s),
                Vec2::new(0.26 * s, 0.19 * s),
            ),
            0.09 * s,
            fg,
        );
    }
    // bottom middle notch
    p.rect_filled(
        Rect::from_center_size(Pos2::new(c.x, c.y + 0.30 * s), Vec2::new(0.24 * s, 0.13 * s)),
        0.06 * s,
        fg,
    );
    // eyes
    p.circle_filled(Pos2::new(c.x - 0.17 * s, c.y - 0.02 * s), 0.075 * s, bg);
    p.circle_filled(Pos2::new(c.x + 0.17 * s, c.y - 0.02 * s), 0.075 * s, bg);
}

fn st(w: f32, color: Color32) -> Stroke {
    Stroke::new(w, color)
}

fn arc_points(center: Pos2, radius: f32, start_deg: f32, sweep_deg: f32, segments: usize) -> Vec<Pos2> {
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = (start_deg + sweep_deg * (i as f32 / segments as f32)).to_radians();
        pts.push(Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin()));
    }
    pts
}

pub fn draw(p: &Painter, icon: Icon, rect: Rect, color: Color32, sw: f32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let r = s / 2.0;
    let stroke = st(sw, color);
    let _ = stroke;

    match icon {
        Icon::Home => {
            // little house
            let top = Pos2::new(c.x, c.y - r * 0.75);
            let left = Pos2::new(c.x - r * 0.8, c.y);
            let right = Pos2::new(c.x + r * 0.8, c.y);
            p.line_segment([left, top], stroke);
            p.line_segment([top, right], stroke);
            p.line_segment(
                [Pos2::new(c.x - r * 0.6, c.y - 0.1 * r), Pos2::new(c.x - r * 0.6, c.y + r * 0.7)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.6, c.y - 0.1 * r), Pos2::new(c.x + r * 0.6, c.y + r * 0.7)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.6, c.y + r * 0.7), Pos2::new(c.x + r * 0.6, c.y + r * 0.7)],
                stroke,
            );
        }
        Icon::Hash => {
            let skew = 0.12 * s;
            for dx in [-0.22, 0.22] {
                p.line_segment(
                    [
                        Pos2::new(c.x + s * dx - skew, c.y - r * 0.75),
                        Pos2::new(c.x + s * dx + skew, c.y + r * 0.75),
                    ],
                    stroke,
                );
            }
            for dy in [-0.22, 0.22] {
                p.line_segment(
                    [
                        Pos2::new(c.x - r * 0.72, c.y + s * dy - skew * 0.5),
                        Pos2::new(c.x + r * 0.72, c.y + s * dy + skew * 0.5),
                    ],
                    stroke,
                );
            }
        }
        Icon::Speaker => {
            p.line_segment(
                [Pos2::new(c.x - r * 0.65, c.y - r * 0.25), Pos2::new(c.x - r * 0.65, c.y + r * 0.25)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.65, c.y - r * 0.25), Pos2::new(c.x - 0.1 * r, c.y - r * 0.25)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.65, c.y + r * 0.25), Pos2::new(c.x - 0.1 * r, c.y + r * 0.25)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - 0.1 * r, c.y - r * 0.25), Pos2::new(c.x + r * 0.35, c.y - r * 0.62)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - 0.1 * r, c.y + r * 0.25), Pos2::new(c.x + r * 0.35, c.y + r * 0.62)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.35, c.y - r * 0.62), Pos2::new(c.x + r * 0.35, c.y + r * 0.62)],
                stroke,
            );
        }
        Icon::Shield => {
            // Shield outline with a small lock/keyhole body.
            let shield = vec![
                Pos2::new(c.x, c.y - r * 0.8),
                Pos2::new(c.x + r * 0.62, c.y - r * 0.52),
                Pos2::new(c.x + r * 0.56, c.y + r * 0.18),
                Pos2::new(c.x, c.y + r * 0.82),
                Pos2::new(c.x - r * 0.56, c.y + r * 0.18),
                Pos2::new(c.x - r * 0.62, c.y - r * 0.52),
                Pos2::new(c.x, c.y - r * 0.8),
            ];
            p.add(eframe::epaint::PathShape::line(shield, stroke));
            p.circle_stroke(Pos2::new(c.x, c.y - r * 0.05), r * 0.2, stroke);
            p.line_segment(
                [Pos2::new(c.x, c.y + r * 0.12), Pos2::new(c.x, c.y + r * 0.42)],
                stroke,
            );
        }
        Icon::Palette => {
            // Painter's palette with thumb hole and three paint dots.
            p.circle_stroke(c, r * 0.72, stroke);
            p.circle_filled(Pos2::new(c.x - r * 0.28, c.y - r * 0.22), sw * 0.8, color);
            p.circle_filled(Pos2::new(c.x + r * 0.2, c.y - r * 0.32), sw * 0.8, color);
            p.circle_filled(Pos2::new(c.x + r * 0.36, c.y + r * 0.12), sw * 0.8, color);
            p.circle_stroke(Pos2::new(c.x - r * 0.24, c.y + r * 0.26), r * 0.16, stroke);
        }
        Icon::User => {
            // Single person (account): head circle + shoulders arc.
            p.circle_stroke(Pos2::new(c.x, c.y - r * 0.28), r * 0.32, stroke);
            let body = arc_points(Pos2::new(c.x, c.y + r * 0.78), r * 0.58, 180.0, 180.0, 18);
            p.add(eframe::epaint::PathShape::line(body, stroke));
        }
        Icon::Pencil => {
            // Diagonal pencil body with an eraser cap and a pointed tip.
            let a = Pos2::new(c.x - r * 0.18, c.y + r * 0.18);
            let b = Pos2::new(c.x + r * 0.52, c.y - r * 0.52);
            let n = Vec2::new(0.707, 0.707) * (r * 0.22);
            p.line_segment([Pos2::new(a.x - n.x, a.y - n.y), Pos2::new(b.x - n.x, b.y - n.y)], stroke);
            p.line_segment([Pos2::new(a.x + n.x, a.y + n.y), Pos2::new(b.x + n.x, b.y + n.y)], stroke);
            p.line_segment([Pos2::new(b.x - n.x, b.y - n.y), Pos2::new(b.x + n.x, b.y + n.y)], stroke);
            p.line_segment([Pos2::new(a.x - n.x, a.y - n.y), Pos2::new(c.x - r * 0.62, c.y + r * 0.62)], stroke);
            p.line_segment([Pos2::new(a.x + n.x, a.y + n.y), Pos2::new(c.x - r * 0.62, c.y + r * 0.62)], stroke);
        }
        Icon::ChevronDown => {
            p.line_segment(
                [Pos2::new(c.x - r * 0.45, c.y - r * 0.1), Pos2::new(c.x, c.y + r * 0.3)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x, c.y + r * 0.3), Pos2::new(c.x + r * 0.45, c.y - r * 0.1)],
                stroke,
            );
        }
        Icon::ChevronUp => {
            p.line_segment(
                [Pos2::new(c.x - r * 0.45, c.y + r * 0.1), Pos2::new(c.x, c.y - r * 0.3)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x, c.y - r * 0.3), Pos2::new(c.x + r * 0.45, c.y + r * 0.1)],
                stroke,
            );
        }
        Icon::ChevronRight => {
            p.line_segment(
                [Pos2::new(c.x - r * 0.1, c.y - r * 0.45), Pos2::new(c.x + r * 0.3, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.3, c.y), Pos2::new(c.x - r * 0.1, c.y + r * 0.45)],
                stroke,
            );
        }
        Icon::ChevronLeft => {
            p.line_segment(
                [Pos2::new(c.x + r * 0.1, c.y - r * 0.45), Pos2::new(c.x - r * 0.3, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.3, c.y), Pos2::new(c.x + r * 0.1, c.y + r * 0.45)],
                stroke,
            );
        }
        Icon::Plus => {
            p.line_segment(
                [Pos2::new(c.x - r * 0.6, c.y), Pos2::new(c.x + r * 0.6, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x, c.y - r * 0.6), Pos2::new(c.x, c.y + r * 0.6)],
                stroke,
            );
        }
        Icon::Gear => {
            p.circle_stroke(c, r * 0.42, stroke);
            for i in 0..8 {
                let a = (i as f32) * (PI / 4.0);
                let inner = Pos2::new(c.x + r * 0.42 * a.cos(), c.y + r * 0.42 * a.sin());
                let outer = Pos2::new(c.x + r * 0.68 * a.cos(), c.y + r * 0.68 * a.sin());
                p.line_segment([inner, outer], stroke);
            }
        }
        Icon::Mic => {
            // capsule
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x, c.y - r * 0.18), Vec2::new(r * 0.5, r * 0.8)),
                r * 0.25,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.45, c.y - r * 0.1), Pos2::new(c.x - r * 0.45, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.45, c.y - r * 0.1), Pos2::new(c.x + r * 0.45, c.y)],
                stroke,
            );
            p.line_segment([Pos2::new(c.x, c.y + r * 0.22), Pos2::new(c.x, c.y + r * 0.55)], stroke);
            p.line_segment(
                [Pos2::new(c.x - r * 0.3, c.y + r * 0.55), Pos2::new(c.x + r * 0.3, c.y + r * 0.55)],
                stroke,
            );
        }
        Icon::MicOff => {
            draw(p, Icon::Mic, rect, color, sw);
            p.line_segment(
                [Pos2::new(c.x - r * 0.75, c.y - r * 0.75), Pos2::new(c.x + r * 0.75, c.y + r * 0.75)],
                stroke,
            );
        }
        Icon::Headphones => {
            let arc = arc_points(c, r * 0.6, 180.0, 180.0, 24);
            p.add(eframe::epaint::PathShape::line(arc, stroke));
            for sx in [-1.0, 1.0] {
                p.rect_filled(
                    Rect::from_center_size(
                        Pos2::new(c.x + sx * r * 0.6, c.y + r * 0.25),
                        Vec2::new(r * 0.3, r * 0.6),
                    ),
                    r * 0.15,
                    color,
                );
            }
        }
        Icon::HeadphonesOff => {
            draw(p, Icon::Headphones, rect, color, sw);
            p.line_segment(
                [Pos2::new(c.x - r * 0.75, c.y - r * 0.75), Pos2::new(c.x + r * 0.75, c.y + r * 0.75)],
                stroke,
            );
        }
        Icon::Search => {
            p.circle_stroke(Pos2::new(c.x - r * 0.15, c.y - r * 0.15), r * 0.45, stroke);
            p.line_segment(
                [Pos2::new(c.x + r * 0.18, c.y + r * 0.18), Pos2::new(c.x + r * 0.6, c.y + r * 0.6)],
                stroke,
            );
        }
        Icon::Bell => {
            let dome = arc_points(Pos2::new(c.x, c.y + r * 0.1), r * 0.55, 180.0, 180.0, 20);
            p.add(eframe::epaint::PathShape::line(dome, stroke));
            p.line_segment(
                [Pos2::new(c.x - r * 0.55, c.y + r * 0.1), Pos2::new(c.x + r * 0.55, c.y + r * 0.1)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.2, c.y + r * 0.45), Pos2::new(c.x + r * 0.2, c.y + r * 0.45)],
                stroke,
            );
        }
        Icon::Pin => {
            p.circle_stroke(c, r * 0.45, stroke);
            p.line_segment([c, Pos2::new(c.x, c.y + r * 0.8)], stroke);
            p.circle_filled(c, sw * 0.6, color);
        }
        Icon::Users => {
            p.circle_stroke(Pos2::new(c.x - r * 0.25, c.y - r * 0.2), r * 0.3, stroke);
            let body = arc_points(Pos2::new(c.x - r * 0.25, c.y + r * 0.75), r * 0.45, 180.0, 180.0, 16);
            p.add(eframe::epaint::PathShape::line(body, stroke));
            p.circle_stroke(Pos2::new(c.x + r * 0.4, c.y - r * 0.25), r * 0.24, stroke);
            let body2 = arc_points(Pos2::new(c.x + r * 0.4, c.y + r * 0.65), r * 0.38, 180.0, 180.0, 16);
            p.add(eframe::epaint::PathShape::line(body2, stroke));
        }
        Icon::Inbox => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(r * 1.4, r * 1.0)),
                r * 0.2,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.7, c.y), Pos2::new(c.x - r * 0.3, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.3, c.y), Pos2::new(c.x + r * 0.7, c.y)],
                stroke,
            );
        }
        Icon::Help => {
            p.circle_stroke(c, r * 0.7, stroke);
            let q = "?";
            p.text(c, eframe::egui::Align2::CENTER_CENTER, q, eframe::egui::FontId::proportional(s * 0.8), color);
        }
        Icon::Threads => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(r * 1.3, r * 1.0)),
                r * 0.25,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.4, c.y), Pos2::new(c.x + r * 0.4, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.4, c.y + r * 0.3), Pos2::new(c.x + r * 0.2, c.y + r * 0.3)],
                stroke,
            );
        }
        Icon::Sticker => {
            // rounded square with a peeled corner + little smile (Discord's
            // sticker tab icon)
            let r2 = Rect::from_center_size(c, Vec2::new(r * 1.5, r * 1.5));
            p.rect_stroke(r2, r * 0.25, stroke, eframe::epaint::StrokeKind::Middle);
            // peeled bottom-right corner
            let peel = vec![
                Pos2::new(r2.right() - r * 0.52, r2.bottom()),
                Pos2::new(r2.right(), r2.bottom() - r * 0.52),
                Pos2::new(r2.right() - r * 0.52, r2.bottom() - r * 0.52),
            ];
            p.add(eframe::epaint::PathShape::line(peel, stroke));
            // eyes + smile
            p.circle_filled(Pos2::new(c.x - r * 0.28, c.y - r * 0.1), r * 0.09, color);
            p.circle_filled(Pos2::new(c.x + r * 0.24, c.y - r * 0.1), r * 0.09, color);
            let smile = arc_points(Pos2::new(c.x - r * 0.02, c.y + r * 0.05), r * 0.32, 20.0, 140.0, 8);
            p.add(eframe::epaint::PathShape::line(smile, stroke));
        }
        Icon::Gif => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(r * 1.5, r * 1.1)),
                r * 0.2,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            p.text(
                c,
                eframe::egui::Align2::CENTER_CENTER,
                "GIF",
                eframe::egui::FontId::proportional(s * 0.34),
                color,
            );
        }
        Icon::Emoji => {
            p.circle_stroke(c, r * 0.7, stroke);
            p.circle_filled(Pos2::new(c.x - r * 0.25, c.y - r * 0.15), sw * 0.8, color);
            p.circle_filled(Pos2::new(c.x + r * 0.25, c.y - r * 0.15), sw * 0.8, color);
            let smile = arc_points(Pos2::new(c.x, c.y + r * 0.05), r * 0.32, 20.0, 140.0, 14);
            p.add(eframe::epaint::PathShape::line(smile, stroke));
        }
        Icon::Attach => {
            p.circle_stroke(c, r * 0.75, stroke);
            p.line_segment(
                [Pos2::new(c.x - r * 0.4, c.y), Pos2::new(c.x + r * 0.4, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x, c.y - r * 0.4), Pos2::new(c.x, c.y + r * 0.4)],
                stroke,
            );
        }
        Icon::Close => {
            p.line_segment(
                [Pos2::new(c.x - r * 0.5, c.y - r * 0.5), Pos2::new(c.x + r * 0.5, c.y + r * 0.5)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.5, c.y + r * 0.5), Pos2::new(c.x + r * 0.5, c.y - r * 0.5)],
                stroke,
            );
        }
        Icon::Key => {
            p.circle_stroke(Pos2::new(c.x - r * 0.3, c.y), r * 0.3, stroke);
            p.line_segment(
                [Pos2::new(c.x, c.y), Pos2::new(c.x + r * 0.7, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.45, c.y), Pos2::new(c.x + r * 0.45, c.y + r * 0.3)],
                stroke,
            );
        }
        Icon::Qr => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(r * 1.4, r * 1.4)),
                r * 0.1,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            for (dx, dy) in [(-0.35, -0.35), (0.35, -0.35), (-0.35, 0.35)] {
                p.rect_filled(
                    Rect::from_center_size(
                        Pos2::new(c.x + s * dx, c.y + s * dy),
                        Vec2::new(s * 0.28, s * 0.28),
                    ),
                    1.0,
                    color,
                );
            }
        }
        Icon::Compass => {
            p.circle_stroke(c, r * 0.7, stroke);
            let needle = vec![
                Pos2::new(c.x + r * 0.35, c.y - r * 0.35),
                Pos2::new(c.x - r * 0.2, c.y + r * 0.2),
                Pos2::new(c.x + r * 0.2, c.y + r * 0.2),
            ];
            p.add(eframe::epaint::PathShape::convex_polygon(
                needle,
                color,
                Stroke::NONE,
            ));
        }
        Icon::Dm => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(r * 1.3, r * 0.95)),
                r * 0.25,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            let tail = vec![
                Pos2::new(c.x - r * 0.35, c.y + r * 0.45),
                Pos2::new(c.x - r * 0.35, c.y + r * 0.75),
                Pos2::new(c.x - r * 0.05, c.y + r * 0.45),
            ];
            p.add(eframe::epaint::PathShape::convex_polygon(tail, color, Stroke::NONE));
        }
        Icon::Check => {
            p.line_segment(
                [Pos2::new(c.x - r * 0.5, c.y), Pos2::new(c.x - r * 0.1, c.y + r * 0.4)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.1, c.y + r * 0.4), Pos2::new(c.x + r * 0.55, c.y - r * 0.4)],
                stroke,
            );
        }
        Icon::Logout => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x - r * 0.15, c.y), Vec2::new(r * 0.9, r * 1.2)),
                r * 0.15,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.15, c.y), Pos2::new(c.x + r * 0.75, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.45, c.y - r * 0.3), Pos2::new(c.x + r * 0.75, c.y)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.45, c.y + r * 0.3), Pos2::new(c.x + r * 0.75, c.y)],
                stroke,
            );
        }
        Icon::Send => {
            let arrow = vec![
                Pos2::new(c.x - r * 0.5, c.y - r * 0.4),
                Pos2::new(c.x + r * 0.6, c.y),
                Pos2::new(c.x - r * 0.5, c.y + r * 0.4),
            ];
            p.add(eframe::epaint::PathShape::convex_polygon(arrow, color, Stroke::NONE));
        }
        Icon::Esc => {
            p.circle_stroke(c, r * 0.75, stroke);
            p.text(
                c,
                eframe::egui::Align2::CENTER_CENTER,
                "ESC",
                eframe::egui::FontId::proportional(s * 0.26),
                color,
            );
        }
        Icon::Discord => {
            draw_clyde(p, rect, color, Color32::TRANSPARENT);
        }
        Icon::Phone => {
            // handset: an arc from top-left curving to bottom-right with ear pieces
            let pts = arc_points(Pos2::new(c.x - r * 0.2, c.y - r * 0.2), r * 0.95, 195.0, 105.0, 18);
            p.add(eframe::epaint::PathShape::line(pts, Stroke::new(sw + 0.8, color)));
            let a = Pos2::new(c.x - r * 0.66, c.y - r * 0.42);
            let b = Pos2::new(c.x + r * 0.42, c.y + r * 0.66);
            p.line_segment([a, Pos2::new(a.x + r * 0.26, a.y - r * 0.16)], Stroke::new(sw + 2.0, color));
            p.line_segment([b, Pos2::new(b.x - r * 0.16, b.y + r * 0.26)], Stroke::new(sw + 2.0, color));
        }
        Icon::Video => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x - r * 0.18, c.y), Vec2::new(r * 1.05, r * 0.86)),
                r * 0.18,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            let lens = vec![
                Pos2::new(c.x + r * 0.38, c.y - r * 0.16),
                Pos2::new(c.x + r * 0.74, c.y - r * 0.38),
                Pos2::new(c.x + r * 0.74, c.y + r * 0.38),
                Pos2::new(c.x + r * 0.38, c.y + r * 0.16),
            ];
            p.add(eframe::epaint::PathShape::convex_polygon(lens, color, Stroke::NONE));
        }
        Icon::AddUser => {
            p.circle_stroke(Pos2::new(c.x - r * 0.22, c.y - r * 0.25), r * 0.3, stroke);
            let body = arc_points(Pos2::new(c.x - r * 0.22, c.y + r * 0.8), r * 0.45, 180.0, 180.0, 16);
            p.add(eframe::epaint::PathShape::line(body, stroke));
            p.line_segment(
                [Pos2::new(c.x + r * 0.55, c.y + r * 0.02), Pos2::new(c.x + r * 0.55, c.y + r * 0.54)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.29, c.y + r * 0.28), Pos2::new(c.x + r * 0.81, c.y + r * 0.28)],
                stroke,
            );
        }
        Icon::Reply => {
            // left-pointing arrow with a curved tail (reply)
            let pts = vec![
                Pos2::new(c.x + r * 0.62, c.y + r * 0.55),
                Pos2::new(c.x + r * 0.58, c.y + r * 0.15),
                Pos2::new(c.x + r * 0.25, c.y - r * 0.05),
                Pos2::new(c.x - r * 0.52, c.y - r * 0.05),
            ];
            p.add(eframe::epaint::PathShape::line(pts, stroke));
            let tip = Pos2::new(c.x - r * 0.52, c.y - r * 0.05);
            p.line_segment([tip, Pos2::new(tip.x + r * 0.34, tip.y - r * 0.34)], stroke);
            p.line_segment([tip, Pos2::new(tip.x + r * 0.34, tip.y + r * 0.34)], stroke);
        }
        Icon::Trash => {
            p.line_segment(
                [Pos2::new(c.x - r * 0.55, c.y - r * 0.42), Pos2::new(c.x + r * 0.55, c.y - r * 0.42)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.18, c.y - r * 0.42), Pos2::new(c.x - r * 0.18, c.y - r * 0.62)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.18, c.y - r * 0.42), Pos2::new(c.x + r * 0.18, c.y - r * 0.62)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.18, c.y - r * 0.62), Pos2::new(c.x + r * 0.18, c.y - r * 0.62)],
                stroke,
            );
            let body = vec![
                Pos2::new(c.x - r * 0.42, c.y - r * 0.42),
                Pos2::new(c.x - r * 0.34, c.y + r * 0.62),
                Pos2::new(c.x + r * 0.34, c.y + r * 0.62),
                Pos2::new(c.x + r * 0.42, c.y - r * 0.42),
            ];
            p.add(eframe::epaint::PathShape::line(body, stroke));
            p.line_segment(
                [Pos2::new(c.x - r * 0.12, c.y - r * 0.22), Pos2::new(c.x - r * 0.1, c.y + r * 0.4)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x + r * 0.12, c.y - r * 0.22), Pos2::new(c.x + r * 0.1, c.y + r * 0.4)],
                stroke,
            );
        }
        Icon::Gem => {
            let top_y = c.y - r * 0.55;
            let mid_y = c.y - r * 0.12;
            let bot = Pos2::new(c.x, c.y + r * 0.72);
            let pts = vec![
                Pos2::new(c.x - r * 0.42, top_y),
                Pos2::new(c.x + r * 0.42, top_y),
                Pos2::new(c.x + r * 0.78, mid_y),
                bot,
                Pos2::new(c.x - r * 0.78, mid_y),
                Pos2::new(c.x - r * 0.42, top_y),
            ];
            p.add(eframe::epaint::PathShape::line(pts, stroke));
            p.line_segment([Pos2::new(c.x - r * 0.78, mid_y), Pos2::new(c.x + r * 0.78, mid_y)], stroke);
            p.line_segment([Pos2::new(c.x - r * 0.24, top_y), Pos2::new(c.x - r * 0.28, mid_y)], stroke);
            p.line_segment([Pos2::new(c.x + r * 0.24, top_y), Pos2::new(c.x + r * 0.28, mid_y)], stroke);
            p.line_segment([Pos2::new(c.x - r * 0.28, mid_y), bot], stroke);
            p.line_segment([Pos2::new(c.x + r * 0.28, mid_y), bot], stroke);
        }
        Icon::Gift => {
            let box_rect = Rect::from_center_size(Pos2::new(c.x, c.y + r * 0.22), Vec2::new(r * 1.4, r * 0.86));
            p.rect_stroke(
                box_rect,
                r * 0.12,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.8, c.y - r * 0.15), Pos2::new(c.x + r * 0.8, c.y - r * 0.15)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x, c.y - r * 0.15), Pos2::new(c.x, c.y + r * 0.65)],
                stroke,
            );
            p.circle_stroke(Pos2::new(c.x - r * 0.26, c.y - r * 0.42), r * 0.24, stroke);
            p.circle_stroke(Pos2::new(c.x + r * 0.26, c.y - r * 0.42), r * 0.24, stroke);
        }
        Icon::Card => {
            let rr = Rect::from_center_size(c, Vec2::new(r * 1.7, r * 1.15));
            p.rect_stroke(
                rr,
                r * 0.18,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            p.line_segment(
                [Pos2::new(rr.left(), c.y - r * 0.2), Pos2::new(rr.right(), c.y - r * 0.2)],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(rr.left() + r * 0.26, c.y + r * 0.26),
                    Pos2::new(rr.left() + r * 0.74, c.y + r * 0.26),
                ],
                stroke,
            );
        }
        Icon::Accessibility => {
            p.circle_stroke(Pos2::new(c.x, c.y - r * 0.5), r * 0.2, stroke);
            p.line_segment(
                [Pos2::new(c.x, c.y - r * 0.26), Pos2::new(c.x, c.y + r * 0.2)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x - r * 0.62, c.y - r * 0.08), Pos2::new(c.x + r * 0.62, c.y - r * 0.08)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x, c.y + r * 0.2), Pos2::new(c.x - r * 0.38, c.y + r * 0.72)],
                stroke,
            );
            p.line_segment(
                [Pos2::new(c.x, c.y + r * 0.2), Pos2::new(c.x + r * 0.38, c.y + r * 0.72)],
                stroke,
            );
        }
        Icon::Language => {
            let rad = r * 0.72;
            p.circle_stroke(c, rad, stroke);
            p.line_segment([Pos2::new(c.x - rad, c.y), Pos2::new(c.x + rad, c.y)], stroke);
            // Meridian ellipse.
            let mut meridian = Vec::with_capacity(25);
            for i in 0..=24 {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                meridian.push(Pos2::new(c.x + rad * 0.44 * a.cos(), c.y + rad * a.sin()));
            }
            p.add(eframe::epaint::PathShape::line(meridian, stroke));
            // Two latitude chords.
            for dy in [-0.36_f32, 0.36] {
                let yy = c.y + rad * dy;
                let half = rad * (1.0 - dy * dy).sqrt();
                p.line_segment([Pos2::new(c.x - half, yy), Pos2::new(c.x + half, yy)], stroke);
            }
        }
        Icon::Gamepad => {
            let body = Rect::from_center_size(c, Vec2::new(r * 1.72, r * 1.08));
            p.rect_stroke(
                body,
                r * 0.46,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            let dpx = body.left() + r * 0.46;
            let dpw = r * 0.16;
            p.line_segment([Pos2::new(dpx - dpw, c.y), Pos2::new(dpx + dpw, c.y)], stroke);
            p.line_segment([Pos2::new(dpx, c.y - dpw), Pos2::new(dpx, c.y + dpw)], stroke);
            let dot = (sw * 1.1).max(1.2);
            p.circle_filled(Pos2::new(body.right() - r * 0.56, c.y - r * 0.14), dot, color);
            p.circle_filled(Pos2::new(body.right() - r * 0.38, c.y + r * 0.14), dot, color);
        }
        Icon::Link => {
            // Two interlocking capsules on a 45-degree diagonal.
            let inv = 0.707_106_77;
            let d = Vec2::new(inv, -inv);
            let n = Vec2::new(inv, inv);
            let hl = r * 0.46;
            let hw = r * 0.26;
            let ch = r * 0.16;
            for sign in [-1.0_f32, 1.0] {
                let cc = Pos2::new(c.x + d.x * sign * r * 0.25, c.y + d.y * sign * r * 0.25);
                let p_at = |a: f32, b: f32| Pos2::new(cc.x + d.x * a + n.x * b, cc.y + d.y * a + n.y * b);
                let pts = vec![
                    p_at(-hl + ch, -hw),
                    p_at(hl - ch, -hw),
                    p_at(hl, -hw + ch),
                    p_at(hl, hw - ch),
                    p_at(hl - ch, hw),
                    p_at(-hl + ch, hw),
                    p_at(-hl, hw - ch),
                    p_at(-hl, -hw + ch),
                    p_at(-hl + ch, -hw),
                ];
                p.add(eframe::epaint::PathShape::line(pts, stroke));
            }
        }
        Icon::Window => {
            let rr = Rect::from_center_size(c, Vec2::new(r * 1.6, r * 1.3));
            p.rect_stroke(
                rr,
                r * 0.18,
                stroke,
                eframe::epaint::StrokeKind::Middle,
            );
            let y = rr.top() + r * 0.38;
            p.line_segment([Pos2::new(rr.left(), y), Pos2::new(rr.right(), y)], stroke);
            let dot = (sw * 0.65).max(1.0);
            p.circle_filled(Pos2::new(rr.left() + r * 0.24, rr.top() + r * 0.19), dot, color);
            p.circle_filled(Pos2::new(rr.left() + r * 0.44, rr.top() + r * 0.19), dot, color);
        }
        Icon::More => {
            let dot = (sw * 1.05).max(1.35);
            for dx in [-0.44_f32, 0.0, 0.44] {
                p.circle_filled(Pos2::new(c.x + r * dx, c.y), dot, color);
            }
        }
        Icon::Copy => {
            let back = Rect::from_center_size(
                Pos2::new(c.x - r * 0.16, c.y - r * 0.16),
                Vec2::new(r * 0.92, r * 1.06),
            );
            let front = Rect::from_center_size(
                Pos2::new(c.x + r * 0.16, c.y + r * 0.16),
                Vec2::new(r * 0.92, r * 1.06),
            );
            p.rect_stroke(back, r * 0.18, stroke, eframe::epaint::StrokeKind::Middle);
            p.rect_filled(front, r * 0.18, color);
            p.rect_stroke(front, r * 0.18, stroke, eframe::epaint::StrokeKind::Middle);
        }
        Icon::MarkUnread => {
            let b = Rect::from_center_size(
                Pos2::new(c.x - r * 0.06, c.y + r * 0.08),
                Vec2::new(r * 1.28, r * 0.9),
            );
            p.rect_stroke(b, r * 0.22, stroke, eframe::epaint::StrokeKind::Middle);
            let tail = vec![
                Pos2::new(b.left() + r * 0.24, b.bottom()),
                Pos2::new(b.left() + r * 0.1, b.bottom() + r * 0.3),
                Pos2::new(b.left() + r * 0.52, b.bottom()),
            ];
            p.add(eframe::epaint::PathShape::convex_polygon(tail, color, Stroke::NONE));
            p.circle_filled(Pos2::new(c.x + r * 0.6, c.y - r * 0.58), r * 0.24, color);
        }
    }
}
