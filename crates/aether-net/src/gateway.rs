//! Discord Gateway (WebSocket) session: connect, identify, heartbeat,
//! dispatch, and auto-reconnect. All blocking work happens on the tokio
//! runtime; the UI only receives `UiEvent`s.

use aether_models::{
    Activity, ActivityAssets, ActivityEmoji, ActivityTimestamps, Channel, CustomStatus, Guild,
    Member, Message, PresenceStatus, ReactionEmoji, Relationship, User,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::connect_async;
use aether_common::endpoints;
use aether_common::events::{GatewayState, ReactionAction, UiEvent};

/// Per-connection gateway state needed to interpret READY_SUPPLEMENTAL:
/// `merged_members` and `merged_presences.guilds` are arrays aligned with
/// the guild order in READY, and users are referenced from READY's `users`
/// array (DM `recipient_ids`, `merged_members[].user_id`).
#[derive(Default)]
struct SessionState {
    guild_ids: Vec<u64>,
    users: HashMap<u64, User>,
    me_id: Option<u64>,
}

/// Public entry: runs until the cancel channel flips to `true`.
pub async fn run(
    token: String,
    ev: flume::Sender<UiEvent>,
    mut cancel: watch::Receiver<bool>,
    mut gw_cmds: mpsc::UnboundedReceiver<Value>,
) {
    let mut attempt: u32 = 0;
    loop {
        if *cancel.borrow() {
            return;
        }
        let _ = ev.send(UiEvent::Gateway(GatewayState::Connecting));
        let result = connect_session(&token, &ev, &mut cancel, &mut gw_cmds).await;
        if *cancel.borrow() {
            return;
        }
        let clean = matches!(result, Ok(()));
        if !clean {
            tracing::warn!("gateway session ended: {:?}", result.as_ref().err());
        }
        // Close code 4004 = authentication failed (invalid/expired token):
        // retrying can't help.
        if result
            .as_ref()
            .err()
            .is_some_and(|e| e.contains("4004") || e.contains("Authentication failed"))
        {
            let _ = ev.send(UiEvent::Gateway(GatewayState::Error(
                "Session expired — sign in again".into(),
            )));
            return;
        }
        let _ = ev.send(UiEvent::Gateway(GatewayState::Disconnected));
        attempt = if clean { 0 } else { attempt.saturating_add(1) };
        let delay = std::cmp::min(30, 1u64 << attempt.min(5));
        // Drop any stale outbound requests queued while disconnected; the
        // client re-requests on demand after reconnecting.
        while gw_cmds.try_recv().is_ok() {}
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(delay)) => {}
            _ = cancel.changed() => {
                if *cancel.borrow() { return; }
            }
        }
    }
}

async fn connect_session(
    token: &str,
    ev: &flume::Sender<UiEvent>,
    cancel: &mut watch::Receiver<bool>,
    gw_cmds: &mut mpsc::UnboundedReceiver<Value>,
) -> Result<(), String> {
    let t0 = std::time::Instant::now();
    tracing::debug!("gateway: connecting to {}", endpoints::GATEWAY_URL);
    let (ws, _) = connect_async(endpoints::GATEWAY_URL)
        .await
        .map_err(|e| format!("gateway connect: {e}"))?;
    tracing::debug!("gateway: websocket connected in {:?}", t0.elapsed());
    let (mut write, mut read) = ws.split();
    let (out_tx, mut out_rx) = mpsc::channel::<WsMessage>(16);
    let seq = Arc::new(AtomicU64::new(0));

    // HELLO (op 10) carries the heartbeat interval.
    let hello = read
        .next()
        .await
        .ok_or_else(|| "gateway closed before HELLO".to_string())?
        .map_err(|e| format!("gateway hello: {e}"))?;
    let hello: Value = parse_text(&hello)?;
    tracing::debug!("gateway: HELLO received in {:?}", t0.elapsed());
    let interval_ms = hello["d"]["heartbeat_interval"].as_u64().unwrap_or(41250);

    let hb = tokio::spawn(heartbeat_loop(interval_ms, seq.clone(), out_tx.clone()));

    // IDENTIFY. Match the official web client: full client properties (the
    // same super-properties object sent on REST, plus installation_id), web
    // capabilities, a client_state and compress=false. Bare-bones identify
    // payloads (3-field properties, no capabilities) are a classic signal of
    // an unofficial client and get sessions flagged/revoked.
    let identify = json!({
        "op": 2,
        "d": {
            "token": token,
            "capabilities": endpoints::WEB_CAPABILITIES,
            "properties": endpoints::identify_properties(),
            "presence": { "status": "online", "since": 0, "activities": [], "afk": false },
            "compress": false,
            "client_state": {
                "guild_versions": {},
                "highest_last_message_id": "0",
                "read_state_version": 0,
                "user_guild_settings_version": -1,
                "user_settings_version": -1,
                "private_channels_version": "0",
                "api_code_version": 0
            },
        }
    });
    write
        .send(WsMessage::text(identify.to_string()))
        .await
        .map_err(|e| format!("gateway identify: {e}"))?;
    tracing::debug!("gateway: IDENTIFY sent in {:?}", t0.elapsed());
    let _ = ev.send(UiEvent::Gateway(GatewayState::Connected));

    // Per-connection session cache (READY guild order + users map).
    let mut state = SessionState::default();
    loop {
        tokio::select! {
            frame = read.next() => {
                let msg = match frame {
                    Some(Ok(m)) => m,
                    _ => { hb.abort(); return Err("gateway read ended".into()); }
                };
                let reply = match handle_frame(msg, ev, &seq, &mut state).await {
                    Ok(reply) => reply,
                    Err(e) => {
                        hb.abort();
                        return Err(e);
                    }
                };
                if let Some(reply) = reply {
                    write.send(reply).await
                        .map_err(|e| { hb.abort(); format!("gateway write: {e}") })?;
                }
            }
            Some(out) = out_rx.recv() => {
                write.send(out).await
                    .map_err(|e| { hb.abort(); format!("gateway write: {e}") })?;
            }
            Some(cmd) = gw_cmds.recv() => {
                write.send(WsMessage::text(cmd.to_string())).await
                    .map_err(|e| { hb.abort(); format!("gateway write: {e}") })?;
            }
            _ = cancel.changed() => {
                hb.abort();
                let _ = write.send(WsMessage::Close(None)).await;
                return Ok(());
            }
        }
        if *cancel.borrow() {
            hb.abort();
            return Ok(());
        }
    }
}

