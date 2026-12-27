//! "Add a Server" modal: join an existing server through an invite link or
//! code (`POST /invites/{code}`). The new guild then arrives over the gateway
//! like any other GUILD_CREATE.

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::theme;

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !app.add_server_busy {
        app.add_server_open = false;
        return;
    }
    egui::Area::new(Id::new("add-server-modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let shield = ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, 0.0, theme::rgba(0x000000, 150));

            let w = 440.0;
            let h = 292.0;
            let card = Rect::from_center_size(screen.center(), Vec2::new(w, h));
            // Clicking the card itself must not fall through to the shield.
            let _card_hit = ui.interact(card, Id::new("add-server-card"), Sense::click());
            if shield.clicked() && !app.add_server_busy {
                app.add_server_open = false;
                return;
            }

            theme::round_rect(ui.painter(), card, 8.0, theme::c(0x313338));

            ui.painter().text(
                Pos2::new(card.left() + 24.0, card.top() + 24.0),
                Align2::LEFT_TOP,
                "Add a Server",
                egui::FontId::proportional(20.0),
                theme::TEXT_BRIGHT(),
            );
            let close = Rect::from_center_size(
                Pos2::new(card.right() - 26.0, card.top() + 28.0),
                Vec2::splat(26.0),
            );
            let cresp = ui.interact(close, Id::new("add-server-close"), Sense::click());
            let cresp = cresp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if cresp.hovered() {
                theme::round_rect(ui.painter(), close, 4.0, theme::c(0x3a3c42));
            }
            draw(ui.painter(), Icon::Close, close.shrink(6.0), theme::TEXT_MUTED(), 1.8);
            if cresp.clicked() && !app.add_server_busy {
                app.add_server_open = false;
            }

            ui.painter().text(
                Pos2::new(card.left() + 24.0, card.top() + 64.0),
                Align2::LEFT_TOP,
                "Join a Server",
                egui::FontId::proportional(15.0),
                theme::TEXT_NORMAL(),
            );
            ui.painter().text(
                Pos2::new(card.left() + 24.0, card.top() + 88.0),
                Align2::LEFT_TOP,
                "Enter an invite link or code below to join an existing server.",
                egui::FontId::proportional(12.5),
                theme::TEXT_MUTED(),
            );

            let input = Rect::from_min_size(
                Pos2::new(card.left() + 24.0, card.top() + 116.0),
                Vec2::new(w - 48.0, 40.0),
            );
            theme::round_rect(ui.painter(), input, 4.0, theme::c(0x1e1f22));
            if !app.add_server_busy && app.add_server_error.is_none() && !app.add_server_code.is_empty() {
                ui.painter().rect_stroke(
                    input,
                    4.0,
                    egui::Stroke::new(1.0, theme::BLURPLE),
                    egui::StrokeKind::Inside,
                );
            }
            let ctx = ui.ctx().clone();
            if ctx.memory(|m| m.focused().is_none()) {
                ctx.memory_mut(|m| m.request_focus(Id::new("invite-input")));
            }
            let resp = ui.put(
                input.shrink2(Vec2::new(12.0, 8.0)),
                egui::TextEdit::singleline(&mut app.add_server_code)
                    .id(Id::new("invite-input"))
                    .hint_text(
                        egui::RichText::new("https://discord.gg/…  or  invite code")
                            .color(theme::TEXT_FAINT()),
                    )
                    .font(egui::FontId::proportional(14.0))
                    .text_color(theme::TEXT_BRIGHT())
                    .frame(false)
                    .interactive(!app.add_server_busy),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if enter && !app.add_server_busy && !app.add_server_code.trim().is_empty() {
                app.submit_add_server();
            }

            let mut y = input.bottom() + 10.0;
            if let Some(err) = app.add_server_error.clone() {
                theme::text_fit(
                    ui.painter(),
                    Pos2::new(card.left() + 24.0, y),
                    Align2::LEFT_TOP,
                    &format!("⚠ {err}"),
                    12.5,
                    theme::RED,
                    w - 48.0,
                );
                y += 18.0;
            }
            let _ = y;
            if app.add_server_busy {
                ui.painter().text(
                    Pos2::new(card.left() + 24.0, y + 2.0),
                    Align2::LEFT_TOP,
                    "Joining server…",
                    egui::FontId::proportional(12.5),
                    theme::TEXT_MUTED(),
                );
            }

            let btn = Rect::from_min_size(
                Pos2::new(card.right() - 144.0, card.bottom() - 58.0),
                Vec2::new(120.0, 40.0),
            );
            let label = if app.add_server_busy { "Joining…" } else { "Join Server" };
            let fill = if app.add_server_busy {
                theme::BLURPLE_HOVER
            } else {
                theme::BLURPLE
            };
            if theme::button(ui, btn, label, fill, Color32::WHITE, 4.0, 14.0)
                && !app.add_server_busy
            {
                app.submit_add_server();
            }
            let cancel = Rect::from_min_size(
                Pos2::new(btn.left() - 110.0, btn.top()),
                Vec2::new(96.0, 40.0),
            );
            if theme::button(
                ui,
                cancel,
                "Cancel",
                theme::c(0x4e5058),
                theme::TEXT_BRIGHT(),
                4.0,
                14.0,
            ) && !app.add_server_busy
            {
                app.add_server_open = false;
            }
        });
}
