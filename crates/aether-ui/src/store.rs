//! UI-side application state (`Store`) plus query helpers the views need.

use aether_models::{
    Activity, AuthSession, Channel, CustomStatus, Guild, HarvestStatus, Member, Message, Presence,
    PresenceStatus, Reaction, ReactionEmoji, Relationship, SafetyHub, User, UserProfile,
};
use chrono::{DateTime, Local};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};
use std::time::Instant;

use aether_net::events::{GifItem, QrEvent, ReactionAction, ToastKind};
use aether_net::GatewayState;

use crate::theme;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Splash,
    Loading,
    Login,
    Main,
}

#[derive(Clone, PartialEq)]
pub enum LoginStep {
    Form,
    Totp { ticket: String },
    Qr,
}

#[derive(Clone)]
pub struct LoginUi {
    pub step: LoginStep,
    pub login: String,
    pub password: String,
    pub totp_code: String,
    pub busy: Option<String>,
    pub error: Option<String>,
    /// "Forgot your password?" request state shown inline under the link.
    pub resetting: bool,
    pub reset_message: Option<String>,
    pub reset_ok: bool,
    /// In-app password recovery modal fed by the link from Discord's email.
    pub reset_link_open: bool,
    pub reset_link_input: String,
    pub reset_new_password: String,
    pub reset_confirm_password: String,
    pub reset_link_busy: bool,
    pub reset_link_error: Option<String>,
    pub reset_mfa_token: Option<String>,
    pub reset_mfa_ticket: Option<String>,
    pub reset_mfa_methods: Vec<String>,
    pub reset_mfa_method: String,
    pub reset_mfa_code: String,
    pub qr_url: Option<String>,
    pub qr_status: Option<String>,
    pub qr_failed: bool,
}

impl Default for LoginUi {
    fn default() -> Self {
        Self {
            step: LoginStep::Form,
            login: String::new(),
            password: String::new(),
            totp_code: String::new(),
            busy: None,
            error: None,
            resetting: false,
            reset_message: None,
            reset_ok: true,
            reset_link_open: false,
            reset_link_input: String::new(),
            reset_new_password: String::new(),
            reset_confirm_password: String::new(),
            reset_link_busy: false,
            reset_link_error: None,
            reset_mfa_token: None,
            reset_mfa_ticket: None,
            reset_mfa_methods: Vec::new(),
            reset_mfa_method: String::new(),
            reset_mfa_code: String::new(),
            qr_url: None,
            qr_status: None,
            qr_failed: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Popout {
    /// profile card anchored near an avatar
    Profile { user_id: u64, at: egui::Pos2 },
    /// emoji picker; `react_to` adds the picked emoji as a reaction on that
    /// message instead of inserting it into the composer draft.
    EmojiPicker { at: egui::Pos2, react_to: Option<u64> },
    /// Account status menu (Online / Idle / Do Not Disturb / Invisible).
    StatusPicker { at: egui::Pos2 },
    /// Own-account profile popout opened from the floating user panel.
    /// `anchor` is the bottom-left point 14px above the account row.
    AccountPanel { anchor: egui::Pos2, status_open: bool },
    /// Input/output audio device menu opened from the mic/headphones chevron
    /// (or right-clicking the corresponding button). `anchor` is the
    /// bottom-left point 4px above the split button group.
    AudioMenu { input: bool, anchor: egui::Pos2 },
    /// Sticker picker (default sticker packs bundled from the official client).
    StickerPicker { at: egui::Pos2 },
    /// GIF picker (official Klipy-backed `/gifs/trending-gifs` + `/gifs/search`).
    GifPicker { at: egui::Pos2 },
    /// Three-dot "More" message dropdown (the official message context menu
    /// anchored to the hover bar's More button).
    MessageMenu {
        channel_id: u64,
        message_id: u64,
        at: egui::Pos2,
    },
    /// Composer "+" attachment menu (official ChannelAttachButton menu:
    /// Upload a File / Create Poll, ...).
    AttachMenu { at: egui::Pos2 },
}

/// Per-message poll interaction state (local selection, results view,
/// submitting flag and the previous vote used to roll back a failed request).
#[derive(Clone, Default)]
pub struct PollUiState {
    pub selected: Vec<u32>,
    pub editing: bool,
    pub show_results: bool,
    pub submitting: bool,
    pub previous_vote: Option<Vec<u32>>,
    pub error: Option<String>,
}

/// In-progress edit of an existing message. The composer shows `draft` and
/// Enter sends `PATCH /channels/{cid}/messages/{mid}`.
#[derive(Clone)]
pub struct EditState {
    pub channel_id: u64,
    pub message_id: u64,
    pub draft: String,
}

/// Direct media info remembered for a GIF page URL. The official client sends
/// the GIF's `url` as message content and Discord unfurls it; Aether keeps the
/// item's `gif_src` locally so its own sent GIFs animate immediately.
#[derive(Clone)]
pub struct GifPreview {
    pub src: String,
    pub width: u32,
    pub height: u32,
}

/// Maximum number of files Discord accepts in one message upload.
pub const MAX_ATTACHMENTS: usize = 10;

/// One file staged in the composer's attachment tray, waiting to be uploaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftAttachment {
    pub path: std::path::PathBuf,
    pub filename: String,
    pub size: u64,
    pub content_type: Option<String>,
}

impl DraftAttachment {
    /// Stat a local path and build an upload draft. Directories and missing
    /// paths are rejected (`None`).
    pub fn from_path(path: std::path::PathBuf) -> Option<Self> {
        let meta = std::fs::metadata(&path).ok()?;
        if !meta.is_file() {
            return None;
        }
        let filename = path.file_name()?.to_string_lossy().to_string();
        if filename.is_empty() {
            return None;
        }
        let content_type = guess_content_type(&filename).map(str::to_string);
        Some(Self {
            path,
            filename,
            size: meta.len(),
            content_type,
        })
    }
}

/// Result counts from staging picked files into a channel's composer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DraftAddOutcome {
    pub added: usize,
    pub invalid: usize,
    pub over_limit: usize,
}

/// Best-effort MIME type from a file name (used for previews and uploads).
pub fn guess_content_type(filename: &str) -> Option<&'static str> {
    let ext = filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())?;
    let ct = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "rar" => "application/vnd.rar",
        "7z" => "application/x-7z-compressed",
        "json" => "application/json",
        "txt" | "md" | "csv" | "log" => "text/plain",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        _ => return None,
    };
    Some(ct)
}

/// True when a file should be previewed/rendered inline as an image.
pub fn is_image_file(filename: &str, content_type: Option<&str>) -> bool {
    if content_type
        .map(|ct| ct.to_ascii_lowercase().starts_with("image/"))
        .unwrap_or(false)
    {
        return true;
    }
    let name = filename.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"]
        .iter()
        .any(|ext| name.ends_with(ext))
}

/// TextureStore URL key for a local file on disk.
pub fn local_file_url(path: &std::path::Path) -> String {
    format!("local:{}", path.to_string_lossy())
}

/// Inverse of [`local_file_url`].
pub fn local_file_path(url: &str) -> Option<&str> {
    url.strip_prefix("local:")
}

/// DM/group voice or video call phase shown by the call panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CallPhase {
    /// We started the call and are waiting for someone to answer.
    Outgoing,
    /// Someone is calling us (`ringing` contains our id).
    Incoming,
    /// We accepted/were connected and are waiting for the gateway's voice
    /// state confirmation.
    Connecting,
    /// Connected to the call.
    Active,
}

/// Live state for the DM/group call panel. `channel_id` is the DM/group DM
/// channel id; `participants`/`ringing` are Discord user ids.
#[derive(Clone)]
pub struct CallState {
    pub channel_id: u64,
    pub video: bool,
    pub phase: CallPhase,
    /// When the call became active (drives the duration timer).
    pub started: Option<Instant>,
    /// When the call/ring started (ring timeout + demo auto-answer).
    pub opened_at: Instant,
    pub participants: Vec<u64>,
    pub ringing: Vec<u64>,
}

impl CallState {
    pub fn elapsed_secs(&self) -> u64 {
        self.started
            .map(|t| t.elapsed().as_secs())
            .unwrap_or(0)
    }
}

/// Pending "Delete Message" confirmation (Discord asks before deleting a
/// message; the modal is rendered by `views::delete_confirm`).
#[derive(Clone)]
pub struct PendingDelete {
    pub channel_id: u64,
    pub message_id: u64,
    pub author_id: u64,
    pub author_name: String,
    /// One-line preview shown in the confirmation dialog.
    pub preview: String,
    /// True when the message is ours (affects the dialog wording).
    pub own: bool,
}

impl PendingDelete {
    pub fn for_message(m: &Message, own: bool) -> Self {
        let raw = if !m.content.trim().is_empty() {
            m.content.replace('\n', " ")
        } else if let Some(st) = m.sticker_items.first() {
            format!("[Sticker] {}", st.name)
        } else if let Some(poll) = &m.poll {
            let q = poll.question_text().trim();
            if q.is_empty() {
                "[Poll]".to_string()
            } else {
                format!("[Poll] {q}")
            }
        } else if let Some(a) = m.attachments.first() {
            format!("[Attachment] {}", a.filename)
        } else {
            "(no content)".to_string()
        };
        let preview = if raw.chars().count() > 160 {
            format!("{}…", raw.chars().take(157).collect::<String>())
        } else {
            raw
        };
        Self {
            channel_id: m.channel_id,
            message_id: m.id,
            author_id: m.author.id,
            author_name: m.author.display_name().to_string(),
            preview,
            own,
        }
    }
}

/// Permission bits (Discord bitfield).
pub const PERM_ADMINISTRATOR: u64 = 1 << 3;
pub const PERM_MANAGE_MESSAGES: u64 = 1 << 13;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FriendsTab {
    Online,
    All,
    Pending,
    Blocked,
    AddFriend,
}

#[derive(Clone)]
pub struct Toast {
    pub kind: ToastKind,
    pub text: String,
    pub born: Instant,
}

/// One "you were mentioned" entry for the Mentions inbox.
#[derive(Clone)]
pub struct MentionEntry {
    pub guild_id: Option<u64>,
    pub message: Message,
}

/// One entry of Discord's official `emoji_reaction_frecency` map.
#[derive(Clone, Debug, Default)]
pub struct ReactionFrecencyEntry {
    /// Official map key: unicode emoji shortcode name (e.g. `laughing`, `100`)
    /// or the custom emoji id.
    pub key: String,
    /// Computed frecency score (higher = more frequently / recently used).
    pub score: f64,
    /// Total recorded uses (fallback ordering when no score is present).
    pub uses: u32,
}

pub struct Store {
    pub mode: Mode,
    pub demo: bool,
    pub me: Option<User>,
    pub token: Option<String>,
    pub gateway: GatewayState,

    pub login: LoginUi,

    pub guilds: IndexMap<u64, Guild>,
    /// Personal server order from Discord's guild_folders settings (flattened).
    pub guild_order: Vec<u64>,
    pub guild_channels: HashMap<u64, Vec<u64>>,
    pub channels: HashMap<u64, Channel>,
    pub dms: Vec<u64>,
    pub messages: HashMap<u64, Vec<Message>>,
    pub members: HashMap<u64, Vec<Member>>,
    pub presences: HashMap<u64, Presence>,
    /// Full profiles fetched from `/users/{id}/profile` (keyed by user id).
    pub profiles: HashMap<u64, UserProfile>,
    pub profiles_requested: HashSet<u64>,
    pub typing: HashMap<u64, HashMap<u64, Instant>>,
    pub unread_channels: HashSet<u64>,
    pub mention_counts: HashMap<u64, u32>,
    /// Channels whose history failed to load, keyed by channel id (e.g. a
    /// channel this account has no access to).
    pub channel_errors: HashMap<u64, String>,

