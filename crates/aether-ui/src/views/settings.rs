//! Full-screen User Settings overlay, rebuilt against the official Discord
//! desktop client's 2025 settings redesign (web build 698700).
//!
//! Evidence: official web bundle chunks `c1ba1940a81cd65f.js` (settings modal
//! shell, sidebar, breadcrumbs, footer, search), `c47a97d92d2bc46e.pretty.js`
//! (settings tree module `260957` + panel definitions), `6216317ef08c8b6e.js`
//! (content renderer) and the CSS modules `3077640dac6432cf.css` (sidebar /
//! header), `93cdfa36e89dbda9.css` (setting rows), `c000242d37bea5a1.css`
//! (panel / divider), `193433.4dd68227404a054c.css` (buttons),
//! `531935.8b1aefd9e7b49400.css` + `448400.3c21419a2f308049.css` (text inputs)
//! and the dark-theme token sheet `952007.c35e970d024cff5f.css`.
//!
//! Layout summary:
//! - Sidebar (`sidebar_cR4ic2`): 240px, `background-base-lower` #323339,
//!   1px right `border-muted`, padding `16px 0 0 12px`. Fixed content
//!   (`padding-inline: 4px 16px`): 40px search field (`background: black 8%`, 1px opacity-20 border, radius
//!   8px, blurple focus outline). Scrollable nav (`padding: 12px 12px 16px
//!   4px`, gap 24px): sections with 14px/500 `text-muted` labels (margin
//!   `8px 8px 4px`), 36px rows (8px padding, radius 8px, 20px icon, 8px gap,
//!   body-md/medium text), 4px row gaps, 8px section bottom padding and 1px
//!   `border-subtle` dividers between sections. The version / legal footer is
//!   the last child of the scroller (10px `footnote/normal`, `text-muted`).
//! - Content column (`background-base-low` #36373e): 48px header
//!   (`padding-inline: 16px 8px`, `8px` when the back button shows), breadcrumb
//!   trail (intermediate crumbs body-md/normal #c5c6ca with `/` separators;
//!   last crumb body-md/medium `text-default`), 32px back / close icon buttons.
//!   Body scrolls a 696px max-width panel with 16px inline padding and 64px
//!   block margins (80px at <=1080px viewport). Categories use heading-xl
//!   medium 24px titles, body-sm/normal subtle subtitles, 40px dividers and
//!   48px+ rows with 12px padding, 16px radius hover fill (12% interactive
//!   background), heading-sm/medium 16px titles and body-sm/normal 14px
//!   subtle descriptions.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, Pos2, Rect, Sense, Ui, Vec2,
};

use aether_models::{AccountStanding, AuthSession, SafetyClassification, SafetyHub};
use aether_net::{AccountUpdateKind, Command, ToastKind};

use crate::app::AetherApp;
use crate::icons::{draw, Icon};
use crate::textures::avatar;
use crate::theme;

// ── Official tokens (dark theme, build 698700) ──────────────────────────────

const SIDEBAR_W: f32 = 240.0;
const SIDEBAR_INNER_W: f32 = SIDEBAR_W - 12.0 - 1.0; // padding-left 12 + border-right 1
const FIXED_W: f32 = SIDEBAR_INNER_W - 4.0 - 16.0; // fixedContent padding-inline 4/16
const NAV_W: f32 = SIDEBAR_INNER_W - 4.0; // navScroller margin-inline-end 4
const NAV_ROW_W: f32 = NAV_W - 4.0 - 12.0; // nav padding-inline 4/12
const NAV_ITEM_H: f32 = 36.0; // padding 8 + icon 20 + padding 8
const HEADER_H: f32 = 48.0;
const PANEL_MAX_W: f32 = 696.0;

#[allow(non_snake_case)]
fn SIDEBAR_BG() -> Color32 {
    theme::palette().background_base_lower
} // neutral-69, background-base-lower
#[allow(non_snake_case)]
fn CONTENT_BG() -> Color32 {
    theme::palette().background_base_low
} // neutral-66, background-base-low
#[allow(non_snake_case)]
fn PANEL_BG() -> Color32 {
    theme::palette().background_base_lowest
} // neutral-73, background-base-lowest
#[allow(non_snake_case)]
fn TEXT_STRONG() -> Color32 {
    theme::palette().text_strong
}
#[allow(non_snake_case)]
fn TEXT_DEFAULT() -> Color32 {
    theme::palette().text_default
}
#[allow(non_snake_case)]
fn TEXT_SUBTLE() -> Color32 {
    theme::palette().text_subtle
} // neutral-16
#[allow(non_snake_case)]
fn TEXT_MUTED() -> Color32 {
    theme::palette().text_muted
} // neutral-23
#[allow(non_snake_case)]
fn TEXT_LINK() -> Color32 {
    theme::palette().text_link
} // blue-new-27
#[allow(non_snake_case)]
fn TEXT_DESTRUCTIVE() -> Color32 {
    theme::palette().text_critical
} // red-new-18
#[allow(non_snake_case)]
fn TEXT_POSITIVE() -> Color32 {
    theme::palette().text_positive
} // green-new-22
const BLURPLE: Color32 = theme::raw(0x5865f2); // blurple-50
const BLURPLE_HOVER: Color32 = theme::raw(0x4452bb); // blurple-60
const BLURPLE_ACTIVE: Color32 = theme::raw(0x3a48a3); // blurple-65
const RED: Color32 = theme::raw(0xd22d39); // red-new-50
const RED_HOVER: Color32 = theme::raw(0xa9232e); // red-new-60
const RED_ACTIVE: Color32 = theme::raw(0x971d28); // red-new-65

/// rgba(151,151,159,a) — the theme's opacity layer color (`#97979f`),
/// premultiplied for egui.
const fn mod_alpha(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        (0x97 * a as u32 / 255) as u8,
        (0x97 * a as u32 / 255) as u8,
        (0x9f * a as u32 / 255) as u8,
        a,
    )
}
#[allow(non_snake_case)]
fn BORDER_MUTED() -> Color32 {
    theme::palette().border_muted
} // 4% border-muted
#[allow(non_snake_case)]
fn BORDER_SUBTLE() -> Color32 {
    theme::palette().border_subtle
} // 12% border-subtle
#[allow(non_snake_case)]
fn MOD_MUTED() -> Color32 {
    theme::palette().background_mod_muted
} // 8% background-mod-muted
#[allow(non_snake_case)]
fn MOD_NORMAL() -> Color32 {
    theme::palette().background_mod_normal
} // 16% background-mod-normal
#[allow(non_snake_case)]
fn HOVER_BG() -> Color32 {
    theme::palette().interactive_bg_hover
} // 12% interactive-background-hover
#[allow(non_snake_case)]
fn INPUT_BORDER() -> Color32 {
    theme::palette().input_border
} // 20% input-border-default
#[allow(non_snake_case)]
fn INPUT_BG() -> Color32 {
    theme::palette().input_bg
} // black 8%
/// 8% critical feedback fill (`--background-feedback-mod-critical`).
#[allow(non_snake_case)]
fn CRITICAL_HOVER() -> Color32 {
    theme::palette().critical_feedback_bg
}

// ── Settings tree (module 260957) ───────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Page {
    #[default]
    Account,
    DataPrivacy,
    MessagingPermissions,
    Notifications,
    Nitro,
    ServerBoost,
    Subscriptions,
    GiftInventory,
    Billing,
    VoiceVideo,
    Appearance,
    Accessibility,
    PartyMode,
    System,
    LanguageTime,
    RegisteredGames,
    ActivityPrivacy,
    Clips,
    GameOverlay,
    ConnectedApps,
    Developer,
}

struct Section {
    title: Option<&'static str>,
    items: &'static [Page],
}

/// Non-hoisted sections, in official order: General (untitled), Billing,
/// Experience, Games & Apps. Staff Only is gated and never shown; Other
/// (untitled, Developer gated + Log Out) is appended at runtime.
const SECTIONS: [Section; 4] = [
    Section {
        title: None,
        items: &[
            Page::Account,
            Page::DataPrivacy,
            Page::MessagingPermissions,
            Page::Notifications,
        ],
    },
    Section {
        title: Some("Billing"),
        items: &[
            Page::Nitro,
            Page::ServerBoost,
            Page::Subscriptions,
            Page::GiftInventory,
            Page::Billing,
        ],
    },
    Section {
        title: Some("Experience"),
        items: &[
            Page::VoiceVideo,
            Page::Appearance,
            Page::Accessibility,
            Page::PartyMode,
            Page::System,
            Page::LanguageTime,
        ],
    },
    Section {
        title: Some("Games & Apps"),
        items: &[
            Page::RegisteredGames,
            Page::ActivityPrivacy,
            Page::Clips,
            Page::GameOverlay,
            Page::ConnectedApps,
        ],
    },
];

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Account => "Account",
            Page::DataPrivacy => "Data & Privacy",
            Page::MessagingPermissions => "Messaging Permissions",
            Page::Notifications => "Notifications",
            Page::Nitro => "Nitro",
            Page::ServerBoost => "Server Boost",
            Page::Subscriptions => "Subscriptions",
            Page::GiftInventory => "Gift Inventory",
            Page::Billing => "Billing",
            Page::VoiceVideo => "Voice & Video",
            Page::Appearance => "Appearance",
            Page::Accessibility => "Accessibility",
            Page::PartyMode => "Party Mode",
            Page::System => "System",
            Page::LanguageTime => "Language & Time",
            Page::RegisteredGames => "Registered Games",
            Page::ActivityPrivacy => "Activity Privacy",
            Page::Clips => "Clips",
            Page::GameOverlay => "Game Overlay",
            Page::ConnectedApps => "Connected Apps",
            Page::Developer => "Developer",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Account => Icon::User,
            Page::DataPrivacy => Icon::Shield,
            Page::MessagingPermissions => Icon::Dm,
            Page::Notifications => Icon::Bell,
            Page::Nitro => Icon::Named("nitro_wheel"),
            Page::ServerBoost => Icon::Gem,
            Page::Subscriptions => Icon::Named("subscription"),
            Page::GiftInventory => Icon::Gift,
            Page::Billing => Icon::Card,
            Page::VoiceVideo => Icon::Mic,
            Page::Appearance => Icon::Palette,
            Page::Accessibility => Icon::Accessibility,
            Page::PartyMode => Icon::Named("sparkles"),
            Page::System => Icon::Key,
            Page::LanguageTime => Icon::Language,
            Page::RegisteredGames => Icon::Gamepad,
            Page::ActivityPrivacy => Icon::Users,
            Page::Clips => Icon::Video,
            Page::GameOverlay => Icon::Window,
            Page::ConnectedApps => Icon::Link,
            Page::Developer => Icon::Named("wrench"),
        }
    }

    /// Lowercase haystack used by the settings search: page title, section
    /// title and the common synonyms users type for that destination.
    fn haystack(self) -> &'static str {
        match self {
            Page::Account => {
                "account my account username email phone number password security two-factor authentication 2fa mfa logged-in devices sessions account standing family center disable close delete removal"
            }
            Page::DataPrivacy => {
                "data & privacy privacy safety how discord uses my data request my data sponsored content improve discord profile privacy"
            }
            Page::MessagingPermissions => {
                "messaging permissions dms direct messages friends server members messages"
            }
            Page::Notifications => "notifications sounds notification settings toasts unread badges",
            Page::Nitro => "nitro subscription perks boosts",
            Page::ServerBoost => "server boost boosts level perks",
            Page::Subscriptions => "subscriptions subscription credit billing",
            Page::GiftInventory => "gift inventory gifts codes",
            Page::Billing => "billing payment methods invoices receipts credit card",
            Page::VoiceVideo => {
                "voice & video voice and video voice video audio input output microphone headphones camera mute deafen"
            }
            Page::Accessibility => {
                "accessibility reduced motion contrast saturation text size colorblind"
            }
            Page::Appearance => "appearance theme themes dark light ash onyx midnight sync with computer sidebar color themes nitro message display member list",
            Page::PartyMode => "party mode pogger mode fun effects",
            Page::System => "system keybinds keyboard shortcuts hotkeys overlay browser",
            Page::LanguageTime => "language & time language time locale clock 24 hour",
            Page::RegisteredGames => "registered games game activity now playing detected games",
            Page::ActivityPrivacy => "activity privacy status share activity games",
            Page::Clips => "clips recording voice clip capture",
            Page::GameOverlay => "game overlay overlay in-game notifications",
            Page::ConnectedApps => {
                "connected apps connections connected accounts authorized apps linked accounts"
            }
            Page::Developer => "developer developer options debug api",
        }
    }

    fn matches_query(self, query: &str) -> bool {
        let hay = self.haystack();
        let title = self.label().to_ascii_lowercase();
        query.split_whitespace().all(|w| {
            title.contains(w) || hay.split_whitespace().any(|term| term.starts_with(w))
        })
    }

    fn from_store(s: &str) -> Page {
        let norm = normalize_tab(s);
        match norm.as_str() {
            "account" | "my account" => Page::Account,
            "data & privacy" | "data and privacy" | "privacy & safety" | "privacy and safety"
            | "privacy" | "data privacy" => Page::DataPrivacy,
            "messaging permissions" | "messaging permission" | "permissions" => {
                Page::MessagingPermissions
            }
            "notifications" | "notification" | "notification settings" => Page::Notifications,
            "nitro" => Page::Nitro,
            "server boost" | "server boosts" | "boost" | "boosts" => Page::ServerBoost,
            "subscriptions" | "subscription" => Page::Subscriptions,
            "gift inventory" | "gifts" | "gift" => Page::GiftInventory,
            "billing" => Page::Billing,
            "voice & video" | "voice and video" | "voice" | "voice video" => Page::VoiceVideo,
            "appearance" => Page::Appearance,
            "accessibility" => Page::Accessibility,
            "party mode" | "partymode" => Page::PartyMode,
            "system" | "keybinds" | "keybinds & system" | "keyboard shortcuts" => Page::System,
            "language & time" | "language and time" | "language" | "locale" => Page::LanguageTime,
            "registered games" | "registered game" | "games" | "game activity" => {
                Page::RegisteredGames
            }
            "activity privacy" | "activity" => Page::ActivityPrivacy,
            "clips" | "clip" => Page::Clips,
            "game overlay" | "overlay" => Page::GameOverlay,
            "connected apps" | "connected app" | "connections" | "connections & apps"
            | "connected accounts" => Page::ConnectedApps,
            "developer" | "developer options" | "debug" => Page::Developer,
            _ => Page::Account,
        }
    }

    /// Developer is gated behind staff in the official client; Aether only
    /// exposes it in debug builds or when explicitly requested for review.
    fn developer_visible() -> bool {
        cfg!(debug_assertions)
            || std::env::var("AETHER_DEBUG_UI")
                .map(|v| {
                    v.split(',')
                        .any(|f| f == "developer" || f.eq_ignore_ascii_case("tab=Developer"))
                })
                .unwrap_or(false)
    }
}