async fn heartbeat_loop(interval_ms: u64, seq: Arc<AtomicU64>, out_tx: mpsc::Sender<WsMessage>) {
    let interval = Duration::from_millis(interval_ms.max(1000));
    loop {
        tokio::time::sleep(interval).await;
        let s = seq.load(Ordering::Relaxed);
        let payload = if s == 0 {
            json!({ "op": 1, "d": Value::Null })
        } else {
            json!({ "op": 1, "d": s })
        };
        if out_tx.send(WsMessage::text(payload.to_string())).await.is_err() {
            return;
        }
    }
}

/// Returns an optional outbound reply (e.g. Pong, immediate heartbeat).
async fn handle_frame(
    msg: WsMessage,
    ev: &flume::Sender<UiEvent>,
    seq: &AtomicU64,
    state: &mut SessionState,
) -> Result<Option<WsMessage>, String> {
    match msg {
        WsMessage::Ping(p) => Ok(Some(WsMessage::Pong(p))),
        WsMessage::Pong(_) => Ok(None),
        WsMessage::Close(frame) => Err(format!("closed by server: {frame:?}")),
        WsMessage::Text(t) => {
            let v: Value = serde_json::from_str(t.as_str())
                .map_err(|e| format!("bad gateway json: {e}"))?;
            if let Some(s) = v["s"].as_u64() {
                seq.store(s, Ordering::Relaxed);
            }
            let op = v["op"].as_u64().unwrap_or(0);
            match op {
                1 => {
                    // server-requested heartbeat
                    let s = seq.load(Ordering::Relaxed);
                    let payload = if s == 0 {
                        json!({ "op": 1, "d": Value::Null })
                    } else {
                        json!({ "op": 1, "d": s })
                    };
                    Ok(Some(WsMessage::text(payload.to_string())))
                }
                0 => {
                    dispatch(&v["t"].as_str().unwrap_or(""), &v["d"], ev, state).await;
                    Ok(None)
                }
                7 | 9 => Err("gateway requested reconnect".into()),
                _ => Ok(None),
            }
        }
        _ => Ok(None),
    }
}

