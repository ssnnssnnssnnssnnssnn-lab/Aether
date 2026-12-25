//! Demo/mock state: seeds a realistic store so every panel can be verified
//! without touching the network, plus a ticker that streams typing events
//! and new messages like a live gateway would.

use aether_models::*;
use chrono::Utc;

use aether_net::events::{ToastKind, UiEvent};

pub const GENERAL: u64 = 910_000_000_000_000_001;
pub const DEV_TALK: u64 = 910_000_000_000_000_002;
pub const MEMES: u64 = 910_000_000_000_000_003;
pub const VOICE_LOUNGE: u64 = 910_000_000_000_000_004;
pub const CAT_TEXT: u64 = 910_000_000_000_000_010;
pub const CAT_VOICE: u64 = 910_000_000_000_000_011;
pub const GUILD_HQ: u64 = 900_000_000_000_000_001;
pub const GUILD_RUST: u64 = 900_000_000_000_000_002;
pub const GUILD_GAMES: u64 = 900_000_000_000_000_003;
pub const ME: u64 = 800_000_000_000_000_001;
/// Demo group DMs: one with no custom name (titled by its recipients) and one
/// with a custom group name.
pub const GROUP_DM: u64 = 940_000_000_000_000_004;
pub const GROUP_NAMED: u64 = 940_000_000_000_000_005;

/// Everyone who takes part in a demo DM / group-DM call: all recipients plus
/// the current user.
pub fn call_participants(store: &crate::store::Store, channel_id: u64) -> Vec<u64> {
    let mut out = Vec::new();
    if let Some(ch) = store.channels.get(&channel_id) {
        for u in &ch.recipients {
            if !out.contains(&u.id) {
                out.push(u.id);
            }
        }
    }
    if let Some(me) = store.me.as_ref() {
        if !out.contains(&me.id) {
            out.push(me.id);
        }
    }
    out
}

/// Push a local demo `type = 3` (CALL) system message matching the gateway's
/// shape: `ended = None` renders "**name** started a call."; setting an end
/// timestamp / duration renders "started a call that lasted …".
pub fn push_call_message(
    store: &mut crate::store::Store,
    channel_id: u64,
    author: &User,
    started: chrono::DateTime<Utc>,
    ended: Option<chrono::DateTime<Utc>>,
    duration_ms: Option<u64>,
) -> u64 {
    let next_id = store
        .messages
        .get(&channel_id)
        .and_then(|l| l.iter().map(|m| m.id).max())
        .unwrap_or(950_000_000_000_000_000)
        + 1;
    let msg = Message {
        id: next_id,
        channel_id,
        author: author.clone(),
        content: String::new(),
        timestamp: started,
        kind: 3,
        call: Some(MessageCall {
            participants: call_participants(store, channel_id),
            ended_timestamp: ended,
            duration: duration_ms,
        }),
        ..Default::default()
    };
    store.messages.entry(channel_id).or_default().push(msg);
    next_id
}

/// Mark the channel's most recent still-open call system message as ended with
/// the given duration (mirrors the gateway `MESSAGE_UPDATE` after hang-up).
pub fn finish_open_call_message(store: &mut crate::store::Store, channel_id: u64, duration_ms: u64) {
    if let Some(list) = store.messages.get_mut(&channel_id) {
        if let Some(m) = list.iter_mut().rev().find(|m| {
            m.is_call()
                && m.call.as_ref().is_some_and(|c| {
                    c.ended_timestamp.is_none() && c.duration.is_none()
                })
        }) {
            if let Some(c) = m.call.as_mut() {
                c.ended_timestamp = Some(Utc::now());
                c.duration = Some(duration_ms);
            }
        }
    }
}

