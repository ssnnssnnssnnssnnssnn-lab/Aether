//! Leftmost 72px guild rail, modeled on the official Discord client:
//! the Discord (Home/DM) button, the "Read All" button (when anything is
//! unread), a divider and the whole server list scroll together in one
//! vertical [`ScrollArea`] with a thin floating scrollbar. The Add Server and
//! Explore buttons are the last entries of that same list (they scroll with
//! it, as in the official client).
//!
//! Icons are rounded squares (16px radius). Active guilds show the long white
//! pill, unread guilds the short pill, and mention counts a red badge.
//!
//! Rows are collected first (state only), painted inside the scroll's content
//! ui, and hit-tested afterwards against the visible slice.

use std::collections::HashMap;

use eframe::egui::{self, Color32, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::theme;

// Official build 698700 defaults (CSS vars from module 419070 + 952007):
// `--custom-guild-list-width = --guildbar-avatar-size (44) +
// --custom-guild-list-padding (16) * 2 = 76px`.
pub const W: f32 = 76.0;
const ICON: f32 = 44.0;
const GAP: f32 = 8.0;
const RADIUS: f32 = 16.0;
const ADD_SERVER_KEY: u64 = u64::MAX;
const EXPLORE_KEY: u64 = u64::MAX - 1;
const READ_ALL_KEY: u64 = u64::MAX - 2;

/// Per-frame hover cache for the rail.
pub type RailHover = HashMap<u64, bool>;

enum RowIcon {
    /// Fixed glyph (home, add-server, explore).
    Glyph { icon: Icon, fg: Color32 },
    /// Guild icon: squircle texture, or initials.
    Guild { gid: u64, initials: String },
}

struct Row {
    /// Key into `rail_hover`.
    key: u64,
    icon: RowIcon,
    fill: Color32,
    pill: f32,
    mentions: u32,
    tooltip: String,
    on_click: Option<u64>,
}

pub fn show(app: &mut AetherApp, ui: &mut egui::Ui) {
    // Hover for *drawing* comes from the previous frame (`app.rail_hover`);
    // this frame's hit-test results are collected here and swapped in at the
    // end, so rows scrolled out of view drop back to false.
    let mut next_hover: RailHover = HashMap::new();
    let cx = W / 2.0;
    let panel = ui.max_rect();

    // ── Collect rows: home, guilds…, then add-server and explore ─────────
    let mut rows: Vec<Row> = Vec::new();

    let home_active = app.store.selected_guild.is_none();
    rows.push(Row {
        key: 0,
        icon: RowIcon::Glyph {
            icon: Icon::Discord,
            fg: Color32::WHITE,
        },
        fill: if home_active {
            theme::BLURPLE
        } else {
            theme::sidebar_surface()
        },
        pill: if home_active { 40.0 } else { 0.0 },
        mentions: 0,
        tooltip: "Direct Messages".into(),
        on_click: Some(0),
    });

    let guild_ids: Vec<u64> = app.store.ordered_guild_ids();
    let mut any_unread_or_mention = false;
    for gid in guild_ids {
        let Some(guild) = app.store.guilds.get(&gid).cloned() else {
            continue;
        };
        let active = app.store.selected_guild == Some(gid);
        let mentions: u32 = app
            .store
            .guild_channels
            .get(&gid)
            .map(|chans| {
                chans
                    .iter()
                    .filter_map(|c| app.store.mention_counts.get(c))
                    .sum()
            })
            .unwrap_or(0);
        let unread = mentions > 0
            || app.store.guild_channels.get(&gid).map(|chans| {
                chans.iter().any(|c| app.store.unread_channels.contains(c))
            }).unwrap_or(false);
        if unread {
            any_unread_or_mention = true;
        }
        rows.push(Row {
            key: gid,
            icon: RowIcon::Guild {
                gid,
                initials: guild.initials(),
            },
            fill: if active {
                theme::BLURPLE
            } else {
                theme::sidebar_surface()
            },
            pill: if active {
                40.0
            } else if unread {
                8.0
            } else {
                0.0
            },
            mentions,
            tooltip: guild.name.clone(),
            on_click: Some(gid),
        });
    }

    for (key, icon, tip) in [
        (ADD_SERVER_KEY, Icon::Plus, "Add a Server"),
        (EXPLORE_KEY, Icon::Compass, "Explore Discoverable Servers"),
    ] {
        rows.push(Row {
            key,
            icon: RowIcon::Glyph {
                icon,
                fg: theme::GREEN,
            },
            fill: theme::sidebar_surface(),
            pill: 0.0,
            mentions: 0,
            tooltip: tip.into(),
            on_click: None,
        });
    }

    // ── Layout constants inside the scroll content ───────────────────────
    // Official `.scroller_5dqHTG` has 4px top padding on Windows; each guild
    // button is 44px with an 8px gap. Home 4..48, optional "Read All" 56..84,
    // divider, guilds from 100 (or 68 without Read All), then Add Server /
    // Explore at the end.
    const TOP_PAD: f32 = 4.0;
    let readall_rel = TOP_PAD + ICON + GAP;
    let divider_rel = if any_unread_or_mention {
        readall_rel + 28.0 + 4.0
    } else {
        TOP_PAD + ICON + GAP
    };
    let guilds_rel = divider_rel + 12.0;
    let guild_count = rows.len() - 3; // home + add + explore
    let add_rel = guilds_rel + guild_count as f32 * (ICON + GAP) + 8.0;
    let explore_rel = add_rel + ICON + GAP;
    let content_h = explore_rel + ICON + 12.0;

    // ── One scroll area for Home + Read All + divider + guilds + Add/Explore
    // Stop above the floating account panel card so its last rows remain
    // reachable (the panel overlays the bottom-left of both sidebar columns).
    let rail_h = (panel.height() - crate::views::user_panel::RESERVED_BOTTOM).max(80.0);
    let viewport = Rect::from_min_size(Pos2::new(panel.left(), panel.top()), Vec2::new(W, rail_h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(viewport), |ui| {
        let mut style: egui::Style = (**ui.style()).clone();
        style.spacing.scroll = rail_scroll_style();
        ui.set_style(style);
        let mut area = egui::ScrollArea::vertical()
            .id_salt("guild-rail-scroll")
            .auto_shrink([false, false])
            .max_height(rail_h)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded);
        // Debug aid for UI review: AETHER_DEMO_RAIL_SCROLL=<px> opens the demo
        // with the rail already scrolled by that many pixels.
        if app.store.demo {
            if let Some(px) = std::env::var("AETHER_DEMO_RAIL_SCROLL")
                .ok()
                .and_then(|s| s.parse::<f32>().ok())
            {
                area = area.vertical_scroll_offset(px);
            }
        }
        area.show(ui, |ui| {
            let (content, _) = ui.allocate_exact_size(Vec2::new(W, content_h), Sense::hover());
            let origin = content.min;
            let clip = ui.clip_rect();

            let home_top = origin.y + TOP_PAD;
            let readall_top = origin.y + readall_rel;
            let divider_y = origin.y + divider_rel;
            let guilds_top = origin.y + guilds_rel;
            let add_top = origin.y + add_rel;
            let explore_top = origin.y + explore_rel;

            let home_rect = rail_rect(cx, home_top);
            let readall_rect = Rect::from_min_size(Pos2::new(cx - 28.0, readall_top), Vec2::new(56.0, 28.0));
            let add_rect = rail_rect(cx, add_top);
            let explore_rect = rail_rect(cx, explore_top);
            let root_rows = &rows[1..rows.len() - 2];
            let tops: Vec<f32> = (0..root_rows.len())
                .map(|i| guilds_top + i as f32 * (ICON + GAP))
                .collect();

            let painter = ui.painter().clone();

            // ── Circles/rounded squares ─────────────────────────────────
            if home_rect.intersects(clip) {
                draw_rail_bg(app, &painter, &rows[0], home_rect);
            }
            if any_unread_or_mention && readall_rect.intersects(clip) {
                let hovered = app
                    .rail_hover
                    .get(&READ_ALL_KEY)
                    .copied()
                    .unwrap_or(false);
                let bg = theme::animate_color(
                    &app.ctx,
                    egui::Id::new("rail-readall-fill"),
                    if hovered {
                        theme::sidebar_hover_bg()
                    } else {
                        Color32::TRANSPARENT
                    },
                    150.0,
                    theme::Easing::EaseOut,
                );
                if bg.a() > 0 {
                    theme::round_rect(&painter, readall_rect, 4.0, bg);
                }
            }
            theme::hdivider(&painter, divider_y, cx - 20.0, cx + 20.0, theme::DIVIDER());
            for (row, &top) in root_rows.iter().zip(tops.iter()) {
                let rect = rail_rect(cx, top);
                if rect.intersects(clip) {
                    draw_rail_bg(app, &painter, row, rect);
                }
            }
            for (row, rect) in [
                (&rows[rows.len() - 2], add_rect),
                (&rows[rows.len() - 1], explore_rect),
            ] {
                if rect.intersects(clip) {
                    draw_rail_bg(app, &painter, row, rect);
                }
            }

            // ── Icons / initials ────────────────────────────────────────
            if home_rect.intersects(clip) {
                let hovered = app.rail_hover.get(&0).copied().unwrap_or(false) && !home_active;
                let bg = if home_active {
                    theme::BLURPLE
                } else if hovered {
                    theme::sidebar_text_muted()
                } else {
                    theme::sidebar_surface()
                };
                // Official `.homeIcon_1IyMuq { 28px x 20px }`; the home button
                // uses the regular circle button transition (no icon scale).
                let logo = Rect::from_center_size(home_rect.center(), Vec2::new(28.0, 20.0));
                let _ = bg;
                let logo_col = if home_active {
                    Color32::WHITE
                } else {
                    theme::sidebar_icon_on_surface()
                };
                draw(&painter, Icon::Discord, logo, logo_col, 1.5);
            }
            if any_unread_or_mention && readall_rect.intersects(clip) {
                painter.text(
                    readall_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Read All",
                    egui::FontId::proportional(12.5),
                    theme::sidebar_text_bright(),
                );
            }
            for (row, &top) in root_rows.iter().zip(tops.iter()) {
                let rect = rail_rect(cx, top);
                if !rect.intersects(clip) {
                    continue;
                }
                match &row.icon {
                    RowIcon::Glyph { .. } => {}
                    RowIcon::Guild { gid, initials } => {
                        let hovered = app.rail_hover.get(&row.key).copied().unwrap_or(false);
                        // Official `.childWrapper_JJ-hgR`: scale .15s ease-out,
                        // hover/selected inner icon scales to 1.1.
                        let scale = theme::hover_scale(
                            &app.ctx,
                            egui::Id::new("guild-icon-scale").with(row.key),
                            hovered,
                            1.1,
                            150.0,
                            theme::Easing::EaseOut,
                        );
                        let draw_rect = theme::scale_rect(rect, scale);
                        let texture = app
                            .store
                            .guilds
                            .get(gid)
                            .and_then(|g| g.icon_url(128))
                            .and_then(|url| {
                                app.textures.request(&url);
                                app.textures.get(&url)
                            });
                        match texture {
                            Some(tex) => {
                                ui.painter().image(
                                    tex.id(),
                                    draw_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            None => {
                                let initial_col = if row.fill == theme::BLURPLE {
                                    Color32::WHITE
                                } else {
                                    theme::sidebar_icon_on_surface()
                                };
                                ui.allocate_ui_at_rect(draw_rect, |ui| {
                                    ui.centered_and_justified(|ui| {
                                        ui.label(
                                            egui::RichText::new(initials.clone())
                                                .size(16.0 * scale)
                                                .color(initial_col)
                                                .strong(),
                                        );
                                    });
                                });
                            }
                        }
                    }
                }
            }
            for (row, rect) in [
                (&rows[rows.len() - 2], add_rect),
                (&rows[rows.len() - 1], explore_rect),
            ] {
                if !rect.intersects(clip) {
                    continue;
                }
                if let RowIcon::Glyph { icon, fg } = &row.icon {
                    // Official `.circleIcon_g8YUxD { 20px x 20px }` inside the
                    // 44px guildbar avatar button; glyph buttons do not scale.
                    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(20.0));
                    draw(ui.painter(), *icon, glyph, *fg, 2.0);
                }
            }

            // ── Pills + mention badges ──────────────────────────────────
            if home_rect.intersects(clip) {
                draw_pill(app, ui.painter(), &rows[0], home_rect);
            }
            for (row, &top) in root_rows.iter().zip(tops.iter()) {
                let rect = rail_rect(cx, top);
                if !rect.intersects(clip) {
                    continue;
                }
                draw_pill(app, ui.painter(), row, rect);
                draw_badge(ui, row, rect);
            }

            // ── Hit-testing for everything visible in the viewport ──────
            if home_rect.intersects(clip) {
                let hit = home_rect.intersect(clip);
                let resp = ui.interact(hit, Id::new("rail-home"), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                next_hover.insert(0, resp.hovered());
                let resp = resp.on_hover_text("Direct Messages");
                if resp.clicked() {
                    app.select_home();
                }
            }
            if any_unread_or_mention && readall_rect.intersects(clip) {
                let hit = readall_rect.intersect(clip);
                let resp = ui.interact(hit, Id::new("rail-read-all"), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                next_hover.insert(READ_ALL_KEY, resp.hovered());
                let resp = resp.on_hover_text("Mark all as read");
                if resp.clicked() {
                    app.store.unread_channels.clear();
                    app.store.mention_counts.clear();
                }
            }
            for (row, &top) in root_rows.iter().zip(tops.iter()) {
                let rect = rail_rect(cx, top);
                if !rect.intersects(clip) {
                    continue;
                }
                let hit = rect.intersect(clip);
                let resp = ui.interact(hit, Id::new("rail-guild").with(row.key), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                next_hover.insert(row.key, resp.hovered());
                let resp = resp.on_hover_text(row.tooltip.clone());
                if resp.clicked() {
                    if let Some(gid) = row.on_click {
                        app.select_guild(gid);
                    }
                }
            }
            for (row, rect, id) in [
                (&rows[rows.len() - 2], add_rect, "rail-add"),
                (&rows[rows.len() - 1], explore_rect, "rail-explore"),
            ] {
                if !rect.intersects(clip) {
                    continue;
                }
                let hit = rect.intersect(clip);
                let resp = ui.interact(hit, Id::new(id), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                next_hover.insert(row.key, resp.hovered());
                let resp = resp.on_hover_text(row.tooltip.clone());
                if resp.clicked() {
                    if row.key == ADD_SERVER_KEY {
                        app.open_add_server();
                    } else {
                        app.store.push_toast(
                            aether_net::ToastKind::Info,
                            "Server discovery isn't available in this build",
                        );
                    }
                }
            }
        });
    });

    app.rail_hover = next_hover;
}

/// Thin floating scrollbar like Discord's: hidden while idle, a narrow handle
/// while hovering the rail, wider while dragging.
fn rail_scroll_style() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        floating: true,
        bar_width: 8.0,
        handle_min_length: 28.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 0.0,
        floating_width: 4.0,
        floating_allocated_width: 0.0,
        foreground_color: true,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: 0.85,
        interact_handle_opacity: 1.0,
    }
}

fn rail_rect(cx: f32, y: f32) -> Rect {
    Rect::from_min_size(Pos2::new(cx - ICON / 2.0, y), Vec2::splat(ICON))
}

/// Rounded-square rail background (16px radius), brighter on hover, blurple
/// when active. Official `.wrapper_JJ-hgR` transitions
/// `background-color .1s ease-out, color .1s ease-out`.
fn draw_rail_bg(app: &AetherApp, painter: &egui::Painter, row: &Row, rect: Rect) {
    let hovered = app.rail_hover.get(&row.key).copied().unwrap_or(false);
    let target = if row.is_active(app) {
        theme::BLURPLE
    } else if hovered {
        theme::sidebar_text_muted()
    } else {
        row.fill
    };
    let fill = theme::animate_color(
        &app.ctx,
        egui::Id::new("guild-fill").with(row.key),
        target,
        100.0,
        theme::Easing::EaseOut,
    );
    painter.rect_filled(rect, RADIUS, fill);
}

fn draw_pill(app: &AetherApp, painter: &egui::Painter, row: &Row, rect: Rect) {
    let hovered = app.rail_hover.get(&row.key).copied().unwrap_or(false);
    let ctx = app.ctx.clone();
    let pill = ctx.animate_value_with_time(
        Id::new("guild-pill").with(row.key),
        if hovered && row.pill > 0.0 {
            row.pill.max(20.0)
        } else {
            row.pill
        },
        0.16,
    );
    if pill > 0.5 {
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(0.0, rect.center().y - pill / 2.0),
                Vec2::new(4.0, pill),
            ),
            2.0,
            theme::sidebar_text_bright(),
        );
    }
}

/// Mention badge: two concentric circles plus the count through the widget
/// system (hand-painted text rasterizes at ~1px here).
fn draw_badge(ui: &mut egui::Ui, row: &Row, rect: Rect) {
    if row.mentions == 0 {
        return;
    }
    let center = Pos2::new(rect.right() - 2.0, rect.bottom() - 2.0);
    ui.painter().circle_filled(center, 9.5, theme::GUILD_BG());
    ui.painter().circle_filled(center, 8.5, theme::MENTION_BADGE);
    let badge = Rect::from_center_size(center, Vec2::splat(17.0));
    ui.allocate_ui_at_rect(badge, |ui| {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new(if row.mentions > 99 {
                    "99+".to_string()
                } else {
                    row.mentions.to_string()
                })
                .size(9.0)
                .color(Color32::WHITE)
                .strong(),
            );
        });
    });
}

impl Row {
    fn is_active(&self, app: &AetherApp) -> bool {
        match self.on_click {
            Some(0) => app.store.selected_guild.is_none(),
            Some(gid) => app.store.selected_guild == Some(gid),
            None => false,
        }
    }
}