async fn dispatch(t: &str, d: &Value, ev: &flume::Sender<UiEvent>, state: &mut SessionState) {
    match t {
        "READY" => {
            tracing::debug!("gateway: READY dispatch received");
            let user: User = serde_json::from_value(d["user"].clone()).unwrap_or_default();
            let auth_session_id_hash = d["auth_session_id_hash"]
                .as_str()
                .map(str::to_string);
            let me_id = (user.id != 0).then_some(user.id);
            state.me_id = me_id;
            // New web READY: `users` holds every referenced user object (DM
            // recipients, guild members, friends) and `private_channels`
            // channels only carry `recipient_ids`.
            let users: HashMap<u64, User> = parse_items::<User>(&d["users"], "users")
                .into_iter()
                .filter(|u| u.id != 0)
                .map(|u| (u.id, u))
                .collect();
            state.users = users.clone();
            let raw_guilds = d["guilds"].as_array().cloned().unwrap_or_default();
            let mut guilds: Vec<Guild> = Vec::with_capacity(raw_guilds.len());
            for gv in &raw_guilds {
                match parse_guild(gv) {
                    Some(g) => guilds.push(g),
                    None => tracing::warn!("a READY guild entry couldn't be parsed (skipped)"),
                }
            }
            let dms: Vec<Channel> = d["private_channels"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|cv| parse_channel_with_users(cv, &users, me_id))
                        .collect()
                })
                .unwrap_or_default();
            state.guild_ids = guilds.iter().map(|g| g.id).collect();
            let raw_dm_count = d["private_channels"].as_array().map_or(0, Vec::len);
            tracing::info!(
                "READY: guilds={} dms={}/{} users={} relationships={}",
                guilds.len(),
                dms.len(),
                raw_dm_count,
                users.len(),
                d["relationships"].as_array().map_or(0, Vec::len),
            );
            let _ = ev.send(UiEvent::Ready {
                user,
                guilds,
                dms,
                auth_session_id_hash,
            });
            // Active threads arrive embedded in the READY guild entries
            // (`guild.threads`), not as a top-level array.
            let mut thread_total = 0usize;
            for gv in &raw_guilds {
                thread_total += emit_threads(&gv["threads"], ev);
            }
            if thread_total > 0 {
                tracing::info!("READY: active threads={thread_total}");
            }
            // Legacy READY: guilds embedded members/presences directly.
            for gv in &raw_guilds {
                let Some(gid) = json_u64(&gv["id"]) else {
                    continue;
                };
                for presence in gv["presences"].as_array().unwrap_or(&Vec::new()) {
                    emit_presence(presence, ev);
                }
                let members = parse_items::<Member>(&gv["members"], "members");
                if !members.is_empty() {
                    let _ = ev.send(UiEvent::MembersLoaded {
                        guild_id: gid,
                        members,
                    });
                }
            }
            for presence in d["presences"].as_array().unwrap_or(&Vec::new()) {
                emit_presence(presence, ev);
            }
            // New web READY: merged_members / merged_presences (when present
            // directly on READY; usually they arrive in READY_SUPPLEMENTAL).
            if let Some(mp) = d.get("merged_presences") {
                if mp.is_object() {
                    apply_merged_presences(mp, ev);
                }
            }
            if d["merged_members"].is_array() {
                apply_merged_members(d, state, ev);
            }
            if d["relationships"].is_array() {
                let mut relationships =
                    parse_items::<Relationship>(&d["relationships"], "relationships");
                // New READY relationships reference users by id only; resolve
                // them from READY.users so the Friends page can render them.
                for rel in &mut relationships {
                    if rel.user.is_none() {
                        rel.user = state.users.get(&rel.id).cloned();
                    }
                }
                let _ = ev.send(UiEvent::RelationshipsLoaded { relationships });
            }
        }
        // Modern web READY is split: members and presences arrive right after
        // READY. `merged_members` and `merged_presences.guilds` are aligned
        // with READY.guilds by index; member entries reference `user_id` and
        // resolve their user object from READY.users.
        "READY_SUPPLEMENTAL" => {
            let presences = d
                .get("merged_presences")
                .map(|mp| apply_merged_presences(mp, ev))
                .unwrap_or(0);
            let members = apply_merged_members(d, state, ev);
            tracing::info!("READY_SUPPLEMENTAL: members={members} presences={presences}");
        }
        "RELATIONSHIP_ADD" | "RELATIONSHIP_UPDATE" => {
            match serde_json::from_value::<Relationship>(d.clone()) {
                Ok(rel) => {
                    let _ = ev.send(UiEvent::RelationshipAdded(rel));
                }
                Err(e) => tracing::warn!("RELATIONSHIP_* payload skipped: {e}"),
            }
        }
        "RELATIONSHIP_REMOVE" => {
            let uid = d["id"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| d["id"].as_u64());
            if let Some(user_id) = uid {
                let _ = ev.send(UiEvent::RelationshipRemoved { user_id });
            }
        }
        "MESSAGE_REACTION_ADD" => emit_reaction(d, ev, ReactionAction::Add),
        "MESSAGE_REACTION_REMOVE" => emit_reaction(d, ev, ReactionAction::Remove),
        "MESSAGE_REACTION_REMOVE_EMOJI" => emit_reaction(d, ev, ReactionAction::RemoveEmoji),
        "MESSAGE_REACTION_REMOVE_ALL" => emit_reaction(d, ev, ReactionAction::RemoveAll),
        "MESSAGE_POLL_VOTE_ADD" => emit_poll_vote(d, ev, true),
        "MESSAGE_POLL_VOTE_REMOVE" => emit_poll_vote(d, ev, false),
        "MESSAGE_POLL_VOTE_ADD_MANY" => emit_poll_votes_synced(d, ev),
        "MESSAGE_DELETE_BULK" => {
            let cid = d["channel_id"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| d["channel_id"].as_u64());
            let ids: Vec<u64> = d["ids"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| {
                            v.as_str()
                                .and_then(|s| s.parse::<u64>().ok())
                                .or_else(|| v.as_u64())
                        })
                        .collect()
                })
                .unwrap_or_default();
            if let Some(channel_id) = cid {
                let _ = ev.send(UiEvent::MessagesBulkDeleted { channel_id, ids });
            }
        }
        // Private channels (DMs / group DMs): creation, renames, icon changes,
        // recipient add/remove and deletion. Guild channels are handled via
        // GUILD_CREATE, and threads via the THREAD_* events below.
        "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
            let kind = d["type"].as_u64().unwrap_or(0);
            if kind == 1 || kind == 3 {
                // Group DM payloads may carry full recipient user objects;
                // remember them so `recipient_ids`/later events can resolve.
                for u in parse_items::<User>(&d["recipients"], "recipients") {
                    if u.id != 0 {
                        state.users.insert(u.id, u);
                    }
                }
                match parse_channel_with_users(d, &state.users, state.me_id) {
                    Some(ch) => {
                        let _ = ev.send(UiEvent::PrivateChannelUpsert(ch));
                    }
                    None => tracing::warn!("CHANNEL_CREATE/UPDATE private channel payload skipped"),
                }
            }
        }
        "CHANNEL_DELETE" => {
            let kind = d["type"].as_u64().unwrap_or(0);
            if (kind == 1 || kind == 3) && json_u64(&d["id"]).is_some() {
                if let Some(channel_id) = json_u64(&d["id"]) {
                    let _ = ev.send(UiEvent::PrivateChannelDeleted { channel_id });
                }
            }
        }
        "CHANNEL_RECIPIENT_ADD" | "CHANNEL_RECIPIENT_REMOVE" => {
            if let Some(channel_id) = json_u64(&d["channel_id"]) {
                if let Ok(user) = serde_json::from_value::<User>(d["user"].clone()) {
                    if user.id != 0 {
                        if t == "CHANNEL_RECIPIENT_ADD" {
                            state.users.insert(user.id, user.clone());
                        }
                        let _ = ev.send(UiEvent::PrivateRecipient {
                            channel_id,
                            user,
                            add: t == "CHANNEL_RECIPIENT_ADD",
                        });
                    }
                }
            }
        }
        "GUILD_CREATE" => {
            match parse_guild(d) {
                Some(guild) => {
                    let members = parse_items::<Member>(&d["members"], "members");
                    let presences = d["presences"].as_array().map_or(0, Vec::len);
                    tracing::info!(
                        "GUILD_CREATE {} ({}): channels={} roles={} members={} presences={}",
                        guild.name,
                        guild.id,
                        guild.channels.len(),
                        guild.roles.len(),
                        members.len(),
                        presences,
                    );
                    let guild_id = guild.id;
                    let _ = ev.send(UiEvent::GuildCreate(guild));
                    emit_threads(&d["threads"], ev);
                    for presence in d["presences"].as_array().unwrap_or(&Vec::new()) {
                        emit_presence(presence, ev);
                    }
                    if !members.is_empty() {
                        let _ = ev.send(UiEvent::MembersLoaded {
                            guild_id,
                            members,
                        });
                    }
                }
                None => tracing::warn!("a GUILD_CREATE payload couldn't be parsed (skipped)"),
            }
        }
        // Reply to op 8 Request Guild Members (what the official client uses
        // instead of the bot-only REST member list endpoint).
        "GUILD_MEMBERS_CHUNK" => {
            let guild_id = d["guild_id"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| d["guild_id"].as_u64());
            if let Some(guild_id) = guild_id {
                let members = parse_items::<Member>(&d["members"], "members");
                for presence in d["presences"].as_array().unwrap_or(&Vec::new()) {
                    emit_presence(presence, ev);
                }
                tracing::info!(
                    "GUILD_MEMBERS_CHUNK {guild_id}: members={} (chunk {}/{})",
                    members.len(),
                    d["chunk_index"].as_u64().unwrap_or(0),
                    d["chunk_count"].as_u64().unwrap_or(1),
                );
                if !members.is_empty() {
                    let _ = ev.send(UiEvent::MembersLoaded {
                        guild_id,
                        members,
                    });
                }
            }
        }
        "MESSAGE_CREATE" => {
            if let Ok(m) = serde_json::from_value::<Message>(d.clone()) {
                let _ = ev.send(UiEvent::MessageCreated(m));
            }
        }
        "MESSAGE_UPDATE" => {
            if let Ok(m) = serde_json::from_value::<Message>(d.clone()) {
                let _ = ev.send(UiEvent::MessageUpdated(m));
            }
        }
        "MESSAGE_DELETE" => {
            let cid = d["channel_id"].as_str().and_then(|s| s.parse().ok());
            let mid = d["id"].as_str().and_then(|s| s.parse().ok());
            if let (Some(cid), Some(mid)) = (cid, mid) {
                let _ = ev.send(UiEvent::MessageDeleted {
                    channel_id: cid,
                    message_id: mid,
                });
            }
        }
        "TYPING_START" => {
            let channel_id = d["channel_id"].as_str().and_then(|s| s.parse().ok());
            let user_id = d["user_id"].as_str().and_then(|s| s.parse().ok());
            let name = d["member"]["user"]["username"]
                .as_str()
                .map(str::to_string);
            if let (Some(channel_id), Some(user_id)) = (channel_id, user_id) {
                let _ = ev.send(UiEvent::Typing {
                    channel_id,
                    user_id,
                    name,
                });
            }
        }
        "PRESENCE_UPDATE" => emit_presence(d, ev),
        "USER_UPDATE" => match serde_json::from_value::<User>(d.clone()) {
            Ok(user) => {
                let styles_present = d
                    .as_object()
                    .is_some_and(|o| o.contains_key("display_name_styles"));
                if user.id != 0 {
                    state.users.insert(user.id, user.clone());
                }
                let _ = ev.send(UiEvent::UserUpdate {
                    user,
                    styles_present,
                });
            }
            Err(e) => tracing::warn!("USER_UPDATE payload skipped: {e}"),
        },
        "CALL_CREATE" | "CALL_UPDATE" => {
            if let Some(channel_id) = json_u64(&d["channel_id"]) {
                let ringing: Vec<u64> = d["ringing"]
                    .as_array()
                    .map(|a| a.iter().filter_map(json_u64).collect())
                    .unwrap_or_default();
                let _ = ev.send(UiEvent::CallUpdate {
                    channel_id,
                    ringing,
                    deleted: false,
                });
            }
        }
        "CALL_DELETE" => {
            if let Some(channel_id) = json_u64(&d["channel_id"]) {
                let _ = ev.send(UiEvent::CallUpdate {
                    channel_id,
                    ringing: Vec::new(),
                    deleted: true,
                });
            }
        }
        "VOICE_STATE_UPDATE" => {
            if let Some(user_id) = json_u64(&d["user_id"]) {
                let _ = ev.send(UiEvent::VoiceStateUpdate {
                    guild_id: json_u64(&d["guild_id"]),
                    channel_id: json_u64(&d["channel_id"]),
                    user_id,
                    self_mute: d["self_mute"].as_bool().unwrap_or(false)
                        || d["mute"].as_bool().unwrap_or(false),
                    self_deaf: d["self_deaf"].as_bool().unwrap_or(false)
                        || d["deaf"].as_bool().unwrap_or(false),
                    self_video: d["self_video"].as_bool().unwrap_or(false),
                });
            }
        }
        "THREAD_CREATE" | "THREAD_UPDATE" => match serde_json::from_value::<Channel>(d.clone()) {
            Ok(thread) => {
                let _ = ev.send(UiEvent::ThreadUpsert(thread));
            }
            Err(e) => tracing::warn!("THREAD_CREATE/UPDATE payload skipped: {e}"),
        },
        "THREAD_DELETE" => {
            if let Some(thread_id) = json_u64(&d["id"]) {
                let _ = ev.send(UiEvent::ThreadDelete { thread_id });
            }
        }
        "THREAD_LIST_SYNC" => {
            emit_threads(&d["threads"], ev);
        }
        "THREAD_MEMBERS_UPDATE" => {
            if let Some(thread_id) = json_u64(&d["id"]) {
                let _ = ev.send(UiEvent::ThreadMembersUpdate {
                    thread_id,
                    member_count: d["member_count"].as_u64().map(|n| n as u32),
                });
            }
        }
        other => tracing::debug!("unhandled dispatch event: {other}"),
    }
}

