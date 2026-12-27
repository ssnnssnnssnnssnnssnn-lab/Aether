//! Floating profile popout card + emoji picker popup.

use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::store::Popout;
use crate::textures::avatar;
use crate::theme;

use super::{profile_blocks, profile_info};

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    let popout = app.store.popout.clone();
    match popout {
        Some(Popout::Profile { user_id, at }) => profile(app, ctx, user_id, at),
        Some(Popout::EmojiPicker { at, react_to }) => emoji_picker(app, ctx, at, react_to),
        Some(Popout::StickerPicker { at }) => sticker_picker(app, ctx, at),
        Some(Popout::GifPicker { at }) => gif_picker(app, ctx, at),
        Some(Popout::StatusPicker { at }) => status_picker(app, ctx, at),
        Some(Popout::AccountPanel { anchor, status_open }) => {
            account_panel(app, ctx, anchor, status_open)
        }
        Some(Popout::AudioMenu { input, anchor }) => audio_menu(app, ctx, input, anchor),
        Some(Popout::MessageMenu {
            channel_id,
            message_id,
            at,
        }) => message_menu(app, ctx, channel_id, message_id, at),
        Some(Popout::AttachMenu { at }) => attach_menu(app, ctx, at),
        None => {}
    }
}

fn status_items() -> [(aether_models::PresenceStatus, Option<&'static str>); 4] {
    use aether_models::PresenceStatus;
    [
        (PresenceStatus::Online, None),
        (PresenceStatus::Idle, None),
        (
            PresenceStatus::Dnd,
            Some("You will not receive any desktop notifications."),
        ),
        (
            PresenceStatus::Invisible,
            Some("You will appear offline to everyone."),
        ),
    ]
}

const STATUS_MENU_PAD: f32 = 8.0;
const STATUS_ROW_H: f32 = 32.0;
const STATUS_ROW_DESC_H: f32 = 50.0;

/// Height of the four-row status menu panel (official status-item grid:
/// 32px simple rows, 50px rows with a description).
fn status_menu_height() -> f32 {
    let mut h = STATUS_MENU_PAD * 2.0;
    for (_, sub) in status_items() {
        h += if sub.is_some() { STATUS_ROW_DESC_H } else { STATUS_ROW_H };
    }
    h
}

/// Paint the official-style status list inside `panel` and return a status if
/// one was clicked. Rows: 20px status icon column + 1fr label column,
/// 14px/medium label, 12px/16px description, 8px radius hover fill.
fn status_menu_draw(
    ui: &mut egui::Ui,
    panel: Rect,
    id: Id,
    panel_bg: Color32,
    hover_bg: Color32,
) -> Option<aether_models::PresenceStatus> {
    use crate::textures::{status_glyph, StatusIcon};
    let default_fg = theme::c(0xc5c6ca);
    let mut picked = None;
    let mut y = panel.top() + STATUS_MENU_PAD;
    for (idx, (status, sub)) in status_items().iter().enumerate() {
        let rh = if sub.is_some() { STATUS_ROW_DESC_H } else { STATUS_ROW_H };
        let row = Rect::from_min_size(
            Pos2::new(panel.left() + STATUS_MENU_PAD, y),
            Vec2::new(panel.width() - STATUS_MENU_PAD * 2.0, rh),
        );
        y += rh;
        let resp = ui
            .interact(row, id.with(idx), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let hovered = resp.hovered();
        let row_bg = if hovered {
            theme::round_rect(ui.painter(), row, 8.0, hover_bg);
            // The status glyph's mask cut-outs are painted in the row colour,
            // so translucent hover fills must be composited over the menu
            // surface first (otherwise the cut-out disappears on hover and the
            // status circle looks solidly filled with its status colour).
            theme::over(hover_bg, panel_bg)
        } else {
            panel_bg
        };
        let fg = if hovered { theme::palette().interactive_text_hover } else { default_fg };
        let icon = StatusIcon::from_status(*status);
        let status_cy = if sub.is_some() {
            row.top() + 6.0 + 10.0
        } else {
            row.center().y
        };
        let icon_rect = Rect::from_center_size(
            Pos2::new(row.left() + 8.0 + 10.0, status_cy),
            Vec2::splat(12.0),
        );
        status_glyph(ui.painter(), icon_rect, icon, icon.color(), row_bg);
        ui.painter().text(
            Pos2::new(row.left() + 8.0 + 20.0, status_cy),
            Align2::LEFT_CENTER,
            status.label(),
            FontId::proportional(14.0),
            fg,
        );
        if let Some(desc) = sub {
            ui.painter().text(
                Pos2::new(row.left() + 8.0 + 20.0, row.top() + 6.0 + 20.0 + 9.0),
                Align2::LEFT_CENTER,
                desc,
                FontId::proportional(12.0),
                fg,
            );
        }
        if resp.clicked() {
            picked = Some(*status);
        }
    }
    picked
}

pub const MESSAGE_MENU_WIDTH: f32 = 220.0;
const MSG_MENU_PAD: f32 = 8.0;
const MSG_MENU_ROW_H: f32 = 32.0;
const MSG_MENU_SEP_H: f32 = 17.0;
const MSG_MENU_QUICK_H: f32 = 40.0;

#[derive(Clone, Copy)]
enum MsgMenuAction {
    AddReaction,
    Edit,
    Reply,
    Thread,
    CopyText,
    Pin(bool),
    MarkUnread,
    CopyLink,
    Delete,
}

enum MsgMenuEntry {
    QuickRow(Vec<&'static str>),
    Separator,
    Item {
        action: MsgMenuAction,
        icon: Icon,
        label: &'static str,
        danger: bool,
    },
}

/// Official message "More" dropdown: the three-dot button in the hover bar
/// opens the full message context menu (`navId: "message-actions"` in build
/// 698700, module 194085 -> module 340579). Order mirrors the official menu
/// groups: quick reaction emoji row, reaction/edit/reply/thread actions,
/// clipboard/pin/unread/link actions, and Delete in the danger group.
/// Composer "+" menu (official `ChannelAttachButton` action list): Upload a
/// File and Create Poll (with the official PollsIcon).
fn attach_menu(app: &mut AetherApp, ctx: &egui::Context, at: Pos2) {
    let entries: [(&str, Icon, bool); 2] = [
        ("Upload a File", Icon::Named("file_up"), false),
        ("Create Poll", Icon::Poll, true),
    ];
    let w = 240.0;
    let pad = 8.0;
    let row_h = 32.0;
    let h = pad * 2.0 + row_h * entries.len() as f32;
    let pos = clamp_to_screen(ctx, at, w, h);
    let panel = Rect::from_min_size(pos, Vec2::new(w, h));
    let default_fg = theme::c(0xc5c6ca);
    egui::Area::new(Id::new("attach-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            if click_away(ctx, ui, panel) {
                app.store.popout = None;
            }
            super::user_panel::draw_menu_panel(ui.painter(), panel);
            let mut y = panel.top() + pad;
            for (idx, (label, icon, _is_poll)) in entries.iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(panel.left() + pad, y),
                    Vec2::new(panel.width() - pad * 2.0, row_h),
                );
                y += row_h;
                let resp = ui
                    .interact(row, Id::new("attach-menu-item").with(idx), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.hovered() {
                    theme::round_rect(ui.painter(), row, 4.0, theme::rgba(0x97979f, 31));
                }
                draw(
                    ui.painter(),
                    *icon,
                    Rect::from_center_size(
                        Pos2::new(row.left() + 18.0, row.center().y),
                        Vec2::splat(18.0),
                    ),
                    if resp.hovered() { theme::palette().interactive_text_hover } else { default_fg },
                    1.6,
                );
                ui.painter().text(
                    Pos2::new(row.left() + 38.0, row.center().y),
                    Align2::LEFT_CENTER,
                    *label,
                    FontId::proportional(14.0),
                    if resp.hovered() { theme::palette().interactive_text_hover } else { default_fg },
                );
                if resp.clicked() {
                    if *label == "Create Poll" {
                        if let Some(cid) = app.store.selected_channel {
                            super::poll::open_composer(app, cid);
                        } else {
                            app.store.popout = None;
                        }
                    } else {
                        // Official "Upload a File": close the menu and open the
                        // native multi-select picker (the dialog blocks while
                        // the user chooses files, so the menu must close first).
                        app.store.popout = None;
                        app.pick_uploads();
                    }
                }
            }
        });
}

fn message_menu(
    app: &mut AetherApp,
    ctx: &egui::Context,
    channel_id: u64,
    message_id: u64,
    at: Pos2,
) {
    let Some(m) = app.store.find_message(channel_id, message_id) else {
        app.store.popout = None;
        return;
    };
    let can_edit = app.store.can_edit_message(&m);
    let can_delete = app.store.can_delete_message(&m);
    let can_thread = app.store.can_start_thread_from(&m);

    let mut entries: Vec<MsgMenuEntry> = Vec::new();
    let quick: Vec<&'static str> = ["100", "laughing", "sparkling_heart"]
        .iter()
        .filter_map(|name| crate::assets::shortcode_to_unicode(name))
        .collect();
    if !quick.is_empty() {
        entries.push(MsgMenuEntry::QuickRow(quick));
        entries.push(MsgMenuEntry::Separator);
    }
    entries.push(MsgMenuEntry::Item {
        action: MsgMenuAction::AddReaction,
        icon: Icon::Emoji,
        label: "Add Reaction",
        danger: false,
    });
    if can_edit {
        entries.push(MsgMenuEntry::Item {
            action: MsgMenuAction::Edit,
            icon: Icon::Pencil,
            label: "Edit Message",
            danger: false,
        });
    }
    entries.push(MsgMenuEntry::Item {
        action: MsgMenuAction::Reply,
        icon: Icon::Reply,
        label: "Reply",
        danger: false,
    });
    if can_thread {
        entries.push(MsgMenuEntry::Item {
            action: MsgMenuAction::Thread,
            icon: Icon::Threads,
            label: "Create Thread",
            danger: false,
        });
    }
    entries.push(MsgMenuEntry::Separator);
    if !m.content.trim().is_empty() {
        entries.push(MsgMenuEntry::Item {
            action: MsgMenuAction::CopyText,
            icon: Icon::Copy,
            label: "Copy Text",
            danger: false,
        });
    }
    entries.push(MsgMenuEntry::Item {
        action: MsgMenuAction::Pin(!m.pinned),
        icon: Icon::Pin,
        label: if m.pinned { "Unpin Message" } else { "Pin Message" },
        danger: false,
    });
    entries.push(MsgMenuEntry::Item {
        action: MsgMenuAction::MarkUnread,
        icon: Icon::MarkUnread,
        label: "Mark Unread",
        danger: false,
    });
    entries.push(MsgMenuEntry::Item {
        action: MsgMenuAction::CopyLink,
        icon: Icon::Link,
        label: "Copy Message Link",
        danger: false,
    });
    if can_delete {
        entries.push(MsgMenuEntry::Separator);
        entries.push(MsgMenuEntry::Item {
            action: MsgMenuAction::Delete,
            icon: Icon::Trash,
            label: "Delete",
            danger: true,
        });
    }

    let h = MSG_MENU_PAD * 2.0
        + entries
            .iter()
            .map(|e| match e {
                MsgMenuEntry::QuickRow(_) => MSG_MENU_QUICK_H,
                MsgMenuEntry::Separator => MSG_MENU_SEP_H,
                MsgMenuEntry::Item { .. } => MSG_MENU_ROW_H,
            })
            .sum::<f32>();
    let pos = clamp_to_screen(ctx, at, MESSAGE_MENU_WIDTH, h);
    let panel = Rect::from_min_size(pos, Vec2::new(MESSAGE_MENU_WIDTH, h));
    let default_fg = theme::c(0xc5c6ca);
    let danger_fg = theme::c(0xffa09b);

    egui::Area::new(Id::new("message-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            if click_away(ctx, ui, panel) {
                app.store.popout = None;
            }
            super::user_panel::draw_menu_panel(ui.painter(), panel);
            let mut y = panel.top() + MSG_MENU_PAD;
            for (idx, entry) in entries.iter().enumerate() {
                match entry {
                    MsgMenuEntry::Separator => {
                        ui.painter().line_segment(
                            [
                                Pos2::new(panel.left() + MSG_MENU_PAD, y + 8.0),
                                Pos2::new(panel.right() - MSG_MENU_PAD, y + 8.0),
                            ],
                            egui::Stroke::new(1.0_f32, theme::rgba(0x97979f, 20)),
                        );
                        y += MSG_MENU_SEP_H;
                    }
                    MsgMenuEntry::QuickRow(emojis) => {
                        let row = Rect::from_min_size(
                            Pos2::new(panel.left() + MSG_MENU_PAD, y),
                            Vec2::new(panel.width() - MSG_MENU_PAD * 2.0, MSG_MENU_QUICK_H),
                        );
                        let cell_w = row.width() / emojis.len().max(1) as f32;
                        for (i, emoji) in emojis.iter().enumerate() {
                            let br = Rect::from_min_size(
                                Pos2::new(row.left() + i as f32 * cell_w + 4.0, row.top() + 4.0),
                                Vec2::new(cell_w - 8.0, MSG_MENU_QUICK_H - 8.0),
                            );
                            let resp = ui
                                .interact(
                                    br,
                                    Id::new("msg-menu-quick").with(idx).with(i),
                                    Sense::click(),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if resp.hovered() {
                                theme::round_rect(ui.painter(), br, 8.0, theme::rgba(0x97979f, 31));
                            }
                            let mut drawn = false;
                            if let Some(e) = crate::assets::emoji_for_unicode(emoji) {
                                let url = crate::assets::emoji_url(&e.file);
                                app.textures.request(&url);
                                if let Some(tex) = app.textures.get(&url) {
                                    let r = Rect::from_center_size(
                                        br.center(),
                                        Vec2::splat(22.0),
                                    );
                                    ui.painter().image(
                                        tex.id(),
                                        r,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                    drawn = true;
                                }
                            }
                            if !drawn {
                                ui.painter().text(
                                    br.center(),
                                    Align2::CENTER_CENTER,
                                    emoji,
                                    FontId::proportional(18.0),
                                    default_fg,
                                );
                            }
                            let resp = resp.on_hover_text(format!("React with {emoji}"));
                            if resp.clicked() {
                                app.toggle_reaction(channel_id, message_id, emoji);
                                app.store.popout = None;
                            }
                        }
                        y += MSG_MENU_QUICK_H;
                    }
                    MsgMenuEntry::Item {
                        action,
                        icon,
                        label,
                        danger,
                    } => {
                        let row = Rect::from_min_size(
                            Pos2::new(panel.left() + MSG_MENU_PAD, y),
                            Vec2::new(panel.width() - MSG_MENU_PAD * 2.0, MSG_MENU_ROW_H),
                        );
                        let fg = if *danger { danger_fg } else { default_fg };
                        let resp = super::user_panel::menu_row(
                            ui,
                            Id::new("msg-menu-item").with(idx),
                            row,
                            *icon,
                            label,
                            fg,
                        );
                        if resp.clicked() {
                            match *action {
                                MsgMenuAction::AddReaction => {
                                    app.store.popout = Some(Popout::EmojiPicker {
                                        at: Pos2::new(
                                            (panel.left() - 424.0).max(12.0),
                                            (panel.top() + 8.0).min(400.0),
                                        ),
                                        react_to: Some(message_id),
                                    });
                                    ui.ctx()
                                        .request_repaint();
                                    return;
                                }
                                MsgMenuAction::Edit => {
                                    app.start_edit_message(channel_id, message_id);
                                }
                                MsgMenuAction::Reply => {
                                    app.store.draft_replies.insert(channel_id, message_id);
                                    app.store.popout = None;
                                }
                                MsgMenuAction::Thread => {
                                    app.store.popout = None;
                                    app.open_new_thread(channel_id, Some(message_id));
                                }
                                MsgMenuAction::CopyText => {
                                    ui.ctx().copy_text(m.content.clone());
                                    app.store
                                        .push_toast(aether_net::ToastKind::Info, "Copied text");
                                    app.store.popout = None;
                                }
                                MsgMenuAction::Pin(pinned) => {
                                    app.toggle_pin_message(channel_id, message_id, pinned);
                                }
                                MsgMenuAction::MarkUnread => {
                                    app.mark_message_unread(channel_id, message_id);
                                }
                                MsgMenuAction::CopyLink => {
                                    ui.ctx().copy_text(app.store.message_link(&m));
                                    app.store.push_toast(
                                        aether_net::ToastKind::Info,
                                        "Message link copied",
                                    );
                                    app.store.popout = None;
                                }
                                MsgMenuAction::Delete => {
                                    app.request_delete_message(channel_id, message_id);
                                }
                            }
                            app.store.popout = None;
                        }
                        y += MSG_MENU_ROW_H;
                    }
                }
            }
        });
}

/// Account status menu opened from the legacy/debug status state: Online /
/// Idle / Do Not Disturb / Invisible with the official row metrics. Selecting
/// one updates the local status and sends gateway op 3.
fn status_picker(app: &mut AetherApp, ctx: &egui::Context, at: Pos2) {
    let w = 300.0;
    let h = status_menu_height();
    let at = clamp_to_screen(ctx, at, w, h);
    let bg = theme::sidebar_secondary_bg();
    let hover_bg = theme::rgba(0x97979f, 31);
    egui::Area::new(Id::new("status-picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            let panel = Rect::from_min_size(at, Vec2::new(w, h));
            if click_away(ctx, ui, panel) {
                app.store.popout = None;
            }
            super::user_panel::draw_menu_panel(ui.painter(), panel);
            if let Some(status) = status_menu_draw(ui, panel, Id::new("status-item"), bg, hover_bg) {
                app.set_status(status);
                app.store.popout = None;
            }
        });
}

fn profile(app: &mut AetherApp, ctx: &egui::Context, user_id: u64, at: Pos2) {
    let selected_guild = app.store.selected_guild;
    // Fetch the full profile (bio, pronouns, banner, mutuals, connections)
    // the first time a popout is opened for this user.
    app.ensure_profile(user_id, selected_guild);
    let Some(resolved) = profile_info::resolve(&app.store, user_id) else {
        app.store.popout = None;
        return;
    };

    // Server-only sections (server join date + roles) appear only when the
    // user is a member of the guild we're viewing; DM/Home popouts show the
    // account creation date instead and no roles.
    let server_member = selected_guild.and_then(|gid| {
        let guild = app.store.guilds.get(&gid)?;
        let member = app
            .store
            .members
            .get(&gid)?
            .iter()
            .find(|m| m.user_id() == user_id)?;
        Some((guild, member))
    });
    let server_join = server_member.and_then(|(_, m)| {
        m.joined_at
            .as_deref()
            .and_then(profile_info::format_date)
    });
    let mut member_roles: Vec<(i32, String, Option<u32>)> = Vec::new();
    if let Some((guild, member)) = server_member {
        for r in &guild.roles {
            if r.name != "@everyone" && member.roles.contains(&r.id) {
                member_roles.push((r.position, r.name.clone(), r.color));
            }
        }
        member_roles.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        member_roles.truncate(4);
    }
    let roles: Vec<(String, Option<u32>)> = member_roles
        .into_iter()
        .map(|(_, name, color)| (name, color))
        .collect();

    let w = 300.0;
    let inner_w = w - 32.0;
    let blocks = profile_info::extras_blocks(
        ctx,
        &app.store,
        &resolved,
        inner_w,
        server_join.clone(),
        roles,
        true,
        false,
        true,
    );
    let blocks_h = profile_blocks::total_height(&blocks);

    // Layout offsets relative to the card top.
    let top_off = 118.0;
    let divider_off = top_off + 46.0 + if resolved.pronouns.is_some() { 18.0 } else { 0.0 };
    let status_off = divider_off + 12.0;
    let blocks_off = status_off + 24.0;
    let h = blocks_off + blocks_h + 12.0;
    let pos = clamp_to_screen(ctx, at, w, h);

    egui::Area::new(Id::new("profile-popout"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            // click-away shield covering the whole window
            let card = Rect::from_min_size(pos, Vec2::new(w, h));
            if click_away(ctx, ui, card) {
                app.store.popout = None;
            }
            let themed = resolved.theme_colors.is_some();
            let card_bg = if let Some(colors) = resolved.theme_colors {
                theme::paint_profile_theme(ui.painter(), card, 8.0, colors, 100.0);
                theme::mix(theme::c(colors[0]), Color32::BLACK, 0.6)
            } else {
                theme::round_rect(ui.painter(), card, 8.0, theme::c(0x232428));
                theme::c(0x232428)
            };
            let text_bright = if themed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 245)
            } else {
                theme::TEXT_BRIGHT()
            };
            let text_muted = if themed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 194)
            } else {
                theme::TEXT_MUTED()
            };
            let text_normal = if themed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 230)
            } else {
                theme::TEXT_NORMAL()
            };
            let divider_col = if themed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 45)
            } else {
                theme::DIVIDER()
            };

            // banner: fetched banner image, else the user's accent color
            let banner = Rect::from_min_size(card.min, Vec2::new(w, 60.0));
            let accent = resolved.accent_color;
            let accent_col = Color32::from_rgb(
                ((accent >> 16) & 0xff) as u8,
                ((accent >> 8) & 0xff) as u8,
                (accent & 0xff) as u8,
            );
            if !themed {
                theme::round_rect(ui.painter(), banner, 8.0, accent_col);
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        Pos2::new(banner.left(), banner.bottom() - 8.0),
                        Pos2::new(banner.right(), banner.bottom()),
                    ),
                    0.0,
                    accent_col,
                );
            }
            if let Some(url) = &resolved.banner_url {
                app.textures.request(url);
                if let Some(tex) = app.textures.get(url) {
                    ui.painter().image(
                        tex.id(),
                        banner,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }

            // avatar
            let av = Rect::from_min_size(
                Pos2::new(card.left() + 16.0, banner.bottom() - 28.0),
                Vec2::splat(80.0),
            );
            ui.painter().circle_filled(av.center(), 43.0, card_bg);
            // Profile card status cutout is always black, never the profile theme colour.
            avatar(
                ui.painter(),
                av,
                &app.textures,
                &resolved.user,
                Some(app.store.indicator_of(resolved.user.id)),
                Color32::BLACK,
            );

            // name + tag (+ pronouns)
            let top = card.top() + top_off;
            crate::display_name::paint_name(
                ui.painter(),
                Pos2::new(card.left() + 16.0, top),
                Align2::LEFT_TOP,
                resolved.user.display_name(),
                resolved.user.display_name_styles.as_ref(),
                19.0,
                text_bright,
                Some(inner_w),
            );
            ui.painter().text(
                Pos2::new(card.left() + 16.0, top + 24.0),
                Align2::LEFT_TOP,
                resolved.user.tag(),
                FontId::proportional(12.5),
                text_muted,
            );
            if let Some(pronouns) = &resolved.pronouns {
                theme::text_fit(
                    ui.painter(),
                    Pos2::new(card.left() + 16.0, top + 42.0 + 7.0),
                    Align2::LEFT_CENTER,
                    pronouns,
                    12.0,
                    text_muted,
                    inner_w,
                );
            }

            // divider + status headline (custom status or plain status label;
            // rich activity details live in the activity card below)
            theme::hdivider(
                ui.painter(),
                card.top() + divider_off,
                card.left() + 12.0,
                card.right() - 12.0,
                divider_col,
            );
            let status_text = app.store.presence_headline(resolved.user.id);
            theme::text_fit(
                ui.painter(),
                Pos2::new(card.left() + 16.0, card.top() + status_off + 4.0),
                Align2::LEFT_TOP,
                &status_text,
                12.5,
                text_normal,
                inner_w,
            );

            // Rich presence / About Me / member since / roles / connections
            profile_blocks::draw(
                app,
                ui,
                card.left() + 16.0,
                card.top() + blocks_off,
                inner_w,
                &blocks,
            );
        });
}

