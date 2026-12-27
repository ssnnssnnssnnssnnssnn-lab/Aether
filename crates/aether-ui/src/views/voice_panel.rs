//! Sidebar "Voice Connected" panel shown above the account panel while a DM /
//! group-DM call is active — modelled on the official 2026 Discord panel:
//!
//! - rounded top card joined to the account panel below
//! - green connection icon tile, "Voice Connected" title + channel name
//! - waveform / hang-up icons on the right
//! - 4 quick-action buttons: video, screen share, activities, soundboard

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::official_icons::{draw_at, OfficialIcon};
use crate::theme;

use super::call::{self, CONNECTED_GREEN};
use super::user_panel;

/// Height of the voice-connected panel (header + 26px action row).
pub const VOICE_H: f32 = 72.0;
#[allow(non_snake_case)]
fn CARD_BG() -> Color32 {
    theme::sidebar_card_bg()
}

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    if app.store.mode != crate::store::Mode::Main {
        return;
    }
    let Some(call) = call::visible_call(app) else {
        return;
    };
    let screen = ctx.screen_rect();
    let user_card = user_panel::panel_rect(screen);
    let rect = Rect::from_min_size(
        Pos2::new(user_card.left(), user_card.top() - VOICE_H),
        Vec2::new(user_card.width(), VOICE_H),
    );

    let title = if call.phase == crate::store::CallPhase::Active {
        "Voice Connected"
    } else {
        "Voice Connecting"
    };
    let channel_name = app
        .store
        .channels
        .get(&call.channel_id)
        .map(|c| c.display_name())
        .unwrap_or_default();

    egui::Area::new(Id::new("voice-panel"))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            // Rounded top corners, square bottom flush with the account card.
            let cr = egui::CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            };
            p.add(egui::Shape::Rect(egui::epaint::RectShape::filled(
                rect, cr, CARD_BG(),
            )));
            p.rect_stroke(
                rect,
                cr,
                egui::Stroke::new(1.0_f32, theme::rgba(0x97979f, 10)),
                egui::StrokeKind::Inside,
            );

            // ── Connection icon tile ───────────────────────────────────
            let tile = Rect::from_min_size(
                Pos2::new(rect.left() + 10.0, rect.top() + 5.0),
                Vec2::splat(34.0),
            );
            theme::round_rect(
                &p,
                tile,
                7.0,
                Color32::from_rgba_unmultiplied(0x3b, 0xa5, 0x5c, 20),
            );
            draw_at(&p, OfficialIcon::ConnectionFine, tile.center(), 24.0, CONNECTED_GREEN);

            // ── Title + channel name ───────────────────────────────────
            let text_x = rect.left() + 52.0;
            let max_w = (rect.right() - 74.0 - text_x).max(40.0);
            theme::text_fit(
                &p,
                Pos2::new(text_x, rect.top() + 15.5),
                Align2::LEFT_CENTER,
                title,
                14.0,
                CONNECTED_GREEN,
                max_w,
            );
            theme::text_fit(
                &p,
                Pos2::new(text_x, rect.top() + 32.5),
                Align2::LEFT_CENTER,
                &channel_name,
                12.0,
                theme::sidebar_text_muted(),
                max_w,
            );

            // ── Right-side status + hang-up icons ──────────────────────
            let signal_c = Pos2::new(rect.right() - 52.0, rect.top() + 21.0);
            let hangup_c = Pos2::new(rect.right() - 22.0, rect.top() + 21.0);
            let hangup_r = ui
                .interact(
                    Rect::from_center_size(hangup_c, Vec2::splat(28.0)),
                    Id::new("voice-panel-hangup"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            draw_at(
                &p,
                OfficialIcon::Waveform,
                signal_c,
                18.0,
                theme::sidebar_text_muted(),
            );
            draw_at(
                &p,
                OfficialIcon::PhoneHangUp,
                hangup_c,
                18.0,
                if hangup_r.hovered() {
                    Color32::WHITE
                } else {
                    theme::sidebar_text_muted()
                },
            );

            // ── Quick action row ───────────────────────────────────────
            let gap = 6.0;
            let left = rect.left() + 10.0;
            let avail = rect.width() - 20.0;
            let bw = (avail - gap * 3.0) / 4.0;
            let btop = rect.bottom() - 28.0;
            let btn = |i: usize| {
                Rect::from_min_size(
                    Pos2::new(left + i as f32 * (bw + gap), btop),
                    Vec2::new(bw, 26.0),
                )
            };
            let video_r = ui
                .interact(btn(0), Id::new("voice-panel-video"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let screen_r = ui
                .interact(btn(1), Id::new("voice-panel-screen"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let apps_r = ui
                .interact(btn(2), Id::new("voice-panel-apps"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let sound_r = ui
                .interact(btn(3), Id::new("voice-panel-sound"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);

            let btn_bg = theme::sidebar_btn_bg();
            let btn_hover = theme::sidebar_btn_hover();
            for (i, r) in [
                (0usize, &video_r),
                (1, &screen_r),
                (2, &apps_r),
                (3, &sound_r),
            ] {
                let br = btn(i);
                theme::round_rect(
                    &p,
                    br,
                    5.0,
                    if r.hovered() { btn_hover } else { btn_bg },
                );
            }
            let fg = Color32::from_rgb(0xf2, 0xf3, 0xf5);
            draw_at(
                &p,
                if call.video {
                    OfficialIcon::Video
                } else {
                    OfficialIcon::VideoSlash
                },
                btn(0).center(),
                18.0,
                fg,
            );
            draw_at(&p, OfficialIcon::ScreenShare, btn(1).center(), 18.0, fg);
            draw_at(&p, OfficialIcon::Apps, btn(2).center(), 18.0, fg);
            draw_at(&p, OfficialIcon::Soundboard, btn(3).center(), 18.0, fg);

            let hangup_r = hangup_r.on_hover_text("Disconnect");
            let video_r = video_r.on_hover_text(if call.video { "Stop Video" } else { "Start Video" });
            let screen_r = screen_r.on_hover_text("Share Your Screen");
            let apps_r = apps_r.on_hover_text("Activities");
            let sound_r = sound_r.on_hover_text("Soundboard");

            if hangup_r.clicked() {
                app.end_call();
            }
            if video_r.clicked() {
                app.toggle_call_video();
            }
            if screen_r.clicked() {
                app.store.push_toast(
                    aether_net::ToastKind::Info,
                    "Screen sharing isn't available in this build",
                );
            }
            if apps_r.clicked() {
                app.store.push_toast(
                    aether_net::ToastKind::Info,
                    "Activities aren't available in this build",
                );
            }
            if sound_r.clicked() {
                app.store.push_toast(
                    aether_net::ToastKind::Info,
                    "Soundboard isn't available in this build",
                );
            }
        });
}
