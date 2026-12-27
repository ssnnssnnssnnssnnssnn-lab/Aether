//! Split-card authentication screen: email/password + 2FA, QR remote-auth
//! panel, passkey button, and the browser/WebView fallback link.

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Vec2};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::store::LoginStep;
use crate::theme;

const CARD_W: f32 = 400.0;
const CARD_H: f32 = 470.0;

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    // While the embedded login page (RustCord-style) is up, only Aether's
    // notice bar is drawn on top of it; the WebView fills the rest of the
    // window as a child HWND.
    if app.login_page_active() {
        notice_bar(app, ctx);
        return;
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(theme::GUILD_BG()))
        .show(ctx, |ui| {
            let screen = ui.available_rect_before_wrap();
            let p = ui.painter();
            // ambient glow
            p.circle_filled(
                Pos2::new(screen.right() - 120.0, screen.top() - 80.0),
                420.0,
                theme::rgba(0x5865f2, 38),
            );
            p.circle_filled(
                Pos2::new(screen.left() + 80.0, screen.bottom() + 140.0),
                380.0,
                theme::rgba(0xeb459e, 30),
            );

            let total_w = CARD_W * 2.0 + 24.0;
            let x0 = screen.center().x - total_w / 2.0;
            let y0 = (screen.height() - CARD_H) / 2.0 - 30.0;

            match app.store.login.step.clone() {
                LoginStep::Form => {
                    form_card(app, ui, Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(CARD_W, CARD_H)));
                    qr_card(app, ui, Rect::from_min_size(Pos2::new(x0 + CARD_W + 24.0, y0), Vec2::new(CARD_W, CARD_H)));
                }
                LoginStep::Totp { ticket } => {
                    totp_card(app, ui, Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(CARD_W, CARD_H)), ticket);
                    qr_card(app, ui, Rect::from_min_size(Pos2::new(x0 + CARD_W + 24.0, y0), Vec2::new(CARD_W, CARD_H)));
                }
                LoginStep::Qr => {
                    qr_focused_card(app, ui, Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(CARD_W, CARD_H)));
                    form_card(app, ui, Rect::from_min_size(Pos2::new(x0 + CARD_W + 24.0, y0), Vec2::new(CARD_W, CARD_H)));
                }
            }

            // passkey + fallback row under the cards
            let foot_y = y0 + CARD_H + 18.0;
            let row = Rect::from_min_size(Pos2::new(x0, foot_y), Vec2::new(total_w, 60.0));
            let passkey = Rect::from_min_max(
                Pos2::new(row.left() + 40.0, row.top()),
                Pos2::new(row.left() + 260.0, row.bottom() - 16.0),
            );
            theme::stroke_rect(ui.painter(), passkey, 4.0, egui::Stroke::new(1.0_f32, theme::c(0x4e5058)));
            let passkey_busy = app.store.login.busy.is_some();
            let pk_resp = ui.allocate_rect(passkey, Sense::click());
            let pk_hover = pk_resp.hovered() && !passkey_busy;
            if pk_hover {
                theme::round_rect(ui.painter(), passkey, 4.0, theme::rgba(0x4e5058, 40));
            }
            let pk_resp = pk_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            draw(
                ui.painter(),
                Icon::Key,
                Rect::from_center_size(Pos2::new(passkey.left() + 22.0, passkey.center().y), Vec2::splat(18.0)),
                if passkey_busy { theme::TEXT_FAINT() } else { theme::TEXT_NORMAL() },
                1.8,
            );
            ui.painter().text(
                Pos2::new(passkey.left() + 38.0, passkey.center().y),
                Align2::LEFT_CENTER,
                "Sign in with a Passkey",
                egui::FontId::proportional(13.5),
                if passkey_busy { theme::TEXT_MUTED() } else { theme::TEXT_BRIGHT() },
            );
            if pk_resp.clicked() && !passkey_busy {
                app.command(aether_net::Command::PasskeyLogin);
            }

            let web = Rect::from_min_max(
                Pos2::new(row.right() - 320.0, row.top()),
                Pos2::new(row.right() - 40.0, row.bottom() - 16.0),
            );
            let web_resp = ui.allocate_rect(web, Sense::click());
            let web_resp = web_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            draw(
                ui.painter(),
                Icon::Qr,
                Rect::from_center_size(Pos2::new(web.left() + 16.0, web.center().y), Vec2::splat(18.0)),
                theme::TEXT_MUTED(),
                1.8,
            );
            ui.painter().text(
                Pos2::new(web.left() + 42.0, web.center().y),
                Align2::LEFT_CENTER,
                "Sign in with Discord's page (passkey, CAPTCHA)",
                egui::FontId::proportional(12.0),
                theme::TEXT_LINK(),
            );
            if web_resp.clicked() {
                app.command(aether_net::Command::OpenLoginPage);
            }

            // demo link
            let demo = Rect::from_center_size(
                Pos2::new(screen.center().x, foot_y + 64.0),
                Vec2::new(300.0, 24.0),
            );
            let demo_resp = ui.allocate_rect(demo, Sense::click());
            let demo_resp = demo_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().text(
                demo.center(),
                Align2::CENTER_CENTER,
                "Just exploring? Open the UI with demo data →",
                egui::FontId::proportional(12.5),
                theme::TEXT_LINK(),
            );
            if demo_resp.clicked() {
                app.enter_demo();
            }
        });
    if app.store.login.reset_link_open {
        reset_link_modal(app, ctx);
    }
}

