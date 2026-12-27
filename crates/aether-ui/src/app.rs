//! `AetherApp`: eframe application root. Owns the store, the net handle,
//! the texture store, and routes events → store mutations each frame.
//!
//! The UI thread never blocks: all HTTP, WebSocket and image-decode work
//! happens on background threads/tasks and arrives via flume channels.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Color32, Context, TextureHandle, TextureOptions};
use eframe::epaint::ColorImage;

use aether_models::Message;
use aether_net::{AccountUpdateKind, Command, GatewayState, LoginEvent, QrEvent, ToastKind, UiEvent};

use crate::demo;
use crate::store::{qr_event_into_login, Mode, Store};
use crate::textures::TextureStore;
use crate::theme;
use crate::toasts;
use crate::views;

use aether_auth::page_login::{self, PageLogin};
use aether_net::rest::PageAnswer;

/// A place in the navigation history (the official client's back/forward
/// buttons walk through visited channels, DMs, guilds and Home).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NavLoc {
    pub guild: Option<u64>,
    pub channel: Option<u64>,
}

pub struct AetherApp {
    pub ctx: Context,
    pub net: aether_net::Net,
    pub store: Store,
    pub textures: TextureStore,
    pub demo_ticker: Option<demo::Ticker>,
    pub qr_texture: Option<TextureHandle>,
    pub composer_focused: bool,
    pub search_focused: bool,
    pub loading: HashSet<u64>,
    /// Guilds we've already asked the gateway for a full member list.
    pub members_requested: HashSet<u64>,
    /// True while the channel auto-picked for a guild hasn't loaded yet, so a
    /// permission failure can fall through to the next readable channel.
    pending_channel_fallback: bool,
    /// Navigation history for the title-bar back/forward buttons.
    pub nav_back: Vec<NavLoc>,
    pub nav_forward: Vec<NavLoc>,
    /// "Add a Server" (join via invite) modal state.
    pub add_server_open: bool,
    pub add_server_code: String,
    pub add_server_busy: bool,
    pub add_server_error: Option<String>,
    /// Anti-abuse client-side cooldowns: Discord flags accounts that send
    /// friend requests or join servers in rapid succession.
    last_friend_request: Option<std::time::Instant>,
    last_join_attempt: Option<std::time::Instant>,
    /// "Create Thread" modal state (standalone thread or started from a
    /// message via the hover toolbar).
    pub new_thread_open: bool,
    pub new_thread_name: String,
    pub new_thread_parent: Option<u64>,
    pub new_thread_guild: Option<u64>,
    pub new_thread_from_message: Option<u64>,
    pub new_thread_busy: bool,
    pub new_thread_error: Option<String>,
    /// Composer @mention / #channel autocomplete selection state.
    pub ac_index: usize,
    pub ac_key: String,
    pub ac_dismissed: Option<String>,
    /// RustCord-style embedded login page (child WebView of the main window).
    login_page: Option<PageLogin>,
    login_page_failed: bool,
    login_tick: std::time::Instant,
    /// Guild-rail hover state from the previous frame (see the rail view).
    pub rail_hover: crate::views::guild_sidebar::RailHover,
    /// Official Discord splash window shown during startup (`Mode::Splash`).
    splash: Option<views::splash::SplashState>,
    /// Mode to enter once the splash finishes (Login, or Main when a stored
    /// session is being restored).
    splash_next: Mode,
    /// Official Discord full-window app-boot / connecting screen
    /// (`Mode::Loading`), shown after the splash and before Login/Main.
    loading_screen: Option<views::loading::LoadingState>,
    /// Mode to enter once the loading screen has faded out.
    loading_next: Mode,
}

impl AetherApp {
    fn load_ui_preferences_into(store: &mut Store) {
        let v = theme::load_ui_settings();
        if let Some(pref) = v
            .get("theme")
            .and_then(|x| x.as_str())
            .and_then(theme::ThemePreference::from_key)
        {
            store.theme_preference = pref;
        }
        if let Some(b) = v.get("dark_sidebar").and_then(|x| x.as_bool()) {
            store.dark_sidebar = b;
        }
        if let Some(b) = v.get("sync_theme_across_devices").and_then(|x| x.as_bool()) {
            store.sync_theme_across_devices = b;
        }
        if let Some(b) = v.get("sync_profile_theme").and_then(|x| x.as_bool()) {
            store.sync_profile_theme = b;
        }
        if let Some(arr) = v.get("reaction_frecency").and_then(|x| x.as_array()) {
            let mut entries: Vec<crate::store::ReactionFrecencyEntry> = arr
                .iter()
                .filter_map(|e| {
                    let key = e.get("key")?.as_str()?.to_string();
                    if key.is_empty() {
                        return None;
                    }
                    Some(crate::store::ReactionFrecencyEntry {
                        key,
                        score: e.get("score").and_then(|x| x.as_f64()).unwrap_or(0.0),
                        uses: e.get("uses").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                    })
                })
                .collect();
            entries.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            entries.truncate(100);
            store.reaction_frecency = entries;
        }
    }

    /// Persist the local UI preferences (Appearance theme + toggles + reaction
    /// frecency) to `%LOCALAPPDATA%\Aether\ui-settings.json`.
    pub fn save_ui_preferences(&self) {
        let v = serde_json::json!({
            "theme": self.store.theme_preference.as_key(),
            "dark_sidebar": self.store.dark_sidebar,
            "sync_theme_across_devices": self.store.sync_theme_across_devices,
            "sync_profile_theme": self.store.sync_profile_theme,
            "reaction_frecency": self
                .store
                .reaction_frecency
                .iter()
                .map(|e| serde_json::json!({
                    "key": e.key,
                    "score": e.score,
                    "uses": e.uses,
                }))
                .collect::<Vec<_>>(),
        });
        theme::save_ui_settings(&v);
    }

    /// Re-resolve the active theme from the store preference + OS setting and
    /// reinstall egui visuals. Views read `theme::palette()` every frame so a
    /// repaint applies the new palette everywhere.
    pub fn refresh_theme(&mut self, ctx: &egui::Context) {
        let base = self
            .store
            .theme_preference
            .base(theme::system_prefers_dark());
        theme::set_theme_base(base);
        theme::set_dark_sidebar(self.store.dark_sidebar && base == theme::ThemeBase::Light);
        theme::install(ctx);
        ctx.request_repaint();
    }

    pub fn apply_theme_preference(
        &mut self,
        ctx: &egui::Context,
        pref: theme::ThemePreference,
    ) {
        self.store.theme_preference = pref;
        self.save_ui_preferences();
        self.refresh_theme(ctx);
    }

