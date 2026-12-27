//! 240px channel / DM list sidebar: 48px header, collapsible categories,
//! text/voice channel rows (the floating account panel is drawn by
//! iews::user_panel across the bottom of the guild rail + sidebar).
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::store::ChannelGroup;
use crate::textures::{avatar, group_avatar, StatusIcon};
use crate::theme;

// Official build 698700 defaults: the sidebar wrapper is
// `--custom-guild-sidebar-width: 375px` (JS fallback in module 419070), the
// guild list is 76px and `.sidebarList` reserves 1px for its leading border:
// 375 - 76 = 299px. Header height is `--custom-channel-header-height: 49px`.
pub const W: f32 = 299.0;
pub const HEADER_H: f32 = 49.0;
const ROW_H: f32 = 32.0;

pub fn show(app: &mut AetherApp, ui: &mut egui::Ui) {
    // Header — allocate its 48px so the scrollable body below starts under it
    // in both guild and home (DM) views.
    let header = Rect::from_min_size(ui.min_rect().min, Vec2::new(W, HEADER_H));
    let _ = ui.allocate_rect(header, Sense::click());
    match app.store.selected_guild {
        Some(_) => header_guild(app, ui, header),
        None => header_home(app, ui, header),
    }
    theme::hdivider(ui.painter(), header.bottom(), 0.0, W, theme::sidebar_border_subtle());

    // Scrollable body — stop above the floating user panel card so channel and
    // DM rows never render underneath it.
    let body_h = (ui.available_height() - crate::views::user_panel::RESERVED_BOTTOM).max(0.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(body_h)
        .show(ui, |ui| {
            match app.store.selected_guild {
                Some(gid) => guild_channels(app, ui, gid),
                None => dm_list(app, ui),
            }
            ui.add_space(8.0);
        });
}

// ── Headers ─────────────────────────────────────────────────────────────────

fn header_guild(app: &mut AetherApp, ui: &mut egui::Ui, rect: Rect) {
    let name = app
        .store
        .selected_guild
        .and_then(|g| app.store.guilds.get(&g))
        .map(|g| g.name.clone())
        .unwrap_or_default();
    ui.painter().text(
        Pos2::new(rect.left() + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(15.5),
        theme::sidebar_text_bright(),
    );
    // chevron (dropdown affordance)
    let chev = Rect::from_center_size(
        Pos2::new(rect.right() - 16.0, rect.center().y),
        Vec2::splat(16.0),
    );
    draw(ui.painter(), Icon::ChevronDown, chev, theme::sidebar_text_muted(), 2.0);
    theme::hdivider(ui.painter(), rect.bottom() - 0.5, 8.0, W - 8.0, theme::DIVIDER());
}

fn header_home(app: &mut AetherApp, ui: &mut egui::Ui, rect: Rect) {
    // Official `.guildSidebarHeader`: 49px tall, padding var(--space-xs)
    // var(--space-md) = 10px vertical / 20px horizontal in the cozy density.
    let inner = rect.shrink2(Vec2::new(20.0, 10.0));
    theme::round_rect(ui.painter(), inner, 8.0, theme::INPUT_BG());
    let icon_r = Rect::from_min_size(
        Pos2::new(inner.left() + 8.0, inner.center().y - 8.0),
        Vec2::splat(16.0),
    );
    draw(ui.painter(), Icon::Search, icon_r, theme::sidebar_text_faint(), 1.8);
    ui.painter().text(
        Pos2::new(inner.left() + 32.0, inner.center().y),
        Align2::LEFT_CENTER,
        "Find or start a conversation",
        egui::FontId::proportional(13.0),
        theme::sidebar_text_faint(),
    );
    let _ = app;
}

// ── Guild channels ──────────────────────────────────────────────────────────

fn guild_channels(app: &mut AetherApp, ui: &mut egui::Ui, guild_id: u64) {
    let groups = app.store.sidebar_groups(guild_id);
    for group in groups {
        let ChannelGroup { category, channels } = group;
        if let Some(cat) = category {
            // Categories start expanded; the user collapses them by clicking.
            let open = !app.store.collapsed_categories.contains(&cat.id);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
            if resp.clicked() {
                if open {
                    app.store.collapsed_categories.insert(cat.id);
                } else {
                    app.store.collapsed_categories.remove(&cat.id);
                }
            }
            let chev = Rect::from_center_size(
                Pos2::new(rect.left() + 10.0, rect.center().y),
                Vec2::splat(14.0),
            );
            draw(ui.painter(), if open { Icon::ChevronDown } else { Icon::ChevronRight }, chev, theme::sidebar_text_muted(), 2.0);
            ui.painter().text(
                Pos2::new(rect.left() + 22.0, rect.center().y),
                Align2::LEFT_CENTER,
                cat.name.to_uppercase(),
                egui::FontId::proportional(11.0),
                theme::sidebar_text_muted(),
            );
            if !open {
                continue;
            }
        }
        for ch in channels {
            channel_row(app, ui, ch.id);
        }
    }
}

fn channel_row(app: &mut AetherApp, ui: &mut egui::Ui, channel_id: u64) {
    let Some(ch) = app.store.channels.get(&channel_id).cloned() else { return };
    if ch.is_category() || ch.kind == 4 || ch.is_voice() == false && ch.is_text() == false && ch.is_dm() == false {
        // forums etc. render as text-ish rows; nothing special
    }
    let selected_thread_parent = app
        .store
        .selected_channel
        .and_then(|cid| app.store.thread_parent(cid));
    let active =
        app.store.selected_channel == Some(channel_id) || selected_thread_parent == Some(channel_id);
    let (inner, resp) = theme::clickable_row(
        ui,
        ROW_H,
        8.0,
        active,
        theme::CHANNEL_HOVER(),
        theme::CHANNEL_ACTIVE(),
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let unread = app.store.unread_channels.contains(&channel_id);
    let mentioned = app
        .store
        .mention_counts
        .get(&channel_id)
        .copied()
        .unwrap_or(0)
        > 0;
    // unread pill on the row's left edge
    if unread && !active {
        theme::round_rect(
            ui.painter(),
            Rect::from_min_size(Pos2::new(2.0, inner.center().y - 4.0), Vec2::new(3.0, 8.0)),
            1.5,
            theme::sidebar_text_bright(),
        );
    }

    let icon_r = Rect::from_min_size(
        Pos2::new(inner.left() + 8.0, inner.center().y - 9.0),
        Vec2::splat(18.0),
    );
    // Unread / mentioned channels read as bright white in the sidebar, like
    // Discord; read channels stay muted.
    let highlighted = active || unread || mentioned;
    let text_color = if highlighted { theme::sidebar_text_bright() } else { theme::sidebar_text_muted() };
    let icon_color = if highlighted { theme::sidebar_text_bright() } else { theme::sidebar_text_faint() };
    draw(
        ui.painter(),
        if ch.is_voice() { Icon::Speaker } else { Icon::Hash },
        icon_r,
        icon_color,
        2.0,
    );
    ui.painter().text(
        Pos2::new(inner.left() + 32.0, inner.center().y),
        Align2::LEFT_CENTER,
        ch.display_name(),
        egui::FontId::proportional(14.5),
        text_color,
    );

    if let Some(count) = app.store.mention_counts.get(&channel_id) {
        if *count > 0 {
            let badge = Rect::from_center_size(
                Pos2::new(inner.right() - 16.0, inner.center().y),
                Vec2::new(20.0, 16.0),
            );
            theme::round_rect(ui.painter(), badge, 8.0, theme::MENTION_BADGE);
            ui.painter().text(
                badge.center(),
                Align2::CENTER_CENTER,
                if *count > 99 { "99+".into() } else { count.to_string() },
                egui::FontId::proportional(10.5),
                Color32::WHITE,
            );
        }
    }

    if resp.clicked() {
        app.select_channel(channel_id);
    }
    // topic tooltip
    if let Some(topic) = ch.topic.clone() {
        if !topic.is_empty() {
            let _resp = resp.on_hover_text(topic);
        }
    }

    // Active threads nested under their parent channel, indented below it
    // (official layout: thread icon + name, unread pill, mention badge).
    if ch.is_text() {
        for tid in app.store.threads_of(channel_id) {
            thread_row(app, ui, tid);
        }
    }
}

fn thread_row(app: &mut AetherApp, ui: &mut egui::Ui, thread_id: u64) {
    let Some(th) = app.store.threads.get(&thread_id).cloned() else {
        return;
    };
    let active = app.store.selected_channel == Some(thread_id);
    let (inner, resp) = theme::clickable_row(
        ui,
        28.0,
        8.0,
        active,
        theme::CHANNEL_HOVER(),
        theme::CHANNEL_ACTIVE(),
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let unread = app.store.unread_channels.contains(&thread_id);
    let mentions = app
        .store
        .mention_counts
        .get(&thread_id)
        .copied()
        .unwrap_or(0);
    if (unread || mentions > 0) && !active {
        theme::round_rect(
            ui.painter(),
            Rect::from_min_size(Pos2::new(2.0, inner.center().y - 4.0), Vec2::new(3.0, 8.0)),
            1.5,
            theme::sidebar_text_bright(),
        );
    }
    let icon_r = Rect::from_min_size(
        Pos2::new(inner.left() + 32.0, inner.center().y - 8.0),
        Vec2::splat(16.0),
    );
    let highlighted = active || unread || mentions > 0;
    let text_color = if highlighted { theme::sidebar_text_bright() } else { theme::sidebar_text_muted() };
    let icon_color = if highlighted { theme::sidebar_text_bright() } else { theme::sidebar_text_faint() };
    draw(ui.painter(), Icon::Threads, icon_r, icon_color, 1.8);
    let max_w = (inner.right() - 30.0 - (inner.left() + 54.0)).max(20.0);
    theme::text_fit(
        ui.painter(),
        Pos2::new(inner.left() + 54.0, inner.center().y),
        Align2::LEFT_CENTER,
        &th.display_name(),
        13.5,
        text_color,
        max_w,
    );
    if mentions > 0 {
        let badge = Rect::from_center_size(
            Pos2::new(inner.right() - 16.0, inner.center().y),
            Vec2::new(20.0, 16.0),
        );
        theme::round_rect(ui.painter(), badge, 8.0, theme::MENTION_BADGE);
        ui.painter().text(
            badge.center(),
            Align2::CENTER_CENTER,
            if mentions > 99 { "99+".into() } else { mentions.to_string() },
            egui::FontId::proportional(10.5),
            Color32::WHITE,
        );
    }
    if resp.clicked() {
        app.select_channel(thread_id);
    }
}

// ── DM list ─────────────────────────────────────────────────────────────────

fn dm_list(app: &mut AetherApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    // Friends row
    let (inner, resp) = theme::clickable_row(ui, 42.0, 8.0, false, theme::CHANNEL_HOVER(), theme::CHANNEL_ACTIVE());
    let icon_r = Rect::from_center_size(Pos2::new(inner.left() + 22.0, inner.center().y), Vec2::splat(20.0));
    draw(ui.painter(), Icon::Users, icon_r, theme::sidebar_text_muted(), 2.0);
    ui.painter().text(
        Pos2::new(inner.left() + 44.0, inner.center().y),
        Align2::LEFT_CENTER,
        "Friends",
        egui::FontId::proportional(15.0),
        theme::sidebar_text_muted(),
    );
    if resp.clicked() {
        app.store.selected_channel = None;
    }
    for (icon, label) in [
        (Icon::Named("nitro_wheel"), "Nitro"),
        (Icon::Named("shop"), "Shop"),
    ] {
        let (inner, resp) = theme::clickable_row(ui, 42.0, 8.0, false, theme::CHANNEL_HOVER(), theme::CHANNEL_ACTIVE());
        let icon_r = Rect::from_center_size(Pos2::new(inner.left() + 22.0, inner.center().y), Vec2::splat(20.0));
        draw(ui.painter(), icon, icon_r, theme::sidebar_text_muted(), 2.0);
        ui.painter().text(
            Pos2::new(inner.left() + 44.0, inner.center().y),
            Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(15.0),
            theme::sidebar_text_muted(),
        );
        if resp.clicked() {
            app.store.push_toast(aether_net::ToastKind::Info, format!("{label} isn't part of this build"));
        }
    }

    ui.add_space(8.0);
    let div_y = ui.cursor().min.y;
    theme::hdivider(ui.painter(), div_y, 8.0, W - 8.0, theme::DIVIDER());
    ui.add_space(12.0);
    ui.painter().text(
        Pos2::new(ui.min_rect().left() + 16.0, ui.cursor().min.y + 8.0),
        Align2::LEFT_CENTER,
        "Direct Messages",
        egui::FontId::proportional(12.0),
        theme::sidebar_text_muted(),
    );
    let plus_rect = Rect::from_center_size(
        Pos2::new(ui.min_rect().left() + W - 24.0, ui.cursor().min.y + 8.0),
        Vec2::splat(20.0),
    );
    let plus_resp = ui.interact(plus_rect, Id::new("dm-create-group"), Sense::click());
    let plus_resp = plus_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if plus_resp.hovered() {
        theme::round_rect(ui.painter(), plus_rect, 4.0, theme::sidebar_hover_bg());
    }
    draw(ui.painter(), Icon::Plus, plus_rect.shrink(5.0), theme::sidebar_text_muted(), 1.8);
    if plus_resp.clicked() {
        app.store.push_toast(
            aether_net::ToastKind::Info,
            "Creating group DMs isn't available in this build",
        );
    }
    ui.add_space(30.0);

    let dms = app.store.dm_list();
    for dm in dms {
        let active = app.store.selected_channel == Some(dm.id);
        let first = dm.recipients.first().cloned();
        let is_group = dm.is_group_dm();
        let me_id = app.store.me.as_ref().map(|m| m.id);
        let subtitle: Option<String> = if is_group {
            let n = dm.dm_member_count(me_id);
            Some(format!("{n} Member{}", if n == 1 { "" } else { "s" }))
        } else {
            first
                .as_ref()
                .and_then(|u| app.store.activity_of(u.id))
                .filter(|s| !s.trim().is_empty())
        };
        let row_h = if subtitle.is_some() { 48.0 } else { 42.0 };
        let (inner, resp) = theme::clickable_row(ui, row_h, 8.0, active, theme::CHANNEL_HOVER(), theme::CHANNEL_ACTIVE());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let av = Rect::from_min_size(Pos2::new(inner.left() + 4.0, inner.center().y - 16.0), Vec2::splat(32.0));
        // The presence-indicator cutout is painted as an opaque disc, so the
        // translucent active/hover overlays must be composited over the sidebar
        // background first (otherwise the cutout brightens/darkens wrongly as
        // soon as the row is hovered or selected).
        let row_bg = if active {
            theme::over(theme::CHANNEL_ACTIVE(), theme::CHANNEL_BG())
        } else if resp.hovered() {
            theme::over(theme::CHANNEL_HOVER(), theme::CHANNEL_BG())
        } else {
            theme::CHANNEL_BG()
        };
        if is_group {
            // Official group DM icon: custom icon / default tile when fewer
            // than two recipients or a custom icon is set, otherwise the
            // diagonal facepile of the first two recipients' PFPs. Presence
            // dot = online when any recipient is online.
            let group_status = dm
                .recipients
                .iter()
                .any(|u| app.store.status_of(u.id) == aether_models::PresenceStatus::Online)
                .then_some(StatusIcon::Online);
            group_avatar(ui.painter(), av, &app.textures, &dm, row_bg, group_status);
        } else if let Some(user) = first.as_ref() {
            avatar(
                ui.painter(),
                av,
                &app.textures,
                user,
                Some(app.store.indicator_of(user.id)),
                row_bg,
            );
        } else {
            ui.painter().circle_filled(av.center(), av.width() / 2.0, theme::BLURPLE);
            ui.painter().text(
                av.center(),
                Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(18.0),
                Color32::WHITE,
            );
        }
        let text_left = inner.left() + 46.0;
        let max_w = (inner.right() - 10.0 - text_left).max(40.0);
        // DM names are always plain bright white, like the official client.
        let name_color = theme::sidebar_text_bright();
        let display = dm.display_name();
        let name_styles = if is_group {
            None
        } else {
            first
                .as_ref()
                .and_then(|u| u.display_name_styles.as_ref())
        };
        if let Some(sub) = subtitle {
            // Two-line DM row like Discord: name above, activity / group
            // member count (or custom status) below.
            crate::display_name::paint_name(
                ui.painter(),
                Pos2::new(text_left, inner.center().y - 8.5),
                Align2::LEFT_CENTER,
                &display,
                name_styles,
                14.5,
                name_color,
                Some(max_w),
            );
            theme::text_fit(
                ui.painter(),
                Pos2::new(text_left, inner.center().y + 8.5),
                Align2::LEFT_CENTER,
                &sub,
                11.5,
                if active { theme::sidebar_text_muted() } else { theme::sidebar_text_faint() },
                max_w,
            );
        } else {
            crate::display_name::paint_name(
                ui.painter(),
                Pos2::new(text_left, inner.center().y),
                Align2::LEFT_CENTER,
                &display,
                name_styles,
                14.5,
                name_color,
                Some(max_w),
            );
        }
        if resp.clicked() {
            app.select_channel(dm.id);
        }
    }
}