fn card_bg(ui: &mut egui::Ui, rect: Rect) {
    theme::round_rect(ui.painter(), rect, 8.0, theme::LOGIN_CARD_BG());
}

/// The bar Aether draws above the embedded login page (like RustCord's notice
/// bar): branding, the login's current status, and a way back.
fn notice_bar(app: &mut AetherApp, ctx: &egui::Context) {
    let bar_h = theme::LOGIN_BAR_H;
    let top = crate::views::title_bar::H;
    egui::Area::new(Id::new("login-notice-bar"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let p = ui.painter();
            let width = ctx.screen_rect().width();
            p.rect_filled(Rect::from_min_size(Pos2::new(0.0, top), Vec2::new(width, bar_h)), 0.0, theme::GUILD_BG());
            theme::hdivider(p, top + bar_h - 0.5, 0.0, width, theme::DIVIDER());
            let cy = top + bar_h / 2.0;

            let back = Rect::from_min_size(Pos2::new(10.0, cy - 12.0), Vec2::splat(24.0));
            let resp = ui.interact(back, Id::new("login-back"), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                theme::round_rect(p, back, 12.0, theme::c(0x3a3c42));
            }
            draw(p, Icon::ChevronLeft, back.shrink(5.0), theme::TEXT_BRIGHT(), 2.0);
            if resp.clicked() {
                app.close_login_page();
            }

            p.text(
                Pos2::new(back.right() + 12.0, cy),
                Align2::LEFT_CENTER,
                "Aether",
                egui::FontId::proportional(13.5),
                theme::TEXT_BRIGHT(),
            );
            let brand_w = theme::measure(p, "Aether", egui::FontId::proportional(13.5)).x;
            theme::vdivider(
                p,
                back.right() + 20.0 + brand_w,
                cy - 9.0,
                cy + 9.0,
                theme::DIVIDER(),
            );
            let status = app
                .store
                .login
                .qr_status
                .clone()
                .unwrap_or_else(|| "Discord's own login page — password, passkey, QR and CAPTCHA all here".into());
            p.text(
                Pos2::new(back.right() + 32.0 + brand_w, cy),
                Align2::LEFT_CENTER,
                status,
                egui::FontId::proportional(12.0),
                theme::TEXT_MUTED(),
            );
        });
}

fn label(ui: &mut egui::Ui, pos: Pos2, text: &str) {
    ui.painter().text(
        pos,
        Align2::LEFT_TOP,
        text.to_uppercase(),
        egui::FontId::proportional(11.0),
        theme::TEXT_MUTED(),
    );
}