/// Emit every parseable thread channel in a JSON array (READY/GUILD_CREATE
/// `threads`, THREAD_LIST_SYNC `threads`); returns how many were emitted.
fn emit_threads(v: &Value, ev: &flume::Sender<UiEvent>) -> usize {
    let Some(arr) = v.as_array() else {
        return 0;
    };
    let mut n = 0;
    for tv in arr {
        match serde_json::from_value::<Channel>(tv.clone()) {
            Ok(thread) => {
                let _ = ev.send(UiEvent::ThreadUpsert(thread));
                n += 1;
            }
            Err(e) => tracing::warn!("a thread entry couldn't be parsed (skipped): {e}"),
        }
    }
    n
}

/// Parse a guild from either the legacy gateway shape (identity fields at the
/// top level) or the modern web READY shape, where name/icon/description live
/// in `properties` and channels/roles are siblings.
fn parse_guild(v: &Value) -> Option<Guild> {
    if let Some(props) = v.get("properties").and_then(|p| p.as_object()) {
        if v.get("name").and_then(|n| n.as_str()).is_none() || props.contains_key("name") {
            let mut merged = props.clone();
            for key in [
                "id",
                "channels",
                "roles",
                "member_count",
                "joined_at",
                "large",
                "lazy",
                "threads",
                "stage_instances",
                "stickers",
                "guild_scheduled_events",
            ] {
                if let Some(val) = v.get(key) {
                    merged.insert(key.to_string(), val.clone());
                }
            }
            return serde_json::from_value::<Guild>(Value::Object(merged)).ok();
        }
    }
    serde_json::from_value::<Guild>(v.clone()).ok()
}

