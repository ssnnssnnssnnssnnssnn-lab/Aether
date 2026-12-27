//! Bottom-left toast notifications.

use eframe::egui::{self, Align2, Id, Pos2, Vec2};

use crate::app::AetherApp;
use crate::theme;

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    // prune
    app.store
        .toasts
        .retain(|t| t.born.elapsed().as_secs_f32() < 4.0);
    if app.store.toasts.is_empty() {
        return;
    }

    egui::Area::new(Id::new("toasts"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(
            ctx.screen_rect().left() + 16.0,
            ctx.screen_rect().bottom() - 16.0,
        ))
        .show(ctx, |ui| {
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(4.0);
                let toasts = app.store.toasts.clone();
                for toast in toasts.iter().rev() {
                    let age = toast.born.elapsed().as_secs_f32();
                    let alpha = ((4.0 - age) * 3.0).clamp(0.0, 1.0);
                    let bg = theme::rgba(0x1e1f22, (230.0 * alpha) as u8);
                    let width = theme::measure(
                        ui.painter(),
                        &toast.text,
                        egui::FontId::proportional(13.0),
                    )
                    .x
                        + 28.0;
                    let rect = ui.allocate_exact_size(Vec2::new(width.max(160.0), 34.0), egui::Sense::hover()).0;
                    theme::round_rect(ui.painter(), rect, 6.0, bg);
                    let accent = match toast.kind {
                        aether_net::ToastKind::Error => theme::RED,
                        aether_net::ToastKind::Success => theme::GREEN,
                        aether_net::ToastKind::Info => theme::BLURPLE,
                    };
                    theme::round_rect(
                        ui.painter(),
                        eframe::egui::Rect::from_min_size(
                            Pos2::new(rect.left() + 6.0, rect.center().y - 4.0),
                            Vec2::new(3.0, 8.0),
                        ),
                        1.5,
                        accent,
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 16.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        toast.text.clone(),
                        egui::FontId::proportional(13.0),
                        theme::TEXT_BRIGHT(),
                    );
                }
            });
        });
}
