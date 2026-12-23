# Aether

A native desktop chat client written in Rust that replicates the layout, dark
theme and interaction patterns of the official Discord desktop client.

> **Disclaimer.** Aether is an unofficial third-party client. Using Discord
> through a non-official client may violate Discord's Terms of Service and can
> put your account at risk. It ships with no credentials and talks only to
> official Discord domains. The visual shell can be explored fully offline
> with built-in demo data (`Just exploring? Open the UI with demo data` on the
> login screen) - no account required.

## Install (Windows 10/11, 64-bit)

1. Download the latest **`Aether-Setup-<version>.exe`** from
   [Releases](https://github.com/ssnnssnnssnnssnnssnn-lab/Aether/releases).
2. Run the installer. It installs for the current user by default (no admin
   rights required), creates Start Menu and optional Desktop shortcuts, and
   registers an uninstaller in **Settings -> Apps**.
3. Launch **Aether** from the Start Menu or the installer's final page.
   The Microsoft Edge WebView2 Runtime is required only for the embedded
   browser sign-in window (it is preinstalled on Windows 11 and most Windows 10
   systems).

The installed files are `aether.exe`, `WebView2Loader.dll`, `aether.ico` and
`README.md` under `%LOCALAPPDATA%\Programs\Aether` (or `Program Files\Aether`
when installed for all users).

### Build the installer from source

Requirements: Rust (stable, MSVC toolchain) and
[Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
winget install --id JRSoftware.InnoSetup -e
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
```

The script runs `cargo build --release --locked`, compiles
`installer\aether.iss` and writes `dist\Aether-Setup-<version>.exe` plus
`dist\SHA256SUMS-<version>.txt`. Pushing a `v*` tag runs
`.github/workflows/release.yml`, which builds the same installer on a Windows
runner and attaches it to a GitHub Release.

## Feature map

**Layout** (pixel-accurate Discord dark theme, official palette)

| Region | Size | Notes |
| --- | --- | --- |
| Title bar | 32px | Frameless custom title bar like Discord's: back / forward history arrows, centered guild (or "Direct Messages") icon + title, Inbox & Help, and Windows min/max/close controls; drag to move, double-click to maximize, edge/corner drag to resize |
| Guild rail | 72px | `#1e1f22`; Discord (Home/DM) button, **Read All** (when anything is unread), divider, **scrollable server list** (thin floating scrollbar, wheel/drag — Home and the DM option scroll with it), Add a Server / Explore at the end of the list, 48px rounded-square icons, white pill indicators, unread dots, mention badges |
| Channel / DM sidebar | 240px | `#2b2d31`; 48px header (server name or "Find or start a conversation" search), collapsible categories with their channels in position order (unread/mentioned rows read bright), Friends / Nitro / Shop, "Direct Messages" header with create-group button, two-line DM rows (name + activity or custom status, "N Members" for group DMs) with status-ringed avatars; the bottom account panel is the official floating panels card spanning the guild rail + sidebar (see below) |
| Chat area | fluid | `#313338`; 48px header - guild: `# name | topic` + threads/bell/pin/members/inbox/help; DM: recipient avatar, name + activity and call/video/pin/add-friend/profile buttons; **working channel search** that filters the message feed; virtualized message feed matching the official client's cozy geometry (`dbdee1` 16px body on a 22px line-height, 80px content column, 40px avatar inset 20px/2px, role-colored 16px usernames over the first message of each group, white usernames in DMs, 12px header timestamps, official 2px wrapper padding + 17px `groupStart` margin (= 19px between message groups, 2px inside a group), date dividers only when the local day changes, **reply references**, **reaction pills** - click to toggle, wrap across lines, hover tooltip + trailing "Add Reaction" button, custom emoji CDN sprites with `:name:` fallback, **hover toolbar** with react / reply / thread / permission-aware delete + red delete hover), typing row, rounded `#383a40` composer (border-radius 8px) with attach / sticker / GIF / emoji buttons and a **reply bar**; **full default emoji & sticker pickers** (click-away only outside the popout; blank clicks inside keep it open); Pinned Messages side panel backed by `/channels/{id}/pins` |
| Home / Friends | fluid | Official Friends page: **Online / All / Pending / Blocked / Add Friend** tabs; friend rows with avatars, status and activity/custom status; incoming requests with Accept / Ignore, outgoing with Cancel, blocked with Unblock; Add Friend by username; clicking a friend opens (or creates) the DM |
| Member list | 240px (toggleable) | `#2b2d31`; Discord-style role-hoisted sections: online members grouped under their highest hoisted role (highest position first), then `ONLINE`, then `OFFLINE`, with counts; status badges, role-colored names, activities under names |
| DM profile panel | 300px (toggleable) | Right-side recipient profile in DMs: accent banner, avatar + status, name, username, activity, bio (when set), account age decoded from the snowflake; no server-only sections |

Extras: **User Settings layer rebuilt to the official client's layout** (web
build 698700, reverse-engineered with REA): full-screen layer below the title
bar with a 240px sidebar (`#323339`, 1px border, icon + 16px label rows,
8px radius, 8px/16% active and 8% hover fills, border-separated sections,
destructive Log Out, version/legal footer) and a `#36373e` content column with
a 48px breadcrumb header, X close button, and a scrollable 696px panel
(heading-xl category titles, subtle subtitles, 40px dividers, 48px setting
rows, trailing 48×24 design-system switches with check/cross thumbs, sliders,
secondary and destructive buttons, keycaps). Working tab pages: My Account
(profile card), Profiles with editable bio, Privacy & Safety, Connections,
Appearance toggles, Voice & Video sliders & mute/deafen, Notifications,
Keybinds; **Add a Server** modal that joins via
invite link/code (`POST /invites/{code}`), profile popout cards and the DM
profile panel backed by **`GET /users/{id}/profile`** — real bio, pronouns,
banner image / accent color, mutual friends & servers (with names), connected
accounts, Nitro since, server join date in guilds or Discord account creation
date in DMs, and server roles in guild popouts only; **rich presence** parsed
from gateway activities (Playing, Streaming, Listening to Spotify with track /
artists / album art / progress, Watching, Competing, plus custom status with
emoji) shown in the sidebar, member list, user area, headers and as activity
cards on profiles; full official default emoji picker, sticker picker and **Klipy GIF picker**, toast stack, hover animations everywhere.

**Keyboard shortcuts:** `Enter` send, `Shift+Enter` newline, `Ctrl+K` quick
switcher (jump to any channel / DM / server), `Ctrl+,` toggle settings,
`Ctrl+F` focus channel search, `Esc` close popover/quick switcher/search/settings,
`Alt+←` / `Alt+→` (or the title-bar arrows) navigate back/forward.

**Ported from the official client (messaging & social):**
- **Reactions**: parsed from messages and kept live by gateway
  `MESSAGE_REACTION_ADD` / `REMOVE` / `REMOVE_EMOJI` / `REMOVE_ALL`; clicking a
  pill toggles your reaction through `PUT`/`DELETE
  /channels/{c}/messages/{m}/reactions/{emoji}/@me` (unicode and `name:id`
  custom emojis); the message hover toolbar's react button and the trailing
  "Add Reaction" button in the reaction row open the emoji picker in reaction
  mode. Pills use Discord's styling (`#2b2d31`, hover `#35373c`, your own
  reaction = blurple tint + 1px blurple border, mention-tinted count), draw the
  official bundled sprite for unicode emoji or the CDN image for custom guild
  emoji (falling back to a clipped `:name:` label), wrap onto extra lines
  instead of dropping reactions, and explain themselves on hover. Unicode
  reactions match across variation selectors (`❤` == `❤️`), custom emoji keys
  (`name:id` / bare id) are parsed properly in demo mode, and failed image
  fetches are cached for a cooldown so a missing CDN emoji/avatar is not
  re-requested every frame.
