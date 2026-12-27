//! Main chat area: 49px channel header, virtualized message feed with
//! author grouping / date dividers / markdown, typing indicator, and the
//! rounded composer with attach / GIF / emoji buttons.

use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2};
use std::collections::HashMap;
use std::time::Instant;

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::markdown;
use crate::store::{group_with, same_local_day, CallPhase, Popout};
use crate::theme;
use crate::textures::{avatar, group_avatar};
use aether_models::{Message, Reaction};
use chrono::{DateTime, Local};

pub const HEADER_H: f32 = 49.0;
/// Composer block: official build 698700 `--custom-channel-textarea-text-area-height: 56px`
/// input box + `--custom-chat-input-margin-bottom: var(--space-xs)` (10px in cozy density).
pub const COMPOSER_H: f32 = 66.0;
/// Composer attachment tray: official `.channelAttachmentArea` padding
/// `20px 10px 10px` around a 200x200 `.upload` preview card.
pub const ATTACHMENT_CARD: f32 = 200.0;
pub const ATTACHMENT_GAP: f32 = 24.0;
pub const ATTACHMENT_TRAY_H: f32 = 230.0;
pub(crate) const MAX_RENDERED: usize = 160;

/// Height (px) of the official message jump/flash animation: CSS
/// `settingNavAnchorFlash` runs 2.25s with 0%/11.11% transparent,
/// 33.33%/77.78% the mentioned background, then back to transparent.
const FLASH_DURATION: f32 = 2.25;

fn flash_factor(t: f32) -> f32 {
    let t = t.clamp(0.0, FLASH_DURATION);
    if t < 0.25 {
        0.0
    } else if t < 0.75 {
        (t - 0.25) / 0.5
    } else if t <= 1.75 {
        1.0
    } else {
        1.0 - (t - 1.75) / 0.5
    }
}

/// Chat body only (message feed + typing row + composer). The 48px channel
/// header is painted by [`header`] across the full width of the main column,
/// above both the chat and the member list, matching Discord's layout.
pub fn show(app: &mut AetherApp, ui: &mut egui::Ui) {
    ui.vertical(|ui| {
        // Reserve room for the typing hint + composer so the message list's
        // scroll area cannot push them off the bottom of the panel.
        let reply_extra = if app
            .store
            .selected_channel
            .map(|cid| {
                app.store.draft_replies.contains_key(&cid)
                    || app
                        .store
                        .editing
                        .as_ref()
                        .is_some_and(|e| e.channel_id == cid)
            })
            .unwrap_or(false)
        {
            24.0
        } else {
            0.0
        };
        let tray_extra = if app
            .store
            .selected_channel
            .map(|cid| {
                !app
                    .store
                    .editing
                    .as_ref()
                    .is_some_and(|e| e.channel_id == cid)
                    && !app.store.draft_attachments_for(cid).is_empty()
            })
            .unwrap_or(false)
        {
            ATTACHMENT_TRAY_H
        } else {
            0.0
        };
        let reserved = 24.0 + COMPOSER_H + reply_extra + tray_extra;
        let available = ui.available_height();
        let show_stage = app
            .store
            .selected_channel
            .is_some_and(|cid| crate::views::call::active_in_channel(app, cid));
        let stage_h = if show_stage {
            crate::views::call::STAGE_H
        } else {
            0.0
        };
        let messages_max = (available - reserved - stage_h).max(80.0);
        if show_stage {
            let width = ui.available_width();
            let (stage_rect, _) =
                ui.allocate_exact_size(Vec2::new(width, stage_h), Sense::hover());
            crate::views::call::draw_stage(app, ui, stage_rect);
            ui.add_space(0.0);
        }
        messages(app, ui, messages_max);
        typing_row(app, ui);
        composer(app, ui);
    });
    if app.store.pins_open {
        pinned_panel(app, ui);
    } else if app.store.threads_open {
        threads_panel(app, ui);
    } else if app.store.inbox_open {
        inbox_panel(app, ui);
    }
}

// ── Header ──────────────────────────────────────────────────────────────────

/// 48px channel header. Spans the full width of the main column (chat +
/// member list / DM profile panel); the right column starts below it.
/// Guild channels show `# name | topic` + server tools; DMs show the
/// recipient's avatar, name and activity + call/video/pin/add/profile tools;
/// the search box filters the open channel's messages.
pub fn header(app: &mut AetherApp, ui: &mut egui::Ui, rect: Rect) {
    let cy = rect.center().y;
    let channel_id = app.store.selected_channel;
    let channel = channel_id.and_then(|id| app.store.channels.get(&id).cloned());
    let is_dm = channel.as_ref().map(|c| c.is_dm()).unwrap_or(false);
    let is_group_dm = channel.as_ref().map(|c| c.is_group_dm()).unwrap_or(false);
    // While a DM call is connected the header sits on the black call backdrop
    // (official call container covers header + call stage).
    let in_call = channel_id.is_some_and(|cid| crate::views::call::active_in_channel(app, cid));
    let header_bg = if in_call {
        Color32::BLACK
    } else {
        theme::CHAT_BG()
    };
    ui.painter().rect_filled(rect, 0.0, header_bg);
    if !in_call {
        theme::hdivider(ui.painter(), rect.bottom() - 0.5, rect.left(), rect.right(), theme::c(0x26272b));
    }
    // One-to-one DM identity (group DMs render the group name + composite PFP).
    let recipient = if is_dm && !is_group_dm {
        channel.as_ref().and_then(|c| {
            let first = c.recipients.first().cloned()?;
            if Some(first.id) == app.store.me.as_ref().map(|m| m.id) {
                c.recipients.get(1).cloned().or(Some(first))
            } else {
                Some(first)
            }
        })
    } else {
        None
    };

    // ── Right-side search box ───────────────────────────────────────────
    let search_w = 144.0;
    let search_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 16.0 - search_w, cy - 12.0),
        Vec2::new(search_w, 24.0),
    );
    theme::round_rect(ui.painter(), search_rect, 4.0, theme::INPUT_BG());
    let search_resp = ui.put(
        search_rect.shrink2(Vec2::new(8.0, 2.0)),
        egui::TextEdit::singleline(&mut app.store.search_query)
            .id(Id::new("header-search"))
            .hint_text(egui::RichText::new("Search").color(theme::TEXT_FAINT()))
            .font(egui::FontId::proportional(13.0))
            .text_color(theme::TEXT_BRIGHT())
            .frame(false),
    );
    if search_resp.has_focus() {
        ui.painter().rect_stroke(
            search_rect,
            4.0,
            egui::Stroke::new(1.0, theme::BLURPLE),
            egui::StrokeKind::Inside,
        );
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.store.search_query.clear();
            search_resp.surrender_focus();
        }
    } else if !app.store.search_query.is_empty() {
        ui.painter().rect_stroke(
            search_rect,
            4.0,
            egui::Stroke::new(1.0, theme::c(0x4e5058)),
            egui::StrokeKind::Inside,
        );
    }
    let search_focused = search_resp.has_focus();
    app.search_focused = search_focused;

    // ── Toolbar icons (laid out right-to-left before the search box) ────
    let tools: Vec<(Icon, &'static str)> = if let Some(ch) = channel.as_ref() {
        if ch.is_dm() {
            vec![
                (Icon::Phone, "Start Voice Call"),
                (Icon::Video, "Start Video Call"),
                (Icon::Pin, "Pinned Messages"),
                (Icon::AddUser, "Add Friends to DM"),
                (Icon::Users, "Show Profile"),
            ]
        } else {
            vec![
                (Icon::Threads, "Threads"),
                (Icon::Bell, "Notification Settings"),
                (Icon::Pin, "Pinned Messages"),
                (Icon::Users, "Toggle Member List"),
                (Icon::Inbox, "Inbox"),
                (Icon::Help, "Help"),
            ]
        }
    } else {
        vec![(Icon::Inbox, "Inbox"), (Icon::Help, "Help")]
    };
    let mut x = search_rect.left() - 12.0;
    let mut tools_left = x;
    for (i, (icon, tip)) in tools.iter().enumerate().rev() {
        let r = Rect::from_center_size(Pos2::new(x - 14.0, cy), Vec2::splat(28.0));
        x -= 34.0;
        tools_left = r.left();
        let resp = ui.interact(r, Id::new("tool").with(i), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let call_here = channel_id.is_some_and(|cid| {
            app.store
                .call
                .as_ref()
                .is_some_and(|c| c.channel_id == cid)
        });
        let active = (*icon == Icon::Users && channel.as_ref().map(|c| c.is_dm()).unwrap_or(false)
            && app.store.dm_profile_visible)
            || (*icon == Icon::Users && !is_dm && !channel.is_none() && app.store.members_visible)
            || (*icon == Icon::Pin && app.store.pins_open)
            || (*icon == Icon::Threads && app.store.threads_open)
            || (*icon == Icon::Inbox && app.store.inbox_open)
            || (call_here
                && ((*icon == Icon::Video
                    && app.store.call.as_ref().is_some_and(|c| c.video))
                    || (*icon == Icon::Phone
                        && app.store.call.as_ref().is_some_and(|c| !c.video))));
        let fg = if active { theme::TEXT_BRIGHT() } else { theme::TEXT_MUTED() };
        let hover_bg = theme::animate_color(
            ui.ctx(),
            resp.id.with("hover-bg"),
            if resp.hovered() {
                theme::c(0x3a3c42)
            } else {
                Color32::TRANSPARENT
            },
            150.0,
            theme::Easing::EaseOut,
        );
        if hover_bg.a() > 0 {
            theme::round_rect(ui.painter(), r, 4.0, hover_bg);
        }
        draw(ui.painter(), *icon, r.shrink(5.0), fg, 2.0);
        let resp = resp.on_hover_text(*tip);
        if resp.clicked() {
            match *icon {
                Icon::Users => {
                    if is_dm {
                        app.store.dm_profile_visible = !app.store.dm_profile_visible;
                    } else if channel.is_some() {
                        app.store.members_visible = !app.store.members_visible;
                    }
                }
                Icon::Pin => {
                    app.store.pins_open = !app.store.pins_open;
                    if app.store.pins_open {
                        app.store.threads_open = false;
                        app.store.inbox_open = false;
                        if let Some(cid) = channel_id {
                            if !app.store.pins.contains_key(&cid) {
                                app.command(aether_net::Command::LoadPins { channel_id: cid });
                            }
                        }
                    }
                }
                Icon::Bell => {
                    app.store.settings_open = true;
                    app.store.settings_tab = "Notifications".into();
                    app.store.popout = None;
                }
                Icon::Help => {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(
                        "https://support.discord.com/hc/en-us",
                    ));
                }
                Icon::Inbox => {
                    let open = !app.store.inbox_open;
                    app.store.inbox_open = open;
                    if open {
                        app.store.pins_open = false;
                        app.store.threads_open = false;
                    }
                }
                Icon::Threads => {
                    // Threads side panel: lists the active and archived
                    // threads of the current channel (or the parent channel
                    // when we're already inside a thread).
                    let open = !app.store.threads_open;
                    app.store.threads_open = open;
                    if open {
                        app.store.pins_open = false;
                        app.store.inbox_open = false;
                        let parent = channel.as_ref().and_then(|c| {
                            if c.is_thread() {
                                c.parent_id
                            } else if c.is_text() {
                                Some(c.id)
                            } else {
                                None
                            }
                        });
                        if let Some(pid) = parent {
                            if !app.store.demo && !app.store.archived_loaded.contains(&pid) {
                                app.command(aether_net::Command::LoadArchivedThreads { channel_id: pid });
                            }
                        }
                    }
                }
                Icon::Phone | Icon::Video => {
                    if let Some(cid) = channel_id {
                        let video = *icon == Icon::Video;
                        let same_call = app
                            .store
                            .call
                            .as_ref()
                            .filter(|c| c.channel_id == cid && c.phase != crate::store::CallPhase::Incoming)
                            .map(|c| c.video);
                        match same_call {
                            Some(active_video) if active_video == video => app.end_call(),
                            Some(_) => app.toggle_call_video(),
                            None => app.start_call(cid, video),
                        }
                    }
                }
                Icon::AddUser => {
                    app.store.push_toast(
                        aether_net::ToastKind::Info,
                        "Adding people to DMs isn't available in this build",
                    );
                }
                _ => {}
            }
        }
    }

    // ── Left side: channel or DM identity ───────────────────────────────
    let content_right = (tools_left - 10.0).max(rect.left() + 120.0);
    if let Some(ch) = channel.as_ref() {
        if ch.is_dm() {
            let mut right_edge = rect.left() + 60.0;
            if ch.is_group_dm() {
                // Group DM header: group icon (custom or recipients collage),
                // group name (custom name or recipient names) and "N Members".
                let av = Rect::from_center_size(
                    Pos2::new(rect.left() + 26.0, cy),
                    Vec2::splat(28.0),
                );
                group_avatar(ui.painter(), av, &app.textures, ch, header_bg, None);
                let name_x = rect.left() + 48.0;
                let max_w = (content_right - name_x).max(40.0);
                let name_rect = theme::text_fit(
                    ui.painter(),
                    Pos2::new(name_x, cy - 8.5),
                    Align2::LEFT_CENTER,
                    &ch.display_name(),
                    15.5,
                    theme::TEXT_BRIGHT(),
                    max_w,
                );
                let me_id = app.store.me.as_ref().map(|m| m.id);
                let n = ch.dm_member_count(me_id);
                let sub = format!("{n} Member{}", if n == 1 { "" } else { "s" });
                theme::text_fit(
                    ui.painter(),
                    Pos2::new(name_x, cy + 9.0),
                    Align2::LEFT_CENTER,
                    &sub,
                    11.5,
                    theme::TEXT_MUTED(),
                    max_w,
                );
                right_edge = name_rect.right();
                let _ = right_edge;
                let hit = Rect::from_min_max(
                    Pos2::new(rect.left() + 8.0, rect.top() + 4.0),
                    Pos2::new((name_rect.right() + 10.0).min(content_right), rect.bottom() - 4.0),
                );
                let resp = ui.interact(hit, Id::new("group-dm-header"), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let bg = theme::animate_color(
                    ui.ctx(),
                    resp.id.with("hover-bg"),
                    if resp.hovered() {
                        theme::rgba(0xffffff, 10)
                    } else {
                        Color32::TRANSPARENT
                    },
                    150.0,
                    theme::Easing::EaseOut,
                );
                if bg.a() > 0 {
                    theme::round_rect(ui.painter(), hit, 4.0, bg);
                }
                let resp = resp.on_hover_text("View Group");
                if resp.clicked() {
                    app.store.dm_profile_visible = !app.store.dm_profile_visible;
                }
            } else if let Some(user) = recipient.clone() {
                let av = Rect::from_center_size(Pos2::new(rect.left() + 28.0, cy), Vec2::splat(24.0));
                avatar(
                    ui.painter(),
                    av,
                    &app.textures,
                    &user,
                    Some(app.store.indicator_of(user.id)),
                    header_bg,
                );
                let name_x = rect.left() + 48.0;
                let max_w = (content_right - name_x).max(40.0);
                let sub = app.store.activity_of(user.id).unwrap_or_else(|| {
                    match app.store.status_of(user.id) {
                        aether_models::PresenceStatus::Online => "Online".to_string(),
                        aether_models::PresenceStatus::Idle => "Idle".to_string(),
                        aether_models::PresenceStatus::Dnd => "Do Not Disturb".to_string(),
                        aether_models::PresenceStatus::Invisible => "Invisible".to_string(),
                        aether_models::PresenceStatus::Offline => "Offline".to_string(),
                    }
                });
                let name_rect = if in_call {
                    // Official in-call DM header: single line, display name
                    // followed by the activity/status text on black.
                    let nr = crate::display_name::paint_name(
                        ui.painter(),
                        Pos2::new(name_x, cy),
                        Align2::LEFT_CENTER,
                        user.display_name(),
                        user.display_name_styles.as_ref(),
                        15.5,
                        theme::TEXT_BRIGHT(),
                        Some(max_w),
                    );
                    let sub_x = (nr.right() + 10.0).min(content_right - 24.0);
                    theme::text_fit(
                        ui.painter(),
                        Pos2::new(sub_x, cy),
                        Align2::LEFT_CENTER,
                        &sub,
                        13.0,
                        theme::TEXT_MUTED(),
                        (content_right - sub_x).max(20.0),
                    );
                    nr
                } else {
                    // Two-line DM header: name above, activity / status below.
                    let nr = crate::display_name::paint_name(
                        ui.painter(),
                        Pos2::new(name_x, cy - 8.5),
                        Align2::LEFT_CENTER,
                        user.display_name(),
                        user.display_name_styles.as_ref(),
                        15.5,
                        theme::TEXT_BRIGHT(),
                        Some(max_w),
                    );
                    theme::text_fit(
                        ui.painter(),
                        Pos2::new(name_x, cy + 9.0),
                        Align2::LEFT_CENTER,
                        &sub,
                        11.5,
                        theme::TEXT_MUTED(),
                        max_w,
                    );
                    nr
                };
                right_edge = name_rect.right();
                let _ = right_edge;
                // Clicking the recipient opens their profile popout.
                let hit = Rect::from_min_max(
                    Pos2::new(rect.left() + 8.0, rect.top() + 4.0),
                    Pos2::new((name_rect.right() + 10.0).min(content_right), rect.bottom() - 4.0),
                );
                let resp = ui.interact(hit, Id::new("dm-header-profile"), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let bg = theme::animate_color(
                    ui.ctx(),
                    resp.id.with("hover-bg"),
                    if resp.hovered() {
                        theme::rgba(0xffffff, 10)
                    } else {
                        Color32::TRANSPARENT
                    },
                    150.0,
                    theme::Easing::EaseOut,
                );
                if bg.a() > 0 {
                    theme::round_rect(ui.painter(), hit, 4.0, bg);
                }
                let resp = resp.on_hover_text("View Profile");
                if resp.clicked() {
                    app.store.popout = Some(Popout::Profile {
                        user_id: user.id,
                        at: Pos2::new(rect.left() + 12.0, rect.bottom() + 4.0),
                    });
                }
            } else {
                ui.painter().text(
                    Pos2::new(rect.left() + 20.0, cy),
                    Align2::LEFT_CENTER,
                    ch.display_name(),
                    egui::FontId::proportional(15.5),
                    theme::TEXT_BRIGHT(),
                );
            }
        } else if ch.is_thread() {
            // Thread header: # parent › [thread icon] thread name | N messages
            let parent = ch
                .parent_id
                .and_then(|pid| app.store.channels.get(&pid))
                .map(|c| c.display_name())
                .unwrap_or_else(|| "thread".into());
            let mut x = rect.left() + 16.0;
            draw(
                ui.painter(),
                Icon::Hash,
                Rect::from_center_size(Pos2::new(x + 8.0, cy - 1.0), Vec2::splat(18.0)),
                theme::TEXT_FAINT(),
                2.0,
            );
            x += 22.0;
            let p_rect = ui.painter().text(
                Pos2::new(x, cy),
                Align2::LEFT_CENTER,
                parent,
                egui::FontId::proportional(15.5),
                theme::TEXT_MUTED(),
            );
            x = p_rect.right() + 6.0;
            ui.painter().text(
                Pos2::new(x, cy),
                Align2::LEFT_CENTER,
                "›",
                egui::FontId::proportional(16.0),
                theme::TEXT_FAINT(),
            );
            x += 12.0;
            draw(
                ui.painter(),
                Icon::Threads,
                Rect::from_center_size(Pos2::new(x + 8.0, cy - 1.0), Vec2::splat(18.0)),
                theme::TEXT_FAINT(),
                1.8,
            );
            x += 22.0;
            let max_w = (content_right - x).max(40.0);
            let name_rect = theme::text_fit(
                ui.painter(),
                Pos2::new(x, cy - 1.0),
                Align2::LEFT_CENTER,
                &ch.display_name(),
                15.5,
                theme::TEXT_BRIGHT(),
                max_w,
            );
            let count = ch.message_count();
            let count_text = format!("{} {}", count, if count == 1 { "message" } else { "messages" });
            let info_x = name_rect.right() + 12.0;
            if info_x + 56.0 < content_right {
                theme::vdivider(ui.painter(), info_x - 6.0, cy - 10.0, cy + 10.0, theme::DIVIDER());
                theme::text_fit(
                    ui.painter(),
                    Pos2::new(info_x, cy - 1.0),
                    Align2::LEFT_CENTER,
                    &count_text,
                    12.5,
                    theme::TEXT_MUTED(),
                    content_right - info_x,
                );
            }
        } else {
            let icon_r = Rect::from_center_size(
                Pos2::new(rect.left() + 24.0, cy - 1.0),
                Vec2::splat(20.0),
            );
            draw(
                ui.painter(),
                if ch.is_voice() { Icon::Speaker } else { Icon::Hash },
                icon_r,
                theme::TEXT_FAINT(),
                2.0,
            );
            let name_x = rect.left() + 40.0;
            let name_font = egui::FontId::proportional(15.5);
            let name = theme::fit_text(
                ui.painter(),
                &ch.display_name(),
                &name_font,
                (content_right - name_x).max(40.0),
            );
            let name_rect = ui.painter().text(
                Pos2::new(name_x, cy - 1.0),
                Align2::LEFT_CENTER,
                name,
                name_font,
                theme::TEXT_BRIGHT(),
            );
            if let Some(topic) = ch.topic.clone() {
                let topic = topic.replace('\n', " ");
                let div_x = name_rect.right() + 8.0;
                let topic_x = div_x + 8.0;
                if !topic.is_empty() && topic_x + 48.0 < content_right {
                    theme::vdivider(ui.painter(), div_x, cy - 10.0, cy + 10.0, theme::DIVIDER());
                    theme::text_fit(
                        ui.painter(),
                        Pos2::new(topic_x, cy - 1.0),
                        Align2::LEFT_CENTER,
                        &topic,
                        13.0,
                        theme::TEXT_MUTED(),
                        content_right - topic_x,
                    );
                }
            }
        }
    } else {
        // Home: the sidebar's search box already says "Find or start a
        // conversation"; the main header carries the Friends title instead.
        ui.painter().text(
            Pos2::new(rect.left() + 20.0, cy),
            Align2::LEFT_CENTER,
            "Friends",
            egui::FontId::proportional(15.5),
            theme::TEXT_BRIGHT(),
        );
    }
}

// ── Messages ────────────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
fn messages(app: &mut AetherApp, ui: &mut egui::Ui, max_height: f32) {
    let Some(channel_id) = app.store.selected_channel else {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(
                egui::RichText::new("No one's around to play with Wumpus.")
                    .size(17.0)
                    .color(theme::TEXT_BRIGHT()),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Select a channel or DM to start chatting.")
                    .size(13.5)
                    .color(theme::TEXT_MUTED()),
            );
        });
        return;
    };

    // Fetch on first open
    if !app.store.demo && !app.store.messages.contains_key(&channel_id) && !app.loading.contains(&channel_id) && !app.store.channel_errors.contains_key(&channel_id) {
        app.loading.insert(channel_id);
        let _ = app.net.tx.send(aether_net::Command::LoadMessages {
            channel_id,
            before: None,
        });
    }

    // A channel we couldn't read (e.g. 50001 Missing Access): show Discord's
    // inline notice instead of popping an error toast.
    if let Some(err) = app.store.channel_errors.get(&channel_id).cloned() {
        let access = err.contains("Missing Access")
            || err.contains("Missing Permissions")
            || err.contains("50001")
            || err.contains("50013");
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.add_space(90.0);
            let title = if access {
                "You do not have permission to view this channel."
            } else {
                "Messages failed to load."
            };
            ui.label(egui::RichText::new(title).size(16.0).color(theme::TEXT_BRIGHT()));
            if !access {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(err).size(13.0).color(theme::TEXT_MUTED()));
            }
        });
        return;
    }

    let is_dm_channel = app
        .store
        .channels
        .get(&channel_id)
        .map(|c| c.is_dm())
        .unwrap_or(false);
    let mut all: Vec<Message> = app.store.messages.get(&channel_id).cloned().unwrap_or_default();
    // Channel search (typed in the header search box) filters the feed.
    let query_raw = app.store.search_query.trim().to_string();
    let query = query_raw.to_lowercase();
    if !query.is_empty() {
        all.retain(|m| {
            m.content.to_lowercase().contains(&query)
                || m.author.display_name().to_lowercase().contains(&query)
                || m.author.username.to_lowercase().contains(&query)
        });
    }
    let total = all.len();
    let has_results = !all.is_empty();
    let visible: Vec<Message> = if total > MAX_RENDERED {
        all[total - MAX_RENDERED..].to_vec()
    } else {
        all
    };
    let has_jump_target = app.store.pending_jump.is_some_and(|(cid, mid)| {
        cid == channel_id && visible.iter().any(|m| m.id == mid)
    });
    // Official Discord's message scroller uses
    // `.scrollerContent { display:flex; flex-direction:column;
    // justify-content:flex-end; min-height:100% }` (CSS module 97585), i.e.
    // when a conversation is shorter than the viewport the messages are
    // anchored to the bottom above the composer, with empty space above them.
    // Immediate-mode layout doesn't know the final content height before
    // laying it out, so measure it and prepend the remaining viewport height
    // as a top spacer on the next frame.
    let view_h = max_height;
    let height_id = Id::new("chat-content-height").with(channel_id);
    let prev_height = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(height_id))
        .unwrap_or(0.0);
    let top_spacer = (view_h - prev_height).max(0.0);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(max_height)
        .stick_to_bottom(!has_jump_target)
        .show(ui, |ui| {
            if top_spacer > 0.0 {
                ui.add_space(top_spacer);
            }
            let content_start_y = ui.cursor().min.y;
            ui.add_space(16.0);

            if !query.is_empty() {
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
                let text = if !has_results {
                    format!("No results for \"{query_raw}\"")
                } else {
                    format!(
                        "{} result{} for \"{query_raw}\"",
                        total,
                        if total == 1 { "" } else { "s" }
                    )
                };
                ui.painter().text(
                    Pos2::new(rect.left() + 20.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    text,
                    egui::FontId::proportional(12.5),
                    theme::TEXT_MUTED(),
                );
                ui.add_space(4.0);
            }

            // load-earlier affordance ("virtualization" window)
            if total > visible.len() {
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::hover());
                let inner = Rect::from_center_size(rect.center(), Vec2::new(220.0, 30.0));
                if theme::button(
                    ui,
                    inner,
                    "Load earlier messages",
                    theme::c(0x4e5058),
                    theme::TEXT_BRIGHT(),
                    4.0,
                    13.0,
                ) {
                    if let Some(first) = visible.first() {
                        let _ = app.net.tx.send(aether_net::Command::LoadMessages {
                            channel_id,
                            before: Some(first.id),
                        });
                    }
                }
            }

            // channel intro (guild text channels only — DMs just show messages)
            if total > 0 && total <= visible.len() && !is_dm_channel && query.is_empty() {
                let first = visible.first().unwrap();
                let dt: DateTime<Local> = first.timestamp.into();
                ui.add_space(8.0);
                let name = app
                    .store
                    .channels
                    .get(&channel_id)
                    .map(|c| c.display_name())
                    .unwrap_or_default();
                ui.painter().text(
                    Pos2::new(ui.min_rect().left() + 20.0, ui.cursor().min.y),
                    Align2::LEFT_TOP,
                    format!("Welcome to #{}", name),
                    egui::FontId::proportional(28.0),
                    theme::TEXT_BRIGHT(),
                );
                ui.add_space(36.0);
                ui.painter().text(
                    Pos2::new(ui.min_rect().left() + 20.0, ui.cursor().min.y),
                    Align2::LEFT_TOP,
                    format!("This is the start of the #{} channel. {} ", name, dt.format("%B %-d, %Y")),
                    egui::FontId::proportional(13.5),
                    theme::TEXT_MUTED(),
                );
                ui.add_space(24.0);
            }

            let guild_id = app.store.selected_guild;
            let users: HashMap<u64, String> = app.store.resolve_users_map();
            let channels: HashMap<u64, String> = app.store.resolve_channels_map();
            let mut spoiler_closures: Vec<u64> = Vec::new();
            let mut open_links: Vec<String> = Vec::new();

            let mut prev: Option<Message> = None;
            for m in &visible {
                // date divider
                let new_day = match &prev {
                    Some(p) => !same_local_day(p, m),
                    None => true,
                };
                if new_day {
                    // Official date dividers carry 24px top margin before the
                    // (24px) divider strip; keep the first divider snug to the
                    // channel intro instead.
                    if prev.is_some() {
                        ui.add_space(12.0);
                    }
                    let dt: DateTime<Local> = m.timestamp.into();
                    divider_row(ui, &dt.format("%B %-d, %Y").to_string());
                }

                let grouped = prev.as_ref().map(|p| group_with(p, m)).unwrap_or(false);
                let prev_call = prev.as_ref().is_some_and(|p| p.is_call());
                // Official Discord cozy message rhythm (default message
                // spacing 16): wrapper padding 2px top/bottom, groupStart
                // margin-top 17px (spacing + 1px), so the distance from the
                // previous wrapper's bottom to the next header is 17 + 2 =
                // 19px. Grouped messages sit 2px apart (just the next padding).
                // Compact call system messages form a tight 30px stack.
                let gap = if prev.is_none() || new_day {
                    8.0
                } else if grouped {
                    2.0
                } else if m.is_call() {
                    if prev_call {
                        2.0
                    } else {
                        12.0
                    }
                } else if prev_call {
                    12.0
                } else {
                    19.0
                };
                ui.add_space(gap);
                if m.is_call() {
                    call_message_row(app, ui, m, guild_id, &users, &channels);
                } else {
                    message_row(
                        app,
                        ui,
                        m,
                        grouped,
                        guild_id,
                        &users,
                        &channels,
                        &mut spoiler_closures,
                        &mut open_links,
                    );
                }
                prev = Some(m.clone());
            }
            ui.add_space(12.0);

            for id in spoiler_closures {
                app.store.spoilers_revealed.insert(id);
            }
            for link in open_links {
                ui.ctx().open_url(egui::OpenUrl::new_tab(link));
            }
            let content_height = (ui.cursor().min.y - content_start_y).max(0.0);
            if (content_height - prev_height).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(height_id, content_height));
                ui.ctx().request_repaint();
            }
        });
}