fn normalize_tab(s: &str) -> String {
    s.replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Subpage {
    Mfa,
    Devices,
    Standing,
}

impl Subpage {
    fn title(self) -> &'static str {
        match self {
            Subpage::Mfa => "Multi-Factor Authentication",
            Subpage::Devices => "Logged-in Devices",
            Subpage::Standing => "Account Standing",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum AccountModalKind {
    #[default]
    None,
    Username,
    Password,
    Email,
    Disable,
    Delete,
    Harvest,
}

impl AccountModalKind {
    fn is_open(self) -> bool {
        !matches!(self, AccountModalKind::None)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum EmailFlowStep {
    #[default]
    Start,
    Code,
    NewEmail,
}

/// Inline account-edit modal state (username, password, email flow, password
/// confirmation for disable/delete, and the data-harvest category picker).
#[derive(Clone)]
struct AccountModal {
    kind: AccountModalKind,
    field1: String,
    field2: String,
    field3: String,
    error: Option<String>,
    busy: bool,
    email_step: EmailFlowStep,
    email_token: String,
    harvest_selected: [bool; 7],
    harvest_empty_error: bool,
}

impl Default for AccountModal {
    fn default() -> Self {
        Self {
            kind: AccountModalKind::None,
            field1: String::new(),
            field2: String::new(),
            field3: String::new(),
            error: None,
            busy: false,
            email_step: EmailFlowStep::Start,
            email_token: String::new(),
            harvest_selected: [false; 7],
            harvest_empty_error: false,
        }
    }
}

/// Transient settings overlay state (kept in egui memory so the store stays
/// focused on Discord data).
#[derive(Clone)]
struct SettingsState {
    open_seen: bool,
    debug_applied: bool,
    page_seen: Page,
    subpage: Option<Subpage>,
    search: String,
    reveal_email: bool,
    reveal_phone: bool,
    logout_confirm: bool,
    more_open: bool,
    more_anchor: Option<Rect>,
    modal: AccountModal,
    standing_active_open: bool,
    standing_expired_open: bool,
    standing_active_limit: usize,
    standing_expired_limit: usize,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            open_seen: false,
            debug_applied: false,
            page_seen: Page::Account,
            subpage: None,
            search: String::new(),
            reveal_email: false,
            reveal_phone: false,
            logout_confirm: false,
            more_open: false,
            more_anchor: None,
            modal: AccountModal::default(),
            standing_active_open: false,
            standing_expired_open: false,
            standing_active_limit: 3,
            standing_expired_limit: 3,
        }
    }
}

/// Resets the overlay's transient UI state (used by logout / account removal).
pub fn reset_overlay_state(ctx: &egui::Context) {
    store_state(ctx, &SettingsState::default());
}

fn mutate_state(ctx: &egui::Context, f: impl FnOnce(&mut SettingsState)) {
    let mut s = load_state(ctx);
    if !s.open_seen {
        return;
    }
    f(&mut s);
    store_state(ctx, &s);
}

/// `PATCH /users/@me` succeeded: close the edit modal and reset transient
/// reveal toggles so the new values are masked again.
pub fn on_account_updated(ctx: &egui::Context, _kind: aether_net::AccountUpdateKind) {
    mutate_state(ctx, |s| {
        s.modal = AccountModal::default();
        s.reveal_email = false;
        s.reveal_phone = false;
    });
}

/// An account request failed: show Discord's error inline in the open modal.
pub fn on_account_error(ctx: &egui::Context, error: &str) {
    mutate_state(ctx, |s| {
        s.modal.busy = false;
        s.modal.error = Some(error.to_string());
    });
}

/// `PUT /users/@me/email` succeeded: advance the email modal to the code step.
pub fn on_email_code_sent(ctx: &egui::Context) {
    mutate_state(ctx, |s| {
        s.modal.email_step = EmailFlowStep::Code;
        s.modal.field1.clear();
        s.modal.error = None;
        s.modal.busy = false;
    });
}

/// `POST /users/@me/email/verify-code` succeeded: advance to the new-email
/// step with the returned email token.
pub fn on_email_code_verified(ctx: &egui::Context, token: String) {
    mutate_state(ctx, |s| {
        s.modal.email_step = EmailFlowStep::NewEmail;
        s.modal.email_token = token;
        s.modal.field1.clear();
        s.modal.field2.clear();
        s.modal.error = None;
        s.modal.busy = false;
    });
}

/// `POST /users/@me/harvest` succeeded: close the category picker.
pub fn on_harvest_requested(ctx: &egui::Context) {
    mutate_state(ctx, |s| {
        s.modal = AccountModal::default();
    });
}

fn state_id() -> Id {
    Id::new("aether-settings-state")
}

fn load_state(ctx: &egui::Context) -> SettingsState {
    ctx.data(|d| d.get_temp::<SettingsState>(state_id()))
        .unwrap_or_default()
}

fn store_state(ctx: &egui::Context, state: &SettingsState) {
    ctx.data_mut(|d| d.insert_temp(state_id(), state.clone()));
}

/// Demo / screenshot hooks: `AETHER_DEBUG_UI=settings,sub=devices` etc.
fn apply_debug_flags(state: &mut SettingsState) {
    let Ok(ui) = std::env::var("AETHER_DEBUG_UI") else {
        return;
    };
    for flag in ui.split(',') {
        match flag {
            "sub=devices" => state.subpage = Some(Subpage::Devices),
            "sub=mfa" => state.subpage = Some(Subpage::Mfa),
            "sub=standing" => state.subpage = Some(Subpage::Standing),
            "standing_open" => state.standing_active_open = true,
            "more" => state.more_open = true,
            "logout" => state.logout_confirm = true,
            "reveal" => state.reveal_email = true,
            "modal=username" => state.modal = AccountModal { kind: AccountModalKind::Username, ..Default::default() },
            "modal=password" => state.modal = AccountModal { kind: AccountModalKind::Password, ..Default::default() },
            "modal=email" => state.modal = AccountModal { kind: AccountModalKind::Email, ..Default::default() },
            "modal=disable" => state.modal = AccountModal { kind: AccountModalKind::Disable, ..Default::default() },
            "modal=delete" => state.modal = AccountModal { kind: AccountModalKind::Delete, ..Default::default() },
            "modal=harvest" => state.modal = AccountModal { kind: AccountModalKind::Harvest, ..Default::default() },
            "email=code" => { state.modal = AccountModal { kind: AccountModalKind::Email, email_step: EmailFlowStep::Code, ..Default::default() }; }
            "email=new" => { state.modal = AccountModal { kind: AccountModalKind::Email, email_step: EmailFlowStep::NewEmail, ..Default::default() }; }
            _ => {
                if let Some(q) = flag.strip_prefix("search=") {
                    state.search = q.replace('_', " ");
                }
            }
        }
    }
}

/// Loads the official overlay geometry: the custom Aether title bar stays
/// visible above User Settings.
fn overlay_screen(ctx: &egui::Context) -> Rect {
    let screen = ctx.screen_rect();
    Rect::from_min_max(
        Pos2::new(screen.left(), screen.top() + crate::views::title_bar::H),
        screen.max,
    )
}

/// Official modal shell geometry (`outerContainer__F9ieB` / `modal__F9ieB` +
/// `container_dvN-MP`): >1080px wide renders as a centered popup inset 40px
/// from the viewport (max-width 1400px), radius 12px, with a dark scrim; at
/// <=1080px it becomes full-bleed (no radius / border).
fn popup_rect(screen: Rect, compact: bool) -> Rect {
    if compact {
        return screen;
    }
    let w = (screen.width() - 80.0).min(1400.0).max(320.0);
    let h = (screen.height() - 80.0).max(240.0);
    Rect::from_center_size(screen.center(), Vec2::new(w, h))
}

// ── Overlay shell ───────────────────────────────────────────────────────────

pub fn show(app: &mut AetherApp, ctx: &egui::Context) {
    let mut state = load_state(ctx);
    let page = Page::from_store(&app.store.settings_tab);

    if !state.open_seen {
        state = SettingsState {
            open_seen: true,
            ..SettingsState::default()
        };
    }
    if !state.debug_applied {
        state.debug_applied = true;
        apply_debug_flags(&mut state);
    }
    if state.page_seen != page {
        state.page_seen = page;
        state.subpage = None;
        state.reveal_email = false;
        state.more_open = false;
    }

    let mut close = false;
    let mut logged_out = false;

    let screen = overlay_screen(ctx);
    let compact = screen.width() <= 1080.0;
    let popup = popup_rect(screen, compact);

    // Esc: close the topmost layer first (edit modal, More menu, confirm
    // dialog, nested panel), then User Settings itself.
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        if state.modal.kind.is_open() {
            if !state.modal.busy {
                state.modal = AccountModal::default();
            }
        } else if state.more_open {
            state.more_open = false;
        } else if state.logout_confirm {
            state.logout_confirm = false;
        } else if state.subpage.is_some() {
            state.subpage = None;
        } else {
            close = true;
        }
    }

    // Kick off the real data loads for the open panel (skipped in demo mode,
    // which seeds local fixtures).
    if state.subpage == Some(Subpage::Standing)
        || (page == Page::Account && state.subpage.is_none())
    {
        ensure_standing(app);
    }
    if state.subpage == Some(Subpage::Devices)
        || (page == Page::Account && state.subpage.is_none())
    {
        ensure_sessions(app);
    }

    egui::Area::new(Id::new("settings-overlay"))
        .order(egui::Order::Foreground)
        // Anchor below the custom title bar so the Area's own interaction
        // rect never covers the title-bar buttons.
        .fixed_pos(screen.min)
        // The Area's built-in move/click widget spans the whole overlay; give
        // it only hover sense so it never swallows clicks meant for the
        // custom title bar above the overlay.
        .sense(egui::Sense::hover())
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            // Modal backdrop: official --background-scrim (black 72%).
            p.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 184));
            let bg_resp = ui.interact(screen, Id::new("settings-bg"), Sense::click());
            if bg_resp.clicked() && !state.modal.kind.is_open() && !state.logout_confirm {
                let outside = ui
                    .ctx()
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|pos| !popup.contains(pos));
                if outside {
                    close = true;
                }
            }

            // Popup surface: shadow-high, background-base-lower, 12px radius,
            // 1px border-subtle. At <=1080px it becomes full-bleed.
            if !compact {
                p.add(
                    egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 61),
                    }
                    .as_shape(popup, 12.0),
                );
                theme::round_rect(&p, popup, 12.0, SIDEBAR_BG());
            } else {
                p.rect_filled(popup, 0.0, SIDEBAR_BG());
            }

            // ── Sidebar ─────────────────────────────────────────────────────
            let sidebar =
                Rect::from_min_size(popup.min, Vec2::new(SIDEBAR_W, popup.height()));
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(sidebar.right() - 1.0, sidebar.top()),
                    sidebar.right_bottom(),
                ),
                0.0,
                BORDER_MUTED(),
            );

            // Fixed content: settings search at the top of the sidebar (the
            // official tree has no "Profiles" destination — the hoisted
            // profile section is a profile-editor card, not a settings page).
            let fixed_x = sidebar.left() + 16.0;
            let fixed_top = sidebar.top() + 16.0;
            let search_rect = Rect::from_min_size(
                Pos2::new(fixed_x, fixed_top),
                Vec2::new(FIXED_W, 40.0),
            );
            let search_resp = draw_search_input(ui, search_rect, &mut state.search);
            let _ = search_resp;
            let query = state.search.trim().to_ascii_lowercase();
            let searching = !query.is_empty();
            let mut filtered: Vec<Page> = Vec::new();
            if searching {
                for sec in SECTIONS.iter() {
                    for &pg in sec.items.iter() {
                        if pg.matches_query(&query) {
                            filtered.push(pg);
                        }
                    }
                }
                if Page::developer_visible() && Page::Developer.matches_query(&query) {
                    filtered.push(Page::Developer);
                }
            }
            let no_results = searching && filtered.is_empty();
            let fixed_bottom = search_rect.bottom() + 8.0;
            if no_results {
                draw_search_empty(
                    ui,
                    Pos2::new(fixed_x + FIXED_W / 2.0, search_rect.bottom() + 20.0),
                );
            }

            // Nav scroller: vertical scroll area occupying the rest of the
            // sidebar, with the version/legal footer as its last child.
            let nav_rect = Rect::from_min_max(
                Pos2::new(sidebar.left() + 12.0, fixed_bottom),
                Pos2::new(sidebar.left() + 12.0 + NAV_W, sidebar.bottom()),
            );
            let mut more_anchor: Option<Rect> = None;
            let mut nav_offset = 0.0_f32;
            if nav_rect.height() > 1.0 {
                ui.scope_builder(egui::UiBuilder::new().max_rect(nav_rect), |ui| {
                    ui.set_clip_rect(nav_rect);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let out = egui::ScrollArea::vertical()
                        .id_salt("settings-nav-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(nav_rect.width());
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            ui.add_space(12.0); // navScroller padding-top

                            if searching {
                                if !no_results {
                                    for (i, &pg) in filtered.iter().enumerate() {
                                        if nav_row_ui(
                                            app,
                                            ui,
                                            &mut state,
                                            page,
                                            NavKind::Page(pg),
                                        ) {
                                            // handled inside nav_row_ui
                                        }
                                        if i + 1 < filtered.len() {
                                            ui.add_space(4.0);
                                        }
                                    }
                                    ui.add_space(24.0);
                                }
                            } else {
                                let mut sections: Vec<(Option<&'static str>, Vec<NavKind>)> =
                                    SECTIONS
                                        .iter()
                                        .map(|s| {
                                            (
                                                s.title,
                                                s.items.iter().map(|&p| NavKind::Page(p)).collect(),
                                            )
                                        })
                                        .collect();
                                let mut other: Vec<NavKind> = Vec::new();
                                if Page::developer_visible() {
                                    other.push(NavKind::Page(Page::Developer));
                                }
                                other.push(NavKind::LogOut);
                                sections.push((None, other));

                                let last_section = sections.len() - 1;
                                for (si, (title, items)) in sections.iter().enumerate() {
                                    if let Some(title) = title {
                                        // sectionLabel + label margin 8 / 8 / 4
                                        ui.add_space(8.0);
                                        let (lrect, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 18.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().text(
                                            Pos2::new(
                                                lrect.left() + 4.0 + 8.0,
                                                lrect.center().y,
                                            ),
                                            Align2::LEFT_CENTER,
                                            *title,
                                            FontId::proportional(14.0),
                                            TEXT_MUTED(),
                                        );
                                        ui.add_space(4.0);
                                    }
                                    for (ii, entry) in items.iter().enumerate() {
                                        nav_row_ui(
                                            app,
                                            ui,
                                            &mut state,
                                            page,
                                            *entry,
                                        );
                                        if ii + 1 < items.len() {
                                            ui.add_space(4.0);
                                        }
                                    }
                                    // section padding-bottom (space-xs = 8px)
                                    ui.add_space(8.0);
                                    if si < last_section {
                                        // 1px border-subtle + navScroller gap 24
                                        let (brect, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 1.0),
                                            Sense::hover(),
                                        );
                                        let bx = brect.left() + 4.0;
                                        ui.painter().rect_filled(
                                            Rect::from_min_max(
                                                Pos2::new(bx, brect.top()),
                                                Pos2::new(bx + NAV_ROW_W, brect.bottom()),
                                            ),
                                            0.0,
                                            BORDER_SUBTLE(),
                                        );
                                        ui.add_space(24.0);
                                    } else {
                                        ui.add_space(24.0);
                                    }
                                }
                            }

                            // Footer (version block + legal links). Hidden while
                            // a search query is active so results get the space.
                            if !searching {
                                more_anchor =
                                    draw_sidebar_footer(app, ui, &mut state);
                            }
                            ui.add_space(16.0); // navScroller padding-bottom
                        });
                    nav_offset = out.state.offset.y;
                });
            }
            state.more_anchor = more_anchor;

            // Gradient under the fixed content only while the nav is scrolled
            // (fixedContent.withShadow:after — 40px, base-lower -> transparent).
            if nav_offset > 12.0 {
                let grad = Rect::from_min_size(
                    Pos2::new(sidebar.left() + 12.0, fixed_bottom),
                    Vec2::new(FIXED_W + 4.0, 40.0),
                );
                vertical_gradient(
                    ui.painter(),
                    grad,
                    SIDEBAR_BG(),
                    Color32::from_rgba_premultiplied(0, 0, 0, 0),
                );
            }

            // ── Content column ──────────────────────────────────────────────
            let content = Rect::from_min_max(Pos2::new(sidebar.right(), popup.top()), popup.max);
            let corner = if compact { 0u8 } else { 12u8 };
            p.rect_filled(
                content,
                egui::CornerRadius {
                    nw: 0,
                    ne: corner,
                    sw: 0,
                    se: corner,
                },
                CONTENT_BG(),
            );
            if !compact {
                p.rect_stroke(
                    popup,
                    12.0,
                    egui::Stroke::new(1.0_f32, BORDER_SUBTLE()),
                    eframe::epaint::StrokeKind::Inside,
                );
            }
            let header = Rect::from_min_size(content.min, Vec2::new(content.width(), HEADER_H));
            ui.painter().rect_filled(
                Rect::from_min_max(
                    Pos2::new(header.left(), header.bottom() - 1.0),
                    Pos2::new(header.right(), header.bottom()),
                ),
                0.0,
                BORDER_MUTED(),
            );

            let nested_title = state.subpage.map(|s| s.title());
            let has_back = nested_title.is_some();
            let mut hx = header.left() + if has_back { 8.0 } else { 16.0 };
            if has_back {
                let back_rect = Rect::from_center_size(
                    Pos2::new(header.left() + 8.0 + 16.0, header.center().y),
                    Vec2::splat(32.0),
                );
                let back = ui
                    .interact(back_rect, Id::new("settings-back"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if back.hovered() {
                    theme::round_rect(ui.painter(), back_rect, 8.0, MOD_MUTED());
                }
                draw(
                    ui.painter(),
                    Icon::ChevronLeft,
                    back_rect.shrink(8.0),
                    if back.hovered() { TEXT_STRONG() } else { TEXT_MUTED() },
                    1.8,
                );
                if back.clicked() {
                    state.subpage = None;
                }
                hx += 32.0 + 4.0;
            }

            // Breadcrumbs: intermediate crumbs are clickable body-md/normal
            // text (#c5c6ca -> #ffffff on hover) followed by an 8px-gapped "/";
            // the last crumb is non-shrinking body-md/medium text-default.
            let mut crumbs: Vec<&'static str> = vec![page.label()];
            if let Some(sub) = nested_title {
                crumbs.push(sub);
            }
            let crumb_font = FontId::proportional(16.0);
            let close_left = header.right() - 8.0 - 32.0 - 8.0;
            for (i, crumb) in crumbs.iter().enumerate() {
                let last = i + 1 == crumbs.len();
                if hx > close_left - 24.0 {
                    break;
                }
                let max_w = if last {
                    (close_left - hx).max(20.0)
                } else {
                    ((close_left - hx) * 0.5).clamp(40.0, 260.0)
                };
                let shown = theme::fit_text(ui.painter(), crumb, &crumb_font, max_w);
                let tw = theme::measure(ui.painter(), &shown, crumb_font.clone()).x;
                if last {
                    ui.painter().text(
                        Pos2::new(hx, header.center().y),
                        Align2::LEFT_CENTER,
                        shown,
                        crumb_font.clone(),
                        TEXT_DEFAULT(),
                    );
                } else {
                    let slash_w = theme::measure(
                        ui.painter(),
                        "/",
                        crumb_font.clone(),
                    )
                    .x
                    .max(4.0);
                    let hit = Rect::from_min_max(
                        Pos2::new(hx, header.top()),
                        Pos2::new(
                            hx + tw + 8.0 + slash_w + 8.0,
                            header.bottom() - 1.0,
                        ),
                    );
                    let crumb_resp = ui
                        .interact(hit, Id::new(("settings-crumb", i)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let color = if crumb_resp.hovered() {
                        TEXT_STRONG()
                    } else {
                        TEXT_SUBTLE()
                    };
                    ui.painter().text(
                        Pos2::new(hx, header.center().y),
                        Align2::LEFT_CENTER,
                        &shown,
                        crumb_font.clone(),
                        color,
                    );
                    ui.painter().text(
                        Pos2::new(hx + tw + 8.0, header.center().y),
                        Align2::LEFT_CENTER,
                        "/",
                        crumb_font.clone(),
                        TEXT_SUBTLE(),
                    );
                    if crumb_resp.clicked() {
                        // Ancestors of the Account subpages are the Account page.
                        state.subpage = None;
                    }
                    hx += tw + 8.0 + slash_w + 8.0;
                }
            }

            // Close (X) icon-only button: 32px, 8px from the right edge.
            let close_r = Rect::from_center_size(
                Pos2::new(header.right() - 8.0 - 16.0, header.center().y),
                Vec2::splat(32.0),
            );
            let close_resp = ui
                .interact(close_r, Id::new("settings-close"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if close_resp.hovered() {
                theme::round_rect(ui.painter(), close_r, 8.0, MOD_MUTED());
            }
            draw(
                ui.painter(),
                Icon::Close,
                close_r.shrink(8.0),
                if close_resp.hovered() {
                    TEXT_STRONG()
                } else {
                    TEXT_MUTED()
                },
                1.8,
            );
            if close_resp.clicked() {
                close = true;
            }

            // ── Panel body ──────────────────────────────────────────────────
            let body = Rect::from_min_max(
                Pos2::new(content.left(), header.bottom()),
                content.max,
            );
            let top_gap = if screen.width() <= 1080.0 { 80.0 } else { 64.0 };
            let scroll_key = match state.subpage {
                Some(sub) => format!("Account/{}", sub.title()),
                None => page.label().to_string(),
            };
            let mut page_action = PageAction::None;
            panel_scroller(ui, body, &scroll_key, top_gap, |ui, width| {
                match state.subpage {
                    Some(Subpage::Mfa) => mfa_panel(app, ui, width),
                    Some(Subpage::Devices) => devices_panel(app, ui, width, &mut state),
                    Some(Subpage::Standing) => standing_panel(app, ui, width, &mut state),
                    None => page_action = page_panel(app, ui, width, page, &mut state),
                }
            });
            match page_action {
                PageAction::None => {}
                PageAction::OpenSubpage(sub) => state.subpage = Some(sub),
            }

            // ── Log Out confirmation dialog ─────────────────────────────────
            if state.logout_confirm && !state.modal.kind.is_open() {
                match logout_dialog(ui, screen) {
                    DialogAction::None => {}
                    DialogAction::Cancel => state.logout_confirm = false,
                    DialogAction::Confirm => {
                        state.logout_confirm = false;
                        logged_out = true;
                    }
                }
            }

            // ── Account edit / confirmation modals ──────────────────────────
            if state.modal.kind.is_open() {
                account_modal(ui, screen, app, &mut state);
            }
        });

    if logged_out {
        store_state(ctx, &SettingsState::default());
        app.logout();
        return;
    }
    if close {
        app.store.settings_open = false;
        app.store.popout = None;
        state = SettingsState::default();
    }
    store_state(ctx, &state);
    if !close && state.more_open {
        let debug_more = std::env::var("AETHER_DEBUG_UI")
            .map(|v| v.split(',').any(|f| f == "more"))
            .unwrap_or(false);
        let anchor = if debug_more {
            // Keep the popout visible at the bottom of the sidebar for review
            // screenshots even when the nav scroller is at the top.
            let scr = overlay_screen(ctx);
            Some(Rect::from_min_size(
                Pos2::new(scr.left() + 108.0, scr.bottom() - 40.0),
                Vec2::new(24.0, 16.0),
            ))
        } else {
            state.more_anchor
        };
        if let Some(anchor) = anchor {
            draw_more_popout(ctx, app, &mut state, anchor);
            store_state(ctx, &state);
        }
    }
}

/// Fetch Account Standing once (live mode) when the Account page or the
/// standing subpage needs it.
fn ensure_standing(app: &mut AetherApp) {
    if app.store.demo {
        return;
    }
    if app.store.account_standing.is_none()
        && !app.store.account_standing_loading
        && app.store.account_standing_error.is_none()
    {
        app.store.account_standing_loading = true;
        app.command(Command::LoadAccountStanding);
    }
}

/// Fetch the logged-in device list once (live mode).
fn ensure_sessions(app: &mut AetherApp) {
    if app.store.demo {
        return;
    }
    if app.store.sessions.is_none()
        && !app.store.sessions_loading
        && app.store.sessions_error.is_none()
    {
        app.store.sessions_loading = true;
        app.command(Command::LoadSessions);
    }
}

fn navigate(app: &mut AetherApp, state: &mut SettingsState, page: Page) {
    app.store.settings_tab = page.label().to_string();
    state.page_seen = page;
    state.subpage = None;
    state.reveal_email = false;
    state.more_open = false;
    state.search.clear();
}

#[derive(Clone, Copy)]
enum NavKind {
    Page(Page),
    LogOut,
}

/// One sidebar nav row inside the scroller. Returns true when it was clicked.
fn nav_row_ui(
    app: &mut AetherApp,
    ui: &mut Ui,
    state: &mut SettingsState,
    current: Page,
    kind: NavKind,
) -> bool {
    let (row, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), NAV_ITEM_H),
        Sense::hover(),
    );
    let inner = Rect::from_min_size(
        Pos2::new(row.left() + 4.0, row.top()),
        Vec2::new(NAV_ROW_W, NAV_ITEM_H),
    );
    let (id, label, icon, active, destructive) = match kind {
        NavKind::Page(pg) => (
            Id::new(("settings-nav", pg.label())),
            pg.label(),
            pg.icon(),
            pg == current && state.subpage.is_none(),
            false,
        ),
        NavKind::LogOut => (
            Id::new("settings-nav-logout"),
            "Log Out",
            Icon::Logout,
            false,
            true,
        ),
    };
    let resp = ui
        .interact(inner, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    paint_nav_item(
        app,
        ui,
        inner,
        label,
        icon,
        active,
        destructive,
        resp.hovered(),
        false,
    );
    if resp.clicked() {
        match kind {
            NavKind::Page(pg) => navigate(app, state, pg),
            NavKind::LogOut => state.logout_confirm = true,
        }
        return true;
    }
    false
}


#[allow(clippy::too_many_arguments)]
fn paint_nav_item(
    app: &AetherApp,
    ui: &Ui,
    rect: Rect,
    label: &str,
    icon: Icon,
    active: bool,
    destructive: bool,
    hovered: bool,
    profile_avatar: bool,
) {
    let p = ui.painter();
    // Official `.item_xyJHva`: hover on a non-active row has no transition;
    // the active row uses `background-color .3s ease`.
    let target = if active {
        MOD_NORMAL()
    } else if hovered {
        if destructive {
            CRITICAL_HOVER()
        } else {
            MOD_MUTED()
        }
    } else {
        Color32::TRANSPARENT
    };
    let bg = if active {
        theme::animate_color(
            ui.ctx(),
            Id::new(("settings-nav-bg", label)),
            target,
            300.0,
            theme::Easing::Ease,
        )
    } else {
        target
    };
    if bg.a() > 0 {
        theme::round_rect(p, rect, 8.0, bg);
    }
    let fg = if destructive {
        TEXT_DESTRUCTIVE()
    } else if active || hovered {
        TEXT_STRONG()
    } else {
        TEXT_MUTED()
    };
    let icon_c = Pos2::new(rect.left() + 8.0 + 10.0, rect.center().y);
    let icon_r = Rect::from_center_size(icon_c, Vec2::splat(20.0));
    if profile_avatar {
        if let Some(me) = app.store.me.as_ref() {
            avatar(p, icon_r, &app.textures, me, None, SIDEBAR_BG());
        } else {
            draw(p, Icon::User, icon_r, fg, 1.7);
        }
    } else {
        draw(p, icon, icon_r, fg, 1.7);
    }
    p.text(
        Pos2::new(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(16.0),
        fg,
    );
}

/// Settings search field: 40px tall, radius 8, black 8% fill, 1px 20% neutral
/// border (blurple 2px outline when focused), leading search glyph, clear
/// button while non-empty, placeholder `Search Settings Actions`.
fn draw_search_input(ui: &mut Ui, rect: Rect, query: &mut String) -> egui::Response {
    let id = Id::new("settings-search");
    let focused = ui.memory(|m| m.has_focus(id));
    let p = ui.painter();
    theme::round_rect(p, rect, 8.0, INPUT_BG());
    if focused {
        p.rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(2.0_f32, BLURPLE),
            eframe::epaint::StrokeKind::Inside,
        );
    } else {
        p.rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(1.0_f32, INPUT_BORDER()),
            eframe::epaint::StrokeKind::Inside,
        );
    }
    draw(
        p,
        Icon::Search,
        Rect::from_center_size(
            Pos2::new(rect.left() + 4.0 + 15.0, rect.center().y),
            Vec2::splat(16.0),
        ),
        TEXT_MUTED(),
        1.6,
    );

    let has_clear = !query.is_empty();
    let text_left = rect.left() + 34.0;
    let text_right = rect.right() - if has_clear { 34.0 } else { 10.0 };
    let text_rect = Rect::from_min_max(
        Pos2::new(text_left, rect.top() + 8.0),
        Pos2::new(
            text_right.max(text_left + 12.0),
            rect.bottom() - 8.0,
        ),
    );
    let resp = ui.put(
        text_rect,
        egui::TextEdit::singleline(query)
            .id(id)
            .frame(false)
            .margin(Vec2::new(0.0, 2.0))
            .font(FontId::proportional(14.0))
            .text_color(TEXT_DEFAULT())
            .hint_text(egui::RichText::new("Search Settings Actions").color(TEXT_MUTED()))
            .desired_width(text_rect.width()),
    );

    if has_clear {
        let clear_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 4.0 - 15.0, rect.center().y),
            Vec2::splat(30.0),
        );
        let clear = ui
            .interact(clear_rect, Id::new("settings-search-clear"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        draw(
            ui.painter(),
            Icon::Close,
            Rect::from_center_size(clear_rect.center(), Vec2::splat(14.0)),
            if clear.hovered() {
                TEXT_STRONG()
            } else {
                TEXT_MUTED()
            },
            1.6,
        );
        if clear.clicked() {
            query.clear();
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
    resp
}

/// Empty search state (`tt`): bold `No search results found` + subtle
/// `We tried, but came up empty.` centered under the search field.
fn draw_search_empty(ui: &mut Ui, center_top: Pos2) {
    ui.painter().text(
        Pos2::new(center_top.x, center_top.y),
        Align2::CENTER_TOP,
        "No search results found",
        FontId::proportional(14.0),
        TEXT_STRONG(),
    );
    ui.painter().text(
        Pos2::new(center_top.x, center_top.y + 20.0),
        Align2::CENTER_TOP,
        "We tried, but came up empty.",
        FontId::proportional(14.0),
        TEXT_SUBTLE(),
    );
}

/// Version lines shown in the footer (`eJ`): web build line, host line,
/// build override line and OS line, all `footnote/normal` 10px text-muted.
fn version_lines() -> [String; 4] {
    let os_line = match std::env::consts::OS {
        "windows" => "Windows 11 (10.0.26100)",
        "macos" => "macOS 15.0 (24A335)",
        "linux" => "Linux (6.8.0)",
        _ => "Unknown OS",
    };
    [
        "stable 698700 (9e6c9dd)".to_string(),
        "Host 0.1.0 win32 (aether)".to_string(),
        "Build Override: N/A".to_string(),
        os_line.to_string(),
    ]
}

/// Sidebar footer inside the nav scroller: clickable version block
/// (`Click to copy version`) + `Privacy Policy • Terms of Service • More`.
/// Returns the More link rect so the popout can anchor to it.
fn draw_sidebar_footer(
    app: &mut AetherApp,
    ui: &mut Ui,
    state: &mut SettingsState,
) -> Option<Rect> {
    let lines = version_lines();
    let line_h = 12.0;
    let block_h = lines.len() as f32 * line_h;
    let gap = 6.0;
    let links_h = 16.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), block_h + gap + links_h),
        Sense::hover(),
    );
    let x = rect.left() + 4.0;
    let w = NAV_ROW_W;

    let font = FontId::proportional(10.0);
    let version_rect = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, block_h));
    let version_resp = ui
        .interact(version_rect, Id::new("settings-version"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    for (i, line) in lines.iter().enumerate() {
        ui.painter().text(
            Pos2::new(x, rect.top() + i as f32 * line_h),
            Align2::LEFT_TOP,
            line,
            font.clone(),
            TEXT_MUTED(),
        );
    }
    let copied = version_resp.clicked();
    let _ = version_resp.on_hover_text("Click to copy version");
    if copied {
        let copy = lines.join(" ");
        ui.ctx().copy_text(copy);
        app.store
            .push_toast(ToastKind::Info, "Version copied to clipboard");
    }

    // Legal links row (footer anchor color = currentColor / text-muted).
    let link_y = rect.top() + block_h + gap + links_h / 2.0;
    let labels = ["Privacy Policy", "Terms of Service", "More"];
    let mut lx = x;
    let mut more_rect = None;
    for (i, label) in labels.iter().enumerate() {
        let tw = theme::measure(ui.painter(), label, font.clone()).x;
        let hit = Rect::from_min_max(
            Pos2::new(lx, link_y - 8.0),
            Pos2::new(lx + tw, link_y + 8.0),
        );
        let resp = ui
            .interact(hit, Id::new(("settings-footer-link", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let is_more_open = i == 2 && state.more_open;
        ui.painter().text(
            Pos2::new(lx, link_y),
            Align2::LEFT_CENTER,
            *label,
            font.clone(),
            if resp.hovered() || is_more_open {
                TEXT_SUBTLE()
            } else {
                TEXT_MUTED()
            },
        );
        if resp.clicked() {
            match i {
                0 => {
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab("https://discord.com/privacy"));
                }
                1 => {
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab("https://discord.com/terms"));
                }
                _ => state.more_open = !state.more_open,
            }
        }
        if i == 2 {
            more_rect = Some(hit);
        }
        lx += tw;
        if i < 2 {
            lx += 5.0;
            ui.painter().text(
                Pos2::new(lx, link_y),
                Align2::LEFT_CENTER,
                "•",
                font.clone(),
                TEXT_MUTED(),
            );
            lx += theme::measure(ui.painter(), "•", font.clone()).x + 5.0;
        }
    }
    more_rect
}

/// Footer "More" popout (navId `settings-footer-more-menu`): What's New,
/// Acknowledgements, Support. Anchored above the More link.
fn draw_more_popout(
    ctx: &egui::Context,
    app: &mut AetherApp,
    state: &mut SettingsState,
    anchor: Rect,
) {
    let width = 184.0;
    let item_h = 32.0;
    let pad = 4.0;
    let items = ["What's New", "Acknowledgements", "Support"];
    let height = pad * 2.0 + items.len() as f32 * item_h;
    let x = (anchor.center().x - width / 2.0).clamp(8.0, (ctx.screen_rect().right() - width - 8.0).max(8.0));
    let pos = Pos2::new(x, anchor.top() - height - 4.0);
    let mut chosen: Option<usize> = None;
    let mut menu_rect = Rect::from_min_size(pos, Vec2::new(width, height));
    egui::Area::new(Id::new("settings-more-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
            menu_rect = rect;
            ui.painter().rect_filled(
                rect.translate(Vec2::new(0.0, 2.0)).expand(1.0),
                10.0,
                Color32::from_rgba_premultiplied(0, 0, 0, 40),
            );
            theme::round_rect(ui.painter(), rect, 8.0, PANEL_BG());
            ui.painter().rect_stroke(
                rect,
                8.0,
                egui::Stroke::new(1.0_f32, BORDER_SUBTLE()),
                eframe::epaint::StrokeKind::Inside,
            );
            for (i, label) in items.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(rect.left() + pad, rect.top() + pad + i as f32 * item_h),
                    Vec2::new(width - pad * 2.0, item_h),
                );
                let resp = ui
                    .interact(r, Id::new(("settings-more-item", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.hovered() {
                    theme::round_rect(ui.painter(), r, 4.0, MOD_MUTED());
                }
                ui.painter().text(
                    Pos2::new(r.left() + 8.0, r.center().y),
                    Align2::LEFT_CENTER,
                    *label,
                    FontId::proportional(14.0),
                    TEXT_DEFAULT(),
                );
                if resp.clicked() {
                    chosen = Some(i);
                }
            }
        });
    if let Some(i) = chosen {
        state.more_open = false;
        match i {
            0 => app.store.push_toast(
                ToastKind::Info,
                "What's New — Aether is up to date (web build 698700).",
            ),
            1 => {
                ctx.open_url(egui::OpenUrl::new_tab("https://discord.com/acknowledgements"));
            }
            _ => {
                ctx.open_url(egui::OpenUrl::new_tab("https://support.discord.com"));
            }
        }
    } else if ctx.input(|i| i.pointer.any_click()) {
        let pos = ctx.input(|i| i.pointer.interact_pos());
        let inside = pos.is_some_and(|p| menu_rect.contains(p));
        let on_anchor = pos.is_some_and(|p| anchor.expand(6.0).contains(p));
        if !inside && !on_anchor {
            state.more_open = false;
        }
    }
}

fn vertical_gradient(p: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    p.add(egui::Shape::mesh(mesh));
}

// ── Panel primitives (official row / button / category geometry) ───────────

#[derive(Clone, Copy, Debug)]
enum ButtonKind {
    /// Filled neutral secondary (`lookFilled colorPrimary`): 12% overlay,
    /// 16% hover, 20% active, 4% border, white label.
    Secondary,
    /// Filled brand (`lookFilled colorBrand`): blurple-50 / 60 / 65.
    Brand,
    /// Filled critical (`lookFilled colorRed` / `critical-primary`).
    CriticalPrimary,
    /// Outlined critical (`lookOutlined colorRed` / `critical-secondary`):
    /// neutral secondary fill with red-new-18 label.
    CriticalSecondary,
    /// Link-style text button (`lookLink colorLink`): blue-new-27 label.
    Link,
}

impl ButtonKind {
    fn is_link(self) -> bool {
        matches!(self, ButtonKind::Link)
    }
}

#[derive(Clone, Copy)]
enum TrailItem<'a> {
    /// Decoration text: body-md/medium 16px, text-subtle.
    Text(&'a str),
    /// Decoration text with explicit color (e.g. positive green status).
    TextColored(&'a str, Color32),
    /// Filled / outlined button: (label, kind, action id).
    Button(&'a str, ButtonKind, &'a str),
    /// 32px icon-only tertiary button (e.g. the session row Options `...`).
    IconButton(Icon, &'a str),
    /// 32px icon-only button that draws the given glyph (e.g. the per-device
    /// log-out X button).
    ActionIcon(Icon, &'a str),
}

#[derive(Clone, Copy, Default)]
struct RowOut<'a> {
    row_clicked: bool,
    action: Option<&'a str>,
}

impl<'a> RowOut<'a> {
    fn action(self) -> Option<&'a str> {
        self.action
    }
    fn clicked(self) -> bool {
        self.row_clicked
    }
}

#[derive(Clone, Copy)]
enum RowLeading {
    None,
    Icon(Icon),
}

fn button_w(p: &egui::Painter, label: &str) -> f32 {
    let tw = theme::measure(p, label, FontId::proportional(14.0)).x;
    // sizeSmall: min-width 60, padding 3px 11px + 1px border.
    (tw + 24.0).ceil().max(60.0)
}

fn draw_button(
    ctx: &egui::Context,
    p: &egui::Painter,
    rect: Rect,
    label: &str,
    kind: ButtonKind,
    hovered: bool,
    pressed: bool,
) {
    let btn_id = Id::new(("settings-draw-btn", label, rect.min.x.to_bits(), rect.min.y.to_bits()));
    if kind.is_link() {
        let color = theme::animate_color(
            ctx,
            btn_id.with("link-color"),
            if hovered { TEXT_STRONG() } else { TEXT_LINK() },
            150.0,
            theme::Easing::EaseOut,
        );
        let font = FontId::proportional(14.0);
        let tw = theme::measure(p, label, font.clone()).x;
        let x = rect.center().x - tw / 2.0;
        p.text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
        let u = theme::animate_f32(
            ctx,
            btn_id.with("link-underline"),
            if hovered { 1.0 } else { 0.0 },
            150.0,
            theme::Easing::EaseOut,
        );
        if u > 0.01 {
            let line_c = Color32::from_rgba_unmultiplied(
                color.r(),
                color.g(),
                color.b(),
                (255.0 * u).round() as u8,
            );
            p.line_segment(
                [
                    Pos2::new(x, rect.center().y + 8.0),
                    Pos2::new(x + tw * u, rect.center().y + 8.0),
                ],
                egui::Stroke::new(1.0_f32, line_c),
            );
        }
        return;
    }
    let (fill_target, border, text_color) = match kind {
        ButtonKind::Secondary => (
            if pressed {
                mod_alpha(51)
            } else if hovered {
                mod_alpha(41)
            } else {
                mod_alpha(31)
            },
            BORDER_MUTED(),
            TEXT_STRONG(),
        ),
        ButtonKind::Brand => (
            if pressed {
                BLURPLE_ACTIVE
            } else if hovered {
                BLURPLE_HOVER
            } else {
                BLURPLE
            },
            mod_alpha(20),
            TEXT_STRONG(),
        ),
        ButtonKind::CriticalPrimary => (
            if pressed {
                RED_ACTIVE
            } else if hovered {
                RED_HOVER
            } else {
                RED
            },
            mod_alpha(20),
            TEXT_STRONG(),
        ),
        ButtonKind::CriticalSecondary => (
            if pressed {
                mod_alpha(51)
            } else if hovered {
                mod_alpha(41)
            } else {
                mod_alpha(31)
            },
            BORDER_MUTED(),
            TEXT_DESTRUCTIVE(),
        ),
        ButtonKind::Link => unreachable!(),
    };
    // Official `.button_F7qvhY:hover` transitions background/color/border
    // with .15s ease-out.
    let fill = theme::animate_color(
        ctx,
        btn_id.with("fill"),
        fill_target,
        150.0,
        theme::Easing::EaseOut,
    );
    theme::round_rect(p, rect, 8.0, fill);
    p.rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0_f32, border),
        eframe::epaint::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        text_color,
    );
}

/// Official `baseControlItem` row: radius 16, min-height 48, padding 12px,
/// margin-inline -12px, 12px gap between leading/content/trailing, title row
/// heading-sm/medium 16px text-strong, description body-sm/normal 14px
/// text-subtle, trailing flex row gap 16px.
fn setting_row<'a>(
    ui: &mut Ui,
    width: f32,
    title: &str,
    desc: Option<&str>,
    leading: RowLeading,
    trailing: &[TrailItem<'a>],
    clickable: bool,
) -> RowOut<'a> {
    let p = ui.painter().clone();
    let row_x = ui.cursor().left() - 12.0;
    let row_w = width + 24.0;

    // Measure trailing items.
    let mut trailing_w = 0.0_f32;
    for (i, item) in trailing.iter().enumerate() {
        let iw = match item {
            TrailItem::Text(t) | TrailItem::TextColored(t, _) => {
                theme::measure(&p, t, FontId::proportional(16.0)).x
            }
            TrailItem::Button(label, kind, _) => {
                if kind.is_link() {
                    theme::measure(&p, label, FontId::proportional(14.0)).x + 24.0
                } else {
                    button_w(&p, label)
                }
            }
            TrailItem::IconButton(_, _) | TrailItem::ActionIcon(_, _) => 32.0,
        };
        trailing_w += iw;
        if i + 1 < trailing.len() {
            trailing_w += 16.0;
        }
    }
    let leading_w = match leading {
        RowLeading::None => 0.0,
        RowLeading::Icon(_) => 36.0 + 12.0,
    };
    let content_w = (row_w - 24.0 - leading_w - trailing_w - 12.0).max(80.0);

    let title_font = FontId::proportional(16.0);
    let title_text = theme::fit_text(&p, title, &title_font, content_w);
    let title_h = 22.0_f32;
    let desc_galley = desc.map(|d| {
        p.layout(
            d.to_string(),
            FontId::proportional(14.0),
            TEXT_SUBTLE(),
            content_w,
        )
    });
    let desc_h = desc_galley
        .as_ref()
        .map(|g| 4.0 + g.size().y)
        .unwrap_or(0.0);
    let content_h = title_h + desc_h;
    let row_h = (content_h + 24.0).max(48.0);

    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(width, row_h),
        Sense::hover(),
    );
    let hit_rect = Rect::from_min_size(Pos2::new(row_x, rect.top()), Vec2::new(row_w, row_h));
    let mut out = RowOut::default();

    // Trailing interactions first (so they sit above the row hit area).
    let mut tx = hit_rect.right() - 12.0 - trailing_w;
    let mut action: Option<&'a str> = None;
    let cy = hit_rect.center().y;
    for item in trailing {
        let iw = match item {
            TrailItem::Text(t) | TrailItem::TextColored(t, _) => {
                theme::measure(&p, t, FontId::proportional(16.0)).x
            }
            TrailItem::Button(label, kind, _) => {
                if kind.is_link() {
                    theme::measure(&p, label, FontId::proportional(14.0)).x + 24.0
                } else {
                    button_w(&p, label)
                }
            }
            TrailItem::IconButton(_, _) | TrailItem::ActionIcon(_, _) => 32.0,
        };
        match item {
            TrailItem::Text(t) => {
                p.text(
                    Pos2::new(tx, cy),
                    Align2::LEFT_CENTER,
                    *t,
                    FontId::proportional(16.0),
                    TEXT_SUBTLE(),
                );
            }
            TrailItem::TextColored(t, color) => {
                p.text(
                    Pos2::new(tx, cy),
                    Align2::LEFT_CENTER,
                    *t,
                    FontId::proportional(16.0),
                    *color,
                );
            }
            TrailItem::Button(label, kind, id) => {
                let brect = if kind.is_link() {
                    Rect::from_center_size(Pos2::new(tx + iw / 2.0, cy), Vec2::new(iw, 32.0))
                } else {
                    Rect::from_min_size(Pos2::new(tx, cy - 16.0), Vec2::new(iw, 32.0))
                };
                let resp = ui
                    .interact(brect, Id::new(("settings-btn", *id)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                draw_button(
                    ui.ctx(),
                    &p,
                    brect,
                    label,
                    *kind,
                    resp.hovered() || (resp.is_pointer_button_down_on() && resp.hovered()),
                    resp.is_pointer_button_down_on(),
                );
                if resp.clicked() {
                    action = Some(id);
                }
            }
            TrailItem::ActionIcon(icon, id) => {
                let brect =
                    Rect::from_center_size(Pos2::new(tx + iw / 2.0, cy), Vec2::new(iw, 32.0));
                let resp = ui
                    .interact(brect, Id::new(("settings-actionicon", *id)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.hovered() {
                    theme::round_rect(&p, brect, 8.0, MOD_MUTED());
                }
                draw(
                    &p,
                    *icon,
                    Rect::from_center_size(brect.center(), Vec2::splat(16.0)),
                    if resp.hovered() { TEXT_STRONG() } else { TEXT_SUBTLE() },
                    1.7,
                );
                if resp.clicked() {
                    action = Some(id);
                }
            }
            TrailItem::IconButton(icon, id) => {
                let brect =
                    Rect::from_center_size(Pos2::new(tx + iw / 2.0, cy), Vec2::new(iw, 32.0));
                let resp = ui
                    .interact(brect, Id::new(("settings-iconbtn", *id)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.hovered() {
                    theme::round_rect(&p, brect, 8.0, MOD_MUTED());
                }
                let _ = icon;
                // Horizontal ellipsis (`Options`).
                for dx in [-5.0_f32, 0.0, 5.0] {
                    p.circle_filled(
                        Pos2::new(brect.center().x + dx, brect.center().y),
                        1.7,
                        if resp.hovered() { TEXT_STRONG() } else { TEXT_SUBTLE() },
                    );
                }
                if resp.clicked() {
                    action = Some(id);
                }
            }
        }
        tx += iw + 16.0;
    }

    // Whole-row hit target (clickable rows only).
    let row_resp = if clickable {
        Some(
            ui.interact(hit_rect, Id::new(("settings-row", title)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand),
        )
    } else {
        None
    };
    let hovered = row_resp.as_ref().is_some_and(|r| r.hovered());
    if hovered {
        theme::round_rect(&p, hit_rect, 16.0, HOVER_BG());
    }

    // Leading element.
    let mut cx = hit_rect.left() + 12.0;
    if let RowLeading::Icon(icon) = leading {
        let box_r = Rect::from_center_size(Pos2::new(cx + 18.0, cy), Vec2::splat(36.0));
        theme::round_rect(&p, box_r, 18.0, MOD_MUTED());
        draw(
            &p,
            icon,
            Rect::from_center_size(box_r.center(), Vec2::splat(20.0)),
            TEXT_SUBTLE(),
            1.7,
        );
        cx += 36.0 + 12.0;
    }

    // Content column.
    let content_top = hit_rect.top() + (row_h - content_h) / 2.0;
    p.text(
        Pos2::new(cx, content_top + title_h / 2.0),
        Align2::LEFT_CENTER,
        title_text,
        title_font,
        TEXT_STRONG(),
    );
    if let Some(g) = desc_galley {
        p.galley(Pos2::new(cx, content_top + title_h + 4.0), g, TEXT_SUBTLE());
    }

    if let Some(r) = row_resp {
        if r.clicked() {
            out.row_clicked = true;
            if action.is_none() {
                action = Some("row");
            }
        }
    }
    out.action = action;
    out
}

/// Static text-only row (trailing decoration without a button and without
/// hover feedback).
fn info_row(ui: &mut Ui, width: f32, title: &str, desc: Option<&str>, trailing: &[TrailItem<'_>]) {
    let _ = setting_row(ui, width, title, desc, RowLeading::None, trailing, false);
}

/// Category title block: heading-xl/medium 24px (32px line-height) followed
/// by an optional 14px text-subtle subtitle and 20px bottom padding.
fn category(ui: &mut Ui, width: f32, title: &str, subtitle: Option<&str>) {
    let p = ui.painter().clone();
    let title_h = 32.0_f32;
    let sub_galley = subtitle.map(|s| {
        p.layout(
            s.to_string(),
            FontId::proportional(14.0),
            TEXT_SUBTLE(),
            width,
        )
    });
    let sub_h = sub_galley
        .as_ref()
        .map(|g| 4.0 + g.size().y)
        .unwrap_or(0.0);
    let total = title_h + sub_h + 20.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, total), Sense::hover());
    p.text(
        Pos2::new(rect.left(), rect.top() + title_h / 2.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(24.0),
        TEXT_STRONG(),
    );
    if let Some(g) = sub_galley {
        p.galley(Pos2::new(rect.left(), rect.top() + title_h + 4.0), g, TEXT_SUBTLE());
    }
}

/// Section divider: `margin: 40px 0`, 1px border-subtle.
fn divider(ui: &mut Ui, width: f32) {
    let p = ui.painter().clone();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 81.0), Sense::hover());
    p.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + 40.0),
            Vec2::new(width, 1.0),
        ),
        0.0,
        BORDER_SUBTLE(),
    );
}

/// Muted group heading inside a panel (e.g. `Current Device` / `Other
/// Devices` / `Authorized Apps`): heading-sm/semibold 16px text-muted with
/// 8px vertical padding.
fn group_heading(ui: &mut Ui, width: f32, text: &str) {
    let p = ui.painter().clone();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    p.text(
        Pos2::new(rect.left(), rect.top() + 8.0 + 11.0),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(16.0),
        TEXT_MUTED(),
    );
}

/// Small label above a group of controls inside a category (e.g. input
/// device names, preset pills). heading-xs/medium 14px, text-subtle.
/// Wrapped paragraph (body-sm/normal 14px) used for explanatory copy.
fn paragraph(ui: &mut Ui, width: f32, text: &str, color: Color32) {
    let p = ui.painter().clone();
    let g = p.layout(
        text.to_string(),
        FontId::proportional(14.0),
        color,
        width,
    );
    let h = g.size().y;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    p.galley(Pos2::new(rect.left(), rect.top()), g, color);
    ui.add_space(8.0);
}

// ── Switch / toggle control ─────────────────────────────────────────────────

/// Official switch geometry: 40x24 pill, 16px thumb. Off: neutral overlay
/// 12% fill; on: blurple-50, hover blurple-60, pressed blurple-65.
fn draw_switch(
    ctx: &egui::Context,
    p: &egui::Painter,
    rect: Rect,
    on: bool,
    hovered: bool,
    pressed: bool,
    id: Id,
) {
    let fill_target = if on {
        if pressed {
            BLURPLE_ACTIVE
        } else if hovered {
            BLURPLE_HOVER
        } else {
            BLURPLE
        }
    } else if hovered {
        mod_alpha(41)
    } else {
        mod_alpha(31)
    };
    let fill = theme::animate_color(
        ctx,
        id.with("switch-fill"),
        fill_target,
        150.0,
        theme::Easing::EaseOut,
    );
    theme::round_rect(p, rect, 12.0, fill);
    let r = 8.0_f32;
    let off_cx = rect.left() + 2.0 + r;
    let on_cx = rect.right() - 2.0 - r;
    let t = theme::animate_f32(
        ctx,
        id.with("switch-thumb"),
        if on { 1.0 } else { 0.0 },
        200.0,
        theme::Easing::EaseOut,
    );
    let cx = off_cx + (on_cx - off_cx) * t;
    p.circle_filled(Pos2::new(cx, rect.center().y), r, Color32::WHITE);
}

/// Official toggle row: title/description on the left, switch trailing.
/// Returns the new value when clicked.
fn toggle_row(
    ui: &mut Ui,
    width: f32,
    title: &str,
    desc: Option<&str>,
    value: &mut bool,
    disabled: bool,
) -> bool {
    let p = ui.painter().clone();
    let row_x = ui.cursor().left() - 12.0;
    let row_w = width + 24.0;
    let trailing_w = 40.0_f32;
    let content_w = (row_w - 24.0 - trailing_w - 12.0).max(80.0);
    let title_font = FontId::proportional(16.0);
    let title_text = theme::fit_text(&p, title, &title_font, content_w);
    let title_h = 22.0_f32;
    let desc_galley = desc.map(|d| {
        p.layout(
            d.to_string(),
            FontId::proportional(14.0),
            TEXT_SUBTLE(),
            content_w,
        )
    });
    let desc_h = desc_galley
        .as_ref()
        .map(|g| 4.0 + g.size().y)
        .unwrap_or(0.0);
    let content_h = title_h + desc_h;
    let row_h = (content_h + 24.0).max(48.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::hover());
    let hit = Rect::from_min_size(Pos2::new(row_x, rect.top()), Vec2::new(row_w, row_h));
    let resp = ui
        .interact(hit, Id::new(("settings-toggle", title)), Sense::click())
        .on_hover_cursor(if disabled {
            CursorIcon::Default
        } else {
            CursorIcon::PointingHand
        });
    let row_bg = theme::animate_color(
        ui.ctx(),
        resp.id.with("row-hover-bg"),
        if resp.hovered() && !disabled {
            HOVER_BG()
        } else {
            Color32::TRANSPARENT
        },
        150.0,
        theme::Easing::EaseOut,
    );
    if row_bg.a() > 0 {
        theme::round_rect(&p, hit, 16.0, row_bg);
    }
    let sw = Rect::from_center_size(
        Pos2::new(hit.right() - 12.0 - 20.0, hit.center().y),
        Vec2::new(40.0, 24.0),
    );
    draw_switch(
        ui.ctx(),
        &p,
        sw,
        *value,
        resp.hovered() && !disabled,
        resp.is_pointer_button_down_on(),
        resp.id.with("switch"),
    );
    if disabled {
        // Mute the switch for non-interactive rows.
        let base = theme::palette().background_base_low;
        theme::round_rect(
            &p,
            sw,
            12.0,
            Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 120),
        );
    }
    let content_top = hit.top() + (row_h - content_h) / 2.0;
    p.text(
        Pos2::new(hit.left() + 12.0, content_top + title_h / 2.0),
        Align2::LEFT_CENTER,
        title_text,
        title_font,
        if disabled { TEXT_MUTED() } else { TEXT_STRONG() },
    );
    if let Some(g) = desc_galley {
        p.galley(
            Pos2::new(hit.left() + 12.0, content_top + title_h + 4.0),
            g,
            TEXT_SUBTLE(),
        );
    }
    if resp.clicked() && !disabled {
        *value = !*value;
        return true;
    }
    false
}

/// Slider row (input / output volume): label on the left, 0–100 slider with
/// 16px thumb and trailing integer percentage.
fn slider_row(ui: &mut Ui, width: f32, title: &str, value: &mut f32) {
    let p = ui.painter().clone();
    let row_x = ui.cursor().left() - 12.0;
    let row_w = width + 24.0;
    let row_h = 64.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::hover());
    let hit = Rect::from_min_size(Pos2::new(row_x, rect.top()), Vec2::new(row_w, row_h));
    // Right half holds the slider track; left half holds the label.
    let label_x = hit.left() + 12.0;
    p.text(
        Pos2::new(label_x, hit.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(16.0),
        TEXT_STRONG(),
    );
    let pct_text = format!("{}%", value.round() as i32);
    let pct_font = FontId::proportional(14.0);
    let pct_w = theme::measure(&p, &pct_text, pct_font.clone()).x;
    let pct_x = hit.right() - 12.0 - pct_w;
    p.text(
        Pos2::new(pct_x, hit.center().y),
        Align2::LEFT_CENTER,
        &pct_text,
        pct_font,
        TEXT_SUBTLE(),
    );
    let track_left = hit.left() + row_w * 0.5 + 16.0;
    let track_right = pct_x - 16.0 - 8.0;
    let track = Rect::from_min_max(
        Pos2::new(track_left, hit.center().y - 2.0),
        Pos2::new(track_right.max(track_left + 20.0), hit.center().y + 2.0),
    );
    let resp = ui
        .interact(
            Rect::from_min_max(
                Pos2::new(track_left, hit.top() + 12.0),
                Pos2::new(track.right(), hit.bottom() - 12.0),
            ),
            Id::new(("settings-slider", title)),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let t = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
            *value = (t * 100.0).round();
        }
    }
    theme::round_rect(&p, track, 2.0, mod_alpha(51));
    let frac = (*value / 100.0).clamp(0.0, 1.0);
    let filled_w = track.width() * frac;
    if filled_w > 1.0 {
        theme::round_rect(
            &p,
            Rect::from_min_size(track.min, Vec2::new(filled_w, track.height())),
            2.0,
            BLURPLE,
        );
    }
    let thumb_x = track.left() + filled_w;
    let thumb_hover = resp.hovered() || resp.dragged();
    p.circle_filled(
        Pos2::new(thumb_x, hit.center().y),
        if thumb_hover { 9.0 } else { 8.0 },
        Color32::WHITE,
    );
}

