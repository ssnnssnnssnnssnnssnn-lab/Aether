//! DM / group-DM voice & video calls.
//!
//! Official Discord call flow (web build 698700):
//! - Clicking the header phone/video buttons sends Gateway op 4
//!   (`VOICE_STATE_UPDATE` with `guild_id: null`, `channel_id: <DM id>`), which
//!   starts the call and rings the recipients.
//! - While connected, the DM chat renders the black call stage between the
//!   header and the message feed: 64px participant avatars above the compact
//!   control bar (mute + camera split controls, screen share / activities /
//!   soundboard / more, and the red hang-up button).
//! - The channel sidebar shows the green "Voice Connected" panel with the
//!   channel name, connection / hang-up icons and the video, screen-share,
//!   activities and soundboard quick actions above the account panel.
//! - Incoming rings show the Accept / Decline dialog.

use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::official_icons::{draw_at, OfficialIcon};
use crate::store::{CallPhase, Popout};
use crate::textures::avatar;
use crate::theme;
use aether_models::User;

/// Call stage height (below the 48px DM header), matching the official
/// `callHeaderHeight` layout: 16px padding + 64px avatars + 12px gap +
/// 40px controls + 12px padding.
pub const STAGE_H: f32 = 144.0;

/// Official call-message icon green (`#3ba55c`).
pub const CALL_GREEN: Color32 = Color32::from_rgb(0x3b, 0xa5, 0x5c);
/// Official positive text green for the sidebar Voice Connected title
/// (`--text-feedback-positive` = green-new-22, dark theme).
pub const CONNECTED_GREEN: Color32 = Color32::from_rgb(0x5e, 0xb4, 0x79);
/// Official destructive red for the hang-up button (sampled from the client).
pub const HANGUP_RED: Color32 = Color32::from_rgb(0xd1, 0x2d, 0x38);
pub const HANGUP_RED_HOVER: Color32 = Color32::from_rgb(0xdd, 0x3f, 0x49);

/// A call that owns the DM chat stage / sidebar panel (everything except an
/// unanswered incoming ring, which shows the Accept/Decline dialog instead).
pub fn visible_call(app: &AetherApp) -> Option<crate::store::CallState> {
    app.store
        .call
        .as_ref()
        .filter(|c| c.phase != CallPhase::Incoming)
        .cloned()
}

/// True when the given channel currently owns the visible call stage.
pub fn active_in_channel(app: &AetherApp, channel_id: u64) -> bool {
    app.store
        .call
        .as_ref()
        .is_some_and(|c| c.channel_id == channel_id && c.phase != CallPhase::Incoming)
}

/// Format a call duration like moment.js `duration.humanize()` (the official
/// `DMCall` message uses `call.duration.humanize()`): 0–44s = "a few seconds",
/// 45–89s = "a minute", etc.
pub fn humanize_duration(ms: u64) -> String {
    let secs = (ms as f64 / 1000.0).round();
    let mins = (ms as f64 / 60_000.0).round();
    let hours = (ms as f64 / 3_600_000.0).round();
    let days = (ms as f64 / 86_400_000.0).round();
    let months = (ms as f64 / 2_592_000_000.0).round();
    let years = (ms as f64 / 31_536_000_000.0).round();
    if secs <= 44.0 {
        "a few seconds".into()
    } else if mins <= 1.0 {
        "a minute".into()
    } else if mins < 45.0 {
        format!("{} minutes", mins.round() as u64)
    } else if hours <= 1.0 {
        "an hour".into()
    } else if hours < 22.0 {
        format!("{} hours", hours.round() as u64)
    } else if days <= 1.0 {
        "a day".into()
    } else if days < 26.0 {
        format!("{} days", days.round() as u64)
    } else if months <= 1.0 {
        "a month".into()
    } else if months < 11.0 {
        format!("{} months", months.round() as u64)
    } else if years <= 1.0 {
        "a year".into()
    } else {
        format!("{} years", years.round() as u64)
    }
}

/// Participants shown on the call stage: other recipients first (matching the
/// official tile order in the reference screenshot), then ourselves.
fn stage_users(app: &AetherApp, call: &crate::store::CallState) -> Vec<User> {
    let me_id = app.store.me.as_ref().map(|m| m.id);
    let mut users: Vec<User> = Vec::new();
    if let Some(ch) = app.store.channels.get(&call.channel_id) {
        for u in &ch.recipients {
            if Some(u.id) != me_id && !users.iter().any(|x| x.id == u.id) {
                users.push(u.clone());
            }
        }
    }
    if let Some(me) = app.store.me.as_ref() {
        if !users.iter().any(|x| x.id == me.id) {
            users.push(me.clone());
        }
    }
    users.truncate(6);
    users
}

