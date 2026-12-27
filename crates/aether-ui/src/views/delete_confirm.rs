//! "Delete Message" confirmation dialog, matching the official client's
//! modal: dimmed backdrop, message preview, Cancel and a red Delete button.
//! Escape cancels, Enter confirms (both are consumed in `AetherApp::update`
//! before the chat view sees the keystroke).

use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::theme;

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    let Some(pending) = app.store.pending_delete.clone() else {
        return;
    };

    let mut confirm = false;
    let mut cancel = false;

    egui::Area::new(Id::new("delete-confirm-modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let shield = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, 0.0, theme::rgba(0x000000, 160));

            let w = 440.0;
            let h = 240.0;
            let card = Rect::from_center_size(screen.center(), Vec2::new(w, h));
            // Register the card after the backdrop so clicks inside it never
            // count as "outside" clicks.
            let _card_hit = ui.interact(card, Id::new("delete-confirm-card"), Sense::click());
            let pointer = ctx.pointer_interact_pos();
            if shield.clicked() && pointer.is_some_and(|p| !card.contains(p)) {
                cancel = true;
            }

            // Soft shadow + card.
            ui.painter().rect_filled(
                card.translate(Vec2::new(0.0, 4.0)).expand(2.0),
                10.0,
                theme::rgba(0x000000, 60),
            );
            theme::round_rect(ui.painter(), card, 8.0, theme::c(0x313338));

            // Header.
            ui.painter().text(
                Pos2::new(card.left() + 24.0, card.top() + 24.0),
                Align2::LEFT_TOP,
                "Delete Message",
                FontId::proportional(20.0),
                theme::TEXT_BRIGHT(),
            );
            let close = Rect::from_center_size(
                Pos2::new(card.right() - 28.0, card.top() + 30.0),
                Vec2::splat(28.0),
            );
            let cresp = ui.interact(close, Id::new("delete-confirm-close"), Sense::click());
            let cresp = cresp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if cresp.hovered() {
                theme::round_rect(ui.painter(), close, 4.0, theme::c(0x3a3c42));
            }
            draw(
                ui.painter(),
                Icon::Close,
                close.shrink(7.0),
                theme::TEXT_MUTED(),
                1.8,
            );
            if cresp.clicked() {
                cancel = true;
            }

            // Explanation line.
            let body = if pending.own {
                "Are you sure you want to delete this message?".to_string()
            } else {
                format!(
                    "Are you sure you want to delete this message from {}?",
                    pending.author_name
                )
            };
            theme::text_fit(
                ui.painter(),
                Pos2::new(card.left() + 24.0, card.top() + 62.0),
                Align2::LEFT_TOP,
                &body,
                14.0,
                theme::TEXT_NORMAL(),
                w - 48.0,
            );

            // Message preview (Discord shows the message being deleted in a
            // darker inset card so you can double-check before confirming).
            let preview = Rect::from_min_size(
                Pos2::new(card.left() + 24.0, card.top() + 92.0),
                Vec2::new(w - 48.0, 62.0),
            );
            theme::round_rect(ui.painter(), preview, 4.0, theme::c(0x2b2d31));
            ui.painter().rect_filled(
                Rect::from_min_size(preview.min, Vec2::new(3.0, preview.height())),
                2.0,
                theme::RED,
            );
            let guild_id = app.store.guild_of_channel(pending.channel_id);
            let name_col = app.store.message_color_for(guild_id, pending.author_id);
            ui.painter().text(
                Pos2::new(preview.left() + 14.0, preview.top() + 10.0),
                Align2::LEFT_TOP,
                &pending.author_name,
                FontId::proportional(12.5),
                name_col,
            );
            theme::text_fit(
                ui.painter(),
                Pos2::new(preview.left() + 14.0, preview.top() + 29.0),
                Align2::LEFT_TOP,
                &pending.preview,
                13.5,
                theme::TEXT_NORMAL(),
                preview.width() - 28.0,
            );

            // Action buttons, right aligned: Cancel (grey) then Delete (red).
            let btn_y = card.bottom() - 24.0 - 38.0;
            let delete = Rect::from_min_size(
                Pos2::new(card.right() - 24.0 - 96.0, btn_y),
                Vec2::new(96.0, 38.0),
            );
            let cancel_btn = Rect::from_min_size(
                Pos2::new(delete.left() - 8.0 - 84.0, btn_y),
                Vec2::new(84.0, 38.0),
            );
            if theme::button(
                ui,
                cancel_btn,
                "Cancel",
                theme::c(0x4e5058),
                theme::TEXT_BRIGHT(),
                4.0,
                14.0,
            ) {
                cancel = true;
            }
            if theme::button(
                ui,
                delete,
                "Delete",
                theme::c(0xda373c),
                Color32::WHITE,
                4.0,
                14.0,
            ) {
                confirm = true;
            }
        });

    if confirm {
        if let Some(p) = app.store.pending_delete.take() {
            app.delete_message(p.channel_id, p.message_id);
        }
    } else if cancel {
        app.store.pending_delete = None;
    }
}
