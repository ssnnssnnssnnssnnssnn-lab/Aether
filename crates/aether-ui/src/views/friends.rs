//! Friends / Home page (what the official client shows on the Home button):
//! Online / All / Pending / Blocked / Add Friend tabs, friend rows with
//! avatars + activity, and working friend-request actions backed by the
//! relationships REST endpoints and gateway RELATIONSHIP_* events.

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Vec2};

use aether_models::relationship::{REL_BLOCKED, REL_FRIEND, REL_INCOMING, REL_OUTGOING};
use aether_models::{Relationship, User};

use crate::app::AetherApp;
use crate::store::FriendsTab;
use crate::textures::avatar;
use crate::theme;

pub fn show(app: &mut AetherApp, ui: &mut egui::Ui) {
    let panel = ui.max_rect();
    let painter = ui.painter().clone();
    painter.rect_filled(panel, 0.0, theme::CHAT_BG());

    // ── Tab bar ──────────────────────────────────────────────────────────
    let tabs: [(FriendsTab, &str); 5] = [
        (FriendsTab::Online, "Online"),
        (FriendsTab::All, "All"),
        (FriendsTab::Pending, "Pending"),
        (FriendsTab::Blocked, "Blocked"),
        (FriendsTab::AddFriend, "Add Friend"),
    ];
    let bar_h = 48.0;
    let bar = Rect::from_min_size(panel.min, Vec2::new(panel.width(), bar_h));
    theme::hdivider(&painter, bar.bottom() - 0.5, panel.left(), panel.right(), theme::c(0x26272b));
    let pending_count = app
        .store
        .relationships
        .values()
        .filter(|r| r.kind == REL_INCOMING)
        .count();
    let mut x = panel.left() + 20.0;
    for (tab, label) in tabs {
        let active = app.store.friends_tab == tab;
        let text = if tab == FriendsTab::Pending && pending_count > 0 {
            format!("Pending ({pending_count})")
        } else {
            label.to_string()
        };
        let font = egui::FontId::proportional(14.5);
        let w = theme::measure(&painter, &text, font.clone()).x + 24.0;
        let w = w.max(56.0);
        let r = Rect::from_min_size(Pos2::new(x, bar.top() + 10.0), Vec2::new(w, 28.0));
        let resp = ui.interact(r, Id::new("friends-tab").with(label), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if active {
            theme::round_rect(&painter, r, 4.0, theme::CHANNEL_ACTIVE());
        } else if resp.hovered() {
            theme::round_rect(&painter, r, 4.0, theme::CHANNEL_HOVER());
        }
        let color = if active {
            theme::TEXT_BRIGHT()
        } else if tab == FriendsTab::AddFriend {
            theme::GREEN
        } else {
            theme::TEXT_MUTED()
        };
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            if active { text.as_str() } else { label },
            font,
            color,
        );
        if resp.clicked() {
            app.store.friends_tab = tab;
        }
        x += w + 8.0;
    }

    // ── Tab content ──────────────────────────────────────────────────────
    let content = Rect::from_min_max(
        Pos2::new(panel.left() + 24.0, bar.bottom() + 16.0),
        Pos2::new(panel.right() - 24.0, panel.bottom() - 16.0),
    );
    let tab = app.store.friends_tab;
    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| match tab {
        FriendsTab::Online => friend_list(app, ui, true),
        FriendsTab::All => friend_list(app, ui, false),
        FriendsTab::Pending => pending_list(app, ui),
        FriendsTab::Blocked => blocked_list(app, ui),
        FriendsTab::AddFriend => add_friend(app, ui),
    });
}

fn empty_state(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 160.0), Sense::hover());
    ui.painter().text(
        Pos2::new(rect.center().x, rect.top() + 60.0),
        Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(17.0),
        theme::TEXT_BRIGHT(),
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.top() + 88.0),
        Align2::CENTER_CENTER,
        subtitle,
        egui::FontId::proportional(13.5),
        theme::TEXT_MUTED(),
    );
}

fn friend_list(app: &mut AetherApp, ui: &mut egui::Ui, online_only: bool) {
    let mut rows: Vec<(u64, String, User, bool)> = app
        .store
        .relationships
        .values()
        .filter(|r| r.kind == REL_FRIEND && !r.user_ignored)
        .filter_map(|r| {
            let user = r.user.clone()?;
            let online = app.store.status_of(user.id).is_online();
            Some((r.id, r.display_name(), user, online))
        })
        .filter(|(_, _, _, online)| !online_only || *online)
        .collect();
    // Online first, then alphabetical (like Discord's Friends list).
    rows.sort_by(|a, b| {
        (!a.3, a.1.to_lowercase()).cmp(&(!b.3, b.1.to_lowercase()))
    });
    if rows.is_empty() {
        if online_only {
            empty_state(
                ui,
                "No one's around to play with Wumpus.",
                "Check the All tab or add a friend to see them here.",
            );
        } else {
            empty_state(
                ui,
                "No friends yet.",
                "Use the Add Friend tab to send a friend request.",
            );
        }
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("friends-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (uid, name, user, online) in rows {
                friend_row(app, ui, uid, &name, &user, online);
                ui.add_space(2.0);
            }
            ui.add_space(12.0);
        });
}