// ── Panel scroller ──────────────────────────────────────────────────────────

/// Scroll area for the content column: centers a panel of max-width 696px
/// with 16px inline padding, 64px top/bottom margin (80px at <=1080px
/// viewport width), and invokes `add` with a child Ui whose width is the
/// panel's inner content width.
fn panel_scroller(
    ui: &mut Ui,
    body: Rect,
    key: &str,
    top_gap: f32,
    add: impl FnOnce(&mut Ui, f32),
) {
    let avail = body.width();
    let panel_w = (avail - 32.0).clamp(300.0_f32.min((avail - 8.0).max(120.0)), PANEL_MAX_W);
    let inner_w = (panel_w - 32.0).max(80.0);
    let panel_left = body.left() + (avail - panel_w) / 2.0;
    ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
        ui.set_clip_rect(body);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        egui::ScrollArea::vertical()
            .id_salt(key)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(avail);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.add_space(top_gap);
                let start = ui.cursor().min;
                let inner_rect = Rect::from_min_size(
                    Pos2::new(panel_left + 16.0, start.y),
                    Vec2::new(inner_w, 1.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.set_width(inner_w);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    add(ui, inner_w);
                    ui.add_space(top_gap);
                    // Reserve one extra pixel so the final row is never clipped.
                    ui.add_space(1.0);
                });
            });
    });
}