/// Click-away backdrop that keeps the popout open when the click landed
/// inside any of `panels` (e.g. the account popout or its status submenu).
fn click_away_any(ctx: &egui::Context, ui: &mut egui::Ui, panels: &[Rect]) -> bool {
    let shield = ui.allocate_rect(ctx.screen_rect(), Sense::click());
    if !shield.clicked() {
        return false;
    }
    match ctx
        .pointer_interact_pos()
        .or_else(|| shield.interact_pointer_pos())
    {
        Some(p) => !panels.iter().any(|r| r.contains(p)),
        None => true,
    }
}

/// Own-account popout opened from the floating user panel (official
/// `UserProfileAccountPopout` / `AccountPanel`): the profile card for the
/// signed-in user plus the action overlay (Edit Profile, Set Status with its
/// status submenu).
fn account_panel(app: &mut AetherApp, ctx: &egui::Context, anchor: Pos2, status_open: bool) {
    use aether_models::PresenceStatus;

    let Some(me) = app.store.me.clone() else {
        app.store.popout = None;
        return;
    };
    let target_id = me.id;
    app.ensure_profile(target_id, None);
    let Some(resolved) = profile_info::resolve(&app.store, target_id) else {
        app.store.popout = None;
        return;
    };

    let w = 300.0;
    let inner_w = w - 32.0;
    let blocks = profile_info::extras_blocks(
        ctx,
        &app.store,
        &resolved,
        inner_w,
        None,
        Vec::new(),
        true,
        false,
        true,
    );
    let blocks_h = profile_blocks::total_height(&blocks);
    let top_off = 118.0;
    let divider_off = top_off + 46.0 + if resolved.pronouns.is_some() { 18.0 } else { 0.0 };
    let status_off = divider_off + 12.0;
    let blocks_off = status_off + 24.0;
    let content_bottom = blocks_off + blocks_h;

    // Overlay menus: body inset 16px + menu overlay padding 8px => rows inset
    // 24px from the card edge. Rows are 32px; separator slot is 8 + 1 + 8.
    let menus_top = content_bottom + 4.0;
    let rows_left = 24.0;
    let row1_y = menus_top + 8.0;
    let row2_y = row1_y + 32.0 + 17.0;
    let h = row2_y + 32.0 + 8.0 + 12.0;

    let screen = ctx.screen_rect();
    let pos = Pos2::new(
        anchor
            .x
            .clamp(screen.left() + 4.0, (screen.right() - w - 4.0).max(screen.left() + 4.0)),
        (anchor.y - h)
            .clamp(screen.top() + 4.0, (screen.bottom() - h - 4.0).max(screen.top() + 4.0)),
    );
    let card = Rect::from_min_size(pos, Vec2::new(w, h));

    let sub_w = 300.0;
    let sub_h = status_menu_height();
    let mut sub_x = card.right() + 6.0;
    if sub_x + sub_w > screen.right() - 4.0 {
        sub_x = (card.left() - sub_w - 6.0).max(screen.left() + 4.0);
    }
    let sub_y = (card.top() + 8.0)
        .clamp(screen.top() + 4.0, (screen.bottom() - sub_h - 4.0).max(screen.top() + 4.0));
    let sub_rect = Rect::from_min_size(Pos2::new(sub_x, sub_y), Vec2::new(sub_w, sub_h));

    let bg = theme::c(0x232428);
    let hover_row = theme::rgba(0x97979f, 31);
    let menu_text = theme::c(0xc5c6ca);

    egui::Area::new(Id::new("account-popout"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            if status_open {
                if click_away_any(ctx, ui, &[card, sub_rect]) {
                    app.store.popout = None;
                    return;
                }
            } else if click_away_any(ctx, ui, &[card]) {
                app.store.popout = None;
                return;
            }
            let painter = ui.painter().clone();

            // Card surface + border (Nitro profile theme gradient when set).
            let themed = resolved.theme_colors.is_some();
            let card_bg = if let Some(colors) = resolved.theme_colors {
                theme::paint_profile_theme(&painter, card, 8.0, colors, 100.0);
                theme::mix(theme::c(colors[0]), Color32::BLACK, 0.6)
            } else {
                theme::round_rect(&painter, card, 8.0, bg);
                painter.rect_stroke(
                    card,
                    8.0,
                    egui::Stroke::new(1.0_f32, theme::rgba(0x97979f, 20)),
                    egui::StrokeKind::Inside,
                );
                bg
            };
            let text_bright = if themed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 245)
            } else {
                theme::TEXT_BRIGHT()
            };
            let text_muted = if themed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 194)
            } else {
                theme::TEXT_MUTED()
            };
            let text_normal = if themed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 230)
            } else {
                theme::TEXT_NORMAL()
            };
            let divider_col = if themed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 45)
            } else {
                theme::DIVIDER()
            };

            // Banner: fetched banner image, else accent colour.
            let banner = Rect::from_min_size(card.min, Vec2::new(w, 60.0));
            let accent = resolved.accent_color;
            let accent_col = Color32::from_rgb(
                ((accent >> 16) & 0xff) as u8,
                ((accent >> 8) & 0xff) as u8,
                (accent & 0xff) as u8,
            );
            if !themed {
                theme::round_rect(&painter, banner, 8.0, accent_col);
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(banner.left(), banner.bottom() - 8.0),
                        Pos2::new(banner.right(), banner.bottom()),
                    ),
                    0.0,
                    accent_col,
                );
            }
            if let Some(url) = &resolved.banner_url {
                app.textures.request(url);
                if let Some(tex) = app.textures.get(url) {
                    painter.image(tex.id(), banner, uv(), Color32::WHITE);
                }
            }

            // Avatar overlapping the banner.
            let av = Rect::from_min_size(
                Pos2::new(card.left() + 16.0, banner.bottom() - 28.0),
                Vec2::splat(80.0),
            );
            painter.circle_filled(av.center(), 43.0, card_bg);
            // Profile card status cutout is always black, never the profile theme colour.
            avatar(
                &painter,
                av,
                &app.textures,
                &resolved.user,
                Some(app.store.indicator_of(resolved.user.id)),
                Color32::BLACK,
            );

            // Name + username (+ pronouns).
            let top = card.top() + top_off;
            crate::display_name::paint_name(
                &painter,
                Pos2::new(card.left() + 16.0, top),
                Align2::LEFT_TOP,
                resolved.user.display_name(),
                resolved.user.display_name_styles.as_ref(),
                19.0,
                text_bright,
                Some(inner_w),
            );
            painter.text(
                Pos2::new(card.left() + 16.0, top + 24.0),
                Align2::LEFT_TOP,
                resolved.user.tag(),
                FontId::proportional(12.5),
                text_muted,
            );
            if let Some(pronouns) = &resolved.pronouns {
                theme::text_fit(
                    &painter,
                    Pos2::new(card.left() + 16.0, top + 49.0),
                    Align2::LEFT_CENTER,
                    pronouns,
                    12.0,
                    text_muted,
                    inner_w,
                );
            }

            // Divider + status headline + profile blocks.
            theme::hdivider(
                &painter,
                card.top() + divider_off,
                card.left() + 12.0,
                card.right() - 12.0,
                divider_col,
            );
            let status_text = app.store.presence_headline(resolved.user.id);
            theme::text_fit(
                &painter,
                Pos2::new(card.left() + 16.0, card.top() + status_off + 4.0),
                Align2::LEFT_TOP,
                &status_text,
                12.5,
                text_normal,
                inner_w,
            );
            profile_blocks::draw(
                app,
                ui,
                card.left() + 16.0,
                card.top() + blocks_off,
                inner_w,
                &blocks,
            );

            // ── Action overlay rows (Edit Profile / Set Status) ─────────
            let row_w = w - rows_left * 2.0;
            let row1 = Rect::from_min_size(
                Pos2::new(card.left() + rows_left, card.top() + row1_y),
                Vec2::new(row_w, 32.0),
            );
            let row2 = Rect::from_min_size(
                Pos2::new(card.left() + rows_left, card.top() + row2_y),
                Vec2::new(row_w, 32.0),
            );

            let edit_resp = ui
                .interact(row1, Id::new("account-edit-profile"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if edit_resp.hovered() {
                theme::round_rect(&painter, row1, 8.0, hover_row);
            }
            let fg1 = if edit_resp.hovered() { theme::palette().interactive_text_hover } else { menu_text };
            draw(
                &painter,
                Icon::Pencil,
                Rect::from_center_size(
                    Pos2::new(row1.left() + 16.0, row1.center().y),
                    Vec2::splat(16.0),
                ),
                fg1,
                1.7,
            );
            painter.text(
                Pos2::new(row1.left() + 32.0, row1.center().y),
                Align2::LEFT_CENTER,
                "Edit Profile",
                FontId::proportional(14.0),
                fg1,
            );

            // Separator between menu rows (margin 8px 4px).
            let sep_y = row1.bottom() + 8.0;
            theme::hdivider(
                &painter,
                sep_y,
                row1.left() + 4.0,
                row1.right() - 4.0,
                theme::rgba(0x97979f, 31),
            );

            // Set Status row: leading status glyph + chevron for the submenu.
            let status_resp = ui
                .interact(row2, Id::new("account-set-status"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let status_active = status_resp.hovered() || status_open;
            if status_active {
                theme::round_rect(&painter, row2, 8.0, hover_row);
            }
            let fg2 = if status_active { theme::palette().interactive_text_hover } else { menu_text };
            let row_bg = if status_active {
                theme::over(hover_row, card_bg)
            } else {
                card_bg
            };
            let s_icon = crate::textures::StatusIcon::from_status(app.store.my_status);
            crate::textures::status_glyph(
                &painter,
                Rect::from_center_size(
                    Pos2::new(row2.left() + 16.0, row2.center().y),
                    Vec2::splat(16.0),
                ),
                s_icon,
                s_icon.color(),
                row_bg,
            );
            painter.text(
                Pos2::new(row2.left() + 32.0, row2.center().y),
                Align2::LEFT_CENTER,
                "Set Status",
                FontId::proportional(14.0),
                fg2,
            );
            draw(
                &painter,
                Icon::ChevronRight,
                Rect::from_center_size(
                    Pos2::new(row2.right() - 16.0, row2.center().y),
                    Vec2::splat(16.0),
                ),
                fg2,
                1.7,
            );

            // Status submenu (official 300px status picker).
            let mut picked: Option<PresenceStatus> = None;
            if status_open {
                super::user_panel::draw_menu_panel(&painter, sub_rect);
                picked = status_menu_draw(
                    ui,
                    sub_rect,
                    Id::new("account-status-item"),
                    theme::sidebar_secondary_bg(),
                    hover_row,
                );
            }

            if edit_resp.clicked() {
                app.store.popout = None;
                app.store.settings_open = true;
                app.store.settings_tab = "Account".into();
            } else if status_resp.clicked() {
                app.store.popout = Some(Popout::AccountPanel {
                    anchor,
                    status_open: !status_open,
                });
            } else if let Some(st) = picked {
                app.set_status(st);
                app.store.popout = None;
            }
        });
}

/// Compact input/output device menu opened from the mic/headphones chevrons
/// (or right-clicking the corresponding main button): device row with check +
/// "Voice Settings" action, anchored 4px above the split button group.
fn audio_menu(app: &mut AetherApp, ctx: &egui::Context, input: bool, anchor: Pos2) {
    let w = 256.0;
    let h = 120.0;
    let screen = ctx.screen_rect();
    let pos = Pos2::new(
        anchor
            .x
            .clamp(screen.left() + 4.0, (screen.right() - w - 4.0).max(screen.left() + 4.0)),
        (anchor.y - h)
            .clamp(screen.top() + 4.0, (screen.bottom() - h - 4.0).max(screen.top() + 4.0)),
    );
    let panel = Rect::from_min_size(pos, Vec2::new(w, h));
    let default_fg = theme::c(0xc5c6ca);
    let hover_bg = theme::rgba(0x97979f, 31);

    egui::Area::new(Id::new("audio-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            if click_away(ctx, ui, panel) {
                app.store.popout = None;
                return;
            }
            let painter = ui.painter().clone();
            super::user_panel::draw_menu_panel(&painter, panel);

            // Heading.
            painter.text(
                Pos2::new(panel.left() + 12.0, panel.top() + 18.0),
                Align2::LEFT_CENTER,
                if input { "Input Device" } else { "Output Device" },
                FontId::proportional(12.0),
                default_fg,
            );

            // Current device row ("Default").
            let dev_row = Rect::from_min_size(
                Pos2::new(panel.left() + 8.0, panel.top() + 30.0),
                Vec2::new(w - 16.0, 34.0),
            );
            let dev_resp = ui
                .interact(dev_row, Id::new("audio-menu-device"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if dev_resp.hovered() {
                theme::round_rect(&painter, dev_row, 6.0, hover_bg);
            }
            let fg = if dev_resp.hovered() { theme::palette().interactive_text_hover } else { default_fg };
            draw(
                &painter,
                if input { Icon::Mic } else { Icon::Headphones },
                Rect::from_center_size(
                    Pos2::new(dev_row.left() + 18.0, dev_row.center().y),
                    Vec2::splat(16.0),
                ),
                fg,
                1.7,
            );
            painter.text(
                Pos2::new(dev_row.left() + 34.0, dev_row.center().y),
                Align2::LEFT_CENTER,
                "Default",
                FontId::proportional(14.0),
                fg,
            );
            draw(
                &painter,
                Icon::Check,
                Rect::from_center_size(
                    Pos2::new(dev_row.right() - 16.0, dev_row.center().y),
                    Vec2::splat(14.0),
                ),
                fg,
                1.8,
            );

            let sep_y = dev_row.bottom() + 6.0;
            theme::hdivider(
                &painter,
                sep_y,
                panel.left() + 12.0,
                panel.right() - 12.0,
                theme::rgba(0x97979f, 31),
            );

            // Voice Settings action row.
            let set_row = Rect::from_min_size(
                Pos2::new(panel.left() + 8.0, sep_y + 6.0),
                Vec2::new(w - 16.0, 32.0),
            );
            let set_resp = ui
                .interact(set_row, Id::new("audio-menu-settings"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if set_resp.hovered() {
                theme::round_rect(&painter, set_row, 8.0, hover_bg);
            }
            let fg2 = if set_resp.hovered() { theme::palette().interactive_text_hover } else { default_fg };
            draw(
                &painter,
                Icon::Gear,
                Rect::from_center_size(
                    Pos2::new(set_row.left() + 16.0, set_row.center().y),
                    Vec2::splat(16.0),
                ),
                fg2,
                1.7,
            );
            painter.text(
                Pos2::new(set_row.left() + 32.0, set_row.center().y),
                Align2::LEFT_CENTER,
                "Voice Settings",
                FontId::proportional(14.0),
                fg2,
            );

            if dev_resp.clicked() {
                app.store.popout = None;
            } else if set_resp.clicked() {
                app.store.popout = None;
                app.store.settings_open = true;
                app.store.settings_tab = "Voice & Video".into();
            }
        });
}

/// Unit UV rectangle for painting a full texture.
fn uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    ui.painter().text(
        Pos2::new(r.left() + 6.0, r.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.0),
        theme::TEXT_MUTED(),
    );
}

fn apply_emoji(app: &mut AetherApp, unicode: &str, react_to: Option<u64>) {
    if let Some(mid) = react_to {
        // Picker opened from a message toolbar: toggle the reaction on that
        // message instead of composing.
        if let Some(cid) = app.store.selected_channel {
            app.toggle_reaction(cid, mid, unicode);
        }
    } else if let Some(cid) = app.store.selected_channel {
        app.store
            .drafts
            .entry(cid)
            .or_default()
            .push_str(unicode);
    }
    app.store.popout = None;
}

fn emoji_grid(
    app: &mut AetherApp,
    ui: &mut egui::Ui,
    list: &[&'static crate::assets::EmojiEntry],
    react_to: Option<u64>,
) {
    const COLS: usize = 10;
    for chunk in list.chunks(COLS) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
            for e in chunk {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.hovered() {
                    theme::round_rect(ui.painter(), r, 6.0, theme::c(0x393c41));
                }
                let url = crate::assets::emoji_url(&e.file);
                app.textures.request(&url);
                if let Some(tex) = app.textures.get(&url) {
                    ui.painter()
                        .image(tex.id(), r.shrink(5.0), uv(), Color32::WHITE);
                }
                let primary = e.names.first().cloned().unwrap_or_default();
                let resp = resp.on_hover_text(format!(":{primary}:"));
                if resp.clicked() {
                    apply_emoji(app, &e.unicode, react_to);
                }
            }
        });
    }
}

/// Full default emoji picker (all 1940 official emoji, 8 categories, search).
fn emoji_picker(app: &mut AetherApp, ctx: &egui::Context, at: Pos2, react_to: Option<u64>) {
    let w = 424.0;
    let h = 460.0;
    let at = clamp_to_screen(ctx, at, w, h);
    let cats = crate::assets::emoji_categories();
    if cats.is_empty() {
        app.store.popout = None;
        return;
    }
    if app.store.emoji_tab >= cats.len() {
        app.store.emoji_tab = 0;
    }

    egui::Area::new(Id::new("emoji-picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            let panel = Rect::from_min_size(at, Vec2::new(w, h));
            // Only a click outside the panel dismisses the popout; clicking
            // blank space inside it must keep it open.
            if click_away(ctx, ui, panel) {
                app.store.popout = None;
            }
            theme::round_rect(ui.painter(), panel, 8.0, theme::c(0x2b2d31));
            theme::stroke_rect(
                ui.painter(),
                panel,
                8.0,
                egui::Stroke::new(1.0_f32, theme::c(0x1e1f22)),
            );

            // Search field ("Find the perfect emoji").
            let search = Rect::from_min_size(
                Pos2::new(panel.left() + 12.0, panel.top() + 12.0),
                Vec2::new(w - 24.0, 34.0),
            );
            theme::round_rect(ui.painter(), search, 6.0, theme::c(0x1e1f22));
            let edit = Rect::from_min_max(
                Pos2::new(search.left() + 10.0, search.top() + 1.0),
                Pos2::new(search.right() - 10.0, search.bottom() - 1.0),
            );
            ui.put(
                edit,
                egui::TextEdit::singleline(&mut app.store.emoji_query)
                    .hint_text(
                        egui::RichText::new("Find the perfect emoji").color(theme::TEXT_FAINT()),
                    )
                    .frame(false)
                    .font(FontId::proportional(14.0))
                    .margin(Vec2::new(0.0, 7.0)),
            );

            // Category tabs using the official Discord emoji-category icons
            // (Reaction/Nature/Food/GameController/Bicycle/Object/Heart/Flag).
            if app.store.emoji_query.trim().is_empty() {
                let tab_w = 38.0;
                let total = tab_w * cats.len() as f32;
                let mut x = panel.center().x - total / 2.0;
                for (i, cat) in cats.iter().enumerate() {
                    let tab = Rect::from_min_size(
                        Pos2::new(x, panel.top() + 54.0),
                        Vec2::new(tab_w, 30.0),
                    );
                    x += tab_w;
                    let resp = ui.interact(tab, Id::new("emoji-tab").with(i), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let active = i == app.store.emoji_tab;
                    if active || resp.hovered() {
                        theme::round_rect(
                            ui.painter(),
                            tab.shrink2(Vec2::new(4.0, 2.0)),
                            5.0,
                            theme::c(if active { 0x404249 } else { 0x35373c }),
                        );
                    }
                    let icon_name = match cat.id.as_str() {
                        "people" => "reaction",
                        "nature" => "nature",
                        "food" => "food",
                        "activity" => "game_controller",
                        "travel" => "bicycle",
                        "objects" => "object",
                        "symbols" => "heart",
                        "flags" => "flag",
                        _ => "reaction",
                    };
                    crate::official_icons::draw_named(
                        ui.painter(),
                        icon_name,
                        Rect::from_center_size(tab.center(), Vec2::splat(18.0)),
                        if active {
                            Color32::from_rgb(0xf2, 0xf3, 0xf5)
                        } else {
                            Color32::from_gray(155)
                        },
                    );
                    if active {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(tab.left() + 9.0, tab.bottom() - 1.0),
                                Vec2::new(tab.width() - 18.0, 2.0),
                            ),
                            1.0,
                            theme::BLURPLE,
                        );
                    }
                    let resp = resp.on_hover_text(&cat.name);
                    if resp.clicked() {
                        app.store.emoji_tab = i;
                        app.store.emoji_query.clear();
                    }
                }
            }

            let content = Rect::from_min_max(
                Pos2::new(panel.left() + 8.0, panel.top() + 92.0),
                Pos2::new(panel.right() - 8.0, panel.bottom() - 8.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.set_clip_rect(content);
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                egui::ScrollArea::vertical()
                    .id_salt("emoji-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(content.width() - 10.0);
                        let query = app.store.emoji_query.trim().to_string();
                        if query.is_empty() {
                            let cat = &cats[app.store.emoji_tab];
                            section_label(ui, &cat.name);
                            let list: Vec<&'static crate::assets::EmojiEntry> =
                                cat.emojis.iter().collect();
                            emoji_grid(app, ui, &list, react_to);
                        } else {
                            let hits = crate::assets::search_emojis(&query, 240);
                            section_label(
                                ui,
                                if hits.is_empty() {
                                    "No emoji found"
                                } else {
                                    "Search Results"
                                },
                            );
                            emoji_grid(app, ui, &hits, react_to);
                        }
                        ui.add_space(6.0);
                    });
            });
        });
}