fn friend_row(
    app: &mut AetherApp,
    ui: &mut egui::Ui,
    uid: u64,
    name: &str,
    user: &User,
    online: bool,
) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 54.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let row_bg = if resp.hovered() {
        let fill = theme::rgba(0xffffff, 6);
        theme::round_rect(ui.painter(), rect, 8.0, fill);
        theme::over(fill, theme::CHAT_BG())
    } else {
        theme::CHAT_BG()
    };
    let av = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.center().y - 16.0),
        Vec2::splat(32.0),
    );
    avatar(
        ui.painter(),
        av,
        &app.textures,
        user,
        Some(app.store.indicator_of(uid)),
        row_bg,
    );
    let tx = rect.left() + 54.0;
    let max_w = (rect.right() - 12.0 - tx).max(60.0);
    theme::text_fit(
        ui.painter(),
        Pos2::new(tx, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        name,
        15.0,
        if online { theme::TEXT_BRIGHT() } else { theme::TEXT_MUTED() },
        max_w,
    );
    let sub = app
        .store
        .activity_of(uid)
        .unwrap_or_else(|| app.store.status_of(uid).label().to_string());
    theme::text_fit(
        ui.painter(),
        Pos2::new(tx, rect.center().y + 9.5),
        Align2::LEFT_CENTER,
        &sub,
        12.5,
        theme::TEXT_MUTED(),
        max_w,
    );
    if resp.clicked() {
        app.open_dm_with(uid);
    }
}

#[derive(Clone, Copy)]
enum RelAct {
    Accept,
    Remove,
}

fn pending_list(app: &mut AetherApp, ui: &mut egui::Ui) {
    let mut rows: Vec<Relationship> = app
        .store
        .relationships
        .values()
        .filter(|r| r.kind == REL_INCOMING || r.kind == REL_OUTGOING)
        .cloned()
        .collect();
    rows.sort_by(|a, b| {
        (a.kind != REL_INCOMING, a.display_name().to_lowercase())
            .cmp(&(b.kind != REL_INCOMING, b.display_name().to_lowercase()))
    });
    if rows.is_empty() {
        empty_state(
            ui,
            "No pending friend requests.",
            "Incoming and outgoing requests will show up here.",
        );
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("friends-pending")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for rel in rows {
                let (subtitle, buttons): (&str, Vec<(&str, Color32, RelAct)>) =
                    if rel.kind == REL_INCOMING {
                        (
                            if rel.is_spam_request {
                                "Incoming Friend Request • Maybe spam"
                            } else {
                                "Incoming Friend Request"
                            },
                            vec![
                                ("Accept", theme::GREEN, RelAct::Accept),
                                ("Ignore", theme::c(0x4e5058), RelAct::Remove),
                            ],
                        )
                    } else {
                        (
                            "Outgoing Friend Request",
                            vec![("Cancel", theme::c(0x4e5058), RelAct::Remove)],
                        )
                    };
                relation_row(ui, app, &rel, subtitle, &buttons);
                ui.add_space(2.0);
            }
            ui.add_space(12.0);
        });
}

fn blocked_list(app: &mut AetherApp, ui: &mut egui::Ui) {
    let mut rows: Vec<Relationship> = app
        .store
        .relationships
        .values()
        .filter(|r| r.kind == REL_BLOCKED)
        .cloned()
        .collect();
    rows.sort_by(|a, b| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()));
    if rows.is_empty() {
        empty_state(ui, "No blocked users.", "Blocked users will appear here.");
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("friends-blocked")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for rel in rows {
                let buttons = vec![("Unblock", theme::c(0x4e5058), RelAct::Remove)];
                relation_row(ui, app, &rel, "Blocked", &buttons);
                ui.add_space(2.0);
            }
            ui.add_space(12.0);
        });
}