    pub fn new(cc: &eframe::CreationContext<'_>, net: aether_net::Net, start_demo: bool) -> Self {
        let ctx = cc.egui_ctx.clone();

        let mut store = Store::default();
        Self::load_ui_preferences_into(&mut store);
        let debug_ui = std::env::var("AETHER_DEBUG_UI").unwrap_or_default();
        if let Some(t) = debug_ui
            .split(',')
            .find_map(|f| f.strip_prefix("theme="))
        {
            if let Some(pref) = theme::ThemePreference::from_key(t) {
                store.theme_preference = pref;
            }
        }
        let base = store
            .theme_preference
            .base(theme::system_prefers_dark());
        theme::set_theme_base(base);
        theme::set_dark_sidebar(store.dark_sidebar && base == theme::ThemeBase::Light);
        theme::install(&ctx);

        let mut demo_ticker = None;
        if start_demo {
            demo::seed(&mut store);
            demo_ticker = Some(demo::Ticker::spawn());
            // Debug aid: force-open UI states for visual review.
            let ui = std::env::var("AETHER_DEBUG_UI").unwrap_or_default();
            if ui.split(',').any(|f| f == "settings") {
                store.settings_open = true;
            }
            if ui.split(',').any(|f| f == "poll" || f == "pollfilled") {
                let mut comp = views::poll::PollComposer::new(demo::GENERAL);
                if ui.split(',').any(|f| f == "pollfilled") {
                    comp.question = "What should we build next?".into();
                    comp.answers[0].text = "Voice channels".into();
                    comp.answers[1].text = "Polls".into();
                    comp.answers[0].emoji = Some("🚀".into());
                }
                store.poll_composer = Some(comp);
            }
            if ui.split(',').any(|f| f == "popout") {
                store.popout = Some(crate::store::Popout::Profile {
                    user_id: demo::ME,
                    at: egui::Pos2::new(340.0, 240.0),
                });
            }
            if ui.split(',').any(|f| f == "emoji") {
                store.popout = Some(crate::store::Popout::EmojiPicker {
                    at: egui::Pos2::new(700.0, 240.0),
                    react_to: None,
                });
            }
            if ui.split(',').any(|f| f == "emojisearch") {
                store.popout = Some(crate::store::Popout::EmojiPicker {
                    at: egui::Pos2::new(700.0, 240.0),
                    react_to: None,
                });
                store.emoji_query = "rocket".into();
            }
            if ui.split(',').any(|f| f == "stickers") {
                store.popout = Some(crate::store::Popout::StickerPicker {
                    at: egui::Pos2::new(700.0, 240.0),
                });
            }
            if ui.split(',').any(|f| f == "gif") {
                store.popout = Some(crate::store::Popout::GifPicker {
                    at: egui::Pos2::new(700.0, 240.0),
                });
            }
            if ui.split(',').any(|f| f == "gifsearch") {
                store.popout = Some(crate::store::Popout::GifPicker {
                    at: egui::Pos2::new(700.0, 240.0),
                });
                store.gif_query = "rocket".into();
            }
            if ui.split(',').any(|f| f == "memes") {
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(demo::MEMES);
            }
            if ui.split(',').any(|f| f == "chat") {
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(demo::GENERAL);
            }
            if ui.split(',').any(|f| f == "attachments") {
                // Review state: composer attachment tray with a photo and
                // several file types staged for upload.
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(demo::GENERAL);
                let dir = std::env::temp_dir().join("aether-demo-uploads");
                let _ = std::fs::create_dir_all(&dir);
                let photo = dir.join("screenshot.png");
                let _ = std::fs::write(&photo, include_bytes!("../assets/file_types/code.png"));
                let notes = dir.join("release-notes.txt");
                let _ = std::fs::write(&notes, "Aether release notes\n");
                let spec = dir.join("design-spec.pdf");
                let _ = std::fs::write(&spec, b"%PDF-1.4 demo");
                let archive = dir.join("logs.zip");
                let _ = std::fs::write(&archive, b"PK\x03\x04demo");
                let audio = dir.join("voice-memo.mp3");
                let _ = std::fs::write(&audio, b"ID3demo");
                store.add_draft_attachments(
                    demo::GENERAL,
                    [photo, notes, spec, archive, audio],
                );
            }
            if ui.split(',').any(|f| f == "filemsg") {
                // Review state: sent message with an inline image plus
                // official non-image file attachment cards.
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(demo::GENERAL);
                let dir = std::env::temp_dir().join("aether-demo-uploads");
                let _ = std::fs::create_dir_all(&dir);
                let photo = dir.join("screenshot.png");
                let _ = std::fs::write(&photo, include_bytes!("../assets/file_types/code.png"));
                let spec = dir.join("design-spec.pdf");
                let _ = std::fs::write(&spec, b"%PDF-1.4 demo");
                let archive = dir.join("release-build.zip");
                let _ = std::fs::write(&archive, b"PK\x03\x04demo");
                let me = store.me.clone().unwrap_or_default();
                let now_nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(1);
                let attachments = vec![
                    aether_models::Attachment {
                        id: now_nanos,
                        filename: "screenshot.png".into(),
                        url: crate::store::local_file_url(&photo),
                        proxy_url: None,
                        size: 4_096,
                        width: Some(144),
                        height: Some(192),
                        content_type: Some("image/png".into()),
                    },
                    aether_models::Attachment {
                        id: now_nanos + 1,
                        filename: "design-spec.pdf".into(),
                        url: crate::store::local_file_url(&spec),
                        proxy_url: None,
                        size: 2_452_224,
                        width: None,
                        height: None,
                        content_type: Some("application/pdf".into()),
                    },
                    aether_models::Attachment {
                        id: now_nanos + 2,
                        filename: "release-build.zip".into(),
                        url: crate::store::local_file_url(&archive),
                        proxy_url: None,
                        size: 742,
                        width: None,
                        height: None,
                        content_type: Some("application/zip".into()),
                    },
                ];
                store
                    .messages
                    .entry(demo::GENERAL)
                    .or_default()
                    .push(Message {
                        id: now_nanos,
                        channel_id: demo::GENERAL,
                        author: me,
                        content: "Here's the build with the design spec and a screenshot:"
                            .into(),
                        timestamp: chrono::Utc::now(),
                        attachments,
                        ..Default::default()
                    });
            }
            if ui.split(',').any(|f| f == "delete") {
                // Review state: message feed + the Delete Message dialog for
                // another member's message (allowed via the Admin role).
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(demo::GENERAL);
                let own = store.me.as_ref().map(|m| m.id);
                if let Some(m) = store.messages.get(&demo::GENERAL).and_then(|l| {
                    l.iter().find(|m| m.content.starts_with("@everyone don't forget"))
                }) {
                    let is_own = own == Some(m.author.id);
                    store.pending_delete =
                        Some(crate::store::PendingDelete::for_message(m, is_own));
                }
            }
            if ui.split(',').any(|f| f == "react") {
                // Review state: message feed + reaction picker anchored on the
                // message that already has reactions.
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(demo::GENERAL);
                if let Some(mid) = store.messages.get(&demo::GENERAL).and_then(|l| {
                    l.iter().find(|m| !m.reactions.is_empty()).map(|m| m.id)
                }) {
                    store.popout = Some(crate::store::Popout::EmojiPicker {
                        at: egui::Pos2::new(640.0, 300.0),
                        react_to: Some(mid),
                    });
                }
            }
            if ui.split(',').any(|f| f == "reactwrap") {
                // Review state: enough reactions on a visible message to wrap
                // the reaction row onto several lines.
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(demo::GENERAL);
                if let Some(m) = store
                    .messages
                    .get_mut(&demo::GENERAL)
                    .and_then(|l| l.iter_mut().find(|m| m.content.starts_with("nice, :thumbsup: from me")))
                {
                    let extras = [
                        "❤️", "🚀", "🎉", "👀", "✅", "🙏", "💯", "😎", "🤔", "🥳", "✨", "🐛",
                        "☕", "🦀",
                    ];
                    for (i, e) in extras.iter().enumerate() {
                        m.reactions.push(aether_models::Reaction {
                            count: (i as u32 % 4) + 1,
                            me: i % 3 == 0,
                            emoji: aether_models::ReactionEmoji {
                                id: None,
                                name: Some((*e).into()),
                                animated: false,
                            },
                            ..Default::default()
                        });
                    }
                }
            }
            if ui.split(',').any(|f| f == "status") {
                store.popout = Some(crate::store::Popout::StatusPicker {
                    at: egui::Pos2::new(100.0, 430.0),
                });
            }
            if ui.split(',').any(|f| f == "account") {
                // Review state: own-account popout opened above the floating
                // user panel (anchor = bottom-left 14px above the account row).
                store.popout = Some(crate::store::Popout::AccountPanel {
                    anchor: egui::Pos2::new(8.0, 788.0),
                    status_open: false,
                });
            }
            if ui.split(',').any(|f| f == "accountstatus") {
                store.popout = Some(crate::store::Popout::AccountPanel {
                    anchor: egui::Pos2::new(8.0, 788.0),
                    status_open: true,
                });
            }
            if ui.split(',').any(|f| f == "audiomenu") {
                // Review state: input-device menu above the mic split button.
                store.popout = Some(crate::store::Popout::AudioMenu {
                    input: true,
                    anchor: egui::Pos2::new(145.0, 803.0),
                });
            }
            if ui.split(',').any(|f| f == "muted") {
                store.self_mute = true;
                store.self_deaf = true;
            }
            // Thread / inbox / mention-autocomplete review states.
            if ui.split(',').any(|f| f == "thread") {
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(960_000_000_000_000_001);
            }
            if ui.split(',').any(|f| f == "threads") {
                store.threads_open = true;
            }
            if ui.split(',').any(|f| f == "inbox") {
                store.inbox_open = true;
            }
            if ui.split(',').any(|f| f == "autocomplete") {
                store.selected_guild = Some(demo::GUILD_HQ);
                store.selected_channel = Some(demo::GENERAL);
                store.drafts.insert(demo::GENERAL, "hey @".into());
            }
            if ui.split(',').any(|f| f == "pins") {
                if let Some(list) = store.messages.get(&demo::GENERAL).cloned() {
                    let pins: Vec<_> = list.iter().rev().take(3).cloned().collect();
                    store.pins.insert(demo::GENERAL, pins);
                    store.pins_open = true;
                }
            }
            if let Some(tab) = ui.split(',').find_map(|f| f.strip_prefix("tab=")) {
                store.settings_open = true;
                store.settings_tab = tab.replace('_', " ");
            }
            if ui.split(',').any(|f| f == "reply") {
                if let Some(m) = store.messages.get(&demo::GENERAL).and_then(|l| {
                    l.iter()
                        .find(|m| m.content.starts_with("@everyone don't forget"))
                }) {
                    let id = m.id;
                    store.draft_replies.insert(demo::GENERAL, id);
                }
            }
            if ui.split(',').any(|f| f == "quick") {
                store.quick_open = true;
                store.quick_query = "de".into();
            }
            if ui.split(',').any(|f| f == "friends") {
                store.selected_guild = None;
                store.selected_channel = None;
                if ui.split(',').any(|f| f == "pending") {
                    store.friends_tab = crate::store::FriendsTab::Pending;
                }
                if ui.split(',').any(|f| f == "addfriend") {
                    store.friends_tab = crate::store::FriendsTab::AddFriend;
                }
            }
            if ui.split(',').any(|f| f == "dm" || f == "dm_popout") {
                // Home/DM context: first one-to-one DM open (preferring a
                // non-group DM; group DMs have dedicated review states below),
                // optionally with the recipient's profile popout.
                let dm_candidates = store.dm_list();
                let dm = dm_candidates
                    .iter()
                    .find(|c| !c.is_group_dm())
                    .cloned()
                    .or_else(|| dm_candidates.into_iter().next());
                store.selected_guild = None;
                store.selected_channel = dm.as_ref().map(|c| c.id);
                if ui.split(',').any(|f| f == "dm_popout") {
                    if let Some(uid) = dm
                        .as_ref()
                        .and_then(|c| c.recipients.first())
                        .map(|u| u.id)
                    {
                        store.popout = Some(crate::store::Popout::Profile {
                            user_id: uid,
                            at: egui::Pos2::new(340.0, 240.0),
                        });
                    }
                }
            }
            if ui.split(',').any(|f| f == "call" || f == "call_video") {
                // Review state: DM call panel (ringing by default; demo
                // auto-answers after 1.4s when no interaction is needed).
                let dm_id = 940_000_000_000_000_001u64;
                store.selected_guild = None;
                store.selected_channel = Some(dm_id);
                let video = ui.split(',').any(|f| f == "call_video");
                let ringing = store
                    .channels
                    .get(&dm_id)
                    .map(|c| c.recipients.iter().map(|u| u.id).collect())
                    .unwrap_or_default();
                store.call = Some(crate::store::CallState {
                    channel_id: dm_id,
                    video,
                    phase: crate::store::CallPhase::Outgoing,
                    started: None,
                    opened_at: std::time::Instant::now(),
                    participants: Vec::new(),
                    ringing,
                });
                if let Some(me) = store.me.clone() {
                    demo::push_call_message(
                        &mut store,
                        dm_id,
                        &me,
                        chrono::Utc::now(),
                        None,
                        None,
                    );
                }
            }
            if ui.split(',').any(|f| f == "group") {
                // Home context: the unnamed demo group DM (titled by its
                // recipients; composite PFP + group profile panel).
                store.selected_guild = None;
                store.selected_channel = Some(demo::GROUP_DM);
            }
            if ui.split(',').any(|f| f == "groupnamed") {
                // Home context: the custom-named demo group DM.
                store.selected_guild = None;
                store.selected_channel = Some(demo::GROUP_NAMED);
            }
        }
        // Auto-resume if a token is stored in the OS keyring
        // (AETHER_FORCE_LOGIN=1 skips this so the login screen can be reviewed
        // without deleting the stored token).
        else if aether_auth::keyring::load_token().filter(|_| {
            std::env::var("AETHER_FORCE_LOGIN").as_deref() != Ok("1")
        }).is_some() {
            let token = aether_auth::keyring::load_token().unwrap_or_default();
            store.token = Some(token.clone());
            store.mode = Mode::Main;
            let _ = net.tx.send(Command::StartSession { token });
            store.push_toast(ToastKind::Info, "Restoring session…");
        }

        if !start_demo {
            // Live debug aid: AETHER_DEBUG_UI=settings,tab=Account,sub=standing
            // (also used by the screenshot harness to inspect live panels).
            let ui = std::env::var("AETHER_DEBUG_UI").unwrap_or_default();
            if ui
                .split(',')
                .any(|f| f == "settings" || f.starts_with("tab="))
            {
                store.settings_open = true;
            }
            if let Some(tab) = ui.split(',').find_map(|f| f.strip_prefix("tab=")) {
                store.settings_tab = tab.replace('_', " ");
            }
        }

        let mut app = Self {
            ctx: ctx.clone(),
            net,
            store,
            textures: TextureStore::new(),
            demo_ticker,
            qr_texture: None,
            composer_focused: false,
            search_focused: false,
            loading: HashSet::new(),
            members_requested: HashSet::new(),
            pending_channel_fallback: false,
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            add_server_open: false,
            add_server_code: String::new(),
            add_server_busy: false,
            add_server_error: None,
            last_friend_request: None,
            last_join_attempt: None,
            new_thread_open: false,
            new_thread_name: String::new(),
            new_thread_parent: None,
            new_thread_guild: None,
            new_thread_from_message: None,
            new_thread_busy: false,
            new_thread_error: None,
            ac_index: 0,
            ac_key: String::new(),
            ac_dismissed: None,
            login_page: None,
            login_page_failed: false,
            login_tick: std::time::Instant::now(),
            rail_hover: Default::default(),
            splash: None,
            splash_next: Mode::Login,
            loading_screen: None,
            loading_next: Mode::Login,
        };
        if start_demo
            && std::env::var("AETHER_DEBUG_UI")
                .map(|v| v.split(',').any(|f| f == "add_server"))
                .unwrap_or(false)
        {
            app.open_add_server();
            app.add_server_code = "discord.gg/aether-demo".into();
        }
        if start_demo
            && std::env::var("AETHER_DEBUG_UI")
                .map(|v| v.split(',').any(|f| f == "newthread" || f == "newthread_msg"))
                .unwrap_or(false)
        {
            let from_msg = std::env::var("AETHER_DEBUG_UI")
                .map(|v| v.split(',').any(|f| f == "newthread_msg"))
                .unwrap_or(false);
            let mid = if from_msg {
                app.store
                    .messages
                    .get(&demo::GENERAL)
                    .and_then(|l| {
                        l.iter()
                            .find(|m| m.content.contains("ETA on the message composer refactor"))
                    })
                    .map(|m| m.id)
            } else {
                None
            };
            app.open_new_thread(demo::GENERAL, mid);
        }
        // Start on the official Discord splash screen; once it finishes the
        // window resizes into the main client, shows the official app-boot /
        // connecting screen (web chunk 868544 / module OU, after splash and
        // before Login/Main), then enters the saved mode.
        let final_mode = app.store.mode;
        app.splash_next = final_mode;
        app.loading_next = final_mode;
        if views::splash::should_show(start_demo) {
            app.store.mode = Mode::Splash;
            app.splash = Some(views::splash::SplashState::new());
        } else if views::loading::should_show(start_demo) {
            app.begin_connecting_screen(final_mode);
        }
        app
    }

    // ── Commands ────────────────────────────────────────────────────────

    /// Enter the full-window connecting screen toward `next`. When the
    /// destination is the main client for a live session, keep the screen up
    /// until gateway READY has populated the user, guilds and DMs.
    fn begin_connecting_screen(&mut self, next: Mode) {
        let mut loading = views::loading::LoadingState::new(&self.ctx);
        if next == Mode::Main && !self.store.demo && self.store.me.is_none() {
            loading.wait_for_ready();
        }
        self.loading_screen = Some(loading);
        self.loading_next = next;
        self.store.mode = Mode::Loading;
    }

    pub fn command(&self, cmd: Command) {
        let _ = self.net.tx.send(cmd);
    }

    pub fn select_guild(&mut self, guild_id: u64) {
        if self.store.selected_guild == Some(guild_id) {
            return;
        }
        self.record_nav();
        self.open_guild(guild_id);
    }

    fn open_guild(&mut self, guild_id: u64) {
        self.store.selected_guild = Some(guild_id);
        self.store.popout = None;
        self.store.pins_open = false;
        self.store.search_query.clear();
        // Pick the first text channel this account can read (skip channels
        // that already answered 50001 Missing Access).
        let first = self
            .store
            .sidebar_groups(guild_id)
            .into_iter()
            .flat_map(|g| g.channels)
            .find(|c| {
                c.is_text() && !c.is_obfuscated() && !self.store.channel_errors.contains_key(&c.id)
            })
            .map(|c| c.id);
        if let Some(cid) = first {
            self.pending_channel_fallback = true;
            self.select_channel_inner(cid);
        } else {
            self.pending_channel_fallback = false;
            self.store.selected_channel = None;
        }
        self.ensure_members(guild_id);
    }

    fn ensure_members(&mut self, guild_id: u64) {
        if self.store.demo {
            return;
        }
        // Members come from the gateway: GUILD_CREATE carries a (possibly
        // partial) set, so the first time a guild is opened ask for the full
        // list via op 8 when what we have is short of member_count.
        let loaded = self.store.members.get(&guild_id).map_or(0, |m| m.len()) as u32;
        let total = self.store.guilds.get(&guild_id).and_then(|g| g.member_count);
        let need_more = match total {
            Some(total) => loaded < total,
            None => loaded == 0,
        };
        if need_more && self.members_requested.insert(guild_id) {
            // The member sidebar isn't virtualized, so huge guilds only pull
            // the first 100 entries; normal servers get the full list.
            let limit = match total {
                Some(total) if total > 1000 => 100,
                _ => 0,
            };
            let _ = self.net.tx.send(Command::LoadMembers { guild_id, limit });
        }
    }

    pub fn select_home(&mut self) {
        if self.store.selected_guild.is_none() && self.store.selected_channel.is_none() {
            return;
        }
        self.record_nav();
        self.apply_loc(NavLoc { guild: None, channel: None });
    }

    pub fn select_channel(&mut self, channel_id: u64) {
        // An explicit click clears any remembered load error so the channel is
        // retried, and stops the guild-fallback logic from moving away.
        self.pending_channel_fallback = false;
        self.store.channel_errors.remove(&channel_id);
        if self.store.selected_channel == Some(channel_id) {
            return;
        }
        self.record_nav();
        self.select_channel_inner(channel_id);
    }

    fn select_channel_inner(&mut self, channel_id: u64) {
        if self.store.selected_channel != Some(channel_id) {
            self.store.selected_channel = Some(channel_id);
            self.store.unread_channels.remove(&channel_id);
            self.store.mention_counts.remove(&channel_id);
            self.store.popout = None;
            self.store.pins_open = false;
            self.store.threads_open = false;
            self.store.inbox_open = false;
            self.store.search_query.clear();
            if self
                .store
                .editing
                .as_ref()
                .is_some_and(|e| e.channel_id != channel_id)
            {
                self.store.editing = None;
            }
            // Opening a thread joins it (PUT /thread-members/@me) so it shows
            // up as joined and receives thread events, like the official client.
            if self.store.threads.contains_key(&channel_id) && !self.store.demo {
                let _ = self.net.tx.send(Command::JoinThread { thread_id: channel_id });
            }
            // Opening a DM fetches the recipient's full profile so the DM
            // profile panel can show bio, join date, mutuals, connections…
            if let Some(ch) = self.store.channels.get(&channel_id).cloned() {
                if ch.is_dm() {
                    for u in ch.recipients.iter().take(10) {
                        self.ensure_profile(u.id, None);
                    }
                }
            }
        }
    }

    // ── Navigation history (title-bar back / forward) ──────────────────

    fn current_loc(&self) -> NavLoc {
        NavLoc {
            guild: self.store.selected_guild,
            channel: self.store.selected_channel,
        }
    }

    fn record_nav(&mut self) {
        let cur = self.current_loc();
        if self.nav_back.last() == Some(&cur) {
            self.nav_forward.clear();
            return;
        }
        self.nav_back.push(cur);
        if self.nav_back.len() > 60 {
            self.nav_back.remove(0);
        }
        self.nav_forward.clear();
    }

    fn apply_loc(&mut self, loc: NavLoc) {
        self.pending_channel_fallback = false;
        self.store.popout = None;
        self.store.pins_open = false;
        self.store.search_query.clear();
        self.store.selected_guild = loc.guild;
        self.store.selected_channel = loc.channel;
        if let Some(cid) = loc.channel {
            self.store.unread_channels.remove(&cid);
            self.store.mention_counts.remove(&cid);
            // Opening a DM via history / quick switcher also needs its
            // recipient profile.
            if let Some(ch) = self.store.channels.get(&cid).cloned() {
                if ch.is_dm() {
                    for u in ch.recipients.iter().take(10) {
                        self.ensure_profile(u.id, None);
                    }
                }
            }
        }
        if let Some(gid) = loc.guild {
            self.ensure_members(gid);
        }
    }