// ── Panel dispatch ──────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PageAction {
    None,
    OpenSubpage(Subpage),
}

fn page_panel(
    app: &mut AetherApp,
    ui: &mut Ui,
    width: f32,
    page: Page,
    state: &mut SettingsState,
) -> PageAction {
    match page {
        Page::Account => return account_panel(app, ui, width, state),
        Page::DataPrivacy => data_privacy_panel(app, ui, width, state),
        Page::Appearance => appearance_panel(app, ui, width),
        Page::VoiceVideo => voice_video_panel(app, ui, width),
        Page::Notifications => notifications_panel(app, ui, width),
        Page::MessagingPermissions => messaging_permissions_panel(app, ui, width),
        Page::Nitro => nitro_panel(app, ui, width),
        Page::ServerBoost => server_boost_panel(app, ui, width),
        Page::Subscriptions => subscriptions_panel(app, ui, width),
        Page::GiftInventory => gift_inventory_panel(app, ui, width),
        Page::Billing => billing_panel(app, ui, width),
        Page::Accessibility => accessibility_panel(app, ui, width),
        Page::PartyMode => party_mode_panel(app, ui, width),
        Page::System => system_panel(app, ui, width),
        Page::LanguageTime => language_time_panel(app, ui, width),
        Page::RegisteredGames => registered_games_panel(app, ui, width),
        Page::ActivityPrivacy => activity_privacy_panel(app, ui, width),
        Page::Clips => clips_panel(app, ui, width),
        Page::GameOverlay => game_overlay_panel(app, ui, width),
        Page::ConnectedApps => connected_apps_panel(app, ui, width),
        Page::Developer => developer_panel(app, ui, width),
    }
    PageAction::None
}

fn info_toast(app: &mut AetherApp, text: &str) {
    app.store.push_toast(ToastKind::Info, text);
}

/// Category heading with a trailing small button on the title line (used by
/// the MFA categories: header decoration button). Returns true if clicked.
#[allow(clippy::too_many_arguments)]
fn category_with_button(
    ui: &mut Ui,
    width: f32,
    title: &str,
    subtitle: Option<&str>,
    button_label: &str,
    button_id: &str,
    kind: ButtonKind,
) -> bool {
    let p = ui.painter().clone();
    let title_font = FontId::proportional(24.0);
    let bw = button_w(&p, button_label);
    let hit_id = Id::new(("settings-cat-btn", button_id));
    // Interactive button rect is resolved after we know the allocated top.
    let top = ui.cursor().top();
    let brect = Rect::from_min_size(
        Pos2::new(ui.cursor().left() + width - bw, top + 16.0 - 16.0),
        Vec2::new(bw, 32.0),
    );
    let title_w = (width - bw - 16.0).max(80.0);
    let title_text = theme::fit_text(&p, title, &title_font, title_w);
    let sub_galley = subtitle.map(|s| {
        p.layout(
            s.to_string(),
            FontId::proportional(14.0),
            TEXT_SUBTLE(),
            width,
        )
    });
    let sub_h = sub_galley
        .as_ref()
        .map(|g| 4.0 + g.size().y)
        .unwrap_or(0.0);
    let total = 32.0 + sub_h + 20.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, total), Sense::hover());
    p.text(
        Pos2::new(rect.left(), rect.top() + 16.0),
        Align2::LEFT_CENTER,
        title_text,
        title_font,
        TEXT_STRONG(),
    );
    if let Some(g) = sub_galley {
        p.galley(Pos2::new(rect.left(), rect.top() + 36.0), g, TEXT_SUBTLE());
    }
    let resp = ui
        .interact(brect, hit_id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    draw_button(
        ui.ctx(),
        &p,
        brect,
        button_label,
        kind,
        resp.hovered(),
        resp.is_pointer_button_down_on(),
    );
    resp.clicked()
}

// ── Account ─────────────────────────────────────────────────────────────────

fn mask_email_addr(addr: &str, reveal: bool) -> String {
    if reveal {
        return addr.to_string();
    }
    match addr.split_once('@') {
        Some((local, domain)) => {
            let first = local.chars().next().unwrap_or('a');
            let stars = "*".repeat(local.chars().count().saturating_sub(1).max(1));
            format!("{first}{stars}@{domain}")
        }
        None => addr.to_string(),
    }
}

fn mask_phone(phone: &str, reveal: bool) -> String {
    if reveal {
        return phone.to_string();
    }
    let n = phone.chars().count();
    if n <= 4 {
        return "*".repeat(n);
    }
    format!(
        "{}{}",
        "*".repeat(n - 4),
        phone.chars().skip(n - 4).collect::<String>()
    )
}

#[cfg(test)]
fn masked_email(reveal: bool) -> String {
    mask_email_addr("aetherian@example.com", reveal)
}

fn open_account_modal(app: &AetherApp, state: &mut SettingsState, kind: AccountModalKind) {
    let mut m = AccountModal {
        kind,
        ..Default::default()
    };
    match kind {
        AccountModalKind::Username => {
            m.field1 = app
                .store
                .me
                .as_ref()
                .map(|u| u.username.clone())
                .unwrap_or_default();
        }
        AccountModalKind::Email => {
            let (has_email, verified) = app
                .store
                .me
                .as_ref()
                .map(|u| (u.email.is_some(), u.verified))
                .unwrap_or((false, false));
            m.email_step = if has_email && verified {
                EmailFlowStep::Start
            } else {
                EmailFlowStep::NewEmail
            };
        }
        _ => {}
    }
    state.modal = m;
}

/// Copy + colors for an Account Standing state (`PN` enum in the bundle).
fn standing_state_info(state: u16) -> (&'static str, &'static str, Color32) {
    match state {
        AccountStanding::LIMITED => (
            "Limited",
            "You may lose access to some parts of Discord if you break the rules again.",
            theme::c(0xf0b232),
        ),
        AccountStanding::VERY_LIMITED => (
            "Very limited",
            "You can't use some parts of Discord. You may be suspended if you break the rules again.",
            theme::c(0xec9b45),
        ),
        AccountStanding::AT_RISK => (
            "At risk",
            "You broke Discord's rules. You will be permanently suspended if you break them again.",
            theme::c(0xf23f42),
        ),
        AccountStanding::SUSPENDED => (
            "Suspended",
            "Due to serious policy violations, your account is permanently suspended. You can no longer use Discord.",
            TEXT_MUTED(),
        ),
        _ => (
            "All good",
            "Thank you for upholding Discord's Terms of Service and Community Guidelines. If you have a violation, it will appear here.",
            TEXT_POSITIVE(),
        ),
    }
}

fn account_panel(
    app: &mut AetherApp,
    ui: &mut Ui,
    width: f32,
    state: &mut SettingsState,
) -> PageAction {
    let mut action = PageAction::None;
    let me = app.store.me.clone().unwrap_or_default();
    let claimed = me.email.is_some() || me.phone.is_some();

    // ── Account Info ────────────────────────────────────────────────────────
    category(ui, width, "Account Info", None);

    let handle = match me.discriminator.as_deref() {
        Some(d) if !d.is_empty() && d != "0" => format!("{}#{}", me.username, d),
        _ => me.username.clone(),
    };
    let out = setting_row(
        ui,
        width,
        "Username",
        None,
        RowLeading::None,
        &[
            TrailItem::TextColored(&handle, TEXT_SUBTLE()),
            TrailItem::Button("Edit", ButtonKind::Secondary, "edit-username"),
        ],
        false,
    );
    if out.action() == Some("edit-username") {
        open_account_modal(app, state, AccountModalKind::Username);
    }

    // Email: real address from /users/@me, masked until Reveal is pressed.
    let email_display;
    let mut email_trail: Vec<TrailItem> = Vec::new();
    if let Some(email) = me.email.as_deref() {
        email_display = mask_email_addr(email, state.reveal_email);
        email_trail.push(TrailItem::TextColored(&email_display, TEXT_SUBTLE()));
        email_trail.push(TrailItem::Button(
            if state.reveal_email { "Hide" } else { "Reveal" },
            ButtonKind::Link,
            "reveal-email",
        ));
        email_trail.push(TrailItem::Button("Edit", ButtonKind::Secondary, "edit-email"));
    } else {
        email_trail.push(TrailItem::Text("You haven't added an email yet."));
        email_trail.push(TrailItem::Button("Add", ButtonKind::Secondary, "edit-email"));
    }
    let out = setting_row(ui, width, "Email", None, RowLeading::None, &email_trail, false);
    match out.action() {
        Some("reveal-email") => state.reveal_email = !state.reveal_email,
        Some("edit-email") => open_account_modal(app, state, AccountModalKind::Email),
        _ => {}
    }

    // Phone number: real value when present.
    let mut phone_trail: Vec<TrailItem> = Vec::new();
    let phone_display;
    if let Some(phone) = me.phone.as_deref() {
        phone_display = mask_phone(phone, state.reveal_phone);
        phone_trail.push(TrailItem::TextColored(&phone_display, TEXT_SUBTLE()));
        phone_trail.push(TrailItem::Button(
            if state.reveal_phone { "Hide" } else { "Reveal" },
            ButtonKind::Link,
            "reveal-phone",
        ));
        phone_trail.push(TrailItem::Button("Edit", ButtonKind::Secondary, "phone-edit"));
    } else {
        phone_trail.push(TrailItem::Text("You haven't added a phone number yet."));
        phone_trail.push(TrailItem::Button("Add", ButtonKind::Secondary, "phone-edit"));
    }
    let out = setting_row(ui, width, "Phone Number", None, RowLeading::None, &phone_trail, false);
    match out.action() {
        Some("reveal-phone") => state.reveal_phone = !state.reveal_phone,
        Some("phone-edit") => {
            info_toast(
                app,
                "Phone number changes require SMS verification in the official Discord client.",
            );
        }
        _ => {}
    }

    let out = setting_row(
        ui,
        width,
        "Age group",
        None,
        RowLeading::None,
        &[
            TrailItem::Text("Adult"),
            TrailItem::Button("Edit", ButtonKind::Secondary, "edit-age"),
        ],
        false,
    );
    if out.action() == Some("edit-age") {
        info_toast(app, "Age group updates require age verification in the official Discord client.");
    }

    divider(ui, width);

    // ── Password & Security ─────────────────────────────────────────────────
    category(ui, width, "Password & Security", None);

    let out = setting_row(
        ui,
        width,
        "Password",
        None,
        RowLeading::None,
        &[TrailItem::Button("Edit", ButtonKind::Secondary, "edit-password")],
        false,
    );
    if out.action() == Some("edit-password") {
        open_account_modal(app, state, AccountModalKind::Password);
    }

    let mfa_text = if me.mfa_enabled { "Enabled" } else { "Set up" };
    let out = setting_row(
        ui,
        width,
        "Two-Factor Authentication",
        None,
        RowLeading::None,
        &[TrailItem::Text(mfa_text)],
        true,
    );
    if out.clicked() {
        action = PageAction::OpenSubpage(Subpage::Mfa);
    }

    let devices_text = match &app.store.sessions {
        Some(list) => list.len().to_string(),
        None => "Loading...".to_string(),
    };
    let out = setting_row(
        ui,
        width,
        "Logged-in Devices",
        None,
        RowLeading::None,
        &[TrailItem::Text(&devices_text)],
        true,
    );
    if out.clicked() {
        action = PageAction::OpenSubpage(Subpage::Devices);
    }

    divider(ui, width);

    // ── Account Standing ────────────────────────────────────────────────────
    category(ui, width, "Account Standing", None);
    let (standing_text, standing_desc, standing_color) = if let Some(hub) = &app.store.account_standing {
        let (label, desc, color) = standing_state_info(hub.account_standing.state);
        (label.to_string(), desc.to_string(), color)
    } else if app.store.account_standing_error.is_some() {
        (
            "Unavailable".to_string(),
            "We couldn't load your account standing. Open to retry.".to_string(),
            TEXT_MUTED(),
        )
    } else {
        (
            "Loading".to_string(),
            "Loading your account standing...".to_string(),
            TEXT_MUTED(),
        )
    };
    let out = setting_row(
        ui,
        width,
        "Account Standing",
        Some(&standing_desc),
        RowLeading::None,
        &[TrailItem::TextColored(&standing_text, standing_color)],
        true,
    );
    if out.clicked() {
        action = PageAction::OpenSubpage(Subpage::Standing);
    }

    divider(ui, width);

    // ── Family Center ───────────────────────────────────────────────────────
    category(ui, width, "Family Center", None);
    let out = setting_row(
        ui,
        width,
        "Family Center",
        Some("Set up parental controls and manage how your teen uses Discord."),
        RowLeading::None,
        &[],
        true,
    );
    if out.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(
            "https://discord.com/settings/family-center",
        ));
    }

    divider(ui, width);

    // ── Account Removal (no category title in the official client) ──────────
    if claimed {
        let out = setting_row(
            ui,
            width,
            "Disable your account",
            Some("Temporarily disable your account."),
            RowLeading::None,
            &[TrailItem::Button(
                "Disable Account",
                ButtonKind::CriticalSecondary,
                "disable-account",
            )],
            false,
        );
        if out.action() == Some("disable-account") {
            open_account_modal(app, state, AccountModalKind::Disable);
        }
    }

    let out = setting_row(
        ui,
        width,
        "Close your account",
        Some("Permanently close your account."),
        RowLeading::None,
        &[TrailItem::Button(
            "Delete Account",
            ButtonKind::CriticalPrimary,
            "delete-account",
        )],
        false,
    );
    if out.action() == Some("delete-account") {
        open_account_modal(app, state, AccountModalKind::Delete);
    }

    action
}

// ── Account / Multi-Factor Authentication (nested panel) ────────────────────

fn mfa_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    // Security Keys
    if category_with_button(
        ui,
        width,
        "Security Keys",
        Some("Use your fingerprint, face, screenlock, or security key when logging in."),
        "Add Security Key",
        "mfa-add-key",
        ButtonKind::Secondary,
    ) {
        info_toast(app, "Security key setup is managed on discord.com.");
    }
    divider(ui, width);

    // Authenticator App
    let mfa_enabled = app.store.me.as_ref().is_some_and(|m| m.mfa_enabled);
    let app_desc = "Use an app to generate a one-time code when logging in. This adds an extra layer of security to your Discord account, making sure that only you have the ability to log in.";
    if mfa_enabled {
        category(ui, width, "Authenticator App", Some(app_desc));
        let out = setting_row(
            ui,
            width,
            "Enabled",
            None,
            RowLeading::None,
            &[TrailItem::Button(
                "Remove",
                ButtonKind::CriticalSecondary,
                "mfa-remove-totp",
            )],
            false,
        );
        if out.action() == Some("mfa-remove-totp") {
            info_toast(
                app,
                "Removing two-factor authentication requires a verification code in the official Discord client.",
            );
        }
    } else if category_with_button(
        ui,
        width,
        "Authenticator App",
        Some(app_desc),
        "Enable Authenticator App",
        "mfa-enable-app",
        ButtonKind::Secondary,
    ) {
        info_toast(app, "Authenticator app setup is managed on discord.com.");
    }
    divider(ui, width);

    // SMS Authentication (subtitle is empty for a claimed account with email)
    if category_with_button(
        ui,
        width,
        "SMS Authentication",
        None,
        "Enable SMS Authentication",
        "mfa-enable-sms",
        ButtonKind::Secondary,
    ) {
        info_toast(app, "SMS authentication setup is managed on discord.com.");
    }
    divider(ui, width);

    // Backup Codes
    if category_with_button(
        ui,
        width,
        "Backup Codes",
        Some("These codes will allow you to enter your account if you lose access to your authenticator app or security keys. Keep them in a safe place."),
        "Show Backup Codes",
        "mfa-show-backup",
        ButtonKind::Secondary,
    ) {
        info_toast(app, "Backup codes require two-factor authentication to be set up.");
    }
}

// ── Account / Logged-in Devices (nested panel) ──────────────────────────────

fn devices_panel(app: &mut AetherApp, ui: &mut Ui, width: f32, state: &mut SettingsState) {
    paragraph(
        ui,
        width,
        "These are all the devices that are currently logged-in with your Discord account. Log out of devices that you don't recognize.",
        TEXT_SUBTLE(),
    );
    ui.add_space(8.0);

    if let Some(err) = app.store.sessions_error.clone() {
        let out = setting_row(
            ui,
            width,
            "Something went wrong...",
            Some(&err),
            RowLeading::None,
            &[TrailItem::Button("Retry", ButtonKind::Secondary, "sessions-retry")],
            false,
        );
        if out.action() == Some("sessions-retry") {
            app.store.sessions_error = None;
            ensure_sessions(app);
        }
        return;
    }

    let Some(all) = app.store.sessions.clone() else {
        paragraph(ui, width, "Loading...", TEXT_MUTED());
        return;
    };

    let current_hash = app.store.auth_session_id_hash.clone();
    let mut current: Option<AuthSession> = None;
    let mut others: Vec<AuthSession> = Vec::new();
    for sess in all {
        if current_hash.as_deref() == Some(sess.id_hash.as_str()) {
            current = Some(sess);
        } else {
            others.push(sess);
        }
    }
    others.sort_by(|a, b| b.approx_last_used_time.cmp(&a.approx_last_used_time));

    group_heading(ui, width, "Current Device");
    if let Some(cur) = current.as_ref() {
        session_row(app, ui, width, cur, true);
    } else {
        paragraph(
            ui,
            width,
            "This device isn't listed under your known sessions.",
            TEXT_MUTED(),
        );
    }

    let mfa_enabled = app.store.me.as_ref().is_some_and(|m| m.mfa_enabled);
    if !others.is_empty() || !mfa_enabled {
        ui.add_space(16.0);
        group_heading(ui, width, "Other Devices");
        for sess in others.iter() {
            session_row(app, ui, width, sess, false);
        }
        if !mfa_enabled {
            let out = setting_row(
                ui,
                width,
                "Some older devices may not be shown here",
                Some("To log them out, please change your password."),
                RowLeading::Icon(Icon::Window),
                &[],
                true,
            );
            if out.clicked() {
                state.subpage = None;
            }
        }
    }

    if !others.is_empty() {
        ui.add_space(16.0);
        let out = setting_row(
            ui,
            width,
            "Log out of all known devices",
            Some("You'll have to log back in on all logged out devices."),
            RowLeading::None,
            &[TrailItem::Button(
                "Log Out All Known Devices",
                ButtonKind::CriticalPrimary,
                "sessions-logout-all",
            )],
            false,
        );
        if out.action() == Some("sessions-logout-all") {
            let hashes: Vec<String> = others.iter().map(|s| s.id_hash.clone()).collect();
            if app.store.demo {
                if let Some(list) = app.store.sessions.as_mut() {
                    list.retain(|s| current_hash.as_deref() == Some(s.id_hash.as_str()));
                }
                app.store
                    .push_toast(ToastKind::Success, "Logged out of all other devices");
            } else {
                app.command(Command::LogoutSessions {
                    session_id_hashes: hashes,
                });
            }
        }
    }
}

