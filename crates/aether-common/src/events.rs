//! Events flowing net → UI, and commands flowing UI → net.

use std::path::PathBuf;

use aether_models::{
    Activity, AuthSession, Channel, CustomStatus, Guild, Member, Message,
    PresenceStatus, ReactionEmoji, Relationship, SafetyHub, User, UserProfile,
};

#[derive(Clone, Debug)]
pub enum UiEvent {
    Login(LoginEvent),
    Qr(QrEvent),
    Gateway(GatewayState),
    Ready {
        user: User,
        guilds: Vec<Guild>,
        dms: Vec<Channel>,
        /// `READY.auth_session_id_hash` — identifies this device's entry in
        /// `GET /auth/sessions` so Settings can split Current / Other Devices.
        auth_session_id_hash: Option<String>,
    },
    GuildCreate(Guild),
    /// User's personal server order from Discord's `guild_folders` settings
    /// (flattened). Applied on top of READY guilds in the UI.
    GuildOrderLoaded(Vec<u64>),
    /// Discord `emoji_reaction_frecency` from `/users/@me/settings-proto/2`
    /// (`(emoji key, frecency score, total uses)`), used for the message hover
    /// bar's most-used quick reactions.
    ReactionFrecencyLoaded(Vec<(String, f64, u32)>),
    MessagesLoaded {
        channel_id: u64,
        messages: Vec<Message>,
        older: bool,
    },
    /// Loading a channel's history failed (e.g. 50001 Missing Access for a
    /// channel this account can't view). Shown inline instead of as a toast.
    MessagesFailed {
        channel_id: u64,
        error: String,
    },
    MessageCreated(Message),
    MessageUpdated(Message),
    MessageDeleted {
        channel_id: u64,
        message_id: u64,
    },
    /// Result of fetching a window of messages around a target
    /// (`GET /channels/{id}/messages?around={mid}`) for reply-reference jumps.
    MessagesAround {
        channel_id: u64,
        result: Result<Vec<Message>, String>,
    },
    /// A pin/unpin request succeeded (`PUT/DELETE /channels/{id}/pins/{mid}`).
    MessagePinned {
        channel_id: u64,
        message_id: u64,
        pinned: bool,
    },
    Typing {
        channel_id: u64,
        user_id: u64,
        name: Option<String>,
    },
    /// Gateway `CALL_CREATE` / `CALL_UPDATE` / `CALL_DELETE` for a DM/group
    /// call. `ringing` lists the user ids currently being rung.
    CallUpdate {
        channel_id: u64,
        ringing: Vec<u64>,
        deleted: bool,
    },
    /// Gateway `VOICE_STATE_UPDATE` for a user joining/updating/leaving a
    /// voice call (used to drive the DM call panel).
    VoiceStateUpdate {
        guild_id: Option<u64>,
        channel_id: Option<u64>,
        user_id: u64,
        self_mute: bool,
        self_deaf: bool,
        self_video: bool,
    },
    PresenceUpdate {
        user_id: u64,
        status: PresenceStatus,
        custom_status: Option<CustomStatus>,
        activities: Vec<Activity>,
    },
    /// Gateway `USER_UPDATE`: updated user object (name, avatar, display-name
    /// styles, etc.). `styles_present` distinguishes an explicit
    /// `display_name_styles: null` (cleared) from a partial payload.
    UserUpdate {
        user: User,
        styles_present: bool,
    },
    /// Full profile fetched from `GET /users/{id}/profile` (`None` when the
    /// fetch failed — the UI keeps its local user data).
    ProfileLoaded {
        user_id: u64,
        profile: Option<UserProfile>,
    },
    MembersLoaded {
        guild_id: u64,
        members: Vec<Member>,
    },
    /// Pinned messages for a channel (from GET /channels/{id}/pins).
    PinsLoaded {
        channel_id: u64,
        pins: Vec<Message>,
    },
    /// Result of accepting an invite: guild name on success, Discord's error
    /// message otherwise.
    JoinGuildResult(Result<String, String>),
    /// Full friend/relationship list (from READY or GET /users/@me/relationships).
    RelationshipsLoaded { relationships: Vec<Relationship> },
    RelationshipAdded(Relationship),
    RelationshipRemoved { user_id: u64 },
    FriendActionResult(Result<String, String>),
    /// A DM channel was created/fetched via POST /users/@me/channels.
    DmOpened(Channel),
    /// A private channel (one-to-one DM or group DM) was created/updated:
    /// gateway READY, CHANNEL_CREATE or CHANNEL_UPDATE.
    PrivateChannelUpsert(Channel),
    /// A private channel was deleted/closed (gateway CHANNEL_DELETE).
    PrivateChannelDeleted { channel_id: u64 },
    /// A recipient was added to or removed from a group DM (gateway
    /// CHANNEL_RECIPIENT_ADD / CHANNEL_RECIPIENT_REMOVE).
    PrivateRecipient {
        channel_id: u64,
        user: User,
        add: bool,
    },
    /// Reaction added/removed on a message (gateway MESSAGE_REACTION_* events).
    ReactionEvent {
        channel_id: u64,
        message_id: u64,
        emoji: ReactionEmoji,
        user_id: Option<u64>,
        action: ReactionAction,
    },
    MessagesBulkDeleted { channel_id: u64, ids: Vec<u64> },
    /// A thread was created/updated (gateway READY/GUILD_CREATE `threads`,
    /// THREAD_CREATE, THREAD_UPDATE, THREAD_LIST_SYNC or our own create call).
    ThreadUpsert(Channel),
    /// A thread was deleted (THREAD_DELETE).
    ThreadDelete { thread_id: u64 },
    /// THREAD_MEMBERS_UPDATE: member count changed.
    ThreadMembersUpdate {
        thread_id: u64,
        member_count: Option<u32>,
    },
    /// Result of POST /channels/{id}/threads (or .../messages/{mid}/threads).
    ThreadCreated(Result<Channel, String>),
    /// Archived public threads for a parent channel (GET .../threads/archived/public).
    ArchivedThreadsLoaded {
        channel_id: u64,
        threads: Vec<Channel>,
        has_more: bool,
    },
    /// Answer for a relayed page request (JSON, handed straight to the page's
    /// answer function by the UI thread).
    PageAnswer { json: String },
    /// GIF picker response from Discord's Klipy-backed endpoints
    /// (`/gifs/trending-gifs` or `/gifs/search`). `query` is empty for
    /// trending results.
    GifResults {
        kind: GifQueryKind,
        query: String,
        result: Result<Vec<GifItem>, String>,
    },
    /// Result of `POST /auth/forgot` from the login screen's
    /// "Forgot your password?" link.
    ForgotPasswordResult(Result<ForgotPasswordMethod, String>),
    /// Result of redeeming an emailed password-reset / one-time-login link
    /// inside Aether (`ResetWithLink` / `ResetMfa`).
    ResetLinkResult(Result<ResetLinkOutcome, String>),
    /// Result of `PUT /channels/{cid}/polls/{mid}/answers/@me`.
    PollVoteResult {
        channel_id: u64,
        message_id: u64,
        result: Result<(), String>,
    },
    /// Result of creating a poll message (`POST /channels/{cid}/messages`).
    PollSendResult { result: Result<(), String> },
    /// Gateway `MESSAGE_POLL_VOTE_ADD_MANY`: updated vote totals per answer.
    /// Each tuple is `(answer_id, vote_count, me_voted)`.
    PollVotesSynced {
        channel_id: u64,
        message_id: u64,
        votes: Vec<(u32, u32, bool)>,
    },
    OpenLink { url: String },
    Toast {
        kind: ToastKind,
        text: String,
    },
    /// Response of `GET /safety-hub/@me` (Account Standing).
    AccountStandingLoaded {
        result: Result<SafetyHub, String>,
    },
    /// Response of `GET /auth/sessions` (Logged-in Devices).
    SessionsLoaded {
        result: Result<Vec<AuthSession>, String>,
    },
    /// Result of `POST /auth/sessions/logout`; carries the removed hashes.
    SessionsLoggedOut {
        result: Result<Vec<String>, String>,
    },
    /// Result of `PATCH /users/@me` (username / email / password changes).
    AccountUpdated {
        kind: AccountUpdateKind,
        result: Result<(User, Option<String>), String>,
    },
    /// Result of `PUT /users/@me/email` (send the verification code).
    EmailCodeSent(Result<(), String>),
    /// Result of `POST /users/@me/email/verify-code`; yields the email token.
    EmailCodeVerified(Result<String, String>),
    /// Result of `POST /users/@me/disable` or `/users/@me/delete`.
    AccountRemoved {
        deleted: bool,
        result: Result<(), String>,
    },
    /// Result of `POST /users/@me/harvest` (Request my data), with the
    /// refreshed harvest status JSON on success.
    DataHarvestUpdated {
        result: Result<aether_models::HarvestStatus, String>,
    },
}