fn relation_row(
    ui: &mut egui::Ui,
    app: &mut AetherApp,
    rel: &Relationship,
    subtitle: &str,
    buttons: &[(&str, Color32, RelAct)],
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 56.0), Sense::hover());
    let fill = theme::rgba(0xffffff, 4);
    theme::round_rect(ui.painter(), rect, 8.0, fill);
    let row_bg = theme::over(fill, theme::CHAT_BG());
    let av = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.center().y - 16.0),
        Vec2::splat(32.0),
    );
    match rel.user.as_ref() {
        Some(user) => avatar(
            ui.painter(),
            av,
            &app.textures,
            user,
            Some(app.store.indicator_of(user.id)),
            row_bg,
        ),
        None => {
            let _ = theme::round_rect(ui.painter(), av, 16.0, theme::c(0x5865f2));
        }
    }
    let btn_w = 80.0;
    let gap = 8.0;
    let tx = rect.left() + 54.0;
    let reserved = buttons.len() as f32 * (btn_w + gap) + 8.0;
    let max_w = (rect.right() - reserved - tx).max(60.0);
    let name = rel.display_name();
    crate::display_name::paint_name(
        ui.painter(),
        Pos2::new(tx, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        &name,
        rel.user.as_ref().and_then(|u| u.display_name_styles.as_ref()),
        15.0,
        theme::TEXT_BRIGHT(),
        Some(max_w),
    );
    theme::text_fit(
        ui.painter(),
        Pos2::new(tx, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        subtitle,
        12.0,
        theme::TEXT_MUTED(),
        max_w,
    );
    let mut bx = rect.right() - 8.0;
    for (label, fill, act) in buttons.iter().rev() {
        let r = Rect::from_center_size(
            Pos2::new(bx - btn_w / 2.0, rect.center().y),
            Vec2::new(btn_w, 32.0),
        );
        if theme::button(ui, r, label, *fill, Color32::WHITE, 4.0, 13.0) {
            match act {
                RelAct::Accept => app.accept_friend(rel.id),
                RelAct::Remove => app.remove_relationship(rel.id),
            }
        }
        bx -= btn_w + gap;
    }
}

fn add_friend(app: &mut AetherApp, ui: &mut egui::Ui) {
    let width = ui.available_width();
    let top = ui.cursor().min;
    let btn_w = 164.0;
    let input = Rect::from_min_size(top, Vec2::new((width - btn_w - 12.0).max(120.0), 44.0));
    theme::round_rect(ui.painter(), input, 8.0, theme::c(0x1e1f22));
    ui.painter().rect_stroke(
        input,
        8.0,
        egui::Stroke::new(1.0, theme::BLURPLE),
        egui::StrokeKind::Inside,
    );
    let resp = ui.put(
        input.shrink2(Vec2::new(14.0, 9.0)),
        egui::TextEdit::singleline(&mut app.store.add_friend_input)
            .id(Id::new("add-friend-input"))
            .hint_text(
                egui::RichText::new("You can add friends with their Discord username.")
                    .color(theme::TEXT_FAINT()),
            )
            .font(egui::FontId::proportional(14.5))
            .text_color(theme::TEXT_BRIGHT())
            .frame(false)
            .interactive(!app.store.add_friend_busy),
    );
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let btn = Rect::from_min_size(
        Pos2::new(input.right() + 12.0, top.y),
        Vec2::new(btn_w, 44.0),
    );
    let label = if app.store.add_friend_busy {
        "Sending…"
    } else {
        "Send Friend Request"
    };
    let fill = if app.store.add_friend_busy {
        theme::BLURPLE_HOVER
    } else {
        theme::BLURPLE
    };
    let clicked = theme::button(ui, btn, label, fill, Color32::WHITE, 4.0, 13.5);
    if (enter || clicked) && !app.store.add_friend_busy {
        app.submit_add_friend();
    }

    let hint_y = top.y + 60.0;
    let text = match &app.store.me {
        Some(me) => {
            let mut tag = me.username.clone();
            if let Some(d) = me.discriminator.as_deref() {
                if !d.is_empty() && d != "0" {
                    tag = format!("{}#{d}", me.username);
                }
            }
            format!("Your username is {tag}. Others can add you with that username.")
        }
        None => String::new(),
    };
    if !text.is_empty() {
        theme::text_fit(
            ui.painter(),
            Pos2::new(top.x, hint_y),
            Align2::LEFT_TOP,
            &text,
            13.0,
            theme::TEXT_MUTED(),
            width,
        );
        theme::text_fit(
            ui.painter(),
            Pos2::new(top.x, hint_y + 20.0),
            Align2::LEFT_TOP,
            "Discord flags accounts that send requests rapidly — Aether waits 15s between friend requests.",
            12.0,
            theme::TEXT_FAINT(),
            width,
        );
    }
}