/// Default sticker picker: the 14 official packs (361 stickers) bundled from
/// the client, with a pack tab row and a 4-column sticker grid.
fn sticker_picker(app: &mut AetherApp, ctx: &egui::Context, at: Pos2) {
    let w = 424.0;
    let h = 460.0;
    let at = clamp_to_screen(ctx, at, w, h);
    let packs = crate::assets::sticker_packs();
    if packs.is_empty() {
        app.store.popout = None;
        return;
    }
    if app.store.sticker_pack >= packs.len() {
        app.store.sticker_pack = 0;
    }

    egui::Area::new(Id::new("sticker-picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            let panel = Rect::from_min_size(at, Vec2::new(w, h));
            // Only a click outside the panel dismisses the popout; clicking
            // blank space inside it must keep it open.
            if click_away(ctx, ui, panel) {
                app.store.popout = None;
            }
            theme::round_rect(ui.painter(), panel, 8.0, theme::c(0x2b2d31));
            theme::stroke_rect(
                ui.painter(),
                panel,
                8.0,
                egui::Stroke::new(1.0_f32, theme::c(0x1e1f22)),
            );
            ui.painter().text(
                Pos2::new(panel.left() + 16.0, panel.top() + 22.0),
                Align2::LEFT_CENTER,
                "Stickers",
                FontId::proportional(16.0),
                theme::TEXT_BRIGHT(),
            );
            ui.painter().text(
                Pos2::new(panel.right() - 16.0, panel.top() + 22.0),
                Align2::RIGHT_CENTER,
                &packs[app.store.sticker_pack].name,
                FontId::proportional(12.0),
                theme::TEXT_MUTED(),
            );

            // Pack tabs (first sticker of each pack as its icon).
            let tab_w = 28.0;
            let total = tab_w * packs.len() as f32;
            let mut x = panel.center().x - total / 2.0;
            for (i, pack) in packs.iter().enumerate() {
                let tab = Rect::from_min_size(Pos2::new(x, panel.top() + 42.0), Vec2::new(tab_w, 28.0));
                x += tab_w;
                let resp = ui.interact(tab, Id::new("sticker-tab").with(i), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let active = i == app.store.sticker_pack;
                if active || resp.hovered() {
                    theme::round_rect(
                        ui.painter(),
                        tab.shrink2(Vec2::new(3.0, 2.0)),
                        5.0,
                        theme::c(if active { 0x404249 } else { 0x35373c }),
                    );
                }
                if let Some(first) = pack.stickers.first() {
                    let url = crate::assets::sticker_url(&first.id);
                    app.textures.request(&url);
                    if let Some(tex) = app.textures.get(&url) {
                        let tint = if active {
                            Color32::WHITE
                        } else {
                            Color32::from_gray(160)
                        };
                        ui.painter().image(
                            tex.id(),
                            Rect::from_center_size(tab.center(), Vec2::splat(22.0)),
                            uv(),
                            tint,
                        );
                    }
                }
                if active {
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(tab.left() + 6.0, tab.bottom() - 1.0),
                            Vec2::new(tab.width() - 12.0, 2.0),
                        ),
                        1.0,
                        theme::BLURPLE,
                    );
                }
                let resp = resp.on_hover_text(&pack.name);
                if resp.clicked() {
                    app.store.sticker_pack = i;
                }
            }

            let content = Rect::from_min_max(
                Pos2::new(panel.left() + 8.0, panel.top() + 82.0),
                Pos2::new(panel.right() - 8.0, panel.bottom() - 8.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.set_clip_rect(content);
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                egui::ScrollArea::vertical()
                    .id_salt("sticker-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(content.width() - 10.0);
                        section_label(ui, &packs[app.store.sticker_pack].description);
                        let pack = &packs[app.store.sticker_pack];
                        const COLS: usize = 4;
                        for chunk in pack.stickers.chunks(COLS) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                                for sticker in chunk {
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::splat(98.0), Sense::click());
                                    let resp =
                                        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if resp.hovered() {
                                        theme::round_rect(
                                            ui.painter(),
                                            r,
                                            6.0,
                                            theme::c(0x393c41),
                                        );
                                    }
                                    // Animate only the cells inside the visible
                                    // scroll viewport so a pack doesn't decode
                                    // every sticker's frame sequence at once.
                                    let url = crate::assets::sticker_url(&sticker.id);
                                    if ui.clip_rect().intersects(r) {
                                        if let Some(tex) =
                                            app.textures.get_animated(ui.ctx(), &url)
                                        {
                                            ui.painter().image(
                                                tex.id(),
                                                r.shrink(6.0),
                                                uv(),
                                                Color32::WHITE,
                                            );
                                        }
                                    }
                                    let resp = resp.on_hover_text(format!(
                                        "{}\n{}",
                                        sticker.name, sticker.description
                                    ));
                                    if resp.clicked() {
                                        if let Some(cid) = app.store.selected_channel {
                                            app.send_sticker(cid, &sticker.id);
                                        }
                                        app.store.popout = None;
                                    }
                                }
                            });
                        }
                        ui.add_space(6.0);
                    });
            });
        });
}


