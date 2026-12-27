//! Right member list: `ONLINE — n` / `OFFLINE — n` sections with status
//! badges and role-colored names. Width is the official cozy-density
//! `--custom-member-list-width: 268px` (build 698700).

use eframe::egui::{self, Align2, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::store::Popout;
use crate::textures::avatar_with_opacity;
use crate::theme;

pub const W: f32 = 268.0;
const ROW_H: f32 = 42.0;

pub fn show(app: &mut AetherApp, ui: &mut egui::Ui) {
    let Some(guild_id) = app.store.selected_guild else {
        ui.add_space(16.0);
        ui.painter().text(
            Pos2::new(ui.min_rect().left() + 16.0, ui.cursor().min.y),
            Align2::LEFT_TOP,
            "DMs don't have a member list",
            egui::FontId::proportional(12.0),
            theme::sidebar_text_muted(),
        );
        return;
    };

    // Role-hoisted grouping like Discord: online members under their highest
    // hoisted role (highest position first), then ONLINE for the rest, then
    // OFFLINE.
    let sections = app.store.member_role_sections(guild_id);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(16.0);
            if sections.is_empty() {
                ui.add_space(4.0);
                ui.painter().text(
                    Pos2::new(ui.min_rect().left() + 16.0, ui.cursor().min.y),
                    Align2::LEFT_TOP,
                    "No members loaded yet",
                    egui::FontId::proportional(12.0),
                    theme::sidebar_text_muted(),
                );
            }
            for (title, members, online) in &sections {
                section_header(ui, title, members.len());
                for m in members {
                    member_row(app, ui, guild_id, m, *online);
                }
                ui.add_space(12.0);
            }
            ui.add_space(8.0);
        });
}

fn section_header(ui: &mut egui::Ui, label: &str, count: usize) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    ui.painter().text(
        Pos2::new(rect.left() + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        format!("{label} — {count}"),
        egui::FontId::proportional(11.0),
        theme::sidebar_text_muted(),
    );
}

fn member_row(app: &mut AetherApp, ui: &mut egui::Ui, guild_id: u64, m: &aether_models::Member, online: bool) {
    let Some(user) = m.user.clone() else { return };
    let _width = ui.available_width();
    let (inner, resp) = theme::clickable_row(
        ui,
        ROW_H,
        8.0,
        false,
        theme::CHANNEL_HOVER(),
        theme::CHANNEL_ACTIVE(),
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let av = Rect::from_min_size(
        Pos2::new(inner.left() + 8.0, inner.center().y - 16.0),
        Vec2::splat(32.0),
    );
    let hovered = resp.hovered();
    let status = if online {
        app.store.indicator_of(user.id)
    } else {
        crate::textures::StatusIcon::Offline
    };
    // Official member list: offline rows are rendered at 30% opacity and
    // restore full opacity on hover (`.offline{opacity:.3}` / `:hover{opacity:1}`).
    let dim = if online {
        1.0
    } else {
        theme::animate_f32(
            ui.ctx(),
            resp.id.with("offline-opacity"),
            if hovered { 1.0 } else { 0.3 },
            150.0,
            theme::Easing::EaseOut,
        )
    };
    let row_bg = if hovered {
        theme::over(theme::CHANNEL_HOVER(), theme::CHANNEL_BG())
    } else {
        theme::CHANNEL_BG()
    };
    avatar_with_opacity(
        ui.painter(),
        av,
        &app.textures,
        &user,
        Some(status),
        row_bg,
        dim,
    );

    let name_color = if online {
        app.store
            .member_display_color(guild_id, m)
            .unwrap_or(theme::sidebar_text_normal())
    } else {
        theme::sidebar_text_normal()
    }
    .gamma_multiply(dim);
    // Discord stacks the activity / custom status *below* the name (two lines
    // inside the 42px row); painting it to the right of the name made the two
    // labels collide. Both lines are ellipsized to the row width.
    let activity = app
        .store
        .activity_of(user.id)
        .filter(|a| !a.trim().is_empty());
    let text_left = inner.left() + 48.0;
    let max_w = (inner.right() - 8.0 - text_left).max(24.0);
    let display = m.display_name();
    let name_styles = m.user.as_ref().and_then(|u| u.display_name_styles.as_ref());
    if activity.is_some() {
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
        if let Some(activity) = activity {
            theme::text_fit(
                ui.painter(),
                Pos2::new(text_left + 1.0, inner.center().y + 8.5),
                Align2::LEFT_CENTER,
                &activity,
                11.0,
                theme::sidebar_text_faint().gamma_multiply(dim),
                max_w - 1.0,
            );
        }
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
        app.store.popout = Some(Popout::Profile {
            user_id: user.id,
            at: Pos2::new(inner.left() - 300.0, inner.top() - 100.0),
        });
    }
    let _ = Id::new("ml");
}