- **Message headers & date dividers**: the author avatar, role-colored name,
  APP tag and timestamp are painted inside the feed clip rect (they were
  previously drawn at raw gutter coordinates and clipped away, which made
  every message look like it had no author header). Names/timestamps appear
  only above the first message of each 7-minute same-author group, inside
  reply references, and date dividers appear only when the local day changes
  ("Today at…" / "Yesterday at…" / full date timestamps in the header).
- **Message spacing & DM username colour (official client geometry)**: matched
  to the official web client's cozy message CSS/JS (build 698700) —
  `--custom-message-spacing-vertical-container-cozy: 0.125rem` (2px wrapper
  padding top/bottom), `.groupStart { margin-top: var(--custom-group-spacing-start) }`
  where the default spacing 16 maps to `1.0625rem` (17px), giving a 19px gap
  between message groups and 2px between grouped lines; header line-height
  `1.375rem` (22px), username `1rem`/16px medium in `--text-strong`, timestamp
  `0.75rem`/12px muted, body `1rem`/16px at 22px line-height, content column
  `40px avatar + 2 × 20px margin = 80px` with a 20px right margin, avatar 2px
  below the header line top, reply line 18px + 4px gap. Row heights are pinned
  to the exact visual bottom of the content/reaction row so gaps stay uniform.
  All DM/group-DM message usernames (and guild users without a role colour)
  are plain bright white `#f2f3f5`; only guild role colours tint names.