    pub selected_guild: Option<u64>,
    pub selected_channel: Option<u64>,
    pub members_visible: bool,
    /// Right-side recipient profile panel in DMs (toggled from the DM header).
    pub dm_profile_visible: bool,
    /// User Settings → Notifications: suppress non-error toasts.
    pub suppress_toasts: bool,
    /// User Settings → Appearance: selected base/theme preference.
    pub theme_preference: crate::theme::ThemePreference,
    /// User Settings → Appearance: dark sidebar while using the Light theme.
    pub dark_sidebar: bool,
    /// User Settings → Appearance: Sync theme across my devices.
    pub sync_theme_across_devices: bool,
    /// User Settings → Appearance: Apply theme to other users' profiles.
    pub sync_profile_theme: bool,
    /// Discord `emoji_reaction_frecency` (most-used reaction emojis, highest
    /// score first). Populated from settings-proto/2 and local reaction use.
    pub reaction_frecency: Vec<ReactionFrecencyEntry>,
    /// User Settings → Voice & Video (percent, 0–100).
    pub input_volume: f32,
    pub output_volume: f32,
    /// Channel search filter typed into the chat header search box.
    pub search_query: String,
    /// Pinned messages per channel + whether the Pinned Messages panel is open.
    pub pins: HashMap<u64, Vec<Message>>,
    pub pins_open: bool,
    /// Friends / relationships (friends, pending requests, blocked).
    pub relationships: IndexMap<u64, Relationship>,
    pub friends_tab: FriendsTab,
    pub add_friend_input: String,
    pub add_friend_busy: bool,
    /// Message being replied to, per channel (composer reply bar).
    pub draft_replies: HashMap<u64, u64>,
    /// Message currently being edited in the composer, if any.
    pub editing: Option<EditState>,
    /// Pending "jump to original message" target `(channel_id, message_id)`
    /// set by clicking a reply reference line. Consumed by the chat feed once
    /// the target message is rendered (it is scrolled to and flashed).
    pub pending_jump: Option<(u64, u64)>,
    /// Message currently playing the official jump/mention flash animation:
    /// `(message_id, animation_start)`.
    pub flash_message: Option<(u64, Instant)>,
    /// Quick switcher (Ctrl+K) state.
    pub quick_open: bool,
    pub quick_query: String,
    pub quick_index: usize,
    pub settings_open: bool,
    pub settings_tab: String,
    /// `READY.auth_session_id_hash`: identifies this device in `/auth/sessions`.
    pub auth_session_id_hash: Option<String>,
    /// Account Standing (`GET /safety-hub/@me`).
    pub account_standing: Option<SafetyHub>,
    pub account_standing_loading: bool,
    pub account_standing_error: Option<String>,
    /// Logged-in devices (`GET /auth/sessions`).
    pub sessions: Option<Vec<AuthSession>>,
    pub sessions_loading: bool,
    pub sessions_error: Option<String>,
    /// Data export request status (`GET/POST /users/@me/harvest`).
    pub harvest_status: Option<HarvestStatus>,
    pub harvest_loading: bool,
    pub harvest_error: Option<String>,
    pub popout: Option<Popout>,
    /// Message awaiting delete confirmation (modal dialog).
    pub pending_delete: Option<PendingDelete>,
    /// Active DM/group voice or video call (ringing, connecting or connected).
    pub call: Option<CallState>,
    pub toasts: Vec<Toast>,
    pub collapsed_categories: HashSet<u64>,
    pub spoilers_revealed: HashSet<u64>,
    pub drafts: HashMap<u64, String>,
    /// Files staged in each channel's composer (official attachment upload
    /// tray), cleared once the message is sent.
    pub draft_attachments: HashMap<u64, Vec<DraftAttachment>>,
    /// Poll interaction state keyed by message id.
    pub poll_states: HashMap<u64, PollUiState>,
    /// "Create a Poll" composer modal state.
    pub poll_composer: Option<crate::views::poll::PollComposer>,
    pub self_mute: bool,
    pub self_deaf: bool,
    /// Our own selected presence status (gateway op 3). Unlike the presence
    /// map this can be `Invisible`; it is reset to `Online` on every new
    /// gateway session (IDENTIFY announces online).
    pub my_status: PresenceStatus,
    /// Known threads keyed by thread channel id (they are also in `channels`
    /// so every chat view works unchanged).
    pub threads: IndexMap<u64, Channel>,
    /// Archived public threads fetched over REST, per parent channel id.
    pub archived_threads: HashMap<u64, Vec<Channel>>,
    /// Parent channel ids whose archived threads were already requested.
    pub archived_loaded: HashSet<u64>,
    /// Threads side panel and Mentions inbox panel visibility.
    pub threads_open: bool,
    pub inbox_open: bool,
    /// Messages that mentioned us (newest first), for the Mentions inbox.
    pub mentions_inbox: Vec<MentionEntry>,
    /// Users we only know by id + name (e.g. from TYPING_START user_id/name).
    pub user_names: HashMap<u64, String>,
    /// Emoji picker state: active category tab (0-based) + search query.
    pub emoji_tab: usize,
    pub emoji_query: String,
    /// Sticker picker state: selected pack index.
    pub sticker_pack: usize,
    /// GIF picker state. Trending results are cached for the session; search
    /// results are keyed by the query they answer.
    pub gif_query: String,
    pub gif_last_query: String,
    pub gif_search_timer: Option<Instant>,
    pub gif_search_requested_for: String,
    pub gif_search_loading: bool,
    pub gif_search_error: Option<String>,
    pub gif_results: Vec<GifItem>,
    pub gif_results_query: String,
    pub gif_trending: Vec<GifItem>,
    pub gif_trending_loading: bool,
    pub gif_trending_error: Option<String>,
    pub gif_trending_loaded: bool,
    /// Page URL → direct GIF source for GIFs sent/received in this session.
    pub gif_previews: HashMap<String, GifPreview>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            mode: Mode::Login,
            demo: false,
            me: None,
            token: None,
            gateway: GatewayState::Disconnected,
            login: LoginUi::default(),
            guilds: IndexMap::new(),
            guild_order: Vec::new(),
            guild_channels: HashMap::new(),
            channels: HashMap::new(),
            dms: Vec::new(),
            messages: HashMap::new(),
            members: HashMap::new(),
            presences: HashMap::new(),
            profiles: HashMap::new(),
            profiles_requested: HashSet::new(),
            typing: HashMap::new(),
            unread_channels: HashSet::new(),
            mention_counts: HashMap::new(),
            channel_errors: HashMap::new(),
            selected_guild: None,
            selected_channel: None,
            members_visible: true,
            dm_profile_visible: true,
            suppress_toasts: false,
            theme_preference: crate::theme::ThemePreference::Ash,
            dark_sidebar: false,
            sync_theme_across_devices: true,
            sync_profile_theme: false,
            reaction_frecency: Vec::new(),
            input_volume: 100.0,
            output_volume: 100.0,
            search_query: String::new(),
            pins: HashMap::new(),
            pins_open: false,
            relationships: IndexMap::new(),
            friends_tab: FriendsTab::Online,
            add_friend_input: String::new(),
            add_friend_busy: false,
            draft_replies: HashMap::new(),
            editing: None,
            pending_jump: None,
            flash_message: None,
            quick_open: false,
            quick_query: String::new(),
            quick_index: 0,
            settings_open: false,
            settings_tab: "Account".into(),
            auth_session_id_hash: None,
            account_standing: None,
            account_standing_loading: false,
            account_standing_error: None,
            sessions: None,
            sessions_loading: false,
            sessions_error: None,
            harvest_status: None,
            harvest_loading: false,
            harvest_error: None,
            popout: None,
            pending_delete: None,
            call: None,
            toasts: Vec::new(),
            collapsed_categories: HashSet::new(),
            spoilers_revealed: HashSet::new(),
            drafts: HashMap::new(),
            draft_attachments: HashMap::new(),
            poll_states: HashMap::new(),
            poll_composer: None,
            self_mute: false,
            self_deaf: false,
            my_status: PresenceStatus::Online,
            threads: IndexMap::new(),
            archived_threads: HashMap::new(),
            archived_loaded: HashSet::new(),
            threads_open: false,
            inbox_open: false,
            mentions_inbox: Vec::new(),
            user_names: HashMap::new(),
            emoji_tab: 0,
            emoji_query: String::new(),
            sticker_pack: 0,
            gif_query: String::new(),
            gif_last_query: String::new(),
            gif_search_timer: None,
            gif_search_requested_for: String::new(),
            gif_search_loading: false,
            gif_search_error: None,
            gif_results: Vec::new(),
            gif_results_query: String::new(),
            gif_trending: Vec::new(),
            gif_trending_loading: false,
            gif_trending_error: None,
            gif_trending_loaded: false,
            gif_previews: HashMap::new(),
        }
    }
}

pub struct ChannelGroup {
    pub category: Option<Channel>,
    pub channels: Vec<Channel>,
}

impl Store {
    /// Guild ids in the user's personal Discord server order, followed by any
    /// guilds Discord returned without a folder entry (READY order).
    /// Record a reaction action by the current user in the reaction frecency
    /// list. `key` is the reaction key (`unicode` or `name:id`); unicode
    /// emojis are stored under their canonical shortcode name like official
    /// Discord's `emoji_reaction_frecency` map.
    pub fn track_reaction_usage(&mut self, key: &str) {
        let map_key = if let Some(e) = crate::assets::emoji_for_unicode(key) {
            e.names
                .first()
                .cloned()
                .unwrap_or_else(|| key.to_string())
        } else if let Some((_, id)) = key.split_once(':') {
            id.to_string()
        } else if key.chars().all(|c| c.is_ascii_digit()) && key.len() >= 15 {
            key.to_string()
        } else {
            key.to_string()
        };
        if map_key.is_empty() {
            return;
        }
        if let Some(pos) = self
            .reaction_frecency
            .iter()
            .position(|e| e.key == map_key)
        {
            let mut entry = self.reaction_frecency.remove(pos);
            entry.score += 100.0;
            entry.uses = entry.uses.saturating_add(1);
            self.reaction_frecency.insert(0, entry);
        } else {
            self.reaction_frecency.insert(
                0,
                ReactionFrecencyEntry {
                    key: map_key,
                    score: 100.0,
                    uses: 1,
                },
            );
        }
        self.reaction_frecency
            .sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        self.reaction_frecency.truncate(100);
    }

    /// Merge remote `emoji_reaction_frecency` entries (settings-proto/2).
    /// Existing local entries keep the larger score so pending local uses are
    /// not lost when the remote snapshot arrives.
    pub fn merge_reaction_frecency(&mut self, remote: Vec<ReactionFrecencyEntry>) {
        for r in remote {
            if r.key.is_empty() {
                continue;
            }
            if let Some(existing) = self.reaction_frecency.iter_mut().find(|e| e.key == r.key) {
                if r.score > existing.score {
                    existing.score = r.score;
                }
                existing.uses = existing.uses.max(r.uses);
            } else {
                self.reaction_frecency.push(r);
            }
        }
        self.reaction_frecency.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        self.reaction_frecency.truncate(100);
    }