/// Draw the black call stage at the top of the DM chat area. The caller
/// reserves `STAGE_H` pixels above the message list.
pub fn draw_stage(app: &mut AetherApp, ui: &mut egui::Ui, rect: Rect) {
    let Some(call) = visible_call(app) else {
        return;
    };
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, Color32::BLACK);

    // Participant avatars: 64px circles, 12px gap, centred.
    let users = stage_users(app, &call);
    let count = users.len().max(1) as f32;
    let gap = 12.0;
    let av_size = if count > 1.0 {
        ((rect.width() - 48.0 - gap * (count - 1.0)) / count)
            .clamp(32.0, 64.0)
    } else {
        64.0
    };
    let total_w = count * av_size + (count - 1.0) * gap;
    let mut ax = rect.center().x - total_w / 2.0;
    let ay = rect.top() + 16.0;
    for user in &users {
        let ar = Rect::from_min_size(Pos2::new(ax, ay), Vec2::splat(av_size));
        avatar(&p, ar, &app.textures, user, None, Color32::BLACK);
        ax += av_size + gap;
    }

    // Control bar geometry (official layout: 112px split-controls pill +
    // 12px + 152px actions pill + 12px + 53x40 red hang-up button).
    const GROUP1_W: f32 = 112.0;
    const GROUP2_W: f32 = 152.0;
    const RED_W: f32 = 53.0;
    const BTN_H: f32 = 40.0;
    const GAP: f32 = 12.0;
    let total = GROUP1_W + GAP + GROUP2_W + GAP + RED_W;
    let left = rect.center().x - total / 2.0;
    let top = rect.top() + 16.0 + 64.0 + 12.0;
    let g1 = Rect::from_min_size(Pos2::new(left, top), Vec2::new(GROUP1_W, BTN_H));
    let g2 = Rect::from_min_size(
        Pos2::new(g1.right() + GAP, top),
        Vec2::new(GROUP2_W, BTN_H),
    );
    let red = Rect::from_min_size(
        Pos2::new(g2.right() + GAP, top),
        Vec2::new(RED_W, BTN_H),
    );

    let pill_fill = Color32::from_rgb(10, 11, 13);
    let pill_stroke = theme::rgba(0xffffff, 18);
    for pill in [g1, g2] {
        theme::round_rect(&p, pill, 8.0, pill_fill);
        p.rect_stroke(
            pill,
            8.0,
            egui::Stroke::new(1.0_f32, pill_stroke),
            egui::StrokeKind::Inside,
        );
    }

    let icon_col = Color32::from_rgb(0xf2, 0xf3, 0xf5);
    let hover_bg = theme::rgba(0xffffff, 14);
    let muted = app.store.self_mute || app.store.self_deaf;

    // ── Pill 1: microphone + camera split controls ─────────────────────
    let mic_c = Pos2::new(g1.left() + 19.0, g1.center().y);
    let mic_chev_c = Pos2::new(g1.left() + 44.0, g1.center().y);
    let vid_c = Pos2::new(g1.left() + 75.0, g1.center().y);
    let vid_chev_c = Pos2::new(g1.left() + 100.0, g1.center().y);

    let hit = |ui: &mut egui::Ui, c: Pos2, w: f32, id: &'static str| -> egui::Response {
        let r = Rect::from_center_size(c, Vec2::new(w, BTN_H));
        ui.interact(r, Id::new(id), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    };
    let mic_r = hit(ui, mic_c, 34.0, "call-mic");
    let mic_chev_r = hit(ui, mic_chev_c, 18.0, "call-mic-chevron");
    let vid_r = hit(ui, vid_c, 34.0, "call-video");
    let vid_chev_r = hit(ui, vid_chev_c, 18.0, "call-video-chevron");
    for (r, c) in [
        (&mic_r, mic_c),
        (&mic_chev_r, mic_chev_c),
        (&vid_r, vid_c),
        (&vid_chev_r, vid_chev_c),
    ] {
        if r.hovered() {
            theme::round_rect(&p, Rect::from_center_size(c, Vec2::new(30.0, 32.0)), 5.0, hover_bg);
        }
    }
    draw_at(
        &p,
        if muted {
            OfficialIcon::MicSlash
        } else {
            OfficialIcon::Mic
        },
        mic_c,
        18.0,
        icon_col,
    );
    draw_at(&p, OfficialIcon::ChevronDown, mic_chev_c, 16.0, icon_col);
    draw_at(
        &p,
        if call.video {
            OfficialIcon::Video
        } else {
            OfficialIcon::VideoSlash
        },
        vid_c,
        18.0,
        icon_col,
    );
    draw_at(&p, OfficialIcon::ChevronDown, vid_chev_c, 16.0, icon_col);

    // ── Pill 2: screen share / activities / soundboard / more ──────────
    let slot = |i: usize| Pos2::new(g2.left() + 19.0 + 38.0 * i as f32, g2.center().y);
    let screen_r = hit(ui, slot(0), 36.0, "call-screen");
    let apps_r = hit(ui, slot(1), 36.0, "call-apps");
    let sound_r = hit(ui, slot(2), 36.0, "call-soundboard");
    let more_r = hit(ui, slot(3), 36.0, "call-more");
    for (r, c) in [
        (&screen_r, slot(0)),
        (&apps_r, slot(1)),
        (&sound_r, slot(2)),
        (&more_r, slot(3)),
    ] {
        if r.hovered() {
            theme::round_rect(&p, Rect::from_center_size(c, Vec2::new(34.0, 32.0)), 5.0, hover_bg);
        }
    }
    draw_at(&p, OfficialIcon::ScreenShare, slot(0), 18.0, icon_col);
    draw_at(&p, OfficialIcon::Apps, slot(1), 18.0, icon_col);
    draw_at(&p, OfficialIcon::Soundboard, slot(2), 18.0, icon_col);
    draw_at(&p, OfficialIcon::MoreHorizontal, slot(3), 18.0, icon_col);

    // ── Red hang-up button ─────────────────────────────────────────────
    let end_r = ui
        .interact(red, Id::new("call-hangup"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let red_fill = if end_r.hovered() {
        HANGUP_RED_HOVER
    } else {
        HANGUP_RED
    };
    theme::round_rect(&p, red, 8.0, red_fill);
    draw_at(&p, OfficialIcon::PhoneHangUp, red.center(), 20.0, Color32::WHITE);

    // ── Tooltips + click behaviour ─────────────────────────────────────
    let mic_r = mic_r.on_hover_text(if muted { "Unmute" } else { "Mute" });
    let mic_chev_r = mic_chev_r.on_hover_text("Input Device");
    let vid_r = vid_r.on_hover_text(if call.video { "Stop Video" } else { "Start Video" });
    let vid_chev_r = vid_chev_r.on_hover_text("Camera");
    let screen_r = screen_r.on_hover_text("Share Your Screen");
    let apps_r = apps_r.on_hover_text("Activities");
    let sound_r = sound_r.on_hover_text("Soundboard");
    let more_r = more_r.on_hover_text("More");
    let end_r = end_r.on_hover_text("Disconnect");

    if mic_r.clicked() {
        app.store.toggle_self_mute();
        app.sync_call_flags();
        if matches!(app.store.popout, Some(Popout::AudioMenu { .. })) {
            app.store.popout = None;
        }
    }
    if mic_chev_r.clicked() {
        let already = matches!(
            app.store.popout,
            Some(Popout::AudioMenu { input: true, .. })
        );
        app.store.popout = if already {
            None
        } else {
            Some(Popout::AudioMenu {
                input: true,
                anchor: Pos2::new(g1.left(), top - 4.0),
            })
        };
    }
    if vid_r.clicked() {
        app.toggle_call_video();
    }
    if vid_chev_r.clicked() {
        app.store
            .push_toast(aether_net::ToastKind::Info, "Camera settings aren't available in this build");
    }
    if screen_r.clicked() {
        app.store
            .push_toast(aether_net::ToastKind::Info, "Screen sharing isn't available in this build");
    }
    if apps_r.clicked() {
        app.store
            .push_toast(aether_net::ToastKind::Info, "Activities aren't available in this build");
    }
    if sound_r.clicked() {
        app.store
            .push_toast(aether_net::ToastKind::Info, "Soundboard isn't available in this build");
    }
    if more_r.clicked() {
        app.store
            .push_toast(aether_net::ToastKind::Info, "More call options aren't available in this build");
    }
    if end_r.clicked() {
        app.end_call();
    }
}

/// Incoming call dialog (Accept / Decline). Active/outgoing calls are drawn by
/// the chat stage + sidebar voice panel instead of a floating card.
pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    let Some(call) = app.store.call.clone() else {
        return;
    };
    if call.phase != CallPhase::Incoming {
        return;
    }
    let incoming = call.phase == CallPhase::Incoming;
    let _ = incoming;
    const W: f32 = 340.0;
    const H: f32 = 264.0;
    let screen = ctx.screen_rect();
    let pos = Pos2::new(
        (screen.center().x - W / 2.0).clamp(
            screen.left() + 12.0,
            (screen.right() - W - 12.0).max(screen.left() + 12.0),
        ),
        (screen.top() + 96.0).min((screen.bottom() - H - 12.0).max(screen.top() + 58.0)),
    );
    let card = Rect::from_min_size(pos, Vec2::new(W, H));

    let channel = app.store.channels.get(&call.channel_id).cloned();
    let me_id = app.store.me.as_ref().map(|m| m.id);
    let is_group = channel.as_ref().map(|c| c.is_group_dm()).unwrap_or(false);
    let recipients: Vec<User> = channel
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
    let subtitle = if call.video {
        "Incoming video call"
    } else if is_group {
        "Incoming group call"
    } else {
        "Incoming voice call"
    };

    egui::Area::new(Id::new("call-incoming"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            p.add(
                egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                }
                .as_shape(card, 8.0),
            );
            theme::round_rect(&p, card, 8.0, theme::c(0x232428));
            p.rect_stroke(
                card,
                8.0,
                egui::Stroke::new(1.0_f32, theme::rgba(0xffffff, 18)),
                egui::StrokeKind::Inside,
            );
            p.text(
                Pos2::new(card.center().x, card.top() + 22.0),
                Align2::CENTER_CENTER,
                "INCOMING CALL",
                FontId::proportional(11.0),
                theme::TEXT_MUTED(),
            );
            let av = Rect::from_center_size(
                Pos2::new(card.center().x, card.top() + 84.0),
                Vec2::splat(72.0),
            );
            if let Some(user) = target.as_ref() {
                avatar(
                    &p,
                    av,
                    &app.textures,
                    user,
                    None,
                    theme::c(0x232428),
                );
            } else if let Some(ch) = channel.as_ref() {
                crate::textures::group_avatar(
                    &p,
                    av,
                    &app.textures,
                    ch,
                    theme::c(0x232428),
                    None,
                );
            }
            let styles = target
                .as_ref()
                .and_then(|u| u.display_name_styles.as_ref());
            crate::display_name::paint_name(
                &p,
                Pos2::new(card.center().x, card.top() + 146.0),
                Align2::CENTER_CENTER,
                &name,
                styles,
                20.0,
                Color32::WHITE,
                Some(W - 48.0),
            );
            p.text(
                Pos2::new(card.center().x, card.top() + 172.0),
                Align2::CENTER_CENTER,
                subtitle,
                FontId::proportional(13.0),
                theme::TEXT_MUTED(),
            );

            let btn_y = card.bottom() - 54.0;
            let decline = Rect::from_center_size(
                Pos2::new(card.center().x - 44.0, btn_y),
                Vec2::splat(48.0),
            );
            let accept = Rect::from_center_size(
                Pos2::new(card.center().x + 44.0, btn_y),
                Vec2::splat(48.0),
            );
            let dr = ui
                .interact(decline, Id::new("call-decline"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let ar = ui
                .interact(accept, Id::new("call-accept"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            p.circle_filled(
                decline.center(),
                24.0,
                if dr.hovered() {
                    HANGUP_RED_HOVER
                } else {
                    HANGUP_RED
                },
            );
            draw_at(
                &p,
                OfficialIcon::PhoneHangUp,
                decline.center(),
                22.0,
                Color32::WHITE,
            );
            p.circle_filled(
                accept.center(),
                24.0,
                if ar.hovered() {
                    theme::c(0x2bbf6a)
                } else {
                    theme::c(0x23a55a)
                },
            );
            draw_at(
                &p,
                OfficialIcon::PhoneCall,
                accept.center(),
                22.0,
                Color32::WHITE,
            );
            let dr = dr.on_hover_text("Decline");
            let ar = ar.on_hover_text("Accept");
            if dr.clicked() {
                app.decline_call();
            } else if ar.clicked() {
                app.accept_call();
            }
        });
}


#[cfg(test)]
mod tests {
    use super::humanize_duration;

    #[test]
    fn call_duration_matches_moment_humanize() {
        assert_eq!(humanize_duration(0), "a few seconds");
        assert_eq!(humanize_duration(3_250), "a few seconds");
        assert_eq!(humanize_duration(44_000), "a few seconds");
        assert_eq!(humanize_duration(60_000), "a minute");
        assert_eq!(humanize_duration(5 * 60_000), "5 minutes");
        assert_eq!(humanize_duration(60 * 60_000), "an hour");
        assert_eq!(humanize_duration(24 * 60 * 60_000), "a day");
    }
}