fn divider_row(ui: &mut egui::Ui, label: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    let text_size = theme::measure(ui.painter(), label, egui::FontId::proportional(11.5));
    let cx = rect.center().x;
    theme::hdivider(ui.painter(), rect.center().y, rect.left() + 16.0, cx - text_size.x / 2.0 - 8.0, theme::DIVIDER());
    theme::hdivider(ui.painter(), rect.center().y, cx + text_size.x / 2.0 + 8.0, rect.right() - 16.0, theme::DIVIDER());
    theme::round_rect(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::new(text_size.x + 16.0, 18.0)),
        9.0,
        theme::CHAT_BG(),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(11.5),
        theme::TEXT_MUTED(),
    );
}

/// Discord-style message header timestamp: "Today at 4:32 PM",
/// "Yesterday at 4:32 PM", then the full date for older messages.
fn message_time_label(m: &Message) -> String {
    let dt: DateTime<Local> = m.timestamp.into();
    let today = Local::now().date_naive();
    let day = dt.date_naive();
    if day == today {
        format!("Today at {}", dt.format("%-I:%M %p"))
    } else if day + chrono::Duration::days(1) == today {
        format!("Yesterday at {}", dt.format("%-I:%M %p"))
    } else {
        dt.format("%m/%d/%Y %-I:%M %p").to_string()
    }
}

/// Emoji glyph width (and whether an image texture is ready) for a reaction
/// pill. Custom emoji fall back to their `:name:` label with the label's real
/// width so the count never overlaps or overflows the pill.
fn reaction_emoji_metrics(
    app: &mut AetherApp,
    painter: &egui::Painter,
    reaction: &Reaction,
) -> (f32, bool) {
    if let Some(url) = reaction.emoji.image_url() {
        app.textures.request(&url);
        if app.textures.get(&url).is_some() {
            return (17.0, true);
        }
        let w = theme::measure(
            painter,
            &reaction.emoji.display(),
            egui::FontId::proportional(11.5),
        )
        .x
        .min(80.0);
        return (w.max(12.0), false);
    }
    let display = reaction.emoji.display();
    if let Some(e) = crate::assets::emoji_for_unicode(&display) {
        let url = crate::assets::emoji_url(&e.file);
        app.textures.request(&url);
        if app.textures.get(&url).is_some() {
            return (17.0, true);
        }
    }
    let w = theme::measure(painter, &display, egui::FontId::proportional(16.5)).x;
    (w.max(10.0), false)
}

/// Inline GIF media resolved for a message row.
struct GifMedia {
    src: String,
    width: u32,
    height: u32,
}

fn is_http_url(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    l.starts_with("https://") || l.starts_with("http://")
}

fn is_gif_file_url(s: &str) -> bool {
    if !is_http_url(s) {
        return false;
    }
    let l = s.to_ascii_lowercase();
    let path = l.split(['?', '#']).next().unwrap_or(&l);
    path.ends_with(".gif") || path.ends_with(".webp")
}