fn session_row(app: &mut AetherApp, ui: &mut Ui, width: f32, sess: &AuthSession, current: bool) {
    let info = sess.client_info.clone().unwrap_or_default();
    let os_raw = info.os.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let os_label = os_raw.unwrap_or("Unknown");
    let platform = info
        .platform
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Unknown");
    let title = format!("{os_label} • {platform}");
    let location = info
        .location
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| info.ip.clone().filter(|s| !s.trim().is_empty()));
    let last_active = if current {
        None
    } else {
        sess.last_used()
            .map(|d| format!("Last active {}", d.from_now()))
    };
    let desc = match (location, last_active) {
        (Some(l), Some(a)) => format!("{l} · {a}"),
        (Some(l), None) => l,
        (None, Some(a)) => a,
        (None, None) => String::new(),
    };
    let icon = match os_raw.map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("ios") | Some("android") => Icon::Phone,
        _ => Icon::Window,
    };
    let desc_opt = (!desc.is_empty()).then_some(desc.as_str());
    if current {
        let out = setting_row(
            ui,
            width,
            &title,
            desc_opt,
            RowLeading::Icon(icon),
            &[TrailItem::IconButton(Icon::Window, "session-options")],
            true,
        );
        if out.action() == Some("session-options") || out.clicked() {
            info_toast(
                app,
                "This is your current device. Use Log Out in the account menu to end this session.",
            );
        }
    } else {
        let action_id = format!("session-logout-{}", sess.id_hash);
        let out = setting_row(
            ui,
            width,
            &title,
            desc_opt,
            RowLeading::Icon(icon),
            &[TrailItem::ActionIcon(Icon::Close, &action_id)],
            false,
        );
        if out.action() == Some(action_id.as_str()) {
            if app.store.demo {
                if let Some(list) = app.store.sessions.as_mut() {
                    list.retain(|s| s.id_hash != sess.id_hash);
                }
                app.store
                    .push_toast(ToastKind::Success, "Logged out of device");
            } else {
                app.command(Command::LogoutSessions {
                    session_id_hashes: vec![sess.id_hash.clone()],
                });
            }
        }
    }
}

// ── Account / Account Standing (nested panel) ───────────────────────────────

#[allow(non_snake_case)]
fn CARD_BG() -> Color32 {
    theme::palette().background_surface_high
}

fn standing_panel(app: &mut AetherApp, ui: &mut Ui, width: f32, state: &mut SettingsState) {
    if let Some(err) = app.store.account_standing_error.clone() {
        paragraph(
            ui,
            width,
            "Something went wrong...",
            TEXT_DESTRUCTIVE(),
        );
        let out = setting_row(
            ui,
            width,
            "Couldn't load Account Standing",
            Some(&err),
            RowLeading::None,
            &[TrailItem::Button("Retry", ButtonKind::Secondary, "standing-retry")],
            false,
        );
        if out.action() == Some("standing-retry") {
            app.store.account_standing_error = None;
            ensure_standing(app);
        }
        return;
    }
    let Some(hub) = app.store.account_standing.clone() else {
        paragraph(ui, width, "Loading your account standing...", TEXT_MUTED());
        return;
    };

    standing_hero(app, ui, width, &hub);

    // The official `te` helper hides both violation groups when there are no
    // active and no expired classifications at all.
    let has_violations =
        !hub.classifications.is_empty() || !hub.guild_classifications.is_empty();
    if has_violations {
        ui.add_space(24.0);
        standing_violations(ui, width, &hub, true, state);
        ui.add_space(16.0);
        standing_violations(ui, width, &hub, false, state);
    }
}

fn standing_hero(app: &AetherApp, ui: &mut Ui, width: f32, hub: &SafetyHub) {
    let p = ui.painter().clone();
    let (title_label, desc, color) = standing_state_info(hub.account_standing.state);
    let pad = 24.0_f32;
    let avatar_size = 80.0_f32;
    let gap = 24.0_f32;
    let right_w = (width - pad * 2.0 - avatar_size - gap).max(100.0);
    let title_font = FontId::proportional(24.0);
    let prefix = "Your account is ";
    let prefix_w = theme::measure(&p, prefix, title_font.clone()).x;
    let label_w = theme::measure(&p, title_label, title_font.clone()).x;
    let title_w = (prefix_w + label_w + 2.0).min(right_w);
    let desc_galley = p.layout(
        desc.to_string(),
        FontId::proportional(14.0),
        TEXT_DEFAULT(),
        right_w,
    );
    let title_h = 32.0_f32;
    let desc_h = desc_galley.size().y;
    let timeline_h = 58.0_f32;
    let right_h = title_h + 4.0 + desc_h + 16.0 + timeline_h;
    let card_h = (right_h + pad * 2.0).max(avatar_size + pad * 2.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, card_h), Sense::hover());
    theme::round_rect(&p, rect, 12.0, CARD_BG());
    p.rect_stroke(
        rect,
        12.0,
        egui::Stroke::new(1.0_f32, BORDER_MUTED()),
        eframe::epaint::StrokeKind::Inside,
    );

    // Avatar (80px, circular).
    let av_rect = Rect::from_min_size(
        Pos2::new(rect.left() + pad, rect.top() + pad),
        Vec2::splat(avatar_size),
    );
    if let Some(me) = app.store.me.as_ref() {
        avatar(&p, av_rect, &app.textures, me, None, CARD_BG());
    } else {
        theme::round_rect(&p, av_rect, avatar_size / 2.0, BLURPLE);
        p.text(
            av_rect.center(),
            Align2::CENTER_CENTER,
            "?",
            FontId::proportional(32.0),
            Color32::WHITE,
        );
    }

    let rx = av_rect.right() + gap;
    let top = rect.top() + (card_h - right_h) / 2.0;
    // Title: "Your account is " + colored status hook.
    p.text(
        Pos2::new(rx, top + title_h / 2.0),
        Align2::LEFT_CENTER,
        prefix,
        title_font.clone(),
        TEXT_STRONG(),
    );
    if prefix_w < right_w {
        let shown = theme::fit_text(&p, title_label, &title_font, (right_w - prefix_w).max(10.0));
        p.text(
            Pos2::new(rx + prefix_w, top + title_h / 2.0),
            Align2::LEFT_CENTER,
            shown,
            title_font.clone(),
            color,
        );
    }
    let _ = title_w;
    p.galley(Pos2::new(rx, top + title_h + 4.0), desc_galley, TEXT_DEFAULT());

    // Five-state timeline.
    let tl_top = top + title_h + 4.0 + desc_h + 16.0;
    let states: [(u16, &str, Color32); 5] = [
        (AccountStanding::ALL_GOOD, "All good", TEXT_POSITIVE()),
        (AccountStanding::LIMITED, "Limited", theme::c(0xf0b232)),
        (AccountStanding::VERY_LIMITED, "Very limited", theme::c(0xec9b45)),
        (AccountStanding::AT_RISK, "At risk", theme::c(0xf23f42)),
        (AccountStanding::SUSPENDED, "Suspended", TEXT_MUTED()),
    ];
    let col_w = right_w / states.len() as f32;
    let line_y = tl_top + 12.0;
    let first_x = rx + col_w * 0.5;
    let last_x = rx + col_w * (states.len() as f32 - 0.5);
    p.line_segment(
        [Pos2::new(first_x, line_y), Pos2::new(last_x, line_y)],
        egui::Stroke::new(2.0_f32, mod_alpha(31)),
    );
    let current_state = hub.account_standing.state;
    for (i, (code, label, st_color)) in states.iter().enumerate() {
        let cx = rx + col_w * (i as f32 + 0.5);
        let is_current = *code == current_state;
        if is_current {
            p.circle_filled(Pos2::new(cx, line_y), 11.0, *st_color);
            match *code {
                AccountStanding::ALL_GOOD => draw(
                    &p,
                    Icon::Check,
                    Rect::from_center_size(Pos2::new(cx, line_y), Vec2::splat(13.0)),
                    Color32::WHITE,
                    2.2,
                ),
                AccountStanding::SUSPENDED => draw(
                    &p,
                    Icon::Close,
                    Rect::from_center_size(Pos2::new(cx, line_y), Vec2::splat(12.0)),
                    Color32::WHITE,
                    2.2,
                ),
                _ => {
                    p.text(
                        Pos2::new(cx, line_y),
                        Align2::CENTER_CENTER,
                        "!",
                        FontId::proportional(16.0),
                        Color32::WHITE,
                    );
                }
            }
        } else {
            // Hollow ring style dot on the line.
            p.circle_filled(Pos2::new(cx, line_y), 7.0, CARD_BG());
            p.circle_filled(Pos2::new(cx, line_y), 5.0, mod_alpha(102));
        }
        let label_font = FontId::proportional(14.0);
        let shown = theme::fit_text(&p, label, &label_font, col_w - 8.0);
        p.text(
            Pos2::new(cx, line_y + 29.0),
            Align2::CENTER_CENTER,
            shown,
            label_font,
            if is_current { TEXT_DEFAULT() } else { TEXT_SUBTLE() },
        );
    }
}

fn classification_is_active(c: &SafetyClassification) -> bool {
    match c.expires_at() {
        Some(dt) => dt.unix > aether_models::account::chrono_lite::DateTime::now().unix,
        None => true,
    }
}

fn classification_headline(c: &SafetyClassification) -> String {
    if let Some(g) = &c.guild_metadata {
        let guild = g.name.as_deref().unwrap_or("Unknown Server");
        if g.member_type == Some(1) {
            format!("Your server {guild} broke Discord's rules for {}.", c.description)
        } else {
            format!(
                "A server you joined, {guild}, broke Discord's rules for {}.",
                c.description
            )
        }
    } else {
        format!("You broke the rules for {}.", c.description)
    }
}

fn classification_timestamp_label(c: &SafetyClassification) -> (String, bool) {
    let created = aether_models::account::chrono_lite::DateTime::from_snowflake(&c.id);
    let now = aether_models::account::chrono_lite::DateTime::now().unix;
    match created {
        Some(dt) if (now - dt.unix).abs() < 86400 => ("NEW".to_string(), true),
        Some(dt) => (dt.format_date(), false),
        None => ("NEW".to_string(), true),
    }
}

/// Active / expired violations accordion (`tt` / `X` / `J` in module 37380).
fn standing_violations(
    ui: &mut Ui,
    width: f32,
    hub: &SafetyHub,
    active: bool,
    state: &mut SettingsState,
) {
    let p = ui.painter().clone();
    let mut items: Vec<&SafetyClassification> = hub
        .classifications
        .iter()
        .chain(hub.guild_classifications.iter())
        .filter(|c| classification_is_active(c) == active)
        .collect();
    items.sort_by(|a, b| {
        let ta = aether_models::account::chrono_lite::DateTime::from_snowflake(&a.id)
            .map(|d| d.unix)
            .unwrap_or(0);
        let tb = aether_models::account::chrono_lite::DateTime::from_snowflake(&b.id)
            .map(|d| d.unix)
            .unwrap_or(0);
        tb.cmp(&ta)
    });
    let opened = if active {
        state.standing_active_open
    } else {
        state.standing_expired_open
    };
    let count = items.len();
    let header_title = if active {
        format!("Active violations — {count}")
    } else {
        format!("Expired violations — {count}")
    };
    let header_desc = if active {
        "These affect your account status until they expire."
    } else {
        "These no longer affect your account status."
    };
    let header_h = 56.0_f32;
    let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());
    let resp = ui
        .interact(hrect, Id::new(("standing-dropdown", active)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        theme::round_rect(&p, hrect, 8.0, HOVER_BG());
    }
    let icon_r = Rect::from_center_size(
        Pos2::new(hrect.left() + 12.0 + 10.0, hrect.center().y),
        Vec2::splat(20.0),
    );
    // Warning glyph (triangle with exclamation) tinted on active.
    let icon_color = if active {
        let (_l, _d, c) = standing_state_info(hub.account_standing.state);
        if hub.account_standing.state == AccountStanding::ALL_GOOD && active {
            TEXT_MUTED()
        } else {
            c
        }
    } else {
        TEXT_MUTED()
    };
    p.circle_stroke(
        icon_r.center(),
        9.0,
        egui::Stroke::new(1.8_f32, icon_color),
    );
    p.text(
        icon_r.center(),
        Align2::CENTER_CENTER,
        "!",
        FontId::proportional(13.0),
        icon_color,
    );
    p.text(
        Pos2::new(hrect.left() + 44.0, hrect.center().y - 10.0),
        Align2::LEFT_CENTER,
        &header_title,
        FontId::proportional(16.0),
        TEXT_DEFAULT(),
    );
    p.text(
        Pos2::new(hrect.left() + 44.0, hrect.center().y + 11.0),
        Align2::LEFT_CENTER,
        header_desc,
        FontId::proportional(14.0),
        TEXT_MUTED(),
    );
    // Caret.
    let caret_c = Pos2::new(hrect.right() - 18.0, hrect.center().y);
    let dir = if opened { -1.0_f32 } else { 1.0_f32 };
    p.line_segment(
        [
            Pos2::new(caret_c.x - 5.0, caret_c.y - 2.5 * dir),
            Pos2::new(caret_c.x, caret_c.y + 2.5 * dir),
        ],
        egui::Stroke::new(1.8_f32, TEXT_MUTED()),
    );
    p.line_segment(
        [
            Pos2::new(caret_c.x + 5.0, caret_c.y - 2.5 * dir),
            Pos2::new(caret_c.x, caret_c.y + 2.5 * dir),
        ],
        egui::Stroke::new(1.8_f32, TEXT_MUTED()),
    );
    if resp.clicked() {
        if active {
            state.standing_active_open = !opened;
        } else {
            state.standing_expired_open = !opened;
        }
    }
    if !opened {
        return;
    }

    // Expanded body: rounded panel under the header.
    let limit = if active {
        state.standing_active_limit
    } else {
        state.standing_expired_limit
    };
    let shown_items = items.iter().take(limit).collect::<Vec<_>>();
    let remaining = count.saturating_sub(shown_items.len());
    let mut rows_h = 0.0_f32;
    let item_gap = 4.0_f32;
    for _ in &shown_items {
        rows_h += 64.0 + item_gap;
    }
    if remaining > 0 {
        rows_h += 40.0;
    }
    if shown_items.is_empty() {
        rows_h = if active { 118.0 } else { 52.0 };
    }
    let body_h = rows_h + 16.0;
    let (brect, _) = ui.allocate_exact_size(Vec2::new(width, body_h), Sense::hover());
    theme::round_rect(&p, brect, 8.0, CARD_BG());
    let mut y = brect.top() + 8.0;
    if shown_items.is_empty() {
        if active {
            // Trophy-style empty state.
            let icon_c = Pos2::new(brect.center().x, y + 24.0);
            theme::round_rect(
                &p,
                Rect::from_center_size(icon_c, Vec2::splat(36.0)),
                18.0,
                MOD_MUTED(),
            );
            draw(
                &p,
                Icon::Compass,
                Rect::from_center_size(icon_c, Vec2::splat(18.0)),
                theme::c(0xf0b232),
                1.7,
            );
            p.text(
                Pos2::new(brect.center().x, y + 60.0),
                Align2::CENTER_CENTER,
                "Your account doesn't have any active violations.",
                FontId::proportional(16.0),
                TEXT_STRONG(),
            );
            p.text(
                Pos2::new(brect.center().x, y + 82.0),
                Align2::CENTER_CENTER,
                "If you break Discord's rules, we'll let you know about it here.",
                FontId::proportional(12.0),
                TEXT_SUBTLE(),
            );
        } else {
            p.text(
                Pos2::new(brect.center().x, brect.center().y),
                Align2::CENTER_CENTER,
                "Your account doesn't have any expired violations.",
                FontId::proportional(14.0),
                TEXT_SUBTLE(),
            );
        }
    } else {
        for c in &shown_items {
            let item_rect = Rect::from_min_size(
                Pos2::new(brect.left() + 16.0, y),
                Vec2::new(brect.width() - 32.0, 64.0),
            );
            let (stamp, is_new) = classification_timestamp_label(c);
            if is_new {
                p.text(
                    Pos2::new(item_rect.left(), y + 10.0),
                    Align2::LEFT_CENTER,
                    stamp,
                    FontId::proportional(12.0),
                    TEXT_POSITIVE(),
                );
            } else {
                p.text(
                    Pos2::new(item_rect.left(), y + 10.0),
                    Align2::LEFT_CENTER,
                    stamp,
                    FontId::proportional(12.0),
                    TEXT_MUTED(),
                );
            }
            let headline = classification_headline(c);
            let font = FontId::proportional(18.0);
            let shown = theme::fit_text(&p, &headline, &font, item_rect.width());
            p.text(
                Pos2::new(item_rect.left(), y + 38.0),
                Align2::LEFT_CENTER,
                shown,
                font,
                TEXT_STRONG(),
            );
            y += 64.0 + item_gap;
        }
        if remaining > 0 {
            let next = remaining.min(3);
            let btn = Rect::from_min_size(
                Pos2::new(brect.left() + 16.0, y),
                Vec2::new(brect.width() - 32.0, 36.0),
            );
            let resp = ui
                .interact(btn, Id::new(("standing-more", active)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if resp.hovered() {
                theme::round_rect(&p, btn, 6.0, HOVER_BG());
            }
            p.text(
                btn.center(),
                Align2::CENTER_CENTER,
                format!("See {next} more"),
                FontId::proportional(14.0),
                if resp.hovered() { TEXT_STRONG() } else { TEXT_SUBTLE() },
            );
            if resp.clicked() {
                if active {
                    state.standing_active_limit += next;
                } else {
                    state.standing_expired_limit += next;
                }
            }
        }
    }
}

// ── Shared helpers for the remaining destination panels ─────────────────────

fn mock_bool(ctx: &egui::Context, key: &str, default: bool) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::new(("aether-settings-mock", key))))
        .unwrap_or(default)
}

fn set_mock_bool(ctx: &egui::Context, key: &str, value: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new(("aether-settings-mock", key)), value));
}

fn toggle_mock(
    ui: &mut Ui,
    width: f32,
    key: &str,
    title: &str,
    desc: Option<&str>,
    default: bool,
    disabled: bool,
) {
    let mut value = mock_bool(ui.ctx(), key, default);
    if toggle_row(ui, width, title, desc, &mut value, disabled) {
        set_mock_bool(ui.ctx(), key, value);
    }
}

/// Keybind row: action label on the left, keycaps right-aligned.
fn keybind_row(ui: &mut Ui, width: f32, action: &str, keys: &[&str]) {
    let p = ui.painter().clone();
    let row_x = ui.cursor().left() - 12.0;
    let row_w = width + 24.0;
    let row_h = 48.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::hover());
    let hit = Rect::from_min_size(Pos2::new(row_x, rect.top()), Vec2::new(row_w, row_h));
    let cap_font = FontId::proportional(12.0);
    let cap_h = 24.0_f32;
    let mut widths: Vec<f32> = keys
        .iter()
        .map(|k| theme::measure(&p, k, cap_font.clone()).x.max(12.0) + 14.0)
        .collect();
    widths.reverse();
    let mut x = hit.right() - 12.0;
    for (i, key) in keys.iter().enumerate().rev() {
        let w = widths[keys.len() - 1 - i];
        let cap = Rect::from_min_size(Pos2::new(x - w, hit.center().y - cap_h / 2.0), Vec2::new(w, cap_h));
        theme::round_rect(&p, cap, 4.0, PANEL_BG());
        p.rect_stroke(
            cap,
            4.0,
            egui::Stroke::new(1.0_f32, BORDER_SUBTLE()),
            eframe::epaint::StrokeKind::Inside,
        );
        p.text(
            cap.center(),
            Align2::CENTER_CENTER,
            *key,
            cap_font.clone(),
            TEXT_SUBTLE(),
        );
        x -= w + 4.0;
    }
    p.text(
        Pos2::new(hit.left() + 12.0, hit.center().y),
        Align2::LEFT_CENTER,
        action,
        FontId::proportional(16.0),
        TEXT_STRONG(),
    );
}

// ── Data & Privacy ──────────────────────────────────────────────────────────

fn data_privacy_panel(
    app: &mut AetherApp,
    ui: &mut Ui,
    width: f32,
    state: &mut SettingsState,
) {
    category(ui, width, "How Discord Uses My Data", None);

    toggle_mock(
        ui,
        width,
        "use-data-basic",
        "Use data to make Discord work",
        Some("Discord needs to store and process some data in order to provide you the basic Discord service, such as your messages, what servers you're in and your Direct Messages. By using Discord, you allow Discord to provide this basic service. You can stop this by disabling or deleting your account."),
        true,
        true,
    );
    toggle_mock(
        ui,
        width,
        "use-data-sponsored",
        "Use my Discord activity to personalize Sponsored Content",
        Some("Allows Discord to personalize Sponsored Content, like Quests, using your Discord activity, such as the games you play. If you opt out you may still see Quests, but they won't be personalized."),
        false,
        false,
    );
    toggle_mock(
        ui,
        width,
        "use-data-improve",
        "Use data to improve Discord",
        Some("Allow Discord to use and process my information to understand and improve Discord's services."),
        true,
        false,
    );

    let out = setting_row(
        ui,
        width,
        "Request my data",
        Some("Request a copy of the data associated with your Discord account."),
        RowLeading::None,
        &[TrailItem::Button("Request Data", ButtonKind::Secondary, "request-data")],
        false,
    );
    if out.action() == Some("request-data") {
        open_account_modal(app, state, AccountModalKind::Harvest);
    }

    toggle_mock(
        ui,
        width,
        "voice-in-clips",
        "Allow my voice to be recorded in Clips",
        Some("Allows your voice to be included when someone in the same voice channel uses Clips."),
        true,
        false,
    );

    let out = setting_row(
        ui,
        width,
        "Profile Privacy",
        Some("Control who can see your profile info — like your bio and connected accounts."),
        RowLeading::None,
        &[],
        true,
    );
    if out.clicked() {
        info_toast(app, "Profile privacy controls are managed on discord.com.");
    }

    divider(ui, width);

    category(ui, width, "Data & Privacy", None);
    let handle = app
        .store
        .me
        .as_ref()
        .map(|m| m.username.clone())
        .unwrap_or_else(|| "aetherian".to_string());
    info_row(
        ui,
        width,
        "Signed in as",
        None,
        &[TrailItem::TextColored(&handle, TEXT_SUBTLE())],
    );
    toggle_mock(
        ui,
        width,
        "spoilers",
        "Show spoiler content",
        Some("Allow messages marked as spoilers to be revealed when you click or tap them."),
        true,
        false,
    );
    info_row(
        ui,
        width,
        "Session storage",
        Some("Your session token is stored locally on this device only."),
        &[TrailItem::TextColored("Local", TEXT_SUBTLE())],
    );
    info_row(
        ui,
        width,
        "Blocked users",
        Some("Users you've blocked can't message you or see your presence."),
        &[TrailItem::TextColored("0", TEXT_SUBTLE())],
    );

    divider(ui, width);

    category(ui, width, "Safety", None);
    paragraph(
        ui,
        width,
        "Aether talks only to Discord's official API using your own session. Your token never leaves this device, and no data is sent to third parties. You can log out at any time to revoke this device's session.",
        TEXT_SUBTLE(),
    );
    let out = setting_row(
        ui,
        width,
        "Log Out of All Known Devices",
        Some("You'll have to log back in on all logged out devices."),
        RowLeading::None,
        &[TrailItem::Button(
            "Log Out All Known Devices",
            ButtonKind::CriticalSecondary,
            "logout-all",
        )],
        false,
    );
    if out.action() == Some("logout-all") {
        info_toast(app, "Device management requires a live Discord connection.");
    }
}

// ── Appearance ──────────────────────────────────────────────────────────────

struct GradientPreset {
    name: &'static str,
    /// `(hex rgb, stop 0..=100)` pairs from the official web bundle.
    colors: &'static [(u32, f32)],
}