/// Which recovery email Discord sent from `POST /auth/forgot` (official enum
/// `511815::D`: `one_time_login` / `password_reset`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForgotPasswordMethod {
    OneTimeLogin,
    PasswordReset,
}

/// Result of redeeming an emailed recovery link inside Aether.
#[derive(Clone, Debug)]
pub enum ResetLinkOutcome {
    /// Password reset completed and the session token was handed to the net
    /// actor (UI receives `LoginEvent::Success`).
    LoggedIn,
    /// The account requires a second-factor code to finish `/auth/reset`.
    MfaRequired {
        token: String,
        ticket: String,
        methods: Vec<String>,
    },
}

/// Which account field an [`UiEvent::AccountUpdated`] response belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountUpdateKind {
    Username,
    Email,
    Password,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GifQueryKind {
    Trending,
    Search,
}

/// One GIF returned by Discord's `/gifs/trending-gifs` or `/gifs/search`
/// endpoints (official schema: `{width, height, src, gif_src, url, id}`).
#[derive(Clone, Debug)]
pub struct GifItem {
    pub id: String,
    /// Page URL the official client sends as the message content (Discord
    /// unfurls it into the inline GIF embed).
    pub url: String,
    /// Direct GIF media URL (what Aether renders inline / in the picker).
    pub gif_src: String,
    /// Preview source returned by Klipy (could be a webm/webp URL).
    pub src: String,
    pub width: u32,
    pub height: u32,
    /// Optional human-readable label (used by offline demo entries).
    pub title: String,
}