/// Work out the inline GIF media for a message:
/// - a standalone GIF page URL remembered in `store.gif_previews` (our own
///   just-sent GIF, before/without a server unfurl);
/// - a standalone direct `.gif`/`.webp` link;
/// - any unfurled embed image that is an animated GIF/WebP (or the preview of
///   the message's standalone GIF URL).
///
/// Returns `(media, hide_text)` where `hide_text` is true when the content is
/// only the GIF URL and its media is shown instead (Discord hides the raw URL
/// behind the embed).
fn gif_media_for(store: &crate::store::Store, m: &Message) -> (Vec<GifMedia>, bool) {
    let mut media: Vec<GifMedia> = Vec::new();
    let mut hide_text = false;
    let trimmed = m.content.trim();
    let standalone = !trimmed.is_empty()
        && !trimmed.contains(char::is_whitespace)
        && is_http_url(trimmed);

    // 1. Our own just-sent GIF preview, or a direct .gif/.webp link.
    if standalone {
        if let Some(p) = store.gif_previews.get(trimmed) {
            media.push(GifMedia {
                src: p.src.clone(),
                width: p.width,
                height: p.height,
            });
            hide_text = true;
        } else if is_gif_file_url(trimmed) {
            media.push(GifMedia {
                src: trimmed.to_string(),
                width: 0,
                height: 0,
            });
            hide_text = true;
        }
    }

    // 2. Unfurled embeds. Discord turns Klipy/Tenor/Giphy page links into a
    //    `gifv` embed whose animated preview lives in `thumbnail` (animated
    //    WebP) while `video` only carries an MP4 we cannot decode inline.
    //    Regular image embeds carry `image` (often a GIF/WebP).
    for e in &m.embeds {
        let kind = e.kind.as_deref().unwrap_or("").to_ascii_lowercase();
        let is_gif_embed = matches!(kind.as_str(), "gifv" | "gif");
        let before = media.len();

        if let Some(img) = e.image.as_ref() {
            if let Some(url) = img.url.as_deref().or(img.proxy_url.as_deref()) {
                if is_gif_file_url(url)
                    || is_gif_embed
                    || (kind == "image" && is_http_url(url))
                {
                    media.push(GifMedia {
                        src: url.to_string(),
                        width: img.width.unwrap_or(0),
                        height: img.height.unwrap_or(0),
                    });
                }
            }
        }
        if is_gif_embed && media.len() == before {
            if let Some(thumb) = e.thumbnail.as_ref() {
                if let Some(url) = thumb.url.as_deref().or(thumb.proxy_url.as_deref()) {
                    if is_http_url(url) {
                        media.push(GifMedia {
                            src: url.to_string(),
                            width: thumb.width.unwrap_or(0),
                            height: thumb.height.unwrap_or(0),
                        });
                    }
                }
            }
        }

        if media.len() > before && standalone {
            let same_url = e
                .url
                .as_deref()
                .map(|u| u.trim().trim_end_matches('/') == trimmed.trim_end_matches('/'))
                .unwrap_or(false);
            if same_url || is_gif_embed || kind == "image" {
                // The embed replaces the raw link, like Discord's unfurl.
                hide_text = true;
            }
        }
    }

    // Deduplicate identical sources (e.g. content preview + embed image).
    let mut seen = std::collections::HashSet::new();
    media.retain(|g| seen.insert(g.src.clone()));
    let hide = hide_text && !media.is_empty();
    (media, hide)
}

/// Inline preview for image / GIF / animated WebP attachments uploaded to a
/// message. Non-image files (zips, JSON, video, ...) render as file cards.
fn attachment_media(a: &aether_models::Attachment) -> Option<GifMedia> {
    if !crate::store::is_image_file(&a.filename, a.content_type.as_deref()) {
        return None;
    }
    let src = if is_http_url(&a.url) || crate::store::local_file_path(&a.url).is_some() {
        a.url.clone()
    } else {
        a.proxy_url.clone().filter(|p| is_http_url(p))?
    };
    Some(GifMedia {
        src,
        width: a.width.unwrap_or(0),
        height: a.height.unwrap_or(0),
    })
}

/// Format a byte count like Discord's `filesize` utility: 1024-base units,
/// integer bytes below 1 KB, and two decimals for KB and above
/// (e.g. `0 bytes`, `742 bytes`, `1.50 KB`, `2.34 MB`).
fn format_file_size(bytes: u64) -> String {
    if bytes == 0 {
        return "0 bytes".to_string();
    }
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    let mut value = bytes as f64 / 1024.0;
    let mut idx = 0usize;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    format!("{:.2} {}", value, UNITS[idx])
}

fn attachment_open_link(url: &str) -> Option<String> {
    if is_http_url(url) {
        return Some(url.to_string());
    }
    let path = crate::store::local_file_path(url)?;
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        Some(format!("file://{normalized}"))
    } else {
        Some(format!("file:///{normalized}"))
    }
}

/// Official file attachment card (`fileWrapper_-9z-XO` / `file_-9z-XO`):
/// max 432px wide, surface-high background, subtle border, 8px radius, 16px
/// padding, 30x40 colored file icon, 16px text-link filename, body-xs muted
/// size line. Clicking opens the attachment URL.
fn render_file_attachment(
    ui: &mut egui::Ui,
    att: &aether_models::Attachment,
    max_w: f32,
    open_links: &mut Vec<String>,
) {
    let w = max_w.min(432.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 74.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter();
    theme::round_rect(
        painter,
        rect,
        8.0,
        theme::palette().background_surface_high,
    );
    painter.rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0_f32, theme::palette().border_subtle),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 16.0, rect.center().y - 20.0),
        Vec2::new(30.0, 40.0),
    );
    let kind = crate::file_icons::FileTypeIcon::classify(&att.filename, att.content_type.as_deref());
    crate::file_icons::draw(painter, kind, icon_rect);
    let text_x = icon_rect.right() + 8.0;
    let text_w = (rect.right() - 16.0 - text_x).max(20.0);
    let link = theme::TEXT_LINK();
    let name_rect = theme::text_fit(
        painter,
        Pos2::new(text_x, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        &att.filename,
        16.0,
        link,
        text_w,
    );
    if resp.hovered() {
        let y = name_rect.bottom() - 2.0;
        painter.line_segment(
            [Pos2::new(name_rect.left(), y), Pos2::new(name_rect.right(), y)],
            egui::Stroke::new(1.0_f32, link),
        );
    }
    theme::text_at(
        painter,
        Pos2::new(text_x, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        &format_file_size(att.size),
        11.0,
        theme::TEXT_MUTED(),
    );
    if resp.clicked() {
        if let Some(link) = attachment_open_link(&att.url) {
            open_links.push(link);
        }
    }
}

/// Paint one inline GIF at its natural aspect ratio, scaled down to fit the
/// message column (max 400px wide, as Discord's GIF/media embeds are) and
/// animated via [`TextureStore::get_animated`].
fn render_gif_inline(app: &mut AetherApp, ui: &mut egui::Ui, g: &GifMedia, max_w: f32) {
    app.textures.request(&g.src);
    let max_w = max_w.min(400.0);
    let known = if g.width > 0 && g.height > 0 {
        Some((g.width as f32, g.height as f32))
    } else {
        app.textures.get(&g.src).map(|t| {
            let s = t.size_vec2();
            (s.x.max(1.0), s.y.max(1.0))
        })
    };
    let (mut w, mut h) = match known {
        Some((nw, nh)) => {
            let scale = (max_w / nw).min(1.0);
            (nw * scale, nh * scale)
        }
        None => (max_w.min(320.0), 180.0),
    };
    if h > 360.0 {
        let s = 360.0 / h;
        w *= s;
        h *= s;
    }
    w = w.max(48.0);
    h = h.max(36.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    theme::round_rect(ui.painter(), rect, 8.0, theme::c(0x232428));
    if let Some(tex) = app.textures.get_animated(ui.ctx(), &g.src) {
        let clipped = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        clipped.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        theme::text_at(
            ui.painter(),
            rect.center(),
            Align2::CENTER_CENTER,
            "loading media…",
            12.0,
            theme::TEXT_MUTED(),
        );
    }
}

// ── Official message hover toolbar (build 698700) ───────────────────────────
//
// Ported from the official web bundle (module 194085 + CSS module 319714):
//   wrapper_Z0MHyc: 32px high, background-surface-highest (#3f4148), radius 4,
//                   shadow-border (1px white 8%) + shadow-low (0 1px 4px black
//                   14%), grid auto-flow column, centered.
//   button_Z0MHyc:  24x24, 4px padding (16px glyph), interactive text #c5c6ca,
//                   hover fill = interactive-background-hover (12% overlay),
//                   active fill = interactive-background-active (16%) with a
//                   1px downward press shift, selected = 20% overlay,
//                   dangerous text = red-new-18 #ffa09b.
//   separator_Z0MHyc: 1px full-height border-subtle, 4px inline margins.
// Quick reactions are the user's most-used reactions from official
// `emoji_reaction_frecency` (falling back to the official `100`, `laughing`,
// `sparkling_heart` defaults), followed by the separator and action buttons.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum HoverAction {
    Quick(&'static str),
    AddReaction,
    Reply,
    Edit,
    Thread,
    Delete,
    More,
}

/// Official quick-reaction fallback (`nd` in the message hover bar chunk).
fn default_quick_reactions() -> Vec<&'static str> {
    ["100", "laughing", "sparkling_heart"]
        .iter()
        .filter_map(|name| crate::assets::shortcode_to_unicode(name))
        .collect()
}

/// Toolbar items in official order; `None` is a separator between the quick
/// reaction row and the action buttons. `quick` is the resolved top-3 most
/// used reaction list (see [`crate::store::Store::quick_reaction_emojis`]).
fn hover_bar_entries_with_quick(
    can_react: bool,
    can_edit: bool,
    can_thread: bool,
    can_delete: bool,
    quick: &[&'static str],
) -> Vec<Option<HoverAction>> {
    let mut items = Vec::new();
    if can_react {
        let quick: Vec<&'static str> = quick.iter().copied().take(3).collect();
        let had_quick = !quick.is_empty();
        for emoji in quick {
            items.push(Some(HoverAction::Quick(emoji)));
        }
        if had_quick {
            items.push(None);
        }
    }
    items.push(Some(HoverAction::AddReaction));
    items.push(Some(HoverAction::Reply));
    if can_edit {
        items.push(Some(HoverAction::Edit));
    }
    if can_thread {
        items.push(Some(HoverAction::Thread));
    }
    if can_delete {
        items.push(Some(HoverAction::Delete));
    }
    items.push(Some(HoverAction::More));
    items
}

/// Test/default variant using the official fallback quick reactions.
#[cfg_attr(not(test), allow(dead_code))]
fn hover_bar_entries(
    can_react: bool,
    can_edit: bool,
    can_thread: bool,
    can_delete: bool,
) -> Vec<Option<HoverAction>> {
    hover_bar_entries_with_quick(
        can_react,
        can_edit,
        can_thread,
        can_delete,
        &default_quick_reactions(),
    )
}

fn hover_bar_width(entries: &[Option<HoverAction>]) -> f32 {
    entries
        .iter()
        .map(|entry| if entry.is_some() { 24.0 } else { 9.0 })
        .sum()
}

/// Position the bar at the top-right of the message row, horizontally
/// straddling the top edge like the official client (`inset-inline-end: 16px`,
/// `top: -16px`), clamped so it stays usable at the edge of the feed.
fn hover_bar_rect(row_rect: Rect, clip: Rect, width: f32) -> Rect {
    let x = (row_rect.right() - width - 16.0).max(row_rect.left() + 80.0);
    let y = (row_rect.top() - 16.0).max(clip.top() + 2.0);
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, 32.0))
}

fn paint_hover_bar(
    app: &mut AetherApp,
    ui: &mut egui::Ui,
    m: &Message,
    bar: Rect,
    entries: &[Option<HoverAction>],
) {
    let p = ui.painter().clone();
    let bg = theme::c(0x3f4148); // background-surface-highest (neutral-60)
    let text = theme::c(0xc5c6ca); // interactive-text-default (neutral-16)
    let hover_bg = theme::rgba(0x97979f, 31); // interactive-background-hover 12%
    let active_bg = theme::rgba(0x97979f, 41); // interactive-background-active 16%
    let sep_color = theme::rgba(0x97979f, 31); // border-subtle 12%
    let danger = theme::c(0xffa09b); // control-critical-secondary-text (red-new-18)
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    // shadow-low: 0 1px 4px rgba(0,0,0,.14), plus the 1px white 8% border.
    p.add(
        egui::epaint::Shadow {
            offset: [0, 1],
            blur: 4,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 36),
        }
        .as_shape(bar, 4.0),
    );
    theme::round_rect(&p, bar, 4.0, bg);
    p.rect_stroke(
        bar,
        4.0,
        egui::Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        ),
        egui::StrokeKind::Inside,
    );

    let mut bx = bar.left();
    for (idx, entry) in entries.iter().enumerate() {
        let Some(action) = *entry else {
            // separator: 1px wide, full 32px height, 4px inline margins.
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(bx + 4.0, bar.top()),
                    Pos2::new(bx + 5.0, bar.bottom()),
                ),
                0.0,
                sep_color,
            );
            bx += 9.0;
            continue;
        };

        let br = Rect::from_min_size(
            Pos2::new(bx, bar.top() + 4.0),
            Vec2::splat(24.0),
        );
        let resp = ui
            .interact(br, Id::new("msg-act").with(m.id).with(idx), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let pressed = resp.is_pointer_button_down_on();
        let active = resp.hovered() || pressed;
        let target_bg = if pressed {
            active_bg
        } else if resp.hovered() {
            hover_bg
        } else {
            Color32::TRANSPARENT
        };
        let btn_bg = theme::animate_color(
            ui.ctx(),
            resp.id.with("hover-bg"),
            target_bg,
            120.0,
            theme::Easing::EaseOut,
        );
        if btn_bg.a() > 0 {
            p.rect_filled(br, 0.0, btn_bg);
        }
        let is_danger = matches!(action, HoverAction::Delete);
        let fg = if is_danger {
            danger
        } else if active {
            theme::palette().interactive_text_hover
        } else {
            text
        };
        // `:active { padding-top: 5px; padding-bottom: 3px }` shifts content
        // down by 1px while the mouse button is held.
        let press_shift = if pressed { 1.0 } else { 0.0 };
        // Official hover-bar buttons only animate their background; they do
        // not scale their icons.
        let content = Rect::from_center_size(
            Pos2::new(br.center().x, br.center().y + press_shift),
            Vec2::splat(16.0),
        );
        let tip: String = match action {
            HoverAction::Quick(emoji) => {
                let name = crate::assets::emoji_for_unicode(emoji)
                    .and_then(|e| e.names.first().cloned())
                    .unwrap_or_else(|| emoji.to_string());
                let reacted = m
                    .reactions
                    .iter()
                    .any(|r| r.me && crate::store::reaction_key_matches(&r.emoji, emoji));
                format!(
                    ":{name}:\n{}",
                    if reacted { "Remove Reaction" } else { "Add Reaction" }
                )
            }
            HoverAction::AddReaction => "Add Reaction".into(),
            HoverAction::Reply => "Reply".into(),
            HoverAction::Edit => "Edit Message".into(),
            HoverAction::Thread => "Create Thread".into(),
            HoverAction::Delete => "Delete".into(),
            HoverAction::More => "More".into(),
        };
        match action {
            HoverAction::Quick(emoji) => {
                let mut drawn = false;
                if let Some(e) = crate::assets::emoji_for_unicode(emoji) {
                    let url = crate::assets::emoji_url(&e.file);
                    app.textures.request(&url);
                    if let Some(tex) = app.textures.get(&url) {
                        let r = Rect::from_center_size(
                            Pos2::new(br.center().x, br.center().y + press_shift),
                            Vec2::splat(18.0),
                        );
                        p.image(tex.id(), r, uv, Color32::WHITE);
                        drawn = true;
                    }
                }
                if !drawn {
                    p.text(
                        Pos2::new(br.center().x, br.center().y + press_shift),
                        Align2::CENTER_CENTER,
                        emoji,
                        egui::FontId::proportional(14.0),
                        fg,
                    );
                }
            }
            HoverAction::AddReaction => {
                draw(&p, Icon::Emoji, content, fg, 1.7);
                // Tiny plus at the top-right of the smiley, matching Discord's
                // reaction icon.
                let pc = Pos2::new(content.right() - 0.5, content.top() + 3.0);
                p.line_segment(
                    [Pos2::new(pc.x - 2.5, pc.y), Pos2::new(pc.x + 2.5, pc.y)],
                    egui::Stroke::new(1.4_f32, fg),
                );
                p.line_segment(
                    [Pos2::new(pc.x, pc.y - 2.5), Pos2::new(pc.x, pc.y + 2.5)],
                    egui::Stroke::new(1.4_f32, fg),
                );
            }
            HoverAction::Reply => draw(&p, Icon::Reply, content, fg, 1.7),
            HoverAction::Edit => draw(&p, Icon::Pencil, content, fg, 1.7),
            HoverAction::Thread => draw(&p, Icon::Threads, content, fg, 1.7),
            HoverAction::Delete => draw(&p, Icon::Trash, content, fg, 1.7),
            HoverAction::More => draw(&p, Icon::More, content, fg, 1.7),
        }
        let resp = resp.on_hover_text(&tip);
        if resp.clicked() {
            match action {
                HoverAction::Quick(emoji) => {
                    app.toggle_reaction(m.channel_id, m.id, emoji);
                }
                HoverAction::AddReaction => {
                    let at = Pos2::new(bar.right() - 424.0, bar.bottom() + 8.0);
                    app.store.popout = Some(Popout::EmojiPicker {
                        at,
                        react_to: Some(m.id),
                    });
                }
                HoverAction::Reply => {
                    app.store.draft_replies.insert(m.channel_id, m.id);
                }
                HoverAction::Edit => {
                    app.start_edit_message(m.channel_id, m.id);
                }
                HoverAction::Thread => {
                    app.open_new_thread(m.channel_id, Some(m.id));
                }
                HoverAction::Delete => {
                    app.request_delete_message(m.channel_id, m.id);
                }
                HoverAction::More => {
                    let open = matches!(
                        app.store.popout,
                        Some(Popout::MessageMenu {
                            channel_id,
                            message_id,
                            ..
                        }) if channel_id == m.channel_id && message_id == m.id
                    );
                    app.store.popout = if open {
                        None
                    } else {
                        Some(Popout::MessageMenu {
                            channel_id: m.channel_id,
                            message_id: m.id,
                            at: Pos2::new(
                                br.left() - crate::views::popout::MESSAGE_MENU_WIDTH - 4.0,
                                br.top(),
                            ),
                        })
                    };
                }
            }
        }
        bx += 24.0;
    }
}