- **Floating account / user panel — official layout & behaviour**: the
  bottom-left panel is now the official client's floating rounded panels card
  (`views/user_panel.rs`, matched against web build 698700 CSS modules
  `795186` / `358285` / `487719` and JS modules `688021` / `47167`):
  - **Placement**: spans the bottom of the guild rail + channel sidebar
    (8px inset from the left/bottom, 8px radius, 1px subtle border,
    `#36373e` base-low fill, 56px container + 2px border); sidebar and rail
    scrolling stop above the card instead of drawing under it.
  - **Account row**: 42px-high, 4px-radius hover row inset 8px from the card
    edge, containing the 32px avatar (status indicator; invisible shows the
    offline ring), 16px/medium white display name (`--text-strong`) and
    12px/medium `#c5c6ca` subtext (`--text-subtle`) showing your custom
    status/activity or, when none, the humanized status (Online / Idle / Do
    Not Disturb / Invisible). Hovering shows the row tint (`#36373e` + 16%
    `#97979f`) and the user tag tooltip; clicking anywhere on the row opens
    the **account popout** anchored 14px above it.
  - **Account popout**: own profile card (banner, avatar, name, username,
    pronouns, status headline, activity/bio/member-since blocks) plus the
    official action overlay: 32px menu rows inset 24px with 16px icons,
    hover fill `#97979f` @ 12%, and 1px separators — **Edit Profile** (opens
    Settings → My Account) and **Set Status** (leading status glyph +
    chevron) opening the official **300px status submenu** (32px simple rows,
    50px DND/Invisible rows with 12px descriptions, 12px status icons,
    8px-radius hover rows); picking a status updates local state and sends
    gateway op 3. Click-away closes only when clicking outside the card and
    its submenu.
  - **Audio / settings buttons**: 32px-tall controls — microphone split button
    (32px main + 1px gap + 16px chevron, 8px outer corner radius), headphones
    split button (same), and a 32px gear, with 8px gaps. Inactive icons use
    `#c5c6ca`; hovering a split group gives both halves the 8% mod fill and
    the hovered half the 16% secondary hover fill; the hovered icon turns
    white. Muted/deafened groups get the official **red glow** (12% red fill,
    24% on hover) with red slash icons (`#da3e44`, RED_NEW_46).
  - **Audio button behaviour**: clicking the mic toggles mute (unmuting while
    deafened also undeafens); clicking headphones toggles deafen (deafening
    mutes, undeafening restores the mic); the chevrons (or right-clicking a
    main button) open an input/output device menu anchored 4px above the
    group with the chevron flipped up, a `Default` device row and `Voice
    Settings` (opens Settings → Voice & Video); the gear opens User Settings
    → My Account. Hover tooltips: Mute/Unmute, Deafen/Undeafen, Input Device,
    Output Device, User Settings.
- **Group DMs (official client behaviour)**: detection via `channel.type == 3`
  (plus a multi-recipient fallback) and `is_group_dm()` everywhere — sidebar,
  chat header, quick switcher and the right-hand group profile panel:
  - **Name**: the custom `channel.name` when non-empty, otherwise the
    recipients' display names (`nickname ?? global name/username`) joined with
    `", "` — the official `getChannelName` logic (no room-name fallback unless
    there are no recipients).
  - **Icon / PFPs**: with ≥2 recipients and no custom icon, the official
    diagonal facepile (`ChannelAvatar` → `Facepile` → `DiagonalFacepile`): the
    back recipient's circular PFP at diameter `size / 1.5` in the top-left and
    the front recipient's PFP at `floor(size / 1.5)` in the bottom-right
    (`size/3 + front/2`), with a `3px + front/2` panel-coloured halo cut out
    around the front PFP. With a custom icon it loads
    `https://cdn.discordapp.com/channel-icons/{id}/{icon}.png`; otherwise it
    uses the official client's 8 bundled default group DM tiles (the colored
    two-person glyph PNGs from `/assets`), selected by
    `extractTimestamp(channel.id) % 8` (Discord epoch snowflake timestamp).
    All PFPs (recipients in the facepile and every member in the group profile
    panel) are loaded from the avatar CDN with colored-initial fallbacks.
  - **Member count**: `recipients.length + 1` (you) — e.g. "4 Members" — shown
    under the name in the sidebar, chat header and group profile panel, whose
    member list includes every recipient plus "You" with PFP, presence dot and
    activity/status line (click a member to open their profile popout).
  - **Live updates**: gateway `CHANNEL_CREATE` / `CHANNEL_UPDATE` /
    `CHANNEL_DELETE` for private channels and `CHANNEL_RECIPIENT_ADD` /
    `CHANNEL_RECIPIENT_REMOVE` update the DM/group list (including custom name,
    icon and recipient PFPs); READY resolves `recipient_ids` and strips
    ourselves from `recipients`. Demo mode seeds both an unnamed group DM
    (`group`) and a custom-named one (`groupnamed`).
- **Replies**: `message_reference` + `referenced_message`; reply preview above
  the message, composer reply bar with cancel, sends `message_reference` on
  `POST /channels/{id}/messages`; `MESSAGE_DELETE_BULK` handled too.
- **Delete messages**: the hover toolbar shows a trash button (red hover
  treatment) for your own messages anywhere, and for other members' messages
  when you have `MANAGE_MESSAGES`, `Administrator`, or are the guild owner
  (guild role permissions + `@everyone`/role/member channel overwrites, with
  threads inheriting their parent channel's overwrites). Clicking it opens
  Discord's **Delete Message** confirmation modal (dimmed backdrop, message
  preview, Cancel / red Delete, `Esc` cancels, `Enter` confirms, X / backdrop
  click cancels). Confirming sends `DELETE /channels/{c}/messages/{m}`; the
  message disappears from the feed, pins, mentions inbox and any pending reply
  draft once the REST call succeeds (or the gateway `MESSAGE_DELETE` echo
  arrives) — a rejected delete leaves the feed intact and surfaces a toast.
  `MESSAGE_DELETE_BULK` cleans all the same per-message state.
