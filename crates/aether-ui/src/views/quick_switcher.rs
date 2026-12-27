//! Quick switcher (Ctrl+K), like the official client's: type to jump to any
//! channel, DM or server. Arrow keys move the selection, Enter opens it,
//! Esc or clicking outside closes.

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::textures::avatar;
use crate::theme;

enum QuickKind {
    Channel { guild: u64, channel: u64 },
    Dm(u64),
    Guild(u64),
}

struct Entry {
    title: String,
    subtitle: String,
    kind: QuickKind,
}

fn collect(app: &AetherApp, query: &str) -> Vec<Entry> {
    let q = query.trim().trim_start_matches(['#', '@']).to_lowercase();
    let mut entries: Vec<(u8, Entry)> = Vec::new();

    let push = |entries: &mut Vec<(u8, Entry)>, hay: &str, entry: Entry| {
        if q.is_empty() {
            entries.push((0, entry));
            return;
        }
        let h = hay.to_lowercase();
        if h.starts_with(&q) {
            entries.push((0, entry));
        } else if h.contains(&q) {
            entries.push((1, entry));
        }
    };

    // Channels of the current guild first, then the other guilds.
    let mut guild_order: Vec<u64> = Vec::new();
    if let Some(g) = app.store.selected_guild {
        guild_order.push(g);
    }
    for gid in app.store.ordered_guild_ids() {
        if !guild_order.contains(&gid) {
            guild_order.push(gid);
        }
    }
    for gid in &guild_order {
        let Some(guild) = app.store.guilds.get(gid) else {
            continue;
        };
        let ids = app
            .store
            .guild_channels
            .get(gid)
            .cloned()
            .unwrap_or_default();
        for cid in ids {
            let Some(ch) = app.store.channels.get(&cid) else {
                continue;
            };
            if ch.is_category() {
                continue;
            }
            let name = ch.display_name();
            let prefix = if ch.is_voice() { "" } else { "#" };
            let title = format!("{prefix}{name}");
            push(
                &mut entries,
                &format!("{title} {}", guild.name),
                Entry {
                    title,
                    subtitle: guild.name.clone(),
                    kind: QuickKind::Channel {
                        guild: *gid,
                        channel: cid,
                    },
                },
            );
        }
    }

    // Direct messages.
    for dm in app.store.dm_list() {
        let name = dm.display_name();
        let title = format!("@{name}");
        push(
            &mut entries,
            &name,
            Entry {
                title,
                subtitle: if dm.is_group_dm() {
                    "Group DM".into()
                } else {
                    "Direct Message".into()
                },
                kind: QuickKind::Dm(dm.id),
            },
        );
    }

    // Servers.
    for gid in app.store.ordered_guild_ids() {
        let Some(guild) = app.store.guilds.get(&gid) else {
            continue;
        };
        push(
            &mut entries,
            &guild.name,
            Entry {
                title: guild.name.clone(),
                subtitle: "Server".into(),
                kind: QuickKind::Guild(gid),
            },
        );
    }

    entries.sort_by_key(|(score, e)| (*score, e.title.len()));
    entries.truncate(14);
    entries.into_iter().map(|(_, e)| e).collect()
}

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    egui::Area::new(Id::new("quick-switcher"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let shield = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, 0.0, theme::rgba(0x000000, 150));

            let w = 560.0_f32.min((screen.width() - 32.0).max(300.0));
            let top = screen.top() + 84.0;
            let left = screen.center().x - w / 2.0;

            let entries = collect(app, &app.store.quick_query);
            if !entries.is_empty() {
                let down = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                let up = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                if down {
                    app.store.quick_index = (app.store.quick_index + 1).min(entries.len() - 1);
                }
                if up {
                    app.store.quick_index = app.store.quick_index.saturating_sub(1);
                }
            }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let selected = app.store.quick_index.min(entries.len().saturating_sub(1));

            let row_h = 46.0;
            let h = 60.0
                + if entries.is_empty() {
                    56.0
                } else {
                    entries.len() as f32 * row_h + 8.0
                };
            let card = Rect::from_min_size(Pos2::new(left, top), Vec2::new(w, h));
            // Clicking the card itself must not count as an outside click.
            let _card_hit = ui.interact(card, Id::new("quick-card"), Sense::click());
            if shield.clicked() {
                app.store.quick_open = false;
                return;
            }

            // Card background first, then the input on top of it.
            let painter = ui.painter().clone();
            theme::round_rect(&painter, card, 8.0, theme::c(0x313338));
            painter.rect_stroke(
                card,
                8.0,
                egui::Stroke::new(1.0, theme::c(0x1e1f22)),
                egui::StrokeKind::Inside,
            );

            let input_rect = Rect::from_min_size(
                Pos2::new(card.left() + 16.0, card.top() + 12.0),
                Vec2::new(w - 32.0, 36.0),
            );
            if ctx.memory(|m| m.focused().is_none()) {
                ctx.memory_mut(|m| m.request_focus(Id::new("quick-switcher-input")));
            }
            let resp = ui.put(
                input_rect,
                egui::TextEdit::singleline(&mut app.store.quick_query)
                    .id(Id::new("quick-switcher-input"))
                    .hint_text(
                        egui::RichText::new("Where would you like to go?")
                            .color(theme::TEXT_FAINT()),
                    )
                    .font(egui::FontId::proportional(16.0))
                    .text_color(theme::TEXT_BRIGHT())
                    .frame(false),
            );
            if resp.changed() {
                app.store.quick_index = 0;
            }
            painter.line_segment(
                [
                    Pos2::new(card.left() + 10.0, card.top() + 58.0),
                    Pos2::new(card.right() - 10.0, card.top() + 58.0),
                ],
                egui::Stroke::new(1.0, theme::DIVIDER()),
            );

            if entries.is_empty() {
                painter.text(
                    Pos2::new(card.center().x, card.top() + 60.0 + 28.0),
                    Align2::CENTER_CENTER,
                    "No matches",
                    egui::FontId::proportional(13.5),
                    theme::TEXT_MUTED(),
                );
            }

            let mut activate: Option<usize> = None;
            for (i, entry) in entries.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(card.left() + 8.0, card.top() + 64.0 + i as f32 * row_h),
                    Vec2::new(w - 16.0, row_h - 2.0),
                );
                let rresp = ui.interact(r, Id::new("quick-row").with(i), Sense::click());
                let rresp = rresp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let is_sel = i == selected;
                if is_sel {
                    theme::round_rect(&painter, r, 6.0, theme::CHANNEL_ACTIVE());
                } else if rresp.hovered() {
                    theme::round_rect(&painter, r, 6.0, theme::rgba(0xffffff, 8));
                }
                let ic = Rect::from_center_size(
                    Pos2::new(r.left() + 22.0, r.center().y),
                    Vec2::splat(24.0),
                );
                match &entry.kind {
                    QuickKind::Channel { channel, .. } => {
                        let voice = app
                            .store
                            .channels
                            .get(channel)
                            .map(|c| c.is_voice())
                            .unwrap_or(false);
                        draw(
                            &painter,
                            if voice { Icon::Speaker } else { Icon::Hash },
                            ic.shrink(3.0),
                            theme::TEXT_FAINT(),
                            1.8,
                        );
                    }
                    QuickKind::Dm(cid) => {
                        if let Some(user) = app
                            .store
                            .channels
                            .get(cid)
                            .and_then(|c| c.recipients.first())
                            .cloned()
                        {
                            let card_bg = theme::c(0x313338);
                            let row_bg = if is_sel {
                                theme::over(theme::CHANNEL_ACTIVE(), card_bg)
                            } else if rresp.hovered() {
                                theme::over(theme::rgba(0xffffff, 8), card_bg)
                            } else {
                                card_bg
                            };
                            avatar(
                                &painter,
                                ic,
                                &app.textures,
                                &user,
                                Some(app.store.indicator_of(user.id)),
                                row_bg,
                            );
                        }
                    }
                    QuickKind::Guild(_) => {
                        theme::round_rect(&painter, ic, 6.0, theme::c(0x5865f2));
                        let initial = entry
                            .title
                            .chars()
                            .next()
                            .map(|c| c.to_uppercase().collect::<String>())
                            .unwrap_or_default();
                        painter.text(
                            ic.center(),
                            Align2::CENTER_CENTER,
                            initial,
                            egui::FontId::proportional(12.0),
                            Color32::WHITE,
                        );
                    }
                }
                theme::text_fit(
                    &painter,
                    Pos2::new(r.left() + 44.0, r.center().y),
                    Align2::LEFT_CENTER,
                    &entry.title,
                    14.5,
                    theme::TEXT_BRIGHT(),
                    (r.width() - 190.0).max(80.0),
                );
                painter.text(
                    Pos2::new(r.right() - 10.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    &entry.subtitle,
                    egui::FontId::proportional(11.5),
                    theme::TEXT_MUTED(),
                );
                if rresp.clicked() || (is_sel && enter) {
                    activate = Some(i);
                }
            }

            if let Some(i) = activate {
                if let Some(entry) = entries.get(i) {
                    app.store.quick_open = false;
                    app.store.quick_query.clear();
                    app.store.quick_index = 0;
                    match &entry.kind {
                        QuickKind::Channel { guild, channel } => {
                            app.quick_activate_channel(*guild, *channel)
                        }
                        QuickKind::Dm(cid) => app.quick_activate_dm(*cid),
                        QuickKind::Guild(gid) => app.select_guild(*gid),
                    }
                }
            }
        });
}