fn input_box(ui: &mut egui::Ui, rect: Rect, text: &mut String, hint: &str, password: bool) -> egui::Response {
    theme::round_rect(ui.painter(), rect, 3.0, theme::INPUT_BG());
    let mut edit = if password {
        egui::TextEdit::singleline(text).password(true)
    } else {
        egui::TextEdit::singleline(text)
    };
    edit = edit
        .hint_text(egui::RichText::new(hint).color(theme::TEXT_FAINT()))
        .text_color(theme::TEXT_BRIGHT())
        .frame(false)
        .font(egui::TextStyle::Body);
    ui.put(rect.shrink2(Vec2::new(12.0, 6.0)), edit)
}

fn form_card(app: &mut AetherApp, ui: &mut egui::Ui, rect: Rect) {
    card_bg(ui, rect);
    let x = rect.left() + 32.0;
    let mut y = rect.top() + 32.0;

    ui.painter().text(
        Pos2::new(x, y),
        Align2::LEFT_TOP,
        "Welcome back!",
        egui::FontId::proportional(24.0),
        theme::TEXT_BRIGHT(),
    );
    y += 34.0;
    ui.painter().text(
        Pos2::new(x, y),
        Align2::LEFT_TOP,
        "We're so excited to see you again!",
        egui::FontId::proportional(15.0),
        theme::TEXT_MUTED(),
    );
    y += 40.0;

    label(ui, Pos2::new(x, y), "Email or phone number");
    y += 16.0;
    let email_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(CARD_W - 64.0, 40.0));
    let resp = ui.interact(email_rect, Id::new("email-box"), Sense::click_and_drag());
    let _ = resp;
    {
        let login = &mut app.store.login.login;
        input_box(ui, email_rect, login, "someone@example.com", false);
    }
    y += 56.0;

    label(ui, Pos2::new(x, y), "Password");
    y += 16.0;
    let pw_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(CARD_W - 64.0, 40.0));
    {
        let pw = &mut app.store.login.password;
        input_box(ui, pw_rect, pw, "••••••••••", true);
    }
    y += 48.0;

    let resetting = app.store.login.resetting;
    let forgot = Rect::from_min_size(Pos2::new(x, y), Vec2::new(220.0, 20.0));
    let fresp = ui.allocate_rect(forgot, Sense::click());
    let fresp = if resetting {
        fresp
    } else {
        fresp.on_hover_cursor(egui::CursorIcon::PointingHand)
    };
    ui.painter().text(
        Pos2::new(x, y),
        Align2::LEFT_TOP,
        "Forgot your password?",
        egui::FontId::proportional(12.5),
        if fresp.hovered() && !resetting {
            theme::TEXT_BRIGHT()
        } else if resetting {
            theme::TEXT_FAINT()
        } else {
            theme::TEXT_LINK()
        },
    );
    // In-app recovery: paste either Discord's password-reset link or the
    // one-time login link from the recovery email and finish in Aether.
    let email_link = Rect::from_min_size(
        Pos2::new(x + CARD_W - 64.0 - 132.0, y),
        Vec2::new(132.0, 20.0),
    );
    let el_resp = ui
        .allocate_rect(email_link, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().text(
        Pos2::new(email_link.right(), y),
        Align2::RIGHT_TOP,
        "Use emailed link",
        egui::FontId::proportional(12.5),
        if el_resp.hovered() {
            theme::TEXT_BRIGHT()
        } else {
            theme::TEXT_LINK()
        },
    );
    if el_resp.clicked() && !resetting {
        app.store.login.reset_link_open = true;
        app.store.login.reset_link_error = None;
        app.store.login.reset_mfa_token = None;
        app.store.login.reset_mfa_ticket = None;
        app.store.login.reset_mfa_methods.clear();
    }
    if fresp.clicked() && !resetting {
        let login = app.store.login.login.trim().to_string();
        if login.is_empty() {
            // No email/phone typed yet: open Discord's official reset page.
            app.store.login.reset_ok = true;
            app.store.login.reset_message = Some(
                "Enter your email or phone number above, or use the Discord reset page that just opened."
                    .into(),
            );
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://discord.com/reset"));
        } else {
            // Standard Discord forgot-password flow: POST /auth/forgot { login }
            // requests the password-reset email to the account's address.
            app.store.login.resetting = true;
            app.store.login.reset_message = None;
            app.command(aether_net::Command::ForgotPassword { login });
        }
    }
    y += 24.0;
    if resetting {
        ui.painter().text(
            Pos2::new(x, y),
            Align2::LEFT_TOP,
            "Sending password reset email...",
            egui::FontId::proportional(12.0),
            theme::TEXT_MUTED(),
        );
        y += 18.0;
    } else if let Some(msg) = app.store.login.reset_message.clone() {
        let color = if app.store.login.reset_ok {
            theme::c(0x7ecb94)
        } else {
            theme::RED
        };
        let max_w = CARD_W - 64.0;
        let galley = ui.painter().layout(
            msg,
            egui::FontId::proportional(12.0),
            color,
            max_w,
        );
        let gh = galley.size().y;
        ui.painter().galley(Pos2::new(x, y), galley, color);
        y += gh + 6.0;
    }
    y += 8.0;

    let btn = Rect::from_min_size(Pos2::new(x, y), Vec2::new(CARD_W - 64.0, 44.0));
    let busy = app.store.login.busy.is_some();
    if busy {
        theme::round_rect(ui.painter(), btn, 3.0, theme::BLURPLE_HOVER);
        ui.painter().text(
            btn.center(),
            Align2::CENTER_CENTER,
            app.store.login.busy.clone().unwrap_or_default(),
            egui::FontId::proportional(15.0),
            Color32::WHITE,
        );
    } else if theme::button(ui, btn, "Log In", theme::BLURPLE, Color32::WHITE, 3.0, 15.0) {
        let login = app.store.login.login.trim().to_string();
        let password = app.store.login.password.clone();
        if login.is_empty() || password.is_empty() {
            app.store.login.error = Some("Enter your email and password (or try the demo below)".into());
        } else {
            app.store.login.error = None;
            app.command(aether_net::Command::LoginEmail { login, password });
        }
    }
    y += 60.0;

    if let Some(err) = app.store.login.error.clone() {
        ui.painter().text(
            Pos2::new(x, y),
            Align2::LEFT_TOP,
            format!("⚠ {err}"),
            egui::FontId::proportional(12.5),
            theme::RED,
        );
        y += 24.0;
    }

    let need = Rect::from_min_size(Pos2::new(x, rect.bottom() - 40.0), Vec2::new(300.0, 20.0));
    let nresp = ui.allocate_rect(need, Sense::click());
    let nresp = nresp.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().text(
        Pos2::new(x, need.top()),
        Align2::LEFT_TOP,
        "Need an account? Register in the browser flow",
        egui::FontId::proportional(12.5),
        theme::TEXT_LINK(),
    );
    if nresp.clicked() {
        app.command(aether_net::Command::OpenWebLogin);
    }
    let _ = x;
}