/// Parse a channel, resolving DM/group-DM `recipient_ids` against READY.users
/// when Discord uses the modern READY shape (no nested `recipients` objects).
fn parse_channel_with_users(
    v: &Value,
    users: &HashMap<u64, User>,
    me_id: Option<u64>,
) -> Option<Channel> {
    let mut ch: Channel = serde_json::from_value(v.clone()).ok()?;
    if ch.recipients.is_empty() {
        let ids: Vec<u64> = v["recipient_ids"]
            .as_array()
            .map(|a| a.iter().filter_map(json_u64).collect())
            .unwrap_or_default();
        ch.recipients = ids
            .into_iter()
            .filter(|id| Some(*id) != me_id)
            .filter_map(|id| users.get(&id).cloned())
            .collect();
    }
    // Group DM payloads may include ourselves in `recipients`; the UI expects
    // `recipients` to be the other participants so names, member counts and
    // composite PFPs are correct.
    if let Some(me) = me_id {
        ch.recipients.retain(|u| u.id != me);
    }
    Some(ch)
}

/// One entry of READY_SUPPLEMENTAL.merged_members: a member object with
/// `user_id` instead of a nested `user`; resolve the user from READY.users.
fn parse_merged_member(m: &Value, users: &HashMap<u64, User>) -> Option<Member> {
    let uid = json_u64(&m["user_id"])?;
    let mut member: Member = serde_json::from_value(m.clone()).ok()?;
    member.user = users.get(&uid).cloned();
    Some(member)
}

/// READY_SUPPLEMENTAL.merged_members is aligned with READY.guilds by index.
fn apply_merged_members(d: &Value, state: &SessionState, ev: &flume::Sender<UiEvent>) -> usize {
    let Some(guilds) = d["merged_members"].as_array() else {
        return 0;
    };
    let mut total = 0usize;
    for (idx, arr) in guilds.iter().enumerate() {
        let Some(gid) = state.guild_ids.get(idx).copied() else {
            continue;
        };
        let Some(items) = arr.as_array() else {
            continue;
        };
        let members: Vec<Member> = items
            .iter()
            .filter_map(|m| parse_merged_member(m, &state.users))
            .collect();
        if !members.is_empty() {
            total += members.len();
            let _ = ev.send(UiEvent::MembersLoaded {
                guild_id: gid,
                members,
            });
        }
    }
    total
}

/// READY_SUPPLEMENTAL.merged_presences: `{friends: [...], guilds: [[...], …]}`
/// where the guild arrays are aligned with READY.guilds. Each entry carries
/// `user_id`, `status` and `activities`, which emit_presence understands.
fn apply_merged_presences(v: &Value, ev: &flume::Sender<UiEvent>) -> usize {
    let mut total = 0usize;
    if let Some(friends) = v["friends"].as_array() {
        for p in friends {
            emit_presence(p, ev);
            total += 1;
        }
    }
    if let Some(guilds) = v["guilds"].as_array() {
        for entry in guilds {
            if let Some(list) = entry.as_array() {
                for p in list {
                    emit_presence(p, ev);
                    total += 1;
                }
            } else if entry.is_object() {
                for list in entry.as_object().into_iter().flat_map(|o| o.values()) {
                    if let Some(list) = list.as_array() {
                        for p in list {
                            emit_presence(p, ev);
                            total += 1;
                        }
                    }
                }
            }
        }
    }
    total
}

fn emit_presence(p: &Value, ev: &flume::Sender<UiEvent>) {
    let uid = match &p["user"] {
        Value::String(s) => s.parse::<u64>().ok(),
        Value::Object(o) => o
            .get("id")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or(v.as_u64())),
        // merged_presences entries reference `user_id` directly.
        _ => json_u64(&p["user_id"]),
    };
    if let Some(user_id) = uid {
        let status = match p["status"].as_str().unwrap_or("offline") {
            "online" => PresenceStatus::Online,
            "idle" => PresenceStatus::Idle,
            "dnd" => PresenceStatus::Dnd,
            "invisible" => PresenceStatus::Invisible,
            _ => PresenceStatus::Offline,
        };
        let mut custom_status: Option<CustomStatus> = None;
        let mut activities: Vec<Activity> = Vec::new();
        for act in p["activities"].as_array().unwrap_or(&Vec::new()) {
            let kind = act["type"].as_u64().unwrap_or(0) as u8;
            let name = act["name"].as_str().unwrap_or("");
            // Activity type 4 = custom status (text in `state`, optional emoji).
            if kind == 4 || name == "Custom Status" {
                let text = act["state"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let emoji = parse_activity_emoji(&act["emoji"]);
                if text.is_some() || emoji.is_some() {
                    custom_status = Some(CustomStatus { text, emoji });
                }
                continue;
            }
            if name.is_empty() {
                continue;
            }
            let activity = parse_activity(act, kind);
            // Spotify can be duplicated in the array; keep one copy of each
            // (kind, name, details, state) tuple.
            let dup = activities.iter().any(|a| {
                a.kind == activity.kind
                    && a.name == activity.name
                    && a.details == activity.details
                    && a.state == activity.state
            });
            if !dup {
                activities.push(activity);
            }
        }
        let _ = ev.send(UiEvent::PresenceUpdate {
            user_id,
            status,
            custom_status,
            activities,
        });
    }
}

fn parse_reaction_emoji(v: &Value) -> ReactionEmoji {
    let id = match &v["id"] {
        Value::String(s) if !s.is_empty() => s.parse::<u64>().ok(),
        Value::Number(n) => n.as_u64(),
        _ => None,
    };
    let name = v["name"].as_str().map(str::to_string);
    let animated = v["animated"].as_bool().unwrap_or(false);
    ReactionEmoji { id, name, animated }
}

fn emit_reaction(d: &Value, ev: &flume::Sender<UiEvent>, action: ReactionAction) {
    let parse_id = |v: &Value| {
        v.as_str()
            .and_then(|s| s.parse::<u64>().ok())
            .or_else(|| v.as_u64())
    };
    let (Some(channel_id), Some(message_id)) =
        (parse_id(&d["channel_id"]), parse_id(&d["message_id"]))
    else {
        return;
    };
    let user_id = parse_id(&d["user_id"]);
    let emoji = parse_reaction_emoji(&d["emoji"]);
    let _ = ev.send(UiEvent::ReactionEvent {
        channel_id,
        message_id,
        emoji,
        user_id,
        action,
    });
}