/// Compact `type = 3` (CALL) system message row, matching the official
/// `DMCall` renderer:
/// `[green phone icon]  **username** started a call that lasted a few seconds. 17:04`
/// (no avatar/header; icon occupies the avatar column and the text aligns with
/// normal message content). Missed calls use the grey receiver icon and
/// "You missed a call from …"; a still-active call the user isn't in gets a
/// clickable "Join Call" action.
fn call_message_row(
    app: &mut AetherApp,
    ui: &mut egui::Ui,
    m: &Message,
    guild_id: Option<u64>,
    _users: &HashMap<u64, String>,
    _channels: &HashMap<u64, String>,
) {
    const ROW_H: f32 = 22.0;
    const CONTENT_X: f32 = 80.0;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, ROW_H), Sense::hover());
    let row_top = rect.top();
    if app.store.pending_jump == Some((m.channel_id, m.id)) {
        ui.scroll_to_rect(
            Rect::from_min_size(rect.min, Vec2::new(width, 48.0)).expand2(Vec2::new(0.0, 48.0)),
            Some(egui::Align::Center),
        );
        app.store.pending_jump = None;
        app.store.flash_message = Some((m.id, Instant::now()));
    }

    let p = ui.painter().clone();
    let base_left = rect.left();
    let cy = rect.center().y + 0.5;
    let me_id = app.store.me.as_ref().map(|me| me.id);
    let call = m.call.as_ref();
    let missed = call.is_some_and(|c| {
        c.ended_timestamp.is_some()
            && !me_id.is_some_and(|me| c.participants.contains(&me))
            && !me_id.is_some_and(|me| m.author.id == me)
    });
    let active = call.is_some() && !m.call_ended();

    // Green phone icon (or grey missed-call receiver) centred in the avatar
    // column, matching the official 18px SVG system-message icon.
    let icon = if missed {
        crate::official_icons::OfficialIcon::CallMissed
    } else {
        crate::official_icons::OfficialIcon::CallStarted
    };
    let icon_col = if missed {
        theme::TEXT_MUTED()
    } else {
        crate::views::call::CALL_GREEN
    };
    crate::official_icons::draw_at(
        &p,
        icon,
        Pos2::new(base_left + 40.0, cy),
        14.0,
        icon_col,
    );

    let name = m.author.display_name().to_string();
    let name_col = app.store.message_color_for(guild_id, m.author.id);

    if missed {
        let prefix = "You missed a call from ";
        let prefix_rect = p.text(
            Pos2::new(base_left + CONTENT_X, cy),
            Align2::LEFT_CENTER,
            prefix,
            FontId::proportional(16.0),
            theme::TEXT_MUTED(),
        );
        let name_rect = crate::display_name::paint_name(
            &p,
            Pos2::new(prefix_rect.right(), cy),
            Align2::LEFT_CENTER,
            &name,
            m.author.display_name_styles.as_ref(),
            16.0,
            name_col,
            None,
        );
        let suffix = match m.call_duration_ms().map(crate::views::call::humanize_duration) {
            Some(d) => format!(" that lasted {d}."),
            None => ".".to_string(),
        };
        let rest_rect = p.text(
            Pos2::new(name_rect.right(), cy),
            Align2::LEFT_CENTER,
            &suffix,
            FontId::proportional(16.0),
            theme::TEXT_MUTED(),
        );
        let ts = call_timestamp_label(m);
        p.text(
            Pos2::new(rest_rect.right() + 6.0, cy),
            Align2::LEFT_CENTER,
            &ts,
            FontId::proportional(12.0),
            theme::TEXT_MUTED(),
        );
        return;
    }

    let name_rect = crate::display_name::paint_name(
        &p,
        Pos2::new(base_left + CONTENT_X, cy),
        Align2::LEFT_CENTER,
        &name,
        m.author.display_name_styles.as_ref(),
        16.0,
        name_col,
        None,
    );
    let name_hit = name_rect.expand2(Vec2::new(2.0, 4.0));
    let name_resp = ui
        .interact(name_hit, Id::new("call-msg-name").with(m.id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if name_resp.clicked() {
        app.store.popout = Some(Popout::Profile {
            user_id: m.author.id,
            at: Pos2::new(name_rect.left(), row_top + 30.0),
        });
    }

    let rest = match m.call_duration_ms().map(crate::views::call::humanize_duration) {
        Some(d) => format!(" started a call that lasted {d}."),
        None => " started a call.".to_string(),
    };
    let rest_rect = p.text(
        Pos2::new(name_rect.right(), cy),
        Align2::LEFT_CENTER,
        &rest,
        FontId::proportional(16.0),
        theme::TEXT_MUTED(),
    );

    let mut tail_x = rest_rect.right();

    // "— Join Call" action when the call message belongs to a still-active
    // call we're not connected to (official `DMCall` joinable state).
    let joinable = active
        && app
            .store
            .call
            .as_ref()
            .map_or(true, |c| c.channel_id != m.channel_id || c.phase == CallPhase::Incoming);
    if joinable {
        let dash = " — ";
        let dash_rect = p.text(
            Pos2::new(tail_x, cy),
            Align2::LEFT_CENTER,
            dash,
            FontId::proportional(16.0),
            theme::TEXT_MUTED(),
        );
        let link_x = dash_rect.right();
        let link_rect = p.text(
            Pos2::new(link_x, cy),
            Align2::LEFT_CENTER,
            "Join Call",
            FontId::proportional(16.0),
            theme::TEXT_LINK(),
        );
        let link_resp = ui
            .interact(
                link_rect.expand2(Vec2::new(2.0, 4.0)),
                Id::new("call-msg-join").with(m.id),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if link_resp.hovered() {
            p.line_segment(
                [
                    Pos2::new(link_rect.left(), link_rect.bottom() - 1.0),
                    Pos2::new(link_rect.right(), link_rect.bottom() - 1.0),
                ],
                egui::Stroke::new(1.0_f32, theme::TEXT_LINK()),
            );
        }
        if link_resp.clicked() {
            app.start_call(m.channel_id, false);
        }
        tail_x = link_rect.right();
    }

    let ts = call_timestamp_label(m);
    p.text(
        Pos2::new(tail_x + 6.0, cy),
        Align2::LEFT_CENTER,
        &ts,
        FontId::proportional(12.0),
        theme::TEXT_MUTED(),
    );
}

fn call_timestamp_label(m: &Message) -> String {
    let dt: DateTime<Local> = m.timestamp.into();
    let today = Local::now().date_naive();
    if dt.date_naive() == today {
        dt.format("%H:%M").to_string()
    } else {
        dt.format("%m/%d/%Y %H:%M").to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn message_row(
    app: &mut AetherApp,
    ui: &mut egui::Ui,
    m: &Message,
    grouped: bool,
    guild_id: Option<u64>,
    users: &HashMap<u64, String>,
    channels: &HashMap<u64, String>,
    spoiler_closures: &mut Vec<u64>,
    open_links: &mut Vec<String>,
) {
    let width = ui.available_width();
    let left_pad = 20.0;
    // Official cozy message geometry: 40px avatar at 20px inset, content
    // column starts at 40 + 20 + 20 = 80px from the feed edge, and the row
    // keeps a 20px right margin (--custom-message-margin-horizontal).
    let content_x = left_pad + 60.0;
    let content_w = (width - content_x - 20.0).max(80.0);
    let reply_msg = m.referenced_message.clone();
    // Reply preview line: 18px line-height + 4px gap before the header.
    let reply_off = if reply_msg.is_some() { 22.0 } else { 0.0 };

    let row_top = ui.cursor().min.y;
    // Messages that mention us get Discord's yellow tint + left accent bar.
    // A placeholder shape is inserted now so the rectangle can be filled in
    // once the row height is known, without covering the message content.
    let mention_hl = app.store.message_mentions_me(m);
    let hl_idx = mention_hl.then(|| ui.painter().add(egui::Shape::Noop));
    // Jump-to-reply flash: official CSS `settingNavAnchorFlash` animates the
    // row background with `--message-mentioned-background-default` (yellow-8%)
    // from 0 -> full -> 0 over 2.25s.
    let mut flash_factor_now: Option<f32> = None;
    if let Some((fid, started)) = app.store.flash_message {
        if fid == m.id {
            let t = started.elapsed().as_secs_f32();
            if t >= FLASH_DURATION {
                app.store.flash_message = None;
            } else {
                flash_factor_now = Some(flash_factor(t));
            }
        }
    }
    let flash_idx = flash_factor_now.map(|_| ui.painter().add(egui::Shape::Noop));
    // Hover highlight also sits behind the message content (filled in once the
    // row's final height, including reactions, is known).
    let hover_idx = ui.painter().add(egui::Shape::Noop);
    let mut open_thread: Option<u64> = None;

    // Content (measured first so the row height comes out right)
    let mut content_rect = Rect::NAN;
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(ui.min_rect().left() + content_x, row_top),
            Vec2::new(content_w, ui.available_size().y),
        )),
        |ui| {
            if !grouped {
                // Header line-height is 22px (official 1.375rem); room for the
                // name/timestamp line (+ reply reference when present).
                ui.add_space(22.0 + reply_off);
            } else if reply_off > 0.0 {
                ui.add_space(reply_off + 2.0);
            }
            let blocks = markdown::parse(&m.content);
            // GIF messages: the official client sends the GIF's page URL as
            // content and Discord unfurls it. We render the animated GIF
            // inline (using the locally remembered `gif_src`, the direct URL,
            // or the unfurled embed image) and hide the bare URL text.
            let (gif_media, hide_text) = gif_media_for(&app.store, m);
            if !hide_text {
                let resolved = markdown::Resolve {
                    users,
                    channels,
                    spoilers_revealed: &app.store.spoilers_revealed,
                    textures: Some(&app.textures),
                };
                let out = markdown::render(ui, &blocks, &resolved);
                spoiler_closures.extend(out.spoilers_clicked);
                open_links.extend(out.links);
            }
            ui.add_space(2.0);
            for g in &gif_media {
                ui.add_space(2.0);
                render_gif_inline(app, ui, g, content_w);
                ui.add_space(2.0);
            }
            // Image / GIF / animated WebP attachments render inline; other
            // files use Discord's clickable file card below them.
            for att in &m.attachments {
                if let Some(media) = attachment_media(att) {
                    ui.add_space(2.0);
                    render_gif_inline(app, ui, &media, content_w);
                    ui.add_space(2.0);
                } else {
                    ui.add_space(4.0);
                    render_file_attachment(ui, att, content_w, open_links);
                    ui.add_space(2.0);
                }
            }
            // Stickers (`message.sticker_items`): default stickers resolve to
            // the bundled official PNGs; custom guild stickers use the media
            // CDN (static PNG / APNG).
            for item in &m.sticker_items {
                ui.add_space(4.0);
                if let Some(url) = crate::assets::sticker_render_url(item) {
                    app.textures.request(&url);
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(160.0), Sense::hover());
                    if let Some(tex) = app.textures.get_animated(ui.ctx(), &url) {
                        ui.painter().image(
                            tex.id(),
                            r,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        theme::round_rect(ui.painter(), r, 8.0, theme::c(0x2b2d31));
                        theme::text_at(
                            ui.painter(),
                            r.center(),
                            Align2::CENTER_CENTER,
                            "loading sticker…",
                            12.0,
                            theme::TEXT_MUTED(),
                        );
                    }
                    resp.on_hover_text(&item.name);
                } else {
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::new(220.0, 24.0), Sense::hover());
                    ui.painter().text(
                        Pos2::new(r.left(), r.center().y),
                        Align2::LEFT_CENTER,
                        format!("Sticker: {}", item.name),
                        egui::FontId::proportional(13.0),
                        theme::TEXT_MUTED(),
                    );
                    resp.on_hover_text("This Lottie sticker isn't bundled with Aether");
                }
                ui.add_space(2.0);
            }
            // Poll card (official default layout): question, prompt, answers
            // with vote/share controls and footer. Poll messages carry
            // `reactions` as vote records, so they are not shown as reaction
            // pills below.
            if let Some(poll) = &m.poll {
                ui.add_space(4.0);
                crate::views::poll::show_message(app, ui, m, poll, content_w);
                ui.add_space(2.0);
            }
            // Thread starter card: shown on the message a thread was started
            // from (`message.thread`), like Discord's "Thread · N replies" pill.
            if let Some(th) = m.thread.as_deref() {
                ui.add_space(4.0);
                let count = th.message_count();
                let (r, resp) = ui.allocate_exact_size(
                    Vec2::new(content_w.min(420.0), 26.0),
                    Sense::click(),
                );
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                theme::round_rect(ui.painter(), r, 4.0, theme::c(0x2b2d31));
                draw(
                    ui.painter(),
                    Icon::Threads,
                    Rect::from_center_size(Pos2::new(r.left() + 15.0, r.center().y), Vec2::splat(14.0)),
                    theme::TEXT_MUTED(),
                    1.6,
                );
                let title = format!(
                    "{}  ·  {} {}",
                    th.display_name(),
                    count,
                    if count == 1 { "reply" } else { "replies" }
                );
                theme::text_fit(
                    ui.painter(),
                    Pos2::new(r.left() + 28.0, r.center().y),
                    Align2::LEFT_CENTER,
                    &title,
                    12.5,
                    theme::TEXT_NORMAL(),
                    r.width() - 36.0,
                );
                if resp.clicked() {
                    open_thread = Some(th.id);
                }
                ui.add_space(2.0);
            }
            content_rect = ui.min_rect();
        },
    );
    if let Some(tid) = open_thread {
        app.open_thread(tid);
    }

    let base_left = ui.min_rect().left();
    let content_top = row_top + reply_off;

    // Reply reference line above the message: official 18px line height with
    // a 4px gap before the header/content line. Clicking it runs the official
    // reply click handler: jumpToMessage({channelId, messageId, flash:true}).
    if let Some(reply) = &reply_msg {
        let line_cy = row_top + 9.0;
        let line_rect = Rect::from_min_max(
            Pos2::new(base_left + content_x, row_top),
            Pos2::new(base_left + content_x + content_w, row_top + reply_off),
        );
        let line_resp = ui
            .interact(
                line_rect,
                Id::new("reply-ref").with(m.id),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let line_hover = line_resp.hovered();
        let ic = Rect::from_center_size(
            Pos2::new(base_left + content_x + 6.0, line_cy),
            Vec2::splat(14.0),
        );
        draw(
            ui.painter(),
            Icon::Reply,
            ic,
            if line_hover { theme::TEXT_MUTED() } else { theme::TEXT_FAINT() },
            1.6,
        );
        let tx = base_left + content_x + 18.0;
        let name = reply.author.display_name();
        let name_col = app.store.message_color_for(guild_id, reply.author.id);
        let name_rect = crate::display_name::paint_name(
            ui.painter(),
            Pos2::new(tx, line_cy),
            Align2::LEFT_CENTER,
            name,
            reply.author.display_name_styles.as_ref(),
            12.5,
            name_col,
            Some((content_w - 24.0).max(40.0)),
        );
        if line_hover {
            let uy = name_rect.bottom() - 1.0;
            ui.painter().line_segment(
                [Pos2::new(name_rect.left(), uy), Pos2::new(name_rect.right(), uy)],
                egui::Stroke::new(1.0_f32, name_col),
            );
        }
        let snippet: String = reply
            .content
            .replace('\n', " ")
            .chars()
            .take(120)
            .collect();
        theme::text_fit(
            ui.painter(),
            Pos2::new(name_rect.right() + 8.0, line_cy),
            Align2::LEFT_CENTER,
            &snippet,
            12.0,
            if line_hover { theme::TEXT_MUTED() } else { theme::TEXT_FAINT() },
            (base_left + content_x + content_w - name_rect.right() - 8.0).max(40.0),
        );
        if line_resp.clicked() {
            let target_channel = m
                .message_reference
                .as_ref()
                .and_then(|r| r.channel_id)
                .unwrap_or(reply.channel_id);
            let target_message = m
                .message_reference
                .as_ref()
                .and_then(|r| r.message_id)
                .unwrap_or(reply.id);
            app.jump_to_message(target_channel, target_message);
        }
    }

    // Paint avatar + name line (absolute coords, no layout impact). Both are
    // anchored to the scroll area's left edge (`base_left`): the header text
    // used to be drawn at the raw gutter offset, which put it outside the
    // feed's clip rect — so names and timestamps never appeared.
    //
    // Official cozy geometry: the header is a 22px line (1.375rem), username
    // 16px / medium in --text-strong (white in DMs), timestamp 12px in the
    // muted chat color, and the 40px avatar sits 2px below the line top
    // (Web: avatar margin-top calc(4px - 2px) from the padded wrapper top).
    if !grouped {
        let av = Rect::from_min_size(
            Pos2::new(base_left + left_pad, content_top + 2.0),
            Vec2::splat(40.0),
        );
        avatar(
            ui.painter(),
            av,
            &app.textures,
            &m.author,
            Some(app.store.indicator_of(m.author.id)),
            theme::CHAT_BG(),
        );
        let resp = ui.interact(av, Id::new("avatar").with(m.id), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            app.store.popout = Some(Popout::Profile {
                user_id: m.author.id,
                at: Pos2::new(av.right() + 6.0, av.top() - 80.0),
            });
        }

        let name_color = app.store.message_color_for(guild_id, m.author.id);
        let line_cy = content_top + 11.0;
        let name_rect = crate::display_name::paint_name(
            ui.painter(),
            Pos2::new(base_left + content_x, line_cy),
            Align2::LEFT_CENTER,
            m.author.display_name(),
            m.author.display_name_styles.as_ref(),
            16.0,
            name_color,
            Some((content_w - 90.0).max(40.0)),
        );
        let mut offset = name_rect.width() + 6.0;
        if m.author.bot {
            let tag = Rect::from_center_size(
                Pos2::new(base_left + content_x + offset + 15.5, line_cy),
                Vec2::new(31.0, 15.0),
            );
            theme::round_rect(ui.painter(), tag, 4.0, theme::BLURPLE);
            ui.painter().text(
                tag.center(),
                Align2::CENTER_CENTER,
                "APP",
                egui::FontId::proportional(9.5),
                Color32::WHITE,
            );
            offset += 37.0;
        }
        // Discord-style timestamp, vertically centred on the 22px header line.
        let ts_rect = ui.painter().text(
            Pos2::new(base_left + content_x + offset, line_cy),
            Align2::LEFT_CENTER,
            message_time_label(m),
            egui::FontId::proportional(12.0),
            theme::TEXT_MUTED(),
        );
        if m.edited_timestamp.is_some() {
            ui.painter().text(
                Pos2::new(ts_rect.right() + 6.0, line_cy),
                Align2::LEFT_CENTER,
                "(edited)",
                egui::FontId::proportional(10.0),
                theme::TEXT_FAINT(),
            );
        }
    }

    // Reactions row under the content: Discord-style pills (rounded #2b2d31,
    // hover #35373c, "me" = blurple tint + 1px blurple border), wrapping onto
    // extra lines instead of silently dropping pills, with an "Add Reaction"
    // button at the end while the row is hovered. Poll messages keep their
    // vote records in `reactions` too, but those are rendered by the poll card
    // — only real emoji reactions belong in this row.
    let mut bottom = content_rect.bottom();
    let visible_reactions: Vec<&aether_models::Reaction> = m
        .reactions
        .iter()
        .filter(|r| !crate::views::poll::is_poll_vote_reaction(m, &r.emoji))
        .collect();
    if !visible_reactions.is_empty() {
        const PILL_H: f32 = 24.0;
        const PILL_GAP: f32 = 6.0;
        const LINE_GAP: f32 = 4.0;
        const ADD_W: f32 = 32.0;
        let rx = base_left + content_x;
        let max_right = rx + content_w;
        let ry = content_rect.bottom() + 4.0;
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

        // First pass: measure every pill and lay them out left-to-right,
        // wrapping at the content width.
        let mut layout: Vec<(usize, Rect, f32, bool)> = Vec::new();
        let mut x = rx;
        let mut y = ry;
        for (i, reaction) in visible_reactions.iter().enumerate() {
            let (emoji_w, has_image) = reaction_emoji_metrics(app, ui.painter(), reaction);
            let count_text = reaction.count.to_string();
            let count_w = theme::measure(
                ui.painter(),
                &count_text,
                egui::FontId::proportional(13.0),
            )
            .x
            .max(8.0);
            let pill_w = (8.0 + emoji_w + 5.0 + count_w + 8.0).max(40.0);
            if x > rx && x + pill_w > max_right {
                x = rx;
                y += PILL_H + LINE_GAP;
            }
            layout.push((
                i,
                Rect::from_min_size(Pos2::new(x, y), Vec2::new(pill_w, PILL_H)),
                emoji_w,
                has_image,
            ));
            x += pill_w + PILL_GAP;
        }
        let provisional_bottom = y + PILL_H;

        // "Add Reaction" button at the end of the last reaction line, shown
        // while the row is hovered (wraps onto a fresh line if no room). The
        // hit area includes the potential wrapped line so the button doesn't
        // vanish the moment the pointer moves down onto it.
        let mut add_reaction_btn: Option<Rect> = None;
        let mut add_wrapped = false;
        let will_wrap = x + ADD_W > max_right && x > rx;
        let hover_rect = Rect::from_min_max(
            Pos2::new(base_left, row_top),
            Pos2::new(
                base_left + width,
                if will_wrap {
                    provisional_bottom + PILL_H + LINE_GAP
                } else {
                    provisional_bottom
                },
            ),
        );
        if ui.rect_contains_pointer(hover_rect) {
            let mut ax = x;
            let mut ay = y;
            if will_wrap {
                ax = rx;
                ay += PILL_H + LINE_GAP;
                add_wrapped = true;
            }
            add_reaction_btn = Some(Rect::from_min_size(
                Pos2::new(ax, ay),
                Vec2::new(ADD_W, PILL_H),
            ));
        }
        bottom = if add_wrapped {
            provisional_bottom + PILL_H + LINE_GAP
        } else {
            provisional_bottom
        };

        // Second pass: paint the pills and register their interactions.
        for (i, pill, emoji_w, has_image) in &layout {
            let reaction = visible_reactions[*i];
            let resp = ui.interact(
                *pill,
                Id::new("reaction").with(m.id).with(reaction.emoji.key()),
                Sense::click(),
            );
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            // Official `.reaction_UNkajC`: background-color/border-color
            // transition .1s ease.
            let bg_target = if reaction.me {
                if resp.hovered() {
                    theme::rgba(0x5865f2, 64)
                } else {
                    theme::rgba(0x5865f2, 38)
                }
            } else if resp.hovered() {
                theme::c(0x35373c)
            } else {
                theme::c(0x2b2d31)
            };
            let bg = theme::animate_color(
                ui.ctx(),
                resp.id.with("reaction-bg"),
                bg_target,
                100.0,
                theme::Easing::Ease,
            );
            theme::round_rect(ui.painter(), *pill, 8.0, bg);
            let border_target = if reaction.me {
                theme::BLURPLE
            } else if resp.hovered() {
                theme::c(0x4e5058)
            } else {
                theme::rgba(0xffffff, 10)
            };
            let border = theme::animate_color(
                ui.ctx(),
                resp.id.with("reaction-border"),
                border_target,
                100.0,
                theme::Easing::Ease,
            );
            ui.painter().rect_stroke(
                *pill,
                8.0,
                egui::Stroke::new(1.0_f32, border),
                egui::StrokeKind::Inside,
            );
            let ex = pill.left() + 8.0;
            let ecy = pill.center().y;
            if reaction.emoji.id.is_some() {
                let mut drawn = false;
                if *has_image {
                    if let Some(url) = reaction.emoji.image_url() {
                        if let Some(tex) = app.textures.get(&url) {
                            let er = Rect::from_center_size(
                                Pos2::new(ex + emoji_w / 2.0, ecy),
                                Vec2::splat(17.0),
                            );
                            ui.painter()
                                .image(tex.id(), er, uv, Color32::WHITE);
                            drawn = true;
                        }
                    }
                }
                if !drawn {
                    // Custom emoji still loading (or blocked): show `:name:`
                    // clipped to the measured slot instead of a bare id.
                    theme::text_fit(
                        ui.painter(),
                        Pos2::new(ex, ecy),
                        Align2::LEFT_CENTER,
                        &reaction.emoji.display(),
                        11.5,
                        theme::TEXT_MUTED(),
                        *emoji_w,
                    );
                }
            } else {
                let display = reaction.emoji.display();
                let mut drawn = false;
                if *has_image {
                    if let Some(e) = crate::assets::emoji_for_unicode(&display) {
                        let url = crate::assets::emoji_url(&e.file);
                        if let Some(tex) = app.textures.get(&url) {
                            let er = Rect::from_center_size(
                                Pos2::new(ex + emoji_w / 2.0, ecy),
                                Vec2::splat(18.0),
                            );
                            ui.painter()
                                .image(tex.id(), er, uv, Color32::WHITE);
                            drawn = true;
                        }
                    }
                }
                if !drawn {
                    ui.painter().text(
                        Pos2::new(ex, ecy),
                        Align2::LEFT_CENTER,
                        &display,
                        egui::FontId::proportional(16.0),
                        theme::TEXT_NORMAL(),
                    );
                }
            }
            let count_text = reaction.count.to_string();
            ui.painter().text(
                Pos2::new(pill.left() + 8.0 + emoji_w + 5.0, ecy),
                Align2::LEFT_CENTER,
                &count_text,
                egui::FontId::proportional(13.0),
                if reaction.me {
                    theme::TEXT_MENTION()
                } else {
                    theme::TEXT_MUTED()
                },
            );
            let tip = if reaction.me {
                "You reacted — click to remove".to_string()
            } else {
                format!("{} reacted — click to add", reaction.count)
            };
            let resp = resp.on_hover_text(tip);
            if resp.clicked() {
                let key = reaction.emoji.key();
                app.toggle_reaction(m.channel_id, m.id, &key);
            }
        }

        if let Some(btn) = add_reaction_btn {
            let resp = ui.interact(btn, Id::new("reaction-add").with(m.id), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let bg = theme::animate_color(
                ui.ctx(),
                resp.id.with("reaction-add-bg"),
                if resp.hovered() {
                    theme::c(0x35373c)
                } else {
                    theme::c(0x2b2d31)
                },
                100.0,
                theme::Easing::Ease,
            );
            theme::round_rect(ui.painter(), btn, 8.0, bg);
            ui.painter().rect_stroke(
                btn,
                8.0,
                egui::Stroke::new(1.0, theme::rgba(0xffffff, 10)),
                egui::StrokeKind::Inside,
            );
            let fg = if resp.hovered() {
                theme::TEXT_BRIGHT()
            } else {
                theme::TEXT_MUTED()
            };
            draw(
                ui.painter(),
                Icon::Emoji,
                Rect::from_center_size(
                    Pos2::new(btn.left() + 14.0, btn.center().y),
                    Vec2::splat(15.0),
                ),
                fg,
                1.6,
            );
            // Tiny plus beside the smiley, like Discord's add-reaction glyph.
            let pc = Pos2::new(btn.right() - 8.5, btn.center().y - 4.0);
            ui.painter().line_segment(
                [Pos2::new(pc.x - 3.0, pc.y), Pos2::new(pc.x + 3.0, pc.y)],
                egui::Stroke::new(1.6, fg),
            );
            ui.painter().line_segment(
                [Pos2::new(pc.x, pc.y - 3.0), Pos2::new(pc.x, pc.y + 3.0)],
                egui::Stroke::new(1.6, fg),
            );
            let resp = resp.on_hover_text("Add Reaction");
            if resp.clicked() {
                app.store.popout = Some(Popout::EmojiPicker {
                    at: Pos2::new(btn.left() - 196.0, btn.top() - 468.0),
                    react_to: Some(m.id),
                });
            }
        }
        // The spacing to the next row is applied by the messages loop after
        // the cursor is advanced to this row's exact visual bottom.
    }

    // Mention highlight (behind the content, in the placeholder's z-order).
    if let Some(idx) = hl_idx {
        let hl = Rect::from_min_max(
            Pos2::new(base_left, row_top - 1.0),
            Pos2::new(base_left + width, bottom + 3.0),
        );
        ui.painter().set(
            idx,
            egui::Shape::Rect(egui::epaint::RectShape::filled(
                hl,
                2.0,
                theme::rgba(0xfaa61a, 24),
            )),
        );
        theme::round_rect(
            ui.painter(),
            Rect::from_min_size(Pos2::new(hl.left(), hl.top()), Vec2::new(2.0, hl.height())),
            1.0,
            theme::c(0xfaa61a),
        );
    }

    // Jump flash background (official mentioned yellow-8%) sits behind the
    // content just like a mention highlight.
    if let (Some(idx), Some(factor)) = (flash_idx, flash_factor_now) {
        let hl = Rect::from_min_max(
            Pos2::new(base_left, row_top - 2.0),
            Pos2::new(base_left + width, bottom + 1.0),
        );
        ui.painter().set(
            idx,
            egui::Shape::Rect(egui::epaint::RectShape::filled(
                hl,
                4.0,
                theme::rgba(0xfaa61a, (20.0 * factor).round() as u8),
            )),
        );
    }

    // Hover highlight + official message action toolbar (react / reply /
    // thread / delete). Geometry and colors are ported from the official
    // client's 2025 hover bar (CSS module 319714 / wrapper_Z0MHyc).
    if content_rect.is_finite() {
        let row_rect = Rect::from_min_max(
            Pos2::new(base_left, row_top),
            Pos2::new(base_left + width, bottom),
        );
        // Scroll to and flash the target of a reply-reference click. The
        // original message's row is rendered here; centering it mirrors the
        // official `jumpToMessage({flash: true})` reaction.
        if app.store.pending_jump == Some((m.channel_id, m.id)) {
            ui.scroll_to_rect(
                row_rect.expand2(Vec2::new(0.0, 96.0)),
                Some(egui::Align::Center),
            );
            app.store.pending_jump = None;
            app.store.flash_message = Some((m.id, Instant::now()));
        }
        let row_resp = ui.interact(row_rect, Id::new("msg-row").with(m.id), Sense::hover());
        let can_delete = app.store.can_delete_message(m);
        let can_edit = app.store.can_edit_message(m);
        let can_thread = guild_id.is_some()
            && !app.store.threads.contains_key(&m.channel_id)
            && m.thread.is_none()
            && m.is_normal();
        let quick = app.store.quick_reaction_emojis();
        let entries =
            hover_bar_entries_with_quick(m.is_normal(), can_edit, can_thread, can_delete, &quick);
        let bar_rect = hover_bar_rect(row_rect, ui.clip_rect(), hover_bar_width(&entries));
        // Keep the bar alive while the pointer is on the bar itself: once the
        // pointer moves onto a toolbar button, the row's own `hovered()` flag
        // turns false because the button widget is on top of it.
        let pointer_in_bar = ui.ctx().pointer_hover_pos().is_some_and(|pos| {
            !ui.ctx().is_pointer_over_area()
                && ui.clip_rect().contains(pos)
                && bar_rect.contains(pos)
        });
        let hovered = row_resp.hovered() || pointer_in_bar;
        if hovered {
            // Hover tint goes into the placeholder behind the message content
            // (not over it, which washed out text/emoji).
            let hov = Rect::from_min_max(
                Pos2::new(base_left, row_top - 2.0),
                Pos2::new(base_left + width, bottom + 1.0),
            );
            ui.painter().set(
                hover_idx,
                egui::Shape::Rect(egui::epaint::RectShape::filled(
                    hov,
                    4.0,
                    theme::rgba(0xffffff, 9),
                )),
            );
            paint_hover_bar(app, ui, m, bar_rect, &entries);
        }
    }
    // Pin the parent cursor to the exact visual bottom of the row (content
    // bottom for plain messages, last reaction line / add button when
    // present). scope_builder only advanced to content bottom + default item
    // spacing, so reactions used to leave inconsistent gaps.
    let cursor_y = ui.cursor().min.y;
    if bottom > cursor_y {
        ui.add_space(bottom - cursor_y);
    }
}

// ── Typing ──────────────────────────────────────────────────────────────────

fn typing_row(app: &mut AetherApp, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    if let Some(cid) = app.store.selected_channel {
        let names = app.store.typing_names(cid);
        if !names.is_empty() {
            let text = match names.len() {
                1 => format!("{} is typing…", names[0]),
                2 => format!("{} and {} are typing…", names[0], names[1]),
                _ => format!("Several people are typing…"),
            };
            ui.painter().text(
                Pos2::new(rect.left() + 24.0, rect.center().y),
                Align2::LEFT_CENTER,
                text,
                egui::FontId::proportional(12.5),
                theme::TEXT_NORMAL(),
            );
        }
    }
}

// ── Composer ────────────────────────────────────────────────────────────────

/// Composer attachment tray above the text box. Mirrors the official
/// `.channelAttachmentArea_iH8bsl` + `.upload_JyxBSo` upload cards: 200x200
/// surface-high cards with an 8px radius, 144px media / colored file-type
/// icon preview, bottom filename ellipsis, and a hover-revealed trash action
/// translated to the top-right corner.
fn render_attachment_tray(
    app: &AetherApp,
    ui: &mut egui::Ui,
    rect: Rect,
    channel_id: u64,
    attachments: &[crate::store::DraftAttachment],
) -> Option<usize> {
    let scroll_id = Id::new(("attachment-tray-scroll", channel_id));
    let content_w = 10.0
        + attachments.len() as f32 * ATTACHMENT_CARD
        + attachments.len().saturating_sub(1) as f32 * ATTACHMENT_GAP
        + 30.0;
    let max_scroll = (content_w - rect.width()).max(0.0);
    let mut scroll = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(scroll_id))
        .unwrap_or(0.0);
    if ui.rect_contains_pointer(rect) {
        let delta = ui.input(|i| {
            if i.raw_scroll_delta.x != 0.0 {
                i.raw_scroll_delta.x
            } else {
                i.raw_scroll_delta.y
            }
        });
        if delta != 0.0 {
            scroll = (scroll - delta).clamp(0.0, max_scroll);
            ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll));
        }
    }
    scroll = scroll.clamp(0.0, max_scroll);
    let painter = ui.painter().with_clip_rect(rect);
    let pointer = ui.ctx().pointer_hover_pos();
    let mut remove: Option<usize> = None;
    for (idx, att) in attachments.iter().enumerate() {
        let card = Rect::from_min_size(
            Pos2::new(
                rect.left() + 10.0 + idx as f32 * (ATTACHMENT_CARD + ATTACHMENT_GAP) - scroll,
                rect.top() + 20.0,
            ),
            Vec2::splat(ATTACHMENT_CARD),
        );
        if !card.intersects(rect) {
            continue;
        }
        // shadow-low approximation, surface-high card, border-normal 1px.
        painter.rect_filled(
            card.translate(Vec2::new(0.0, 1.0)),
            8.0,
            theme::rgba(0x000000, 24),
        );
        theme::round_rect(
            &painter,
            card,
            8.0,
            theme::palette().background_surface_high,
        );
        painter.rect_stroke(
            card,
            8.0,
            egui::Stroke::new(1.0_f32, theme::palette().border_normal),
            egui::StrokeKind::Inside,
        );
        let inner = card.shrink(8.0);
        let preview = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 144.0));
        let is_image =
            crate::store::is_image_file(&att.filename, att.content_type.as_deref());
        let mut drew_image = false;
        if is_image {
            let url = crate::store::local_file_url(&att.path);
            app.textures.request(&url);
            if let Some(tex) = app.textures.get_animated(ui.ctx(), &url) {
                let ts = tex.size_vec2();
                if ts.x > 0.0 && ts.y > 0.0 {
                    let scale = (preview.width() / ts.x).min(preview.height() / ts.y);
                    let img_rect =
                        Rect::from_center_size(preview.center(), Vec2::new(ts.x * scale, ts.y * scale));
                    painter.image(
                        tex.id(),
                        img_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    drew_image = true;
                }
            }
        }
        if !drew_image {
            if is_image {
                // Decode in flight (or an unreadable image): subtle placeholder
                // using the official image-file glyph.
                let ph = Rect::from_center_size(preview.center(), Vec2::new(72.0, 72.0));
                draw(
                    &painter,
                    Icon::Named("image_file"),
                    ph,
                    theme::TEXT_FAINT(),
                    1.6,
                );
            } else {
                let kind = crate::file_icons::FileTypeIcon::classify(
                    &att.filename,
                    att.content_type.as_deref(),
                );
                let icon_rect = Rect::from_min_size(
                    Pos2::new(preview.center().x - 54.0, preview.top()),
                    Vec2::new(108.0, 144.0),
                );
                crate::file_icons::draw(&painter, kind, icon_rect);
            }
        }
        // filename_sBdlOA: body-sm/normal (12px), bottom of the card, ellipsis.
        theme::text_fit(
            &painter,
            Pos2::new(inner.left(), inner.bottom() - 8.0),
            Align2::LEFT_CENTER,
            &att.filename,
            12.0,
            theme::TEXT_NORMAL(),
            inner.width(),
        );
        // actionBar: inset-inline-end 0, translate(25%, -25%), 24px circle.
        let btn = Rect::from_center_size(
            Pos2::new(card.right() - 12.0 + 6.0, card.top() + 12.0 - 6.0),
            Vec2::splat(24.0),
        );
        let hovered_card = pointer.is_some_and(|p| card.contains(p));
        let mut btn_hovered = false;
        if btn.intersects(rect) {
            let resp = ui.interact(
                btn,
                Id::new(("remove-attachment", channel_id, idx)),
                Sense::click(),
            );
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            btn_hovered = resp.hovered();
            if resp.clicked() {
                remove = Some(idx);
            }
        }
        if hovered_card || btn_hovered {
            painter.circle_filled(
                btn.center(),
                12.0,
                theme::palette().background_surface_highest,
            );
            painter.circle_stroke(
                btn.center(),
                12.0,
                egui::Stroke::new(1.0_f32, theme::palette().border_muted),
            );
            let fg = if btn_hovered {
                theme::palette().text_critical
            } else {
                theme::TEXT_NORMAL()
            };
            draw(&painter, Icon::Trash, btn.shrink(4.0), fg, 1.6);
        }
    }
    remove
}

