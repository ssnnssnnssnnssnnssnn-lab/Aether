//! Right-side profile panel shown in DMs: real banner / accent, avatar,
//! name, username, pronouns, rich presence, About Me bio, mutual friends and
//! servers, connected accounts, account creation date, etc. (from
//! `/users/{id}/profile`). No server-only roles section appears here.
//!
//! Toggled from the profile button in the DM header.

use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2};

use aether_models::User;

use crate::app::AetherApp;
use crate::store::Popout;
use crate::textures::{avatar, group_avatar};
use crate::theme;

use super::{profile_blocks, profile_info};

pub const W: f32 = 300.0;

pub fn show(app: &mut AetherApp, ui: &mut egui::Ui) {
    let Some(channel_id) = app.store.selected_channel else {
        return;
    };
    let Some(channel) = app.store.channels.get(&channel_id).cloned() else {
        return;
    };
    if !channel.is_dm() {
        return;
    }
    if channel.is_group_dm() {
        group_dm(app, ui, &channel);
        return;
    }
    let Some(first) = channel.recipients.first().cloned() else {
        return;
    };
    let target = if Some(first.id) == app.store.me.as_ref().map(|m| m.id) {
        channel.recipients.get(1).cloned().unwrap_or(first)
    } else {
        first
    };
    // Fetch the full profile (bio, pronouns, banner, mutuals, connections).
    app.ensure_profile(target.id, None);
    let Some(resolved) = profile_info::resolve(&app.store, target.id) else {
        return;
    };

    let panel = ui.max_rect();
    let x0 = panel.left() + 12.0;
    let w = (panel.width() - 24.0).max(120.0);
    let block_x = x0 + 8.0;
    let block_w = (w - 16.0).max(80.0);

    let blocks = profile_info::extras_blocks(
        ui.ctx(),
        &app.store,
        &resolved,
        block_w,
        None,
        Vec::new(),
        true,
        true,
        true,
    );
    let extras_h = profile_blocks::total_height(&blocks);
    let head_h = 218.0 + if resolved.pronouns.is_some() { 22.0 } else { 0.0 };
    let content_h = 12.0 + head_h + extras_h + 18.0;

    egui::ScrollArea::vertical()
        .id_salt("dm-profile-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (content, _)
                = ui.allocate_exact_size(Vec2::new(panel.width(), content_h), Sense::hover());
            let top = content.min.y + 12.0;
            let painter = ui.painter();

            // Banner: user's banner image when present, otherwise their accent
            // color (both from the fetched profile / full user record).
            let banner = Rect::from_min_size(Pos2::new(x0, top), Vec2::new(w, 64.0));
            let accent = resolved.accent_color;
            let accent_col = Color32::from_rgb(
                ((accent >> 16) & 0xff) as u8,
                ((accent >> 8) & 0xff) as u8,
                (accent & 0xff) as u8,
            );
            theme::round_rect(painter, banner, 8.0, theme::darken(accent_col, 0.72));
            if let Some(url) = &resolved.banner_url {
                app.textures.request(url);
                if let Some(tex) = app.textures.get(url) {
                    painter.image(
                        tex.id(),
                        banner,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
            let mut y = banner.bottom();

            // Avatar overlapping the banner
            let av = Rect::from_center_size(Pos2::new(panel.center().x, y + 14.0), Vec2::splat(80.0));
            painter.circle_filled(av.center(), 43.0, theme::CHANNEL_BG);
            avatar(
                painter,
                av,
                &app.textures,
                &resolved.user,
                Some(app.store.indicator_of(resolved.user.id)),
                theme::CHANNEL_BG,
            );
            y = av.bottom() + 14.0;

            // Display name
            painter.text(
                Pos2::new(panel.center().x, y),
                Align2::CENTER_TOP,
                resolved.user.display_name(),
                FontId::proportional(20.0),
                theme::TEXT_BRIGHT,
            );
            y += 26.0;
            // Username / legacy tag
            painter.text(
                Pos2::new(panel.center().x, y),
                Align2::CENTER_TOP,
                resolved.user.tag(),
                FontId::proportional(13.0),
                theme::TEXT_MUTED,
            );
            y += 20.0;
            // Pronouns (when set on the profile)
            if let Some(pronouns) = &resolved.pronouns {
                theme::text_fit(
                    painter,
                    Pos2::new(panel.center().x, y + 8.0),
                    Align2::CENTER_CENTER,
                    pronouns,
                    12.5,
                    theme::TEXT_MUTED,
                    w - 16.0,
                );
                y += 22.0;
            }
            // Status headline: custom status or plain status label; the rich
            // activity itself is shown as a card in the blocks below.
            let status_line = app.store.presence_headline(resolved.user.id);
            theme::text_fit(
                painter,
                Pos2::new(panel.center().x, y + 8.0),
                Align2::CENTER_CENTER,
                &status_line,
                12.5,
                theme::TEXT_NORMAL,
                w - 16.0,
            );
            y += 26.0;
            theme::hdivider(painter, y, x0 + 10.0, x0 + w - 10.0, theme::DIVIDER);
            y += 14.0;

            profile_blocks::draw(app, painter, block_x, y, block_w, &blocks);
        });
}

fn group_dm(app: &mut AetherApp, ui: &mut egui::Ui, channel: &aether_models::Channel) {
    let panel = ui.max_rect();
    let x0 = panel.left() + 12.0;
    let w = (panel.width() - 24.0).max(120.0);
    let me = app.store.me.clone();
    let me_id = me.as_ref().map(|m| m.id);
    let count = channel.dm_member_count(me_id);
    let display = channel.display_name();

    // Member list: other recipients first (online first, stable within that),
    // then ourselves so the list matches the "N Members" total.
    let mut members: Vec<User> = channel
        .recipients
        .iter()
        .filter(|u| Some(u.id) != me_id)
        .cloned()
        .collect();
    members.sort_by_key(|u| match app.store.status_of(u.id) {
        aether_models::PresenceStatus::Online => 0,
        aether_models::PresenceStatus::Idle => 1,
        aether_models::PresenceStatus::Dnd => 2,
        _ => 3,
    });
    if let Some(me) = me {
        if !members.iter().any(|u| u.id == me.id) {
            members.push(me);
        }
    }

    let row_h = 46.0;
    let content_h = 256.0 + members.len() as f32 * row_h;
    egui::ScrollArea::vertical()
        .id_salt("dm-profile-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (content, _) =
                ui.allocate_exact_size(Vec2::new(panel.width(), content_h), Sense::hover());
            let top = content.min.y + 12.0;
            let painter = ui.painter().clone();

            // Group banner: accent color derived from the channel id.
            let accent = aether_models::user::default_accent(channel.id);
            let accent_col = Color32::from_rgb(
                ((accent >> 16) & 0xff) as u8,
                ((accent >> 8) & 0xff) as u8,
                (accent & 0xff) as u8,
            );
            let banner = Rect::from_min_size(Pos2::new(x0, top), Vec2::new(w, 64.0));
            theme::round_rect(&painter, banner, 8.0, theme::darken(accent_col, 0.72));
            let mut y = banner.bottom();

            // Large group icon overlapping the banner: custom group icon or a
            // collage of every recipient's PFP.
            let av = Rect::from_center_size(Pos2::new(panel.center().x, y + 14.0), Vec2::splat(84.0));
            painter.circle_filled(av.center(), 45.0, theme::CHANNEL_BG);
            group_avatar(&painter, av, &app.textures, channel, theme::CHANNEL_BG, None);
            y = av.bottom() + 12.0;

            // Group name (custom name, or the recipients' display names).
            theme::text_fit(
                &painter,
                Pos2::new(panel.center().x, y),
                Align2::CENTER_TOP,
                &display,
                20.0,
                theme::TEXT_BRIGHT,
                w - 16.0,
            );
            y += 26.0;
            let sub = format!("{count} Member{}", if count == 1 { "" } else { "s" });
            theme::text_fit(
                &painter,
                Pos2::new(panel.center().x, y + 8.0),
                Align2::CENTER_CENTER,
                &sub,
                12.5,
                theme::TEXT_MUTED,
                w - 16.0,
            );
            y += 26.0;
            theme::hdivider(&painter, y, x0 + 10.0, x0 + w - 10.0, theme::DIVIDER);
            y += 18.0;
            painter.text(
                Pos2::new(x0 + 8.0, y),
                Align2::LEFT_CENTER,
                format!("MEMBERS — {count}"),
                FontId::proportional(11.5),
                theme::TEXT_MUTED,
            );
            y += 18.0;

            let mut open_profile: Option<u64> = None;
            for user in &members {
                let row = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, row_h - 4.0));
                let resp = ui.interact(row, Id::new("group-member").with(user.id), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let hovered = resp.hovered();
                let row_bg = if hovered {
                    theme::round_rect(&painter, row, 4.0, theme::rgba(0xffffff, 9));
                    theme::c(0x35373c)
                } else {
                    theme::CHANNEL_BG
                };
                let av_r = Rect::from_min_size(
                    Pos2::new(row.left() + 8.0, row.center().y - 15.0),
                    Vec2::splat(30.0),
                );
                avatar(
                    &painter,
                    av_r,
                    &app.textures,
                    user,
                    Some(app.store.indicator_of(user.id)),
                    row_bg,
                );
                let is_me = Some(user.id) == me_id;
                let name = if is_me {
                    format!("{} (You)", user.display_name())
                } else {
                    user.display_name().to_string()
                };
                let text_w = (row.right() - 10.0 - (av_r.right() + 10.0)).max(30.0);
                theme::text_fit(
                    &painter,
                    Pos2::new(av_r.right() + 10.0, row.center().y - 7.0),
                    Align2::LEFT_CENTER,
                    &name,
                    14.5,
                    theme::TEXT_BRIGHT,
                    text_w,
                );
                let status = app.store.presence_headline(user.id);
                theme::text_fit(
                    &painter,
                    Pos2::new(av_r.right() + 10.0, row.center().y + 8.0),
                    Align2::LEFT_CENTER,
                    &status,
                    11.5,
                    theme::TEXT_MUTED,
                    text_w,
                );
                if resp.clicked() {
                    open_profile = Some(user.id);
                }
                let _ = resp.on_hover_text("View Profile");
                y += row_h;
            }
            if let Some(uid) = open_profile {
                app.store.popout = Some(Popout::Profile {
                    user_id: uid,
                    at: Pos2::new(panel.left() + 8.0, panel.top() + 40.0),
                });
            }
        });
}
