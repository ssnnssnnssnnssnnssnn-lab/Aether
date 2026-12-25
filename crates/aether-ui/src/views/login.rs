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
        .frame(egui::Frame::default().fill(theme::GUILD_BG))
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
                if passkey_busy { theme::TEXT_FAINT } else { theme::TEXT_NORMAL },
                1.8,
            );
            ui.painter().text(
                Pos2::new(passkey.left() + 38.0, passkey.center().y),
                Align2::LEFT_CENTER,
                "Sign in with a Passkey",
                egui::FontId::proportional(13.5),
                if passkey_busy { theme::TEXT_MUTED } else { theme::TEXT_BRIGHT },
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
                theme::TEXT_MUTED,
                1.8,
            );
            ui.painter().text(
                Pos2::new(web.left() + 42.0, web.center().y),
                Align2::LEFT_CENTER,
                "Sign in with Discord's page (passkey, CAPTCHA)",
                egui::FontId::proportional(12.0),
                theme::TEXT_LINK,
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
                theme::TEXT_LINK,
            );
            if demo_resp.clicked() {
                app.enter_demo();
            }
        });
}

fn card_bg(ui: &mut egui::Ui, rect: Rect) {
    theme::round_rect(ui.painter(), rect, 8.0, theme::LOGIN_CARD_BG);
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
            p.rect_filled(Rect::from_min_size(Pos2::new(0.0, top), Vec2::new(width, bar_h)), 0.0, theme::GUILD_BG);
            theme::hdivider(p, top + bar_h - 0.5, 0.0, width, theme::DIVIDER);
            let cy = top + bar_h / 2.0;

            let back = Rect::from_min_size(Pos2::new(10.0, cy - 12.0), Vec2::splat(24.0));
            let resp = ui.interact(back, Id::new("login-back"), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                theme::round_rect(p, back, 12.0, theme::c(0x3a3c42));
            }
            draw(p, Icon::ChevronLeft, back.shrink(5.0), theme::TEXT_BRIGHT, 2.0);
            if resp.clicked() {
                app.close_login_page();
            }

            p.text(
                Pos2::new(back.right() + 12.0, cy),
                Align2::LEFT_CENTER,
                "Aether",
                egui::FontId::proportional(13.5),
                theme::TEXT_BRIGHT,
            );
            let brand_w = theme::measure(p, "Aether", egui::FontId::proportional(13.5)).x;
            theme::vdivider(
                p,
                back.right() + 20.0 + brand_w,
                cy - 9.0,
                cy + 9.0,
                theme::DIVIDER,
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
                theme::TEXT_MUTED,
            );
        });
}

fn label(ui: &mut egui::Ui, pos: Pos2, text: &str) {
    ui.painter().text(
        pos,
        Align2::LEFT_TOP,
        text.to_uppercase(),
        egui::FontId::proportional(11.0),
        theme::TEXT_MUTED,
    );
}

fn input_box(ui: &mut egui::Ui, rect: Rect, text: &mut String, hint: &str, password: bool) -> egui::Response {
    theme::round_rect(ui.painter(), rect, 3.0, theme::INPUT_BG);
    let mut edit = if password {
        egui::TextEdit::singleline(text).password(true)
    } else {
        egui::TextEdit::singleline(text)
    };
    edit = edit
        .hint_text(egui::RichText::new(hint).color(theme::TEXT_FAINT))
        .text_color(theme::TEXT_BRIGHT)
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
        theme::TEXT_BRIGHT,
    );
    y += 34.0;
    ui.painter().text(
        Pos2::new(x, y),
        Align2::LEFT_TOP,
        "We're so excited to see you again!",
        egui::FontId::proportional(15.0),
        theme::TEXT_MUTED,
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
            theme::TEXT_BRIGHT
        } else if resetting {
            theme::TEXT_FAINT
        } else {
            theme::TEXT_LINK
        },
    );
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
            // Real Discord flow: POST /auth/forgot { login } sends either a
            // password-reset email or a one-time login link (Discord chooses
            // via the response `method`).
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
            "Sending email...",
            egui::FontId::proportional(12.0),
            theme::TEXT_MUTED,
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
        theme::TEXT_LINK,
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
        theme::TEXT_BRIGHT,
    );
    y += 34.0;
    ui.painter().text(
        Pos2::new(x, y),
        Align2::LEFT_TOP,
        "Enter the 6-digit code from your authenticator app.",
        egui::FontId::proportional(14.0),
        theme::TEXT_MUTED,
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
        theme::TEXT_LINK,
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
        theme::TEXT_BRIGHT,
    );
    y += 40.0;
    ui.painter().text(
        Pos2::new(cx, y),
        Align2::CENTER_TOP,
        "Scan it with the Discord mobile app\nto log in instantly.",
        egui::FontId::proportional(13.0),
        theme::TEXT_MUTED,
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
            theme::TEXT_BRIGHT,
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
            theme::TEXT_FAINT,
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
            theme::TEXT_MUTED,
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
        theme::TEXT_LINK,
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
