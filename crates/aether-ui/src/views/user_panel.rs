//! Floating account / user panel at the bottom-left of the client, modelled on
//! the official Discord desktop client (web build 698700):
//!
//! - `.panels_pog62O` is a rounded card inset 8px from the left/bottom of the
//!   combined guild-rail + channel-sidebar area, spanning both columns.
//! - `.container_g6VwXp` is 56px tall with a 1px border, 8px radius and the
//!   sidebar's dark base-low fill.
//! - The account button (`.accountPopoutButtonWrapper_g6VwXp`) is a 42px-tall
//!   rounded row (4px radius) containing the 32px avatar, 16px/medium white
//!   display name and the 12px/medium subtext (activity / custom status, or
//!   the status name when there is none). Hovering highlights the row and the
//!   whole row opens the account popout above it (14px gap).
//! - The three audio/settings controls are 32px-high rounded buttons:
//!   mic (32px + 1px gap + 16px chevron), headphones (same split), gear.
//!   Inactive icons are `--icon-subtle`; hovering a group gives both halves
//!   the muted mod background and the hovered half the secondary hover fill.
//!   Muted/deafened groups get the official 12% red glow (24% on hover) with
//!   red slash icons (`ICON_VOICE_MUTED`, RED_NEW_46). Chevrons open the
//!   input/output audio device menu, the gear opens User Settings.

use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::store::{Mode, Popout};
use crate::textures::avatar;
use crate::theme;

use super::{channel_sidebar, guild_sidebar};

/// Bottom/left inset of the floating panels card (`--custom-panels-spacing`).
pub const PANEL_SPACING: f32 = 8.0;
/// Card height: 56px container + 1px top/bottom border.
pub const CARD_H: f32 = 58.0;
/// Space reserved at the bottom of both sidebars so scrollable content stops
/// above the floating panel card.
pub const RESERVED_BOTTOM: f32 = PANEL_SPACING + CARD_H + 8.0;

// Official dark-theme tokens (web build 698700 CSS custom properties).
#[allow(non_snake_case)]
fn CARD_BG() -> Color32 {
    theme::sidebar_card_bg()
} // --background-base-low (neutral-66)
#[allow(non_snake_case)]
fn HOVER_ROW_BG() -> Color32 {
    theme::sidebar_hover_bg()
} // #36373e + 16% #97979f
#[allow(non_snake_case)]
fn TEXT_TITLE() -> Color32 {
    theme::sidebar_text_bright()
} // --text-strong (neutral-1)
#[allow(non_snake_case)]
fn TEXT_SUBTEXT() -> Color32 {
    theme::sidebar_interactive_text_default()
} // --text-subtle (neutral-16)
#[allow(non_snake_case)]
fn ICON_SUBTLE() -> Color32 {
    theme::sidebar_interactive_text_default()
} // --icon-subtle (neutral-16)
const VOICE_MUTED: Color32 = theme::raw(0xda3e44); // ICON_VOICE_MUTED = RED_NEW_46

const RADIUS_8: egui::CornerRadius = egui::CornerRadius { nw: 8, ne: 8, sw: 8, se: 8 };
const RADIUS_LEFT_8: egui::CornerRadius = egui::CornerRadius { nw: 8, ne: 0, sw: 8, se: 0 };
const RADIUS_RIGHT_8: egui::CornerRadius = egui::CornerRadius { nw: 0, ne: 8, sw: 0, se: 8 };

fn fill_round(p: &egui::Painter, rect: Rect, radius: egui::CornerRadius, fill: Color32) {
    if fill.a() == 0 {
        return;
    }
    p.add(egui::Shape::Rect(egui::epaint::RectShape::filled(
        rect, radius, fill,
    )));
}

/// Width of the floating panel card for the current window geometry.
pub fn panel_width() -> f32 {
    (guild_sidebar::W + channel_sidebar::W - PANEL_SPACING * 2.0).max(200.0)
}