pub fn seed(store: &mut crate::store::Store) {
    use crate::store::Mode;
    store.mode = Mode::Main;
    store.demo = true;
    store.gateway = aether_net::GatewayState::Connected;

    store.me = Some(User {
        id: ME,
        username: "aetherian".into(),
        global_name: Some("Aetherian".into()),
        discriminator: Some("0".into()),
        avatar: None,
        bio: Some("Member of the Aether demo constellation".into()),
        email: Some("aetherian@example.com".into()),
        verified: true,
        ..Default::default()
    });
    // Settings fixtures: Account Standing + Logged-in Devices.
    store.account_standing = Some(SafetyHub {
        account_standing: AccountStanding {
            state: AccountStanding::ALL_GOOD,
        },
        username: Some("aetherian".into()),
        ..Default::default()
    });
    if std::env::var("AETHER_DEBUG_UI")
        .map(|v| v.split(',').any(|f| f == "standing=limited"))
        .unwrap_or(false)
    {
        store.account_standing = Some(SafetyHub {
            account_standing: AccountStanding {
                state: AccountStanding::LIMITED,
            },
            classifications: vec![
                SafetyClassification {
                    id: "1420000000000000000".into(),
                    description: "Harassment".into(),
                    max_expiration_time: Some("2099-01-01T00:00:00+00:00".into()),
                    guild_metadata: None,
                },
                SafetyClassification {
                    id: "1320000000000000000".into(),
                    description: "Spam".into(),
                    max_expiration_time: Some("2024-01-01T00:00:00+00:00".into()),
                    guild_metadata: None,
                },
            ],
            username: Some("aetherian".into()),
            ..Default::default()
        });
    }
    store.auth_session_id_hash = Some("aether-demo-current".into());
    store.sessions = Some(vec![AuthSession {
        id_hash: "aether-demo-current".into(),
        approx_last_used_time: Some(Utc::now().to_rfc3339()),
        client_info: Some(SessionClientInfo {
            location: Some("Unknown".into()),
            platform: Some("Desktop".into()),
            os: Some("Windows".into()),
            ..Default::default()
        }),
    }]);

    // ── Users ───────────────────────────────────────────────────────────
    let u = |id: u64, name: &str, gname: &str| User {
        id,
        username: name.into(),
        global_name: Some(gname.into()),
        discriminator: Some("0".into()),
        avatar: None,
        ..Default::default()
    };
    let nyx = User {
        bio: Some("Rust systems tinkerer. Building Aether's networking stack one reconnect at a time.".into()),
        display_name_styles: Some(aether_models::DisplayNameStyles {
            font_id: Some(4),       // CHICLE -> Jellybean
            effect_id: Some(2),     // GRADIENT
            colors: vec![0xff9de2, 0xa66bff, 0x6ea8ff],
        }),
        ..u(800_000_000_000_000_101, "nyx.dev", "Nyx")
    };
    let kira = User {
        bio: Some("design + frontend. asks you to check the countdown.".into()),
        ..u(800_000_000_000_000_102, "kira", "Kira")
    };
    let mika = User {
        bio: Some("OSS maintainer, theme token enjoyer.".into()),
        ..u(800_000_000_000_000_103, "mika_oss", "Mika")
    };
    let rex = User {
        bio: Some("Rustacean. More crates than disk space.".into()),
        ..u(800_000_000_000_000_104, "rex_rustacean", "Rex")
    };
    let sol = User {
        bio: Some("☀️ Solstice — here for the long summer evenings.".into()),
        ..u(800_000_000_000_000_105, "solstice", "Sol")
    };
    let jade = User {
        bio: Some("pixel pusher · Figma gremlin".into()),
        ..u(800_000_000_000_000_106, "jade.jpegs", "Jade")
    };
    let bob = u(800_000_000_000_000_107, "bob_the_builder", "Bob");
    let zed = u(800_000_000_000_000_108, "zedz", "Zed");
    let iris = u(800_000_000_000_000_109, "iris", "Iris");
    let frost = u(800_000_000_000_000_110, "frostbyte", "Frost");
    let luna = u(800_000_000_000_000_111, "luna.exe", "Luna");
    let oak = u(800_000_000_000_000_112, "oaktree", "Oak");

    // ── Guilds & roles ─────────────────────────────────────────────────
    // Permission bits mirror Discord's role bitfield. The demo account holds
    // the Admin role (Administrator), so it can moderate and delete messages
    // from other members just like a server admin in the real client.
    let role = |id: u64, name: &str, color: Option<u32>, pos: i32, permissions: u64| Role {
        id,
        name: name.to_string(),
        color,
        position: pos,
        hoist: true,
        permissions,
    };
    let admin = role(1, "Admin", Some(0xf23f43), 3, (1 << 3) | (1 << 13));
    let dev = role(2, "Dev", Some(0x5865f2), 2, 1 << 13);
    let regular = role(3, "Regular", Some(0x23a55a), 1, 0);
    let everyone = role(
        4,
        "@everyone",
        None,
        0,
        (1 << 10) | (1 << 11) | (1 << 16) | (1 << 6),
    );

    let mk_guild = |id, name: &str| Guild {
        id,
        name: name.into(),
        icon: None,
        roles: vec![everyone.clone(), regular.clone(), dev.clone(), admin.clone()],
        channels: vec![],
        ..Default::default()
    };
    store.guilds.insert(GUILD_HQ, mk_guild(GUILD_HQ, "Aether HQ"));
    store.guilds.insert(GUILD_RUST, mk_guild(GUILD_RUST, "Rust Community"));
    store.guilds.insert(GUILD_GAMES, mk_guild(GUILD_GAMES, "Game Dev Lounge"));

    // ── Channels ────────────────────────────────────────────────────────
    let ch = |id: u64, kind: u8, name: &str, parent: Option<u64>, pos: i32, topic: &str| Channel {
        id,
        guild_id: Some(GUILD_HQ),
        kind,
        name: name.into(),
        topic: if topic.is_empty() { None } else { Some(topic.into()) },
        position: pos,
        parent_id: parent,
        ..Default::default()
    };
    let push = |store: &mut crate::store::Store, c: Channel| {
        let gid = c.guild_id.unwrap();
        store.channels.insert(c.id, c.clone());
        store.guild_channels.entry(gid).or_default().push(c.id);
    };

    push(store, ch(CAT_TEXT, 4, "TEXT CHANNELS", None, 0, ""));
    push(store, ch(GENERAL, 0, "general", Some(CAT_TEXT), 0, "General chatter for the Aether project"));
    push(store, ch(DEV_TALK, 0, "dev-talk", Some(CAT_TEXT), 1, "Implementation talk & design review"));
    push(store, ch(MEMES, 0, "memes", Some(CAT_TEXT), 2, "Only the finest pixel artifacts"));
    push(store, ch(CAT_VOICE, 4, "VOICE CHANNELS", None, 1, ""));
    push(store, ch(VOICE_LOUNGE, 2, "The Lounge", Some(CAT_VOICE), 0, ""));

    let ch2 = |id: u64, name: &str, topic: &str| Channel {
        id,
        guild_id: Some(GUILD_RUST),
        kind: 0,
        name: name.into(),
        topic: Some(topic.into()),
        position: 0,
        parent_id: None,
        ..Default::default()
    };
    let push2 = |store: &mut crate::store::Store, c: Channel| {
        store.channels.insert(c.id, c.clone());
        store.guild_channels.entry(GUILD_RUST).or_default().push(c.id);
    };
    push2(store, ch2(920_000_000_000_000_001, "general", "Rust all day every day"));
    push2(store, ch2(920_000_000_000_000_002, "help", "Ask your questions here"));

    let ch3 = |id: u64, name: &str| Channel {
        id,
        guild_id: Some(GUILD_GAMES),
        kind: 0,
        name: name.into(),
        topic: None,
        position: 0,
        parent_id: None,
        ..Default::default()
    };
    let push3 = |store: &mut crate::store::Store, c: Channel| {
        store.channels.insert(c.id, c.clone());
        store.guild_channels.entry(GUILD_GAMES).or_default().push(c.id);
    };
    push3(store, ch3(930_000_000_000_000_001, "general"));
    push3(store, ch3(930_000_000_000_000_002, "screenshots"));

    // Extra guilds so the rail is long enough to scroll in demo mode.
    let extra_guilds: [&str; 12] = [
        "Design Systems", "Pixel Artists", "Synthwave Cafe", "Linux Enthusiasts",
        "Indie Hackers", "Shader Lab", "Retro Gaming", "Accessibility Guild",
        "TypeScript Fans", "Mechanical Keyboards", "Home Lab", "Book Club",
    ];
    for (i, name) in extra_guilds.iter().enumerate() {
        let gid = 900_000_000_000_000_010 + i as u64;
        store.guilds.insert(gid, mk_guild(gid, name));
        let cid = 930_000_000_000_001_000 + i as u64;
        let c = Channel {
            id: cid,
            guild_id: Some(gid),
            kind: 0,
            name: "general".into(),
            topic: Some(format!("Welcome to {name}")),
            position: 0,
            ..Default::default()
        };
        store.channels.insert(cid, c.clone());
        store.guild_channels.entry(gid).or_default().push(cid);
    }

    // ── DMs ─────────────────────────────────────────────────────────────
    for (id, user) in [
        (940_000_000_000_000_001, &nyx),
        (940_000_000_000_000_002, &kira),
        (940_000_000_000_000_003, &mika),
    ] {
        let dm = Channel {
            id,
            kind: 1,
            name: user.username.clone(),
            recipients: vec![user.clone()],
            ..Default::default()
        };
        store.channels.insert(id, dm.clone());
        store.dms.push(id);
    }
    // Group DMs: recipients exclude ourselves (matching READY), so names,
    // member counts (+1 for you) and composite PFPs match live group chats.
    for (id, name, recipients) in [
        (
            GROUP_DM,
            "",
            vec![kira.clone(), mika.clone(), jade.clone()],
        ),
        (
            GROUP_NAMED,
            "design crew",
            vec![nyx.clone(), kira.clone(), jade.clone(), mika.clone()],
        ),
    ] {
        let group = Channel {
            id,
            kind: 3,
            name: name.into(),
            recipients,
            ..Default::default()
        };
        store.channels.insert(id, group);
        store.dms.push(id);
    }

    // ── Members + presences ─────────────────────────────────────────────
    let member = |user: &User, roles: Vec<u64>, nick: Option<&str>| Member {
        user: Some(user.clone()),
        nick: nick.map(String::from),
        roles,
        joined_at: Some("2026-01-15T12:00:00+00:00".into()),
        ..Default::default()
    };
    store.members.insert(
        GUILD_HQ,
        vec![
            member(&nyx, vec![1], None),
            member(&kira, vec![2], None),
            member(&mika, vec![2], None),
            member(&rex, vec![3], None),
            member(&sol, vec![3], Some("SolarFlare")),
            member(&jade, vec![3], None),
            member(&bob, vec![], None),
            member(&zed, vec![], None),
            member(&iris, vec![], None),
            member(&frost, vec![], None),
            member(&luna, vec![], None),
            member(&oak, vec![], None),
            member(store.me.as_ref().unwrap(), vec![1], None),
        ],
    );
    if let Some(hq_members) = store.members.get(&GUILD_HQ).cloned() {
        for i in 0..extra_guilds.len() {
            store
                .members
                .insert(900_000_000_000_000_010 + i as u64, hq_members.clone());
        }
    }
    let act = |kind: u8, name: &str, details: Option<&str>, state: Option<&str>| Activity {
        kind,
        name: name.into(),
        details: details.map(String::from),
        state: state.map(String::from),
        ..Default::default()
    };
    let cs = |emoji: Option<&str>, text: &str| CustomStatus {
        text: (!text.is_empty()).then(|| text.to_string()),
        emoji: emoji.map(|e| ActivityEmoji {
            name: Some(e.to_string()),
            id: None,
            animated: false,
        }),
    };
    let now_ms = Utc::now().timestamp_millis().max(0) as u64;
    let seed_presence = |store: &mut crate::store::Store,
                         user: &User,
                         status: PresenceStatus,
                         custom_status: Option<CustomStatus>,
                         activities: Vec<Activity>| {
        store.presences.insert(
            user.id,
            Presence {
                status,
                custom_status,
                activities,
            },
        );
    };
    let me_user = store.me.clone().unwrap_or_default();
    seed_presence(store, &me_user, PresenceStatus::Online, None, vec![Activity {
        timestamps: Some(ActivityTimestamps { start: Some(now_ms.saturating_sub(900_000)), end: None }),
        ..act(0, "Visual Studio Code", Some("aether-ui"), Some("Editing app.rs"))
    }]);
    seed_presence(store, &nyx, PresenceStatus::Online, None, vec![act(0, "Rust Analyzer", Some("aether-net"), Some("gateway.rs"))]);
    seed_presence(store, &kira, PresenceStatus::Idle, None, vec![Activity {
        timestamps: Some(ActivityTimestamps { start: Some(now_ms.saturating_sub(60_000)), end: Some(now_ms + 180_000) }),
        ..act(2, "Spotify", Some("Midnight City"), Some("M83"))
    }]);
    seed_presence(store, &mika, PresenceStatus::Dnd, Some(cs(None, "In a meeting")), vec![]);
    seed_presence(store, &rex, PresenceStatus::Online, None, vec![act(0, "RustRover", Some("aether-ui"), Some("theme.rs"))]);
    seed_presence(store, &sol, PresenceStatus::Online, Some(cs(Some("☕"), "coffee break")), vec![]);
    seed_presence(store, &jade, PresenceStatus::Online, None, vec![act(0, "Figma", Some("Aether UI kit"), Some("Design review"))]);
    seed_presence(store, &bob, PresenceStatus::Offline, None, vec![]);
    seed_presence(store, &zed, PresenceStatus::Offline, None, vec![]);
    seed_presence(store, &iris, PresenceStatus::Idle, None, vec![]);
    seed_presence(store, &frost, PresenceStatus::Offline, None, vec![]);
    seed_presence(store, &luna, PresenceStatus::Offline, None, vec![]);
    seed_presence(store, &oak, PresenceStatus::Offline, None, vec![]);

    // ── Friends / relationships ─────────────────────────────────────────
    // Nitro profile theme fixture for the first one-to-one DM (Nyx): purple
    // gradient theme colors from the profile endpoint + Nitro since.
    store.profiles.insert(
        nyx.id,
        UserProfile {
            user: Some(nyx.clone()),
            user_profile: Some(ProfileDetails {
                bio: nyx.bio.clone(),
                theme_colors: Some(vec![0xa66bff, 0x6b4a85]),
                ..Default::default()
            }),
            premium_type: Some(2),
            premium_since: Some("2024-03-18T12:00:00+00:00".into()),
            connected_accounts: vec![
                ConnectedAccount {
                    kind: "github".into(),
                    id: "1".into(),
                    name: "nyx-dev".into(),
                    verified: true,
                },
                ConnectedAccount {
                    kind: "steam".into(),
                    id: "76561198000000000".into(),
                    name: "Nyx".into(),
                    verified: false,
                },
            ],
            ..Default::default()
        },
    );

    let rel = |kind: u8, user: &User, nickname: Option<&str>| aether_models::Relationship {
        id: user.id,
        kind,
        nickname: nickname.map(String::from),
        user: Some(user.clone()),
        user_ignored: false,
        ..Default::default()
    };
    let zephyr = u(800_000_000_000_000_121, "zephyr.wav", "Zephyr");
    let aurora = u(800_000_000_000_000_122, "aurora", "Aurora");
    let troll = u(800_000_000_000_000_123, "noisebox", "NoiseBox");
    for (kind, user, nick) in [
        (aether_models::relationship::REL_FRIEND, &nyx, None),
        (aether_models::relationship::REL_FRIEND, &kira, None),
        (aether_models::relationship::REL_FRIEND, &mika, None),
        (aether_models::relationship::REL_FRIEND, &rex, Some("Rexy")),
        (aether_models::relationship::REL_FRIEND, &sol, None),
        (aether_models::relationship::REL_FRIEND, &jade, None),
        (aether_models::relationship::REL_FRIEND, &bob, None),
        (aether_models::relationship::REL_INCOMING, &zephyr, None),
        (aether_models::relationship::REL_OUTGOING, &aurora, None),
        (aether_models::relationship::REL_BLOCKED, &troll, None),
    ] {
        store.relationships.insert(user.id, rel(kind, user, nick));
    }
    store.presences.insert(
        zephyr.id,
        Presence {
            status: PresenceStatus::Online,
            custom_status: Some(cs(None, "listening to rain")),
            activities: vec![],
        },
    );

    // ── Messages ────────────────────────────────────────────────────────
    let mut id_counter: u64 = 950_000_000_000_000_000;
    let mut msg = |store: &mut crate::store::Store, author: &User, channel: u64, content: &str, minutes_ago: i64| {
        id_counter += 1;
        let m = Message {
            id: id_counter,
            channel_id: channel,
            author: author.clone(),
            content: content.into(),
            timestamp: Utc::now() - chrono::Duration::minutes(minutes_ago),
            ..Default::default()
        };
        store.messages.entry(channel).or_default().push(m);
    };

    msg(store, &nyx, GENERAL, "morning everyone ☀️ pushed a new build overnight", 480);
    msg(store, &nyx, GENERAL, "the gateway reconnect logic now **exponentially backs off** instead of hammering the socket", 479);
    msg(store, &rex, GENERAL, "nice! does it also resume sessions now or is it still a fresh identify?", 475);
    msg(store, &nyx, GENERAL, "fresh identify for now, resume is on the list", 474);
    msg(store, &kira, GENERAL, "> fresh identify for now, resume is on the list\nthat's fine, reconnects are rare enough", 472);
    msg(store, &mika, GENERAL, "btw I updated the design tokens in the theme module\nall the panel colors come straight from the palette consts now", 300);
    msg(store, &mika, GENERAL, "`#313338` for chat, `#2b2d31` for the sidebars, `#1e1f22` for the guild rail", 299);
    msg(store, &rex, GENERAL, "chef's kiss 👌", 297);
    msg(store, &sol, GENERAL, "hey what's the ETA on the message composer refactor?", 180);
    msg(store, &nyx, GENERAL, "later today I think — enter-to-send is already wired up, shift+enter makes a newline", 178);
    msg(store, &nyx, GENERAL, "```rust\nfn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {\n    // 60fps and not a single blocked syscall\n    self.poll_events(ctx);\n}\n```", 177);
    msg(store, &jade, GENERAL, "omg code blocks render <t:DEVDEMO:R>", 90);
    msg(store, &jade, GENERAL, "||and spoilers actually work — click me||", 89);
    msg(store, &kira, GENERAL, "reminder: <t:DEVCALL:F> is the community call", 45);
    msg(store, &kira, GENERAL, "check the countdown: <t:DEVCALL:R>", 44);
    msg(store, &mika, GENERAL, "@everyone don't forget to star the repo if Aether works on your machine ⭐", 30);
    msg(store, &rex, GENERAL, "already starred ⭐ starred twice", 29);
    msg(store, &sol, GENERAL, "the member list groups online folks first with the role colors — looks proper", 20);
    msg(store, &nyx, GENERAL, "typing indicators are in too, watch the bottom of the chat", 12);
    msg(store, &nyx, GENERAL, "try hovering the sidebar, the server icons morph into rounded squares exactly like the real thing", 6);
    msg(store, &mika, GENERAL, "the full default emoji set is in the picker now — shortcodes work too :rocket: :tada: :heart:", 5);
    msg(store, &rex, GENERAL, "nice, :thumbsup: from me", 4);
    msg(store, &mika, GENERAL, "emoji spacing: 😀 😀😀 ❤️ ❤ 👍🏽 🇺🇸 👨‍👩‍👧 1️⃣ end", 3);

    // Offline GIF picker fixtures: items point at bundled animated sticker
    // WebPs (`bundle://…`) so the picker and inline GIF rendering animate
    // without network access. Search titles are deterministic for screenshots.
    store.gif_trending = demo_gifs();
    store.gif_trending_loaded = true;
    if let Some(gif) = store.gif_trending.iter().find(|g| g.title.contains("Rocket")) {
        let url = gif.url.clone();
        store.gif_previews.insert(
            url.clone(),
            crate::store::GifPreview {
                src: gif.gif_src.clone(),
                width: gif.width,
                height: gif.height,
            },
        );
        msg(store, &rex, GENERAL, &url, 2);
    }

    msg(store, &kira, DEV_TALK, "did we settle on `flume` over `std::sync::mpsc` for the event pump?", 240);
    msg(store, &nyx, DEV_TALK, "yes — flume is sync+async compatible so the tokio tasks and the UI thread share the same channel types", 239);
    msg(store, &mika, DEV_TALK, "```toml\nflume = { version = \"0.12\", features = [\"async\"] }\n```", 238);
    msg(store, &jade, DEV_TALK, "and all image decoding sits behind `spawn_blocking` so a 4k webp can't stall the frame loop", 200);
    msg(store, &sol, DEV_TALK, "<https://github.com/emilk/egui> docs were really handy for the LayoutJob renderer btw", 120);

    msg(store, &rex, MEMES, "when the UI thread blocks for 200ms", 600);
    msg(store, &rex, MEMES, "🤢🤮", 599);
    msg(store, &jade, MEMES, "screenshot attached below", 300);
    // Default sticker message (bundled official Lottie pack artwork rendered
    // to a static transparent PNG, exactly as MESSAGE_CREATE delivers it).
    if let Some(st) = crate::assets::find_sticker("796140620111544330") {
        let sticker_msg = Message {
            id: 950_000_000_000_009_999,
            channel_id: MEMES,
            author: rex.clone(),
            content: String::new(),
            timestamp: Utc::now() - chrono::Duration::minutes(279),
            sticker_items: vec![aether_models::StickerItem {
                id: st.id.clone(),
                name: st.name.clone(),
                format_type: st.format,
            }],
            ..Default::default()
        };
        store.messages.entry(MEMES).or_default().push(sticker_msg);
    }

    msg(store, &nyx, 940_000_000_000_000_001, "hey! tried the passkey button yet? it should pop Windows Hello", 90);
    let me_user = store.me.clone().unwrap_or_default();
    msg(store, &me_user, 940_000_000_000_000_001, "not yet, still on password + TOTP", 88);
    // Past DM calls (ended): compact call-system messages with duration.
    for (mins_ago, secs) in [(8i64, 3u64), (6, 4)] {
        let started = Utc::now() - chrono::Duration::minutes(mins_ago);
        push_call_message(
            store,
            940_000_000_000_000_001,
            &me_user,
            started,
            Some(started + chrono::Duration::milliseconds(secs as i64 * 1000)),
            Some(secs * 1000),
        );
    }
    msg(
        store,
        &me_user,
        GENERAL,
        "edited the hover bar - reply jump and the three-dot menu are in",
        1,
    );
    // Active poll fixture (official default layout: question, answers,
    // duration / "N votes ∙ 2d left" footer, vote + show-results actions).
    // Votes from other members are seeded so casting a vote immediately shows
    // percentages and the checked/selected answer treatment.
    let poll_now = Utc::now();
    let poll_answers = [
        ("Voice channels", 4u32, Some("🎙️")),
        ("Polls & events", 7, Some("📊")),
        ("Better theming", 2, None),
        ("Mobile companion", 1, None),
    ];
    let poll_media_answers: Vec<PollAnswer> = poll_answers
        .iter()
        .enumerate()
        .map(|(i, (text, _, emoji))| PollAnswer {
            answer_id: (i + 1) as u32,
            poll_media: PollMedia {
                text: Some((*text).into()),
                emoji: emoji.map(|e| PollEmoji {
                    id: None,
                    name: Some(e.into()),
                    animated: false,
                }),
                ..Default::default()
            },
        })
        .collect();
    let poll_reactions: Vec<Reaction> = poll_answers
        .iter()
        .enumerate()
        .map(|(i, (_, count, _))| Reaction {
            count: 0,
            me: false,
            emoji: ReactionEmoji {
                id: Some((i + 1) as u64),
                name: Some(String::new()),
                animated: false,
            },
            count_details: Some(ReactionCountDetails {
                burst: 0,
                normal: 0,
                vote: Some(*count),
            }),
            me_vote: Some(false),
        })
        .collect();
    let poll_msg = Message {
        id: 950_000_000_000_010_001,
        channel_id: GENERAL,
        author: nyx.clone(),
        content: String::new(),
        timestamp: poll_now - chrono::Duration::seconds(25),
        poll: Some(Poll {
            question: PollMedia {
                text: Some("What should we focus on next?".into()),
                ..Default::default()
            },
            answers: poll_media_answers,
            expiry: Some(poll_now + chrono::Duration::hours(54)),
            allow_multiselect: false,
            layout_type: Poll::LAYOUT_DEFAULT,
            results: None,
        }),
        reactions: poll_reactions,
        ..Default::default()
    };
    store
        .messages
        .entry(GENERAL)
        .or_default()
        .push(poll_msg);
    // Group DM conversations (composite PFPs, recipient-based / custom names).
    msg(store, &kira, GROUP_DM, "hey both — did you see the new group chat layout?", 34);
    msg(store, &mika, GROUP_DM, "yes! the composite avatars make it way easier to tell groups apart", 32);
    msg(store, &me_user, GROUP_DM, "and the header shows the real group name and member count now", 30);
    msg(store, &jade, GROUP_DM, "white usernames in DMs look much cleaner too", 28);
    msg(store, &nyx, GROUP_NAMED, "design crew: new palette pass is ready for review", 50);
    msg(store, &jade, GROUP_NAMED, "love it — the banner accent on the group panel is a nice touch", 47);

    for (i, name) in extra_guilds.iter().enumerate() {
        let cid = 930_000_000_000_001_000 + i as u64;
        msg(
            store,
            &nyx,
            cid,
            &format!("welcome to {name}! this is the #general channel"),
            600 + i as i64,
        );
    }

    // ── Threads + a mention of the current user (demo) ──────────────────
    let thread_id = 960_000_000_000_000_001u64;
    store.upsert_thread(aether_models::Channel {
        id: thread_id,
        guild_id: Some(GUILD_HQ),
        kind: 11,
        name: "composer redesign".into(),
        parent_id: Some(GENERAL),
        owner_id: Some(nyx.id),
        message_count: Some(3),
        member_count: Some(4),
        thread_metadata: Some(aether_models::ThreadMetadata {
            archived: false,
            auto_archive_duration: 1440,
            ..Default::default()
        }),
        ..Default::default()
    });
    msg(store, &nyx, thread_id, "let's move the composer redesign discussion here", 40);
    msg(store, &sol, thread_id, "good idea — the old thread was getting long", 38);
    msg(
        store,
        &jade,
        thread_id,
        &format!("<@{}> what do you think about the mention autocomplete?", ME),
        25,
    );
    let last_tid = store
        .messages
        .get(&thread_id)
        .and_then(|l| l.last())
        .map(|m| m.id);
    if let Some(t) = store.threads.get_mut(&thread_id) {
        t.last_message_id = last_tid;
    }
    if let Some(t) = store.threads.get(&thread_id).cloned() {
        store.channels.insert(thread_id, t);
    }
    // Thread starter card on the parent message the demo thread grew from.
    if let Some(list) = store.messages.get_mut(&GENERAL) {
        if let Some(m) = list
            .iter_mut()
            .find(|m| m.content.contains("ETA on the message composer refactor"))
        {
            m.thread = Some(Box::new(aether_models::Channel {
                id: thread_id,
                kind: 11,
                name: "composer redesign".into(),
                parent_id: Some(GENERAL),
                message_count: Some(3),
                member_count: Some(4),
                ..Default::default()
            }));
        }
    }
    // An archived thread under #general for the Threads panel.
    store.upsert_thread(aether_models::Channel {
        id: 960_000_000_000_000_002u64,
        guild_id: Some(GUILD_HQ),
        kind: 11,
        name: "release checklist".into(),
        parent_id: Some(GENERAL),
        owner_id: Some(mika.id),
        message_count: Some(6),
        member_count: Some(3),
        last_message_id: Some(950_000_000_000_000_300),
        thread_metadata: Some(aether_models::ThreadMetadata {
            archived: true,
            auto_archive_duration: 1440,
            ..Default::default()
        }),
        ..Default::default()
    });

    // ── A reply + reactions on a few demo messages ──────────────────────
    // Fill the Mentions inbox from the seeded history (newest first).
    let mention_scan: Vec<(Option<u64>, Message)> = store
        .messages
        .iter()
        .flat_map(|(cid, list)| {
            let gid = store.guild_of_channel(*cid);
            list.iter().cloned().map(move |m| (gid, m))
        })
        .collect();
    for (gid, m) in mention_scan {
        store.record_mention(gid, &m);
    }
    store
        .mentions_inbox
        .sort_by(|a, b| b.message.timestamp.cmp(&a.message.timestamp));

    if let Some(list) = store.messages.get_mut(&GENERAL) {
        if let Some(idx) = list
            .iter()
            .position(|m| m.content.starts_with("@everyone don't forget"))
        {
            let reminder_msg = list[idx].clone();
            id_counter += 1;
            let reply = Message {
                id: id_counter,
                channel_id: GENERAL,
                author: sol.clone(),
                content: "already on it — starred ⭐".into(),
                timestamp: reminder_msg.timestamp + chrono::Duration::seconds(30),
                kind: 19,
                message_reference: Some(aether_models::MessageReference {
                    kind: 0,
                    channel_id: Some(GENERAL),
                    guild_id: Some(GUILD_HQ),
                    message_id: Some(reminder_msg.id),
                }),
                referenced_message: Some(Box::new(reminder_msg)),
                ..Default::default()
            };
            list.insert(idx + 1, reply);
        }
        if let Some(own) = list
            .iter()
            .find(|m| m.content.starts_with("edited the hover bar"))
            .cloned()
        {
            id_counter += 1;
            list.push(Message {
                id: id_counter,
                channel_id: GENERAL,
                author: sol.clone(),
                content: "nice - clicking this reply line jumps back to the original".into(),
                timestamp: own.timestamp + chrono::Duration::seconds(12),
                kind: 19,
                message_reference: Some(aether_models::MessageReference {
                    kind: 0,
                    channel_id: Some(GENERAL),
                    guild_id: Some(GUILD_HQ),
                    message_id: Some(own.id),
                }),
                referenced_message: Some(Box::new(own)),
                ..Default::default()
            });
        }
        for m in list.iter_mut() {
            if m.content.starts_with("chef's kiss") {
                m.reactions = vec![
                    aether_models::Reaction {
                        count: 3,
                        me: false,
                        emoji: aether_models::ReactionEmoji {
                            id: None,
                            name: Some("👍".into()),
                            animated: false,
                        },
                        ..Default::default()
                    },
                    aether_models::Reaction {
                        count: 1,
                        me: true,
                        emoji: aether_models::ReactionEmoji {
                            id: None,
                            name: Some("🔥".into()),
                            animated: false,
                        },
                        ..Default::default()
                    },
                ];
            }
            if m.content.contains("exponentially backs off") {
                m.reactions = vec![aether_models::Reaction {
                    count: 4,
                    me: false,
                    emoji: aether_models::ReactionEmoji {
                        id: None,
                        name: Some("💯".into()),
                        animated: false,
                    },
                    ..Default::default()
                }];
            }
            // Reactions on a visible recent message so demo mode exercises
            // the reaction pill row (mine vs. others, mixed emoji).
            if m.content.starts_with("nice, :thumbsup: from me") {
                use aether_models::{Reaction, ReactionEmoji};
                let emoji = |name: &str, id: Option<u64>| ReactionEmoji {
                    id,
                    name: Some(name.into()),
                    animated: false,
                };
                m.reactions = vec![
                    Reaction { count: 4, me: true, emoji: emoji("👍", None), ..Default::default() },
                    Reaction { count: 2, me: false, emoji: emoji("😂", None), ..Default::default() },
                    Reaction { count: 1, me: false, emoji: emoji("🎉", None), ..Default::default() },
                    Reaction { count: 3, me: false, emoji: emoji("shipit", Some(950_000_000_000_000_777)), ..Default::default() },
                ];
            }
        }
    }

    // unread badges
    store.unread_channels.insert(MEMES);
    store.unread_channels.insert(920_000_000_000_000_002);
    store.mention_counts.insert(GENERAL, 1);

    // Swap placeholder timestamps for live ones so `<t:…>` renders sensibly
    // whenever the demo is seeded.
    let demo_stamp = (Utc::now() - chrono::Duration::days(3)).timestamp();
    let call_stamp = (Utc::now() + chrono::Duration::days(2)).timestamp();
    for list in store.messages.values_mut() {
        for m in list.iter_mut() {
            m.content = m
                .content
                .replace("<t:DEVDEMO:R>", &format!("<t:{demo_stamp}:R>"))
                .replace("<t:DEVCALL:F>", &format!("<t:{call_stamp}:F>"))
                .replace("<t:DEVCALL:R>", &format!("<t:{call_stamp}:R>"));
        }
    }

    store.selected_guild = Some(GUILD_HQ);
    store.selected_channel = Some(GENERAL);
}

