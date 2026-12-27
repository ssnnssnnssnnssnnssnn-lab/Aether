//! Custom Discord-style window title bar for the frameless window:
//! back/forward navigation, centered context title (guild / Direct Messages),
//! inbox + help and the Windows min/max/close controls. Also provides the
//! invisible edge sensors that resize the frameless window.

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::store::Mode;
use crate::theme;

pub const H: f32 = 32.0;

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
    egui::TopBottomPanel::top("discord-title-bar")
        .exact_height(H)
        .frame(egui::Frame::default().fill(theme::GUILD_BG()))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let cy = rect.center().y;

            // ── Right-side controls geometry (from the right edge) ──────
            let close_r = Rect::from_min_size(Pos2::new(rect.right() - 46.0, rect.top()), Vec2::new(46.0, H));
            let max_r = close_r.translate(Vec2::new(-46.0, 0.0));
            let min_r = max_r.translate(Vec2::new(-46.0, 0.0));
            let help_r = Rect::from_center_size(Pos2::new(min_r.left() - 24.0, cy), Vec2::splat(28.0));
            let inbox_r = Rect::from_center_size(Pos2::new(help_r.left() - 28.0, cy), Vec2::splat(28.0));

            // ── Left-side navigation ────────────────────────────────────
            let back_r = Rect::from_center_size(Pos2::new(rect.left() + 22.0, cy), Vec2::splat(30.0));
            let fwd_r = Rect::from_center_size(Pos2::new(rect.left() + 54.0, cy), Vec2::splat(30.0));

            // Drag region: empty strip between the nav buttons and the right
            // controls. Double-click toggles maximize, drag moves the window.
            let drag = Rect::from_min_max(
                Pos2::new(fwd_r.right() + 8.0, rect.top()),
                Pos2::new(inbox_r.left() - 8.0, rect.bottom()),
            );
            let drag_resp = ui.interact(drag, Id::new("titlebar-drag"), Sense::click_and_drag());
            if drag_resp.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            } else if drag_resp.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            // ── Center: icon + title ────────────────────────────────────
            let (title, guild) = match app.store.mode {
                Mode::Splash | Mode::Loading | Mode::Login => ("Aether".to_string(), None),
                Mode::Main => match app
                    .store
                    .selected_guild
                    .and_then(|g| app.store.guilds.get(&g).cloned())
                {
                    Some(g) => (g.name.clone(), Some(g)),
                    None => ("Direct Messages".to_string(), None),
                },
            };
            let title_font = egui::FontId::proportional(14.0);
            let title_w = theme::measure(ui.painter(), &title, title_font.clone()).x;
            let icon_w = 18.0;
            let gap = 8.0;
            let start_x = rect.center().x - (title_w + icon_w + gap) / 2.0;
            let icon_rect = Rect::from_center_size(Pos2::new(start_x + icon_w / 2.0, cy), Vec2::splat(icon_w));
            match &guild {
                Some(g) => {
                    let texture = g.icon_url(64).and_then(|url| {
                        app.textures.request(&url);
                        app.textures.get(&url)
                    });
                    match texture {
                        Some(tex) => {
                            let r = Rect::from_center_size(icon_rect.center(), Vec2::splat(18.0));
                            ui.painter().image(
                                tex.id(),
                                r,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        None => {
                            theme::round_rect(ui.painter(), icon_rect, 5.0, theme::c(0x313338));
                            ui.painter().text(
                                icon_rect.center(),
                                Align2::CENTER_CENTER,
                                g.initials(),
                                egui::FontId::proportional(9.5),
                                theme::TEXT_BRIGHT(),
                            );
                        }
                    }
                }
                None => {
                    draw(
                        ui.painter(),
                        Icon::Discord,
                        icon_rect,
                        theme::TEXT_BRIGHT(),
                        1.5,
                    );
                }
            }
            ui.painter().text(
                Pos2::new(start_x + icon_w + gap, cy),
                Align2::LEFT_CENTER,
                &title,
                title_font,
                theme::TEXT_BRIGHT(),
            );

            // ── Back / forward ──────────────────────────────────────────
            let back_enabled = !app.nav_back.is_empty();
            let fwd_enabled = !app.nav_forward.is_empty();
            for (i, (r, enabled, dir, id)) in [
                (back_r, back_enabled, -1.0f32, "title-back"),
                (fwd_r, fwd_enabled, 1.0f32, "title-fwd"),
            ]
            .into_iter()
            .enumerate()
            {
                let resp = ui.interact(r, Id::new(id), Sense::click());
                let hovered = resp.hovered() && enabled;
                let bg = theme::animate_color(
                    ui.ctx(),
                    resp.id.with("hover-bg"),
                    if hovered {
                        theme::c(0x2b2d31)
                    } else {
                        Color32::TRANSPARENT
                    },
                    150.0,
                    theme::Easing::EaseOut,
                );
                if bg.a() > 0 {
                    theme::round_rect(ui.painter(), r, 6.0, bg);
                }
                let color = if !enabled {
                    theme::c(0x4e5058)
                } else if hovered {
                    theme::TEXT_BRIGHT()
                } else {
                    theme::TEXT_MUTED()
                };
                crate::official_icons::draw_named(
                    ui.painter(),
                    if dir < 0.0 {
                        "arrow_large_left"
                    } else {
                        "arrow_large_right"
                    },
                    Rect::from_center_size(r.center(), Vec2::splat(18.0)),
                    color,
                );
                if enabled {
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        if i == 0 {
                            app.nav_back();
                        } else {
                            app.nav_forward();
                        }
                    }
                }
                let _ = resp;
            }

            // ── Inbox / help ────────────────────────────────────────────
            for (r, icon, tip, id) in [
                (inbox_r, Icon::Inbox, "Inbox", "title-inbox"),
                (help_r, Icon::Help, "Help", "title-help"),
            ] {
                let resp = ui.interact(r, Id::new(id), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let bg = theme::animate_color(
                    ui.ctx(),
                    resp.id.with("hover-bg"),
                    if resp.hovered() {
                        theme::c(0x2b2d31)
                    } else {
                        Color32::TRANSPARENT
                    },
                    150.0,
                    theme::Easing::EaseOut,
                );
                if bg.a() > 0 {
                    theme::round_rect(ui.painter(), r, 6.0, bg);
                }
                draw(
                    ui.painter(),
                    icon,
                    r.shrink(8.0),
                    theme::TEXT_NORMAL(),
                    1.6,
                );
                let resp = resp.on_hover_text(tip);
                if resp.clicked() {
                    match id {
                        "title-inbox" => app.store.push_toast(
                            aether_net::ToastKind::Info,
                            "Inbox is empty — no new mentions",
                        ),
                        _ => {
                            ctx.open_url(egui::OpenUrl::new_tab(
                                "https://support.discord.com/hc/en-us",
                            ));
                        }
                    }
                }
            }

            // ── Window controls ─────────────────────────────────────────
            for (r, id, kind) in [
                (min_r, "win-min", 0u8),
                (max_r, "win-max", 1u8),
                (close_r, "win-close", 2u8),
            ] {
                let resp = ui.interact(r, Id::new(id), Sense::click());
                let target = if resp.hovered() {
                    if kind == 2 { theme::c(0xe81123) } else { theme::c(0x2b2d31) }
                } else {
                    Color32::TRANSPARENT
                };
                let fill = theme::animate_color(
                    ui.ctx(),
                    resp.id.with("hover-bg"),
                    target,
                    120.0,
                    theme::Easing::EaseOut,
                );
                if fill.a() > 0 {
                    ui.painter().rect_filled(r, 0.0, fill);
                }
                let fg = if kind == 2 && resp.hovered() {
                    Color32::WHITE
                } else {
                    theme::TEXT_NORMAL()
                };
                let c = r.center();
                match kind {
                    0 => {
                        ui.painter().line_segment(
                            [Pos2::new(c.x - 6.0, c.y), Pos2::new(c.x + 6.0, c.y)],
                            Stroke::new(1.2, fg),
                        );
                    }
                    1 => {
                        let sq = Rect::from_center_size(c, Vec2::splat(9.5));
                        ui.painter().rect_stroke(
                            sq,
                            0.0,
                            Stroke::new(1.2, fg),
                            egui::StrokeKind::Middle,
                        );
                    }
                    _ => {
                        ui.painter().line_segment(
                            [Pos2::new(c.x - 5.0, c.y - 5.0), Pos2::new(c.x + 5.0, c.y + 5.0)],
                            Stroke::new(1.2, fg),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(c.x - 5.0, c.y + 5.0), Pos2::new(c.x + 5.0, c.y - 5.0)],
                            Stroke::new(1.2, fg),
                        );
                    }
                }
                if resp.clicked() {
                    match kind {
                        0 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                        1 => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                        _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    }
                }
            }
        });
}