/// Official `BACKGROUND_GRADIENT_PRESET` list (module 385803): Light presets,
/// Dark presets, then the Blurple Twilight preset. Easter Egg is excluded from
/// the picker by `Qm`.
const GRADIENT_PRESETS: &[GradientPreset] = &[
    GradientPreset {
        name: "Mint Apple",
        colors: &[(0x56b69f, 6.15), (0x63bc61, 48.7), (0x9eca67, 93.07)],
    },
    GradientPreset {
        name: "Citrus Sherbert",
        colors: &[(0xf3b336, 31.1), (0xee8558, 67.09)],
    },
    GradientPreset {
        name: "Retro Raincloud",
        colors: &[(0x3a7ca1, 5.64), (0x7f7eb9, 26.38), (0x7f7eb9, 49.92), (0x3a7ca1, 73.12)],
    },
    GradientPreset {
        name: "Hanami",
        colors: &[(0xefaab3, 3.56), (0xefd696, 35.49), (0xa6daa2, 68.78)],
    },
    GradientPreset {
        name: "Sunrise",
        colors: &[(0x9f4175, 8.62), (0xc49064, 48.07), (0xa6953d, 76.04)],
    },
    GradientPreset {
        name: "Cotton Candy",
        colors: &[(0xf4abb8, 8.5), (0xb1c2fc, 94.28)],
    },
    GradientPreset {
        name: "LoFi Vibes",
        colors: &[(0xa4c0f7, 7.08), (0xa9e4e8, 34.94), (0xb0e2b8, 65.12), (0xcfdfa2, 96.23)],
    },
    GradientPreset {
        name: "Desert Khaki",
        colors: &[(0xe7dbd0, 12.92), (0xdfd0b2, 32.92), (0xe0d6a3, 52.11)],
    },
    GradientPreset {
        name: "Sunset",
        colors: &[(0x48288c, 27.57), (0xdb7f4b, 71.25)],
    },
    GradientPreset {
        name: "Chroma Glow",
        colors: &[
            (0x0eb5bf, 3.94),
            (0x4c0ce0, 26.1),
            (0xa308a7, 39.82),
            (0x9a53ff, 56.89),
            (0x218be0, 76.45),
        ],
    },
    GradientPreset {
        name: "Forest",
        colors: &[
            (0x142215, 11.2),
            (0x2d4d39, 29.93),
            (0x454c32, 48.64),
            (0x5a7c58, 67.85),
            (0xa98e4b, 83.54),
        ],
    },
    GradientPreset {
        name: "Crimson Moon",
        colors: &[(0x950909, 16.17), (0x000000, 72.0)],
    },
    GradientPreset {
        name: "Midnight Blurple",
        colors: &[(0x5348ca, 11.21), (0x140730, 61.92)],
    },
    GradientPreset {
        name: "Mars",
        colors: &[(0x895240, 14.61), (0x8f4343, 74.62)],
    },
    GradientPreset {
        name: "Dusk",
        colors: &[(0x665069, 12.84), (0x91a3d1, 85.99)],
    },
    GradientPreset {
        name: "Under the Sea",
        colors: &[(0x647962, 1.91), (0x588575, 48.99), (0x6a8482, 96.35)],
    },
    GradientPreset {
        name: "Retro Storm",
        colors: &[(0x3a7ca1, 5.64), (0x58579a, 26.38), (0x58579a, 49.92), (0x3a7ca1, 73.12)],
    },
    GradientPreset {
        name: "Neon Nights",
        colors: &[(0x01a89e, 0.0), (0x7d60ba, 50.0), (0xb43898, 100.0)],
    },
    GradientPreset {
        name: "Strawberry Lemonade",
        colors: &[(0xaf1a6c, 18.79), (0xc26b20, 49.76), (0xe7a525, 80.72)],
    },
    GradientPreset {
        name: "Aurora",
        colors: &[
            (0x062053, 10.39),
            (0x191fbb, 26.87),
            (0x13929a, 48.31),
            (0x218573, 64.98),
            (0x051a81, 92.5),
        ],
    },
    GradientPreset {
        name: "Sepia",
        colors: &[(0x857664, 14.14), (0x5b4421, 60.35)],
    },
    GradientPreset {
        name: "Blurple Twilight",
        colors: &[(0x2c3fe7, 11.18), (0x261d83, 64.54)],
    },
];

/// `heading-sm/semibold` block used above the Default Themes swatches.
fn appearance_subheading(ui: &mut Ui, width: f32, text: &str) {
    let p = ui.painter().clone();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    p.text(
        Pos2::new(rect.left(), rect.top() + 11.0),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(16.0),
        theme::palette().text_default,
    );
}

fn selected_swatch_overlay(p: &egui::Painter, r: Rect) {
    // Official `.selectionCircle`: 100% + 4px at -2px, 4px inset brand-500
    // ring, rounded 8px.
    let ring = r.expand(2.0);
    p.rect_stroke(
        ring,
        8.0,
        egui::Stroke::new(4.0_f32, theme::BLURPLE),
        eframe::epaint::StrokeKind::Inside,
    );
    // Official `.checkmarkCircle`: top -6px, inline-end -6px; 20px circle.
    let c = Pos2::new(r.right() - 6.0, r.top() + 6.0);
    p.circle_filled(c, 10.0, theme::BLURPLE);
    p.line_segment(
        [Pos2::new(c.x - 4.5, c.y + 0.2), Pos2::new(c.x - 1.4, c.y + 3.2)],
        egui::Stroke::new(2.0_f32, Color32::WHITE),
    );
    p.line_segment(
        [Pos2::new(c.x - 1.4, c.y + 3.2), Pos2::new(c.x + 4.8, c.y - 3.0)],
        egui::Stroke::new(2.0_f32, Color32::WHITE),
    );
}

fn theme_swatch_fill(pref: theme::ThemePreference, system_dark: bool) -> Color32 {
    match pref {
        theme::ThemePreference::Light => Color32::from_rgb(0xff, 0xff, 0xff),
        theme::ThemePreference::Ash => Color32::from_rgb(0x31, 0x33, 0x38), // primary-600
        theme::ThemePreference::Dark => Color32::from_rgb(0x1c, 0x1d, 0x23), // plum-20
        theme::ThemePreference::Onyx => Color32::from_rgb(0, 0, 0), // black
        theme::ThemePreference::System => {
            if system_dark {
                Color32::from_rgb(0x1c, 0x1d, 0x23)
            } else {
                Color32::from_rgb(0xff, 0xff, 0xff)
            }
        }
    }
}

fn default_theme_swatches(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    const SIZE: f32 = 48.0;
    const GAP: f32 = 8.0;
    appearance_subheading(ui, width, "Default Themes");
    ui.add_space(24.0);

    let prefs = theme::ThemePreference::ALL;
    let per_row = (((width + GAP) / (SIZE + GAP)).floor() as usize).max(1);
    let rows = prefs.len().div_ceil(per_row);
    let total_h = rows as f32 * SIZE + rows.saturating_sub(1) as f32 * GAP;
    let (block, _) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::hover());
    let p = ui.painter().clone();
    let system_dark = theme::system_prefers_dark();
    let active = app.store.theme_preference;
    let mut clicked_pref: Option<theme::ThemePreference> = None;
    for (i, pref) in prefs.iter().copied().enumerate() {
        let col = i % per_row;
        let row = i / per_row;
        let r = Rect::from_min_size(
            Pos2::new(
                block.left() + col as f32 * (SIZE + GAP),
                block.top() + row as f32 * (SIZE + GAP),
            ),
            Vec2::splat(SIZE),
        );
        let selected = active == pref;
        let resp = ui
            .interact(r, Id::new(("appearance-theme-swatch", pref.as_key())), Sense::click())
            .on_hover_cursor(if selected {
                CursorIcon::Default
            } else {
                CursorIcon::PointingHand
            });
        // Swatch fill + official 1px inset border (`defaultThemeSelection`).
        let fill = theme_swatch_fill(pref, system_dark);
        p.rect_filled(r, 8.0, fill);
        if pref == theme::ThemePreference::System {
            let icon_col = if system_dark {
                Color32::from_rgb(0xc5, 0xc6, 0xca)
            } else {
                Color32::from_rgb(0x59, 0x5a, 0x63)
            };
            crate::official_icons::draw_named_at(&p, "refresh", r.center(), 22.0, icon_col);
        }
        p.rect_stroke(
            r,
            8.0,
            egui::Stroke::new(1.0_f32, theme::palette().interactive_text_default),
            eframe::epaint::StrokeKind::Inside,
        );
        if selected {
            selected_swatch_overlay(&p, r);
        }
        if resp.clicked() && !selected {
            clicked_pref = Some(pref);
        }
        let _ = resp.on_hover_text(pref.label());
    }
    if let Some(pref) = clicked_pref {
        app.apply_theme_preference(ui.ctx(), pref);
    }
    ui.add_space(16.0);
}

fn custom_theme_banner(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    const H: f32 = 120.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, H), Sense::hover());
    let p = ui.painter().clone();
    // UPSEL banner surface: rounded 16px purple/blurple gradient.
    let top = Color32::from_rgb(0x45, 0x3b, 0x7a);
    let bottom = Color32::from_rgb(0x27, 0x25, 0x3a);
    theme::rounded_vertical_stops(&p, rect, 16.0, &[(0.0, top), (1.0, bottom)]);
    p.rect_stroke(
        rect,
        16.0,
        egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
        eframe::epaint::StrokeKind::Inside,
    );

    // Left illustration tile.
    let art = Rect::from_min_size(
        Pos2::new(rect.left() + 24.0, rect.center().y - 28.0),
        Vec2::splat(56.0),
    );
    p.rect_filled(art, 14.0, Color32::from_rgb(0x59, 0x50, 0x9c));
    crate::official_icons::draw_named_at(
        &p,
        "paint_palette",
        art.center(),
        30.0,
        Color32::from_rgb(0xec, 0xe9, 0xff),
    );

    let title_x = art.right() + 20.0;
    let button_label = "Try it out";
    let bw = button_w(&p, button_label);
    let btn = Rect::from_min_size(
        Pos2::new(rect.right() - 24.0 - bw, rect.center().y - 16.0),
        Vec2::new(bw, 32.0),
    );
    let title_w = (btn.left() - 16.0 - title_x).max(80.0);
    p.text(
        Pos2::new(title_x, rect.top() + 34.0),
        Align2::LEFT_CENTER,
        "Make your Discord look juuusst right",
        FontId::proportional(20.0),
        Color32::from_rgb(0xf2, 0xf3, 0xf5),
    );
    let desc = "Create your own custom theme to make Discord uniquely yours. Only with Nitro.";
    let desc_color = Color32::from_rgb(0xc5, 0xc6, 0xca);
    let galley = p.layout(
        desc.to_string(),
        FontId::proportional(14.0),
        desc_color,
        title_w,
    );
    p.galley(Pos2::new(title_x, rect.top() + 52.0), galley, desc_color);
    let resp = ui
        .interact(btn, Id::new("appearance-custom-theme-banner-btn"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    draw_button(
        ui.ctx(),
        &p,
        btn,
        button_label,
        ButtonKind::Brand,
        resp.hovered(),
        resp.is_pointer_button_down_on(),
    );
    if resp.clicked() {
        info_toast(app, "Custom Themes are a Nitro feature.");
    }
    ui.add_space(40.0);
}

fn color_themes_section(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    // Header: title + palette icon, subtitle `body-sm/normal text-subtle`.
    {
        let p = ui.painter().clone();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
        let title = "Color Themes";
        let font = FontId::proportional(16.0);
        let tw = theme::measure(&p, title, font.clone()).x;
        let color = theme::palette().text_default;
        p.text(
            Pos2::new(rect.left(), rect.top() + 11.0),
            Align2::LEFT_CENTER,
            title,
            font,
            color,
        );
        crate::official_icons::draw_named_at(
            &p,
            "paint_palette",
            Pos2::new(rect.left() + tw + 10.0, rect.top() + 11.0),
            16.0,
            theme::palette().text_strong,
        );
    }
    let subtitle = "Make Discord yours. Only with Nitro.";
    {
        let p = ui.painter().clone();
        let galley = p.layout(
            subtitle.to_string(),
            FontId::proportional(14.0),
            theme::palette().text_subtle,
            width,
        );
        let h = galley.size().y;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
        p.galley(rect.min, galley, theme::palette().text_subtle);
    }
    ui.add_space(24.0);

    const SIZE: f32 = 48.0;
    const GAP: f32 = 8.0;
    let item_count = 1 + GRADIENT_PRESETS.len(); // custom tile + presets
    let per_row = (((width + GAP) / (SIZE + GAP)).floor() as usize).max(1);
    let rows = item_count.div_ceil(per_row);
    let total_h = rows as f32 * SIZE + rows.saturating_sub(1) as f32 * GAP;
    let (block, _) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::hover());
    let p = ui.painter().clone();
    let mut clicked: Option<&'static str> = None;

    for i in 0..item_count {
        let col = i % per_row;
        let row = i / per_row;
        let r = Rect::from_min_size(
            Pos2::new(
                block.left() + col as f32 * (SIZE + GAP),
                block.top() + row as f32 * (SIZE + GAP),
            ),
            Vec2::splat(SIZE),
        );
        let resp = ui
            .interact(
                r,
                Id::new(("appearance-color-theme-swatch", i)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if i == 0 {
            // Custom theme tile: gradient border (#B473F5 -> #E292AA) + palette.
            theme::rounded_vertical_stops(
                &p,
                r,
                8.0,
                &[
                    (0.0, Color32::from_rgb(0xb4, 0x73, 0xf5)),
                    (0.0, Color32::from_rgb(0xb4, 0x73, 0xf5)),
                    (1.0, Color32::from_rgb(0xe2, 0x92, 0xaa)),
                ],
            );
            let inner = r.shrink(2.0);
            p.rect_filled(inner, 6.0, theme::palette().background_surface_high);
            crate::official_icons::draw_named_at(
                &p,
                "paint_palette",
                r.center(),
                24.0,
                theme::palette().text_strong,
            );
            if resp.clicked() {
                clicked = Some("custom");
            }
            let _ = resp.on_hover_text("Custom Theme");
        } else {
            let preset = &GRADIENT_PRESETS[i - 1];
            let stops: Vec<(f32, Color32)> = preset
                .colors
                .iter()
                .map(|&(rgb, stop)| (stop / 100.0, theme::c(rgb)))
                .collect();
            theme::rounded_vertical_stops(&p, r, 8.0, &stops);
            if resp.clicked() {
                clicked = Some(preset.name);
            }
            let _ = resp.on_hover_text(preset.name);
        }
    }
    if let Some(name) = clicked {
        if name == "custom" {
            info_toast(app, "Custom Themes are a Nitro feature.");
        } else {
            info_toast(app, &format!("{name} is a Nitro Color Theme."));
        }
    }
    ui.add_space(40.0);
}

fn appearance_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Theme", None);

    // ── Same as Device Theme ────────────────────────────────────────────────
    let same_pref = app.store.theme_preference == theme::ThemePreference::System;
    let mut same_as_device = same_pref;
    if toggle_row(
        ui,
        width,
        "Same as Device Theme",
        Some("Match your device's light or dark mode."),
        &mut same_as_device,
        false,
    ) {
        let new_pref = if same_as_device {
            theme::ThemePreference::System
        } else if theme::system_prefers_dark() {
            theme::ThemePreference::Dark
        } else {
            theme::ThemePreference::Light
        };
        app.apply_theme_preference(ui.ctx(), new_pref);
    }

    // ── Default Themes ──────────────────────────────────────────────────────
    default_theme_swatches(app, ui, width);

    // ── Dark sidebar (only when Light is active) ────────────────────────────
    let resolved_base = app
        .store
        .theme_preference
        .base(theme::system_prefers_dark());
    if resolved_base == theme::ThemeBase::Light {
        let mut dark_sidebar = app.store.dark_sidebar;
        if toggle_row(ui, width, "Dark sidebar", None, &mut dark_sidebar, false) {
            app.store.dark_sidebar = dark_sidebar;
            app.save_ui_preferences();
            let ctx = ui.ctx().clone();
            app.refresh_theme(&ctx);
        }
    }

    // ── Custom Themes upsell + Color Themes Nitro swatches ──────────────────
    custom_theme_banner(app, ui, width);
    color_themes_section(app, ui, width);

    // ── Sync toggles ────────────────────────────────────────────────────────
    let mut sync_theme = app.store.sync_theme_across_devices;
    if toggle_row(
        ui,
        width,
        "Sync theme across my devices",
        None,
        &mut sync_theme,
        false,
    ) {
        app.store.sync_theme_across_devices = sync_theme;
        app.save_ui_preferences();
    }
    let mut sync_profile = app.store.sync_profile_theme;
    if toggle_row(
        ui,
        width,
        "Apply theme to other users' profiles",
        None,
        &mut sync_profile,
        false,
    ) {
        app.store.sync_profile_theme = sync_profile;
        app.save_ui_preferences();
    }

    // ── Related settings: Accessibility navigator ───────────────────────────
    let out = setting_row(
        ui,
        width,
        "Accessibility",
        Some("Change saturation of colors, enable high-contrast mode, and more."),
        RowLeading::None,
        &[TrailItem::IconButton(Icon::ChevronRight, "go-accessibility")],
        true,
    );
    if out.clicked() || out.action() == Some("go-accessibility") {
        app.store.settings_tab = "Accessibility".to_string();
    }

    divider(ui, width);

    // ── Messages (official Appearance page category below Theme) ────────────
    category(ui, width, "Messages", None);
    toggle_row(
        ui,
        width,
        "Show Members in Member List",
        Some("Show the member list on the right side of every server."),
        &mut app.store.members_visible,
        false,
    );
    toggle_row(
        ui,
        width,
        "Show DM Profile Panel",
        Some("Display a user's profile panel on the right side of direct messages."),
        &mut app.store.dm_profile_visible,
        false,
    );
    toggle_mock(
        ui,
        width,
        "appearance-reactions",
        "Show emoji reactions on messages",
        Some("Display reactions attached to messages in chat."),
        true,
        false,
    );
    let out = setting_row(
        ui,
        width,
        "Message Display",
        Some("Cozy keeps avatars beside each message group; Compact removes the extra spacing."),
        RowLeading::None,
        &[TrailItem::TextColored("Cozy", TEXT_SUBTLE())],
        true,
    );
    if out.clicked() {
        info_toast(app, "Aether uses the cozy message layout.");
    }
}

// ── Voice & Video ───────────────────────────────────────────────────────────

fn voice_video_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Voice", None);
    slider_row(ui, width, "Input Volume", &mut app.store.input_volume);
    slider_row(ui, width, "Output Volume", &mut app.store.output_volume);
    toggle_row(
        ui,
        width,
        "Self Mute",
        Some("Mute your microphone whenever you join a voice channel."),
        &mut app.store.self_mute,
        false,
    );
    toggle_row(
        ui,
        width,
        "Self Deafen",
        Some("Deafen yourself whenever you join a voice channel."),
        &mut app.store.self_deaf,
        false,
    );

    divider(ui, width);

    category(ui, width, "Input Mode", None);
    paragraph(
        ui,
        width,
        "Voice activity detects your voice automatically when you speak. Push-to-talk only transmits while you hold your Push-to-Talk key.",
        TEXT_SUBTLE(),
    );
    toggle_mock(
        ui,
        width,
        "voice-activity",
        "Voice Activity",
        Some("Automatically detect when you are speaking."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "push-to-talk",
        "Push to Talk",
        Some("Only transmit audio while holding your Push-to-Talk keybind."),
        false,
        false,
    );
    let out = setting_row(
        ui,
        width,
        "Input Sensitivity",
        Some("Automatically determine how sensitive your microphone is."),
        RowLeading::None,
        &[TrailItem::TextColored("Automatic", TEXT_SUBTLE())],
        false,
    );
    let _ = out;

    divider(ui, width);

    category(ui, width, "Advanced", None);
    toggle_mock(
        ui,
        width,
        "voice-noise-suppression",
        "Noise Suppression",
        Some("Reduce background noise from your microphone using Krisp."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "voice-echo-cancel",
        "Echo Cancellation",
        Some("Prevent your microphone from picking up audio from your speakers."),
        true,
        false,
    );
}

// ── Notifications ───────────────────────────────────────────────────────────

fn notifications_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Sounds", None);
    toggle_row(
        ui,
        width,
        "Suppress informational toast notifications",
        Some("Error toasts are always shown."),
        &mut app.store.suppress_toasts,
        false,
    );
    toggle_mock(
        ui,
        width,
        "notif-disable-sounds",
        "Disable All Notification Sounds",
        Some("Disables all notification sounds, including voice & video sound effects. Your individual sound preferences will be saved and restored if you turn this on."),
        false,
        false,
    );
    toggle_mock(
        ui,
        width,
        "notif-current-channel",
        "New Message in the channel I'm currently reading",
        Some("Play a sound when a new message arrives in the channel you're reading."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "notif-incoming-ring",
        "Incoming Ring",
        Some("Play a sound when someone calls you."),
        true,
        false,
    );

    divider(ui, width);

    category(ui, width, "Unread Badges", None);
    paragraph(
        ui,
        width,
        "Unread messages appear as a small pill on each server icon, and mentions show a red badge with the number of unread pings. Muted servers only show a subtle dot when they have unread mentions.",
        TEXT_SUBTLE(),
    );
    toggle_mock(
        ui,
        width,
        "notif-unread-badge",
        "Show unread badge on servers",
        Some("Display a count of unread mentions on server icons in the server list."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "notif-taskbar-flash",
        "Flash taskbar when someone messages me",
        Some("Flash the taskbar icon when you receive a new Direct Message."),
        true,
        false,
    );
}

// ── Messaging Permissions ───────────────────────────────────────────────────

fn messaging_permissions_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(
        ui,
        width,
        "Who Can Message You",
        Some("Control who is able to send you Direct Messages and message requests."),
    );
    let out = setting_row(
        ui,
        width,
        "Direct Messages",
        Some("Everyone can send you a Direct Message. Messages from people you don't know go to Message Requests."),
        RowLeading::None,
        &[TrailItem::TextColored("Everyone", TEXT_SUBTLE())],
        true,
    );
    if out.clicked() {
        info_toast(app, "Message privacy settings are managed on discord.com.");
    }
    let out = setting_row(
        ui,
        width,
        "Message Requests",
        Some("People you don't share a server with can send you a message request. Requests from friends of friends are delivered directly."),
        RowLeading::None,
        &[TrailItem::TextColored("On", TEXT_SUBTLE())],
        true,
    );
    if out.clicked() {
        info_toast(app, "Message request settings are managed on discord.com.");
    }
    let out = setting_row(
        ui,
        width,
        "Server Messages",
        Some("Choose who can send you Direct Messages from servers you're in."),
        RowLeading::None,
        &[TrailItem::TextColored("Everyone", TEXT_SUBTLE())],
        true,
    );
    if out.clicked() {
        info_toast(app, "Server message permissions are managed on discord.com.");
    }

    divider(ui, width);

    category(ui, width, "Message Requests", None);
    toggle_mock(
        ui,
        width,
        "msg-req-filter",
        "Filter explicit media from message requests",
        Some("Automatically hide images that may contain explicit content in message requests."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "msg-req-spam",
        "Filter likely spam from message requests",
        Some("Automatically move message requests that look like spam into a separate folder."),
        true,
        false,
    );
}

// ── Nitro ───────────────────────────────────────────────────────────────────

fn nitro_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(
        ui,
        width,
        "Nitro",
        Some("Nitro is a subscription that unlocks perks across Discord, including bigger uploads, custom emoji and HD streaming."),
    );
    let out = setting_row(
        ui,
        width,
        "Subscription",
        Some("You don't have an active Nitro subscription."),
        RowLeading::None,
        &[TrailItem::Button("Subscribe", ButtonKind::Brand, "nitro-subscribe")],
        false,
    );
    if out.action() == Some("nitro-subscribe") {
        info_toast(app, "Nitro subscriptions are managed on discord.com.");
    }
    let out = setting_row(
        ui,
        width,
        "Nitro Perks",
        Some("Custom emoji, 500 MB uploads, HD streaming, profile themes and more."),
        RowLeading::None,
        &[],
        true,
    );
    if out.clicked() {
        info_toast(app, "Nitro perks are available with an active subscription.");
    }

    divider(ui, width);

    category(ui, width, "Gifting", None);
    let out = setting_row(
        ui,
        width,
        "Gift Nitro",
        Some("Give the gift of Nitro to a friend."),
        RowLeading::None,
        &[TrailItem::Button("Gift Nitro", ButtonKind::Secondary, "nitro-gift")],
        false,
    );
    if out.action() == Some("nitro-gift") {
        info_toast(app, "Gifting Nitro is managed on discord.com.");
    }
}

// ── Server Boost ────────────────────────────────────────────────────────────

fn server_boost_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(
        ui,
        width,
        "Server Boost",
        Some("Boosts help servers unlock extra perks like higher audio quality, more emoji slots and a custom vanity URL."),
    );
    let out = setting_row(
        ui,
        width,
        "Boost Inventory",
        Some("You don't have any boosts in your inventory."),
        RowLeading::None,
        &[TrailItem::Button("Boost a Server", ButtonKind::Brand, "boost-server")],
        false,
    );
    if out.action() == Some("boost-server") {
        info_toast(app, "Boosting a server is managed on discord.com.");
    }

    divider(ui, width);

    category(ui, width, "Boost Perks", None);
    info_row(
        ui,
        width,
        "Boost Level",
        Some("Servers reach new levels as members boost them."),
        &[TrailItem::TextColored("0 / 2", TEXT_SUBTLE())],
    );
    info_row(
        ui,
        width,
        "Your Boosts",
        Some("Boosts you've applied to servers appear here."),
        &[TrailItem::TextColored("0", TEXT_SUBTLE())],
    );
}

// ── Subscriptions ───────────────────────────────────────────────────────────

fn subscriptions_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Subscriptions", None);
    info_row(
        ui,
        width,
        "Active Subscriptions",
        Some("You don't have any active subscriptions."),
        &[],
    );
    info_row(
        ui,
        width,
        "Subscription Credit",
        Some("Credit you can apply toward future purchases."),
        &[TrailItem::TextColored("$0.00", TEXT_SUBTLE())],
    );

    divider(ui, width);

    category(ui, width, "Billing", None);
    let out = setting_row(
        ui,
        width,
        "Payment Methods",
        Some("Manage the payment methods used for subscriptions and purchases."),
        RowLeading::None,
        &[TrailItem::Button("Manage", ButtonKind::Secondary, "subs-payment")],
        false,
    );
    if out.action() == Some("subs-payment") {
        info_toast(app, "Payment methods are managed on discord.com.");
    }
}