- **Friends / relationships**: `READY.relationships` + gateway
  `RELATIONSHIP_ADD` / `UPDATE` / `REMOVE`; `GET/POST /users/@me/relationships`,
  `PUT /users/@me/relationships/{id}` (accept), `DELETE` (ignore / cancel /
  unfriend / unblock); `POST /users/@me/channels` opens or creates a DM when
  clicking a friend.
- **Direct Messages**: the DM list is ordered by most recent conversation
  (channel `last_message_id`, updated live by every incoming/sent message;
  newest cached message and channel creation time as fallbacks), so an active
  DM jumps to the top immediately — like Discord. Ties/empty DMs keep a stable
  creation-time order.
- **Quick switcher** (`Ctrl+K`): fuzzy filter across current-guild channels,
  other servers' channels, DMs and servers with keyboard navigation.
- **Mentions**: typing `@` in the composer opens a member autocomplete
  (matching display name/nick/username; online members first, max 8) and `#`
  opens a channel autocomplete. **Suggestions are strictly scoped to the
  current server or conversation**: a server channel/thread lists only members
  of that server, a DM or group DM lists only its recipients — never friends
  from other servers or members of other guilds — and the same audience is
  used when converting picked names into pings. `↑/↓`
  navigate, `Enter`/`Tab` insert, `Esc` dismisses, click selects; the readable
  `@Display Name` / `#channel` token is converted to `<@id>` / `<#id>` on send
  so it pings and renders as a mention pill. Messages that mention you
  (`mentions`, `@everyone`/`@here`, `<@id>`) get Discord's yellow tint + amber
  left bar, pings increment the channel badge (unread DMs count too), and the
  **Inbox** button opens a Mentions panel (newest first, click jumps to the
  channel). `<@id>` resolves for DM recipients / friends, not just members.
- **Threads**: active threads from READY/GUILD_CREATE (`guild.threads`) plus
  gateway `THREAD_CREATE` / `THREAD_UPDATE` / `THREAD_DELETE` /
  `THREAD_LIST_SYNC` / `THREAD_MEMBERS_UPDATE`. Active threads nest under
  their parent channel in the sidebar (thread icon, unread pill, mention
  badge, parent stays highlighted). The header **Threads** button opens a
  panel with Active + Archived threads (`GET /channels/{id}/threads/archived/public`)
  and a New Thread action. Messages from other users get a **Create Thread**
  button in the hover toolbar (prefills the thread name from the message and
  posts `POST /channels/{id}/messages/{mid}/threads`; standalone threads use
  `POST /channels/{id}/threads`, type 11). Opening a thread joins it
  (`PUT /channels/{tid}/thread-members/@me`); the header shows
  `# parent › thread | N messages`; you can chat, reply and react inside the
  thread; thread-starter messages show Discord's "thread · N replies" card
  linked to the thread.
- **Default emoji — complete official set, bundled**: all **1,940 base
  emojis** (8 categories: people 513, nature 218, food 130, activity 123,
  travel 131, objects 227, symbols 328, flags 270) with their **2,361
  shortcodes/aliases**, extracted from Discord's own web client
  (`vnd-emoji` module, build 698700) and rasterized to 72×72 transparent PNGs
  (the 4 glyphs missing from Discord's asset map — 🤧, 🇭🇰, 🇺🇸, 🧚🏽 — are filled
  from Twemoji 17.0.3). Every sprite is embedded in the binary via
  `build.rs`/`include_bytes!` and decoded in memory (`bundle://emoji/…`).
  - **Emoji picker** (composer smiley or hover-toolbar react): 424×460 popout
    titled "Find the perfect emoji" with live search across names and
    shortcodes, 8 category tabs (each tab's glyph is that category's first
    emoji sprite), and a 10-column scrolling grid with shortcode tooltips.
    Picking inserts the unicode emoji into the draft (or toggles the reaction
    in reaction mode).
  - **Inline rendering**: `:shortcode:` and raw unicode in message text render
    as the official color PNG sprites at a uniform 22px slot (skin-tone, flag,
    ZWJ and keycap sequences included); code spans and hidden spoilers stay
    plain. Reaction pills also draw the official sprite.
