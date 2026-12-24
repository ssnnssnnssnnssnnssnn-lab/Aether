//! DM / group-DM voice & video call panel.
//!
//! Clicking the phone/video buttons in the DM header sends Gateway op 4
//! (Voice State Update) and rings the recipients; this view renders the call
//! lifecycle (outgoing → ringing → connected), incoming-call Accept/Decline,
//! the duration timer and the mute / deafen / video / disconnect controls.

use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::store::CallPhase;
use crate::textures::{avatar, group_avatar};
use crate::theme;

const W: f32 = 420.0;

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    let Some(call) = app.store.call.clone() else {
        return;
    };
    let incoming = call.phase == CallPhase::Incoming;
    let h = if incoming { 286.0 } else { 312.0 };
    let screen = ctx.screen_rect();
    let pos = Pos2::new(
        (screen.center().x - W / 2.0).clamp(
            screen.left() + 12.0,
            (screen.right() - W - 12.0).max(screen.left() + 12.0),
        ),
        (screen.top() + 82.0).min((screen.bottom() - h - 12.0).max(screen.top() + 58.0)),
    );
    let card = Rect::from_min_size(pos, Vec2::new(W, h));

    let channel = app.store.channels.get(&call.channel_id).cloned();
    let me_id = app.store.me.as_ref().map(|m| m.id);
    let is_group = channel.as_ref().map(|c| c.is_group_dm()).unwrap_or(false);
    let recipients: Vec<aether_models::User> = channel
        .as_ref()
        .map(|c| {
            c.recipients
                .iter()
                .filter(|u| Some(u.id) != me_id)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let target = recipients.first().cloned();
    let name = if is_group {
        channel
            .as_ref()
            .map(|c| c.display_name())
            .unwrap_or_else(|| "Group Call".into())
    } else {
        target
            .as_ref()
            .map(|u| u.display_name().to_string())
            .unwrap_or_else(|| "Unknown User".into())
    };
    let status = match call.phase {
        CallPhase::Outgoing => "Ringing…".to_string(),
        CallPhase::Connecting => "Connecting…".to_string(),
        CallPhase::Active => {
            let s = call.elapsed_secs();
            let n = recipients.len().max(1) + 1;
            if is_group {
                format!("{:02}:{:02}  ·  {} participants", s / 60, s % 60, n)
            } else {
                format!("Connected  ·  {:02}:{:02}", s / 60, s % 60)
            }
        }
        CallPhase::Incoming => {
            if is_group {
                "Incoming group call".to_string()
            } else {
                "Incoming voice call".to_string()
            }
        }
    };
    let title = if call.video {
        "VIDEO CALL"
    } else if incoming {
        "INCOMING CALL"
    } else {
        "VOICE CALL"
    };
    let icon_links = app.store.guild_of_channel(call.channel_id).is_none();
    let _ = icon_links;

    egui::Area::new(Id::new("call-panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            // Shadow + rounded dark surface.
            p.add(
                egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                }
                .as_shape(card, 8.0),
            );
            theme::round_rect(&p, card, 8.0, theme::c(0x313338));
            p.rect_stroke(
                card,
                8.0,
                egui::Stroke::new(1.0_f32, theme::rgba(0xffffff, 18)),
                egui::StrokeKind::Inside,
            );

            // Call kind label.
            p.text(
                Pos2::new(card.center().x, card.top() + 18.0),
                Align2::CENTER_CENTER,
                title,
                FontId::proportional(10.5),
                theme::TEXT_MUTED,
            );

            // Recipient / group avatar.
            let av = Rect::from_center_size(
                Pos2::new(card.center().x, card.top() + 78.0),
                Vec2::splat(84.0),
            );
            p.circle_filled(av.center(), 46.0, theme::c(0x232428));
            if is_group {
                if let Some(ch) = channel.as_ref() {
                    group_avatar(
                        &p,
                        av,
                        &app.textures,
                        ch,
                        theme::c(0x232428),
                        None,
                    );
                }
            } else if let Some(user) = target.as_ref() {
                avatar(
                    &p,
                    av,
                    &app.textures,
                    user,
                    Some(app.store.indicator_of(user.id)),
                    theme::c(0x232428),
                );
            }

            // Name (honours Nitro display name styles when present).
            let styles = target
                .as_ref()
                .and_then(|u| u.display_name_styles.as_ref());
            crate::display_name::paint_name(
                &p,
                Pos2::new(card.center().x, card.top() + 148.0),
                Align2::CENTER_CENTER,
                &name,
                styles,
                20.0,
                Color32::WHITE,
                Some(W - 48.0),
            );
            p.text(
                Pos2::new(card.center().x, card.top() + 174.0),
                Align2::CENTER_CENTER,
                &status,
                FontId::proportional(12.5),
                theme::TEXT_MUTED,
            );

            let btn_y = card.bottom() - 62.0;
            if incoming {
                // Decline (left, red) + Accept (right, green).
                let decline = Rect::from_center_size(
                    Pos2::new(card.center().x - 42.0, btn_y),
                    Vec2::splat(52.0),
                );
                let accept = Rect::from_center_size(
                    Pos2::new(card.center().x + 42.0, btn_y),
                    Vec2::splat(52.0),
                );
                let dr = ui
                    .interact(decline, Id::new("call-decline"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let ar = ui
                    .interact(accept, Id::new("call-accept"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                p.circle_filled(
                    decline.center(),
                    26.0,
                    if dr.hovered() { theme::c(0xed4245) } else { theme::c(0xda373c) },
                );
                draw(
                    &p,
                    Icon::Phone,
                    Rect::from_center_size(decline.center(), Vec2::splat(22.0)),
                    Color32::WHITE,
                    2.0,
                );
                p.line_segment(
                    [
                        Pos2::new(decline.center().x - 11.0, decline.center().y - 11.0),
                        Pos2::new(decline.center().x + 11.0, decline.center().y + 11.0),
                    ],
                    egui::Stroke::new(2.2_f32, Color32::WHITE),
                );
                p.circle_filled(
                    accept.center(),
                    26.0,
                    if ar.hovered() { theme::c(0x2bbf6a) } else { theme::c(0x23a55a) },
                );
                draw(
                    &p,
                    Icon::Phone,
                    Rect::from_center_size(accept.center(), Vec2::splat(22.0)),
                    Color32::WHITE,
                    2.0,
                );
                let dr = dr.on_hover_text("Decline");
                let ar = ar.on_hover_text("Accept");
                if dr.clicked() {
                    app.decline_call();
                } else if ar.clicked() {
                    app.accept_call();
                }
                return;
            }

            // Active/outgoing controls: mute, deafen, video, disconnect.
            let muted = app.store.self_mute || app.store.self_deaf;
            let deafened = app.store.self_deaf;
            let gap = 18.0;
            let bx = card.center().x - (4.0 * 46.0 + 3.0 * gap) / 2.0 + 23.0;
            let centers = [
                Pos2::new(bx, btn_y),
                Pos2::new(bx + 46.0 + gap, btn_y),
                Pos2::new(bx + 2.0 * (46.0 + gap), btn_y),
                Pos2::new(bx + 3.0 * (46.0 + gap), btn_y),
            ];
            let mk = |ui: &mut egui::Ui, center: Pos2, id: &'static str| {
                let r = Rect::from_center_size(center, Vec2::splat(46.0));
                ui.interact(r, Id::new(id), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
            };
            let mute_r = mk(ui, centers[0], "call-mute");
            let deaf_r = mk(ui, centers[1], "call-deafen");
            let video_r = mk(ui, centers[2], "call-video");
            let end_r = mk(ui, centers[3], "call-end");

            let button_bg = |hovered: bool| {
                if hovered {
                    theme::c(0x5c5f66)
                } else {
                    theme::c(0x4e5058)
                }
            };
            for (r, active, danger) in [
                (&mute_r, muted, muted),
                (&deaf_r, deafened, deafened),
                (&video_r, call.video, false),
                (&end_r, true, true),
            ] {
                let c = r.rect.center();
                let fill = if danger {
                    if r.hovered() {
                        theme::c(0xed4245)
                    } else {
                        theme::c(0xda373c)
                    }
                } else if active {
                    if r.hovered() {
                        theme::c(0x2bbf6a)
                    } else {
                        theme::c(0x248046)
                    }
                } else {
                    button_bg(r.hovered())
                };
                p.circle_filled(c, 23.0, fill);
            }
            draw(
                &p,
                if muted { Icon::MicOff } else { Icon::Mic },
                Rect::from_center_size(centers[0], Vec2::splat(20.0)),
                Color32::WHITE,
                1.9,
            );
            draw(
                &p,
                if deafened {
                    Icon::HeadphonesOff
                } else {
                    Icon::Headphones
                },
                Rect::from_center_size(centers[1], Vec2::splat(20.0)),
                Color32::WHITE,
                1.9,
            );
            draw(
                &p,
                Icon::Video,
                Rect::from_center_size(centers[2], Vec2::splat(20.0)),
                Color32::WHITE,
                1.9,
            );
            draw(
                &p,
                Icon::Phone,
                Rect::from_center_size(centers[3], Vec2::splat(20.0)),
                Color32::WHITE,
                1.9,
            );

            let mute_r = mute_r.on_hover_text(if muted { "Unmute" } else { "Mute" });
            let deaf_r = deaf_r.on_hover_text(if deafened { "Undeafen" } else { "Deafen" });
            let video_r = video_r.on_hover_text(if call.video { "Stop Video" } else { "Start Video" });
            let end_r = end_r.on_hover_text("Disconnect");

            if mute_r.clicked() {
                app.store.toggle_self_mute();
                app.sync_call_flags();
            }
            if deaf_r.clicked() {
                app.store.toggle_self_deaf();
                app.sync_call_flags();
            }
            if video_r.clicked() {
                app.toggle_call_video();
            }
            if end_r.clicked() {
                app.end_call();
            }
        });
}