/// Invisible resize sensors on the edges/corners of the frameless window.
/// Call at the end of the frame so it sits above the app content.
pub fn resize_edges(ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
    if maximized {
        return;
    }
    let screen = ctx.screen_rect();
    const E: f32 = 5.0;
    use egui::ResizeDirection as D;
    let zones: [(D, Rect, egui::CursorIcon); 8] = [
        (
            D::North,
            Rect::from_min_max(Pos2::new(screen.left() + E, screen.top()), Pos2::new(screen.right() - E, screen.top() + E)),
            egui::CursorIcon::ResizeVertical,
        ),
        (
            D::South,
            Rect::from_min_max(Pos2::new(screen.left() + E, screen.bottom() - E), Pos2::new(screen.right() - E, screen.bottom())),
            egui::CursorIcon::ResizeVertical,
        ),
        (
            D::West,
            Rect::from_min_max(Pos2::new(screen.left(), screen.top() + E), Pos2::new(screen.left() + E, screen.bottom() - E)),
            egui::CursorIcon::ResizeHorizontal,
        ),
        (
            D::East,
            Rect::from_min_max(Pos2::new(screen.right() - E, screen.top() + E), Pos2::new(screen.right(), screen.bottom() - E)),
            egui::CursorIcon::ResizeHorizontal,
        ),
        (
            D::NorthWest,
            Rect::from_min_max(screen.left_top(), Pos2::new(screen.left() + E, screen.top() + E)),
            egui::CursorIcon::ResizeNwSe,
        ),
        (
            D::NorthEast,
            Rect::from_min_max(Pos2::new(screen.right() - E, screen.top()), Pos2::new(screen.right(), screen.top() + E)),
            egui::CursorIcon::ResizeNeSw,
        ),
        (
            D::SouthWest,
            Rect::from_min_max(Pos2::new(screen.left(), screen.bottom() - E), Pos2::new(screen.left() + E, screen.bottom())),
            egui::CursorIcon::ResizeNeSw,
        ),
        (
            D::SouthEast,
            Rect::from_min_max(Pos2::new(screen.right() - E, screen.bottom() - E), screen.right_bottom()),
            egui::CursorIcon::ResizeNwSe,
        ),
    ];
    egui::Area::new(Id::new("window-resize-edges"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            for (dir, r, cursor) in zones {
                let resp = ui.interact(r, Id::new("window-resize").with(format!("{dir:?}")), Sense::drag());
                let resp = resp.on_hover_cursor(cursor);
                if resp.drag_started() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                }
            }
        });
}