- **Default stickers — all 14 official packs, 361 animated stickers, bundled**:
  fetched from Discord's public `GET /api/v10/sticker-packs` catalog and built
  from the original animated sources, then embedded as 160×160 **animated
  WebP** (with per-frame delays and full alpha) via `bundle://stickers/{id}.webp`
  (~49 MB total):
  - 136 APNG (`format_type 2`) stickers come from the media CDN's passthrough
    APNG (`/stickers/{id}.png?size=160`): decoded frame-by-frame, 2× box-
    downsampled 320→160, and re-encoded with their native frame delays (a
    zero-delay frame uses Blink's 100 ms default, e.g. Cursed's 50-frame 5 s
    loop).
  - 225 Lottie (`format_type 3`) stickers are rendered from Discord's own
    sticker JSON (`discord.com/stickers/{id}.json`) with **lottie-web** (the
    same engine the official web client uses) in headless Chrome, frame by
    frame at 24 fps into 160×160 RGBA frames with delays spread evenly over
    each animation's real duration (e.g. Mallow Happy: 60 fps / 120 frames →
    48 frames / 2000 ms), then encoded with libwebp.
  - **Playback** (`aether-cache::decode_animation` + `textures.rs`): frames and
    delays are decoded off the UI thread; each sticker has one GPU texture
    whose pixels are swapped to the frame matching the elapsed time, and a
    repaint is scheduled at ≤16 ms so loops play smoothly like the official
    client. Animated entries that haven't been painted for 20 s (e.g. a closed
    picker) are evicted to release decoded frames.
  - **Sticker picker** (composer sticker button): 424×460 popout listing the
    active pack name, 14 pack tabs (each showing the pack's first sticker),
    pack description, and a 4-column grid of 86px animated sticker previews
    with name/description tooltips. Only cells inside the visible scroll
    viewport decode/play, so a pack doesn't load every animation at once.
    Clicking sends `POST /channels/{id}/messages` with `sticker_ids` (nonce,
    no content).
  - **Message rendering**: `Message.sticker_items` play animated at 160×160
    under the message content (hover tooltip with sticker name). Custom guild
    stickers (`format_type` 0/1/2) load from the media CDN
    (`/stickers/{id}.png?size=160`) and animate too when the CDN returns an
    APNG (decoded with frame delays preserved, downscaled to 160 px); custom
    Lottie stickers outside the bundled packs fall back to a text label.

- **GIF picker — official Klipy integration plus inline animation**:
  - **Picker** (composer GIF button, or clicking it again to close): 424×460
    popout with a `Search GIFs` field (clear button) and a two-column masonry
    of aspect-correct animated tiles (12px gutter, rounded 8px corners, hover
    ring + title tooltip, "Powered by Klipy" footer), plus loading,
    "Couldn't load GIFs" + Try Again, and empty states.
  - **Live API** (same routes, headers and query as the official web client's
    GIF store): `GET /gifs/trending-gifs?media_format=webm&locale=en-US&limit=50`,
    debounced `GET /gifs/search?q=…&media_format=webm&locale=en-US&limit=50`
    (300 ms), and fire-and-forget `POST /gifs/select {id, q}` on pick. Every
    returned `{id, url, title, src, gif_src, width, height}` is parsed; `src`
    is the `.webm` video and `gif_src` the animated `.webp` used for tiles.
  - **Sending**: clicking a tile sends the GIF's Klipy page `url` as the
    message content (with reply reference if one is active) exactly like the
    official client — Discord unfurls it — while Aether remembers
    `url → {gif_src, width, height}` locally so your own message animates
    inline immediately.
  - **Inline rendering**: standalone GIF page URLs remembered locally, direct
    `.gif`/`.webp` links, and unfurled GIF embed images render as animated
    media (max 400px wide / 360px tall, 8px radius, raw URL hidden behind the
    media) using the shared `TextureStore` frame-swapping player. The cache
    gained real **GIF decoding** (`GIF87a`/`GIF89a` via `image`'s
    `GifDecoder`, delays from the Graphic Control Extension) alongside
    animated WebP/APNG at a 320px cap for chat media.
  - **Demo mode** ships eight offline GIF fixtures (bundled animated WebPs)
    so the picker, search, and an inline GIF message in #general can be
    reviewed without network.

**Markdown engine** (Discord flavour): `**bold**`, `*italic*`, `__underline__`,
`~~strike~~`, `` `inline code` ``, fenced code blocks, `> quotes`, `#` headings,
`-`/`1.` lists, auto-links and `<url>`, `<@user>` / `<#channel>` mentions,
`@everyone/@here`, `:emoji:` (resolved against the full bundled default
manifest, 2,361 shortcodes — unknown names stay literal), `||spoilers||` (click
to reveal), and `<t:UNIX:F>` timestamps (styles `t/T/d/D/f/F/R`).

**Authentication**
- Email/phone + password, with the 2FA/TOTP step (`/auth/mfa/totp`).
- QR / remote-auth login: full `remote-auth-gateway` handshake (P-256 ECDH keypair,
  HKDF + AES-256-GCM token unwrap) rendered as a live QR.
- Passkey (WebAuthn) — **native Windows Hello, straight from the button**: the
  click runs Discord's own passkey flow with no browser in the loop
  (endpoints and payloads taken from Discord's live web bundle, verified
  against the live API):
  1. `POST /api/v10/auth/passwordless/start` → `{ challenge, ticket }`
     (the challenge comes back with an empty `allowCredentials`, so the OS
     shows the discoverable-credential picker)
  2. platform assertion: `webauthn-authenticator-rs` (`win10` backend) wraps
     the OS `WebAuthNAuthenticatorGetAssertion` API — Windows Hello prompts
  3. `POST /api/v10/auth/conditional/finish` with `{ credential, ticket }` →
     the session token, stored in the OS keyring
  If the prompt is dismissed or no passkey exists, a friendly toast explains
  what happened. (`aether-auth/src/passkey.rs`.) While any sign-in is in flight
  the UI polls its event queue every 50 ms, so a completed Windows Hello / 2FA
  step signs in immediately instead of waiting for the next input event.
- "Sign in with Discord's page" — RustCord's in-app login system as a second
  path: Discord's real login page embedded as a **child of Aether's window**
  (`wry` `build_as_child`), every page API request relayed through the client
  itself (`page_request` mirrors RustCord's: one connection, one identity;
  the token is read on the Rust side and never handed to the page), with
  WebAuthn conditional mediation disabled so passkeys work in embedded
  WebView2. CAPTCHA, OAuth2 and 2FA all work there.

The sign-in window runs as a **child process** (`aether --web-login`), not an
in-app thread — a second tao/winit event loop inside the eframe process
crashes the app on open. The child reports progress on stdout
(`token:` / `note:` / `diag:` / `hb`), the token is polled from the Rust side
via `evaluate_script_with_callback` (injected pollers don't survive Discord's
SPA navigations), and a `SYNCHRONIZE` handle watchdog plus heartbeat
broken-pipe detection make the window close when the main app exits. Release
builds are GUI-subsystem (no console); panics are appended to
`%TEMP%\aether-crash.log`.
- Session tokens are stored in the **OS keyring** (Windows Credential Manager)
  via the `keyring` crate; sessions auto-restore on startup. If Discord rejects
  the stored token (gateway close 4004), the token is cleared and the login
  screen is shown again.

**Server loading (user-token safe).** REST requests carry the official web
client's headers on API v10, so message history isn't refused with
`50001 Missing Access`. Guild members never come from the bot-only REST member
endpoint: `GUILD_CREATE`'s embedded members/presences are kept, and opening a
guild asks the gateway (`op 8 Request Guild Members`, `presences: true`) for
the full list, merging `GUILD_MEMBERS_CHUNK` replies by user id. When a channel
still refuses access, Aether skips to the next readable channel (like the
official client) and otherwise shows an inline "You do not have permission to
view this channel." notice instead of an error toast.

**Both READY shapes (modern web gateway).** With the web `capabilities` in
IDENTIFY, Discord sends the modern split web READY: guild identity (name, icon,
description) lives inside `guild.properties`, DMs only carry `recipient_ids`
resolved through the top-level `users` array, relationships reference users by
id, and members/presences arrive separately in `READY_SUPPLEMENTAL`
(`merged_members` and `merged_presences{ friends, guilds }`, indexed like
`READY.guilds`). Aether parses this shape alongside the legacy one — guild
names/icons/channels/roles, DM recipients, the Friends list, members and rich
presences all populate from it. Channels the account can't view (flagged
`CHANNEL_OBFUSCATED`, name `___hidden___`) are hidden from the sidebar and
skipped when auto-picking a channel.