fn json_id(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| {
        v.as_str()
            .and_then(|s| s.trim().parse::<u64>().ok())
    })
}

/// Gateway poll vote events carry `answer_id` instead of a reaction `emoji`
/// object; the official client rewrites them to MESSAGE_REACTION_ADD/REMOVE
/// with `emoji: { id: answer_id, name: "" }`.
fn emit_poll_vote(d: &Value, ev: &flume::Sender<UiEvent>, add: bool) {
    let (Some(channel_id), Some(message_id), Some(answer_id)) = (
        json_id(&d["channel_id"]),
        json_id(&d["message_id"]),
        json_id(&d["answer_id"]),
    ) else {
        return;
    };
    let user_id = json_id(&d["user_id"]);
    let emoji = ReactionEmoji {
        id: Some(answer_id),
        name: Some(String::new()),
        animated: false,
    };
    let _ = ev.send(UiEvent::ReactionEvent {
        channel_id,
        message_id,
        emoji,
        user_id,
        action: if add {
            ReactionAction::Add
        } else {
            ReactionAction::Remove
        },
    });
}

fn emit_poll_votes_synced(d: &Value, ev: &flume::Sender<UiEvent>) {
    let (Some(channel_id), Some(message_id)) = (json_id(&d["channel_id"]), json_id(&d["message_id"]))
    else {
        return;
    };
    let mut votes = Vec::new();
    for v in d["votes"].as_array().into_iter().flatten() {
        let Some(answer_id) = json_id(&v["answer_id"]).or_else(|| json_id(&v["id"])) else {
            continue;
        };
        let count = v["count"]
            .as_u64()
            .or_else(|| v["count_details"]["vote"].as_u64())
            .unwrap_or(0) as u32;
        let me = v["me_voted"].as_bool().or_else(|| v["me_vote"].as_bool()).unwrap_or(false);
        votes.push((answer_id as u32, count, me));
    }
    let _ = ev.send(UiEvent::PollVotesSynced {
        channel_id,
        message_id,
        votes,
    });
}

fn parse_activity_emoji(v: &Value) -> Option<ActivityEmoji> {
    if !v.is_object() {
        return None;
    }
    let name = v["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let id = match &v["id"] {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let animated = v["animated"].as_bool().unwrap_or(false);
    if name.is_none() && id.is_none() {
        None
    } else {
        Some(ActivityEmoji { name, id, animated })
    }
}

fn json_u64(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_f64().map(|f| f as u64)).or_else(|| {
        v.as_str().and_then(|s| s.parse::<u64>().ok())
    })
}

fn parse_activity(act: &Value, kind: u8) -> Activity {
    let assets = act.get("assets").and_then(|a| {
        if !a.is_object() {
            return None;
        }
        Some(ActivityAssets {
            large_image: a["large_image"].as_str().map(str::to_string),
            large_text: a["large_text"].as_str().map(str::to_string),
            small_image: a["small_image"].as_str().map(str::to_string),
            small_text: a["small_text"].as_str().map(str::to_string),
        })
    });
    let timestamps = act.get("timestamps").and_then(|t| {
        if !t.is_object() {
            return None;
        }
        let start = json_u64(&t["start"]);
        let end = json_u64(&t["end"]);
        if start.is_none() && end.is_none() {
            None
        } else {
            Some(ActivityTimestamps { start, end })
        }
    });
    Activity {
        kind,
        name: act["name"].as_str().unwrap_or_default().to_string(),
        details: act["details"].as_str().map(str::to_string),
        state: act["state"].as_str().map(str::to_string),
        url: act["url"].as_str().map(str::to_string),
        application_id: match &act["application_id"] {
            Value::String(s) if !s.is_empty() => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        },
        assets,
        timestamps,
        emoji: parse_activity_emoji(&act["emoji"]),
        sync_id: act["sync_id"].as_str().map(str::to_string),
        flags: json_u64(&act["flags"]),
    }
}

/// Parse an array of Discord items leniently: items that fail are logged and
/// skipped instead of dropping the whole array.
fn parse_items<T: serde::de::DeserializeOwned>(value: &Value, what: &str) -> Vec<T> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    let mut dropped = 0usize;
    for item in items {
        match serde_json::from_value::<T>(item.clone()) {
            Ok(v) => out.push(v),
            Err(e) => {
                dropped += 1;
                if dropped <= 3 {
                    tracing::warn!("skipping a {what} entry Discord sent: {e}");
                }
            }
        }
    }
    if dropped > 0 {
        tracing::warn!("{what}: dropped {dropped} of {}", items.len());
    }
    out
}