#[derive(Clone, Debug)]
pub enum LoginEvent {
    Busy(String),
    TotpRequired { ticket: String },
    Success,
    Failed(String),
    WebOpened,
    /// Open the embedded login page (RustCord-style in-app WebView).
    OpenPage,
}

#[derive(Clone, Debug)]
pub enum QrEvent {
    /// QR payload URL to render (`https://discord.com/ra/<nonce>`).
    Waiting(String),
    Scanned { user: String },
    Confirmed,
    Failed(String),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactionAction {
    /// A user added the reaction.
    Add,
    /// A user removed their reaction.
    Remove,
    /// Current user removed their reaction with this emoji (MESSAGE_REACTION_REMOVE_EMOJI).
    RemoveEmoji,
    /// All reactions on the message were cleared (MESSAGE_REACTION_REMOVE_ALL).
    RemoveAll,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GatewayState {
    Disconnected,
    Connecting,
    Connected,
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Error,
    Success,
}

/// One HTTP answer for the embedded login page, as the page reads it.
/// (Serialized verbatim and handed to the page's answer function.)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PageAnswer {
    pub id: String,
    #[serde(default)]
    pub error: bool,
    #[serde(default)]
    pub held: bool,
    pub status: u16,
    #[serde(rename = "statusText")]
    pub status_text: String,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub base64: bool,
}

/// One answer row from the Create a Poll modal. `emoji` is the unicode emoji
/// picked for the answer (optional), sent as `poll_media.emoji.name`.
#[derive(Clone, Debug)]
pub struct PollDraftAnswer {
    pub text: String,
    pub emoji: Option<String>,
}

/// One local file to upload with a message. The UI resolves the display name
/// and MIME type; the net actor reads the bytes and builds the multipart body.
#[derive(Clone, Debug)]
pub struct OutgoingFile {
    pub path: PathBuf,
    pub filename: String,
    pub content_type: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Command {
    LoginEmail { login: String, password: String },
    /// Request a recovery email (`POST /auth/forgot` with `{login}`).
    ForgotPassword { login: String },
    /// Redeem an emailed Discord recovery link (password-reset token in
    /// `/reset#token=...` or one-time-login token in
    /// `/login/one-time?token=...`) and set a new password inside Aether.
    ResetWithLink { link: String, new_password: String },
    /// Finish an MFA-protected `/auth/reset` request with the authenticator
    /// code entered in Aether.
    SubmitResetMfa {
        token: String,
        password: String,
        ticket: String,
        code: String,
        method: String,
    },
    LoginTotp { code: String, ticket: String },
    QrBegin,
    QrCancel,
    PasskeyLogin,
    /// Open the embedded login page (RustCord-style in-app WebView of
    /// Discord's own login page; all methods incl. passkeys run there).
    OpenLoginPage,
    OpenWebLogin,
    StartSession { token: String },
    LoadMessages { channel_id: u64, before: Option<u64> },
    SendMessage {
        channel_id: u64,
        content: String,
        /// Message being replied to (adds `message_reference`).
        reply_to: Option<u64>,
    },
    /// Send a message with local file attachments (multipart
    /// `payload_json` + `files[n]`).
    SendAttachments {
        channel_id: u64,
        content: String,
        reply_to: Option<u64>,
        files: Vec<OutgoingFile>,
    },
    /// Create a poll message (`POST /channels/{cid}/messages` with `poll`).
    /// `duration` is hours: 1, 4, 8, 24, 72, 168 or 336.
    SendPoll {
        channel_id: u64,
        question: String,
        answers: Vec<PollDraftAnswer>,
        allow_multiselect: bool,
        duration: u32,
    },
    /// Submit/replace our poll vote (`PUT /channels/{cid}/polls/{mid}/answers/@me`).
    VotePoll {
        channel_id: u64,
        message_id: u64,
        answer_ids: Vec<u32>,
    },
    ToggleReaction {
        channel_id: u64,
        message_id: u64,
        /// Unicode emoji or `name:id` for custom emojis.
        emoji: String,
        add: bool,
    },
    DeleteMessage {
        channel_id: u64,
        message_id: u64,
    },
    /// Edit one of our own messages (`PATCH /channels/{id}/messages/{mid}`).
    EditMessage {
        channel_id: u64,
        message_id: u64,
        content: String,
    },
    /// Fetch messages around a specific message id (reply-reference jump when
    /// the original is not in the currently loaded window).
    LoadMessagesAround {
        channel_id: u64,
        message_id: u64,
    },
    /// Pin/unpin a message (`PUT`/`DELETE /channels/{id}/pins/{mid}`).
    SetPinned {
        channel_id: u64,
        message_id: u64,
        pinned: bool,
    },
    /// Ask the gateway (op 8) for guild members. `limit` 0 = all members
    /// (used for smaller guilds), otherwise the number of members to request.
    LoadMembers { guild_id: u64, limit: u32 },
    LoadPins { channel_id: u64 },
    /// Join a guild via invite code (POST /invites/{code}).
    JoinGuild { code: String },
    /// Fetch a user's full profile (bio, pronouns, mutuals, connections…).
    LoadProfile { user_id: u64, guild_id: Option<u64> },
    /// Refresh the friend/relationship list.
    LoadRelationships,
    /// Send a friend request by username (POST /users/@me/relationships).
    AddFriend { username: String },
    /// Accept an incoming friend request (PUT /users/@me/relationships/{id}).
    AcceptFriend { user_id: u64 },
    /// Remove a friend, cancel/ignore a request or unblock (DELETE).
    RemoveRelationship { user_id: u64 },
    /// Open (create/fetch) the DM channel with a user.
    OpenDm { user_id: u64 },
    /// Create a thread in `channel_id`; when `message_id` is set the thread is
    /// started from that message (`POST .../messages/{id}/threads`), otherwise
    /// it is a standalone thread (`POST /channels/{id}/threads`, type 11).
    CreateThread {
        channel_id: u64,
        message_id: Option<u64>,
        name: String,
    },
    /// Join a thread (`PUT /channels/{thread_id}/thread-members/@me`).
    JoinThread { thread_id: u64 },
    /// Fetch archived public threads of a parent channel.
    LoadArchivedThreads { channel_id: u64 },
    /// GIF picker: fetch trending GIFs from `/gifs/trending-gifs`.
    LoadTrendingGifs { limit: u32 },
    /// GIF picker: search GIFs via `/gifs/search`.
    SearchGifs { query: String, limit: u32 },
    /// GIF picker analytics: report the selected GIF via `POST /gifs/select`.
    GifSelected { id: String, query: String },
    /// Send a sticker message (`sticker_ids` in POST /channels/{id}/messages).
    SendSticker { channel_id: u64, sticker_id: String },
    /// Change our own presence status through the gateway (op 3 Presence
    /// Update). `status` is the wire value ("online" / "idle" / "dnd" /
    /// "invisible"); `custom_status` is re-sent as a type-4 activity so
    /// switching status never clears the user's custom status.
    SetStatus {
        status: String,
        custom_status: Option<CustomStatus>,
    },
    /// Gateway op 4 Voice State Update — join a DM voice/video call
    /// (`channel_id: Some(dm_id)`) or leave/disconnect (`None`).
    VoiceStateUpdate {
        guild_id: Option<u64>,
        channel_id: Option<u64>,
        self_mute: bool,
        self_deaf: bool,
        self_video: bool,
    },
    /// A page request relayed from the embedded login WebView (RustCord-style
    /// XHR/fetch proxying): the net actor performs it as the client itself.
    PageRequest {
        id: String,
        method: String,
        url: String,
        headers: Vec<(String, String)>,
        body: Option<String>,
    },
    /// `GET /safety-hub/@me` — Account Standing state + classifications.
    LoadAccountStanding,
    /// `GET /auth/sessions` — logged-in devices.
    LoadSessions,
    /// `POST /auth/sessions/logout` for the given session id hashes.
    LogoutSessions { session_id_hashes: Vec<String> },
    /// `PATCH /users/@me` with only the fields relevant to the edit modal.
    UpdateAccount {
        kind: AccountUpdateKind,
        username: Option<String>,
        email: Option<String>,
        email_token: Option<String>,
        password: Option<String>,
        new_password: Option<String>,
    },
    /// `PUT /users/@me/email` — send the email-change verification code to
    /// the account's current email address.
    SendEmailCode,
    /// `POST /users/@me/email/verify-code` — exchange the emailed code for an
    /// email token accepted by `PATCH /users/@me`.
    VerifyEmailCode { code: String },
    /// `POST /users/@me/disable` or `/users/@me/delete` with the password.
    RemoveAccount { password: String, delete: bool },
    /// `POST /users/@me/harvest` — request a copy of account data for the
    /// selected backends (`Account`, `Analytics`, `Activities`, `Ads`,
    /// `Messages`, `Servers`, `Zendesk`).
    RequestDataHarvest { backends: Vec<String> },
    Logout,
}