    /// Official quick-reaction list: top 3 by reaction frecency, else merge
    /// with the official fallback `100`, `laughing`, `sparkling_heart` and
    /// dedupe before slicing to 3. Returns unicode emojis.
    pub fn quick_reaction_emojis(&self) -> Vec<&'static str> {
        const FALLBACK: [&str; 3] = ["100", "laughing", "sparkling_heart"];
        let mut resolved: Vec<&'static str> = Vec::new();
        let mut seen: std::collections::HashSet<&'static str> = std::collections::HashSet::new();
        for entry in &self.reaction_frecency {
            let unicode = if let Some(u) = crate::assets::shortcode_to_unicode(&entry.key) {
                Some(u)
            } else if let Some(e) = crate::assets::emoji_for_unicode(&entry.key) {
                Some(e.unicode.as_str())
            } else {
                None
            };
            if let Some(u) = unicode {
                if seen.insert(u) {
                    resolved.push(u);
                }
            }
        }
        if resolved.len() < 3 {
            for name in FALLBACK {
                if let Some(unicode) = crate::assets::shortcode_to_unicode(name) {
                    if seen.insert(unicode) {
                        resolved.push(unicode);
                    }
                }
            }
        }
        resolved.truncate(3);
        resolved
    }

    pub fn ordered_guild_ids(&self) -> Vec<u64> {
        let mut out = Vec::with_capacity(self.guilds.len());
        let mut seen = HashSet::new();
        for &gid in &self.guild_order {
            if self.guilds.contains_key(&gid) && seen.insert(gid) {
                out.push(gid);
            }
        }
        for &gid in self.guilds.keys() {
            if seen.insert(gid) {
                out.push(gid);
            }
        }
        out
    }
}

impl Store {
    pub fn status_of(&self, user_id: u64) -> PresenceStatus {
        self.presences
            .get(&user_id)
            .map(|p| p.status)
            .unwrap_or(PresenceStatus::Offline)
    }

    /// Visual presence indicator for avatars, mirroring the official client's
    /// `StatusIcon` selection: our own selected status (`Invisible` → the
    /// offline ring), the purple streaming glyph when online with a live
    /// type-1 streaming activity, otherwise the gateway presence status
    /// (`IDLE` → idle, `DND` → dnd, `OFFLINE`/`INVISIBLE` → offline ring).
    pub fn indicator_of(&self, user_id: u64) -> crate::textures::StatusIcon {
        use crate::textures::StatusIcon;
        if let Some(me) = &self.me {
            if me.id == user_id {
                return StatusIcon::from_status(self.my_status);
            }
        }
        match self.presences.get(&user_id) {
            Some(p) if p.status == PresenceStatus::Online && p.activities.iter().any(|a| a.kind == 1) => {
                StatusIcon::Streaming
            }
            Some(p) => StatusIcon::from_status(p.status),
            None => StatusIcon::Offline,
        }
    }

    // ── Threads ─────────────────────────────────────────────────────────

    /// Register or refresh a thread channel (keeps `channels` in sync so the
    /// chat view and markdown resolvers see it as a normal channel).
    pub fn upsert_thread(&mut self, thread: Channel) {
        let id = thread.id;
        if id == 0 {
            return;
        }
        self.channels.insert(id, thread.clone());
        self.threads.insert(id, thread);
    }

    /// Remove a thread; returns the removed thread channel (for its parent id).
    pub fn remove_thread(&mut self, thread_id: u64) -> Option<Channel> {
        let removed = self.threads.shift_remove(&thread_id);
        self.channels.remove(&thread_id);
        self.messages.remove(&thread_id);
        self.unread_channels.remove(&thread_id);
        self.mention_counts.remove(&thread_id);
        self.draft_replies.remove(&thread_id);
        self.typing.remove(&thread_id);
        for list in self.archived_threads.values_mut() {
            list.retain(|t| t.id != thread_id);
        }
        removed
    }

    /// Non-archived threads under a parent channel, most recently active first.
    pub fn threads_of(&self, parent_id: u64) -> Vec<u64> {
        let mut list: Vec<&Channel> = self
            .threads
            .values()
            .filter(|t| t.parent_id == Some(parent_id) && !t.is_archived())
            .collect();
        list.sort_by(|a, b| {
            b.last_message_id
                .unwrap_or(0)
                .cmp(&a.last_message_id.unwrap_or(0))
                .then(b.id.cmp(&a.id))
        });
        list.into_iter().map(|t| t.id).collect()
    }