fn composer(app: &mut AetherApp, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let Some(channel_id) = app.store.selected_channel else { return };

    let reply_target = app.store.draft_replies.get(&channel_id).copied();
    let editing = app
        .store
        .editing
        .as_ref()
        .is_some_and(|e| e.channel_id == channel_id);
    let extra = if reply_target.is_some() || editing { 24.0 } else { 0.0 };
    let mut staged = app.store.draft_attachments_for(channel_id).to_vec();
    let show_tray = !editing && !staged.is_empty();
    let tray_h = if show_tray { ATTACHMENT_TRAY_H } else { 0.0 };
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(width, COMPOSER_H + extra + tray_h), Sense::hover());
    if show_tray {
        let tray_rect = Rect::from_min_size(rect.min, Vec2::new(width, tray_h));
        if let Some(idx) = render_attachment_tray(app, ui, tray_rect, channel_id, &staged) {
            app.store.remove_draft_attachment(channel_id, idx);
            staged.remove(idx);
        }
    }
    // Official `.form_z_gUBg` uses `padding-inline: min(--space-xs, 8px)` = 8px
    // and the 56px bordered channel textarea, leaving 10px below it.
    let box_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.top() + tray_h),
        Vec2::new(width - 16.0, 56.0 + extra),
    );
    // The 56px input row sits at the bottom of the box; when the reply/edit bar
    // is visible it occupies `extra` above it.
    let row_cy = box_rect.top() + extra + 28.0;
    theme::round_rect(ui.painter(), box_rect, 8.0, theme::COMPOSER_BG());
    ui.painter().rect_stroke(
        box_rect,
        8.0,
        egui::Stroke::new(1.0_f32, theme::palette().border_muted),
        egui::StrokeKind::Inside,
    );

    // Edit bar (above the input, inside the composer) when editing a message.
    if editing {
        let bar_cy = box_rect.top() + extra / 2.0;
        draw(
            ui.painter(),
            Icon::Pencil,
            Rect::from_center_size(Pos2::new(box_rect.left() + 20.0, bar_cy), Vec2::splat(14.0)),
            theme::TEXT_MUTED(),
            1.6,
        );
        ui.painter().text(
            Pos2::new(box_rect.left() + 34.0, bar_cy),
            Align2::LEFT_CENTER,
            "Editing message",
            egui::FontId::proportional(12.5),
            theme::TEXT_NORMAL(),
        );
        let snippet: String = app
            .store
            .editing
            .as_ref()
            .map(|e| e.draft.replace('\n', " ").chars().take(100).collect())
            .unwrap_or_default();
        theme::text_fit(
            ui.painter(),
            Pos2::new(box_rect.left() + 144.0, bar_cy),
            Align2::LEFT_CENTER,
            &snippet,
            12.0,
            theme::TEXT_FAINT(),
            (box_rect.right() - 60.0 - (box_rect.left() + 144.0)).max(30.0),
        );
        let xr = Rect::from_center_size(Pos2::new(box_rect.right() - 22.0, bar_cy), Vec2::splat(22.0));
        let xresp = ui.interact(xr, Id::new("edit-cancel"), Sense::click());
        let xresp = xresp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let xbg = theme::animate_color(
            ui.ctx(),
            xresp.id.with("hover-bg"),
            if xresp.hovered() {
                theme::c(0x44474e)
            } else {
                Color32::TRANSPARENT
            },
            150.0,
            theme::Easing::EaseOut,
        );
        if xbg.a() > 0 {
            theme::round_rect(ui.painter(), xr, 4.0, xbg);
        }
        draw(ui.painter(), Icon::Close, xr.shrink(5.0), theme::TEXT_MUTED(), 1.8);
        let xresp = xresp.on_hover_text("Cancel edit");
        if xresp.clicked() {
            app.store.editing = None;
        }
    } else if let Some(reply_id) = reply_target {
        let target = app
            .store
            .messages
            .get(&channel_id)
            .and_then(|l| l.iter().find(|m| m.id == reply_id))
            .cloned();
        let bar_cy = box_rect.top() + extra / 2.0;
        draw(
            ui.painter(),
            Icon::Reply,
            Rect::from_center_size(Pos2::new(box_rect.left() + 20.0, bar_cy), Vec2::splat(14.0)),
            theme::TEXT_MUTED(),
            1.6,
        );
        if let Some(t) = &target {
            let name = t.author.display_name().to_string();
            let name_rect = ui.painter().text(
                Pos2::new(box_rect.left() + 34.0, bar_cy),
                Align2::LEFT_CENTER,
                format!("Replying to {name}"),
                egui::FontId::proportional(12.5),
                theme::TEXT_NORMAL(),
            );
            let snippet: String = t.content.replace('\n', " ").chars().take(100).collect();
            theme::text_fit(
                ui.painter(),
                Pos2::new(name_rect.right() + 8.0, bar_cy),
                Align2::LEFT_CENTER,
                &snippet,
                12.0,
                theme::TEXT_FAINT(),
                (box_rect.right() - 60.0 - name_rect.right() - 8.0).max(30.0),
            );
        } else {
            ui.painter().text(
                Pos2::new(box_rect.left() + 34.0, bar_cy),
                Align2::LEFT_CENTER,
                "Replying to a message",
                egui::FontId::proportional(12.5),
                theme::TEXT_NORMAL(),
            );
        }
        let xr = Rect::from_center_size(Pos2::new(box_rect.right() - 22.0, bar_cy), Vec2::splat(22.0));
        let xresp = ui.interact(xr, Id::new("reply-cancel"), Sense::click());
        let xresp = xresp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let xbg = theme::animate_color(
            ui.ctx(),
            xresp.id.with("hover-bg"),
            if xresp.hovered() {
                theme::c(0x44474e)
            } else {
                Color32::TRANSPARENT
            },
            150.0,
            theme::Easing::EaseOut,
        );
        if xbg.a() > 0 {
            theme::round_rect(ui.painter(), xr, 4.0, xbg);
        }
        draw(ui.painter(), Icon::Close, xr.shrink(5.0), theme::TEXT_MUTED(), 1.8);
        let xresp = xresp.on_hover_text("Cancel reply");
        if xresp.clicked() {
            app.store.draft_replies.remove(&channel_id);
        }
    }

    // + attach button
    let attach = Rect::from_center_size(
        Pos2::new(box_rect.left() + 18.0, row_cy),
        Vec2::splat(28.0),
    );
    let attach_resp = ui.interact(attach, Id::new("attach"), Sense::click());
    let attach_resp = attach_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let attach_bg = theme::animate_color(
        ui.ctx(),
        attach_resp.id.with("hover-bg"),
        if attach_resp.hovered() {
            theme::c(0x44474e)
        } else {
            Color32::TRANSPARENT
        },
        200.0,
        theme::Easing::EaseOut,
    );
    if attach_bg.a() > 0 {
        ui.painter().circle_filled(attach.center(), 13.0, attach_bg);
    }
    let attach_active = matches!(app.store.popout, Some(Popout::AttachMenu { .. }));
    draw(
        ui.painter(),
        Icon::Attach,
        attach.shrink(4.0),
        if attach_active || attach_resp.hovered() {
            theme::TEXT_BRIGHT()
        } else {
            theme::TEXT_MUTED()
        },
        2.0,
    );
    let attach_clicked = attach_resp.clicked();
    let _ = attach_resp.on_hover_text("Create Poll / Upload a File");
    if attach_clicked {
        let at = Pos2::new(box_rect.left() + 4.0, box_rect.top() - 88.0);
        app.store.popout = if matches!(app.store.popout, Some(Popout::AttachMenu { .. })) {
            None
        } else {
            Some(Popout::AttachMenu { at })
        };
    }

    // Sticker / GIF / emoji buttons (right): official `.buttons_2x8-Qn` is a
    // 56px-tall 32px-button row with 8px gaps and 6px trailing margin.
    let sticker_r = Rect::from_center_size(
        Pos2::new(box_rect.right() - 102.0, row_cy),
        Vec2::splat(32.0),
    );
    let gif_r = Rect::from_center_size(
        Pos2::new(box_rect.right() - 62.0, row_cy),
        Vec2::splat(32.0),
    );
    let emoji_r = Rect::from_center_size(
        Pos2::new(box_rect.right() - 22.0, row_cy),
        Vec2::splat(32.0),
    );
    for (id, icon, r) in [
        ("sticker-btn", Icon::Sticker, sticker_r),
        ("gif-btn", Icon::Gif, gif_r),
        ("emoji-btn", Icon::Emoji, emoji_r),
    ] {
        let resp = ui.interact(r, Id::new(id), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let active = (id == "sticker-btn"
            && matches!(app.store.popout, Some(Popout::StickerPicker { .. })))
            || (id == "gif-btn" && matches!(app.store.popout, Some(Popout::GifPicker { .. })))
            || (id == "emoji-btn" && matches!(app.store.popout, Some(Popout::EmojiPicker { .. })));
        // Official `.emojiButton_2x8-Qn` / `.stickerButton_2x8-Qn`:
        // transition-duration .2s on the hover background.
        let bg = theme::animate_color(
            ui.ctx(),
            resp.id.with("hover-bg"),
            if resp.hovered() || active {
                theme::c(0x44474e)
            } else {
                Color32::TRANSPARENT
            },
            200.0,
            theme::Easing::EaseOut,
        );
        if bg.a() > 0 {
            theme::round_rect(ui.painter(), r, 8.0, bg);
        }
        let fg = if active { theme::TEXT_BRIGHT() } else { theme::TEXT_MUTED() };
        draw(ui.painter(), icon, r.shrink(6.0), fg, 2.0);
        let resp = resp.on_hover_text(match id {
            "sticker-btn" => "Stickers",
            "gif-btn" => "GIF",
            _ => "Emoji",
        });
        if id == "emoji-btn" && resp.clicked() {
            let at = Pos2::new(box_rect.right() - 424.0, box_rect.top() - 460.0 + extra);
            let close = matches!(app.store.popout, Some(Popout::EmojiPicker { .. }));
            app.store.popout = if close {
                None
            } else {
                Some(Popout::EmojiPicker { at, react_to: None })
            };
        }
        if id == "sticker-btn" && resp.clicked() {
            let at = Pos2::new(box_rect.right() - 424.0, box_rect.top() - 460.0 + extra);
            let close = matches!(app.store.popout, Some(Popout::StickerPicker { .. }));
            app.store.popout = if close {
                None
            } else {
                Some(Popout::StickerPicker { at })
            };
        }
        if id == "gif-btn" && resp.clicked() {
            let at = Pos2::new(box_rect.right() - 424.0, box_rect.top() - 460.0 + extra);
            let close = matches!(app.store.popout, Some(Popout::GifPicker { .. }));
            if close {
                app.close_gif_picker();
            } else {
                app.open_gif_picker(at);
            }
        }
    }

    // Text edit (lower part of the box when the reply bar is visible)
    let edit_rect = Rect::from_min_max(
        Pos2::new(box_rect.left() + 39.0, box_rect.top() + extra + 4.0),
        Pos2::new(box_rect.right() - 124.0, box_rect.bottom() - 4.0),
    );
    // ── @mention / #channel autocomplete state ──────────────────────────
    let draft_snapshot = app.store.drafts.get(&channel_id).cloned().unwrap_or_default();
    let ac = if app.composer_focused && !editing {
        crate::autocomplete::detect(&app.store, channel_id, &draft_snapshot)
    } else {
        None
    };
    let mut ac_applied = false;
    let mut ac_open = false;
    if let Some(state) = &ac {
        if app.ac_key != state.key {
            app.ac_key = state.key.clone();
            app.ac_index = 0;
            app.ac_dismissed = None;
        }
        let dismissed = app.ac_dismissed.as_deref() == Some(state.key.as_str());
        if !dismissed && !state.candidates.is_empty() {
            ac_open = true;
            let n = state.candidates.len();
            if app.ac_index >= n {
                app.ac_index = 0;
            }
            let mut pick: Option<usize> = None;
            let mut close = false;
            ui.ctx().input_mut(|i| {
                let down = i.key_pressed(egui::Key::ArrowDown);
                let up = i.key_pressed(egui::Key::ArrowUp);
                let esc = i.key_pressed(egui::Key::Escape);
                let accept = (i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Tab))
                    && !i.modifiers.shift;
                if down {
                    app.ac_index = (app.ac_index + 1) % n;
                }
                if up {
                    app.ac_index = (app.ac_index + n - 1) % n;
                }
                if esc {
                    close = true;
                }
                if accept {
                    pick = Some(app.ac_index);
                }
                if down || up || esc || accept {
                    // Swallow the keys so the TextEdit neither moves the caret
                    // nor inserts a newline/tab, and Enter doesn't send.
                    i.events.retain(|e| {
                        !matches!(
                            e,
                            egui::Event::Key { key, pressed: true, .. }
                                if (*key == egui::Key::ArrowDown && down)
                                    || (*key == egui::Key::ArrowUp && up)
                                    || (*key == egui::Key::Escape && esc)
                                    || ((*key == egui::Key::Enter || *key == egui::Key::Tab) && accept)
                        )
                    });
                }
            });
            if close {
                app.ac_dismissed = Some(state.key.clone());
                ac_open = false;
            }
            if let Some(idx) = pick {
                if let Some(insertion) = state.insertion(idx) {
                    let new_draft = format!("{}{}", &draft_snapshot[..state.start], insertion);
                    if let Some(d) = app.store.drafts.get_mut(&channel_id) {
                        *d = new_draft;
                    }
                    app.ac_index = 0;
                    app.ac_key.clear();
                    app.ac_dismissed = None;
                    ac_open = false;
                    ac_applied = true;
                }
            }
        }
    }
    let _ = ac_applied;

    // Enter-to-send (or Enter-to-save while editing): swallow the Enter key
    // event before the TextEdit sees it so no newline gets inserted
    // (Shift+Enter still inserts a newline). Escape cancels an edit.
    // `composer_focused` is last frame's `resp.has_focus()`; also consult
    // egui's live memory focus so the first frame after requesting focus
    // still routes Enter correctly.
    let mut send = false;
    let mut cancel_edit = false;
    let composer_has_focus = app.composer_focused
        || ui
            .memory(|m| m.has_focus(Id::new("composer-input")));
    if composer_has_focus {
        ui.ctx().input_mut(|i| {
            if i.key_pressed(egui::Key::Enter) && !i.modifiers.shift {
                send = true;
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key {
                            key: egui::Key::Enter,
                            pressed: true,
                            ..
                        }
                    )
                });
            }
            if editing && i.key_pressed(egui::Key::Escape) {
                cancel_edit = true;
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key {
                            key: egui::Key::Escape,
                            pressed: true,
                            ..
                        }
                    )
                });
            }
        });
    }

    let resp = if editing {
        let edit = app.store.editing.as_mut().expect("editing message state");
        ui.put(
            edit_rect,
            egui::TextEdit::multiline(&mut edit.draft)
                .id(Id::new("composer-input"))
                .desired_rows(1)
                .vertical_align(egui::Align::Center)
                .hint_text(egui::RichText::new("Editing message"))
                .font(egui::TextStyle::Body)
                .text_color(theme::TEXT_NORMAL())
                .frame(false),
        )
    } else {
        let draft = app.store.drafts.entry(channel_id).or_default();
        ui.put(
            edit_rect,
            egui::TextEdit::multiline(draft)
                .id(Id::new("composer-input"))
                .desired_rows(1)
                .vertical_align(egui::Align::Center)
                .hint_text(egui::RichText::new(format!(
                    "Message {}",
                    app.store
                        .channels
                        .get(&channel_id)
                        .map(|c| {
                            if c.is_dm() {
                                format!("@{}", c.display_name())
                            } else {
                                format!("#{}", c.display_name())
                            }
                        })
                        .unwrap_or_default()
                )))
                .font(egui::TextStyle::Body)
                .text_color(theme::TEXT_NORMAL())
                .frame(false),
        )
    };
    app.composer_focused = resp.has_focus();
    if cancel_edit {
        app.store.editing = None;
    }

    // ── Autocomplete popup above the composer ───────────────────────────
    if ac_open && !ac_applied {
        if let Some(state) = ac.as_ref() {
            let popup_w = 330.0_f32.min((width - 24.0).max(240.0));
            let row_h = 36.0;
            let header_h = 26.0;
            let popup_h = header_h + state.candidates.len() as f32 * row_h + 6.0;
            let pos = Pos2::new(
                (box_rect.left() + 8.0).min(ui.ctx().screen_rect().right() - popup_w - 4.0),
                (box_rect.top() - popup_h - 6.0).max(4.0),
            );
            let selected = app.ac_index;
            let area_ctx = ui.ctx().clone();
            egui::Area::new(Id::new("composer-autocomplete"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(&area_ctx, |ui| {
                    let panel = Rect::from_min_size(pos, Vec2::new(popup_w, popup_h));
                    let bg = theme::c(0x2b2d31);
                    theme::round_rect(ui.painter(), panel, 8.0, bg);
                    theme::stroke_rect(
                        ui.painter(),
                        panel,
                        8.0,
                        egui::Stroke::new(1.0_f32, theme::c(0x1e1f22)),
                    );
                    ui.painter().text(
                        Pos2::new(panel.left() + 12.0, panel.top() + header_h / 2.0 + 1.0),
                        Align2::LEFT_CENTER,
                        match state.kind {
                            crate::autocomplete::AcKind::User => "MEMBERS",
                            crate::autocomplete::AcKind::Channel => "TEXT CHANNELS",
                        },
                        egui::FontId::proportional(11.0),
                        theme::TEXT_MUTED(),
                    );
                    let mut click: Option<usize> = None;
                    for (idx, c) in state.candidates.iter().enumerate() {
                        let row = Rect::from_min_size(
                            Pos2::new(
                                panel.left() + 4.0,
                                panel.top() + header_h + idx as f32 * row_h,
                            ),
                            Vec2::new(popup_w - 8.0, row_h - 2.0),
                        );
                        let resp = ui.interact(
                            row,
                            Id::new("ac-candidate").with(idx),
                            Sense::click(),
                        );
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let is_sel = idx == selected || resp.hovered();
                        let sel_bg = theme::over(theme::c(0x393c41), bg);
                        if is_sel {
                            theme::round_rect(ui.painter(), row, 4.0, theme::c(0x393c41));
                        }
                        let icon_rect = Rect::from_center_size(
                            Pos2::new(row.left() + 20.0, row.center().y),
                            Vec2::splat(24.0),
                        );
                        match state.kind {
                            crate::autocomplete::AcKind::User => {
                                if let Some(u) = app.store.find_user(c.id) {
                                    avatar(
                                        ui.painter(),
                                        icon_rect,
                                        &app.textures,
                                        &u,
                                        Some(app.store.indicator_of(u.id)),
                                        if is_sel { sel_bg } else { bg },
                                    );
                                } else {
                                    ui.painter().circle_filled(icon_rect.center(), 10.0, theme::BLURPLE);
                                }
                            }
                            crate::autocomplete::AcKind::Channel => {
                                draw(
                                    ui.painter(),
                                    Icon::Hash,
                                    icon_rect.shrink(5.0),
                                    theme::TEXT_MUTED(),
                                    2.0,
                                );
                            }
                        }
                        theme::text_fit(
                            ui.painter(),
                            Pos2::new(row.left() + 40.0, row.center().y - 6.0),
                            Align2::LEFT_CENTER,
                            &c.label,
                            14.0,
                            theme::TEXT_BRIGHT(),
                            row.width() - 48.0,
                        );
                        if let Some(sub) = &c.sub {
                            theme::text_fit(
                                ui.painter(),
                                Pos2::new(row.left() + 40.0, row.center().y + 8.0),
                                Align2::LEFT_CENTER,
                                sub,
                                11.5,
                                theme::TEXT_MUTED(),
                                row.width() - 48.0,
                            );
                        }
                        if resp.clicked() {
                            click = Some(idx);
                        }
                    }
                    if let Some(idx) = click {
                        if let Some(insertion) = state.insertion(idx) {
                            let new_draft =
                                format!("{}{}", &draft_snapshot[..state.start], insertion);
                            if let Some(d) = app.store.drafts.get_mut(&channel_id) {
                                *d = new_draft;
                            }
                            app.ac_index = 0;
                            app.ac_key.clear();
                            app.ac_dismissed = None;
                        }
                    }
                });
        }
    }

    if send && resp.has_focus() {
        if app.store.editing.as_ref().is_some_and(|e| e.channel_id == channel_id) {
            let edit = app.store.editing.as_ref().unwrap().clone();
            if edit.draft.trim().is_empty() {
                app.store.editing = None;
            } else {
                app.submit_edit(edit.channel_id, edit.message_id, edit.draft);
            }
        } else {
            let content = app
                .store
                .drafts
                .get(&channel_id)
                .cloned()
                .unwrap_or_default();
            let content = content.trim().to_string();
            let files = app.store.draft_attachments_for(channel_id).to_vec();
            if !content.is_empty() || !files.is_empty() {
                let reply_to = app
                    .store
                    .draft_replies
                    .get(&channel_id)
                    .copied()
                    .filter(|rid| {
                        app.store
                            .messages
                            .get(&channel_id)
                            .map(|l| l.iter().any(|m| m.id == *rid))
                            .unwrap_or(false)
                    });
                if files.is_empty() {
                    app.send_message(channel_id, content, reply_to);
                } else {
                    app.send_attachments(channel_id, content, reply_to, files);
                }
            }
            if let Some(d) = app.store.drafts.get_mut(&channel_id) {
                d.clear();
            }
        }
    }
}

// ── Pinned messages panel ───────────────────────────────────────────────────

fn pinned_panel(app: &mut AetherApp, ui: &mut egui::Ui) {
    let Some(channel_id) = app.store.selected_channel else {
        return;
    };
    let bounds = ui.max_rect();
    let w = 340.0_f32.min((bounds.width() - 24.0).max(220.0));
    let panel = Rect::from_min_max(
        Pos2::new(bounds.right() - w - 12.0, bounds.top() + 8.0),
        Pos2::new(bounds.right() - 12.0, bounds.bottom() - 8.0),
    );
    // soft drop shadow
    ui.painter().rect_filled(panel.translate(Vec2::new(0.0, 2.0)), 8.0, theme::rgba(0x000000, 70));
    theme::round_rect(ui.painter(), panel, 8.0, theme::c(0x2b2d31));
    ui.painter().rect_stroke(
        panel,
        8.0,
        egui::Stroke::new(1.0, theme::c(0x1e1f22)),
        egui::StrokeKind::Inside,
    );

    let header_h = 44.0;
    ui.painter().text(
        Pos2::new(panel.left() + 16.0, panel.top() + header_h / 2.0),
        Align2::LEFT_CENTER,
        "Pinned Messages",
        egui::FontId::proportional(15.0),
        theme::TEXT_BRIGHT(),
    );
    let close = Rect::from_center_size(
        Pos2::new(panel.right() - 22.0, panel.top() + header_h / 2.0),
        Vec2::splat(24.0),
    );
    let cresp = ui.interact(close, Id::new("pins-close"), Sense::click());
    let cresp = cresp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if cresp.hovered() {
        theme::round_rect(ui.painter(), close, 4.0, theme::c(0x3a3c42));
    }
    draw(ui.painter(), Icon::Close, close.shrink(5.0), theme::TEXT_MUTED(), 1.8);
    if cresp.clicked() {
        app.store.pins_open = false;
    }
    ui.painter().line_segment(
        [
            Pos2::new(panel.left() + 8.0, panel.top() + header_h),
            Pos2::new(panel.right() - 8.0, panel.top() + header_h),
        ],
        egui::Stroke::new(1.0, theme::DIVIDER()),
    );

    let list_rect = Rect::from_min_max(
        Pos2::new(panel.left() + 8.0, panel.top() + header_h + 6.0),
        Pos2::new(panel.right() - 8.0, panel.bottom() - 6.0),
    );
    let pins = app.store.pins.get(&channel_id).cloned();
    match pins {
        None => {
            ui.painter().text(
                list_rect.center(),
                Align2::CENTER_CENTER,
                "Loading pinned messages…",
                egui::FontId::proportional(12.5),
                theme::TEXT_MUTED(),
            );
        }
        Some(list) if list.is_empty() => {
            ui.painter().text(
                Pos2::new(list_rect.center().x, list_rect.top() + 40.0),
                Align2::CENTER_CENTER,
                "No pinned messages",
                egui::FontId::proportional(14.0),
                theme::TEXT_NORMAL(),
            );
            ui.painter().text(
                Pos2::new(list_rect.center().x, list_rect.top() + 62.0),
                Align2::CENTER_CENTER,
                "Any messages you pin will appear here.",
                egui::FontId::proportional(12.0),
                theme::TEXT_MUTED(),
            );
        }
        Some(list) => {
            ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("pins-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(6.0);
                        for m in list.iter().rev() {
                            pinned_row(app, ui, m);
                            ui.add_space(4.0);
                        }
                        ui.add_space(6.0);
                    });
            });
        }
    }
}