    /// Fetch a user's full profile once (bio, pronouns, mutuals, connections).
    /// No-op in demo mode and for users already cached/requested.
    pub fn ensure_profile(&mut self, user_id: u64, guild_id: Option<u64>) {
        if self.store.demo || user_id == 0 {
            return;
        }
        if self.store.profiles.contains_key(&user_id) {
            return;
        }
        if !self.store.profiles_requested.insert(user_id) {
            return;
        }
        let _ = self.net.tx.send(Command::LoadProfile { user_id, guild_id });
    }

    pub fn nav_back(&mut self) {
        if let Some(prev) = self.nav_back.pop() {
            let cur = self.current_loc();
            self.nav_forward.push(cur);
            self.apply_loc(prev);
        }
    }

    pub fn nav_forward(&mut self) {
        if let Some(next) = self.nav_forward.pop() {
            let cur = self.current_loc();
            self.nav_back.push(cur);
            self.apply_loc(next);
        }
    }

    // ── Add a Server (join via invite link or code) ─────────────────────

    pub fn open_add_server(&mut self) {
        self.add_server_open = true;
        self.add_server_code.clear();
        self.add_server_error = None;
        self.add_server_busy = false;
        self.store.popout = None;
    }

    pub fn submit_add_server(&mut self) {
        if self.add_server_busy {
            return;
        }
        let raw = self.add_server_code.trim();
        // Accept a full invite URL (discord.gg/xxxx, discord.com/invite/xxxx)
        // as well as a bare code.
        let code = raw
            .rsplit('/')
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if code.is_empty() || code.chars().any(|c| c.is_whitespace()) {
            self.add_server_error = Some("Enter a valid invite link or code".into());
            return;
        }
        // Joining servers in rapid succession is another anti-abuse trigger.
        const JOIN_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(10);
        let now = std::time::Instant::now();
        if let Some(last) = self.last_join_attempt {
            let elapsed = now.duration_since(last);
            if elapsed < JOIN_COOLDOWN {
                let wait = (JOIN_COOLDOWN - elapsed).as_secs().max(1);
                self.add_server_error =
                    Some(format!("Slow down — try again in {wait}s."));
                return;
            }
        }
        self.last_join_attempt = Some(now);
        self.add_server_error = None;
        self.add_server_busy = true;
        self.command(Command::JoinGuild { code });
    }

    pub fn send_message(&mut self, channel_id: u64, content: String, reply_to: Option<u64>) {
        // `@Display Name` / `#channel` tokens picked from autocomplete become
        // real Discord mentions (`<@id>` / `<#id>`) so they ping and render
        // as mention pills.
        let content = crate::autocomplete::convert_mentions(&self.store, channel_id, &content);
        if self.store.demo {
            let me = self.store.me.clone().unwrap_or_default();
            let referenced = reply_to.and_then(|rid| {
                self.store
                    .messages
                    .get(&channel_id)
                    .and_then(|list| list.iter().find(|m| m.id == rid))
                    .cloned()
            });
            let msg = Message {
                id: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(1),
                channel_id,
                author: me,
                content,
                timestamp: chrono::Utc::now(),
                kind: if reply_to.is_some() { 19 } else { 0 },
                message_reference: reply_to.map(|rid| aether_models::MessageReference {
                    kind: 0,
                    channel_id: Some(channel_id),
                    guild_id: self.store.selected_guild,
                    message_id: Some(rid),
                }),
                referenced_message: referenced.map(Box::new),
                ..Default::default()
            };
            let mid = msg.id;
            self.store.messages.entry(channel_id).or_default().push(msg);
            self.store.set_last_message(channel_id, mid);
            self.note_thread_activity(channel_id, mid);
        } else {
            self.command(Command::SendMessage { channel_id, content, reply_to });
        }
        self.store.draft_replies.remove(&channel_id);
    }

    /// Open the native multi-select file picker and stage the chosen files in
    /// the active channel's composer attachment tray.
    pub fn pick_uploads(&mut self) {
        let Some(channel_id) = self.store.selected_channel else {
            return;
        };
        let paths = crate::file_picker::pick_files();
        if paths.is_empty() {
            return;
        }
        let outcome = self.store.add_draft_attachments(channel_id, paths);
        if outcome.over_limit > 0 {
            self.store.push_toast(
                ToastKind::Info,
                "You can only attach up to 10 files at a time.",
            );
        }
        if outcome.invalid > 0 {
            self.store.push_toast(
                ToastKind::Error,
                "Some files could not be added.",
            );
        }
    }