// ── Gift Inventory ──────────────────────────────────────────────────────────

fn gift_inventory_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(
        ui,
        width,
        "Gift Inventory",
        Some("Gifts you've received or purchased that haven't been redeemed yet will appear here."),
    );
    let out = setting_row(
        ui,
        width,
        "No gifts in your inventory",
        Some("Once you receive a gift, you can redeem it here or share it with a friend."),
        RowLeading::None,
        &[TrailItem::Button("Redeem Gift", ButtonKind::Secondary, "gift-redeem")],
        false,
    );
    if out.action() == Some("gift-redeem") {
        info_toast(app, "Gift codes can be redeemed in the official Discord client.");
    }
}

// ── Billing ─────────────────────────────────────────────────────────────────

fn billing_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Payment Methods", None);
    let out = setting_row(
        ui,
        width,
        "No payment methods",
        Some("Add a payment method to make purchases and manage subscriptions."),
        RowLeading::None,
        &[TrailItem::Button("Add Payment Method", ButtonKind::Secondary, "add-payment")],
        false,
    );
    if out.action() == Some("add-payment") {
        info_toast(app, "Adding a payment method is managed on discord.com.");
    }

    divider(ui, width);

    category(ui, width, "Billing History", None);
    info_row(
        ui,
        width,
        "No invoices",
        Some("Your past invoices and receipts will be listed here."),
        &[],
    );
}

// ── Accessibility ───────────────────────────────────────────────────────────

fn accessibility_panel(_app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Visual", None);
    toggle_mock(
        ui,
        width,
        "a11y-reduce-motion",
        "Reduce Motion",
        Some("Reduce the amount of animation and motion in the app."),
        false,
        false,
    );
    toggle_mock(
        ui,
        width,
        "a11y-contrast",
        "High Contrast",
        Some("Increase contrast between colors throughout Discord."),
        false,
        false,
    );
    toggle_mock(
        ui,
        width,
        "a11y-links",
        "Always Show Link Underlines",
        Some("Underline links in messages and panels at all times."),
        false,
        false,
    );
    toggle_mock(
        ui,
        width,
        "a11y-system-colors",
        "Use System Colors",
        Some("Use the accent color from your operating system where available."),
        false,
        false,
    );
    let out = setting_row(
        ui,
        width,
        "Saturation",
        Some("Adjust how saturated colors appear in Discord."),
        RowLeading::None,
        &[TrailItem::TextColored("100%", TEXT_SUBTLE())],
        false,
    );
    let _ = out;

    divider(ui, width);

    category(ui, width, "Keyboard & Screen Reader", None);
    toggle_mock(
        ui,
        width,
        "a11y-sticky-keys",
        "Sticky Keys",
        Some("Lets you press keyboard shortcuts one key at a time."),
        false,
        false,
    );
    toggle_mock(
        ui,
        width,
        "a11y-tts",
        "Text-to-Speech",
        Some("Play a voice reading of messages as they arrive."),
        false,
        false,
    );
    let out = setting_row(
        ui,
        width,
        "Text Size",
        Some("Scale the size of text across Discord."),
        RowLeading::None,
        &[TrailItem::TextColored("100%", TEXT_SUBTLE())],
        false,
    );
    let _ = out;
}

// ── Party Mode ──────────────────────────────────────────────────────────────

fn party_mode_panel(_app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(
        ui,
        width,
        "Party Mode",
        Some("Party Mode adds playful effects and sounds to your voice channel when something exciting happens."),
    );
    toggle_mock(
        ui,
        width,
        "party-enable",
        "Enable Party Mode",
        Some("Turn on Party Mode effects in voice channels and activities."),
        false,
        false,
    );
    toggle_mock(
        ui,
        width,
        "party-sounds",
        "Party Mode Sounds",
        Some("Play celebratory sound effects when Party Mode triggers."),
        true,
        false,
    );

    divider(ui, width);

    category(ui, width, "Effects", None);
    paragraph(
        ui,
        width,
        "When Party Mode is enabled, everyone in a voice channel sees confetti, emoji bursts and screen effects at the same time. You can turn it off at any time.",
        TEXT_SUBTLE(),
    );
}

// ── System (Keybinds) ───────────────────────────────────────────────────────

fn system_panel(_app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(
        ui,
        width,
        "Keyboard Shortcuts",
        Some("These shortcuts work anywhere in Aether unless you are typing in a text field."),
    );
    let shortcuts: [(&str, &[&str]); 9] = [
        ("Open Settings", &["Ctrl", ","]),
        ("Quick Switcher", &["Ctrl", "K"]),
        ("Search Messages", &["Ctrl", "F"]),
        ("Navigate Back", &["Alt", "Left"]),
        ("Navigate Forward", &["Alt", "Right"]),
        ("Close Settings / Menu", &["Esc"]),
        ("Toggle Mute", &["Ctrl", "Shift", "M"]),
        ("Toggle Deafen", &["Ctrl", "Shift", "D"]),
        ("Mark Channel as Read", &["Shift", "Esc"]),
    ];
    for (action, keys) in shortcuts {
        keybind_row(ui, width, action, keys);
    }

    divider(ui, width);

    category(ui, width, "System", None);
    toggle_mock(
        ui,
        width,
        "system-hardware-accel",
        "Hardware Acceleration",
        Some("Use your GPU to render Discord for smoother animations and lower CPU usage."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "system-minimize-tray",
        "Minimize to System Tray",
        Some("Keep Aether running in the system tray when you close the window."),
        false,
        false,
    );
}

// ── Language & Time ─────────────────────────────────────────────────────────

fn language_time_panel(_app: &mut AetherApp, ui: &mut Ui, width: f32) {
    let hour24 = mock_bool(ui.ctx(), "lang-24h", false);
    category(ui, width, "Language", None);
    // Static locale rows; buttons surface an info toast from inside setting_row.
    let out = setting_row(
        ui,
        width,
        "Language",
        Some("The language used for Discord's interface."),
        RowLeading::None,
        &[
            TrailItem::TextColored("English (US)", TEXT_SUBTLE()),
            TrailItem::Button("Change", ButtonKind::Secondary, "lang-change"),
        ],
        false,
    );
    let _ = out;

    divider(ui, width);

    category(ui, width, "Time", None);
    let time_text = if hour24 { "24-hour" } else { "12-hour" };
    let out = setting_row(
        ui,
        width,
        "Time Format",
        Some("Choose how timestamps are shown on messages and in the app."),
        RowLeading::None,
        &[
            TrailItem::TextColored(time_text, TEXT_SUBTLE()),
            TrailItem::Button("Change", ButtonKind::Secondary, "time-change"),
        ],
        false,
    );
    if out.action() == Some("time-change") {
        set_mock_bool(ui.ctx(), "lang-24h", !hour24);
    }
    info_row(
        ui,
        width,
        "Time Zone",
        Some("Timestamps are automatically shown in your local time zone."),
        &[TrailItem::TextColored("Automatic", TEXT_SUBTLE())],
    );
}

// ── Registered Games ────────────────────────────────────────────────────────

fn registered_games_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(
        ui,
        width,
        "Registered Games",
        Some("Add games to your library so you can show them on your profile and share your activity while playing."),
    );
    let out = setting_row(
        ui,
        width,
        "No registered games",
        Some("Once you add a game, it will appear here and you can toggle Game Activity for it."),
        RowLeading::None,
        &[TrailItem::Button("Add It!", ButtonKind::Secondary, "add-game")],
        false,
    );
    if out.action() == Some("add-game") {
        info_toast(app, "Adding a game is managed on discord.com.");
    }

    divider(ui, width);

    category(ui, width, "Detection", None);
    toggle_mock(
        ui,
        width,
        "games-detect",
        "Automatically detect games",
        Some("Let Discord scan the games running on your computer so you can register them."),
        true,
        false,
    );
}

// ── Activity Privacy ────────────────────────────────────────────────────────

fn activity_privacy_panel(_app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Activity Privacy", None);
    toggle_mock(
        ui,
        width,
        "activity-share-others",
        "Share your activity with others",
        Some("If you turn this off, your activity will not be sent to other people, and you will appear offline."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "activity-share-servers",
        "Share your activity with servers",
        Some("When this is on, your activity will be shared with servers you're in."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "activity-status-message",
        "Display current activity as a status message",
        Some("Show what you're playing or doing as your status message."),
        true,
        false,
    );

    divider(ui, width);

    category(ui, width, "Current Activity", None);
    info_row(
        ui,
        width,
        "Aether",
        Some("Playing"),
        &[TrailItem::TextColored("Active", TEXT_POSITIVE())],
    );
}

// ── Clips ───────────────────────────────────────────────────────────────────

fn clips_panel(_app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Clips", None);
    toggle_mock(
        ui,
        width,
        "clips-enable",
        "Enable Clips",
        Some("Allow the Clips feature to capture short gameplay moments so you can share them with friends."),
        true,
        false,
    );
    toggle_mock(
        ui,
        width,
        "clips-voice",
        "Allow voice to be recorded in Clips",
        Some("Allows your voice to be included when someone in the same voice channel uses Clips."),
        true,
        false,
    );

    divider(ui, width);

    category(ui, width, "Clip Settings", None);
    keybind_row(ui, width, "Create Clip", &["Ctrl", "F7"]);
    info_row(
        ui,
        width,
        "Clip Resolution",
        Some("Choose the resolution clips are captured at."),
        &[TrailItem::TextColored("Source", TEXT_SUBTLE())],
    );
    info_row(
        ui,
        width,
        "Clip Length",
        Some("Choose how long each clip is."),
        &[TrailItem::TextColored("30 seconds", TEXT_SUBTLE())],
    );
}

// ── Game Overlay ────────────────────────────────────────────────────────────

fn game_overlay_panel(_app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Game Overlay", None);
    toggle_mock(
        ui,
        width,
        "overlay-enable",
        "Enable in-game overlay",
        Some("The overlay lets you see Discord notifications, voice controls and text chat on top of games you play."),
        false,
        false,
    );

    divider(ui, width);

    category(ui, width, "Overlay Settings", None);
    toggle_mock(
        ui,
        width,
        "overlay-lock",
        "Automatically lock the overlay when I'm in game",
        Some("Prevent the overlay from being moved or closed while a game is running."),
        true,
        false,
    );
    info_row(
        ui,
        width,
        "Overlay Notification Position",
        Some("Where notifications appear on screen."),
        &[TrailItem::TextColored("Top Left", TEXT_SUBTLE())],
    );
    info_row(
        ui,
        width,
        "Overlay Keybind",
        Some("Show or hide the overlay while in game."),
        &[TrailItem::TextColored("Shift + `", TEXT_SUBTLE())],
    );
}

// ── Connected Apps ──────────────────────────────────────────────────────────

fn connected_apps_panel(app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(
        ui,
        width,
        "Authorized Apps",
        Some("These are the applications you have authorized to access your Discord account. You can revoke access at any time."),
    );
    let out = setting_row(
        ui,
        width,
        "No Authorized Apps",
        Some("Apps you authorize with Discord will show up here."),
        RowLeading::Icon(Icon::Link),
        &[],
        false,
    );
    let _ = out;

    divider(ui, width);

    category(
        ui,
        width,
        "Connections",
        Some("Connect your other accounts so they appear on your profile."),
    );
    let out = setting_row(
        ui,
        width,
        "Connect a new account",
        Some("Link a game console, streaming service or social account to your profile."),
        RowLeading::None,
        &[TrailItem::Button("Add Connection", ButtonKind::Secondary, "add-connection")],
        false,
    );
    if out.action() == Some("add-connection") {
        info_toast(app, "Connecting accounts is managed on discord.com.");
    }
}

// ── Developer ───────────────────────────────────────────────────────────────

fn developer_panel(_app: &mut AetherApp, ui: &mut Ui, width: f32) {
    category(ui, width, "Developer Options", None);
    toggle_mock(
        ui,
        width,
        "dev-mode",
        "Developer Mode",
        Some("Expose copy ID actions in context menus and extra debugging details across the app."),
        cfg!(debug_assertions),
        false,
    );
    toggle_mock(
        ui,
        width,
        "dev-test-mode",
        "Application Test Mode",
        Some("Surface extra diagnostics for commands and gateway events."),
        false,
        false,
    );
    info_row(
        ui,
        width,
        "API Base URL",
        Some("The Discord API endpoint Aether is configured to use."),
        &[TrailItem::TextColored("discord.com/api/v10", TEXT_SUBTLE())],
    );
}

// ── Account edit / confirmation modals ─────────────────────────────────────

const HARVEST_BACKENDS: [(&str, &str); 7] = [
    ("Account", "Account"),
    ("Analytics", "Your Activity"),
    ("Activities", "Activities"),
    ("Ads", "Ads"),
    ("Messages", "Messages"),
    ("Servers", "Servers"),
    ("Zendesk", "Support Tickets"),
];

/// Styled single-line modal input: 14px label above a 40px input (radius 8,
/// black 8% fill, 20% border, blurple 2px outline while focused).
#[allow(clippy::too_many_arguments)]
fn modal_text_field(
    ui: &mut Ui,
    x: f32,
    y: f32,
    w: f32,
    salt: &str,
    label: &str,
    value: &mut String,
    password: bool,
    placeholder: &str,
) {
    let p = ui.painter().clone();
    p.text(
        Pos2::new(x, y + 7.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        TEXT_SUBTLE(),
    );
    let rect = Rect::from_min_size(Pos2::new(x, y + 20.0), Vec2::new(w, 40.0));
    let id = Id::new(("account-modal-field", salt));
    let focused = ui.memory(|m| m.has_focus(id));
    theme::round_rect(&p, rect, 8.0, INPUT_BG());
    if focused {
        p.rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(2.0_f32, BLURPLE),
            eframe::epaint::StrokeKind::Inside,
        );
    } else {
        p.rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(1.0_f32, INPUT_BORDER()),
            eframe::epaint::StrokeKind::Inside,
        );
    }
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 12.0, rect.top() + 8.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 8.0),
    );
    ui.put(
        inner,
        egui::TextEdit::singleline(value)
            .id(id)
            .frame(false)
            .margin(Vec2::ZERO)
            .password(password)
            .font(FontId::proportional(16.0))
            .text_color(TEXT_DEFAULT())
            .hint_text(egui::RichText::new(placeholder).color(TEXT_MUTED()))
            .desired_width(inner.width()),
    );
}