/// Offline GIF picker items for demo mode. Each item uses a bundled animated
/// sticker (`bundle://stickers/…`) as its `gif_src` so previews animate
/// without network access; the `url` keeps the Klipy page shape (and is what
/// gets sent as the message content, like the official client).
pub fn demo_gifs() -> Vec<aether_net::events::GifItem> {
    let picks: [(usize, usize, &str); 8] = [
        (0, 0, "Mallow Happy"),
        (0, 4, "Mallow Laugh"),
        (0, 1, "Mallow Sad"),
        (0, 2, "Mallow Wink"),
        (1, 0, "Wumpus Smile"),
        (1, 1, "Wumpus Love"),
        (2, 0, "Doggo Heya"),
        (2, 2, "Rocket Launch"),
    ];
    let packs = crate::assets::sticker_packs();
    let mut out = Vec::new();
    for (i, (pack_i, sticker_i, title)) in picks.iter().enumerate() {
        let Some(st) = packs
            .get(*pack_i)
            .and_then(|p| p.stickers.get(*sticker_i))
        else {
            continue;
        };
        let slug = title.to_ascii_lowercase().replace(' ', "-");
        let src = crate::assets::sticker_url(&st.id);
        out.push(aether_net::events::GifItem {
            id: format!("demo-{i}"),
            url: format!("https://klipy.com/gifs/{slug}"),
            gif_src: src.clone(),
            src,
            width: 200,
            height: 200,
            title: (*title).to_string(),
        });
    }
    out
}

