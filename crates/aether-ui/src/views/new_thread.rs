//! "Create Thread" modal: creates a public thread in the current text channel
//! (standalone or started from a message via the hover toolbar's thread
//! button). On success the thread opens in the chat view.

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::theme;

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !app.new_thread_busy {
        app.new_thread_open = false;
        return;
    }
    let parent_name = app
        .new_thread_parent
        .and_then(|pid| app.store.channels.get(&pid))
        .map(|c| c.display_name())
        .unwrap_or_else(|| "channel".into());
    let from_message = app.new_thread_from_message.is_some();

    egui::Area::new(Id::new("new-thread-modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let shield = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, 0.0, theme::rgba(0x000000, 150));

            let w = 440.0;
            let h = 300.0;
            let card = Rect::from_center_size(screen.center(), Vec2::new(w, h));
            let _card_hit = ui.interact(card, Id::new("new-thread-card"), Sense::click());
            if shield.clicked() && !app.new_thread_busy {
                app.new_thread_open = false;
                return;
            }

            theme::round_rect(ui.painter(), card, 8.0, theme::c(0x313338));

            ui.painter().text(
                Pos2::new(card.left() + 24.0, card.top() + 24.0),
                Align2::LEFT_TOP,
                if from_message { "Start a Thread" } else { "Create a Thread" },
                egui::FontId::proportional(20.0),
                theme::TEXT_BRIGHT(),
            );
            let close = Rect::from_center_size(
                Pos2::new(card.right() - 26.0, card.top() + 28.0),
                Vec2::splat(26.0),
            );
            let cresp = ui.interact(close, Id::new("new-thread-close"), Sense::click());
            let cresp = cresp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if cresp.hovered() {
                theme::round_rect(ui.painter(), close, 4.0, theme::c(0x3a3c42));
            }
            draw(ui.painter(), Icon::Close, close.shrink(6.0), theme::TEXT_MUTED(), 1.8);
            if cresp.clicked() && !app.new_thread_busy {
                app.new_thread_open = false;
            }

            // Parent channel line
            draw(
                ui.painter(),
                Icon::Hash,
                Rect::from_center_size(
                    Pos2::new(card.left() + 31.0, card.top() + 74.0),
                    Vec2::splat(14.0),
                ),
                theme::TEXT_MUTED(),
                1.8,
            );
            ui.painter().text(
                Pos2::new(card.left() + 44.0, card.top() + 74.0),
                Align2::LEFT_CENTER,
                format!("#{parent_name}"),
                egui::FontId::proportional(14.0),
                theme::TEXT_NORMAL(),
            );
            ui.painter().text(
                Pos2::new(card.left() + 24.0, card.top() + 96.0),
                Align2::LEFT_TOP,
                if from_message {
                    "This thread will start from the selected message."
                } else {
                    "Threads keep side conversations organized under this channel."
                },
                egui::FontId::proportional(12.5),
                theme::TEXT_MUTED(),
            );

            ui.painter().text(
                Pos2::new(card.left() + 24.0, card.top() + 128.0),
                Align2::LEFT_TOP,
                "THREAD NAME",
                egui::FontId::proportional(11.0),
                theme::TEXT_MUTED(),
            );
            let input = Rect::from_min_size(
                Pos2::new(card.left() + 24.0, card.top() + 148.0),
                Vec2::new(w - 48.0, 40.0),
            );
            theme::round_rect(ui.painter(), input, 4.0, theme::c(0x1e1f22));
            if !app.new_thread_busy && app.new_thread_error.is_none() {
                ui.painter().rect_stroke(
                    input,
                    4.0,
                    egui::Stroke::new(1.0, theme::BLURPLE),
                    egui::StrokeKind::Inside,
                );
            }
            let ctx2 = ui.ctx().clone();
            if ctx2.memory(|m| m.focused().is_none()) {
                ctx2.memory_mut(|m| m.request_focus(Id::new("thread-name-input")));
            }
            let mut submit = false;
            let resp = ui.put(
                input.shrink2(Vec2::new(12.0, 8.0)),
                egui::TextEdit::singleline(&mut app.new_thread_name)
                    .id(Id::new("thread-name-input"))
                    .hint_text(egui::RichText::new("New Thread").color(theme::TEXT_FAINT()))
                    .font(egui::FontId::proportional(14.0))
                    .text_color(theme::TEXT_BRIGHT())
                    .frame(false)
                    .char_limit(100)
                    .interactive(!app.new_thread_busy),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }

            let mut y = input.bottom() + 10.0;
            if let Some(err) = app.new_thread_error.clone() {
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
            if app.new_thread_busy {
                ui.painter().text(
                    Pos2::new(card.left() + 24.0, y + 2.0),
                    Align2::LEFT_TOP,
                    "Creating thread…",
                    egui::FontId::proportional(12.5),
                    theme::TEXT_MUTED(),
                );
            }

            let btn = Rect::from_min_size(
                Pos2::new(card.right() - 152.0, card.bottom() - 58.0),
                Vec2::new(128.0, 40.0),
            );
            let label = if app.new_thread_busy { "Creating…" } else { "Create Thread" };
            let fill = if app.new_thread_busy {
                theme::BLURPLE_HOVER
            } else {
                theme::BLURPLE
            };
            if theme::button(ui, btn, label, fill, Color32::WHITE, 4.0, 14.0)
                && !app.new_thread_busy
            {
                submit = true;
            }
            let cancel = Rect::from_min_size(
                Pos2::new(btn.left() - 104.0, btn.top()),
                Vec2::new(90.0, 40.0),
            );
            if theme::button(
                ui,
                cancel,
                "Cancel",
                theme::c(0x4e5058),
                theme::TEXT_BRIGHT(),
                4.0,
                14.0,
            ) && !app.new_thread_busy
            {
                app.new_thread_open = false;
            }
            if submit && !app.new_thread_busy {
                app.submit_new_thread();
            }
        });
}