**Session safety / anti-abuse fingerprint.** Discord flags or revokes sessions
whose requests don't look like the official web client, or that mutate state
too fast. Everything is centralised in `aether-common/src/endpoints.rs` and
kept consistent across REST, gateway IDENTIFY and all login flows:
- **One accurate browser identity**: Chrome 159 (the browser installed on this
  machine) in `User-Agent`, `browser_version` and the `sec-ch-ua` hints, paired
  with the live Discord web build number (`698700`) — no stale Chrome 131 /
  old-build mismatch.
- **Full `X-Super-Properties`** (the official field set with
  `has_client_mods:false`, `client_app_state:"focused"`, per-launch
  `client_launch_id`, vanilla-bitmask `launch_signature`,
  `client_heartbeat_session_id`), plus persistent `X-Installation-Id`
  (`%LOCALAPPDATA%\Aether\installation_id`), real `X-Discord-Timezone`,
  `X-Discord-Locale`, `X-Debug-Options` and `Priority`. The same launch
  identity is reused for the whole process on REST and gateway.
- **Full gateway IDENTIFY**: the same rich properties + `installation_id`, web
  `capabilities` (`1767421`), `client_state`, `compress:false` and a proper
  presence object — instead of the old bare-bones 3-field identify.
- **`X-Context-Properties`** (`{"location":"Add Friend" | "Friends" | "Join Guild"}`)
  on friend-request, accept/remove and invite-join calls, `Origin` on all
  mutations and `Referer` on login endpoints, matching the official client.
- **Client-side cooldowns & rate limits**: friend requests are limited to one
  per 15 s, server joins to one per 10 s (Discord explicitly warns rapid friend
  requests / joins get accounts flagged); REST waits out a single HTTP 429
  `Retry-After` instead of surfacing an error to retry manually.
- **Clean revocation handling**: gateway close 4004 or a REST `401 Unauthorized`
  clears the dead token and returns to the sign-in screen instead of looping on
  a revoked session.