    /// Every known thread of a parent channel (all in `threads`, archived or
    /// not, newest activity first). The Threads panel splits these into
    /// active/archived; REST-archived threads live in `threads` too once upserted.
    pub fn all_threads_of(&self, parent_id: u64) -> Vec<Channel> {
        let mut list: Vec<Channel> = self
            .threads
            .values()
            .filter(|t| t.parent_id == Some(parent_id))
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            b.last_message_id
                .unwrap_or(0)
                .cmp(&a.last_message_id.unwrap_or(0))
                .then(b.id.cmp(&a.id))
        });
        list
    }

    /// Parent channel id when `channel_id` is a thread.
    pub fn thread_parent(&self, channel_id: u64) -> Option<u64> {
        self.threads.get(&channel_id).and_then(|t| t.parent_id)
    }

    /// Guild that owns a channel or thread.
    pub fn guild_of_channel(&self, channel_id: u64) -> Option<u64> {
        self.channels.get(&channel_id).and_then(|c| c.guild_id)
    }

    // ── Mentions ────────────────────────────────────────────────────────

    /// True when a message pings the current user (`@everyone`/`@here`, a user
    /// mention in `mentions`, or `<@id>` / `<@!id>` in the content).
    pub fn message_mentions_me(&self, m: &Message) -> bool {
        let Some(me) = &self.me else {
            return false;
        };
        if m.author.id == me.id {
            return false;
        }
        if m.mention_everyone
            || m.mentions.iter().any(|u| u.id == me.id)
            || m.content.contains("@everyone")
            || m.content.contains("@here")
        {
            return true;
        }
        let a = format!("<@{}>", me.id);
        let b = format!("<@!{}>", me.id);
        m.content.contains(&a) || m.content.contains(&b)
    }

    /// Add a message to the Mentions inbox (deduplicated, newest first).
    pub fn record_mention(&mut self, guild_id: Option<u64>, m: &Message) {
        if !self.message_mentions_me(m) {
            return;
        }
        if self.mentions_inbox.iter().any(|e| e.message.id == m.id) {
            return;
        }
        self.mentions_inbox.insert(
            0,
            MentionEntry {
                guild_id,
                message: m.clone(),
            },
        );
        self.mentions_inbox.truncate(60);
    }

    /// Resolve any user we know about: ourselves, guild members, DM
    /// recipients, or message authors seen in history. Profile popouts use
    /// this so clicking someone in a DM doesn't fail just because they aren't
    /// in any cached guild member list.
    pub fn find_user(&self, user_id: u64) -> Option<User> {
        // The full profile endpoint returns the richest user object (banner,
        // accent_color, bio, pronouns) — prefer it when cached.
        if let Some(user) = self
            .profiles
            .get(&user_id)
            .and_then(|p| p.user.clone())
        {
            return Some(user);
        }
        if let Some(me) = &self.me {
            if me.id == user_id {
                return Some(me.clone());
            }
        }
        for members in self.members.values() {
            if let Some(user) = members
                .iter()
                .find(|m| m.user_id() == user_id)
                .and_then(|m| m.user.clone())
            {
                return Some(user);
            }
        }
        for rel in self.relationships.values() {
            if let Some(user) = &rel.user {
                if user.id == user_id {
                    return Some(user.clone());
                }
            }
        }
        for channel in self.channels.values() {
            if let Some(user) = channel.recipients.iter().find(|u| u.id == user_id) {
                return Some(user.clone());
            }
        }
        for list in self.messages.values() {
            if let Some(m) = list.iter().find(|m| m.author.id == user_id) {
                return Some(m.author.clone());
            }
        }
        None
    }

    /// Merge a fresh user object into every cached copy (profile panel, DM
    /// list recipients, guild members, message authors, relationships) so
    /// gateway `USER_UPDATE` / profile fetch changes refresh every view.
    pub fn update_user_everywhere(&mut self, incoming: &User, styles_present: bool) {
        let uid = incoming.id;
        if uid == 0 {
            return;
        }
        let merge = |u: &mut User| {
            if u.id != uid {
                return;
            }
            if !incoming.username.is_empty() {
                u.username = incoming.username.clone();
                u.global_name = incoming.global_name.clone();
                u.discriminator = incoming.discriminator.clone();
                u.avatar = incoming.avatar.clone();
                u.bot = incoming.bot;
            }
            if incoming.avatar_decoration_data.is_some() {
                u.avatar_decoration_data = incoming.avatar_decoration_data.clone();
            }
            if styles_present {
                u.display_name_styles = incoming.display_name_styles.clone();
            }
            if incoming.banner.is_some() {
                u.banner = incoming.banner.clone();
            }
            if incoming.accent_color.is_some() {
                u.accent_color = incoming.accent_color;
            }
            if incoming.bio.is_some() {
                u.bio = incoming.bio.clone();
            }
            if incoming.pronouns.is_some() {
                u.pronouns = incoming.pronouns.clone();
            }
            if incoming.premium_type.is_some() {
                u.premium_type = incoming.premium_type;
            }
        };
        if let Some(me) = self.me.as_mut() {
            merge(me);
        }
        if let Some(p) = self.profiles.get_mut(&uid) {
            if let Some(u) = p.user.as_mut() {
                merge(u);
            }
            if let Some(d) = p.user_profile.as_mut() {
                if styles_present {
                    d.display_name_styles = incoming.display_name_styles.clone();
                }
                if incoming.bio.is_some() {
                    d.bio = incoming.bio.clone();
                }
                if incoming.pronouns.is_some() {
                    d.pronouns = incoming.pronouns.clone();
                }
                if incoming.accent_color.is_some() {
                    d.accent_color = incoming.accent_color;
                }
            }
            if styles_present {
                p.display_name_styles = incoming.display_name_styles.clone();
            }
            if incoming.bio.is_some() {
                p.bio = incoming.bio.clone();
            }
            if incoming.pronouns.is_some() {
                p.pronouns = incoming.pronouns.clone();
            }
            if incoming.accent_color.is_some() {
                p.accent_color = incoming.accent_color;
            }
        }
        for members in self.members.values_mut() {
            for m in members {
                if let Some(u) = m.user.as_mut() {
                    merge(u);
                }
            }
        }
        for rel in self.relationships.values_mut() {
            if let Some(u) = rel.user.as_mut() {
                merge(u);
            }
        }
        for ch in self.channels.values_mut() {
            for u in &mut ch.recipients {
                merge(u);
            }
        }
        for list in self.messages.values_mut() {
            for m in list {
                merge(&mut m.author);
                for u in &mut m.mentions {
                    merge(u);
                }
                if let Some(r) = m.referenced_message.as_mut() {
                    merge(&mut r.author);
                }
            }
        }
    }

    /// Authoritatively replace a user's display-name style across every
    /// cached snapshot. Used after `/users/{id}/profile` returns the real
    /// (richer) style so stale gateway/READY copies don't override it.
    pub fn apply_user_styles(
        &mut self,
        user_id: u64,
        styles: Option<aether_models::DisplayNameStyles>,
    ) {
        if user_id == 0 {
            return;
        }
        let apply = |u: &mut User| {
            if u.id == user_id {
                u.display_name_styles = styles.clone();
            }
        };
        if let Some(me) = self.me.as_mut() {
            apply(me);
        }
        if let Some(p) = self.profiles.get_mut(&user_id) {
            if let Some(u) = p.user.as_mut() {
                apply(u);
            }
            if let Some(d) = p.user_profile.as_mut() {
                d.display_name_styles = styles.clone();
            }
            p.display_name_styles = styles.clone();
        }
        for members in self.members.values_mut() {
            for m in members {
                if let Some(u) = m.user.as_mut() {
                    apply(u);
                }
            }
        }
        for rel in self.relationships.values_mut() {
            if let Some(u) = rel.user.as_mut() {
                apply(u);
            }
        }
        for ch in self.channels.values_mut() {
            for u in &mut ch.recipients {
                apply(u);
            }
        }
        for list in self.messages.values_mut() {
            for m in list {
                apply(&mut m.author);
                for u in &mut m.mentions {
                    apply(u);
                }
                if let Some(r) = m.referenced_message.as_mut() {
                    apply(&mut r.author);
                }
            }
        }
    }

    /// Primary rich activity (custom status excluded), in Discord's order.
    pub fn primary_activity(&self, user_id: u64) -> Option<&Activity> {
        self.presences
            .get(&user_id)
            .and_then(|p| p.activities.first())
    }

    pub fn custom_status_of(&self, user_id: u64) -> Option<&CustomStatus> {
        self.presences
            .get(&user_id)
            .and_then(|p| p.custom_status.as_ref())
    }

    /// Short line for sidebars, DM rows and headers: the custom status if set
    /// (emoji + text), otherwise the primary activity's name ("Spotify" for
    /// Spotify).
    pub fn activity_of(&self, user_id: u64) -> Option<String> {
        let p = self.presences.get(&user_id)?;
        if let Some(line) = p.custom_status.as_ref().and_then(|c| c.line()) {
            if !line.is_empty() {
                return Some(line);
            }
        }
        p.activities.first().map(|a| {
            if a.is_spotify() {
                "Spotify".to_string()
            } else {
                a.name.clone()
            }
        })
    }

    /// "Playing Visual Studio Code" / "Listening to Spotify" / custom status —
    /// the verbose line used on profile cards and the user area.
    pub fn activity_line(&self, user_id: u64) -> Option<String> {
        let p = self.presences.get(&user_id)?;
        if let Some(line) = p.custom_status.as_ref().and_then(|c| c.line()) {
            if !line.is_empty() {
                return Some(line);
            }
        }
        p.activities.first().map(|a| a.line())
    }

    /// Custom status if set, otherwise the plain status label ("Online", …).
    /// Profile cards pair this with a separate rich-presence activity card.
    pub fn presence_headline(&self, user_id: u64) -> String {
        if let Some(line) = self.custom_status_of(user_id).and_then(|c| c.line()) {
            if !line.is_empty() {
                return line;
            }
        }
        self.status_of(user_id).label().to_string()
    }

    /// Status line with rich fallback ("Online", "Idle", … when there's no
    /// custom status or activity).
    pub fn presence_line(&self, user_id: u64) -> String {
        if let Some(line) = self.activity_line(user_id) {
            return line;
        }
        self.status_of(user_id).label().to_string()
    }

    /// Sidebar channel list for a guild: unparented channels first, then each
    /// category (in position order) with its children.
    pub fn sidebar_groups(&self, guild_id: u64) -> Vec<ChannelGroup> {
        let ids = match self.guild_channels.get(&guild_id) {
            Some(ids) => ids,
            None => return Vec::new(),
        };
        let channels: Vec<Channel> = ids
            .iter()
            .filter_map(|id| self.channels.get(id).cloned())
            .filter(|c| !c.is_obfuscated())
            .collect();

        let mut loose: Vec<Channel> = channels
            .iter()
            .filter(|c| !c.is_category() && c.parent_id.is_none())
            .cloned()
            .collect();
        loose.sort_by_key(|c| (c.position, c.id));

        let mut cats: Vec<Channel> = channels.iter().filter(|c| c.is_category()).cloned().collect();
        cats.sort_by_key(|c| (c.position, c.id));

        let mut groups = Vec::new();
        if !loose.is_empty() {
            groups.push(ChannelGroup { category: None, channels: loose });
        }
        for cat in cats {
            let mut children: Vec<Channel> = channels
                .iter()
                .filter(|c| !c.is_category() && c.parent_id == Some(cat.id))
                .cloned()
                .collect();
            // Keep the same position ordering inside categories as top level.
            children.sort_by_key(|c| (c.position, c.id));
            groups.push(ChannelGroup { category: Some(cat), channels: children });
        }
        groups
    }

    /// DM channels for the sidebar ordered like Discord: most recent
    /// conversation on top. Recency is the channel's `last_message_id`
    /// (updated by READY and every incoming/sent message), falling back to the
    /// newest cached message and finally the channel's own snowflake id
    /// (creation time) for conversations without messages.
    pub fn dm_list(&self) -> Vec<Channel> {
        let mut list: Vec<Channel> = self
            .dms
            .iter()
            .filter_map(|id| self.channels.get(id).cloned())
            .collect();
        let key = |c: &Channel| -> u64 {
            let last_msg = self
                .messages
                .get(&c.id)
                .and_then(|l| l.iter().map(|m| m.id).max())
                .unwrap_or(0);
            c.last_message_id.unwrap_or(0).max(last_msg).max(c.id)
        };
        list.sort_by(|a, b| key(b).cmp(&key(a)));
        list
    }

    /// Record the newest message id of a channel (drives the DM recency
    /// order and thread `last_message_id`).
    pub fn set_last_message(&mut self, channel_id: u64, message_id: u64) {
        if let Some(ch) = self.channels.get_mut(&channel_id) {
            if ch.last_message_id.map_or(true, |l| message_id > l) {
                ch.last_message_id = Some(message_id);
            }
        }
    }

    pub fn guild_members(&self, guild_id: u64) -> &[Member] {
        self.members
            .get(&guild_id)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Member list sections like Discord: online members are grouped under
    /// their highest hoisted role (highest position first); members without a
    /// hoisted role fall under "ONLINE", offline members under "OFFLINE".
    pub fn member_role_sections(&self, guild_id: u64) -> Vec<(String, Vec<Member>, bool)> {
        let members = self.guild_members(guild_id);
        let guild = self.guilds.get(&guild_id);
        // (role id, role name, position, members)
        let mut role_groups: Vec<(u64, String, i32, Vec<Member>)> = Vec::new();
        let mut online_plain: Vec<Member> = Vec::new();
        let mut offline: Vec<Member> = Vec::new();
        for m in members {
            let is_online = m
                .user
                .as_ref()
                .map(|u| self.status_of(u.id).is_online())
                .unwrap_or(false);
            if !is_online {
                offline.push(m.clone());
                continue;
            }
            let best = guild.and_then(|g| {
                g.roles
                    .iter()
                    .filter(|r| r.hoist && r.name != "@everyone" && m.roles.contains(&r.id))
                    .max_by_key(|r| r.position)
            });
            match best {
                Some(role) => {
                    if let Some(entry) = role_groups.iter_mut().find(|(id, ..)| *id == role.id) {
                        entry.3.push(m.clone());
                    } else {
                        role_groups.push((role.id, role.name.clone(), role.position, vec![m.clone()]));
                    }
                }
                None => online_plain.push(m.clone()),
            }
        }
        role_groups.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
        let sort = |v: &mut Vec<Member>| {
            v.sort_by(|a, b| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()));
        };
        let mut out: Vec<(String, Vec<Member>, bool)> = Vec::new();
        for (_, name, _, mut list) in role_groups {
            sort(&mut list);
            out.push((name, list, true));
        }
        if !online_plain.is_empty() {
            sort(&mut online_plain);
            out.push(("ONLINE".into(), online_plain, true));
        }
        if !offline.is_empty() {
            sort(&mut offline);
            out.push(("OFFLINE".into(), offline, false));
        }
        out
    }

    /// Members partitioned into online/offline buckets, sorted by display name.
    pub fn member_sections(&self, guild_id: u64) -> (Vec<Member>, Vec<Member>) {
        let members = self.guild_members(guild_id).to_vec();
        let mut online: Vec<Member> = members
            .iter()
            .filter(|m| {
                m.user
                    .as_ref()
                    .map(|u| self.status_of(u.id).is_online())
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        let mut offline: Vec<Member> = members
            .iter()
            .filter(|m| {
                m.user
                    .as_ref()
                    .map(|u| !self.status_of(u.id).is_online())
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        let sort = |v: &mut Vec<Member>| {
            v.sort_by(|a, b| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()));
        };
        sort(&mut online);
        sort(&mut offline);
        (online, offline)
    }

    pub fn member_display_color(
        &self,
        guild_id: u64,
        member: &Member,
    ) -> Option<egui::Color32> {
        let roles = self.guilds.get(&guild_id)?;
        let color = roles.role_color(&member.roles)?;
        Some(egui::Color32::from_rgb(
            ((color >> 16) & 0xff) as u8,
            ((color >> 8) & 0xff) as u8,
            (color & 0xff) as u8,
        ))
    }

    /// Author name color in the message feed. Discord only colors usernames
    /// by role color inside a guild; DMs and group DMs always use the plain
    /// bright (white) username color, and guild members without a colored
    /// role use it too.
    pub fn message_color_for(&self, guild_id: Option<u64>, author_id: u64) -> egui::Color32 {
        if let Some(gid) = guild_id {
            if let (Some(g), Some(m)) = (self.guilds.get(&gid), self.members.get(&gid)) {
                if let Some(member) = m.iter().find(|m| m.user_id() == author_id) {
                    if let Some(col) = g.role_color(&member.roles) {
                        return egui::Color32::from_rgb(
                            ((col >> 16) & 0xff) as u8,
                            ((col >> 8) & 0xff) as u8,
                            (col & 0xff) as u8,
                        );
                    }
                }
            }
        }
        theme::TEXT_BRIGHT()
    }

    pub fn resolve_mention_user(&self, id: u64) -> Option<String> {
        if let Some(u) = self.find_user(id) {
            return Some(format!("@{}", u.display_name()));
        }
        if let Some(name) = self.user_names.get(&id) {
            return Some(format!("@{name}"));
        }
        self.presences.contains_key(&id).then(|| format!("@{id}"))
    }

    /// id → display name, for markdown mention resolution.
    pub fn resolve_users_map(&self) -> HashMap<u64, String> {
        let mut map = HashMap::new();
        if let Some(me) = &self.me {
            map.insert(me.id, format!("@{}", me.display_name()));
        }
        for members in self.members.values() {
            for m in members {
                if let Some(u) = &m.user {
                    let name = m.nick.clone().unwrap_or_else(|| u.display_name().to_string());
                    map.insert(u.id, format!("@{name}"));
                }
            }
        }
        // DM recipients, friends and message authors can be mentioned too
        // (e.g. `<@id>` of a friend who shares no server with us).
        for ch in self.channels.values() {
            for u in &ch.recipients {
                map.entry(u.id).or_insert_with(|| format!("@{}", u.display_name()));
            }
        }
        for rel in self.relationships.values() {
            if let Some(u) = &rel.user {
                map.entry(u.id).or_insert_with(|| format!("@{}", u.display_name()));
            }
        }
        for list in self.messages.values() {
            for m in list {
                map.entry(m.author.id)
                    .or_insert_with(|| format!("@{}", m.author.display_name()));
            }
        }
        map
    }

    /// id → #name, for markdown channel mention resolution.
    pub fn resolve_channels_map(&self) -> HashMap<u64, String> {
        self.channels
            .iter()
            .map(|(id, c)| (*id, format!("#{}", c.display_name())))
            .collect()
    }

    pub fn resolve_mention_channel(&self, id: u64) -> Option<String> {
        self.channels
            .get(&id)
            .map(|c| format!("#{}", c.display_name()))
    }

    /// Apply a gateway reaction event (MESSAGE_REACTION_ADD/REMOVE/…) to a
    /// cached message's reaction list. Poll vote reactions (emoji id equals a
    /// poll answer id) update `count_details.vote` / `me_vote` instead of the
    /// normal reaction count.
    pub fn apply_reaction_event(
        &mut self,
        channel_id: u64,
        message_id: u64,
        emoji: &ReactionEmoji,
        user_id: Option<u64>,
        action: ReactionAction,
    ) {
        let Some(msg) = self
            .messages
            .get_mut(&channel_id)
            .and_then(|l| l.iter_mut().find(|m| m.id == message_id))
        else {
            return;
        };
        let key = emoji.key();
        let me_id = self.me.as_ref().map(|m| m.id);
        let poll_vote = crate::views::poll::is_poll_vote_reaction(msg, emoji);
        match action {
            ReactionAction::RemoveAll => msg.reactions.clear(),
            ReactionAction::RemoveEmoji => msg.reactions.retain(|r| r.emoji.key() != key),
            ReactionAction::Add => {
                let mine = user_id.is_some() && user_id == me_id;
                if poll_vote {
                    let answer = emoji.id.unwrap_or(0);
                    if let Some(r) = msg
                        .reactions
                        .iter_mut()
                        .find(|r| r.emoji.id == Some(answer))
                    {
                        if mine && r.did_vote() {
                            return;
                        }
                        let cd = r.count_details.get_or_insert_with(Default::default);
                        cd.vote = Some(cd.vote.unwrap_or(0) + 1);
                        if mine {
                            r.me_vote = Some(true);
                            r.me = true;
                        }
                    } else {
                        msg.reactions.push(Reaction {
                            count: 0,
                            me: mine,
                            emoji: emoji.clone(),
                            count_details: Some(aether_models::ReactionCountDetails {
                                burst: 0,
                                normal: 0,
                                vote: Some(1),
                            }),
                            me_vote: Some(mine),
                        });
                    }
                    return;
                }
                if let Some(r) = msg.reactions.iter_mut().find(|r| r.emoji.key() == key) {
                    if !(mine && r.me) {
                        r.count += 1;
                        if mine {
                            r.me = true;
                        }
                    }
                } else {
                    msg.reactions.push(Reaction {
                        count: 1,
                        me: mine,
                        emoji: emoji.clone(),
                        ..Default::default()
                    });
                }
            }
            ReactionAction::Remove => {
                let mine = user_id.is_some() && user_id == me_id;
                if poll_vote {
                    let answer = emoji.id.unwrap_or(0);
                    let mut remove_row = false;
                    if let Some(r) = msg
                        .reactions
                        .iter_mut()
                        .find(|r| r.emoji.id == Some(answer))
                    {
                        if mine && !r.did_vote() {
                            return;
                        }
                        let cd = r.count_details.get_or_insert_with(Default::default);
                        let next = cd.vote.unwrap_or(0).saturating_sub(1);
                        cd.vote = Some(next);
                        if mine {
                            r.me_vote = Some(false);
                            r.me = false;
                        }
                        remove_row = next == 0 && cd.normal == 0 && cd.burst == 0;
                    }
                    if remove_row {
                        msg.reactions.retain(|x| x.emoji.id != Some(answer));
                    }
                    return;
                }
                if let Some(r) = msg.reactions.iter_mut().find(|r| r.emoji.key() == key) {
                    r.count = r.count.saturating_sub(1);
                    if mine {
                        r.me = false;
                    }
                    if r.count == 0 {
                        msg.reactions.retain(|x| x.emoji.key() != key);
                    }
                }
            }
        }
    }

    /// Apply a `MESSAGE_POLL_VOTE_ADD_MANY` snapshot: replace vote totals for
    /// the listed poll answers.
    pub fn apply_poll_votes_synced(
        &mut self,
        channel_id: u64,
        message_id: u64,
        votes: &[(u32, u32, bool)],
    ) {
        let Some(msg) = self
            .messages
            .get_mut(&channel_id)
            .and_then(|l| l.iter_mut().find(|m| m.id == message_id))
        else {
            return;
        };
        if msg.poll.is_none() {
            return;
        }
        for &(answer_id, count, me) in votes {
            if let Some(r) = msg
                .reactions
                .iter_mut()
                .find(|r| r.emoji.id == Some(answer_id as u64))
            {
                let cd = r.count_details.get_or_insert_with(Default::default);
                cd.vote = Some(count);
                r.me_vote = Some(me);
                r.me = me;
            } else if count > 0 {
                msg.reactions.push(Reaction {
                    count: 0,
                    me,
                    emoji: ReactionEmoji {
                        id: Some(answer_id as u64),
                        name: Some(String::new()),
                        animated: false,
                    },
                    count_details: Some(aether_models::ReactionCountDetails {
                        burst: 0,
                        normal: 0,
                        vote: Some(count),
                    }),
                    me_vote: Some(me),
                });
            }
        }
        msg.reactions.retain(|r| {
            r.emoji.id.is_none_or(|id| {
                msg.poll
                    .as_ref()
                    .is_none_or(|p| !p.answers.iter().any(|a| a.answer_id as u64 == id))
            }) || r.count_details.as_ref().and_then(|c| c.vote).unwrap_or(0) > 0
                || r.count_details.as_ref().is_some_and(|c| c.normal > 0 || c.burst > 0)
        });
    }

    /// Effective guild-level permissions for `user_id` (owner / Administrator
    /// short-circuit to all bits). Channel overwrites are applied separately by
    /// [`Self::channel_permissions`].
    pub fn guild_permissions(&self, guild_id: u64, user_id: u64) -> u64 {
        let Some(g) = self.guilds.get(&guild_id) else {
            return 0;
        };
        if g.owner_id == Some(user_id) {
            return u64::MAX;
        }
        let mut perms = 0u64;
        let member_roles: &[u64] = self
            .members
            .get(&guild_id)
            .and_then(|m| m.iter().find(|m| m.user_id() == user_id))
            .map(|m| m.roles.as_slice())
            .unwrap_or(&[]);
        for r in &g.roles {
            // The @everyone role has the same id as the guild.
            let is_everyone = r.id == guild_id;
            if is_everyone || member_roles.contains(&r.id) {
                perms |= r.permissions;
            }
        }
        perms
    }

    /// Effective permissions for `user_id` in `channel_id`, applying the
    /// channel's @everyone / role / member overwrites (or the parent channel's
    /// when `channel_id` is a thread).
    pub fn channel_permissions(&self, guild_id: u64, channel_id: u64, user_id: u64) -> u64 {
        let guild = self.guilds.get(&guild_id);
        if guild.is_some_and(|g| g.owner_id == Some(user_id)) {
            return u64::MAX;
        }
        let mut perms = self.guild_permissions(guild_id, user_id);
        if perms & PERM_ADMINISTRATOR != 0 {
            return u64::MAX;
        }
        let member_roles: Vec<u64> = self
            .members
            .get(&guild_id)
            .and_then(|m| m.iter().find(|m| m.user_id() == user_id))
            .map(|m| m.roles.clone())
            .unwrap_or_default();
        // Threads inherit the parent channel's overwrites.
        let mut ch_id = Some(channel_id);
        let mut hops = 0;
        while let Some(cid) = ch_id {
            if hops >= 3 {
                break;
            }
            hops += 1;
            let Some(ch) = self.channels.get(&cid) else {
                break;
            };
            // Discord's overwrite order: @everyone first, then all matching
            // role overwrites combined, then the member overwrite last (so a
            // member deny overrides a role allow).
            for ow in ch
                .permission_overwrites
                .iter()
                .filter(|o| o.kind == 0 && o.id == guild_id)
            {
                perms &= !ow.deny;
                perms |= ow.allow;
            }
            let mut allow = 0u64;
            let mut deny = 0u64;
            for ow in ch
                .permission_overwrites
                .iter()
                .filter(|o| o.kind == 0 && o.id != guild_id && member_roles.contains(&o.id))
            {
                allow |= ow.allow;
                deny |= ow.deny;
            }
            perms &= !deny;
            perms |= allow;
            if let Some(ow) = ch
                .permission_overwrites
                .iter()
                .find(|o| o.kind == 1 && o.id == user_id)
            {
                perms &= !ow.deny;
                perms |= ow.allow;
            }
            let is_thread = ch.parent_id.is_some() && matches!(ch.kind, 10 | 11 | 12);
            ch_id = if is_thread { ch.parent_id } else { None };
        }
        if perms & PERM_ADMINISTRATOR != 0 {
            u64::MAX
        } else {
            perms
        }
    }

    /// Whether the signed-in user may delete `m`: their own messages (any
    /// channel type) or, in a guild, members with MANAGE_MESSAGES (or the
    /// guild owner / Administrator).
    pub fn can_delete_message(&self, m: &Message) -> bool {
        let Some(me) = self.me.as_ref() else {
            return false;
        };
        if me.id == m.author.id {
            return true;
        }
        let Some(gid) = self.guild_of_channel(m.channel_id) else {
            return false;
        };
        self.channel_permissions(gid, m.channel_id, me.id) & PERM_MANAGE_MESSAGES != 0
    }

    /// Whether the signed-in user authored `m` and may edit its content
    /// (official client: own, non-system messages).
    pub fn can_edit_message(&self, m: &Message) -> bool {
        let Some(me) = self.me.as_ref() else {
            return false;
        };
        me.id == m.author.id && m.is_normal() && m.poll.is_none()
    }

    /// Whether a "Create Thread" action is available for `m` (guild channel,
    /// normal message, no existing thread attached).
    pub fn can_start_thread_from(&self, m: &Message) -> bool {
        let guild_id = self
            .channels
            .get(&m.channel_id)
            .and_then(|c| c.guild_id)
            .or(self.selected_guild);
        guild_id.is_some()
            && !self.threads.contains_key(&m.channel_id)
            && m.thread.is_none()
            && m.is_normal()
    }

    pub fn find_message(&self, channel_id: u64, message_id: u64) -> Option<Message> {
        self.messages
            .get(&channel_id)
            .and_then(|l| l.iter().find(|m| m.id == message_id))
            .cloned()
    }

    /// Canonical Discord message URL used by "Copy Message Link".
    pub fn message_link(&self, m: &Message) -> String {
        let scope = self
            .channels
            .get(&m.channel_id)
            .and_then(|c| c.guild_id)
            .map(|g| g.to_string())
            .unwrap_or_else(|| "@me".to_string());
        format!("https://discord.com/channels/{scope}/{}/{}", m.channel_id, m.id)
    }

    /// Locally mark a channel unread (the "Mark Unread" menu action).
    pub fn mark_message_unread(&mut self, channel_id: u64, _message_id: u64) {
        self.unread_channels.insert(channel_id);
    }

    /// Apply a successful pin/unpin to the cached message and pins list.
    pub fn apply_pinned(&mut self, channel_id: u64, message_id: u64, pinned: bool) {
        let mut target = None;
        if let Some(list) = self.messages.get_mut(&channel_id) {
            if let Some(m) = list.iter_mut().find(|m| m.id == message_id) {
                m.pinned = pinned;
                target = Some(m.clone());
            }
        }
        if pinned {
            if let Some(m) = target {
                let pins = self.pins.entry(channel_id).or_default();
                if let Some(existing) = pins.iter_mut().find(|p| p.id == message_id) {
                    *existing = m;
                } else {
                    pins.push(m);
                }
            }
        } else if let Some(pins) = self.pins.get_mut(&channel_id) {
            pins.retain(|p| p.id != message_id);
        }
    }

    /// Drop every local trace of a deleted message (feed, pins, reply draft,
    /// mentions inbox, pending confirmation) so the UI updates at once.
    pub fn forget_message(&mut self, channel_id: u64, message_id: u64) {
        if let Some(list) = self.messages.get_mut(&channel_id) {
            list.retain(|m| m.id != message_id);
        }
        if self.draft_replies.get(&channel_id) == Some(&message_id) {
            self.draft_replies.remove(&channel_id);
        }
        if self
            .editing
            .as_ref()
            .is_some_and(|e| e.channel_id == channel_id && e.message_id == message_id)
        {
            self.editing = None;
        }
        if self.pending_jump == Some((channel_id, message_id)) {
            self.pending_jump = None;
        }
        if self.flash_message.is_some_and(|(id, _)| id == message_id) {
            self.flash_message = None;
        }
        self.poll_states.remove(&message_id);
        if let Some(list) = self.pins.get_mut(&channel_id) {
            list.retain(|m| m.id != message_id);
        }
        self.mentions_inbox
            .retain(|e| !(e.message.channel_id == channel_id && e.message.id == message_id));
        if self
            .pending_delete
            .as_ref()
            .is_some_and(|p| p.channel_id == channel_id && p.message_id == message_id)
        {
            self.pending_delete = None;
        }
    }

    /// Toggle microphone mute, matching the official user panel: unmuting
    /// while deafened also undeafens (you cannot be unmuted while deafened).
    pub fn toggle_self_mute(&mut self) {
        if self.self_mute {
            self.self_mute = false;
            self.self_deaf = false;
        } else {
            self.self_mute = true;
        }
    }

    /// Toggle headphone deafen: deafening also mutes; undeafening restores
    /// the microphone to unmuted.
    pub fn toggle_self_deaf(&mut self) {
        if self.self_deaf {
            self.self_deaf = false;
            self.self_mute = false;
        } else {
            self.self_deaf = true;
            self.self_mute = true;
        }
    }

    /// Stage local files for upload in `channel_id`. Enforces Discord's
    /// 10-attachment limit and skips directories/missing paths.
    pub fn add_draft_attachments(
        &mut self,
        channel_id: u64,
        paths: impl IntoIterator<Item = std::path::PathBuf>,
    ) -> DraftAddOutcome {
        let list = self.draft_attachments.entry(channel_id).or_default();
        let mut out = DraftAddOutcome::default();
        for path in paths {
            if list.len() >= MAX_ATTACHMENTS {
                out.over_limit += 1;
                continue;
            }
            match DraftAttachment::from_path(path) {
                Some(att) => {
                    list.push(att);
                    out.added += 1;
                }
                None => out.invalid += 1,
            }
        }
        if list.is_empty() {
            self.draft_attachments.remove(&channel_id);
        }
        out
    }

    pub fn remove_draft_attachment(&mut self, channel_id: u64, index: usize) {
        let mut empty = false;
        if let Some(list) = self.draft_attachments.get_mut(&channel_id) {
            if index < list.len() {
                list.remove(index);
            }
            empty = list.is_empty();
        }
        if empty {
            self.draft_attachments.remove(&channel_id);
        }
    }

    pub fn draft_attachments_for(&self, channel_id: u64) -> &[DraftAttachment] {
        self.draft_attachments
            .get(&channel_id)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    pub fn push_toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        // User Settings → Notifications can silence informational toasts.
        if self.suppress_toasts && kind != ToastKind::Error {
            return;
        }
        self.toasts.push(Toast {
            kind,
            text: text.into(),
            born: Instant::now(),
        });
        if self.toasts.len() > 6 {
            self.toasts.remove(0);
        }
    }

    pub fn typing_names(&self, channel_id: u64) -> Vec<String> {
        let now = Instant::now();
        self.typing
            .get(&channel_id)
            .map(|m| {
                m.iter()
                    .filter(|(_, t)| now.duration_since(**t).as_secs() < 9)
                    .filter(|(uid, _)| Some(**uid) != self.me.as_ref().map(|m| m.id))
                    .map(|(uid, _)| {
                        self.resolve_mention_user(*uid)
                            .unwrap_or_else(|| format!("Someone ({uid})"))
                            .trim_start_matches('@')
                            .to_string()
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Discord groups consecutive messages by the same author within 7 minutes
/// (and never across a day boundary).
pub fn group_with(prev: &Message, msg: &Message) -> bool {
    if !prev.is_normal() || !msg.is_normal() {
        return false;
    }
    if prev.author.id != msg.author.id {
        return false;
    }
    let a: DateTime<Local> = prev.timestamp.into();
    let b: DateTime<Local> = msg.timestamp.into();
    a.date_naive() == b.date_naive()
        && (b - a).num_minutes() < 7
        && msg.kind == 0
        && prev.kind == 0
}

/// Compare a reaction's emoji key against a picker/gateway key. Unicode
/// variation selectors (U+FE0F) are insignificant for unicode reactions
/// (`❤` and `❤️` are the same reaction), while custom emoji (`name:id`) must
/// match exactly.
pub fn reaction_key_matches(emoji: &ReactionEmoji, key: &str) -> bool {
    let existing = emoji.key();
    if existing == key {
        return true;
    }
    if emoji.id.is_some() || key.contains(':') {
        return false;
    }
    let strip = |s: &str| {
        s.chars()
            .filter(|&c| c != '\u{FE0F}')
            .collect::<String>()
    };
    strip(&existing) == strip(key)
}

/// Same calendar day (local time) for date-divider rendering.
pub fn same_local_day(a: &Message, b: &Message) -> bool {
    let a: DateTime<Local> = a.timestamp.into();
    let b: DateTime<Local> = b.timestamp.into();
    a.date_naive() == b.date_naive()
}

pub fn spoiler_key(message_id: u64, index: usize) -> u64 {
    message_id ^ ((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

pub fn qr_event_into_login(ui: &mut LoginUi, ev: &QrEvent) {
    match ev {
        QrEvent::Waiting(url) => {
            ui.step = LoginStep::Qr;
            ui.qr_url = Some(url.clone());
            ui.qr_status = None;
            ui.qr_failed = false;
        }
        QrEvent::Scanned { user } => {
            ui.qr_status = Some(format!("Scan successful — confirm on {user}'s phone"));
        }
        QrEvent::Confirmed => {
            ui.qr_status = Some("Confirmed! Signing in…".into());
        }
        QrEvent::Failed(e) => {
            ui.qr_failed = true;
            ui.qr_status = Some(format!("QR login failed: {e}"));
        }
        QrEvent::Cancelled => {
            ui.qr_status = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_attachments_stage_remove_and_cap_at_ten() {
        let dir = std::env::temp_dir().join(format!(
            "aether-draft-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut paths = Vec::new();
        for i in 0..12 {
            let p = dir.join(format!("file-{i}.txt"));
            std::fs::write(&p, format!("payload {i}")).unwrap();
            paths.push(p);
        }
        let mut store = Store::default();
        let outcome = store.add_draft_attachments(7, paths.clone());
        assert_eq!(outcome.added, MAX_ATTACHMENTS);
        assert_eq!(outcome.over_limit, 2);
        assert_eq!(outcome.invalid, 0);
        let staged = store.draft_attachments_for(7);
        assert_eq!(staged.len(), MAX_ATTACHMENTS);
        assert_eq!(staged[0].filename, "file-0.txt");
        assert_eq!(staged[0].size, "payload 0".len() as u64);
        assert_eq!(staged[0].content_type.as_deref(), Some("text/plain"));
        assert!(is_image_file("photo.PNG", None));
        assert!(!is_image_file("notes.txt", Some("text/plain")));

        // Remove middle entry; order of the rest is preserved.
        store.remove_draft_attachment(7, 3);
        let staged = store.draft_attachments_for(7);
        assert_eq!(staged.len(), MAX_ATTACHMENTS - 1);
        assert_eq!(staged[3].filename, "file-4.txt");

        // Missing paths / directories are rejected, not staged.
        let outcome = store.add_draft_attachments(8, [dir.clone(), dir.join("nope.bin")]);
        assert_eq!(outcome.added, 0);
        assert_eq!(outcome.invalid, 2);
        assert!(store.draft_attachments_for(8).is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quick_reactions_use_most_used_and_fallback() {
        let mut s = Store::default();
        // Fresh account: official fallback 100, laughing, sparkling_heart.
        let fb = s.quick_reaction_emojis();
        assert_eq!(fb.len(), 3);
        assert_eq!(fb[0], crate::assets::shortcode_to_unicode("100").unwrap());
        assert_eq!(fb[1], crate::assets::shortcode_to_unicode("laughing").unwrap());
        assert_eq!(fb[2], crate::assets::shortcode_to_unicode("sparkling_heart").unwrap());

        // One frequent reaction merges with the fallback (deduped, capped at 3).
        let eyes = crate::assets::shortcode_to_unicode("eyes").unwrap();
        s.track_reaction_usage(eyes);
        let q = s.quick_reaction_emojis();
        assert_eq!(q[0], eyes);
        assert_eq!(q.len(), 3);
        assert!(!q.contains(&crate::assets::shortcode_to_unicode("sparkling_heart").unwrap()));

        // Three distinct most-used reactions replace the fallback entirely.
        let thumbsup = crate::assets::shortcode_to_unicode("thumbsup").unwrap();
        let tada = crate::assets::shortcode_to_unicode("tada").unwrap();
        s.track_reaction_usage(thumbsup);
        s.track_reaction_usage(thumbsup);
        s.track_reaction_usage(tada);
        let q = s.quick_reaction_emojis();
        assert_eq!(q, vec![thumbsup, tada, eyes]);
    }

    #[test]
    fn member_role_sections_group_by_highest_hoisted_role() {
        use aether_models::Role;
        let mut s = Store::default();
        let mut g = Guild { id: 1, name: "g".into(), ..Default::default() };
        g.roles = vec![
            Role { id: 10, name: "Mod".into(), color: None, position: 3, hoist: true, permissions: 0 },
            Role { id: 11, name: "Helper".into(), color: None, position: 2, hoist: false, permissions: 0 },
            Role { id: 12, name: "Dev".into(), color: None, position: 1, hoist: true, permissions: 0 },
        ];
        s.guilds.insert(1, g);
        let mk = |id: u64, name: &str, roles: Vec<u64>| Member {
            user: Some(User { id, username: name.into(), ..Default::default() }),
            roles,
            ..Default::default()
        };
        s.members.insert(
            1,
            vec![
                mk(1, "alice", vec![10, 11, 12]),
                mk(2, "bob", vec![11]),
                mk(3, "carol", vec![12]),
                mk(4, "dave", vec![10]),
            ],
        );
        for uid in 1..=4u64 {
            s.presences.insert(
                uid,
                Presence { status: PresenceStatus::Online, ..Default::default() },
            );
        }
        let sections = s.member_role_sections(1);
        let titles: Vec<&str> = sections.iter().map(|(t, _, _)| t.as_str()).collect();
        // Mod (pos 3) before Dev (pos 1); bob only has a non-hoisted role -> ONLINE.
        assert_eq!(titles, vec!["Mod", "Dev", "ONLINE"]);
        assert_eq!(
            sections[0].1.iter().map(|m| m.display_name()).collect::<Vec<_>>(),
            vec!["alice", "dave"]
        );
        assert_eq!(
            sections[1].1.iter().map(|m| m.display_name()).collect::<Vec<_>>(),
            vec!["carol"]
        );
        assert_eq!(
            sections[2].1.iter().map(|m| m.display_name()).collect::<Vec<_>>(),
            vec!["bob"]
        );
    }

    #[test]
    fn find_user_resolves_dm_recipients_and_authors() {
        let mut s = Store::default();
        let alice = User {
            id: 7,
            username: "alice".into(),
            ..Default::default()
        };
        let dm = Channel {
            id: 70,
            kind: 1,
            recipients: vec![alice],
            ..Default::default()
        };
        s.channels.insert(70, dm);
        // Not in any guild member list, yet resolvable for the profile popout.
        assert_eq!(
            s.find_user(7).map(|u| u.username),
            Some("alice".to_string())
        );
        let bob = User {
            id: 8,
            username: "bob".into(),
            ..Default::default()
        };
        s.messages.entry(70).or_default().push(Message {
            id: 1,
            channel_id: 70,
            author: bob,
            ..Default::default()
        });
        assert_eq!(s.find_user(8).map(|u| u.username), Some("bob".to_string()));
        assert!(s.find_user(9).is_none());
    }

    #[test]
    fn profile_and_user_updates_refresh_cached_display_name_styles() {
        use aether_models::{DisplayNameStyles, UserProfile};
        let stale = DisplayNameStyles {
            font_id: Some(8),
            effect_id: Some(8),
            colors: vec![0, 0x4b0080, 0x9500ff, 0x4b0080],
        };
        let fresh = DisplayNameStyles {
            font_id: Some(8),
            effect_id: Some(7),
            colors: vec![0x666666, 0x9502fd, 0x666666, 0x9502fd, 0x666666],
        };
        let mut s = Store::default();
        let alice = User {
            id: 7,
            username: "alice".into(),
            display_name_styles: Some(stale.clone()),
            ..Default::default()
        };
        s.channels.insert(
            70,
            Channel {
                id: 70,
                kind: 1,
                recipients: vec![alice.clone()],
                ..Default::default()
            },
        );
        s.messages.insert(
            70,
            vec![Message {
                id: 1,
                channel_id: 70,
                author: alice.clone(),
                ..Default::default()
            }],
        );
        s.profiles.insert(
            7,
            UserProfile {
                user: Some(alice.clone()),
                display_name_styles: Some(fresh.clone()),
                ..Default::default()
            },
        );
        s.apply_user_styles(7, Some(fresh.clone()));
        assert_eq!(
            s.channels[&70].recipients[0].display_name_styles,
            Some(fresh.clone())
        );
        assert_eq!(s.messages[&70][0].author.display_name_styles, Some(fresh.clone()));
        assert_eq!(
            s.profiles[&7].user.as_ref().unwrap().display_name_styles,
            Some(fresh.clone())
        );
        // Gateway USER_UPDATE carries a full user record and clears styles when
        // the field is explicitly null.
        let updated = User {
            id: 7,
            username: "alice".into(),
            global_name: Some("Alice".into()),
            display_name_styles: None,
            ..Default::default()
        };
        s.update_user_everywhere(&updated, true);
        assert_eq!(s.channels[&70].recipients[0].display_name_styles, None);
        assert_eq!(s.messages[&70][0].author.display_name_styles, None);
        assert_eq!(
            s.channels[&70].recipients[0].global_name.as_deref(),
            Some("Alice")
        );
    }

    #[test]
    fn sidebar_groups_nests_children_in_position_order() {
        let mut s = Store::default();
        let ch = |id: u64, kind: u8, name: &str, parent: Option<u64>, position: i32| Channel {
            id,
            guild_id: Some(1),
            kind,
            name: name.into(),
            parent_id: parent,
            position,
            ..Default::default()
        };
        for c in [
            ch(10, 4, "talk", None, 0),
            ch(11, 0, "b", Some(10), 1),
            ch(12, 0, "a", Some(10), 0),
            ch(13, 0, "loose", None, 0),
        ] {
            s.channels.insert(c.id, c);
        }
        s.guild_channels.insert(1, vec![12, 11, 10, 13]);

        let groups = s.sidebar_groups(1);
        assert_eq!(groups.len(), 2);
        assert!(groups[0].category.is_none());
        assert_eq!(
            groups[0].channels.iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![13]
        );
        assert_eq!(groups[1].category.as_ref().unwrap().id, 10);
        assert_eq!(
            groups[1].channels.iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![12, 11]
        );
    }

    #[test]
    fn threads_and_mentions_helpers() {
        let mut s = Store::default();
        s.me = Some(User {
            id: 1,
            username: "me".into(),
            ..Default::default()
        });
        let mk = |id: u64, parent: u64, archived: bool, last: u64| Channel {
            id,
            guild_id: Some(9),
            kind: 11,
            name: format!("t{id}"),
            parent_id: Some(parent),
            last_message_id: Some(last),
            thread_metadata: Some(aether_models::ThreadMetadata {
                archived,
                ..Default::default()
            }),
            ..Default::default()
        };
        s.upsert_thread(mk(20, 10, false, 100));
        s.upsert_thread(mk(21, 10, false, 200));
        s.upsert_thread(mk(22, 10, true, 300));
        s.upsert_thread(mk(23, 11, false, 400));
        // Sidebar: active threads of #10, most recent activity first.
        assert_eq!(s.threads_of(10), vec![21, 20]);
        assert_eq!(s.threads_of(11), vec![23]);
        // Panel: active + archived of #10.
        let all: Vec<u64> = s.all_threads_of(10).iter().map(|t| t.id).collect();
        assert_eq!(all, vec![22, 21, 20]);
        assert_eq!(s.thread_parent(21), Some(10));
        assert!(s.channels.contains_key(&21));
        s.remove_thread(21);
        assert!(!s.threads.contains_key(&21));
        assert!(!s.channels.contains_key(&21));
        assert_eq!(s.threads_of(10), vec![20]);

        // Mentions: <@1> in content, mention_everyone, @everyone text.
        let mut m = Message {
            id: 5,
            channel_id: 50,
            author: User {
                id: 2,
                username: "bob".into(),
                ..Default::default()
            },
            content: "hey <@1> look".into(),
            ..Default::default()
        };
        assert!(s.message_mentions_me(&m));
        s.record_mention(Some(9), &m);
        m.content = "nothing here".into();
        assert!(!s.message_mentions_me(&m));
        m.mention_everyone = true;
        assert!(s.message_mentions_me(&m));
        // Your own message never counts as a mention of you.
        m.author.id = 1;
        assert!(!s.message_mentions_me(&m));
        assert_eq!(s.mentions_inbox.len(), 1);
        assert_eq!(s.mentions_inbox[0].message.id, 5);
    }

    #[test]
    fn dm_list_puts_most_recent_conversations_first() {
        let mut s = Store::default();
        let dm = |id: u64, last: Option<u64>| Channel {
            id,
            kind: 1,
            last_message_id: last,
            ..Default::default()
        };
        // READY order is not trusted: DMs are sorted by recency.
        s.dms = vec![10, 20, 30, 40];
        s.channels.insert(10, dm(10, Some(100)));
        s.channels.insert(20, dm(20, Some(400)));
        s.channels.insert(30, dm(30, Some(300)));
        s.channels.insert(40, dm(40, None)); // empty DM -> sorted by id (creation)
        let ids = |s: &Store| s.dm_list().iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(&s), vec![20, 30, 10, 40]);
        // A freshly arrived message in DM 10 bumps it to the top.
        s.set_last_message(10, 500);
        assert_eq!(ids(&s), vec![10, 20, 30, 40]);
        // An even newer message in an empty DM moves that one up.
        s.set_last_message(40, 600);
        assert_eq!(ids(&s), vec![40, 10, 20, 30]);
        // Older ids never override a newer last_message_id.
        s.set_last_message(20, 50);
        assert_eq!(s.channels[&20].last_message_id, Some(400));
        // No last_message_id on the channel: newest cached message counts.
        s.channels.insert(30, dm(30, None));
        s.messages.insert(
            30,
            vec![
                Message {
                    id: 900,
                    channel_id: 30,
                    ..Default::default()
                },
                Message {
                    id: 950,
                    channel_id: 30,
                    ..Default::default()
                },
            ],
        );
        assert_eq!(ids(&s), vec![30, 40, 10, 20]);
    }

    #[test]
    fn indicator_of_maps_streaming_invisible_and_statuses() {
        use crate::textures::StatusIcon;
        let mut s = Store::default();
        s.me = Some(User {
            id: 1,
            username: "me".into(),
            ..Default::default()
        });
        s.presences.insert(
            1,
            Presence {
                status: PresenceStatus::Online,
                ..Default::default()
            },
        );
        s.my_status = PresenceStatus::Dnd;
        assert_eq!(s.indicator_of(1), StatusIcon::Dnd);
        // Invisible shows the offline ring on our own avatar.
        s.my_status = PresenceStatus::Invisible;
        assert_eq!(s.indicator_of(1), StatusIcon::Offline);
        // Other users: online + a type-1 streaming activity => purple glyph.
        s.presences.insert(
            2,
            Presence {
                status: PresenceStatus::Online,
                activities: vec![Activity {
                    kind: 1,
                    name: "Twitch".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        );
        assert_eq!(s.indicator_of(2), StatusIcon::Streaming);
        s.presences.insert(
            2,
            Presence {
                status: PresenceStatus::Idle,
                ..Default::default()
            },
        );
        assert_eq!(s.indicator_of(2), StatusIcon::Idle);
        assert_eq!(s.indicator_of(3), StatusIcon::Offline);
    }

    #[test]
    fn consecutive_messages_group_within_seven_minutes() {
        use chrono::{TimeZone, Utc};
        let t = |mins: u32| Utc.with_ymd_and_hms(2026, 12, 21, 12, mins, 0).unwrap();
        let mk = |id: u64, author: u64, mins: u32| Message {
            id,
            author: User { id: author, ..Default::default() },
            timestamp: t(mins),
            ..Default::default()
        };
        let a = mk(1, 7, 0);
        let b = mk(2, 7, 6);
        let c = mk(3, 7, 14);
        let other = mk(4, 8, 15);
        assert!(group_with(&a, &b));
        assert!(!group_with(&a, &c)); // > 7 minutes apart
        assert!(!group_with(&b, &other)); // different author
        assert!(same_local_day(&a, &c));
    }

    #[test]
    fn delete_permissions_cover_own_manage_admin_owner_overwrites_and_threads() {
        use aether_models::{PermissionOverwrite, Role};
        let mut s = Store::default();
        s.me = Some(User {
            id: 10,
            username: "me".into(),
            ..Default::default()
        });
        let g = Guild {
            id: 1,
            name: "g".into(),
            owner_id: Some(99),
            roles: vec![
                Role { id: 1, name: "@everyone".into(), ..Default::default() },
                Role { id: 20, name: "Mod".into(), permissions: PERM_MANAGE_MESSAGES, ..Default::default() },
                Role { id: 21, name: "Admin".into(), permissions: PERM_ADMINISTRATOR, ..Default::default() },
                Role { id: 22, name: "Helper".into(), permissions: 0, ..Default::default() },
            ],
            ..Default::default()
        };
        s.guilds.insert(1, g);
        let mk_member = |id: u64, roles: Vec<u64>| Member {
            user: Some(User { id, ..Default::default() }),
            roles,
            ..Default::default()
        };
        s.members.insert(
            1,
            vec![
                mk_member(10, vec![]),
                mk_member(11, vec![20]),
                mk_member(12, vec![21]),
                mk_member(99, vec![]),
            ],
        );
        let ch = Channel {
            id: 100,
            guild_id: Some(1),
            kind: 0,
            ..Default::default()
        };
        s.channels.insert(100, ch.clone());
        let own = |cid: u64| Message {
            id: 6,
            channel_id: cid,
            author: User { id: 10, ..Default::default() },
            ..Default::default()
        };
        let other = |cid: u64| Message {
            id: 5,
            channel_id: cid,
            author: User { id: 77, ..Default::default() },
            ..Default::default()
        };

        // Plain member: only their own message.
        assert!(s.can_delete_message(&own(100)));
        assert!(!s.can_delete_message(&other(100)));

        // MANAGE_MESSAGES role, Administrator role, and guild owner.
        for uid in [11u64, 12, 99] {
            s.me = Some(User { id: uid, ..Default::default() });
            assert!(s.can_delete_message(&other(100)), "user {uid} should moderate");
        }

        // Member overwrite allow grants MANAGE_MESSAGES to user 10; a channel
        // deny on their role strips it again.
        s.me = Some(User { id: 10, ..Default::default() });
        let mut granted = ch.clone();
        granted.permission_overwrites.push(PermissionOverwrite {
            kind: 1,
            id: 10,
            allow: PERM_MANAGE_MESSAGES,
            deny: 0,
        });
        s.channels.insert(100, granted.clone());
        assert!(s.can_delete_message(&other(100)));

        // A member-level deny overrides a role-level (or base) allow.
        let mut member_denied = ch.clone();
        member_denied.permission_overwrites.push(PermissionOverwrite {
            kind: 0,
            id: 20,
            allow: PERM_MANAGE_MESSAGES,
            deny: 0,
        });
        member_denied.permission_overwrites.push(PermissionOverwrite {
            kind: 1,
            id: 10,
            allow: 0,
            deny: PERM_MANAGE_MESSAGES,
        });
        s.channels.insert(100, member_denied);
        assert!(!s.can_delete_message(&other(100)));
        s.channels.insert(100, granted);

        // Threads inherit the parent channel's overwrites (no own overwrites).
        let thread = Channel {
            id: 101,
            guild_id: Some(1),
            kind: 11,
            parent_id: Some(100),
            ..Default::default()
        };
        s.channels.insert(101, thread);
        assert!(s.can_delete_message(&other(101)));

        // Restore plain channel, then deny MANAGE_MESSAGES to the Mod role at
        // channel level: even the guild-level role bit is neutralised.
        let mut denied = ch.clone();
        denied.permission_overwrites.push(PermissionOverwrite {
            kind: 0,
            id: 20,
            allow: 0,
            deny: PERM_MANAGE_MESSAGES,
        });
        s.channels.insert(100, denied);
        s.channels.insert(
            101,
            Channel {
                id: 101,
                guild_id: Some(1),
                kind: 11,
                parent_id: Some(100),
                ..Default::default()
            },
        );
        s.me = Some(User { id: 11, ..Default::default() });
        assert!(!s.can_delete_message(&other(100)));
        assert!(!s.can_delete_message(&other(101)));
        // Their own message is still deletable.
        assert!(s.can_delete_message(&Message {
            id: 7,
            channel_id: 100,
            author: User { id: 11, ..Default::default() },
            ..Default::default()
        }));

        // DMs: only our own messages (no guild permissions apply).
        let dm = Channel {
            id: 200,
            kind: 1,
            ..Default::default()
        };
        s.channels.insert(200, dm);
        s.me = Some(User { id: 10, ..Default::default() });
        assert!(!s.can_delete_message(&other(200)));
        assert!(s.can_delete_message(&own(200)));
    }

    #[test]
    fn reaction_events_track_our_own_toggle_and_custom_emoji() {
        let mut s = Store::default();
        s.me = Some(User { id: 10, username: "me".into(), ..Default::default() });
        s.messages.insert(
            5,
            vec![Message {
                id: 77,
                channel_id: 5,
                ..Default::default()
            }],
        );
        let custom = ReactionEmoji {
            id: Some(42),
            name: Some("party".into()),
            animated: false,
        };
        let react = |s: &mut Store, user: u64, action| {
            s.apply_reaction_event(5, 77, &custom, Some(user), action);
        };
        react(&mut s, 10, ReactionAction::Add);
        {
            let r = &s.messages[&5][0].reactions[0];
            assert_eq!(r.emoji.key(), "party:42");
            assert_eq!(r.count, 1);
            assert!(r.me);
        }
        // Duplicate own ADD (e.g. REST + gateway races) is idempotent.
        react(&mut s, 10, ReactionAction::Add);
        assert_eq!(s.messages[&5][0].reactions[0].count, 1);
        react(&mut s, 33, ReactionAction::Add);
        assert_eq!(s.messages[&5][0].reactions[0].count, 2);
        // Removing someone else's reaction keeps ours flagged.
        react(&mut s, 33, ReactionAction::Remove);
        let r = &s.messages[&5][0].reactions[0];
        assert_eq!(r.count, 1);
        assert!(r.me);
        // Removing ours clears the flag; count 0 drops the pill.
        react(&mut s, 10, ReactionAction::Remove);
        assert!(s.messages[&5][0].reactions.is_empty());
        // Variation selectors don't distinguish unicode reactions, but custom
        // emoji must match their exact `name:id` key.
        let heart = ReactionEmoji {
            id: None,
            name: Some("❤".into()),
            animated: false,
        };
        assert!(reaction_key_matches(&heart, "❤️"));
        assert!(!reaction_key_matches(&custom, "party:43"));
        assert!(reaction_key_matches(&custom, "party:42"));
    }

    #[test]
    fn poll_vote_reactions_update_vote_details_idempotently() {
        use aether_models::{Poll, PollAnswer, Reaction, ReactionCountDetails, ReactionEmoji};
        let mut s = Store::default();
        s.me = Some(User {
            id: 10,
            username: "me".into(),
            ..Default::default()
        });
        let poll = Poll {
            question: aether_models::PollMedia {
                text: Some("Q".into()),
                ..Default::default()
            },
            answers: vec![
                PollAnswer {
                    answer_id: 1,
                    ..Default::default()
                },
                PollAnswer {
                    answer_id: 2,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        s.messages.insert(
            5,
            vec![Message {
                id: 77,
                channel_id: 5,
                poll: Some(poll),
                reactions: vec![Reaction {
                    count: 0,
                    me: false,
                    emoji: ReactionEmoji {
                        id: Some(1),
                        name: Some(String::new()),
                        animated: false,
                    },
                    count_details: Some(ReactionCountDetails {
                        burst: 0,
                        normal: 0,
                        vote: Some(2),
                    }),
                    me_vote: Some(false),
                }],
                ..Default::default()
            }],
        );
        let emoji = |id: u64| ReactionEmoji {
            id: Some(id),
            name: Some(String::new()),
            animated: false,
        };
        let vote = |s: &Store, id: u64| {
            s.messages[&5][0]
                .reactions
                .iter()
                .find(|r| r.emoji.id == Some(id))
                .map(|r| (r.vote_count(), r.did_vote()))
                .unwrap_or((0, false))
        };
        // Our optimistic add is idempotent with the gateway echo.
        s.apply_reaction_event(5, 77, &emoji(1), Some(10), ReactionAction::Add);
        assert_eq!(vote(&s, 1), (3, true));
        s.apply_reaction_event(5, 77, &emoji(1), Some(10), ReactionAction::Add);
        assert_eq!(vote(&s, 1), (3, true));
        // Other users' votes move the count without touching `me_vote`.
        s.apply_reaction_event(5, 77, &emoji(1), Some(33), ReactionAction::Add);
        assert_eq!(vote(&s, 1), (4, true));
        s.apply_reaction_event(5, 77, &emoji(1), Some(10), ReactionAction::Remove);
        assert_eq!(vote(&s, 1), (3, false));
        s.apply_reaction_event(5, 77, &emoji(1), Some(10), ReactionAction::Remove);
        assert_eq!(vote(&s, 1), (3, false));
        s.apply_reaction_event(5, 77, &emoji(1), Some(33), ReactionAction::Remove);
        assert_eq!(vote(&s, 1), (2, false));

        s.apply_poll_votes_synced(5, 77, &[(1, 5, true), (2, 2, false)]);
        assert_eq!(vote(&s, 1), (5, true));
        assert_eq!(vote(&s, 2), (2, false));
    }

    #[test]
    fn pending_delete_preview_uses_sticker_or_attachment_fallback() {
        let mut m = Message {
            id: 1,
            channel_id: 2,
            content: "hello\nworld".into(),
            author: User {
                id: 3,
                username: "alice".into(),
                global_name: Some("Alice".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let p = PendingDelete::for_message(&m, false);
        assert_eq!(p.preview, "hello world");
        assert_eq!(p.author_name, "Alice");
        assert!(!p.own);
        m.content.clear();
        m.attachments.push(aether_models::Attachment {
            filename: "cat.png".into(),
            ..Default::default()
        });
        assert_eq!(PendingDelete::for_message(&m, true).preview, "[Attachment] cat.png");
    }

    #[test]
    fn dm_names_are_white_and_guild_names_use_role_or_default_color() {
        use aether_models::Role;
        let mut s = Store::default();
        let g = Guild {
            id: 1,
            name: "g".into(),
            roles: vec![
                Role { id: 1, name: "@everyone".into(), ..Default::default() },
                Role { id: 2, name: "Red".into(), color: Some(0xf23f43), ..Default::default() },
            ],
            ..Default::default()
        };
        s.guilds.insert(1, g);
        s.members.insert(
            1,
            vec![
                Member {
                    user: Some(User { id: 10, ..Default::default() }),
                    roles: vec![2],
                    ..Default::default()
                },
                Member {
                    user: Some(User { id: 11, ..Default::default() }),
                    roles: vec![],
                    ..Default::default()
                },
            ],
        );
        // DMs / group DMs: always plain bright white.
        assert_eq!(s.message_color_for(None, 10), theme::TEXT_BRIGHT());
        assert_eq!(s.message_color_for(None, 11), theme::TEXT_BRIGHT());
        // Guild: role color when present, default white otherwise.
        assert_eq!(s.message_color_for(Some(1), 10), egui::Color32::from_rgb(0xf2, 0x3f, 0x43));
        assert_eq!(s.message_color_for(Some(1), 11), theme::TEXT_BRIGHT());
    }

    #[test]
    fn ordered_guild_ids_follow_personal_folder_order_then_remaining() {
        let mut s = Store::default();
        for id in [10u64, 20, 30, 40] {
            s.guilds.insert(
                id,
                Guild {
                    id,
                    name: format!("g{id}"),
                    ..Default::default()
                },
            );
        }
        // Folder order lists 30, then 10 + 20; 40 has no folder entry and is
        // appended in READY order after the folder entries.
        s.guild_order = vec![30, 999, 10, 20];
        assert_eq!(s.ordered_guild_ids(), vec![30, 10, 20, 40]);
    }

    #[test]
    fn user_panel_mute_and_deafen_follow_official_toggle_rules() {
        let mut s = Store::default();
        assert!(!s.self_mute && !s.self_deaf);
        // Mute on/off alone.
        s.toggle_self_mute();
        assert!(s.self_mute && !s.self_deaf);
        s.toggle_self_mute();
        assert!(!s.self_mute && !s.self_deaf);
        // Deafen implies mute; undeafen restores the mic.
        s.toggle_self_deaf();
        assert!(s.self_deaf && s.self_mute);
        s.toggle_self_deaf();
        assert!(!s.self_deaf && !s.self_mute);
        // Clicking the mic while deafened undeafens as well as unmutes.
        s.toggle_self_deaf();
        assert!(s.self_mute && s.self_deaf);
        s.toggle_self_mute();
        assert!(!s.self_mute && !s.self_deaf);
        // Muting while undeafened never changes deafen.
        s.toggle_self_mute();
        s.toggle_self_mute();
        assert!(!s.self_mute && !s.self_deaf);
    }

    #[test]
    fn forget_message_cleans_feed_pins_reply_mentions_and_pending_dialog() {
        let mut s = Store::default();
        let m = Message {
            id: 9,
            channel_id: 4,
            author: User { id: 5, username: "a".into(), ..Default::default() },
            content: "hi".into(),
            ..Default::default()
        };
        let keep = Message { id: 10, channel_id: 4, ..Default::default() };
        s.messages.insert(4, vec![m.clone(), keep.clone()]);
        s.pins.insert(4, vec![m.clone(), keep.clone()]);
        s.draft_replies.insert(4, 9);
        s.mentions_inbox.push(MentionEntry { guild_id: None, message: m.clone() });
        s.pending_delete = Some(PendingDelete::for_message(&m, false));
        s.forget_message(4, 9);
        assert_eq!(s.messages[&4].len(), 1);
        assert_eq!(s.messages[&4][0].id, 10);
        assert_eq!(s.pins[&4].len(), 1);
        assert_eq!(s.pins[&4][0].id, 10);
        assert!(!s.draft_replies.contains_key(&4));
        assert!(s.mentions_inbox.is_empty());
        assert!(s.pending_delete.is_none());
        // Deleting a different id leaves the pending dialog alone.
        s.pending_delete = Some(PendingDelete::for_message(&keep, false));
        s.forget_message(4, 999);
        assert_eq!(s.messages[&4].len(), 1);
        assert!(s.pending_delete.is_some());
        // Deleting the message the dialog is for clears it too.
        s.forget_message(4, 10);
        assert!(s.messages[&4].is_empty());
        assert!(s.pending_delete.is_none());
    }
}