    /// Send a message with the staged local files. In demo mode the message
    /// is created locally (with `local:` URLs so previews render from disk);
    /// live sessions upload via multipart form-data.
    pub fn send_attachments(
        &mut self,
        channel_id: u64,
        content: String,
        reply_to: Option<u64>,
        files: Vec<crate::store::DraftAttachment>,
    ) {
        let content = crate::autocomplete::convert_mentions(&self.store, channel_id, &content);
        self.store.draft_attachments.remove(&channel_id);
        if files.is_empty() {
            self.send_message(channel_id, content, reply_to);
            return;
        }
        if self.store.demo {
            let me = self.store.me.clone().unwrap_or_default();
            let referenced = reply_to.and_then(|rid| {
                self.store
                    .messages
                    .get(&channel_id)
                    .and_then(|list| list.iter().find(|m| m.id == rid))
                    .cloned()
            });
            let now_nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(1);
            let attachments = files
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let (width, height) = if crate::store::is_image_file(
                        &f.filename,
                        f.content_type.as_deref(),
                    ) {
                        image::image_dimensions(&f.path)
                            .map(|(w, h)| (Some(w), Some(h)))
                            .unwrap_or((None, None))
                    } else {
                        (None, None)
                    };
                    aether_models::Attachment {
                        id: now_nanos.wrapping_add(i as u64),
                        filename: f.filename.clone(),
                        url: crate::store::local_file_url(&f.path),
                        proxy_url: None,
                        size: f.size,
                        width,
                        height,
                        content_type: f.content_type.clone(),
                    }
                })
                .collect();
            let msg = Message {
                id: now_nanos,
                channel_id,
                author: me,
                content,
                timestamp: chrono::Utc::now(),
                kind: if reply_to.is_some() { 19 } else { 0 },
                message_reference: reply_to.map(|rid| aether_models::MessageReference {
                    kind: 0,
                    channel_id: Some(channel_id),
                    guild_id: self.store.selected_guild,
                    message_id: Some(rid),
                }),
                referenced_message: referenced.map(Box::new),
                attachments,
                ..Default::default()
            };
            let mid = msg.id;
            self.store.messages.entry(channel_id).or_default().push(msg);
            self.store.set_last_message(channel_id, mid);
            self.note_thread_activity(channel_id, mid);
        } else {
            let outgoing = files
                .into_iter()
                .map(|f| aether_net::events::OutgoingFile {
                    path: f.path,
                    filename: f.filename,
                    content_type: f.content_type,
                })
                .collect();
            self.command(Command::SendAttachments {
                channel_id,
                content,
                reply_to,
                files: outgoing,
            });
        }
        self.store.draft_replies.remove(&channel_id);
    }

    /// Send a sticker message (`sticker_ids`) to the selected channel.
    pub fn send_sticker(&mut self, channel_id: u64, sticker_id: &str) {
        if self.store.demo {
            let me = self.store.me.clone().unwrap_or_default();
            let (name, format) = crate::assets::find_sticker(sticker_id)
                .map(|s| (s.name.clone(), s.format))
                .unwrap_or_else(|| ("sticker".to_string(), 1));
            let msg = Message {
                id: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(1),
                channel_id,
                author: me,
                content: String::new(),
                timestamp: chrono::Utc::now(),
                sticker_items: vec![aether_models::StickerItem {
                    id: sticker_id.to_string(),
                    name,
                    format_type: format,
                }],
                ..Default::default()
            };
            let mid = msg.id;
            self.store.messages.entry(channel_id).or_default().push(msg);
            self.store.set_last_message(channel_id, mid);
            self.note_thread_activity(channel_id, mid);
        } else {
            self.command(Command::SendSticker {
                channel_id,
                sticker_id: sticker_id.to_string(),
            });
        }
    }

    /// Open the GIF picker anchored at `at` and kick off trending load.
    pub fn open_gif_picker(&mut self, at: egui::Pos2) {
        self.store.popout = Some(crate::store::Popout::GifPicker { at });
        self.store.gif_query.clear();
        self.store.gif_last_query.clear();
        self.store.gif_search_timer = None;
        self.store.gif_search_requested_for.clear();
        self.store.gif_search_loading = false;
        self.store.gif_search_error = None;
        self.store.gif_results.clear();
        self.store.gif_results_query.clear();
        self.request_gif_trending();
    }

    /// Fetch trending GIFs through the official `/gifs/trending-gifs` route
    /// (demo mode uses offline bundled fixtures instead).
    pub fn request_gif_trending(&mut self) {
        if self.store.demo {
            if self.store.gif_trending.is_empty() {
                self.store.gif_trending = demo::demo_gifs();
            }
            self.store.gif_trending_loaded = true;
            self.store.gif_trending_loading = false;
            self.store.gif_trending_error = None;
            return;
        }
        self.store.gif_trending_loading = true;
        self.store.gif_trending_error = None;
        self.command(Command::LoadTrendingGifs { limit: 50 });
    }

    /// Clear picker-local query/result state (trending cache is kept).
    pub fn close_gif_picker(&mut self) {
        if let Some(crate::store::Popout::GifPicker { .. }) = self.store.popout {
            self.store.popout = None;
        }
        self.store.gif_query.clear();
        self.store.gif_last_query.clear();
        self.store.gif_search_timer = None;
        self.store.gif_search_requested_for.clear();
        self.store.gif_search_loading = false;
        self.store.gif_search_error = None;
        self.store.gif_results.clear();
        self.store.gif_results_query.clear();
    }

    /// Debounced GIF search driver, called once per frame. Demo mode filters
    /// the offline fixture list instantly; live mode waits 300 ms after the
    /// last keystroke (official picker debounces at 250 ms) then dispatches
    /// [`Command::SearchGifs`].
    pub fn tick_gif_search(&mut self) {
        if !matches!(self.store.popout, Some(crate::store::Popout::GifPicker { .. })) {
            return;
        }
        let q = self.store.gif_query.trim().to_string();
        if q != self.store.gif_last_query {
            self.store.gif_last_query = q.clone();
            self.store.gif_search_error = None;
            self.store.gif_search_loading = false;
            self.store.gif_search_requested_for.clear();
            self.store.gif_results.clear();
            self.store.gif_results_query.clear();
            if q.is_empty() {
                self.store.gif_search_timer = None;
                if !self.store.demo
                    && !self.store.gif_trending_loaded
                    && !self.store.gif_trending_loading
                    && self.store.gif_trending_error.is_none()
                {
                    self.request_gif_trending();
                }
            } else {
                self.store.gif_search_timer = Some(
                    std::time::Instant::now() + std::time::Duration::from_millis(300),
                );
            }
        }
        if self.store.demo {
            if !q.is_empty() && self.store.gif_results_query != q {
                let needle = q.to_ascii_lowercase();
                self.store.gif_results = self
                    .store
                    .gif_trending
                    .iter()
                    .filter(|g| {
                        let title = g.title.to_ascii_lowercase();
                        title.contains(&needle) || g.id.to_ascii_lowercase().contains(&needle)
                    })
                    .cloned()
                    .collect();
                self.store.gif_results_query = q;
            }
            return;
        }
        if !q.is_empty() {
            let due = self
                .store
                .gif_search_timer
                .is_some_and(|t| std::time::Instant::now() >= t);
            if due
                && !self.store.gif_search_loading
                && self.store.gif_search_requested_for != q
            {
                self.store.gif_search_loading = true;
                self.store.gif_search_requested_for = q.clone();
                self.command(Command::SearchGifs { query: q, limit: 50 });
            }
        }
    }

    /// Retry the failed GIF request for the current view (trending or search).
    pub fn retry_gif_load(&mut self) {
        let q = self.store.gif_query.trim().to_string();
        if q.is_empty() {
            self.store.gif_trending_loaded = false;
            self.request_gif_trending();
        } else {
            self.store.gif_search_error = None;
            self.store.gif_search_loading = false;
            self.store.gif_search_requested_for.clear();
            self.store.gif_search_timer = Some(std::time::Instant::now());
        }
    }

    /// Send the selected GIF. Like the official client, the message content
    /// is the GIF's page `url` (Discord unfurls it into a media embed); the
    /// picker's `gif_src` is remembered locally so our own copy animates
    /// immediately, and `/gifs/select` is reported for analytics.
    pub fn send_gif(&mut self, channel_id: u64, item: aether_net::events::GifItem) {
        self.store.gif_previews.insert(
            item.url.clone(),
            crate::store::GifPreview {
                src: item.gif_src.clone(),
                width: item.width,
                height: item.height,
            },
        );
        let query = self.store.gif_query.trim().to_string();
        let reply_to = self.store.draft_replies.get(&channel_id).copied();
        self.send_message(channel_id, item.url.clone(), reply_to);
        if !self.store.demo {
            self.command(Command::GifSelected {
                id: item.id.clone(),
                query,
            });
        }
        self.close_gif_picker();
    }

    /// Keep a thread's `last_message_id` / `message_count` in sync when a new
    /// message lands in it (gateway MESSAGE_CREATE or demo send).
    pub fn note_thread_activity(&mut self, channel_id: u64, message_id: u64) {
        let Some(t) = self.store.threads.get_mut(&channel_id) else {
            return;
        };
        if t.last_message_id != Some(message_id) {
            t.last_message_id = Some(message_id);
            t.message_count = Some(t.message_count.unwrap_or(0).saturating_add(1));
        }
        let updated = t.clone();
        self.store.channels.insert(channel_id, updated);
    }

    /// Open a thread channel (sidebar, Threads panel, Mentions inbox or a
    /// thread-starter message), switching to the thread's guild if needed.
    pub fn open_thread(&mut self, thread_id: u64) {
        let Some(thread) = self.store.threads.get(&thread_id).cloned() else {
            return;
        };
        let guild = thread
            .guild_id
            .or_else(|| self.store.guild_of_channel(thread_id));
        if let Some(g) = guild {
            if self.store.selected_guild != Some(g) {
                self.record_nav();
                self.store.selected_guild = Some(g);
                self.store.popout = None;
                self.ensure_members(g);
            }
        }
        if self.store.selected_channel != Some(thread_id) {
            // select_channel records navigation; don't record twice.
            let loc = self.current_loc();
            if self.nav_back.last() != Some(&loc) {
                self.nav_back.push(loc);
                if self.nav_back.len() > 60 {
                    self.nav_back.remove(0);
                }
                self.nav_forward.clear();
            }
            self.select_channel(thread_id);
        }
    }

    /// Open any channel in the given guild (used by the Mentions inbox).
    pub fn open_channel_in(&mut self, guild_id: Option<u64>, channel_id: u64) {
        if let Some(g) = guild_id {
            if self.store.selected_guild != Some(g) {
                self.record_nav();
                self.store.selected_guild = Some(g);
                self.store.popout = None;
                self.ensure_members(g);
            }
        }
        if self.store.selected_channel != Some(channel_id) {
            self.select_channel(channel_id);
        }
    }

    // ── Threads: create modal ───────────────────────────────────────────

    /// Open the "Create Thread" dialog for `parent_channel`. When
    /// `from_message` is set the thread is started from that message and the
    /// name is prefilled from its text, like Discord.
    pub fn open_new_thread(&mut self, parent_channel: u64, from_message: Option<u64>) {
        self.new_thread_open = true;
        self.new_thread_busy = false;
        self.new_thread_error = None;
        self.new_thread_parent = Some(parent_channel);
        self.new_thread_guild = self
            .store
            .channels
            .get(&parent_channel)
            .and_then(|c| c.guild_id)
            .or(self.store.selected_guild);
        self.new_thread_from_message = from_message;
        let prefill = from_message
            .and_then(|mid| {
                self.store
                    .messages
                    .get(&parent_channel)
                    .and_then(|l| l.iter().find(|m| m.id == mid))
                    .map(|m| m.content.clone())
            })
            .map(|text| {
                let line = text.lines().next().unwrap_or("").trim();
                let cut: String = line.chars().take(60).collect();
                if cut.is_empty() {
                    "New Thread".to_string()
                } else {
                    cut
                }
            })
            .unwrap_or_else(|| "New Thread".to_string());
        self.new_thread_name = prefill;
        self.store.popout = None;
    }

    pub fn submit_new_thread(&mut self) {
        if self.new_thread_busy {
            return;
        }
        let Some(parent) = self.new_thread_parent else {
            return;
        };
        let name = self.new_thread_name.trim().to_string();
        if name.is_empty() {
            self.new_thread_error = Some("Give the thread a name".into());
            return;
        }
        if name.chars().count() > 100 {
            self.new_thread_error = Some("Thread names are limited to 100 characters".into());
            return;
        }
        self.new_thread_error = None;
        if self.store.demo {
            // Demo mode: create locally so the flow is fully usable offline.
            let id = (self.store.threads.keys().copied().max().unwrap_or(9000)) + 1;
            let channel = aether_models::Channel {
                id,
                guild_id: self.new_thread_guild.or(self.store.selected_guild),
                kind: 11,
                name: name.clone(),
                parent_id: Some(parent),
                owner_id: self.store.me.as_ref().map(|m| m.id),
                last_message_id: None,
                message_count: Some(0),
                member_count: Some(1),
                thread_metadata: Some(aether_models::ThreadMetadata {
                    archived: false,
                    auto_archive_duration: 1440,
                    ..Default::default()
                }),
                ..Default::default()
            };
            self.store.upsert_thread(channel);
            self.new_thread_open = false;
            self.open_thread(id);
            self.store
                .push_toast(ToastKind::Success, format!("Thread \"{name}\" created"));
            return;
        }
        self.new_thread_busy = true;
        self.command(Command::CreateThread {
            channel_id: parent,
            message_id: self.new_thread_from_message,
            name,
        });
    }

    /// Toggle our own reaction with `key` (unicode emoji or `name:id`).
    pub fn toggle_reaction(&mut self, channel_id: u64, message_id: u64, key: &str) {
        if key.is_empty() {
            return;
        }
        let existing = self
            .store
            .messages
            .get(&channel_id)
            .and_then(|l| l.iter().find(|m| m.id == message_id))
            .and_then(|m| {
                m.reactions
                    .iter()
                    .find(|r| crate::store::reaction_key_matches(&r.emoji, key))
                    .map(|r| (r.emoji.key(), r.me))
            });
        let (resolved_key, me_reacted) = match existing {
            Some((k, me)) => (k, me),
            None => (key.to_string(), false),
        };
        let add = !me_reacted;
        if add {
            self.store.track_reaction_usage(&resolved_key);
            self.save_ui_preferences();
        }
        if self.store.demo {
            if let Some(msg) = self
                .store
                .messages
                .get_mut(&channel_id)
                .and_then(|l| l.iter_mut().find(|m| m.id == message_id))
            {
                if add {
                    if let Some(r) = msg
                        .reactions
                        .iter_mut()
                        .find(|r| crate::store::reaction_key_matches(&r.emoji, key))
                    {
                        r.count += 1;
                        r.me = true;
                    } else {
                        // `key` is the unicode emoji itself, or `name:id` for a
                        // custom emoji (sometimes just the numeric id).
                        let emoji = match key.split_once(':') {
                            Some((name, id)) if id.parse::<u64>().is_ok() => {
                                aether_models::ReactionEmoji {
                                    id: id.parse().ok(),
                                    name: Some(name.to_string()),
                                    animated: false,
                                }
                            }
                            _ if key.len() >= 15
                                && key.chars().all(|c| c.is_ascii_digit()) =>
                            {
                                aether_models::ReactionEmoji {
                                    id: key.parse().ok(),
                                    name: None,
                                    animated: false,
                                }
                            }
                            _ => aether_models::ReactionEmoji {
                                id: None,
                                name: Some(key.to_string()),
                                animated: false,
                            },
                        };
                        msg.reactions.push(aether_models::Reaction {
                            count: 1,
                            me: true,
                            emoji,
                            ..Default::default()
                        });
                    }
                } else if let Some(idx) = msg
                    .reactions
                    .iter()
                    .position(|r| crate::store::reaction_key_matches(&r.emoji, key))
                {
                    msg.reactions[idx].count = msg.reactions[idx].count.saturating_sub(1);
                    msg.reactions[idx].me = false;
                    if msg.reactions[idx].count == 0 {
                        msg.reactions.remove(idx);
                    }
                }
            }
        } else {
            self.command(Command::ToggleReaction {
                channel_id,
                message_id,
                emoji: resolved_key,
                add,
            });
        }
    }

    /// Toolbar "Delete" action: opens Discord's confirmation dialog instead of
    /// deleting immediately. Only offered when [`Store::can_delete_message`]
    /// allows it (our own message, or MANAGE_MESSAGES in the guild).
    pub fn request_delete_message(&mut self, channel_id: u64, message_id: u64) {
        let Some(m) = self
            .store
            .messages
            .get(&channel_id)
            .and_then(|l| l.iter().find(|m| m.id == message_id))
            .cloned()
        else {
            return;
        };
        if !self.store.can_delete_message(&m) {
            return;
        }
        let own = self.store.me.as_ref().is_some_and(|me| me.id == m.author.id);
        self.store.popout = None;
        self.store.pending_delete = Some(crate::store::PendingDelete::for_message(&m, own));
    }

    /// Begin editing an existing message in the composer (hover bar / More
    /// menu "Edit Message"). No-op unless the message is ours and editable.
    pub fn start_edit_message(&mut self, channel_id: u64, message_id: u64) {
        let Some(m) = self.store.find_message(channel_id, message_id) else {
            return;
        };
        if !self.store.can_edit_message(&m) {
            return;
        }
        self.store.editing = Some(crate::store::EditState {
            channel_id,
            message_id,
            draft: m.content,
        });
        self.store.draft_replies.remove(&channel_id);
        self.store.popout = None;
        self.composer_focused = true;
        self.ctx
            .memory_mut(|m| m.request_focus(egui::Id::new("composer-input")));
    }

    /// Save an in-progress edit (`PATCH /channels/{cid}/messages/{mid}` in
    /// live mode, immediate local update in demo mode).
    pub fn submit_edit(&mut self, channel_id: u64, message_id: u64, content: String) {
        self.store.editing = None;
        let content = content.trim().to_string();
        if content.is_empty() {
            return;
        }
        if self.store.demo {
            if let Some(list) = self.store.messages.get_mut(&channel_id) {
                if let Some(m) = list.iter_mut().find(|m| m.id == message_id) {
                    m.content = content;
                    m.edited_timestamp = Some(chrono::Utc::now());
                }
            }
        } else {
            self.command(Command::EditMessage {
                channel_id,
                message_id,
                content,
            });
        }
    }

    /// Clicking the reply reference line above a message jumps to the original
    /// message and plays Discord's yellow mention-background flash. If the
    /// original is not in the loaded history window, fetch the 50 messages
    /// around it first.
    pub fn jump_to_message(&mut self, channel_id: u64, message_id: u64) {
        if self.store.selected_channel != Some(channel_id) {
            if !self.store.channels.contains_key(&channel_id) {
                return;
            }
            if let Some(gid) = self
                .store
                .channels
                .get(&channel_id)
                .and_then(|c| c.guild_id)
            {
                self.store.selected_guild = Some(gid);
            }
            self.select_channel(channel_id);
        }
        self.store.pending_jump = Some((channel_id, message_id));
        self.store.popout = None;
        self.store.pins_open = false;
        self.store.search_query.clear();
        let need_fetch = !self.store.demo && {
            let recent_start = self
                .store
                .messages
                .get(&channel_id)
                .map(|l| l.len().saturating_sub(crate::views::chat::MAX_RENDERED));
            match (self.store.messages.get(&channel_id), recent_start) {
                (Some(list), Some(start)) => {
                    !list[start..].iter().any(|m| m.id == message_id)
                }
                _ => true,
            }
        };
        if need_fetch {
            self.command(Command::LoadMessagesAround {
                channel_id,
                message_id,
            });
        }
    }

    pub fn mark_message_unread(&mut self, channel_id: u64, message_id: u64) {
        self.store.mark_message_unread(channel_id, message_id);
        self.store.popout = None;
    }

    pub fn toggle_pin_message(&mut self, channel_id: u64, message_id: u64, pinned: bool) {
        self.store.popout = None;
        if self.store.demo {
            self.store.apply_pinned(channel_id, message_id, pinned);
        } else {
            self.command(Command::SetPinned {
                channel_id,
                message_id,
                pinned,
            });
        }
    }

    // ── DM / group voice & video calls ──────────────────────────────────

    fn send_voice_state(&self, channel_id: Option<u64>, video: bool) {
        if self.store.demo {
            return;
        }
        self.command(Command::VoiceStateUpdate {
            guild_id: None,
            channel_id,
            self_mute: self.store.self_mute || self.store.self_deaf,
            self_deaf: self.store.self_deaf,
            self_video: video,
        });
    }

    /// Start an outgoing voice/video call in a DM or group DM. Sends the
    /// official Gateway op 4 Voice State Update (`channel_id = dm id`,
    /// `guild_id = null`) which creates the call and rings the recipients.
    pub fn start_call(&mut self, channel_id: u64, video: bool) {
        let Some(ch) = self.store.channels.get(&channel_id).cloned() else {
            return;
        };
        if !ch.is_dm() {
            return;
        }
        if self
            .store
            .call
            .as_ref()
            .is_some_and(|c| c.channel_id == channel_id)
        {
            return;
        }
        if self.store.call.is_some() {
            self.end_call();
        }
        let ringing: Vec<u64> = ch.recipients.iter().map(|u| u.id).collect();
        self.store.call = Some(crate::store::CallState {
            channel_id,
            video,
            phase: crate::store::CallPhase::Outgoing,
            started: None,
            opened_at: std::time::Instant::now(),
            participants: Vec::new(),
            ringing,
        });
        if self.store.demo {
            if let Some(me) = self.store.me.clone() {
                demo::push_call_message(
                    &mut self.store,
                    channel_id,
                    &me,
                    chrono::Utc::now(),
                    None,
                    None,
                );
            }
        }
        self.send_voice_state(Some(channel_id), video);
    }

    /// Re-send op 4 after mute/deafen/video changes while connected.
    pub fn sync_call_flags(&mut self) {
        if let Some(call) = self.store.call.clone() {
            if call.phase != crate::store::CallPhase::Incoming {
                self.send_voice_state(Some(call.channel_id), call.video);
            }
        }
    }

    /// Accept an incoming call: send op 4 to join the DM voice channel.
    pub fn accept_call(&mut self) {
        let Some(call) = self.store.call.clone() else {
            return;
        };
        if call.phase != crate::store::CallPhase::Incoming {
            return;
        }
        if let Some(c) = self.store.call.as_mut() {
            c.phase = crate::store::CallPhase::Connecting;
            c.opened_at = std::time::Instant::now();
        }
        if self.store.demo {
            let participants = self
                .store
                .channels
                .get(&call.channel_id)
                .map(|ch| ch.recipients.iter().map(|u| u.id).collect::<Vec<_>>())
                .unwrap_or_default();
            if let Some(c) = self.store.call.as_mut() {
                c.phase = crate::store::CallPhase::Active;
                c.started = Some(std::time::Instant::now());
                c.ringing.clear();
                c.participants = participants;
                if let Some(me) = self.store.me.as_ref() {
                    c.participants.push(me.id);
                }
            }
        } else {
            self.send_voice_state(Some(call.channel_id), call.video);
        }
    }

    /// Decline an incoming call (clears the ring and tells Discord we left).
    pub fn decline_call(&mut self) {
        let incoming = self
            .store
            .call
            .as_ref()
            .is_some_and(|c| c.phase == crate::store::CallPhase::Incoming);
        self.store.call = None;
        if incoming {
            self.send_voice_state(None, false);
        }
    }

    /// Toggle video during a call.
    pub fn toggle_call_video(&mut self) {
        let video = if let Some(call) = self.store.call.as_mut() {
            call.video = !call.video;
            call.video
        } else {
            return;
        };
        let channel = self.store.call.as_ref().map(|c| c.channel_id);
        self.send_voice_state(channel, video);
    }

    /// Hang up / cancel an outgoing call (Gateway op 4 with channel_id null).
    pub fn end_call(&mut self) {
        let Some(call) = self.store.call.take() else {
            return;
        };
        if call.phase != crate::store::CallPhase::Incoming {
            self.send_voice_state(None, false);
            if self.store.demo {
                // Update the open call system message with its duration so it
                // reads "started a call that lasted a few seconds." like the
                // official MESSAGE_UPDATE after a call ends.
                let duration_ms = call
                    .started
                    .map(|t| t.elapsed().as_millis() as u64)
                    .unwrap_or_else(|| call.opened_at.elapsed().as_millis() as u64);
                demo::finish_open_call_message(&mut self.store, call.channel_id, duration_ms);
            }
        }
    }

    /// Demo-mode auto answer + ring timeout driver.
    fn tick_call(&mut self) {
        let Some(call) = self.store.call.clone() else {
            return;
        };
        if self.store.demo && call.phase == crate::store::CallPhase::Outgoing {
            if call.opened_at.elapsed().as_millis() >= 1400 {
                let recipients = self
                    .store
                    .channels
                    .get(&call.channel_id)
                    .map(|ch| ch.recipients.iter().map(|u| u.id).collect::<Vec<_>>())
                    .unwrap_or_default();
                if let Some(c) = self.store.call.as_mut() {
                    c.phase = crate::store::CallPhase::Active;
                    c.started = Some(std::time::Instant::now());
                    c.ringing.clear();
                    c.participants = recipients;
                    if let Some(me) = self.store.me.as_ref() {
                        c.participants.push(me.id);
                    }
                }
            }
        }
        if matches!(
            call.phase,
            crate::store::CallPhase::Outgoing | crate::store::CallPhase::Incoming
        ) && call.opened_at.elapsed().as_secs() >= 35
        {
            if call.phase == crate::store::CallPhase::Incoming {
                self.store.call = None;
                self.store.push_toast(ToastKind::Info, "Missed call");
            } else {
                self.end_call();
                self.store.push_toast(ToastKind::Info, "No answer");
            }
        }
    }

    /// Actually delete a message (called once the confirmation dialog is
    /// accepted, or programmatically). Demo mode removes the local copy at
    /// once; live mode sends the REST delete and drops the message when the
    /// actor reports success (or the gateway `MESSAGE_DELETE` arrives), so a
    /// rejected delete (e.g. stale permissions) leaves the feed intact.
    pub fn delete_message(&mut self, channel_id: u64, message_id: u64) {
        if self.store.demo {
            self.store.forget_message(channel_id, message_id);
        } else {
            self.command(Command::DeleteMessage {
                channel_id,
                message_id,
            });
        }
    }

    // ── Friends / relationships ─────────────────────────────────────────

    pub fn submit_add_friend(&mut self) {
        if self.store.add_friend_busy {
            return;
        }
        // Discord explicitly warns that sending friend requests in quick
        // succession gets accounts flagged. Enforce a client-side cooldown.
        const FRIEND_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(15);
        let now = std::time::Instant::now();
        if let Some(last) = self.last_friend_request {
            let elapsed = now.duration_since(last);
            if elapsed < FRIEND_COOLDOWN {
                let wait = (FRIEND_COOLDOWN - elapsed).as_secs().max(1);
                self.store.push_toast(
                    ToastKind::Error,
                    format!("Slow down — Discord limits friend requests. Try again in {wait}s."),
                );
                return;
            }
        }
        let username = self
            .store
            .add_friend_input
            .trim()
            .trim_start_matches('@')
            .to_string();
        if username.is_empty() {
            self.store
                .push_toast(ToastKind::Error, "Type a username to add");
            return;
        }
        self.last_friend_request = Some(now);
        if self.store.demo {
            let id = 800_000_000_000_000_900 + username.len() as u64;
            let user = aether_models::User {
                id,
                username: username.clone(),
                discriminator: Some("0".into()),
                ..Default::default()
            };
            self.store.relationships.insert(
                id,
                aether_models::Relationship {
                    id,
                    kind: aether_models::relationship::REL_OUTGOING,
                    user: Some(user),
                    ..Default::default()
                },
            );
            self.store.add_friend_input.clear();
            self.store
                .push_toast(ToastKind::Success, format!("Friend request sent to {username}"));
        } else {
            self.store.add_friend_busy = true;
            self.command(Command::AddFriend { username });
        }
    }

    pub fn accept_friend(&mut self, user_id: u64) {
        if self.store.demo {
            if let Some(rel) = self.store.relationships.get_mut(&user_id) {
                rel.kind = aether_models::relationship::REL_FRIEND;
            }
            self.store
                .push_toast(ToastKind::Success, "Friend request accepted");
        } else {
            self.command(Command::AcceptFriend { user_id });
        }
    }

    pub fn remove_relationship(&mut self, user_id: u64) {
        if self.store.demo {
            self.store.relationships.shift_remove(&user_id);
        } else {
            self.command(Command::RemoveRelationship { user_id });
        }
    }

    /// Open the DM with a user (existing channel, or create/fetch one).
    pub fn open_dm_with(&mut self, user_id: u64) {
        let existing = self.store.dms.iter().copied().find(|id| {
            self.store
                .channels
                .get(id)
                .map(|c| !c.is_group_dm() && c.recipients.iter().any(|u| u.id == user_id))
                .unwrap_or(false)
        });
        if let Some(cid) = existing {
            if self.store.selected_guild.is_some() {
                self.record_nav();
                self.apply_loc(NavLoc {
                    guild: None,
                    channel: Some(cid),
                });
            } else {
                self.select_channel(cid);
            }
            return;
        }
        if self.store.demo {
            let Some(user) = self.store.find_user(user_id) else {
                return;
            };
            let cid = 990_000_000_000_000_000 + user_id % 1_000_000;
            let ch = aether_models::Channel {
                id: cid,
                kind: 1,
                name: user.username.clone(),
                recipients: vec![user],
                ..Default::default()
            };
            self.store.channels.insert(cid, ch);
            self.store.dms.push(cid);
            self.record_nav();
            self.apply_loc(NavLoc {
                guild: None,
                channel: Some(cid),
            });
        } else {
            self.command(Command::OpenDm { user_id });
        }
    }

    // ── Quick switcher targets (Ctrl+K) ─────────────────────────────────

    pub fn quick_activate_channel(&mut self, guild_id: u64, channel_id: u64) {
        if self.store.selected_guild != Some(guild_id) {
            self.record_nav();
            self.store.selected_guild = Some(guild_id);
            self.store.popout = None;
            self.store.pins_open = false;
            self.store.search_query.clear();
            self.pending_channel_fallback = false;
            self.ensure_members(guild_id);
        } else if self.store.selected_channel != Some(channel_id) {
            self.record_nav();
        }
        self.select_channel_inner(channel_id);
    }

    pub fn quick_activate_dm(&mut self, channel_id: u64) {
        if self.store.selected_guild.is_some() || self.store.selected_channel != Some(channel_id)
        {
            self.record_nav();
            self.apply_loc(NavLoc {
                guild: None,
                channel: Some(channel_id),
            });
        }
    }

    pub fn enter_demo(&mut self) {
        demo::seed(&mut self.store);
        self.nav_back.clear();
        self.nav_forward.clear();
        self.demo_ticker = Some(demo::Ticker::spawn());
        self.store.push_toast(
            ToastKind::Success,
            "Demo mode active — visual shell only, no network",
        );
    }

    /// Open (or reuse) the embedded login page, RustCord-style: Discord's own
    /// login page as a child of this window, with API traffic relayed through
    /// the net actor. Returns false if the page couldn't be created.
    pub fn open_login_page(&mut self) -> bool {
        if self.login_page.is_some() {
            return true;
        }
        let Some(hwnd) = page_login::find_main_window_hwnd("Aether") else {
            self.store.push_toast(
                ToastKind::Error,
                "Couldn't find the Aether window to embed the login page in",
            );
            return false;
        };
        let Some(parent) = aether_auth::page_login::ParentWindow::new(hwnd) else {
            return false;
        };

        let net_tx = self.net.tx.clone();
        let ctx = self.ctx.clone();
        let page = PageLogin::new(&parent, (0x1e, 0x1f, 0x22), net_tx, move |url: String| {
            // Links off Discord (help pages, terms) open in the system browser.
            ctx.open_url(egui::OpenUrl::new_tab(url));
        });
        match page {
            Ok(page) => {
                self.login_page = Some(page);
                self.login_page_failed = false;
                self.login_tick = std::time::Instant::now();
                self.ctx.request_repaint();
                true
            }
            Err(e) => {
                self.login_page_failed = true;
                self.store
                    .push_toast(ToastKind::Error, format!("Login page unavailable: {e}"));
                false
            }
        }
    }

    pub fn close_login_page(&mut self) {
        if let Some(page) = self.login_page.take() {
            page.retire();
            // Retiring hides + blanks the view; dropping it ends its WebView2
            // processes. Notes accumulated on the page are kept for the log.
            tracing::info!("login page retired ({} notes)", page.notes.len());
        }
    }

    /// Keep the page glued to its parent window and flush pending answers.
    fn pump_login_page(&mut self) {
        let Some(page) = self.login_page.as_ref() else {
            return;
        };
        let hwnd = page_login::find_main_window_hwnd("Aether");
        if let Some(hwnd) = hwnd {
            if let Some((x, y, w, h)) = page_login::client_rect_screen(hwnd) {
                // Room for the custom title bar + Aether's notice bar above the page.
                let bar = (theme::LOGIN_BAR_H + views::title_bar::H) as u32;
                let body_h = h.saturating_sub(bar);
                page.set_bounds(x, y + bar as i32, w, body_h);
            }
        }
    }

    pub fn login_page_active(&self) -> bool {
        self.login_page.is_some()
    }

    /// Debug aid: AETHER_SHOT=<path.png> saves one screenshot of the app to
    /// that path once the UI has settled (used for automated UI review).
    fn maybe_screenshot(&mut self, ctx: &egui::Context) {
        static REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        static FRAMES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let path = std::env::var("AETHER_SHOT").unwrap_or_default();
        if path.is_empty() {
            return;
        }
        let started = *STARTED.get_or_init(std::time::Instant::now);
        let frames = FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Wait for the live session to actually load (or a hard timeout), so
        // the capture never lands on the empty post-connect frame.
        // Optional extra wait (ms) so screenshots can capture animated content
        // (stickers) mid-playback; `AETHER_SHOT_DELAY_MS=1200` etc.
        let min_wait = std::env::var("AETHER_SHOT_DELAY_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .map(std::time::Duration::from_millis)
            .unwrap_or_default();
        let ready = (self.store.demo
            || self.store.me.is_some()
            || self.store.mode == Mode::Splash
            || self.store.mode == Mode::Loading
            || started.elapsed() > std::time::Duration::from_secs(10))
            && started.elapsed() >= min_wait;
        if frames > 40
            && ready
            && !REQUESTED.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::UserData::default(),
            ));
        }
        // collect the captured frame from this pass's input events
        let mut captured: Option<(Vec<egui::Color32>, [usize; 2])> = None;
        ctx.input(|i| {
            for event in &i.events {
                if let egui::Event::Screenshot { image, .. } = event {
                    captured = Some((image.pixels.clone(), [image.size[0], image.size[1]]));
                }
            }
        });
        if let Some((pixels, [w, h])) = captured {
            let mut rgba = Vec::with_capacity(pixels.len() * 4);
            for c in &pixels {
                // ColorImage from the painter is premultiplied; undo it for PNG.
                let a = c.a() as u16;
                let (r, g, b) = if a == 0 {
                    (0, 0, 0)
                } else if a == 255 {
                    (c.r(), c.g(), c.b())
                } else {
                    let scale = 255.0 / a as f32;
                    (
                        ((c.r() as f32 * scale).min(255.0)) as u8,
                        ((c.g() as f32 * scale).min(255.0)) as u8,
                        ((c.b() as f32 * scale).min(255.0)) as u8,
                    )
                };
                rgba.extend_from_slice(&[r, g, b, c.a()]);
            }
            if let Some(buffer) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                let _ = buffer.save(&path);
                tracing::info!("screenshot saved to {path}");
            }
        }
    }

    pub fn logout(&mut self) {
        self.command(Command::Logout);
        let mut store = Store::default();
        Self::load_ui_preferences_into(&mut store);
        // Reaction frecency is per Discord account; drop the previous
        // account's local history (the next session re-fetches settings-proto/2).
        store.reaction_frecency.clear();
        self.store = store;
        let ctx = self.ctx.clone();
        self.refresh_theme(&ctx);
        self.save_ui_preferences();
        self.store.push_toast(ToastKind::Info, "You have been logged out");
        self.demo_ticker = None;
        self.nav_back.clear();
        self.nav_forward.clear();
    }

    /// Pick our own presence status from the account status menu. Mirrors the
    /// official client: updates the local status immediately, keeps the custom
    /// status activity, and sends gateway op 3 (`invisible` tells Discord to
    /// show us offline to everyone else).
    pub fn set_status(&mut self, status: aether_models::PresenceStatus) {
        use aether_models::PresenceStatus;
        self.store.my_status = status;
        let me_id = self.store.me.as_ref().map(|m| m.id);
        if let Some(uid) = me_id {
            let entry = self.store.presences.entry(uid).or_default();
            entry.status = if status == PresenceStatus::Invisible {
                PresenceStatus::Offline
            } else {
                status
            };
        }
        // Preserve any custom status (type-4 activity) in the presence update.
        let custom_status = self
            .store
            .presences
            .get(&me_id.unwrap_or(0))
            .and_then(|p| p.custom_status.clone());
        self.command(Command::SetStatus {
            status: status.as_str().to_string(),
            custom_status,
        });
    }

    // ── Event pump ──────────────────────────────────────────────────────

    fn poll_events(&mut self) {
        let mut handled = 0;
        while handled < 200 {
            let ev = if let Some(ticker) = &self.demo_ticker {
                if let Ok(ev) = ticker.rx.try_recv() {
                    ev
                } else if let Ok(ev) = self.net.rx.try_recv() {
                    ev
                } else {
                    break;
                }
            } else if let Ok(ev) = self.net.rx.try_recv() {
                ev
            } else {
                break;
            };
            handled += 1;
            self.apply_event(ev);
        }
    }

    fn apply_event(&mut self, ev: UiEvent) {
        match ev {
            UiEvent::Login(login) => match login {
                LoginEvent::Busy(text) => {
                    self.store.login.busy = (!text.is_empty()).then(|| text);
                    self.store.login.error = None;
                }
                LoginEvent::TotpRequired { ticket } => {
                    self.store.login.busy = None;
                    self.store.login.step =
                        crate::store::LoginStep::Totp { ticket };
                }
                LoginEvent::Success => {
                    self.store.login = crate::store::LoginUi::default();
                    self.close_login_page();
                    self.nav_back.clear();
                    self.nav_forward.clear();
                    if views::loading::should_show(self.store.demo) {
                        // Official post-login transition: show the full-window
                        // connecting screen until gateway READY populates the
                        // client (including after in-app password recovery).
                        self.begin_connecting_screen(Mode::Main);
                    } else {
                        self.store.mode = Mode::Main;
                    }
                    self.store.push_toast(ToastKind::Success, "Signed in");
                }
                LoginEvent::Failed(text) => {
                    self.store.login.busy = None;
                    self.store.login.error = Some(text);
                }
                LoginEvent::WebOpened => {
                    self.store.login.busy =
                        Some("Waiting for the browser sign-in window…".into());
                }
                LoginEvent::OpenPage => {
                    // RustCord-style embedded login page (passkeys included).
                    if !self.open_login_page() {
                        // Fall back to the separate sign-in window if the page
                        // can't be embedded in this window.
                        self.command(Command::OpenWebLogin);
                    }
                }
            },
            UiEvent::Qr(qr) => {
                if let QrEvent::Waiting(url) = &qr {
                    self.qr_texture = Some(make_qr_texture(&self.ctx, url));
                }
                qr_event_into_login(&mut self.store.login, &qr);
            }
            UiEvent::Gateway(state) => {
                if state != self.store.gateway {
                    match &state {
                        GatewayState::Connected => {
                            self.store.push_toast(ToastKind::Success, "Gateway connected");
                        }
                        GatewayState::Disconnected => {
                            self.store.push_toast(ToastKind::Info, "Gateway disconnected");
                        }
                        GatewayState::Connecting => {}
                        GatewayState::Error(e) => {
                            self.store.push_toast(ToastKind::Error, e.clone());
                            if e.contains("Session expired") {
                                // The saved token was rejected (close 4004):
                                // clear it and drop back to the login screen so
                                // the user can sign in again.
                                self.command(Command::Logout);
                                self.store = Store::default();
                                self.loading_screen = None;
                                self.loading_next = Mode::Login;
                                self.store
                                    .push_toast(ToastKind::Error, "Session expired — sign in again");
                                self.demo_ticker = None;
                            }
                        }
                    }
                }
                self.store.gateway = state;
            }
            UiEvent::Ready {
                user,
                guilds,
                dms,
                auth_session_id_hash,
            } => {
                if let Some(loading) = self.loading_screen.as_mut() {
                    loading.mark_ready();
                }
                self.store.me = Some(user);
                self.store.auth_session_id_hash = auth_session_id_hash;
                // New gateway session: presence starts on Online (IDENTIFY)
                // and thread lists are re-delivered by READY.
                self.store.my_status = aether_models::PresenceStatus::Online;
                self.store.threads.clear();
                self.store.archived_threads.clear();
                self.store.archived_loaded.clear();
                let guild_order: Vec<u64> = guilds.iter().map(|g| g.id).collect();
                // Lenient: one malformed entry must not drop the rest.
                for g in guilds {
                    let gid = g.id;
                    for ch in &g.channels {
                        self.store.channels.insert(ch.id, ch.clone());
                    }
                    let list = g.channels.iter().map(|c| c.id).collect::<Vec<_>>();
                    self.store.guild_channels.insert(gid, list);
                    self.store.guilds.insert(gid, g);
                }
                for dm in dms {
                    self.store.channels.insert(dm.id, dm.clone());
                    if !self.store.dms.contains(&dm.id) {
                        self.store.dms.push(dm.id);
                    }
                }
                self.loading.clear();
                self.members_requested.clear();
                self.store.channel_errors.clear();
                self.store.profiles.clear();
                self.store.profiles_requested.clear();
                self.pending_channel_fallback = false;
                self.nav_back.clear();
                self.nav_forward.clear();
                // Debug aid: AETHER_DEBUG_OPEN_DM=<index> opens the Nth DM as
                // soon as READY arrives (live profile inspection).
                if let Ok(v) = std::env::var("AETHER_DEBUG_OPEN_DM") {
                    if !v.trim().is_empty() {
                        let idx: usize = v.trim().parse().unwrap_or(0);
                        if let Some(cid) = self.store.dms.get(idx).copied() {
                            self.select_channel(cid);
                        }
                    }
                }
                // Debug aid: AETHER_DEBUG_OPEN_GROUP=<index> opens the Nth
                // group DM as soon as READY arrives.
                if let Ok(v) = std::env::var("AETHER_DEBUG_OPEN_GROUP") {
                    if !v.trim().is_empty() {
                        let idx: usize = v.trim().parse().unwrap_or(0);
                        let groups: Vec<u64> = self
                            .store
                            .dms
                            .iter()
                            .copied()
                            .filter(|id| {
                                self.store
                                    .channels
                                    .get(id)
                                    .is_some_and(|c| c.is_group_dm())
                            })
                            .collect();
                        if let Some(cid) = groups.get(idx).copied() {
                            self.select_channel(cid);
                        }
                    }
                }
                // Debug aid: AETHER_DEBUG_OPEN_GUILD=<index> opens the Nth
                // READY guild (live channel/member inspection).
                if let Ok(v) = std::env::var("AETHER_DEBUG_OPEN_GUILD") {
                    if !v.trim().is_empty() {
                        let idx: usize = v.trim().parse().unwrap_or(0);
                        if let Some(gid) = guild_order.get(idx).copied() {
                            self.select_guild(gid);
                        }
                    }
                }
                // Debug aid: AETHER_DEBUG_OPEN_CHANNEL=<channel id> opens a
                // specific text channel/DM from READY (live UI inspection).
                if let Ok(v) = std::env::var("AETHER_DEBUG_OPEN_CHANNEL") {
                    if let Ok(cid) = v.trim().parse::<u64>() {
                        if let Some(ch) = self.store.channels.get(&cid).cloned() {
                            self.store.selected_guild = ch.guild_id;
                            self.select_channel(cid);
                        }
                    }
                }
            }
            UiEvent::GuildOrderLoaded(order) => {
                self.store.guild_order = order;
            }
            UiEvent::ReactionFrecencyLoaded(items) => {
                self.store.merge_reaction_frecency(
                    items
                        .into_iter()
                        .map(|(key, score, uses)| crate::store::ReactionFrecencyEntry {
                            key,
                            score,
                            uses,
                        })
                        .collect(),
                );
                self.save_ui_preferences();
            }
            UiEvent::GuildCreate(guild) => {
                for ch in &guild.channels {
                    self.store.channels.insert(ch.id, ch.clone());
                }
                let gid = guild.id;
                // Keep Discord's channel order from the payload (it is already
                // ordered by position/built-in chain); categories and their
                // children are then grouped by `Store::sidebar_groups`.
                let list = guild.channels.iter().map(|c| c.id).collect::<Vec<_>>();
                self.store.guilds.insert(gid, guild);
                self.store.guild_channels.insert(gid, list);
            }
            UiEvent::MessagesLoaded { channel_id, mut messages, older } => {
                self.loading.remove(&channel_id);
                self.store.channel_errors.remove(&channel_id);
                if self.store.selected_channel == Some(channel_id) && !older {
                    self.pending_channel_fallback = false;
                }
                messages.sort_by_key(|m| m.id);
                // Recent history also feeds the Mentions inbox (deduplicated).
                let guild_id = self.store.guild_of_channel(channel_id);
                for m in &messages {
                    self.store.record_mention(guild_id, m);
                }
                // The latest page tells us the channel's newest message id
                // (keeps DM recency accurate even if READY omitted it).
                if !older {
                    if let Some(last) = messages.last() {
                        self.store.set_last_message(channel_id, last.id);
                    }
                }
                let entry = self.store.messages.entry(channel_id).or_default();
                if older {
                    // dedupe + prepend
                    let existing: HashSet<u64> = entry.iter().map(|m| m.id).collect();
                    for m in messages.into_iter().rev() {
                        if !existing.contains(&m.id) {
                            entry.insert(0, m);
                        }
                    }
                } else if entry.is_empty() {
                    *entry = messages;
                }
            }
            UiEvent::MessagesFailed { channel_id, error } => {
                self.loading.remove(&channel_id);
                tracing::warn!("loading messages for channel {channel_id} failed: {error}");
                self.store.channel_errors.insert(channel_id, error);
                if self.pending_channel_fallback
                    && self.store.selected_channel == Some(channel_id)
                {
                    // The auto-picked channel isn't readable with this account.
                    // Land on the next text channel that hasn't failed, like
                    // Discord does when you open a server.
                    let next = self.store.selected_guild.and_then(|gid| {
                        self.store
                            .sidebar_groups(gid)
                            .into_iter()
                            .flat_map(|g| g.channels)
                            .find(|c| {
                                c.is_text()
                                    && c.id != channel_id
                                    && !self.store.channel_errors.contains_key(&c.id)
                            })
                            .map(|c| c.id)
                    });
                    if let Some(next) = next {
                        self.select_channel_inner(next);
                    } else {
                        self.pending_channel_fallback = false;
                    }
                }
            }
            UiEvent::MessageCreated(m) => {
                let cid = m.channel_id;
                let is_selected = self.store.selected_channel == Some(cid);
                let guild_id = self.store.guild_of_channel(cid);
                let from_me = self
                    .store
                    .me
                    .as_ref()
                    .is_some_and(|me| me.id == m.author.id);
                let is_dm_like = self
                    .store
                    .channels
                    .get(&cid)
                    .map(|c| c.is_dm())
                    .unwrap_or(false);
                // A real mention: @everyone/@here, a user mention of us, or
                // `<@our id>` in the content; unread DMs count as mentions too.
                let mention = self.store.message_mentions_me(&m) || (is_dm_like && !from_me);
                self.store.record_mention(guild_id, &m);
                let mid = m.id;
                let entry = self.store.messages.entry(cid).or_default();
                let inserted = if !entry.iter().any(|e| e.id == mid) {
                    entry.push(m);
                    true
                } else {
                    false
                };
                if inserted {
                    self.store.set_last_message(cid, mid);
                    self.note_thread_activity(cid, mid);
                    if !is_selected && !from_me {
                        self.store.unread_channels.insert(cid);
                        if mention
                            && (matches!(
                                self.store.gateway,
                                GatewayState::Connected | GatewayState::Connecting
                            ) || self.store.demo)
                        {
                            *self.store.mention_counts.entry(cid).or_insert(0) += 1;
                        }
                    }
                }
            }
            UiEvent::MessageUpdated(m) => {
                let channel_id = if m.channel_id != 0
                    && self.store.messages.contains_key(&m.channel_id)
                {
                    Some(m.channel_id)
                } else {
                    self.store
                        .messages
                        .iter()
                        .find(|(_, list)| list.iter().any(|e| e.id == m.id))
                        .map(|(cid, _)| *cid)
                        .or(Some(m.channel_id))
                };
                if let Some(cid) = channel_id {
                    if let Some(list) = self.store.messages.get_mut(&cid) {
                        if let Some(existing) = list.iter_mut().find(|e| e.id == m.id) {
                            existing.content = m.content.clone();
                            existing.edited_timestamp = m.edited_timestamp;
                            // Call system messages get updated with their `call`
                            // object (ended_timestamp / duration) when the call
                            // ends; keep every call field from the update.
                            if m.call.is_some() {
                                existing.call = m.call.clone();
                            }
                            if existing.kind == 0 && m.kind != 0 {
                                existing.kind = m.kind;
                            }
                            // Poll updates (e.g. finalized results / expiry)
                            // arrive as partial MESSAGE_UPDATEs: keep the
                            // existing vote reactions unless the update
                            // carries a new poll payload.
                            if let Some(poll) = m.poll.clone() {
                                existing.poll = Some(poll);
                                if !m.reactions.is_empty() {
                                    existing.reactions = m.reactions.clone();
                                }
                            }
                        }
                    }
                }
            }
            UiEvent::MessagesAround { channel_id, result } => match result {
                Ok(mut messages) => {
                    messages.sort_by_key(|m| m.id);
                    if messages.is_empty() {
                        if self
                            .store
                            .pending_jump
                            .is_some_and(|(cid, _)| cid == channel_id)
                        {
                            self.store.pending_jump = None;
                            self.store.push_toast(
                                ToastKind::Info,
                                "Original message could not be found.",
                            );
                        }
                    } else {
                        self.store.messages.insert(channel_id, messages);
                    }
                }
                Err(e) => {
                    if self
                        .store
                        .pending_jump
                        .is_some_and(|(cid, _)| cid == channel_id)
                    {
                        self.store.pending_jump = None;
                    }
                    self.store
                        .push_toast(ToastKind::Error, format!("Could not jump to message: {e}"));
                }
            },
            UiEvent::MessagePinned {
                channel_id,
                message_id,
                pinned,
            } => {
                self.store.apply_pinned(channel_id, message_id, pinned);
                self.store.push_toast(
                    ToastKind::Success,
                    if pinned {
                        "Message pinned"
                    } else {
                        "Message unpinned"
                    },
                );
            }
            UiEvent::MessageDeleted { channel_id, message_id } => {
                self.store.forget_message(channel_id, message_id);
            }
            UiEvent::Typing { channel_id, user_id, name } => {
                if let Some(n) = name.clone() {
                    self.store.user_names.entry(user_id).or_insert(n);
                }
                self.store
                    .typing
                    .entry(channel_id)
                    .or_default()
                    .insert(user_id, std::time::Instant::now());
            }
            UiEvent::CallUpdate {
                channel_id,
                ringing,
                deleted,
            } => {
                if deleted {
                    if self
                        .store
                        .call
                        .as_ref()
                        .is_some_and(|c| c.channel_id == channel_id)
                    {
                        let was_active = self
                            .store
                            .call
                            .as_ref()
                            .is_some_and(|c| c.phase == crate::store::CallPhase::Active);
                        self.store.call = None;
                        if was_active {
                            self.store.push_toast(ToastKind::Info, "Call ended");
                        }
                    }
                } else {
                    let me_id = self.store.me.as_ref().map(|m| m.id);
                    let same = self
                        .store
                        .call
                        .as_ref()
                        .is_some_and(|c| c.channel_id == channel_id);
                    if same {
                        if let Some(call) = self.store.call.as_mut() {
                            if call.phase == crate::store::CallPhase::Outgoing
                                && ringing.is_empty()
                            {
                                call.phase = crate::store::CallPhase::Connecting;
                            }
                            call.ringing = ringing.clone();
                        }
                    } else if let Some(me) = me_id {
                        if ringing.contains(&me) {
                            let busy = self
                                .store
                                .call
                                .as_ref()
                                .is_some_and(|c| c.phase == crate::store::CallPhase::Active);
                            if !busy {
                                self.store.call = Some(crate::store::CallState {
                                    channel_id,
                                    video: false,
                                    phase: crate::store::CallPhase::Incoming,
                                    started: None,
                                    opened_at: std::time::Instant::now(),
                                    participants: Vec::new(),
                                    ringing,
                                });
                            }
                        }
                    }
                }
            }
            UiEvent::VoiceStateUpdate {
                guild_id: _,
                channel_id,
                user_id,
                self_mute: _,
                self_deaf: _,
                self_video,
            } => {
                let me_id = self.store.me.as_ref().map(|m| m.id);
                if Some(user_id) == me_id {
                    match channel_id {
                        Some(cid) => {
                            if let Some(call) = self.store.call.as_mut() {
                                if call.channel_id == cid {
                                    if call.phase != crate::store::CallPhase::Active {
                                        call.phase = crate::store::CallPhase::Active;
                                        call.started = Some(std::time::Instant::now());
                                    }
                                    call.video = self_video;
                                    call.ringing.retain(|id| *id != user_id);
                                    if !call.participants.contains(&user_id) {
                                        call.participants.push(user_id);
                                    }
                                }
                            } else if self
                                .store
                                .channels
                                .get(&cid)
                                .is_some_and(|ch| ch.is_dm())
                            {
                                self.store.call = Some(crate::store::CallState {
                                    channel_id: cid,
                                    video: self_video,
                                    phase: crate::store::CallPhase::Active,
                                    started: Some(std::time::Instant::now()),
                                    opened_at: std::time::Instant::now(),
                                    participants: vec![user_id],
                                    ringing: Vec::new(),
                                });
                            }
                        }
                        None => {
                            if self.store.call.as_ref().is_some_and(|c| {
                                c.phase != crate::store::CallPhase::Incoming
                            }) {
                                self.store.call = None;
                            }
                        }
                    }
                } else if let Some(cid) = channel_id {
                    if let Some(call) = self.store.call.as_mut() {
                        if call.channel_id == cid {
                            if !call.participants.contains(&user_id) {
                                call.participants.push(user_id);
                            }
                            call.ringing.retain(|id| *id != user_id);
                        }
                    }
                }
            }
            UiEvent::PresenceUpdate { user_id, status, custom_status, activities } => {
                // Presence updates from other clients for our own account
                // (e.g. status changed in the official client) keep the
                // account status menu in sync; an "offline" echo while we
                // picked Invisible must not overwrite it.
                let is_me = self.store.me.as_ref().is_some_and(|m| m.id == user_id);
                if is_me && status != aether_models::PresenceStatus::Offline {
                    self.store.my_status = status;
                }
                self.store.presences.insert(
                    user_id,
                    aether_models::Presence {
                        status,
                        custom_status,
                        activities,
                    },
                );
            }
            UiEvent::UserUpdate {
                user,
                styles_present,
            } => {
                self.store.update_user_everywhere(&user, styles_present);
            }
            UiEvent::ProfileLoaded { user_id, profile } => {
                // `None` records an attempted fetch so we don't retry every
                // frame; the UI then falls back to locally known user data.
                if let Some(profile) = profile {
                    if let Some(user) = profile.user.clone() {
                        self.store.update_user_everywhere(&user, false);
                    }
                    let styles = profile.display_name_styles();
                    self.store.profiles.insert(user_id, profile);
                    // The profile endpoint is authoritative for display-name
                    // styles: propagate it to the DM list/sidebar, member list
                    // and cached message authors too.
                    self.store.apply_user_styles(user_id, styles);
                } else {
                    self.store.profiles.insert(user_id, Default::default());
                }
            }
            UiEvent::RelationshipsLoaded { relationships } => {
                self.store.relationships.clear();
                for rel in relationships {
                    if rel.id != 0 && rel.kind != aether_models::relationship::REL_NONE {
                        self.store.relationships.insert(rel.id, rel);
                    }
                }
            }
            UiEvent::RelationshipAdded(rel) => {
                if rel.kind == aether_models::relationship::REL_NONE {
                    self.store.relationships.shift_remove(&rel.id);
                } else if rel.id != 0 {
                    self.store.relationships.insert(rel.id, rel);
                }
            }
            UiEvent::RelationshipRemoved { user_id } => {
                self.store.relationships.shift_remove(&user_id);
            }
            UiEvent::FriendActionResult(result) => {
                self.store.add_friend_busy = false;
                match result {
                    Ok(msg) => {
                        if !self.store.add_friend_input.trim().is_empty() {
                            self.store.add_friend_input.clear();
                        }
                        self.store.push_toast(ToastKind::Success, msg);
                    }
                    Err(e) => {
                        self.store.push_toast(ToastKind::Error, e);
                    }
                }
            }
            UiEvent::DmOpened(channel) => {
                let id = channel.id;
                self.store.channels.insert(id, channel);
                if !self.store.dms.contains(&id) {
                    self.store.dms.push(id);
                }
                self.select_channel(id);
            }
            UiEvent::PrivateChannelUpsert(channel) => {
                let id = channel.id;
                let mut channel = channel;
                // Partial CHANNEL_UPDATE payloads for group DMs may omit the
                // recipients / icon; keep the cached ones in that case.
                if channel.recipients.is_empty() {
                    if let Some(old) = self.store.channels.get(&id) {
                        channel.recipients = old.recipients.clone();
                        if channel.icon.is_none() {
                            channel.icon = old.icon.clone();
                        }
                    }
                }
                self.store.channels.insert(id, channel);
                if !self.store.dms.contains(&id) {
                    self.store.dms.push(id);
                }
            }
            UiEvent::PrivateChannelDeleted { channel_id } => {
                self.store.dms.retain(|id| *id != channel_id);
                self.store.channels.remove(&channel_id);
                self.store.messages.remove(&channel_id);
                self.store.pins.remove(&channel_id);
                self.store.draft_replies.remove(&channel_id);
                self.store
                    .mentions_inbox
                    .retain(|e| e.message.channel_id != channel_id);
                if self.store.selected_channel == Some(channel_id) {
                    self.store.selected_channel = None;
                }
                if self
                    .store
                    .pending_delete
                    .as_ref()
                    .is_some_and(|p| p.channel_id == channel_id)
                {
                    self.store.pending_delete = None;
                }
            }
            UiEvent::PrivateRecipient {
                channel_id,
                user,
                add,
            } => {
                let uid = user.id;
                if let Some(ch) = self.store.channels.get_mut(&channel_id) {
                    if add {
                        if !ch.recipients.iter().any(|u| u.id == uid) {
                            ch.recipients.push(user);
                        }
                    } else {
                        ch.recipients.retain(|u| u.id != uid);
                    }
                }
                if add {
                    self.ensure_profile(uid, None);
                }
            }
            UiEvent::ReactionEvent { channel_id, message_id, emoji, user_id, action } => {
                self.store
                    .apply_reaction_event(channel_id, message_id, &emoji, user_id, action);
            }
            UiEvent::PollVoteResult {
                channel_id,
                message_id,
                result,
            } => {
                views::poll::on_vote_result(self, channel_id, message_id, result);
            }
            UiEvent::PollSendResult { result } => {
                views::poll::on_poll_send_result(self, result);
            }
            UiEvent::PollVotesSynced {
                channel_id,
                message_id,
                votes,
            } => {
                self.store
                    .apply_poll_votes_synced(channel_id, message_id, &votes);
            }
            UiEvent::MessagesBulkDeleted { channel_id, ids } => {
                for message_id in ids {
                    self.store.forget_message(channel_id, message_id);
                }
            }
            UiEvent::ThreadUpsert(thread) => {
                let id = thread.id;
                let parent = thread.parent_id;
                self.store.upsert_thread(thread);
                // Debug aid: AETHER_DEBUG_OPEN_THREAD=1 opens the first thread
                // the gateway delivers (and loads its archived siblings), for
                // live read-only inspection.
                if std::env::var("AETHER_DEBUG_OPEN_THREAD").as_deref() == Ok("1")
                    && !self
                        .store
                        .selected_channel
                        .map(|c| self.store.threads.contains_key(&c))
                        .unwrap_or(false)
                {
                    if let Some(pid) = parent {
                        if !self.store.demo && !self.store.archived_loaded.contains(&pid) {
                            self.command(Command::LoadArchivedThreads { channel_id: pid });
                        }
                    }
                    self.open_thread(id);
                }
            }
            UiEvent::ThreadDelete { thread_id } => {
                let removed = self.store.remove_thread(thread_id);
                if self.store.selected_channel == Some(thread_id) {
                    if let Some(parent) = removed.and_then(|t| t.parent_id) {
                        if self.store.channels.contains_key(&parent) {
                            self.select_channel(parent);
                        } else {
                            self.store.selected_channel = None;
                        }
                    } else {
                        self.store.selected_channel = None;
                    }
                }
            }
            UiEvent::ThreadMembersUpdate { thread_id, member_count } => {
                if let Some(t) = self.store.threads.get_mut(&thread_id) {
                    if let Some(n) = member_count {
                        t.member_count = Some(n);
                    }
                    let updated = t.clone();
                    self.store.channels.insert(thread_id, updated);
                }
            }
            UiEvent::ThreadCreated(result) => {
                self.new_thread_busy = false;
                match result {
                    Ok(thread) => {
                        let id = thread.id;
                        let name = thread.name.clone();
                        let guild = thread
                            .guild_id
                            .or(self.new_thread_guild)
                            .or(self.store.selected_guild);
                        self.store.upsert_thread(thread);
                        self.new_thread_open = false;
                        self.new_thread_error = None;
                        self.store.push_toast(
                            ToastKind::Success,
                            format!("Thread \"{name}\" created"),
                        );
                        if let Some(g) = guild {
                            if self.store.selected_guild != Some(g) {
                                self.store.selected_guild = Some(g);
                                self.ensure_members(g);
                            }
                        }
                        self.open_thread(id);
                    }
                    Err(e) => {
                        self.new_thread_error = Some(e);
                    }
                }
            }
            UiEvent::ArchivedThreadsLoaded { channel_id, threads, has_more: _ } => {
                self.store.archived_loaded.insert(channel_id);
                for t in &threads {
                    self.store.upsert_thread(t.clone());
                }
                self.store.archived_threads.insert(channel_id, threads);
            }
            UiEvent::MembersLoaded { guild_id, members } => {                // GUILD_CREATE and each GUILD_MEMBERS_CHUNK merge by user id;
                // later data (full chunks) refreshes the partial initial set.
                let entry = self.store.members.entry(guild_id).or_default();
                if entry.is_empty() {
                    *entry = members;
                } else {
                    let mut index: HashMap<u64, usize> = entry
                        .iter()
                        .enumerate()
                        .map(|(i, m)| (m.user_id(), i))
                        .collect();
                    for m in members {
                        let uid = m.user_id();
                        if uid != 0 {
                            if let Some(&i) = index.get(&uid) {
                                entry[i] = m;
                                continue;
                            }
                            index.insert(uid, entry.len());
                        }
                        entry.push(m);
                    }
                }
            }
            UiEvent::PinsLoaded { channel_id, pins } => {
                self.store.pins.insert(channel_id, pins);
            }
            UiEvent::GifResults { kind, query, result } => match kind {
                aether_net::events::GifQueryKind::Trending => {
                    self.store.gif_trending_loading = false;
                    match result {
                        Ok(items) => {
                            self.store.gif_trending = items;
                            self.store.gif_trending_loaded = true;
                            self.store.gif_trending_error = None;
                        }
                        Err(e) => {
                            self.store.gif_trending_error = Some(e);
                        }
                    }
                }
                aether_net::events::GifQueryKind::Search => {
                    if query == self.store.gif_query.trim() {
                        self.store.gif_search_loading = false;
                        match result {
                            Ok(items) => {
                                self.store.gif_results = items;
                                self.store.gif_results_query = query;
                                self.store.gif_search_error = None;
                            }
                            Err(e) => {
                                self.store.gif_results.clear();
                                self.store.gif_results_query.clear();
                                self.store.gif_search_error = Some(e);
                            }
                        }
                    }
                }
            },
            UiEvent::JoinGuildResult(result) => {
                self.add_server_busy = false;
                match result {
                    Ok(name) => {
                        self.add_server_open = false;
                        self.add_server_code.clear();
                        self.add_server_error = None;
                        self.store
                            .push_toast(ToastKind::Success, format!("Joined {name}"));
                    }
                    Err(e) => {
                        self.add_server_error = Some(e);
                    }
                }
            }
            UiEvent::PageAnswer { json } => {
                // Hand the relayed answer to the embedded login page.
                if let Some(page) = self.login_page.as_ref() {
                    if let Ok(answer) = serde_json::from_str::<PageAnswer>(&json) {
                        page.deliver(&answer);
                    }
                }
            }
            UiEvent::ForgotPasswordResult(result) => {
                self.store.login.resetting = false;
                match result {
                    Ok(aether_net::events::ForgotPasswordMethod::OneTimeLogin) => {
                        self.store.login.reset_ok = true;
                        self.store.login.reset_message = Some(
                            "Recovery email sent. Check your inbox, click \"Use emailed link\", and paste the Reset Password link (or the one-time link) from the email."
                                .into(),
                        );
                    }
                    Ok(aether_net::events::ForgotPasswordMethod::PasswordReset) => {
                        self.store.login.reset_ok = true;
                        self.store.login.reset_message = Some(
                            "Password reset email sent. Check your inbox, click \"Use emailed link\", and paste the Reset Password link from the email."
                                .into(),
                        );
                    }
                    Err(e) => {
                        self.store.login.reset_ok = false;
                        self.store.login.reset_message = Some(e);
                    }
                }
            }
            UiEvent::ResetLinkResult(result) => {
                self.store.login.reset_link_busy = false;
                match result {
                    Ok(aether_net::events::ResetLinkOutcome::LoggedIn) => {}
                    Ok(aether_net::events::ResetLinkOutcome::MfaRequired {
                        token,
                        ticket,
                        methods,
                    }) => {
                        self.store.login.reset_mfa_token = Some(token);
                        self.store.login.reset_mfa_ticket = Some(ticket);
                        self.store.login.reset_mfa_methods = methods.clone();
                        self.store.login.reset_mfa_method =
                            if methods.iter().any(|m| m == "totp") {
                                "totp".into()
                            } else if methods.iter().any(|m| m == "backup") {
                                "backup".into()
                            } else {
                                methods.first().cloned().unwrap_or_default()
                            };
                        self.store.login.reset_mfa_code.clear();
                        self.store.login.reset_link_error = None;
                    }
                    Err(e) => {
                        self.store.login.reset_link_error = Some(e);
                    }
                }
            }
            UiEvent::OpenLink { url } => {
                self.ctx.open_url(egui::OpenUrl::new_tab(url));
            }
            UiEvent::AccountStandingLoaded { result } => {
                self.store.account_standing_loading = false;
                match result {
                    Ok(hub) => {
                        self.store.account_standing = Some(hub);
                        self.store.account_standing_error = None;
                    }
                    Err(e) => {
                        self.store.account_standing_error = Some(e);
                    }
                }
            }
            UiEvent::SessionsLoaded { result } => {
                self.store.sessions_loading = false;
                match result {
                    Ok(list) => {
                        self.store.sessions = Some(list);
                        self.store.sessions_error = None;
                    }
                    Err(e) => {
                        self.store.sessions_error = Some(e);
                    }
                }
            }
            UiEvent::SessionsLoggedOut { result } => match result {
                Ok(hashes) => {
                    if let Some(list) = self.store.sessions.as_mut() {
                        list.retain(|s| !hashes.contains(&s.id_hash));
                    }
                    let n = hashes.len();
                    self.store.push_toast(
                        ToastKind::Success,
                        if n == 1 {
                            "Logged out of device".to_string()
                        } else {
                            format!("Logged out of {n} devices")
                        },
                    );
                }
                Err(e) => self.store.push_toast(ToastKind::Error, e),
            },
            UiEvent::AccountUpdated { kind, result } => match result {
                Ok((user, token)) => {
                    self.store.me = Some(user);
                    if let Some(t) = token {
                        self.store.token = Some(t.clone());
                        let _ = aether_auth::keyring::save_token(&t);
                    }
                    views::settings::on_account_updated(&self.ctx, kind);
                    let msg = match kind {
                        AccountUpdateKind::Username => "Username updated",
                        AccountUpdateKind::Email => {
                            "Email updated. Check your inbox to verify your new email."
                        }
                        AccountUpdateKind::Password => "Password updated",
                    };
                    self.store.push_toast(ToastKind::Success, msg);
                }
                Err(e) => views::settings::on_account_error(&self.ctx, &e),
            },
            UiEvent::EmailCodeSent(result) => match result {
                Ok(()) => views::settings::on_email_code_sent(&self.ctx),
                Err(e) => views::settings::on_account_error(&self.ctx, &e),
            },
            UiEvent::EmailCodeVerified(result) => match result {
                Ok(token) => views::settings::on_email_code_verified(&self.ctx, token),
                Err(e) => views::settings::on_account_error(&self.ctx, &e),
            },
            UiEvent::AccountRemoved { deleted, result } => match result {
                Ok(()) => {
                    views::settings::reset_overlay_state(&self.ctx);
                    self.logout();
                    self.store.push_toast(
                        ToastKind::Success,
                        if deleted {
                            "Your account has been permanently closed"
                        } else {
                            "Your account has been disabled"
                        },
                    );
                }
                Err(e) => views::settings::on_account_error(&self.ctx, &e),
            },
            UiEvent::DataHarvestUpdated { result } => {
                self.store.harvest_loading = false;
                match result {
                    Ok(status) => {
                        self.store.harvest_status = Some(status);
                        self.store.harvest_error = None;
                        views::settings::on_harvest_requested(&self.ctx);
                        self.store.push_toast(
                            ToastKind::Success,
                            "Data request submitted. We'll email you when your data package is ready.",
                        );
                    }
                    Err(e) => {
                        self.store.harvest_error = Some(e.clone());
                        views::settings::on_account_error(&self.ctx, &e);
                    }
                }
            }
            UiEvent::Toast { kind, text } => {
                // A REST 401 means Discord revoked this session (flagged or
                // expired): stop using the dead token and return to sign-in
                // instead of letting the user retry into more 401s.
                if kind == ToastKind::Error
                    && text.contains("401")
                    && text.to_ascii_lowercase().contains("unauthorized")
                {
                    self.command(Command::Logout);
                    self.store = Store::default();
                    self.store.push_toast(
                        ToastKind::Error,
                        "Session expired — sign in again",
                    );
                    self.demo_ticker = None;
                    self.nav_back.clear();
                    self.nav_forward.clear();
                } else {
                    self.store.push_toast(kind, text);
                }
            }
        }
    }
}