/// GIF picker popout: search field in the header, then a two-column masonry
/// of animated GIF tiles (official picker layout: search/heading header above
/// a masonry grid of aspect-ratio tiles separated by a 12px gutter). Clicking
/// a tile sends its Klipy page `url` as the message content, exactly like the
/// official client, and reports `/gifs/select`.
fn gif_picker(app: &mut AetherApp, ctx: &egui::Context, at: Pos2) {
    let w = 424.0;
    let h = 460.0;
    let at = clamp_to_screen(ctx, at, w, h);
    let mut close = false;

    egui::Area::new(Id::new("gif-picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            let panel = Rect::from_min_size(at, Vec2::new(w, h));
            if click_away(ctx, ui, panel) {
                close = true;
            }
            theme::round_rect(ui.painter(), panel, 8.0, theme::c(0x2b2d31));
            theme::stroke_rect(
                ui.painter(),
                panel,
                8.0,
                egui::Stroke::new(1.0_f32, theme::c(0x1e1f22)),
            );

            // ── Header: search field ────────────────────────────────────
            let search = Rect::from_min_size(
                Pos2::new(panel.left() + 12.0, panel.top() + 12.0),
                Vec2::new(w - 24.0, 34.0),
            );
            theme::round_rect(ui.painter(), search, 6.0, theme::c(0x1e1f22));
            draw(
                ui.painter(),
                Icon::Search,
                Rect::from_center_size(
                    Pos2::new(search.left() + 18.0, search.center().y),
                    Vec2::splat(15.0),
                ),
                theme::TEXT_FAINT(),
                1.6,
            );
            let edit = Rect::from_min_max(
                Pos2::new(search.left() + 34.0, search.top() + 1.0),
                Pos2::new(search.right() - 34.0, search.bottom() - 1.0),
            );
            let resp = ui.put(
                edit,
                egui::TextEdit::singleline(&mut app.store.gif_query)
                    .id(Id::new("gif-search-input"))
                    .hint_text(egui::RichText::new("Search GIFs").color(theme::TEXT_FAINT()))
                    .frame(false)
                    .font(FontId::proportional(14.0))
                    .margin(Vec2::new(0.0, 7.0)),
            );
            let _ = resp;
            if !app.store.gif_query.is_empty() {
                let clear_r = Rect::from_center_size(
                    Pos2::new(search.right() - 18.0, search.center().y),
                    Vec2::splat(22.0),
                );
                let cresp = ui
                    .interact(clear_r, Id::new("gif-search-clear"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if cresp.hovered() {
                    theme::round_rect(ui.painter(), clear_r, 4.0, theme::c(0x35373c));
                }
                draw(
                    ui.painter(),
                    Icon::Close,
                    clear_r.shrink(6.0),
                    theme::TEXT_MUTED(),
                    1.8,
                );
                if cresp.clicked() {
                    app.store.gif_query.clear();
                }
            }

            // ── Content: masonry / states ───────────────────────────────
            let content = Rect::from_min_max(
                Pos2::new(panel.left() + 8.0, panel.top() + 56.0),
                Pos2::new(panel.right() - 8.0, panel.bottom() - 24.0),
            );
            let query = app.store.gif_query.trim().to_string();
            let searching = !query.is_empty();
            let mut retry = false;
            let mut chosen: Option<aether_net::events::GifItem> = None;

            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.set_clip_rect(content);
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                egui::ScrollArea::vertical()
                    .id_salt("gif-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let inner_w = (content.width() - 12.0).max(120.0);
                        ui.set_width(inner_w);

                        let loading = if searching {
                            app.store.gif_search_loading
                                && app.store.gif_results.is_empty()
                        } else {
                            app.store.gif_trending_loading && app.store.gif_trending.is_empty()
                        };
                        let error = if searching {
                            app.store.gif_search_error.clone()
                        } else {
                            app.store.gif_trending_error.clone()
                        };
                        let items: Vec<aether_net::events::GifItem> = if searching {
                            if app.store.gif_results_query == query {
                                app.store.gif_results.clone()
                            } else {
                                Vec::new()
                            }
                        } else {
                            app.store.gif_trending.clone()
                        };

                        if let Some(err) = error {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(inner_w, 300.0), Sense::hover());
                            ui.painter().text(
                                Pos2::new(r.center().x, r.top() + 120.0),
                                Align2::CENTER_CENTER,
                                "Couldn't load GIFs",
                                FontId::proportional(15.0),
                                theme::TEXT_BRIGHT(),
                            );
                            let detail: String = err.lines().next().unwrap_or("").chars().take(72).collect();
                            ui.painter().text(
                                Pos2::new(r.center().x, r.top() + 146.0),
                                Align2::CENTER_CENTER,
                                detail,
                                FontId::proportional(12.0),
                                theme::TEXT_MUTED(),
                            );
                            let btn = Rect::from_center_size(
                                Pos2::new(r.center().x, r.top() + 186.0),
                                Vec2::new(92.0, 32.0),
                            );
                            if theme::button(ui, btn, "Try Again", theme::c(0x4e5058), theme::TEXT_BRIGHT(), 6.0, 13.5) {
                                retry = true;
                            }
                        } else if loading || (searching && app.store.gif_results_query != query && items.is_empty()) {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(inner_w, 300.0), Sense::hover());
                            ui.painter().text(
                                Pos2::new(r.center().x, r.top() + 140.0),
                                Align2::CENTER_CENTER,
                                "Loading GIFs…",
                                FontId::proportional(14.0),
                                theme::TEXT_MUTED(),
                            );
                        } else if items.is_empty() {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(inner_w, 300.0), Sense::hover());
                            ui.painter().text(
                                Pos2::new(r.center().x, r.top() + 140.0),
                                Align2::CENTER_CENTER,
                                if searching { "No GIFs found" } else { "No trending GIFs right now" },
                                FontId::proportional(14.0),
                                theme::TEXT_MUTED(),
                            );
                        } else {
                            // Two-column masonry, 12px gutter (official
                            // MasonryList `itemGutter: 12`, tiles keep their
                            // source aspect ratio).
                            const GUTTER: f32 = 12.0;
                            let cols = 2usize;
                            let col_w = ((inner_w - GUTTER * (cols as f32 - 1.0)) / cols as f32).max(80.0);
                            let mut col_y = [0.0f32; 2];
                            let mut placed: Vec<(usize, Rect, aether_net::events::GifItem)> = Vec::new();
                            for (i, item) in items.into_iter().enumerate() {
                                let aspect = if item.width > 0 && item.height > 0 {
                                    (item.width as f32 / item.height as f32).clamp(0.55, 1.9)
                                } else {
                                    1.25
                                };
                                let tile_h = (col_w / aspect).clamp(84.0, 280.0);
                                let col = if col_y[0] <= col_y[1] { 0 } else { 1 };
                                let pos = Pos2::new(col as f32 * (col_w + GUTTER), col_y[col]);
                                let rect = Rect::from_min_size(pos, Vec2::new(col_w, tile_h));
                                col_y[col] += tile_h + GUTTER;
                                placed.push((i, rect, item));
                            }
                            let total_h = col_y[0].max(col_y[1]) + 4.0;
                            let (grid_rect, _) = ui.allocate_exact_size(
                                Vec2::new(inner_w, total_h),
                                Sense::hover(),
                            );
                            let origin = grid_rect.min;
                            for (i, rel, item) in placed {
                                let r = rel.translate(origin.to_vec2());
                                let tex_url = if !item.gif_src.is_empty() {
                                    item.gif_src.as_str()
                                } else {
                                    item.src.as_str()
                                };
                                let resp = ui
                                    .interact(r, Id::new(("gif-tile", i)), Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                theme::round_rect(ui.painter(), r, 8.0, theme::c(0x232428));
                                if let Some(tex) = app.textures.get_animated(ctx, tex_url) {
                                    let clipped = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                                    clipped.image(
                                        tex.id(),
                                        r,
                                        uv(),
                                        Color32::WHITE,
                                    );
                                } else {
                                    ui.painter().text(
                                        r.center(),
                                        Align2::CENTER_CENTER,
                                        "GIF",
                                        FontId::proportional(13.0),
                                        theme::TEXT_FAINT(),
                                    );
                                }
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        8.0,
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                                    );
                                    theme::stroke_rect(
                                        ui.painter(),
                                        r,
                                        8.0,
                                        egui::Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 90)),
                                    );
                                }
                                let resp = if !item.title.is_empty() {
                                    resp.on_hover_text(&item.title)
                                } else {
                                    resp
                                };
                                if resp.clicked() {
                                    chosen = Some(item);
                                }
                            }
                        }
                        ui.add_space(4.0);
                    });
            });

            // Footer attribution, like the official picker's provider credit.
            ui.painter().text(
                Pos2::new(panel.right() - 12.0, panel.bottom() - 12.0),
                Align2::RIGHT_CENTER,
                "Powered by Klipy",
                FontId::proportional(11.0),
                theme::TEXT_FAINT(),
            );

            if retry {
                app.retry_gif_load();
            }
            if let Some(item) = chosen {
                if let Some(cid) = app.store.selected_channel {
                    app.send_gif(cid, item);
                } else {
                    close = true;
                }
            }
        });

    if close {
        app.close_gif_picker();
    }
}

/// Click-away backdrop: registers a click sensor over the whole window and
/// returns true only when the click landed outside `panel`. Without the
/// containment check, clicking blank space inside a picker (or profile card)
/// hit the shield's widget too and dismissed the popout.
fn click_away(ctx: &egui::Context, ui: &mut egui::Ui, panel: Rect) -> bool {
    let shield = ui.allocate_rect(ctx.screen_rect(), Sense::click());
    if !shield.clicked() {
        return false;
    }
    match ctx
        .pointer_interact_pos()
        .or_else(|| shield.interact_pointer_pos())
    {
        Some(p) => !panel.contains(p),
        None => true,
    }
}

fn clamp_to_screen(ctx: &egui::Context, at: Pos2, w: f32, h: f32) -> Pos2 {
    let screen = ctx.screen_rect();
    Pos2::new(
        at.x.clamp(screen.left() + 4.0, (screen.right() - w - 4.0).max(screen.left() + 4.0)),
        at.y.clamp(screen.top() + 4.0, (screen.bottom() - h - 4.0).max(screen.top() + 4.0)),
    )
}