/// Background stream of fake gateway activity for demo mode.
pub struct Ticker {
    pub rx: flume::Receiver<UiEvent>,
}

impl Ticker {
    pub fn spawn() -> Self {
        let (tx, rx) = flume::unbounded();
        std::thread::Builder::new()
            .name("aether-demo".into())
            .spawn(move || {
                let chatters: [(u64, &str); 6] = [
                    (800_000_000_000_000_101, "Nyx"),
                    (800_000_000_000_000_102, "Kira"),
                    (800_000_000_000_000_103, "Mika"),
                    (800_000_000_000_000_104, "Rex"),
                    (800_000_000_000_000_105, "Sol"),
                    (800_000_000_000_000_106, "Jade"),
                ];
                let lines = [
                    "this layout really does look pixel-perfect",
                    "egui LayoutJobs are surprisingly fast",
                    "brb making coffee ☕",
                    "who else is running the demo build?",
                    "the pill indicator animation is so smooth",
                    "ok the code block rendering sold me",
                    "wild that this is all immediate mode",
                ];
                let mut i: u64 = 0;
                loop {
                    let jitter = (std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .subsec_nanos() as u64)
                        % 5;
                    std::thread::sleep(std::time::Duration::from_secs(6 + jitter));
                    i += 1;
                    let (uid, name) = chatters[(i as usize) % chatters.len()];
                    if i % 2 == 1 {
                        if tx.send(UiEvent::Typing { channel_id: GENERAL, user_id: uid, name: Some(name.into()) }).is_err() {
                            return;
                        }
                        std::thread::sleep(std::time::Duration::from_secs(3));
                    }
                    let msg = Message {
                        id: 970_000_000_000_000_000 + i,
                        channel_id: GENERAL,
                        author: User {
                            id: uid,
                            username: name.to_lowercase(),
                            global_name: Some(name.into()),
                            ..Default::default()
                        },
                        content: lines[(i as usize) % lines.len()].to_string(),
                        timestamp: Utc::now(),
                        ..Default::default()
                    };
                    if tx.send(UiEvent::MessageCreated(msg)).is_err() {
                        return;
                    }
                    if i == 3 {
                        let _ = tx.send(UiEvent::Toast {
                            kind: ToastKind::Info,
                            text: "Demo mode: everything here is mock data".into(),
                        });
                    }
                }
            })
            .expect("failed to spawn demo ticker");
        Self { rx }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    #[test]
    fn call_message_finishes_with_duration() {
        let mut store = Store::default();
        store.demo = true;
        let author = User {
            id: ME,
            username: "aetherian".into(),
            ..Default::default()
        };
        store.me = Some(author.clone());
        let started = Utc::now();
        let id = push_call_message(&mut store, 42, &author, started, None, None);
        let m = store.messages.get(&42).unwrap().iter().find(|m| m.id == id).unwrap();
        assert!(m.is_call());
        assert!(!m.call_ended());
        assert_eq!(m.call_duration_ms(), None);

        finish_open_call_message(&mut store, 42, 3250);
        let m = store.messages.get(&42).unwrap().iter().find(|m| m.id == id).unwrap();
        assert!(m.call_ended());
        assert_eq!(m.call_duration_ms(), Some(3250));
        let call = m.call.as_ref().unwrap();
        assert!(call.participants.contains(&ME));
    }
}