/// Build the QR texture for the remote-auth URL (white-on-transparent so it
/// can sit on the white card).
fn make_qr_texture(ctx: &Context, url: &str) -> TextureHandle {
    use qrcode::QrCode;
    let code = QrCode::new(url.as_bytes()).unwrap_or_else(|_| QrCode::new(b"aether").unwrap());
    let colors = code.to_colors();
    let width = code.width();
    let height = width;
    let scale = 4;
    let w = width * scale;
    let h = height * scale;
    let mut pixels = vec![Color32::WHITE; w * h];
    for y in 0..h {
        for x in 0..w {
            let src = colors[(y / scale) * width + (x / scale)];
            if src == qrcode::Color::Dark {
                pixels[y * w + x] = Color32::BLACK;
            }
        }
    }
    let image = ColorImage::new([w, h], pixels);
    ctx.load_texture("qr-code", image, TextureOptions::NEAREST)
}

impl eframe::App for AetherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 1. drain background events
        self.poll_events();
        self.tick_call();

        // 2. upload finished image decodes
        self.textures.pump(ctx);

        // 2b. startup splash window (official Discord updater splash)
        if self.store.mode == Mode::Splash {
            let action = match self.splash.as_mut() {
                Some(splash) => splash.update(ctx),
                None => views::splash::SplashAction::Finished,
            };
            match action {
                views::splash::SplashAction::Continue => {
                    self.maybe_screenshot(ctx);
                    return;
                }
                views::splash::SplashAction::StartClosing => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                        1400.0, 860.0,
                    )));
                    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                        960.0, 560.0,
                    )));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
                    let target = egui::vec2(1400.0, 860.0);
                    if let Some(ms) = ctx.input(|i| i.viewport().monitor_size) {
                        if ms.x > 1.0 && ms.y > 1.0 {
                            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(
                                egui::pos2((ms.x - target.x) / 2.0, (ms.y - target.y) / 2.0),
                            ));
                        }
                    }
                    self.maybe_screenshot(ctx);
                    return;
                }
                views::splash::SplashAction::Finished => {
                    self.splash = None;
                    if views::loading::should_show(self.store.demo) {
                        // The main window is now 1400x860: hand off to the
                        // official full-window boot/connecting overlay first,
                        // waiting for READY when restoring a saved session.
                        self.begin_connecting_screen(self.splash_next);
                        ctx.request_repaint();
                        return;
                    }
                    self.store.mode = self.splash_next;
                    ctx.request_repaint();
                    // Fall through and draw the normal UI at the new size.
                }
            }
        }

        // 2c. official full-window app-boot / connecting overlay
        if self.store.mode == Mode::Loading {
            let action = match self.loading_screen.as_mut() {
                Some(loading) => loading.tick(ctx),
                None => views::loading::LoadingAction::Finished,
            };
            match action {
                views::loading::LoadingAction::Continue => {
                    if let Some(loading) = self.loading_screen.as_mut() {
                        loading.paint(ctx, None);
                    }
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                    self.maybe_screenshot(ctx);
                    return;
                }
                views::loading::LoadingAction::Fading { elapsed_ms } => {
                    // Official exit: the real client UI is already mounted
                    // underneath and the overlay fades out over it while the
                    // spinner scales to 0.5. Draw the destination mode first
                    // (without committing it), then the translucent overlay.
                    let next = self.loading_next;
                    let saved = self.store.mode;
                    self.store.mode = next;
                    views::title_bar::show(self, ctx);
                    match next {
                        Mode::Login => views::login::show(self, ctx),
                        Mode::Main => self.show_main(ctx),
                        _ => {}
                    }
                    self.store.mode = saved;
                    if let Some(loading) = self.loading_screen.as_mut() {
                        loading.paint(ctx, Some(elapsed_ms));
                    }
                    ctx.request_repaint();
                    self.maybe_screenshot(ctx);
                    return;
                }
                views::loading::LoadingAction::Finished => {
                    self.store.mode = self.loading_next;
                    self.loading_screen = None;
                    ctx.request_repaint();
                    // Fall through: reveal the destination UI this frame.
                }
            }
        }

        // 3. glue the embedded login page to its parent window
        if self.login_page.is_some() {
            self.pump_login_page();
        }
        // Debug aid: AETHER_DEBUG_LOGIN_PAGE=1 opens the embedded login page
        // on startup (exercises the in-window webview without a click).
        if self.login_page.is_none()
            && self.store.mode == Mode::Login
            && std::env::var("AETHER_DEBUG_LOGIN_PAGE").as_deref() == Ok("1")
            && !self.login_page_failed
        {
            self.open_login_page();
        }

        // 3. strip stale typing states
        self.store.typing.retain(|_, users| {
            users.retain(|_, t| t.elapsed().as_secs() < 10);
            !users.is_empty()
        });

        // 3b. keyboard shortcuts that work anywhere in the client
        if self.store.mode == Mode::Main && !self.store.settings_open {
            let (comma, find, quick, left, right) = ctx.input(|i| {
                (
                    i.modifiers.command && i.key_pressed(egui::Key::Comma),
                    i.modifiers.command && i.key_pressed(egui::Key::F),
                    i.modifiers.command && i.key_pressed(egui::Key::K),
                    i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft),
                    i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight),
                )
            });
            if comma {
                self.store.settings_open = !self.store.settings_open;
                self.store.popout = None;
            }
            if quick {
                self.store.quick_open = !self.store.quick_open;
                self.store.quick_query.clear();
                self.store.quick_index = 0;
                self.store.popout = None;
            }
            if find && self.store.selected_channel.is_some() {
                self.ctx.memory_mut(|m| m.request_focus(egui::Id::new("header-search")));
            }
            if !self.store.settings_open && !self.store.quick_open {
                if left {
                    self.nav_back();
                }
                if right {
                    self.nav_forward();
                }
            }
        }
        if self.store.quick_open
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.store.quick_open = false;
        }
        if !self.store.settings_open
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && self.store.popout.is_some()
        {
            if matches!(self.store.popout, Some(crate::store::Popout::GifPicker { .. })) {
                self.close_gif_picker();
            } else {
                self.store.popout = None;
            }
        }
        // The Delete Message dialog owns Esc (cancel) and Enter (confirm) while
        // open; keys are consumed before the views run so the composer doesn't
        // send a message or close the dialog's own backdrop handler.
        if self.store.pending_delete.is_some() {
            let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            let enter = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            if esc {
                self.store.pending_delete = None;
            } else if enter {
                if let Some(p) = self.store.pending_delete.take() {
                    self.delete_message(p.channel_id, p.message_id);
                }
            }
        }

        self.tick_gif_search();

        // 4. draw: custom title bar first, then the active screen
        // Demo screenshot aid: `AETHER_DEBUG_UI=autocomplete` types "hey @"
        // and focuses the composer so the mention popup is captured.
        if self.store.demo
            && !self.composer_focused
            && std::env::var("AETHER_DEBUG_UI")
                .map(|v| v.split(',').any(|f| f == "autocomplete"))
                .unwrap_or(false)
        {
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("composer-input")));
        }
        views::title_bar::show(self, ctx);
        match self.store.mode {
            Mode::Splash | Mode::Loading => {}
            Mode::Login => views::login::show(self, ctx),
            Mode::Main => {
                self.show_main(ctx);
            }
        }

        // the embedded login page notified a sign-in: close it and move on
        if self.login_page.is_some() && self.store.mode != Mode::Login {
            self.close_login_page();
        }

        views::popout::show(self, ctx);
        if self.add_server_open && self.store.mode == Mode::Main {
            views::add_server::show(self, ctx);
        }
        if self.new_thread_open && self.store.mode == Mode::Main {
            views::new_thread::show(self, ctx);
        }
        if self.store.poll_composer.is_some() && self.store.mode == Mode::Main {
            views::poll::show_composer(self, ctx);
        }
        if self.store.pending_delete.is_some() && self.store.mode == Mode::Main {
            views::delete_confirm::show(self, ctx);
        }
        if self.store.quick_open && self.store.mode == Mode::Main && !self.store.settings_open {
            views::quick_switcher::show(self, ctx);
        }
        if self.store.call.is_some() && self.store.mode == Mode::Main {
            views::call::show(self, ctx);
        }
        toasts::show(self, ctx);
        // frameless-window edge resize sensors sit above everything
        views::title_bar::resize_edges(ctx);

        // keep answering the page at a smooth cadence
        if self.login_page.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // 5b. debug screenshot hook
        self.maybe_screenshot(ctx);

        // 6. keep animations / typing / gateway states ticking
        let login_waiting = self.store.mode == Mode::Login
            && (self.store.login.busy.is_some() || self.store.login.qr_url.is_some());
        if self
            .store
            .flash_message
            .is_some_and(|(_, started)| started.elapsed().as_secs_f32() >= 2.3)
        {
            self.store.flash_message = None;
        }
        let flashing = self.store.flash_message.is_some();
        let in_call = self.store.call.is_some();
        let ticking = self.login_page.is_some()
            || login_waiting
            || !self.store.typing.is_empty()
            || matches!(self.store.gateway, GatewayState::Connected | GatewayState::Connecting)
            || self.store.demo
            || flashing
            || in_call
            || self.store.toasts.iter().any(|t| t.born.elapsed().as_secs_f32() < 4.0)
            || self.store.login.qr_url.is_some();
        if ticking {
            // While a sign-in (password, TOTP or Windows Hello passkey) is in
            // flight, poll the event queue often so completion shows up the
            // moment the background task finishes instead of waiting for the
            // next mouse/keyboard event to wake egui.
            let ms = if flashing {
                16
            } else if in_call {
                100
            } else if login_waiting || self.login_page.is_some() {
                50
            } else {
                250
            };
            ctx.request_repaint_after(std::time::Duration::from_millis(ms));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // net thread is detached; process exit reaps it.
    }
}