/// Screen rect of the floating panel card.
pub fn panel_rect(screen: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(
            screen.left() + PANEL_SPACING,
            screen.bottom() - PANEL_SPACING - CARD_H,
        ),
        Vec2::new(panel_width(), CARD_H),
    )
}

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    if app.store.mode != Mode::Main {
        return;
    }
    let Some(me) = app.store.me.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    let card = panel_rect(screen);
    let pos = card.min;

    egui::Area::new(Id::new("user-panel"))
        .order(egui::Order::Middle)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let p = ui.painter().clone();

            // Floating panels card: rounded #36373e surface + subtle border.
            // While a call is active the voice-connected panel sits directly
            // above it, so the card joins flush (square top corners).
            let joined = crate::views::call::visible_call(app).is_some();
            let card_radius = if joined {
                egui::CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 8,
                    se: 8,
                }
            } else {
                egui::CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 8,
                    se: 8,
                }
            };
            p.add(egui::Shape::Rect(egui::epaint::RectShape::filled(
                card,
                card_radius,
                CARD_BG(),
            )));
            p.rect_stroke(
                card,
                card_radius,
                egui::Stroke::new(1.0_f32, theme::rgba(0x97979f, 10)),
                egui::StrokeKind::Inside,
            );

            let inner = card.shrink(1.0);
            let cy = inner.center().y;

            // ── Geometry (official CSS layout) ──────────────────────────
            // Buttons: [mic 32 + 1 + chevron 16] 8 [headphones 32 + 1 + 16] 8 [gear 32]
            const BUTTONS_W: f32 = 49.0 + 8.0 + 49.0 + 8.0 + 32.0; // 146
            let buttons_right = inner.right() - 12.0;
            let buttons_left = buttons_right - BUTTONS_W;
            let btop = cy - 16.0;

            let mute_btn = Rect::from_min_size(Pos2::new(buttons_left, btop), Vec2::new(32.0, 32.0));
            let mute_chev = Rect::from_min_size(Pos2::new(buttons_left + 33.0, btop), Vec2::new(16.0, 32.0));
            let deaf_btn = Rect::from_min_size(Pos2::new(buttons_left + 57.0, btop), Vec2::new(32.0, 32.0));
            let deaf_chev = Rect::from_min_size(Pos2::new(buttons_left + 90.0, btop), Vec2::new(16.0, 32.0));
            let gear_btn = Rect::from_min_size(Pos2::new(buttons_left + 114.0, btop), Vec2::new(32.0, 32.0));

            // Account row: 8px inset from the card edge, 42px tall, ending 10px
            // before the audio buttons. Avatar at +4px inside the row.
            let wrap = Rect::from_min_max(
                Pos2::new(card.left() + 8.0, cy - 21.0),
                Pos2::new((buttons_left - 10.0).max(card.left() + 80.0), cy + 21.0),
            );
            let av = Rect::from_min_size(Pos2::new(card.left() + 12.0, cy - 16.0), Vec2::splat(32.0));

            // ── Interactions (register before painting) ─────────────────
            let wrap_resp = ui
                .interact(wrap, Id::new("user-panel-account"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(me.tag());
            let mute_resp = ui
                .interact(mute_btn, Id::new("user-panel-mute"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let mute_chev_resp = ui
                .interact(mute_chev, Id::new("user-panel-mute-menu"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let deaf_resp = ui
                .interact(deaf_btn, Id::new("user-panel-deafen"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let deaf_chev_resp = ui
                .interact(deaf_chev, Id::new("user-panel-deafen-menu"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let gear_resp = ui
                .interact(gear_btn, Id::new("user-panel-settings"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);

            let muted = app.store.self_mute || app.store.self_deaf;
            let deafened = app.store.self_deaf;
            let input_menu_open = matches!(
                app.store.popout,
                Some(Popout::AudioMenu { input: true, .. })
            );
            let output_menu_open = matches!(
                app.store.popout,
                Some(Popout::AudioMenu { input: false, .. })
            );

            // ── Account row: hover tint, avatar, display name, subtext ───
            // Official `.accountPopoutButtonWrapper`: background-color .2s ease.
            let ctx = ui.ctx().clone();
            let row_hover = wrap_resp.hovered();
            let avatar_bg = theme::animate_color(
                ui.ctx(),
                wrap_resp.id.with("hover-bg"),
                if row_hover { HOVER_ROW_BG() } else { CARD_BG() },
                200.0,
                theme::Easing::Ease,
            );
            if avatar_bg != CARD_BG() {
                theme::round_rect(&p, wrap, 4.0, avatar_bg);
            }
            avatar(
                &p,
                av,
                &app.textures,
                &me,
                Some(app.store.indicator_of(me.id)),
                theme::over(avatar_bg, CARD_BG()),
            );
            let name_x = av.right() + 8.0;
            let name_max_w = (wrap.right() - 4.0 - name_x).max(20.0);
            theme::text_fit(
                &p,
                Pos2::new(name_x, cy - 8.0),
                Align2::LEFT_CENTER,
                &me.display_name(),
                16.0,
                TEXT_TITLE(),
                name_max_w,
            );
            // Status line: custom status / activity when present, otherwise
            // the humanized status ("Online", "Idle", "Do Not Disturb").
            let subtext = app
                .store
                .activity_of(me.id)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| app.store.my_status.label().to_string());
            theme::text_fit(
                &p,
                Pos2::new(name_x, cy + 8.5),
                Align2::LEFT_CENTER,
                &subtext,
                12.0,
                TEXT_SUBTEXT(),
                name_max_w,
            );

            // ── Audio buttons: official red-glow / hover fills ───────────
            let gray_hover = theme::rgba(0x97979f, 41); // 16% control-secondary-background-hover
            let gray_group = theme::rgba(0x97979f, 20); // 8% background-mod-muted
            let red_glow = theme::rgba(0xd22d39, 31); // 12% opacity-red-12
            let red_glow_hover = theme::rgba(0xd22d39, 61); // 24% opacity-red-24

            // Microphone group (32 + 1px gap + 16 chevron). Official
            // `.button_Y-8oZW` transitions background-color .2s ease.
            let m_group_hover = mute_resp.hovered() || mute_chev_resp.hovered();
            let (m_main_target, m_chev_target) = if muted {
                (
                    if mute_resp.hovered() { red_glow_hover } else { red_glow },
                    if mute_chev_resp.hovered() { red_glow_hover } else { red_glow },
                )
            } else {
                (
                    if mute_resp.hovered() {
                        gray_hover
                    } else if m_group_hover {
                        gray_group
                    } else {
                        Color32::TRANSPARENT
                    },
                    if mute_chev_resp.hovered() {
                        gray_hover
                    } else if m_group_hover {
                        gray_group
                    } else {
                        Color32::TRANSPARENT
                    },
                )
            };
            let m_main_bg = theme::animate_color(
                &ctx,
                mute_resp.id.with("fill"),
                m_main_target,
                200.0,
                theme::Easing::Ease,
            );
            let m_chev_bg = theme::animate_color(
                &ctx,
                mute_chev_resp.id.with("fill"),
                m_chev_target,
                200.0,
                theme::Easing::Ease,
            );
            fill_round(&p, mute_btn, RADIUS_LEFT_8, m_main_bg);
            fill_round(&p, mute_chev, RADIUS_RIGHT_8, m_chev_bg);
            let m_icon_col = if muted {
                VOICE_MUTED
            } else if mute_resp.hovered() {
                theme::sidebar_interactive_text_hover()
            } else {
                ICON_SUBTLE()
            };
            let m_chev_col = if muted {
                VOICE_MUTED
            } else if mute_chev_resp.hovered() {
                theme::sidebar_interactive_text_hover()
            } else {
                ICON_SUBTLE()
            };
            crate::hover_anim::draw(
                &ctx,
                &p,
                crate::hover_anim::AnimatedIcon::Mic { muted },
                mute_resp.id,
                Rect::from_center_size(mute_btn.center(), Vec2::splat(20.0)),
                m_icon_col,
                mute_resp.hovered(),
            );
            draw(
                &p,
                if input_menu_open { Icon::ChevronUp } else { Icon::ChevronDown },
                Rect::from_center_size(mute_chev.center(), Vec2::splat(12.0)),
                m_chev_col,
                2.0,
            );

            // Headphones group.
            let d_group_hover = deaf_resp.hovered() || deaf_chev_resp.hovered();
            let (d_main_target, d_chev_target) = if deafened {
                (
                    if deaf_resp.hovered() { red_glow_hover } else { red_glow },
                    if deaf_chev_resp.hovered() { red_glow_hover } else { red_glow },
                )
            } else {
                (
                    if deaf_resp.hovered() {
                        gray_hover
                    } else if d_group_hover {
                        gray_group
                    } else {
                        Color32::TRANSPARENT
                    },
                    if deaf_chev_resp.hovered() {
                        gray_hover
                    } else if d_group_hover {
                        gray_group
                    } else {
                        Color32::TRANSPARENT
                    },
                )
            };
            let d_main_bg = theme::animate_color(
                &ctx,
                deaf_resp.id.with("fill"),
                d_main_target,
                200.0,
                theme::Easing::Ease,
            );
            let d_chev_bg = theme::animate_color(
                &ctx,
                deaf_chev_resp.id.with("fill"),
                d_chev_target,
                200.0,
                theme::Easing::Ease,
            );
            fill_round(&p, deaf_btn, RADIUS_LEFT_8, d_main_bg);
            fill_round(&p, deaf_chev, RADIUS_RIGHT_8, d_chev_bg);
            let d_icon_col = if deafened {
                VOICE_MUTED
            } else if deaf_resp.hovered() {
                theme::sidebar_interactive_text_hover()
            } else {
                ICON_SUBTLE()
            };
            let d_chev_col = if deafened {
                VOICE_MUTED
            } else if deaf_chev_resp.hovered() {
                theme::sidebar_interactive_text_hover()
            } else {
                ICON_SUBTLE()
            };
            crate::hover_anim::draw(
                &ctx,
                &p,
                crate::hover_anim::AnimatedIcon::Deafen { deafened },
                deaf_resp.id,
                Rect::from_center_size(deaf_btn.center(), Vec2::splat(20.0)),
                d_icon_col,
                deaf_resp.hovered(),
            );
            draw(
                &p,
                if output_menu_open { Icon::ChevronUp } else { Icon::ChevronDown },
                Rect::from_center_size(deaf_chev.center(), Vec2::splat(12.0)),
                d_chev_col,
                2.0,
            );

            // Settings gear (32x32, radius 8): background-color .2s ease.
            let g_hover = gear_resp.hovered();
            let g_bg = theme::animate_color(
                &ctx,
                gear_resp.id.with("fill"),
                if g_hover { gray_hover } else { Color32::TRANSPARENT },
                200.0,
                theme::Easing::Ease,
            );
            fill_round(&p, gear_btn, RADIUS_8, g_bg);
            // Official user-panel settings Lottie hook (`module 505312.w` ->
            // chunk 271694): hovering plays the `all` marker (gear rotates
            // 180deg over 66 frames @ 60fps), leaving resets to frame 0.
            crate::hover_anim::draw(
                &ctx,
                &p,
                crate::hover_anim::AnimatedIcon::Settings,
                gear_resp.id,
                Rect::from_center_size(gear_btn.center(), Vec2::splat(20.0)),
                if g_hover { theme::sidebar_interactive_text_hover() } else { ICON_SUBTLE() },
                g_hover,
            );

            // Tooltips (official labels reflect the action / menu).
            let mute_clicked = mute_resp.clicked();
            let mute_secondary = mute_resp.secondary_clicked();
            let mute_chev_clicked = mute_chev_resp.clicked();
            let deaf_clicked = deaf_resp.clicked();
            let deaf_secondary = deaf_resp.secondary_clicked();
            let deaf_chev_clicked = deaf_chev_resp.clicked();
            let gear_clicked = gear_resp.clicked();
            let _ = mute_resp.on_hover_text(if muted { "Unmute" } else { "Mute" });
            let _ = mute_chev_resp.on_hover_text("Input Device");
            let _ = deaf_resp.on_hover_text(if deafened { "Undeafen" } else { "Deafen" });
            let _ = deaf_chev_resp.on_hover_text("Output Device");
            let _ = gear_resp.on_hover_text("User Settings");

            // ── Click behaviour ─────────────────────────────────────────
            if wrap_resp.clicked() {
                let anchor = Pos2::new(card.left(), wrap.top() - 14.0);
                app.store.popout = match app.store.popout {
                    Some(Popout::AccountPanel { .. }) => None,
                    _ => Some(Popout::AccountPanel {
                        anchor,
                        status_open: false,
                    }),
                };
            }

            if mute_clicked {
                app.store.toggle_self_mute();
                app.sync_call_flags();
                if matches!(app.store.popout, Some(Popout::AudioMenu { .. })) {
                    app.store.popout = None;
                }
            }
            if deaf_clicked {
                app.store.toggle_self_deaf();
                app.sync_call_flags();
                if matches!(app.store.popout, Some(Popout::AudioMenu { .. })) {
                    app.store.popout = None;
                }
            }

            let open_audio_menu = |app: &mut AetherApp, input: bool, anchor: Pos2| {
                let already = matches!(
                    app.store.popout,
                    Some(Popout::AudioMenu { input: i, .. }) if i == input
                );
                app.store.popout = if already {
                    None
                } else {
                    Some(Popout::AudioMenu { input, anchor })
                };
            };
            if mute_chev_clicked || mute_secondary {
                open_audio_menu(app, true, Pos2::new(mute_btn.left(), mute_btn.top() - 4.0));
            }
            if deaf_chev_clicked || deaf_secondary {
                open_audio_menu(app, false, Pos2::new(deaf_btn.left(), deaf_btn.top() - 4.0));
            }
            if gear_clicked {
                app.store.popout = None;
                app.store.settings_open = true;
                app.store.settings_tab = "Account".into();
            }
        });
}

/// Shared dark floating menu surface used by the audio device menus and the
/// account status submenu.
pub fn draw_menu_panel(p: &egui::Painter, panel: Rect) {
    theme::round_rect(p, panel, 8.0, theme::sidebar_secondary_bg());
    p.rect_stroke(
        panel,
        8.0,
        egui::Stroke::new(1.0_f32, theme::rgba(0x97979f, 20)),
        egui::StrokeKind::Inside,
    );
}

/// Official-style 32px menu row with 16px icon + 14px medium label.
pub fn menu_row(
    ui: &mut egui::Ui,
    id: Id,
    row: Rect,
    icon: Icon,
    label: &str,
    default_color: Color32,
) -> egui::Response {
    let resp = ui
        .interact(row, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = resp.hovered();
    let bg = theme::animate_color(
        ui.ctx(),
        resp.id.with("hover-bg"),
        if hovered {
            theme::rgba(0x97979f, 31)
        } else {
            Color32::TRANSPARENT
        },
        150.0,
        theme::Easing::EaseOut,
    );
    if bg.a() > 0 {
        theme::round_rect(ui.painter(), row, 8.0, bg);
    }
    let fg = if hovered { theme::sidebar_interactive_text_hover() } else { default_color };
    let icon_rect = Rect::from_center_size(
        Pos2::new(row.left() + 8.0 + 8.0, row.center().y),
        Vec2::splat(16.0),
    );
    draw(ui.painter(), icon, icon_rect, fg, 1.7);
    ui.painter().text(
        Pos2::new(row.left() + 8.0 + 16.0 + 8.0, row.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        fg,
    );
    resp
}