fn pinned_row(app: &AetherApp, ui: &mut egui::Ui, m: &Message) {
    let width = ui.available_width();
    let text_w = (width - 64.0).max(60.0);
    let galley = ui.painter().layout(
        m.content.clone(),
        egui::FontId::proportional(13.0),
        theme::TEXT_NORMAL(),
        text_w,
    );
    let h = 36.0 + galley.size().y + 12.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    theme::round_rect(ui.painter(), rect, 6.0, theme::c(0x313338));
    let av = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.top() + 10.0), Vec2::splat(32.0));
    avatar(
        ui.painter(),
        av,
        &app.textures,
        &m.author,
        Some(app.store.indicator_of(m.author.id)),
        theme::c(0x313338),
    );
    let name_color = app.store.message_color_for(app.store.selected_guild, m.author.id);
    ui.painter().text(
        Pos2::new(av.right() + 8.0, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        m.author.display_name(),
        egui::FontId::proportional(14.0),
        name_color,
    );
    let dt: DateTime<Local> = m.timestamp.into();
    ui.painter().text(
        Pos2::new(rect.right() - 10.0, rect.top() + 20.0),
        Align2::RIGHT_CENTER,
        dt.format("%m/%d/%Y %H:%M").to_string(),
        egui::FontId::proportional(10.5),
        theme::TEXT_FAINT(),
    );
    ui.painter().galley(Pos2::new(rect.left() + 50.0, rect.top() + 36.0), galley, theme::TEXT_NORMAL());
}
// ── Threads panel / Mentions inbox ─────────────────────────────────────────