**Profiles & rich presence.** Opening a DM, profile popout or the DM profile
panel fetches `/users/{id}/profile` (cached per session; `AETHER_DEBUG_OPEN_DM=<n>`
opens the Nth DM on READY for live inspection). Gateway presences are parsed
into structured activities (type, name, details, state, assets, timestamps,
emoji) plus custom status; artwork resolves from Spotify CDN
(`spotify:<id>`), Discord app assets and `mp:external/…` media-proxy URLs
through the normal texture cache. Unit tests cover the activity parser
(Spotify, custom status) as well as channel/role grouping.

**Presence statuses — online / idle / Do Not Disturb / offline (and streaming
/ invisible).** Recovered from the official client rather than guessed. The
status UI lives in the Electron renderer's web bundle (Chrome simple-cache
entry `f_001536`, build 698700): module `935154` is the `StatusIcon` component,
`778712` the avatar size table, and the `<mask id="svg-mask-status-*">` inline
SVG sprite supplies the glyph outlines. The desktop shell (`core.asar`,
`_app.asar`, native helpers) only tracks OS idle time for auto-idle — it has
no presence-status rendering. Aether now mirrors the official implementation:
- **Exact mask shapes** (`textures::status_glyph`, from the sprite's
  `viewBox="0 0 1 1"` definitions): online = solid circle; idle = circle minus
  a cut-out circle at `(0.25, 0.25)` r `0.375` (crescent with the bite at the
  top-left); DND = circle minus a `0.75 × 0.25` rounded bar at `y = 0.375`;
  offline / invisible = ring (circle minus centre circle r `0.25`); streaming =
  circle minus the play triangle `(.35,.25) (.783,.5) (.35,.75)`.
- **Exact colours** (dark theme, `StatusIcon` raw palette tokens):
  online `#45a366` (`GREEN_NEW_38`), idle `#ffc04e` (`YELLOW_NEW_30`),
  DND `#da3e44` (`RED_NEW_46`), offline/invisible `#84858d` (`NEUTRAL_34`),
  streaming `#9147ff` (`PLATFORM_TWITCH`).
- **Exact avatar geometry** (`textures::avatar_status_spec`, official
  `{size, status, stroke, offset}` table): 24 px → 8/3/0, 32 px → 10/3/0,
  40 px → 12/4/0, 56 px → 14/4/2, 80 px → 16/6/4, 96 px → 20/8/6,
  120 px → 24/8/8, 152 px → 30/10/10. The status sits in the bottom-right
  corner; a circular notch of `status + 2·stroke` px is cut out of the avatar
  so the panel background shows as a ring around the glyph.
- **Streaming detection**: online + an activity of type 1 (`Store::indicator_of`).
- **Offline member rows**: dimmed to 30% opacity, restored to 100% on hover
  (official `.offline{opacity:.3}` / `.offline:hover{opacity:1}`).
- **Account status menu** (click your name/status block in the user panel):
  Online / Idle / Do Not Disturb / Invisible with the official glyphs, labels
  and DND / Invisible descriptions; selecting one sends gateway **op 3**
  (`{since: 0, activities: [custom status, …], status, afk: false}`), keeping
  any custom status, and updates your own indicator immediately (Invisible
  shows the grey offline ring to you, offline to everyone else). Muting or
  deafening no longer fakes a DND status — the official client never changes
  presence for that.

## Architecture

Cargo workspace, clean module separation:

```
crates/
  aether/           binary: wires Net + App into eframe
  aether-ui/        egui front-end
    app.rs          root App, event pump, panel layout, screenshot debug hook
    store.rs        UI state + query helpers (channel trees, sections…)
    theme.rs        Discord palette + painting helpers
    icons.rs        hand-drawn vector UI icons
    assets.rs       bundled default emoji/sticker registry, shortcode & sticker lookups
    assets/         emoji.json + 1,940 PNG sprites, stickers.json + 361 animated WebP sprites (build.rs embeds them)
    textures.rs     texture store: async image/bundle decode → egui textures, animation frame playback
    markdown.rs     Discord markdown parser + LayoutJob renderer (inline emoji sprites)
    demo.rs         mock seed data + fake gateway ticker
    views/          login, title bar (navigation + window controls), guild rail,
                    channel/DM list, chat (Enter sends, Shift+Enter newline,
                    search filter, replies, reactions, hover toolbar, pins),
                    Home/Friends page, member list, DM profile panel,
                    quick switcher, settings, add-server modal, popouts,
                    shared profile blocks
  aether-net/       REST + Gateway
    rest.rs         reqwest client (official web headers): login, totp, messages, send
    gateway.rs      Gateway WebSocket: identify, heartbeat, dispatch, op 8 member chunks, backoff reconnect
    actor.rs        Command↔UiEvent router; owns gateway/QR cancel handles
  aether-auth/      keyring storage, QR remote-auth, passkey, wry WebView
  aether-cache/     moka image cache: async fetch + `spawn_blocking` decode; animated WebP/APNG frame decoding (`decode_animation`)
  aether-models/    serde data models (users, guilds, channels, messages…)
  aether-common/    shared leaf crate: endpoint constants + net↔UI message types
```