fn account_modal(ui: &mut Ui, screen: Rect, app: &mut AetherApp, state: &mut SettingsState) {
    let p = ui.painter().clone();
    let kind = state.modal.kind;
    let pad = 24.0_f32;
    let card_w = 460.0_f32.min(screen.width() - 32.0);
    let content_w = card_w - pad * 2.0;
    let me = app.store.me.clone().unwrap_or_default();
    let email_step = state.modal.email_step;

    // Title / subtitle / warning copy per modal state.
    let (title, subtitle, subtitle_color, warning): (
        String,
        Option<String>,
        Color32,
        Option<String>,
    ) = match kind {
        AccountModalKind::Username => (
            "Change your username".into(),
            Some("Enter a new username and your existing password.".into()),
            TEXT_SUBTLE(),
            None,
        ),
        AccountModalKind::Password => (
            "Update your password".into(),
            Some("Enter your current password and a new password.".into()),
            TEXT_SUBTLE(),
            None,
        ),
        AccountModalKind::Email => match email_step {
            EmailFlowStep::Start => (
                "Verify email address".into(),
                Some(format!(
                    "We'll need to verify your old email address, {}, in order to change it. Lost access to your email? Please contact your email provider to regain access.",
                    me.email.as_deref().unwrap_or("your email")
                )),
                TEXT_SUBTLE(),
                None,
            ),
            EmailFlowStep::Code => (
                "Enter code".into(),
                Some("Check your email: we sent you a verification code. Enter it here to verify you're really you.".into()),
                TEXT_SUBTLE(),
                None,
            ),
            EmailFlowStep::NewEmail => (
                "Enter an email address".into(),
                Some("Enter a new email address and your existing password.".into()),
                TEXT_SUBTLE(),
                None,
            ),
        },
        AccountModalKind::Disable => (
            "Disable account".into(),
            None,
            TEXT_SUBTLE(),
            Some("Are you sure that you want to disable your account? This will immediately log you out and make your account inaccessible to anyone.".into()),
        ),
        AccountModalKind::Delete => (
            "Delete account".into(),
            None,
            TEXT_SUBTLE(),
            Some("Are you sure that you want to delete your account? This will immediately log you out of your account and you will not be able to log in again.".into()),
        ),
        AccountModalKind::Harvest => (
            "Submit Data Request".into(),
            Some("Select the data that you'd like to be included in your data package below. You can learn more about each of these selections here. Note that some selections, like Messages, may delay the delivery of your package, and it may take us up to 30 days to collect your data. We will send you an email to the address you registered with when the package is ready.".into()),
            TEXT_SUBTLE(),
            None,
        ),
        AccountModalKind::None => return,
    };

    let sub_font = FontId::proportional(14.0);
    let sub_galley = subtitle.as_ref().map(|s| {
        p.layout(s.clone(), sub_font.clone(), subtitle_color, content_w)
    });
    let sub_h = sub_galley
        .as_ref()
        .map(|g| 4.0 + g.size().y)
        .unwrap_or(0.0);

    // Warning box (critical confirmations).
    let warn_font = FontId::proportional(14.0);
    let warn_galley = warning
        .as_ref()
        .map(|w| p.layout(w.clone(), warn_font.clone(), TEXT_DESTRUCTIVE(), content_w - 40.0));
    let warn_h = warn_galley
        .as_ref()
        .map(|g| g.size().y + 20.0)
        .unwrap_or(0.0);

    // Fields: (label, placeholder, is_password)
    let mut fields: Vec<(&'static str, &'static str, bool)> = Vec::new();
    match kind {
        AccountModalKind::Username => {
            fields.push(("Username", "Username", false));
            fields.push(("Current Password", "", true));
        }
        AccountModalKind::Password => {
            fields.push(("Current Password", "", true));
            fields.push(("New Password", "", true));
            fields.push(("Confirm New Password", "", true));
        }
        AccountModalKind::Email => match email_step {
            EmailFlowStep::Start => {}
            EmailFlowStep::Code => {
                fields.push(("Verification Code", "", false));
            }
            EmailFlowStep::NewEmail => {
                fields.push(("Email", "you@example.com", false));
                fields.push(("Current Password", "", true));
            }
        },
        AccountModalKind::Disable | AccountModalKind::Delete => {
            fields.push(("Password", "", true));
        }
        AccountModalKind::Harvest | AccountModalKind::None => {}
    }

    let resend_h = if kind == AccountModalKind::Email && email_step == EmailFlowStep::Code {
        24.0
    } else {
        0.0
    };
    let error_text: Option<String> = match kind {
        AccountModalKind::Harvest => {
            state
                .modal
                .harvest_empty_error
                .then(|| "Please select at least one data type for your request".to_string())
        }
        _ => state.modal.error.clone(),
    };
    let error_h = if error_text.is_some() { 24.0 } else { 0.0 };
    let harvest_rows_h = if kind == AccountModalKind::Harvest {
        HARVEST_BACKENDS.len() as f32 * 34.0
    } else {
        0.0
    };

    // Height of the body between subtitle and buttons.
    let mut body_h = 0.0_f32;
    if warn_galley.is_some() {
        body_h += warn_h + 16.0;
    }
    body_h += fields.len() as f32 * (60.0 + 12.0);
    body_h += resend_h;
    body_h += harvest_rows_h;
    body_h += error_h;
    let card_h = pad + 32.0 + sub_h + 20.0 + body_h + 20.0 + 32.0 + pad;
    let card = Rect::from_center_size(screen.center(), Vec2::new(card_w, card_h));

    // Backdrop (blocks interaction with the rest of Settings).
    let backdrop = ui.interact(screen, Id::new("account-modal-backdrop"), Sense::click());
    p.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 160));
    if !state.modal.busy && backdrop.clicked() {
        let inside = ui
            .ctx()
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|pos| card.contains(pos));
        if !inside {
            state.modal = AccountModal::default();
            return;
        }
    }

    // Card.
    p.add(
        egui::epaint::Shadow {
            offset: [0, 12],
            blur: 24,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 61),
        }
        .as_shape(card, 12.0),
    );
    theme::round_rect(&p, card, 12.0, CONTENT_BG());
    p.rect_stroke(
        card,
        12.0,
        egui::Stroke::new(1.0_f32, BORDER_SUBTLE()),
        eframe::epaint::StrokeKind::Inside,
    );

    let cx = card.left() + pad;
    let mut y = card.top() + pad;
    p.text(
        Pos2::new(cx, y + 16.0),
        Align2::LEFT_CENTER,
        &title,
        FontId::proportional(24.0),
        TEXT_STRONG(),
    );
    y += 32.0;
    if let Some(g) = sub_galley {
        y += 4.0;
        let gh = g.size().y;
        p.galley(Pos2::new(cx, y), g, subtitle_color);
        y += gh;
    }
    y += 20.0;

    if let Some(g) = warn_galley {
        let box_rect = Rect::from_min_size(Pos2::new(cx, y), Vec2::new(content_w, warn_h));
        theme::round_rect(&p, box_rect, 8.0, CRITICAL_HOVER());
        // Warning icon: circle with exclamation.
        let ic = Pos2::new(box_rect.left() + 18.0, box_rect.top() + warn_h / 2.0);
        p.circle_stroke(ic, 9.0, egui::Stroke::new(1.8_f32, TEXT_DESTRUCTIVE()));
        p.text(
            ic,
            Align2::CENTER_CENTER,
            "!",
            FontId::proportional(13.0),
            TEXT_DESTRUCTIVE(),
        );
        p.galley(
            Pos2::new(box_rect.left() + 34.0, box_rect.top() + 10.0),
            g,
            TEXT_DESTRUCTIVE(),
        );
        y += warn_h + 16.0;
    }

    {
    let mut field_values: Vec<&mut String> = Vec::new();
    match kind {
        AccountModalKind::Username | AccountModalKind::Password => {
            field_values.push(&mut state.modal.field1);
            field_values.push(&mut state.modal.field2);
            if kind == AccountModalKind::Password {
                field_values.push(&mut state.modal.field3);
            }
        }
        AccountModalKind::Email => match email_step {
            EmailFlowStep::Start => {}
            EmailFlowStep::Code => field_values.push(&mut state.modal.field1),
            EmailFlowStep::NewEmail => {
                field_values.push(&mut state.modal.field1);
                field_values.push(&mut state.modal.field2);
            }
        },
        AccountModalKind::Disable | AccountModalKind::Delete => {
            field_values.push(&mut state.modal.field1)
        }
        _ => {}
    }
    for (i, (label, ph, is_pw)) in fields.iter().enumerate() {
        if let Some(val) = field_values.get_mut(i) {
            modal_text_field(
                ui,
                cx,
                y,
                content_w,
                &format!("{kind:?}-{email_step:?}-{i}"),
                label,
                val,
                *is_pw,
                ph,
            );
            y += 60.0 + 12.0;
        }
    }
    }

    // Email verification code: resend link.
    let mut resend_clicked = false;
    if kind == AccountModalKind::Email && email_step == EmailFlowStep::Code {
        let link = "Didn't receive a code or it expired? Resend it.";
        let font = FontId::proportional(14.0);
        let tw = theme::measure(&p, link, font.clone()).x.min(content_w);
        let hit = Rect::from_min_size(Pos2::new(cx, y + 1.0), Vec2::new(tw, 22.0));
        let resp = ui
            .interact(hit, Id::new("account-modal-resend"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        p.text(
            Pos2::new(cx, hit.center().y),
            Align2::LEFT_CENTER,
            link,
            font,
            if resp.hovered() { TEXT_STRONG() } else { TEXT_LINK() },
        );
        if resp.clicked() && !state.modal.busy {
            resend_clicked = true;
        }
        y += resend_h;
    }

    // Harvest category checkboxes.
    let mut harvest_toggled: Option<usize> = None;
    if kind == AccountModalKind::Harvest {
        for (i, (_value, label)) in HARVEST_BACKENDS.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(cx, y), Vec2::new(content_w, 34.0));
            let resp = ui
                .interact(row, Id::new(("harvest-option", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if resp.hovered() {
                theme::round_rect(&p, row, 6.0, HOVER_BG());
            }
            let cb = Rect::from_center_size(
                Pos2::new(row.left() + 12.0, row.center().y),
                Vec2::splat(20.0),
            );
            let checked = state.modal.harvest_selected[i];
            theme::round_rect(
                &p,
                cb,
                4.0,
                if checked { BLURPLE } else { INPUT_BG() },
            );
            p.rect_stroke(
                cb,
                4.0,
                egui::Stroke::new(
                    1.0_f32,
                    if checked { BLURPLE } else { INPUT_BORDER() },
                ),
                eframe::epaint::StrokeKind::Inside,
            );
            if checked {
                draw(
                    &p,
                    Icon::Check,
                    Rect::from_center_size(cb.center(), Vec2::splat(12.0)),
                    Color32::WHITE,
                    2.0,
                );
            }
            p.text(
                Pos2::new(row.left() + 34.0, row.center().y),
                Align2::LEFT_CENTER,
                *label,
                FontId::proportional(16.0),
                TEXT_DEFAULT(),
            );
            if resp.clicked() {
                harvest_toggled = Some(i);
            }
            y += 34.0;
        }
        if let Some(i) = harvest_toggled {
            state.modal.harvest_selected[i] = !state.modal.harvest_selected[i];
            if state.modal.harvest_selected.iter().any(|b| *b) {
                state.modal.harvest_empty_error = false;
            }
        }
    }

    if let Some(err) = &error_text {
        p.text(
            Pos2::new(cx, y + 4.0),
            Align2::LEFT_CENTER,
            err,
            FontId::proportional(14.0),
            if kind == AccountModalKind::Harvest {
                TEXT_DESTRUCTIVE()
            } else {
                TEXT_DESTRUCTIVE()
            },
        );
    }

    // Action buttons.
    let (primary_label, primary_kind) = match kind {
        AccountModalKind::Username | AccountModalKind::Password => ("Done", ButtonKind::Brand),
        AccountModalKind::Email => match email_step {
            EmailFlowStep::Start => ("Send Verification Code", ButtonKind::Brand),
            EmailFlowStep::Code => ("Next", ButtonKind::Brand),
            EmailFlowStep::NewEmail => ("Done", ButtonKind::Brand),
        },
        AccountModalKind::Disable => ("Disable Account", ButtonKind::CriticalPrimary),
        AccountModalKind::Delete => ("Delete Account", ButtonKind::CriticalPrimary),
        AccountModalKind::Harvest => ("Request My Data", ButtonKind::Brand),
        AccountModalKind::None => ("Done", ButtonKind::Brand),
    };
    let cancel_label = if kind == AccountModalKind::Harvest {
        "I've changed my mind"
    } else {
        "Cancel"
    };
    let pw = button_w(&p, primary_label);
    let cw = button_w(&p, cancel_label);
    let btn_y = card.bottom() - pad - 16.0;
    let primary_rect = Rect::from_min_size(
        Pos2::new(card.right() - pad - pw, btn_y - 16.0),
        Vec2::new(pw, 32.0),
    );
    let cancel_rect = Rect::from_min_size(
        Pos2::new(primary_rect.left() - 8.0 - cw, btn_y - 16.0),
        Vec2::new(cw, 32.0),
    );

    let primary_allowed = match kind {
        AccountModalKind::Disable | AccountModalKind::Delete => {
            !state.modal.field1.is_empty()
        }
        _ => true,
    };
    let mut cancel = false;
    let mut primary = false;

    if !state.modal.busy {
        let resp = ui
            .interact(cancel_rect, Id::new("account-modal-cancel"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        draw_button(
            ui.ctx(),
            &p,
            cancel_rect,
            cancel_label,
            ButtonKind::Secondary,
            resp.hovered(),
            resp.is_pointer_button_down_on(),
        );
        if resp.clicked() {
            cancel = true;
        }
    } else {
        draw_button(ui.ctx(), &p, cancel_rect, cancel_label, ButtonKind::Secondary, false, false);
    }
    if !state.modal.busy && primary_allowed {
        let resp = ui
            .interact(primary_rect, Id::new("account-modal-primary"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        draw_button(
            ui.ctx(),
            &p,
            primary_rect,
            primary_label,
            primary_kind,
            resp.hovered(),
            resp.is_pointer_button_down_on(),
        );
        if resp.clicked() {
            primary = true;
        }
    } else {
        draw_button(
            ui.ctx(),
            &p,
            primary_rect,
            if state.modal.busy { "Working..." } else { primary_label },
            primary_kind,
            false,
            false,
        );
        if !primary_allowed {
            // Dim disabled primary button.
            theme::round_rect(
                &p,
                primary_rect,
                8.0,
                Color32::from_rgba_unmultiplied(0x36, 0x37, 0x3e, 140),
            );
        }
    }

    if cancel {
        state.modal = AccountModal::default();
        return;
    }

    if resend_clicked {
        state.modal.error = None;
        if app.store.demo {
            app.store
                .push_toast(ToastKind::Info, "Verification code resent (demo)");
        } else {
            state.modal.busy = true;
            app.command(Command::SendEmailCode);
        }
        return;
    }

    if !primary {
        return;
    }

    // Primary action per modal.
    match kind {
        AccountModalKind::Username => {
            let username = state.modal.field1.trim().to_string();
            let password = state.modal.field2.clone();
            if username.is_empty() {
                state.modal.error = Some("Please enter a username.".into());
                return;
            }
            if app.store.demo {
                if let Some(me) = app.store.me.as_mut() {
                    me.username = username;
                }
                state.modal = AccountModal::default();
                app.store.push_toast(ToastKind::Success, "Username updated");
            } else {
                state.modal.busy = true;
                state.modal.error = None;
                app.command(Command::UpdateAccount {
                    kind: AccountUpdateKind::Username,
                    username: Some(username),
                    email: None,
                    email_token: None,
                    password: Some(password),
                    new_password: None,
                });
            }
        }
        AccountModalKind::Password => {
            let current = state.modal.field1.clone();
            let new = state.modal.field2.clone();
            let confirm = state.modal.field3.clone();
            if new.is_empty() {
                state.modal.error = Some("Your new password cannot be empty.".into());
                return;
            }
            if new != confirm {
                state.modal.error = Some("Passwords do not match!".into());
                return;
            }
            if app.store.demo {
                state.modal = AccountModal::default();
                app.store.push_toast(ToastKind::Success, "Password updated");
            } else {
                state.modal.busy = true;
                state.modal.error = None;
                app.command(Command::UpdateAccount {
                    kind: AccountUpdateKind::Password,
                    username: None,
                    email: None,
                    email_token: None,
                    password: Some(current),
                    new_password: Some(new),
                });
            }
        }
        AccountModalKind::Email => match email_step {
            EmailFlowStep::Start => {
                state.modal.busy = true;
                state.modal.error = None;
                if app.store.demo {
                    on_email_code_sent(ui.ctx());
                } else {
                    app.command(Command::SendEmailCode);
                }
            }
            EmailFlowStep::Code => {
                let code = state.modal.field1.trim().to_string();
                if code.is_empty() {
                    state.modal.error = Some("Please enter the code we emailed you.".into());
                    return;
                }
                if app.store.demo {
                    on_email_code_verified(ui.ctx(), "demo-email-token".into());
                } else {
                    state.modal.busy = true;
                    state.modal.error = None;
                    app.command(Command::VerifyEmailCode { code });
                }
            }
            EmailFlowStep::NewEmail => {
                let email = state.modal.field1.trim().to_string();
                let password = state.modal.field2.clone();
                let token = state.modal.email_token.clone();
                if email.is_empty() || !email.contains('@') {
                    state.modal.error = Some("Please enter a valid email address.".into());
                    return;
                }
                if app.store.demo {
                    if let Some(me) = app.store.me.as_mut() {
                        me.email = Some(email);
                        me.verified = false;
                    }
                    state.modal = AccountModal::default();
                    state.reveal_email = false;
                    app.store.push_toast(
                        ToastKind::Success,
                        "Email updated. Check your inbox to verify your new email.",
                    );
                } else {
                    state.modal.busy = true;
                    state.modal.error = None;
                    app.command(Command::UpdateAccount {
                        kind: AccountUpdateKind::Email,
                        username: None,
                        email: Some(email),
                        email_token: (!token.is_empty()).then_some(token),
                        password: Some(password),
                        new_password: None,
                    });
                }
            }
        },
        AccountModalKind::Disable | AccountModalKind::Delete => {
            let delete = kind == AccountModalKind::Delete;
            let password = state.modal.field1.clone();
            if app.store.demo {
                state.modal = AccountModal::default();
                app.store.push_toast(
                    ToastKind::Info,
                    if delete {
                        "Account deletion is disabled in demo mode"
                    } else {
                        "Account disabling is disabled in demo mode"
                    },
                );
            } else {
                state.modal.busy = true;
                state.modal.error = None;
                app.command(Command::RemoveAccount { password, delete });
            }
        }
        AccountModalKind::Harvest => {
            let selected: Vec<String> = HARVEST_BACKENDS
                .iter()
                .enumerate()
                .filter(|(i, _)| state.modal.harvest_selected[*i])
                .map(|(_, (value, _))| (*value).to_string())
                .collect();
            if selected.is_empty() {
                state.modal.harvest_empty_error = true;
                return;
            }
            if app.store.demo {
                state.modal = AccountModal::default();
                app.store.push_toast(
                    ToastKind::Success,
                    "Data request submitted. We'll email you when your data package is ready.",
                );
            } else {
                state.modal.busy = true;
                state.modal.harvest_empty_error = false;
                app.command(Command::RequestDataHarvest { backends: selected });
            }
        }
        AccountModalKind::None => {}
    }
}

// ── Log Out confirmation dialog ─────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DialogAction {
    None,
    Cancel,
    Confirm,
}

/// Centered confirmation modal (`Log Out` / `Are you sure you want to
/// logout?`), rendered inside the settings overlay's Area so it sits above
/// everything else. Returns the button chosen this frame.
fn logout_dialog(ui: &mut Ui, screen: Rect) -> DialogAction {
    let p = ui.painter().clone();
    let card_w = 440.0_f32.min(screen.width() - 32.0);
    let title_h = 32.0_f32;
    let sub = "Are you sure you want to logout?";
    let sub_font = FontId::proportional(14.0);
    let sub_galley = p.layout(
        sub.to_string(),
        sub_font.clone(),
        TEXT_SUBTLE(),
        card_w - 48.0,
    );
    let sub_h = sub_galley.size().y;
    let card_h = 24.0 + title_h + 8.0 + sub_h + 24.0 + 32.0 + 24.0;
    let card = Rect::from_center_size(screen.center(), Vec2::new(card_w, card_h));

    // Dim backdrop, swallowing all clicks behind the dialog.
    let back = ui.interact(screen, Id::new("settings-logout-backdrop"), Sense::click());
    p.rect_filled(screen, 0.0, Color32::from_rgba_premultiplied(0, 0, 0, 160));

    theme::round_rect(&p, card, 12.0, CONTENT_BG());
    p.rect_stroke(
        card,
        12.0,
        egui::Stroke::new(1.0_f32, BORDER_SUBTLE()),
        eframe::epaint::StrokeKind::Inside,
    );

    p.text(
        Pos2::new(card.left() + 24.0, card.top() + 24.0 + title_h / 2.0),
        Align2::LEFT_CENTER,
        "Log Out",
        FontId::proportional(24.0),
        TEXT_STRONG(),
    );
    p.galley(
        Pos2::new(card.left() + 24.0, card.top() + 24.0 + title_h + 8.0),
        sub_galley,
        TEXT_SUBTLE(),
    );

    let btn_y = card.bottom() - 24.0 - 16.0;
    let mut action = DialogAction::None;

    // Confirm (brand) + Cancel (secondary), right-aligned, 8px gap.
    let logout_w = button_w(&p, "Log Out");
    let cancel_w = button_w(&p, "Cancel");
    let logout_rect = Rect::from_min_size(
        Pos2::new(card.right() - 24.0 - logout_w, btn_y - 16.0),
        Vec2::new(logout_w, 32.0),
    );
    let cancel_rect = Rect::from_min_size(
        Pos2::new(logout_rect.left() - 8.0 - cancel_w, btn_y - 16.0),
        Vec2::new(cancel_w, 32.0),
    );

    // The dialog's own widgets are created after the backdrop, so they win
    // pointer hits; guard against backdrop clicks leaking through.
    let cancel_resp = ui
        .interact(cancel_rect, Id::new("settings-logout-cancel"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    draw_button(
        ui.ctx(),
        &p,
        cancel_rect,
        "Cancel",
        ButtonKind::Secondary,
        cancel_resp.hovered(),
        cancel_resp.is_pointer_button_down_on(),
    );
    if cancel_resp.clicked() {
        action = DialogAction::Cancel;
    }
    let confirm_resp = ui
        .interact(logout_rect, Id::new("settings-logout-confirm"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    draw_button(
        ui.ctx(),
        &p,
        logout_rect,
        "Log Out",
        ButtonKind::Brand,
        confirm_resp.hovered(),
        confirm_resp.is_pointer_button_down_on(),
    );
    if confirm_resp.clicked() {
        action = DialogAction::Confirm;
    }

    if action == DialogAction::None && back.clicked() {
        let inside = ui
            .ctx()
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|pos| card.contains(pos));
        if !inside {
            action = DialogAction::Cancel;
        }
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_pages() -> Vec<Page> {
        let mut v = vec![Page::Developer];
        for s in SECTIONS.iter() {
            v.extend_from_slice(s.items);
        }
        v
    }

    #[test]
    fn tab_labels_round_trip_and_aliases_resolve() {
        for page in all_pages() {
            assert_eq!(
                Page::from_store(page.label()),
                page,
                "label should round-trip: {}",
                page.label()
            );
            // The debug harness passes tabs with underscores instead of spaces.
            assert_eq!(
                Page::from_store(&page.label().replace(' ', "_")),
                page,
                "underscored label should resolve: {}",
                page.label()
            );
            assert_eq!(
                Page::from_store(&page.label().to_ascii_lowercase()),
                page,
                "lowercase label should resolve: {}",
                page.label()
            );
        }

        // Legacy Aether / official tab names must keep opening the same page.
        let aliases = [
            ("My Account", Page::Account),
            ("Privacy & Safety", Page::DataPrivacy),
            ("Privacy", Page::DataPrivacy),
            ("Data and Privacy", Page::DataPrivacy),
            ("Notification Settings", Page::Notifications),
            ("Connections", Page::ConnectedApps),
            ("Connected Accounts", Page::ConnectedApps),
            ("Keybinds", Page::System),
            ("Keybinds & System", Page::System),
            ("Voice", Page::VoiceVideo),
            ("Voice and Video", Page::VoiceVideo),
            ("Boost", Page::ServerBoost),
            ("Gift", Page::GiftInventory),
            ("Overlay", Page::GameOverlay),
        ];
        for (raw, expected) in aliases {
            assert_eq!(Page::from_store(raw), expected, "alias {raw}");
        }
        // Unknown tabs fall back to Account (the official default panel).
        assert_eq!(Page::from_store("nonsense"), Page::Account);
        assert_eq!(Page::default(), Page::Account);
    }

    #[test]
    fn sidebar_sections_match_official_tree() {
        // General, Billing, Experience, Games & Apps — in that order.
        assert_eq!(SECTIONS.len(), 4);
        assert_eq!(SECTIONS[0].title, None); // General: hideTitle
        assert_eq!(
            SECTIONS[0].items,
            &[
                Page::Account,
                Page::DataPrivacy,
                Page::MessagingPermissions,
                Page::Notifications
            ]
        );
        assert_eq!(SECTIONS[1].title, Some("Billing"));
        assert_eq!(
            SECTIONS[1].items,
            &[
                Page::Nitro,
                Page::ServerBoost,
                Page::Subscriptions,
                Page::GiftInventory,
                Page::Billing
            ]
        );
        assert_eq!(SECTIONS[2].title, Some("Experience"));
        assert_eq!(
            SECTIONS[2].items,
            &[
                Page::VoiceVideo,
                Page::Appearance,
                Page::Accessibility,
                Page::PartyMode,
                Page::System,
                Page::LanguageTime
            ]
        );
        assert_eq!(SECTIONS[3].title, Some("Games & Apps"));
        assert_eq!(
            SECTIONS[3].items,
            &[
                Page::RegisteredGames,
                Page::ActivityPrivacy,
                Page::Clips,
                Page::GameOverlay,
                Page::ConnectedApps
            ]
        );
        // Log Out lives in the untitled Other section, never inside a titled one.
        for s in SECTIONS.iter() {
            assert!(!s.items.is_empty());
        }
    }

    #[test]
    fn page_labels_match_official_names() {
        assert_eq!(Page::Account.label(), "Account");
        assert_eq!(Page::DataPrivacy.label(), "Data & Privacy");
        assert_eq!(Page::MessagingPermissions.label(), "Messaging Permissions");
        assert_eq!(Page::VoiceVideo.label(), "Voice & Video");
        assert_eq!(Page::System.label(), "System");
        assert_eq!(Page::LanguageTime.label(), "Language & Time");
        assert_eq!(Subpage::Mfa.title(), "Multi-Factor Authentication");
        assert_eq!(Subpage::Devices.title(), "Logged-in Devices");
    }

    #[test]
    fn account_copy_matches_official_strings() {
        assert_eq!(masked_email(false), "a********@example.com");
        assert_eq!(masked_email(true), "aetherian@example.com");
        let lines = version_lines();
        assert_eq!(lines[0], "stable 698700 (9e6c9dd)");
        assert_eq!(lines[2], "Build Override: N/A");
    }

    #[test]
    fn search_haystacks_cover_page_title_and_synonyms() {
        for page in all_pages() {
            let q = page.label().to_ascii_lowercase();
            assert!(
                page.matches_query(&q),
                "page {} should match its own title",
                page.label()
            );
        }
        assert!(Page::Account.matches_query("2fa"));
        assert!(Page::Account.matches_query("logged-in devices"));
        assert!(Page::DataPrivacy.matches_query("privacy"));
        assert!(Page::ConnectedApps.matches_query("connections"));
        assert!(Page::VoiceVideo.matches_query("voice"));
        assert!(!Page::Account.matches_query("zzzzzz"));
    }

    #[test]
    fn popup_geometry_matches_portal_layout() {
        let screen = Rect::from_min_size(Pos2::new(0.0, 32.0), Vec2::new(1400.0, 860.0));
        let wide = popup_rect(screen, false);
        assert_eq!(wide.width(), 1320.0);
        assert_eq!(wide.height(), 780.0);
        assert_eq!(wide.center(), screen.center());
        // Buttons stay below the custom title bar.
        assert!(wide.top() >= 32.0 + 40.0);
        // Ultrawide windows cap the popup at 1400px.
        let ultrawide_screen =
            Rect::from_min_size(Pos2::new(0.0, 32.0), Vec2::new(2560.0, 1400.0));
        assert_eq!(popup_rect(ultrawide_screen, false).width(), 1400.0);
        // <=1080px uses the full-bleed compact presentation.
        let narrow = Rect::from_min_size(Pos2::new(0.0, 32.0), Vec2::new(900.0, 700.0));
        assert_eq!(popup_rect(narrow, true), narrow);
    }

    #[test]
    fn standing_state_copy_and_masks() {
        assert_eq!(standing_state_info(AccountStanding::ALL_GOOD).0, "All good");
        assert_eq!(standing_state_info(AccountStanding::LIMITED).0, "Limited");
        assert_eq!(
            standing_state_info(AccountStanding::VERY_LIMITED).0,
            "Very limited"
        );
        assert_eq!(standing_state_info(AccountStanding::AT_RISK).0, "At risk");
        assert_eq!(standing_state_info(AccountStanding::SUSPENDED).0, "Suspended");
        assert_eq!(mask_phone("15551236073", false), "*******6073");
        assert_eq!(mask_phone("15551236073", true), "15551236073");
        assert_eq!(
            mask_email_addr("jolly@proton.me", false),
            "j****@proton.me"
        );
        assert_eq!(
            mask_email_addr("jolly@proton.me", true),
            "jolly@proton.me"
        );
    }
}