fn side_panel_rect(ui: &mut egui::Ui) -> Rect {
    let bounds = ui.max_rect();
    let w = 340.0_f32.min((bounds.width() - 24.0).max(220.0));
    Rect::from_min_max(
        Pos2::new(bounds.right() - w - 12.0, bounds.top() + 8.0),
        Pos2::new(bounds.right() - 12.0, bounds.bottom() - 8.0),
    )
}

/// Shared frame + title + close button for the right-side floating panels.
/// Returns true when the close button was clicked.
fn side_panel_frame(ui: &mut egui::Ui, panel: Rect, title: &str, close_id: &str) -> bool {
    ui.painter()
        .rect_filled(panel.translate(Vec2::new(0.0, 2.0)), 8.0, theme::rgba(0x000000, 70));
    theme::round_rect(ui.painter(), panel, 8.0, theme::c(0x2b2d31));
    ui.painter().rect_stroke(
        panel,
        8.0,
        egui::Stroke::new(1.0, theme::c(0x1e1f22)),
        egui::StrokeKind::Inside,
    );
    let header_h = 44.0;
    ui.painter().text(
        Pos2::new(panel.left() + 16.0, panel.top() + header_h / 2.0),
        Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(15.0),
        theme::TEXT_BRIGHT(),
    );
    let close = Rect::from_center_size(
        Pos2::new(panel.right() - 22.0, panel.top() + header_h / 2.0),
        Vec2::splat(24.0),
    );
    let cresp = ui.interact(close, Id::new(close_id), Sense::click());
    let cresp = cresp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if cresp.hovered() {
        theme::round_rect(ui.painter(), close, 4.0, theme::c(0x3a3c42));
    }
    draw(ui.painter(), Icon::Close, close.shrink(5.0), theme::TEXT_MUTED(), 1.8);
    ui.painter().line_segment(
        [
            Pos2::new(panel.left() + 8.0, panel.top() + header_h),
            Pos2::new(panel.right() - 8.0, panel.top() + header_h),
        ],
        egui::Stroke::new(1.0, theme::DIVIDER()),
    );
    cresp.clicked()
}