**Zero UI-thread blocking.** The net actor, the actor's per-command tasks, the
Gateway session, the image loader thread (its own current-thread runtime +
`moka` cache) and the wry webview window are all fully detached. They talk to
the UI over `flume` channels; the UI polls them at the top of every frame
(`AetherApp::poll_events`). The only sync work on the UI thread is the keyring
read at startup.

**Message virtualization.** Only the newest 160 messages of a channel are laid
out; older history is fetched with an explicit "Load earlier messages"
(paged `before=<id>` requests), which keeps layout cost bounded in huge
channels.

## Building & running

Requirements: Rust 1.95+, Windows (WebView2 runtime for the browser-login
window), Cargo.

```powershell
cargo build --release              # → target/release/aether.exe
cargo run --release                # launches the client
cargo run --release -- --demo      # boots straight into the demo UI (no account)
RUST_LOG=debug cargo run --release

# debug aids
target\release\aether.exe --web-login                                  # sign-in WebView2 window alone
$env:AETHER_DEBUG_WEBVIEW = "2";     target\release\aether.exe         # app + embedded login page in-window
$env:AETHER_DEBUG_LOGIN_PAGE = "1";  target\release\aether.exe         # same, on startup
$env:AETHER_DEBUG_PASSKEY = "1";     target\release\aether.exe         # native passkey flow once, prints outcome
$env:AETHER_DEBUG_UI = "status";     target\release\aether.exe --demo  # demo with the account status menu open
$env:AETHER_DEBUG_OPEN_THREAD = "1"; target\release\aether.exe         # open the first live thread the gateway delivers
$env:AETHER_DEBUG_OPEN_GROUP = "0";  target\release\aether.exe         # open the first live group DM after READY
```

Demo review states via `AETHER_DEBUG_UI` (comma separated): `thread` (open the
demo thread), `threads` (Threads panel), `inbox` (Mentions panel),
`autocomplete` (composer `@` popup), `newthread` / `newthread_msg` (Create
Thread modal, prefilled from a message), `chat` (open #general with message
headers/reactions), `dm` (open the first one-to-one DM), `group` (open the
unnamed demo group DM — recipient-based name, diagonal facepile, group profile
panel), `groupnamed` (open the custom-named "design crew" group DM),
`react` (open #general with the reaction-mode emoji picker
anchored near the reacted message), `reactwrap` (#general with a message that
has enough reactions to wrap the reaction row), `delete` (open #general with
the Delete Message confirmation modal over another member's message — allowed
because the demo account has the Admin role), `emoji` (emoji picker),
`emojisearch` (emoji picker searching "rocket"), `stickers` (sticker picker),
`gif` (GIF picker with trending tiles), `gifsearch` (GIF picker searching
"rocket"), `settings` / `tab=<Tab>` (settings overlay on My Account or a
named tab such as `tab=Appearance`, `tab=Voice_&_Video`, `tab=Privacy_&_Safety`),
`memes` (open #memes to view a bundled sticker message), `pins` (Pinned
Messages panel), `account` (own-account popout above the user panel),
`accountstatus` (account popout with the status submenu open), `audiomenu`
(input-device menu above the mic split button), `muted` (user panel with both
mute and deafen active / red glow — combine as `chat,muted`). `AETHER_SHOT=<path.png>` saves one
egui frame of the running app; `AETHER_SHOT_DELAY_MS=<ms>` (e.g. `1200`) holds
the capture back so animated stickers can be caught mid-playback.

`target/release/aether.exe` needs `WebView2Loader.dll` beside it; a copy from
the official Microsoft.Web.WebView2 SDK is vendored in `vendor/` and
`install-shortcut.ps1` (below) re-copies it after each fresh build.

Pinned versions (chosen deliberately): `eframe/egui 0.32.3` (glow backend),
`wry 0.58` + `tao 0.38`, `tokio 1.54`, `tokio-tungstenite 0.30`,
`reqwest 0.13`, `moka 0.12`, `image 0.25`, `keyring 4.2`
(`v1` feature), `webauthn-authenticator-rs 0.6.3` (`win10`).

### Start menu shortcut

Run this once after a fresh build (it also refreshes the WebView2 loader DLL
next to the exe):

```powershell
powershell -ExecutionPolicy Bypass -File install-shortcut.ps1
```

It creates `Aether` in the Windows Start Menu
(`%AppData%\Microsoft\Windows\Start Menu\Programs`) pointing at
`target/release/aether.exe`.

## Status & caveats

- Demo mode covers the entire visual shell and needs no account.
- The passkey endpoints (`/auth/passkey/challenge|verify`) are undocumented;
  the request/response shapes in `aether-auth/src/passkey.rs` are a best-effort
  reconstruction. If Discord changes them, the browser-login flow (which
  handles passkeys natively) remains a reliable fallback — all endpoints are
  centralized in `aether-common/src/endpoints.rs`.
- The Gateway session uses a fresh IDENTIFY on reconnect (RESUME is a TODO).