impl AetherApp {
    fn show_main(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("guild-rail")
            .resizable(false)
            .exact_width(views::guild_sidebar::W)
            .frame(egui::Frame::default().fill(theme::GUILD_BG()))
            .show(ctx, |ui| {
                views::guild_sidebar::show(self, ui);
            });

        egui::SidePanel::left("channel-sidebar")
            .resizable(false)
            .exact_width(views::channel_sidebar::W)
            .frame(egui::Frame::default().fill(theme::CHANNEL_BG()))
            .show(ctx, |ui| {
                views::channel_sidebar::show(self, ui);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(theme::CHAT_BG()))
            .show(ctx, |ui| {
                // Main column = full-width 48px header, then a body row made
                // of the chat area and (optionally) the member list. This is
                // Discord's layout: the header spans across the member list,
                // and the member list starts below it.
                let full = ui.max_rect();
                let header = egui::Rect::from_min_size(
                    full.min,
                    egui::Vec2::new(full.width(), views::chat::HEADER_H),
                );
                views::chat::header(self, ui, header);

                let body = egui::Rect::from_min_max(
                    egui::Pos2::new(full.left(), header.bottom()),
                    full.max,
                );
                // Right column: guild member list or (in DMs) the recipient's
                // profile panel. Home has neither.
                let selected_is_dm = self
                    .store
                    .selected_channel
                    .and_then(|cid| self.store.channels.get(&cid))
                    .map(|c| c.is_dm())
                    .unwrap_or(false);
                let show_members =
                    self.store.members_visible && self.store.selected_guild.is_some();
                let show_dm_profile = self.store.selected_guild.is_none()
                    && selected_is_dm
                    && self.store.dm_profile_visible
                    && full.width() > 760.0;
                let right_w = if show_members {
                    views::member_list::W
                } else if show_dm_profile {
                    views::dm_profile::W
                } else {
                    0.0
                };
                let chat_rect = egui::Rect::from_min_max(
                    body.min,
                    egui::Pos2::new(body.right() - right_w, body.bottom()),
                );
                if right_w > 0.0 {
                    let side_rect = egui::Rect::from_min_max(
                        egui::Pos2::new(body.right() - right_w, body.top()),
                        body.max,
                    );
                    ui.painter().rect_filled(side_rect, 0.0, theme::CHANNEL_BG());
                    ui.scope_builder(egui::UiBuilder::new().max_rect(side_rect), |ui| {
                        if show_members {
                            views::member_list::show(self, ui);
                        } else {
                            views::dm_profile::show(self, ui);
                        }
                    });
                }
                let is_home =
                    self.store.selected_guild.is_none() && self.store.selected_channel.is_none();
                ui.scope_builder(egui::UiBuilder::new().max_rect(chat_rect), |ui| {
                    if is_home {
                        views::friends::show(self, ui);
                    } else {
                        views::chat::show(self, ui);
                    }
                });
            });

        // Voice-connected panel (when in a DM call) sits above the account
        // card. Drawn before the account panel so its rounded border reads as
        // the top half of one combined card.
        views::voice_panel::show(self, ctx);
        views::user_panel::show(self, ctx);
        if self.store.settings_open {
            views::settings::show(self, ctx);
        }
    }
}