fn totp_card(app: &mut AetherApp, ui: &mut egui::Ui, rect: Rect, ticket: String) {
    card_bg(ui, rect);
    let x = rect.left() + 32.0;
    let mut y = rect.top() + 32.0;

    ui.painter().text(
        Pos2::new(x, y),
        Align2::LEFT_TOP,
        "Two-factor authentication",
        egui::FontId::proportional(24.0),
        theme::TEXT_BRIGHT(),
    );
    y += 34.0;
    ui.painter().text(
        Pos2::new(x, y),
        Align2::LEFT_TOP,
        "Enter the 6-digit code from your authenticator app.",
        egui::FontId::proportional(14.0),
        theme::TEXT_MUTED(),
    );
    y += 44.0;

    label(ui, Pos2::new(x, y), "Authentication code");
    y += 16.0;
    let code_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(CARD_W - 64.0, 40.0));
    {
        let code = &mut app.store.login.totp_code;
        input_box(ui, code_rect, code, "123456", false);
    }
    y += 60.0;

    if let Some(err) = app.store.login.error.clone() {
        ui.painter().text(
            Pos2::new(x, y),
            Align2::LEFT_TOP,
            format!("⚠ {err}"),
            egui::FontId::proportional(12.5),
            theme::RED,
        );
        y += 24.0;
    }

    let btn = Rect::from_min_size(Pos2::new(x, y), Vec2::new(CARD_W - 64.0, 44.0));
    if theme::button(ui, btn, "Verify", theme::BLURPLE, Color32::WHITE, 3.0, 15.0) {
        let code = app.store.login.totp_code.trim().to_string();
        if code.len() >= 6 {
            app.command(aether_net::Command::LoginTotp { code, ticket });
        } else {
            app.store.login.error = Some("That code doesn't look complete".into());
        }
    }
    y += 60.0;

    let back = Rect::from_min_size(Pos2::new(x, y + 8.0), Vec2::new(160.0, 20.0));
    let bresp = ui.allocate_rect(back, Sense::click());
    let bresp = bresp.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().text(
        Pos2::new(x, back.top()),
        Align2::LEFT_TOP,
        "← Back to login",
        egui::FontId::proportional(12.5),
        theme::TEXT_LINK(),
    );
    if bresp.clicked() {
        app.store.login.step = LoginStep::Form;
        app.store.login.error = None;
    }
}