/// Threads side panel (channel header → Threads button): active and archived
/// threads of the current channel (or its parent when inside a thread), plus
/// a "New Thread" action.
fn threads_panel(app: &mut AetherApp, ui: &mut egui::Ui) {
    let Some(channel_id) = app.store.selected_channel else {
        return;
    };
    let parent = app
        .store
        .thread_parent(channel_id)
        .unwrap_or(channel_id);
    let panel = side_panel_rect(ui);
    if side_panel_frame(ui, panel, "Threads", "threads-close") {
        app.store.threads_open = false;
    }
    let header_h = 44.0;

    // "New Thread" action right under the header.
    let new_btn = Rect::from_min_size(
        Pos2::new(panel.left() + 12.0, panel.top() + header_h + 10.0),
        Vec2::new(panel.width() - 24.0, 32.0),
    );
    if theme::button(
        ui,
        new_btn,
        "+  New Thread",
        theme::c(0x4e5058),
        theme::TEXT_BRIGHT(),
        4.0,
        13.5,
    ) {
        app.open_new_thread(parent, None);
    }

    let list_rect = Rect::from_min_max(
        Pos2::new(panel.left() + 8.0, new_btn.bottom() + 6.0),
        Pos2::new(panel.right() - 8.0, panel.bottom() - 6.0),
    );
    let all = app.store.all_threads_of(parent);
    let active: Vec<_> = all.iter().filter(|t| !t.is_archived()).cloned().collect();
    let archived: Vec<_> = all.iter().filter(|t| t.is_archived()).cloned().collect();
    let archived_loaded = app.store.demo || app.store.archived_loaded.contains(&parent);
    let mut open: Option<u64> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("threads-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.painter().text(
                    Pos2::new(ui.min_rect().left() + 8.0, ui.cursor().min.y + 8.0),
                    Align2::LEFT_CENTER,
                    "ACTIVE THREADS",
                    egui::FontId::proportional(11.0),
                    theme::TEXT_MUTED(),
                );
                ui.add_space(20.0);
                if active.is_empty() {
                    ui.painter().text(
                        Pos2::new(ui.min_rect().left() + 8.0, ui.cursor().min.y + 6.0),
                        Align2::LEFT_TOP,
                        "No active threads",
                        egui::FontId::proportional(12.5),
                        theme::TEXT_FAINT(),
                    );
                    ui.add_space(26.0);
                } else {
                    for th in &active {
                        if thread_panel_row(app, ui, th) {
                            open = Some(th.id);
                        }
                        ui.add_space(3.0);
                    }
                }
                ui.add_space(8.0);
                ui.painter().text(
                    Pos2::new(ui.min_rect().left() + 8.0, ui.cursor().min.y + 8.0),
                    Align2::LEFT_CENTER,
                    "ARCHIVED THREADS",
                    egui::FontId::proportional(11.0),
                    theme::TEXT_MUTED(),
                );
                ui.add_space(20.0);
                if !archived_loaded {
                    ui.painter().text(
                        Pos2::new(ui.min_rect().left() + 8.0, ui.cursor().min.y + 6.0),
                        Align2::LEFT_TOP,
                        "Loading archived threads…",
                        egui::FontId::proportional(12.5),
                        theme::TEXT_FAINT(),
                    );
                    ui.add_space(24.0);
                } else if archived.is_empty() {
                    ui.painter().text(
                        Pos2::new(ui.min_rect().left() + 8.0, ui.cursor().min.y + 6.0),
                        Align2::LEFT_TOP,
                        "No archived threads",
                        egui::FontId::proportional(12.5),
                        theme::TEXT_FAINT(),
                    );
                    ui.add_space(24.0);
                } else {
                    for th in &archived {
                        if thread_panel_row(app, ui, th) {
                            open = Some(th.id);
                        }
                        ui.add_space(3.0);
                    }
                }
                ui.add_space(6.0);
            });
    });

    if let Some(tid) = open {
        app.open_thread(tid);
    }
}

fn thread_panel_row(app: &AetherApp, ui: &mut egui::Ui, th: &aether_models::Channel) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 52.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        theme::round_rect(ui.painter(), rect, 6.0, theme::c(0x393c41));
    }
    let unread = app.store.unread_channels.contains(&th.id);
    let icon_r = Rect::from_center_size(
        Pos2::new(rect.left() + 20.0, rect.center().y),
        Vec2::splat(18.0),
    );
    draw(
        ui.painter(),
        Icon::Threads,
        icon_r,
        if unread { theme::TEXT_BRIGHT() } else { theme::TEXT_MUTED() },
        1.8,
    );
    let tx = rect.left() + 38.0;
    let max_w = (rect.right() - 10.0 - tx).max(40.0);
    theme::text_fit(
        ui.painter(),
        Pos2::new(tx, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        &th.display_name(),
        13.5,
        theme::TEXT_BRIGHT(),
        max_w,
    );
    let count = th.message_count();
    let mut sub = format!("{} {}", count, if count == 1 { "message" } else { "messages" });
    if let Some(m) = &th.thread_metadata {
        if m.archived {
            sub.push_str(" · Archived");
        }
    }
    if let Some(mc) = th.member_count {
        sub.push_str(&format!(" · {mc} {}", if mc == 1 { "member" } else { "members" }));
    }
    theme::text_fit(
        ui.painter(),
        Pos2::new(tx, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        &sub,
        11.5,
        theme::TEXT_MUTED(),
        max_w,
    );
    if unread {
        ui.painter().circle_filled(
            Pos2::new(rect.right() - 14.0, rect.center().y),
            4.0,
            Color32::WHITE,
        );
    }
    resp.clicked()
}

/// Mentions inbox panel (channel header → Inbox button): recent messages that
/// mention us across channels, newest first, click to jump to the message's
/// channel.
fn inbox_panel(app: &mut AetherApp, ui: &mut egui::Ui) {
    let panel = side_panel_rect(ui);
    if side_panel_frame(ui, panel, "Mentions", "inbox-close") {
        app.store.inbox_open = false;
    }
    let header_h = 44.0;
    let list_rect = Rect::from_min_max(
        Pos2::new(panel.left() + 8.0, panel.top() + header_h + 6.0),
        Pos2::new(panel.right() - 8.0, panel.bottom() - 6.0),
    );
    let entries = app.store.mentions_inbox.clone();
    let mut jump: Option<(Option<u64>, u64)> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("inbox-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(6.0);
                if entries.is_empty() {
                    ui.add_space(24.0);
                    let cx = ui.min_rect().left() + ui.available_width() / 2.0;
                    ui.painter().text(
                        Pos2::new(cx, ui.cursor().min.y),
                        Align2::CENTER_CENTER,
                        "No mentions yet",
                        egui::FontId::proportional(14.5),
                        theme::TEXT_NORMAL(),
                    );
                    ui.add_space(22.0);
                    ui.painter().text(
                        Pos2::new(cx, ui.cursor().min.y),
                        Align2::CENTER_CENTER,
                        "When someone @mentions you, it will show up here.",
                        egui::FontId::proportional(12.0),
                        theme::TEXT_MUTED(),
                    );
                    ui.add_space(24.0);
                } else {
                    for e in entries.iter().take(40) {
                        if inbox_row(app, ui, e) {
                            jump = Some((e.guild_id, e.message.channel_id));
                        }
                        ui.add_space(4.0);
                    }
                }
                ui.add_space(6.0);
            });
    });

    if let Some((guild, channel)) = jump {
        app.store.inbox_open = false;
        app.open_channel_in(guild, channel);
    }
}

fn inbox_row(app: &AetherApp, ui: &mut egui::Ui, e: &crate::store::MentionEntry) -> bool {
    let m = &e.message;
    let width = ui.available_width();
    let text_w = (width - 64.0).max(60.0);
    let snippet: String = {
        let users = app.store.resolve_users_map();
        let channels = app.store.resolve_channels_map();
        let resolved = markdown::Resolve {
            users: &users,
            channels: &channels,
            spoilers_revealed: &app.store.spoilers_revealed,
            textures: None,
        };
        markdown::plain_text(&m.content, &resolved)
            .chars()
            .take(160)
            .collect()
    };
    let galley = ui.painter().layout(
        snippet,
        egui::FontId::proportional(13.0),
        theme::TEXT_NORMAL(),
        text_w,
    );
    let h = 40.0 + galley.size().y + 10.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let panel_bg = theme::c(0x2b2d31);
    let row_bg = if resp.hovered() {
        let fill = theme::c(0x393c41);
        theme::round_rect(ui.painter(), rect, 6.0, fill);
        theme::over(fill, panel_bg)
    } else {
        panel_bg
    };
    let av = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.top() + 10.0), Vec2::splat(32.0));
    avatar(
        ui.painter(),
        av,
        &app.textures,
        &m.author,
        Some(app.store.indicator_of(m.author.id)),
        row_bg,
    );
    let tx = rect.left() + 50.0;
    let ch_name = app
        .store
        .channels
        .get(&m.channel_id)
        .map(|c| {
            if c.is_dm() {
                format!("@{}", c.display_name())
            } else {
                format!("#{}", c.display_name())
            }
        })
        .unwrap_or_else(|| "unknown channel".into());
    let guild = e
        .guild_id
        .and_then(|gid| app.store.guilds.get(&gid))
        .map(|g| g.name.clone());
    let mut head = format!("{}  ·  {}", m.author.display_name(), ch_name);
    if let Some(g) = guild {
        head.push_str(&format!("  ·  {g}"));
    }
    theme::text_fit(
        ui.painter(),
        Pos2::new(tx, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        &head,
        12.5,
        theme::TEXT_BRIGHT(),
        (rect.right() - 10.0 - tx).max(40.0),
    );
    let dt: DateTime<Local> = m.timestamp.into();
    ui.painter().text(
        Pos2::new(rect.right() - 10.0, rect.top() + 34.0),
        Align2::RIGHT_CENTER,
        dt.format("%m/%d %H:%M").to_string(),
        egui::FontId::proportional(10.5),
        theme::TEXT_FAINT(),
    );
    ui.painter().galley(
        Pos2::new(tx, rect.top() + 36.0),
        galley,
        theme::TEXT_NORMAL(),
    );
    resp.clicked()
}


#[cfg(test)]
mod tests {
    use super::*;
    use aether_models::{Attachment, Embed, EmbedImage};

    #[test]
    fn main_layout_constants_match_official_build_698700() {
        // REA analysis of Discord 1.0.9275 `_app.asar` + web build 698700 CSS:
        // --custom-channel-header-height:49px,
        // --custom-channel-textarea-text-area-height:56px,
        // --custom-chat-input-margin-bottom:var(--space-xs)=10px.
        assert_eq!(HEADER_H, 49.0);
        assert_eq!(COMPOSER_H, 66.0);
        // Official `.channelAttachmentArea` padding 20+10 around 200px card.
        assert_eq!(ATTACHMENT_CARD, 200.0);
        assert_eq!(ATTACHMENT_GAP, 24.0);
        assert_eq!(ATTACHMENT_TRAY_H, 230.0);
        assert_eq!(crate::views::guild_sidebar::W, 76.0);
        assert_eq!(crate::views::channel_sidebar::W, 299.0);
        assert_eq!(crate::views::channel_sidebar::HEADER_H, 49.0);
        assert_eq!(crate::views::member_list::W, 268.0);
    }

    #[test]
    fn hover_bar_uses_top_three_quick_reactions() {
        let quick = [
            crate::assets::shortcode_to_unicode("eyes").unwrap(),
            crate::assets::shortcode_to_unicode("tada").unwrap(),
            crate::assets::shortcode_to_unicode("thumbsup").unwrap(),
            crate::assets::shortcode_to_unicode("100").unwrap(),
        ];
        let entries = hover_bar_entries_with_quick(true, false, false, false, &quick);
        assert_eq!(entries[0], Some(HoverAction::Quick(quick[0])));
        assert_eq!(entries[1], Some(HoverAction::Quick(quick[1])));
        assert_eq!(entries[2], Some(HoverAction::Quick(quick[2])));
        assert!(entries[3].is_none(), "separator after quick reactions");
        assert_eq!(entries[4], Some(HoverAction::AddReaction));
        assert_eq!(entries.len(), 7);
    }

    #[test]
    fn hover_bar_matches_official_geometry_and_order() {
        let entries = hover_bar_entries(true, true, true, true);
        assert!(matches!(entries[0], Some(HoverAction::Quick(_))));
        assert!(matches!(entries[1], Some(HoverAction::Quick(_))));
        assert!(matches!(entries[2], Some(HoverAction::Quick(_))));
        assert!(entries[3].is_none(), "separator after quick reactions");
        assert_eq!(entries[4], Some(HoverAction::AddReaction));
        assert_eq!(entries[5], Some(HoverAction::Reply));
        assert_eq!(entries[6], Some(HoverAction::Edit));
        assert_eq!(entries[7], Some(HoverAction::Thread));
        assert_eq!(entries[8], Some(HoverAction::Delete));
        assert_eq!(entries[9], Some(HoverAction::More));
        // 3 quick + 6 action buttons * 24px + 9px separator column
        assert_eq!(hover_bar_width(&entries), 225.0);

        let row = Rect::from_min_max(Pos2::new(0.0, 100.0), Pos2::new(1000.0, 140.0));
        let clip = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1000.0, 800.0));
        let bar = hover_bar_rect(row, clip, 225.0);
        assert_eq!(bar.width(), 225.0);
        assert_eq!(bar.height(), 32.0);
        assert_eq!(bar.right(), 1000.0 - 16.0);
        assert_eq!(bar.top(), 100.0 - 16.0);

        // Without react/edit/thread/delete permissions: Add Reaction, Reply, More.
        let plain = hover_bar_entries(false, false, false, false);
        assert_eq!(
            plain,
            vec![
                Some(HoverAction::AddReaction),
                Some(HoverAction::Reply),
                Some(HoverAction::More)
            ]
        );
        assert_eq!(hover_bar_width(&plain), 72.0);
    }

    #[test]
    fn jump_flash_matches_official_keyframe_curve() {
        // 0-11.11% transparent, 33.33%-77.78% full mention background,
        // fade back to transparent at 2.25s.
        assert_eq!(flash_factor(0.0), 0.0);
        assert_eq!(flash_factor(0.25), 0.0);
        assert!((flash_factor(0.5) - 0.5).abs() < 1e-5);
        assert_eq!(flash_factor(0.75), 1.0);
        assert_eq!(flash_factor(1.75), 1.0);
        assert!((flash_factor(2.0) - 0.5).abs() < 1e-5);
        assert_eq!(flash_factor(2.25), 0.0);
        assert_eq!(flash_factor(3.0), 0.0);
    }

    #[test]
    fn gifv_embed_thumbnail_renders_and_hides_bare_link() {
        let store = crate::store::Store::default();
        let mut m = Message {
            content: "https://klipy.com/gifs/rodrick-camera".into(),
            ..Default::default()
        };
        m.embeds.push(Embed {
            kind: Some("gifv".into()),
            url: Some("https://klipy.com/gifs/rodrick-camera".into()),
            thumbnail: Some(EmbedImage {
                url: Some("https://static.klipy.com/ii/35/fDAKLQ3v.webp".into()),
                width: Some(498),
                height: Some(282),
                ..Default::default()
            }),
            ..Default::default()
        });
        let (media, hide) = gif_media_for(&store, &m);
        assert_eq!(media.len(), 1);
        assert_eq!(media[0].src, "https://static.klipy.com/ii/35/fDAKLQ3v.webp");
        assert_eq!((media[0].width, media[0].height), (498, 282));
        assert!(hide, "the bare Klipy URL should be hidden behind the GIF");
    }

    #[test]
    fn gifv_embed_falls_back_to_thumbnail_proxy() {
        let store = crate::store::Store::default();
        let mut m = Message {
            content: "https://klipy.com/gifs/example".into(),
            ..Default::default()
        };
        m.embeds.push(Embed {
            kind: Some("gifv".into()),
            url: Some("https://klipy.com/gifs/example".into()),
            thumbnail: Some(EmbedImage {
                url: None,
                proxy_url: Some("https://images-ext-1.discordapp.net/external/x.webp".into()),
                width: Some(320),
                height: Some(180),
                ..Default::default()
            }),
            ..Default::default()
        });
        let (media, hide) = gif_media_for(&store, &m);
        assert_eq!(media.len(), 1);
        assert!(media[0].src.contains("images-ext-1.discordapp.net"));
        assert!(hide);
    }

    #[test]
    fn image_and_gif_attachments_become_inline_media() {
        let gif = Attachment {
            id: 1,
            filename: "togif.gif".into(),
            url: "https://cdn.discordapp.com/attachments/1/2/togif.gif?ex=1".into(),
            content_type: Some("image/gif".into()),
            width: Some(447),
            height: Some(447),
            ..Default::default()
        };
        let media = attachment_media(&gif).expect("gif attachment renders inline");
        assert_eq!(media.width, 447);
        assert!(media.src.contains("togif.gif"));

        let json = Attachment {
            id: 2,
            filename: "data.json".into(),
            url: "https://cdn.discordapp.com/attachments/1/2/data.json".into(),
            content_type: Some("application/json".into()),
            ..Default::default()
        };
        assert!(attachment_media(&json).is_none());
    }

    #[test]
    fn file_sizes_match_official_filesize_format() {
        assert_eq!(format_file_size(0), "0 bytes");
        assert_eq!(format_file_size(742), "742 bytes");
        assert_eq!(format_file_size(1024), "1.00 KB");
        assert_eq!(format_file_size(1536), "1.50 KB");
        assert_eq!(format_file_size(2_452_224), "2.34 MB");
        assert_eq!(format_file_size(1024 * 1024 * 1024), "1.00 GB");
    }

    #[test]
    fn local_and_non_image_attachments_route_correctly() {
        let local_img = Attachment {
            id: 3,
            filename: "photo.png".into(),
            url: "local:C:\\tmp\\photo.png".into(),
            content_type: Some("image/png".into()),
            ..Default::default()
        };
        let media = attachment_media(&local_img).expect("local image renders inline");
        assert_eq!(media.src, "local:C:\\tmp\\photo.png");
        assert_eq!(
            attachment_open_link(&local_img.url).as_deref(),
            Some("file:///C:/tmp/photo.png")
        );

        let pdf = Attachment {
            id: 4,
            filename: "spec.pdf".into(),
            url: "https://cdn.discordapp.com/attachments/1/2/spec.pdf".into(),
            content_type: Some("application/pdf".into()),
            size: 2_452_224,
            ..Default::default()
        };
        assert!(attachment_media(&pdf).is_none());
        assert_eq!(
            attachment_open_link(&pdf.url).as_deref(),
            Some("https://cdn.discordapp.com/attachments/1/2/spec.pdf")
        );
    }
}