fn parse_text(m: &WsMessage) -> Result<Value, String> {
    match m {
        WsMessage::Text(t) => serde_json::from_str(t.as_str())
            .map_err(|e| format!("bad gateway json: {e}")),
        _ => Err("expected text frame".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn guild_create_emits_members_and_presences() {
        let (tx, rx) = flume::unbounded();
        let d = json!({
            "id": "114407194971209731",
            "name": "Test Guild",
            "member_count": 1,
            "roles": [{ "id": "1", "name": "Admin", "color": 123, "position": 1 }],
            "channels": [{
                "id": "738493626103103560", "type": 0, "name": "info",
                "guild_id": "114407194971209731", "position": 0
            }],
            "members": [{
                "user": { "id": "1572292394152366152", "username": "jolly" },
                "roles": ["1"], "joined_at": "2026-01-01T00:00:00Z"
            }],
            "presences": [{
                "user": { "id": "1572292394152366152" },
                "status": "online",
                "activities": [{ "name": "Visual Studio Code" }]
            }]
        });
        let mut state = SessionState::default();
        dispatch("GUILD_CREATE", &d, &tx, &mut state).await;
        let events: Vec<UiEvent> = rx.try_iter().collect();
        assert!(events.iter().any(|e| matches!(
            e,
            UiEvent::GuildCreate(g) if g.id == 114407194971209731
                && g.channels.len() == 1 && g.member_count == Some(1)
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            UiEvent::MembersLoaded { guild_id, members }
                if *guild_id == 114407194971209731 && members.len() == 1
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            UiEvent::PresenceUpdate { user_id, status: PresenceStatus::Online, activities, .. }
                if *user_id == 1572292394152366152
                    && activities.first().is_some_and(|a| a.name == "Visual Studio Code")
        )));
    }

    #[tokio::test]
    async fn rich_presence_parses_custom_status_and_spotify() {
        let (tx, rx) = flume::unbounded();
        let d = json!({
            "user": { "id": "42" },
            "status": "online",
            "activities": [
                {"type": 4, "name": "Custom Status", "state": "coffee break", "emoji": {"name": "☕"}},
                {"type": 2, "name": "Spotify", "details": "Midnight City", "state": "M83",
                 "assets": {"large_image": "spotify:abc123", "large_text": "Hurry Up, We're Dreaming"},
                 "timestamps": {"start": 1000, "end": 61000}, "sync_id": "x", "flags": 48}
            ]
        });
        let mut state = SessionState::default();
        dispatch("PRESENCE_UPDATE", &d, &tx, &mut state).await;
        let evs: Vec<UiEvent> = rx.try_iter().collect();
        let (custom_status, activities) = evs
            .iter()
            .find_map(|e| match e {
                UiEvent::PresenceUpdate { custom_status, activities, .. } => {
                    Some((custom_status.clone(), activities.clone()))
                }
                _ => None,
            })
            .expect("presence event");
        let cs = custom_status.expect("custom status");
        assert_eq!(cs.text.as_deref(), Some("coffee break"));
        assert_eq!(cs.line().as_deref(), Some("☕ coffee break"));
        let spotify = activities.first().expect("activity");
        assert!(spotify.is_spotify());
        assert_eq!(spotify.line(), "Listening to Spotify");
        assert_eq!(spotify.section_heading(), "LISTENING TO SPOTIFY");
        assert_eq!(spotify.large_image_url().as_deref(), Some("https://i.scdn.co/image/abc123"));
        assert_eq!(spotify.card_lines(11000).0, "Spotify");
        assert_eq!(spotify.card_lines(11000).1.as_deref(), Some("Midnight City"));
        assert_eq!(spotify.card_lines(11000).3.as_deref(), Some("0:10 / 1:00"));
    }

    #[tokio::test]
    async fn members_chunk_emits_members() {
        let (tx, rx) = flume::unbounded();
        let d = json!({
            "guild_id": "114407194971209731",
            "members": [
                { "user": { "id": "1", "username": "a" }, "roles": [] },
                { "user": { "id": "2", "username": "b" }, "roles": ["5"] }
            ],
            "presences": [{ "user": { "id": "2" }, "status": "dnd", "activities": [] }],
            "chunk_index": 0,
            "chunk_count": 1
        });
        let mut state = SessionState::default();
        dispatch("GUILD_MEMBERS_CHUNK", &d, &tx, &mut state).await;
        let events: Vec<UiEvent> = rx.try_iter().collect();
        assert!(events.iter().any(|e| matches!(
            e,
            UiEvent::MembersLoaded { guild_id, members }
                if *guild_id == 114407194971209731 && members.len() == 2
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            UiEvent::PresenceUpdate { user_id: 2, status: PresenceStatus::Dnd, .. }
        )));
    }

    #[tokio::test]
    async fn relationship_and_reaction_events() {
        let (tx, rx) = flume::unbounded();
        let mut state = SessionState::default();
        dispatch(
            "RELATIONSHIP_ADD",
            &json!({"id":"7","type":1,"user":{"id":"7","username":"alice"}}),
            &tx,
            &mut state,
        )
        .await;
        dispatch("RELATIONSHIP_REMOVE", &json!({"id":"7"}), &tx, &mut state).await;
        dispatch(
            "MESSAGE_REACTION_ADD",
            &json!({"user_id":"7","channel_id":"10","message_id":"20","emoji":{"id":null,"name":"👍"}}),
            &tx,
            &mut state,
        )
        .await;
        let evs: Vec<UiEvent> = rx.try_iter().collect();
        assert!(evs
            .iter()
            .any(|e| matches!(e, UiEvent::RelationshipAdded(r) if r.id == 7 && r.kind == 1)));
        assert!(evs
            .iter()
            .any(|e| matches!(e, UiEvent::RelationshipRemoved { user_id: 7 })));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::ReactionEvent {
                channel_id: 10,
                message_id: 20,
                action: ReactionAction::Add,
                user_id: Some(7),
                emoji
            } if emoji.key() == "👍"
        )));
    }

    #[tokio::test]
    async fn poll_vote_events_emit_reaction_updates() {
        let (tx, rx) = flume::unbounded();
        let mut state = SessionState::default();
        dispatch(
            "MESSAGE_POLL_VOTE_ADD",
            &json!({"channel_id":"10","message_id":"20","user_id":"7","answer_id":2}),
            &tx,
            &mut state,
        )
        .await;
        dispatch(
            "MESSAGE_POLL_VOTE_REMOVE",
            &json!({"channel_id":"10","message_id":"20","user_id":"7","answer_id":2}),
            &tx,
            &mut state,
        )
        .await;
        dispatch(
            "MESSAGE_POLL_VOTE_ADD_MANY",
            &json!({"channel_id":"10","message_id":"20","votes":[
                {"answer_id":1,"count":4,"me_voted":true},
                {"answer_id":2,"count":2,"me_voted":false}
            ]}),
            &tx,
            &mut state,
        )
        .await;
        let evs: Vec<UiEvent> = rx.try_iter().collect();
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::ReactionEvent { channel_id: 10, message_id: 20, emoji, user_id: Some(7), action: ReactionAction::Add }
                if emoji.id == Some(2) && emoji.name.as_deref() == Some("")
        )));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::ReactionEvent { channel_id: 10, message_id: 20, emoji, user_id: Some(7), action: ReactionAction::Remove }
                if emoji.id == Some(2)
        )));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::PollVotesSynced { channel_id: 10, message_id: 20, votes }
                if votes == &vec![(1, 4, true), (2, 2, false)]
        )));
    }

    #[tokio::test]
    async fn user_update_emits_styles_and_tracks_explicit_clear() {
        let (tx, rx) = flume::unbounded();
        let mut state = SessionState::default();
        dispatch(
            "USER_UPDATE",
            &json!({
                "id": "7",
                "username": "steep",
                "display_name_styles": {
                    "font_id": 8,
                    "effect_id": 7,
                    "colors": [6710886, 9765629, 6710886, 9765629, 6710886]
                }
            }),
            &tx,
            &mut state,
        )
        .await;
        dispatch(
            "USER_UPDATE",
            &json!({"id": "7", "username": "steep", "display_name_styles": null}),
            &tx,
            &mut state,
        )
        .await;
        let evs: Vec<UiEvent> = rx.try_iter().collect();
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::UserUpdate { user, styles_present: true }
                if user.id == 7
                    && user
                        .display_name_styles
                        .as_ref()
                        .is_some_and(|s| s.effect_id() == 7 && s.colors.len() == 5)
        )));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::UserUpdate { user, styles_present: true }
                if user.id == 7 && user.display_name_styles.is_none()
        )));
        assert!(state.users.contains_key(&7));
    }

    #[tokio::test]
    async fn web_ready_and_supplemental_resolve_users_members_presences() {
        let (tx, rx) = flume::unbounded();
        let mut state = SessionState::default();
        let ready = json!({
            "user": {"id": "1", "username": "me"},
            "users": [
                {"id": "2", "username": "alice", "global_name": "Alice", "discriminator": "0"},
                {"id": "3", "username": "bob"}
            ],
            "guilds": [{
                "id": "100",
                "properties": {"name": "Guild One", "icon": "iconhash"},
                "channels": [{"id": "200", "type": 0, "name": "general", "position": 0}],
                "roles": [{"id": "300", "name": "Admin", "position": 1, "hoist": true}],
                "member_count": 2
            }],
            "private_channels": [{"id": "400", "type": 1, "recipient_ids": ["2"]}],
            "relationships": []
        });
        dispatch("READY", &ready, &tx, &mut state).await;
        let evs: Vec<UiEvent> = rx.try_iter().collect();
        let (guilds, dms) = evs
            .iter()
            .find_map(|e| match e {
                UiEvent::Ready { guilds, dms, .. } => Some((guilds.clone(), dms.clone())),
                _ => None,
            })
            .expect("ready");
        assert_eq!(guilds[0].name, "Guild One");
        assert_eq!(guilds[0].icon.as_deref(), Some("iconhash"));
        assert_eq!(guilds[0].channels.len(), 1);
        assert_eq!(dms[0].recipients.len(), 1);
        assert_eq!(dms[0].recipients[0].username, "alice");
        assert_eq!(state.guild_ids, vec![100]);

        let supp = json!({
            "merged_members": [[
                {"user_id": "2", "roles": ["300"], "nick": "Ali", "joined_at": "2026-01-01T00:00:00Z"},
                {"user_id": "3", "roles": [], "joined_at": "2026-01-02T00:00:00Z"}
            ]],
            "merged_presences": {
                "friends": [{"user_id": "3", "status": "idle", "activities": []}],
                "guilds": [[{"user_id": "2", "status": "online",
                             "activities": [{"type": 0, "name": "Visual Studio Code"}]}]]
            }
        });
        dispatch("READY_SUPPLEMENTAL", &supp, &tx, &mut state).await;
        let evs: Vec<UiEvent> = rx.try_iter().collect();
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::MembersLoaded { guild_id: 100, members }
                if members.len() == 2
                    && members.iter().any(|m| m.display_name() == "Ali"
                        && m.user.as_ref().is_some_and(|u| u.username == "alice"))
                    && members.iter().any(|m| m.user_id() == 3)
        )));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::PresenceUpdate { user_id: 2, status: PresenceStatus::Online, activities, .. }
                if activities.first().is_some_and(|a| a.name == "Visual Studio Code")
        )));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::PresenceUpdate { user_id: 3, status: PresenceStatus::Idle, .. }
        )));
    }

    #[tokio::test]
    async fn ready_emits_guild_threads_and_thread_events_update_them() {
        let (tx, rx) = flume::unbounded();
        let mut state = SessionState::default();
        let ready = json!({
            "user": {"id": "1", "username": "me"},
            "users": [],
            "guilds": [{
                "id": "100",
                "properties": {"name": "Guild One"},
                "channels": [{"id": "200", "type": 0, "name": "general", "position": 0}],
                "roles": [],
                // Active threads arrive embedded in the READY guild entry.
                "threads": [{
                    "id": "300", "type": 11, "guild_id": "100", "parent_id": "200",
                    "name": "bug report", "message_count": 4,
                    "thread_metadata": {"archived": false, "auto_archive_duration": 1440}
                }]
            }],
            "private_channels": [],
            "relationships": []
        });
        dispatch("READY", &ready, &tx, &mut state).await;
        let evs: Vec<UiEvent> = rx.try_iter().collect();
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::ThreadUpsert(t)
                if t.id == 300 && t.is_thread() && t.parent_id == Some(200)
                    && t.display_name() == "bug report" && t.message_count() == 4
        )));

        dispatch(
            "THREAD_CREATE",
            &json!({"id":"301","type":11,"guild_id":"100","parent_id":"200",
                    "name":"new thread","thread_metadata":{"archived":false}}),
            &tx,
            &mut state,
        )
        .await;
        dispatch(
            "THREAD_UPDATE",
            &json!({"id":"301","type":11,"guild_id":"100","parent_id":"200",
                    "name":"new thread","thread_metadata":{"archived":true}}),
            &tx,
            &mut state,
        )
        .await;
        dispatch(
            "THREAD_DELETE",
            &json!({"id":"301","guild_id":"100","parent_id":"200"}),
            &tx,
            &mut state,
        )
        .await;
        dispatch(
            "THREAD_MEMBERS_UPDATE",
            &json!({"id":"300","guild_id":"100","member_count":7}),
            &tx,
            &mut state,
        )
        .await;
        let evs: Vec<UiEvent> = rx.try_iter().collect();
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::ThreadUpsert(t) if t.id == 301 && !t.is_archived()
        )));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::ThreadUpsert(t) if t.id == 301 && t.is_archived()
        )));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::ThreadDelete { thread_id: 301 }
        )));
        assert!(evs.iter().any(|e| matches!(
            e,
            UiEvent::ThreadMembersUpdate { thread_id: 300, member_count: Some(7) }
        )));
    }
}