fn qr_card(app: &mut AetherApp, ui: &mut egui::Ui, rect: Rect) {
    card_bg(ui, rect);
    let cx = rect.center().x;
    let mut y = rect.top() + 36.0;

    ui.painter().text(
        Pos2::new(cx, y),
        Align2::CENTER_TOP,
        "Log in with QR code",
        egui::FontId::proportional(24.0),
        theme::TEXT_BRIGHT(),
    );
    y += 40.0;
    ui.painter().text(
        Pos2::new(cx, y),
        Align2::CENTER_TOP,
        "Scan it with the Discord mobile app\nto log in instantly.",
        egui::FontId::proportional(13.0),
        theme::TEXT_MUTED(),
    );
    y += 56.0;

    let qr_size = 168.0;
    let qr_rect = Rect::from_center_size(Pos2::new(cx, y + qr_size / 2.0), Vec2::splat(qr_size));
    theme::round_rect(ui.painter(), qr_rect.expand(6.0), 6.0, Color32::WHITE);

    if app.store.login.qr_url.is_none() {
        let start = Rect::from_center_size(Pos2::new(cx, y + 12.0), Vec2::new(160.0, 36.0));
        if theme::button(
            ui,
            start,
            "Start QR session",
            theme::c(0x4e5058),
            theme::TEXT_BRIGHT(),
            4.0,
            13.0,
        ) {
            app.command(aether_net::Command::QrBegin);
        }
    } else if let Some(tex) = app.qr_texture.clone() {
        ui.painter().image(
            tex.id(),
            qr_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter().text(
            qr_rect.center(),
            Align2::CENTER_CENTER,
            "generating…",
            egui::FontId::proportional(12.0),
            theme::TEXT_FAINT(),
        );
    }

    let status = app.store.login.qr_status.clone();
    if let Some(status) = status {
        y += qr_size + 24.0;
        ui.painter().text(
            Pos2::new(cx, y),
            Align2::CENTER_TOP,
            status,
            egui::FontId::proportional(12.5),
            if app.store.login.qr_failed { theme::RED } else { theme::GREEN },
        );
    } else if app.store.login.qr_url.is_some() {
        y += qr_size + 24.0;
        ui.painter().text(
            Pos2::new(cx, y),
            Align2::CENTER_TOP,
            "Waiting for a scan…",
            egui::FontId::proportional(12.5),
            theme::TEXT_MUTED(),
        );
    }

    y += 48.0;
    let back = Rect::from_center_size(Pos2::new(cx, y), Vec2::new(180.0, 22.0));
    let bresp = ui.allocate_rect(back, Sense::click());
    let bresp = bresp.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().text(
        back.center(),
        Align2::CENTER_CENTER,
        "← Use email / password",
        egui::FontId::proportional(12.5),
        theme::TEXT_LINK(),
    );
    if bresp.clicked() {
        app.command(aether_net::Command::QrCancel);
        app.store.login.step = LoginStep::Form;
        app.store.login.qr_url = None;
        app.store.login.qr_status = None;
    }
}

fn qr_focused_card(app: &mut AetherApp, ui: &mut egui::Ui, rect: Rect) {
    // Same as qr_card but bigger — reuse it.
    qr_card(app, ui, rect);
}


/// In-app password recovery modal: paste the link from Discord's recovery
/// email (standard `/reset#token=...` link or `/login/one-time?token=...` link),
/// choose a new password, and let Aether redeem it and sign in directly.
fn reset_link_modal(app: &mut AetherApp, ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let mut close = false;
    let mut submit_link: Option<(String, String)> = None;
    let mut submit_mfa: Option<(String, String, String, String, String)> = None;
    let mut toggle_method = false;

    egui::Area::new(Id::new("reset-link-modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let login = &mut app.store.login;
            let is_mfa = login.reset_mfa_token.is_some();
            let w = 440.0_f32.min((screen.width() - 32.0).max(320.0));
            let h = if is_mfa { 302.0 } else { 468.0 };
            let shield = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, 0.0, theme::rgba(0x000000, 150));
            let card = Rect::from_center_size(screen.center(), Vec2::new(w, h));
            let _card_hit = ui.interact(card, Id::new("reset-link-card"), Sense::click());
            if shield.clicked() && !login.reset_link_busy {
                close = true;
            }
            theme::round_rect(ui.painter(), card, 8.0, theme::c(0x313338));
            let x = card.left() + 24.0;
            let inner_w = w - 48.0;
            let p = ui.painter().clone();

            // Close X.
            let close_rect = Rect::from_center_size(
                Pos2::new(card.right() - 26.0, card.top() + 28.0),
                Vec2::splat(28.0),
            );
            let cresp = ui
                .interact(close_rect, Id::new("reset-link-close"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if cresp.hovered() {
                theme::round_rect(&p, close_rect, 4.0, theme::c(0x3a3c42));
            }
            draw(&p, Icon::Close, close_rect.shrink(6.0), theme::TEXT_MUTED(), 1.8);
            if cresp.clicked() && !login.reset_link_busy {
                close = true;
            }

            if is_mfa {
                p.text(
                    Pos2::new(x, card.top() + 32.0),
                    Align2::LEFT_CENTER,
                    "Two-factor authentication",
                    egui::FontId::proportional(20.0),
                    theme::TEXT_BRIGHT(),
                );
                let method_label = match login.reset_mfa_method.as_str() {
                    "backup" => "backup code",
                    "totp" => "authenticator code",
                    other => other,
                };
                p.text(
                    Pos2::new(x, card.top() + 66.0),
                    Align2::LEFT_TOP,
                    format!("Enter the 6-digit code from your {method_label} to finish resetting your password."),
                    egui::FontId::proportional(13.0),
                    theme::TEXT_MUTED(),
                );
                label(ui, Pos2::new(x, card.top() + 110.0), "Authentication code");
                let code_rect = Rect::from_min_size(
                    Pos2::new(x, card.top() + 128.0),
                    Vec2::new(inner_w, 40.0),
                );
                input_box(ui, code_rect, &mut login.reset_mfa_code, "123456", false);
                if login.reset_mfa_methods.iter().any(|m| m == "totp")
                    && login.reset_mfa_methods.iter().any(|m| m == "backup")
                {
                    let toggle = Rect::from_min_size(
                        Pos2::new(x, card.top() + 176.0),
                        Vec2::new(180.0, 20.0),
                    );
                    let tr = ui
                        .allocate_rect(toggle, Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    p.text(
                        Pos2::new(x, card.top() + 180.0),
                        Align2::LEFT_CENTER,
                        if login.reset_mfa_method == "totp" {
                            "Use a backup code instead"
                        } else {
                            "Use an authenticator code instead"
                        },
                        egui::FontId::proportional(12.0),
                        theme::TEXT_LINK(),
                    );
                    if tr.clicked() {
                        toggle_method = true;
                    }
                }
                if let Some(err) = login.reset_link_error.clone() {
                    let g = p.layout(
                        err,
                        egui::FontId::proportional(12.0),
                        theme::RED,
                        inner_w,
                    );
                    p.galley(Pos2::new(x, card.top() + 202.0), g, theme::RED);
                }
                let btn = Rect::from_min_size(
                    Pos2::new(x, card.bottom() - 66.0),
                    Vec2::new(inner_w, 42.0),
                );
                let label_text = if login.reset_link_busy {
                    "Verifying..."
                } else {
                    "Verify & Reset Password"
                };
                if theme::button(
                    ui,
                    btn,
                    label_text,
                    if login.reset_link_busy {
                        theme::BLURPLE_HOVER
                    } else {
                        theme::BLURPLE
                    },
                    Color32::WHITE,
                    4.0,
                    14.5,
                ) && !login.reset_link_busy
                {
                    let code = login.reset_mfa_code.trim().to_string();
                    if code.is_empty() {
                        login.reset_link_error = Some("Enter your authentication code.".into());
                    } else if let (Some(token), Some(ticket)) = (
                        login.reset_mfa_token.clone(),
                        login.reset_mfa_ticket.clone(),
                    ) {
                        submit_mfa = Some((
                            token,
                            login.reset_new_password.clone(),
                            ticket,
                            code,
                            login.reset_mfa_method.clone(),
                        ));
                    }
                }
                let back = Rect::from_min_size(
                    Pos2::new(x, card.bottom() - 20.0),
                    Vec2::new(120.0, 18.0),
                );
                let br = ui
                    .allocate_rect(back, Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                p.text(
                    Pos2::new(x, card.bottom() - 18.0),
                    Align2::LEFT_CENTER,
                    "Cancel",
                    egui::FontId::proportional(12.0),
                    theme::TEXT_LINK(),
                );
                if br.clicked() && !login.reset_link_busy {
                    login.reset_mfa_token = None;
                    login.reset_mfa_ticket = None;
                    login.reset_mfa_methods.clear();
                    login.reset_mfa_code.clear();
                    login.reset_link_error = None;
                }
                return;
            }

            p.text(
                Pos2::new(x, card.top() + 32.0),
                Align2::LEFT_CENTER,
                "Reset your password",
                egui::FontId::proportional(20.0),
                theme::TEXT_BRIGHT(),
            );
            let intro = p.layout(
                "Paste the Reset Password link from the email (https://discord.com/reset#token=...). One-time links work too, but are single-use — don't open them in Discord first.".to_string(),
                egui::FontId::proportional(13.0),
                theme::TEXT_MUTED(),
                inner_w,
            );
            p.galley(Pos2::new(x, card.top() + 54.0), intro, theme::TEXT_MUTED());

            label(ui, Pos2::new(x, card.top() + 124.0), "Email link or token");
            let link_rect = Rect::from_min_size(
                Pos2::new(x, card.top() + 142.0),
                Vec2::new(inner_w, 40.0),
            );
            let link_resp = input_box(
                ui,
                link_rect,
                &mut login.reset_link_input,
                "https://discord.com/reset#token=...",
                false,
            );
            if link_resp.changed() {
                login.reset_link_error = None;
            }

            label(ui, Pos2::new(x, card.top() + 194.0), "New password");
            let pw_rect = Rect::from_min_size(
                Pos2::new(x, card.top() + 212.0),
                Vec2::new(inner_w, 40.0),
            );
            let pw_resp = input_box(
                ui,
                pw_rect,
                &mut login.reset_new_password,
                "At least 8 characters",
                true,
            );
            if pw_resp.changed() {
                login.reset_link_error = None;
            }

            label(ui, Pos2::new(x, card.top() + 264.0), "Confirm new password");
            let cf_rect = Rect::from_min_size(
                Pos2::new(x, card.top() + 282.0),
                Vec2::new(inner_w, 40.0),
            );
            let cf_resp = input_box(
                ui,
                cf_rect,
                &mut login.reset_confirm_password,
                "",
                true,
            );
            if cf_resp.changed() {
                login.reset_link_error = None;
            }

            if let Some(err) = login.reset_link_error.clone() {
                let g = p.layout(
                    err,
                    egui::FontId::proportional(12.0),
                    theme::RED,
                    inner_w,
                );
                p.galley(Pos2::new(x, card.top() + 332.0), g, theme::RED);
            }

            let btn = Rect::from_min_size(
                Pos2::new(x, card.bottom() - 66.0),
                Vec2::new(inner_w, 42.0),
            );
            let label_text = if login.reset_link_busy {
                "Resetting password..."
            } else {
                "Reset Password & Sign In"
            };
            if theme::button(
                ui,
                btn,
                label_text,
                if login.reset_link_busy {
                    theme::BLURPLE_HOVER
                } else {
                    theme::BLURPLE
                },
                Color32::WHITE,
                4.0,
                14.5,
            ) && !login.reset_link_busy
            {
                let link = login.reset_link_input.trim().to_string();
                let pw = login.reset_new_password.clone();
                if link.is_empty() {
                    login.reset_link_error =
                        Some("Paste the recovery link from the email first.".into());
                } else if pw.len() < 8 || pw.len() > 72 {
                    login.reset_link_error =
                        Some("Password must be 8-72 characters.".into());
                } else if pw != login.reset_confirm_password {
                    login.reset_link_error = Some("Passwords do not match.".into());
                } else {
                    login.reset_link_error = None;
                    submit_link = Some((link, pw));
                }
            }
            let cancel = Rect::from_min_size(
                Pos2::new(x, card.bottom() - 20.0),
                Vec2::new(120.0, 18.0),
            );
            let cr = ui
                .allocate_rect(cancel, Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            p.text(
                Pos2::new(x, card.bottom() - 18.0),
                Align2::LEFT_CENTER,
                "Cancel",
                egui::FontId::proportional(12.0),
                theme::TEXT_LINK(),
            );
            if cr.clicked() && !login.reset_link_busy {
                close = true;
            }
        });

    if toggle_method {
        let login = &mut app.store.login;
        if login.reset_mfa_method == "totp" {
            login.reset_mfa_method = "backup".into();
        } else {
            login.reset_mfa_method = "totp".into();
        }
        login.reset_mfa_code.clear();
        login.reset_link_error = None;
    }
    if let Some((link, pw)) = submit_link {
        app.store.login.reset_link_busy = true;
        app.store.login.reset_link_error = None;
        app.command(aether_net::Command::ResetWithLink {
            link,
            new_password: pw,
        });
    }
    if let Some((token, password, ticket, code, method)) = submit_mfa {
        app.store.login.reset_link_busy = true;
        app.store.login.reset_link_error = None;
        app.command(aether_net::Command::SubmitResetMfa {
            token,
            password,
            ticket,
            code,
            method,
        });
    }
    if close {
        let login = &mut app.store.login;
        login.reset_link_open = false;
        login.reset_link_busy = false;
        login.reset_link_error = None;
        login.reset_link_input.clear();
        login.reset_new_password.clear();
        login.reset_confirm_password.clear();
        login.reset_mfa_token = None;
        login.reset_mfa_ticket = None;
        login.reset_mfa_methods.clear();
        login.reset_mfa_method.clear();
        login.reset_mfa_code.clear();
    }
}
