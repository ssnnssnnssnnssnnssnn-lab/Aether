//! Net actor: owns the REST client and gateway handle, routes `Command`s
//! from the UI to background tasks and funnels results back as `UiEvent`s.
//!
//! Login tasks never touch the gateway directly: on success they feed the
//! token back into the actor loop via an internal channel so session
//! ownership (gateway/QR cancel handles) stays in exactly one place.

use aether_auth::keyring;
use flume::Sender;
use serde_json::{json, Value};
use tokio::sync::{mpsc, watch};

use aether_common::events::{Command, GatewayState, LoginEvent, QrEvent, ToastKind, UiEvent};
use crate::gateway;
use crate::rest::{LoginOutcome, ResetOutcome, RestClient};

enum Inner {
    StartSession(String),
}

struct Session {
    gateway_cancel: watch::Sender<bool>,
    qr_cancel: watch::Sender<bool>,
    /// Outbound gateway payloads (e.g. op 8 Request Guild Members).
    gw_tx: mpsc::UnboundedSender<Value>,
}

impl Session {
    fn shutdown(self) {
        let _ = self.gateway_cancel.send(true);
        let _ = self.qr_cancel.send(true);
    }
}

pub async fn run(cmd: flume::Receiver<Command>, ev: flume::Sender<UiEvent>) {
    let rest = std::sync::Arc::new(RestClient::new());
    let (inner_tx, inner_rx) = flume::unbounded::<Inner>();
    let mut session: Option<Session> = None;

    loop {
        tokio::select! {
            command = cmd.recv_async() => {
                let Ok(command) = command else { return };
                handle_command(command, &rest, &ev, &inner_tx, &mut session);
            }
            inner = inner_rx.recv_async() => {
                let Ok(inner) = inner else { return };
                match inner {
                    Inner::StartSession(token) => {
                        rest.set_token(Some(token.clone()));
                        if let Some(s) = session.take() {
                            s.shutdown();
                        }
                        let (cancel_tx, cancel_rx) = watch::channel(false);
                        let (gw_tx, gw_rx) = mpsc::unbounded_channel::<Value>();
                        session = Some(Session {
                            gateway_cancel: cancel_tx.clone(),
                            qr_cancel: watch::channel(true).0,
                            gw_tx,
                        });
                        let _ = ev.send(UiEvent::Gateway(GatewayState::Connecting));
                        let ev2 = ev.clone();
                        tokio::spawn(async move {
                            gateway::run(token, ev2, cancel_rx, gw_rx).await;
                        });
                        // Fetch the account's most-used reaction emojis in
                        // parallel with the gateway (official
                        // FrecencyUserSettings.emoji_reaction_frecency).
                        let rest_frecency = rest.clone();
                        let ev_frecency = ev.clone();
                        tokio::spawn(async move {
                            match rest_frecency.reaction_frecency().await {
                                Ok(items) if !items.is_empty() => {
                                    let _ = ev_frecency
                                        .send(UiEvent::ReactionFrecencyLoaded(items));
                                }
                                Ok(_) => {}
                                Err(e) => {
                                    tracing::warn!("reaction frecency fetch failed: {e}");
                                }
                            }
                        });
                        // Fetch the account's personal guild/folder order in
                        // parallel with the gateway (official SortedGuildStore
                        // reads PreloadedUserSettings.guild_folders).
                        let rest_order = rest.clone();
                        let ev_order = ev.clone();
                        tokio::spawn(async move {
                            match rest_order.guild_order().await {
                                Ok(order) if !order.is_empty() => {
                                    let _ = ev_order.send(UiEvent::GuildOrderLoaded(order));
                                }
                                Ok(_) => {}
                                Err(e) => tracing::warn!("guild order fetch failed: {e}"),
                            }
                        });
                    }
                }
            }
        }
    }
}

fn handle_command(
    command: Command,
    rest: &std::sync::Arc<RestClient>,
    ev: &Sender<UiEvent>,
    inner_tx: &flume::Sender<Inner>,
    session: &mut Option<Session>,
) {
    match command {
        Command::LoginEmail { login, password } => {
            let rest = rest.clone();
            let ev = ev.clone();
            let inner_tx = inner_tx.clone();
            tokio::spawn(async move {
                let _ = ev.send(UiEvent::Login(LoginEvent::Busy("Signing in…".into())));
                match rest.login(&login, &password).await {
                    Ok(LoginOutcome::Token(token)) => finish_login(&ev, &inner_tx, token),
                    Ok(LoginOutcome::MfaRequired { ticket }) => {
                        let _ = ev.send(UiEvent::Login(LoginEvent::TotpRequired { ticket }));
                    }
                    Ok(LoginOutcome::Failed(msg)) => {
                        let _ = ev.send(UiEvent::Login(LoginEvent::Failed(msg)));
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Login(LoginEvent::Failed(e)));
                    }
                }
            });
        }

        Command::ForgotPassword { login } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.forgot_password(&login).await;
                if let Err(e) = &result {
                    tracing::warn!("forgot-password request failed: {e}");
                }
                let _ = ev.send(UiEvent::ForgotPasswordResult(result));
            });
        }

        Command::ResetWithLink {
            link,
            new_password,
        } => {
            let rest = rest.clone();
            let ev = ev.clone();
            let inner_tx = inner_tx.clone();
            tokio::spawn(async move {
                let _ = ev.send(UiEvent::Login(LoginEvent::Busy(
                    "Resetting password.".into(),
                )));
                match rest.reset_password_with_link(&link, &new_password).await {
                    Ok(ResetOutcome::LoggedIn(token)) => {
                        finish_login(&ev, &inner_tx, token);
                    }
                    Ok(ResetOutcome::MfaRequired {
                        token,
                        ticket,
                        methods,
                    }) => {
                        let _ = ev.send(UiEvent::Login(LoginEvent::Busy(String::new())));
                        let _ = ev.send(UiEvent::ResetLinkResult(Ok(
                            aether_common::events::ResetLinkOutcome::MfaRequired {
                                token,
                                ticket,
                                methods,
                            },
                        )));
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Login(LoginEvent::Busy(String::new())));
                        let _ = ev.send(UiEvent::ResetLinkResult(Err(e)));
                    }
                }
            });
        }

        Command::SubmitResetMfa {
            token,
            password,
            ticket,
            code,
            method,
        } => {
            let rest = rest.clone();
            let ev = ev.clone();
            let inner_tx = inner_tx.clone();
            tokio::spawn(async move {
                let _ = ev.send(UiEvent::Login(LoginEvent::Busy(
                    "Verifying code.".into(),
                )));
                match rest
                    .submit_reset_mfa(&token, &password, &ticket, &code, &method)
                    .await
                {
                    Ok(auth_token) => finish_login(&ev, &inner_tx, auth_token),
                    Err(e) => {
                        let _ = ev.send(UiEvent::Login(LoginEvent::Busy(String::new())));
                        let _ = ev.send(UiEvent::ResetLinkResult(Err(e)));
                    }
                }
            });
        }

        Command::LoginTotp { code, ticket } => {
            let rest = rest.clone();
            let ev = ev.clone();
            let inner_tx = inner_tx.clone();
            tokio::spawn(async move {
                let _ = ev.send(UiEvent::Login(LoginEvent::Busy("Verifying code…".into())));
                match rest.totp(&code, &ticket).await {
                    Ok(token) => finish_login(&ev, &inner_tx, token),
                    Err(e) => {
                        let _ = ev.send(UiEvent::Login(LoginEvent::Failed(e)));
                    }
                }
            });
        }

        Command::StartSession { token } => {
            let _ = inner_tx.send(Inner::StartSession(token));
        }

        Command::QrBegin => {
            let (qr_tx, qr_rx) = watch::channel(false);
            let (done_tx, done_rx) = flume::unbounded::<String>();
            if let Some(s) = session.as_ref() {
                let _ = s.qr_cancel.send(true);
            }
            if let Some(s) = session.as_mut() {
                s.qr_cancel = qr_tx;
            }
            let ev2 = ev.clone();
            tokio::spawn(async move {
                aether_auth::qr::run_session(ev2, done_tx, qr_rx).await;
            });
            let ev2 = ev.clone();
            let inner_tx = inner_tx.clone();
            tokio::spawn(async move {
                match done_rx.recv_async().await {
                    Ok(token) => {
                        let _ = ev2.send(UiEvent::Qr(QrEvent::Confirmed));
                        finish_login(&ev2, &inner_tx, token);
                    }
                    Err(_) => {
                        let _ = ev2.send(UiEvent::Login(LoginEvent::Failed(
                            "Browser sign-in window was closed".into(),
                        )));
                    }
                }
            });
        }

        Command::QrCancel => {
            if let Some(s) = session.as_ref() {
                let _ = s.qr_cancel.send(true);
            }
        }

        Command::PageRequest { id, method, url, headers, body } => {
                // RustCord-style page relay: make the request as the client and
                // hand the answer back for the UI to evaluate into the page.
                let rest = rest.clone();
                let ev = ev.clone();
                let inner_tx = inner_tx.clone();
                tokio::spawn(async move {
                    let result = rest
                        .page_request(&method, &url, &headers, body.as_deref())
                        .await;
                    match result {
                        Ok((mut answer, token)) => {
                            answer.id = id.clone();
                            if let Some(token) = token {
                                // The token never goes to the page: the client takes it.
                                finish_login(&ev, &inner_tx, token);
                            }
                            let json = serde_json::to_string(&answer)
                                .unwrap_or_else(|_| r#"{"error":true}"#.into());
                            let _ = ev.send(UiEvent::PageAnswer { json });
                        }
                        Err(e) => {
                            tracing::info!("[login page] request failed: {e}");
                            let _ = ev.send(UiEvent::PageAnswer {
                                json: format!(
                                    r#"{{"id":{},"error":true}}"#,
                                    serde_json::to_string(&id).unwrap_or_default()
                                ),
                            });
                        }
                    }
                });
            }
            Command::PasskeyLogin => {
                // Straight to Windows Hello: Discord's own passkey endpoints
                // (passwordless/start → assertion → conditional/finish), no
                // browser page involved.
                let ev = ev.clone();
                let inner_tx = inner_tx.clone();
                tokio::spawn(async move {
                    let _ = ev.send(UiEvent::Login(LoginEvent::Busy(
                        "Waiting for Windows Hello…".into(),
                    )));
                    match aether_auth::passkey::login().await {
                        Ok(token) => finish_login(&ev, &inner_tx, token),
                        Err(e) => {
                            let _ = ev.send(UiEvent::Login(LoginEvent::Busy(String::new())));
                            let _ =
                                ev.send(UiEvent::Login(LoginEvent::Failed(e.clone())));
                            let _ = ev.send(UiEvent::Toast {
                                kind: ToastKind::Error,
                                text: e,
                            });
                        }
                    }
                });
            }

            Command::OpenLoginPage => {
                // RustCord's login system: the embedded login page (all
                // methods, Windows Hello included) inside this app's window.
                let _ = ev.send(UiEvent::Login(LoginEvent::OpenPage));
            }

            Command::OpenWebLogin => {
                open_web_login(ev, inner_tx);
            }

        Command::LoadMessages { channel_id, before } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.messages(channel_id, before, 50).await {
                    Ok(messages) => {
                        let _ = ev.send(UiEvent::MessagesLoaded {
                            channel_id,
                            messages,
                            older: before.is_some(),
                        });
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::MessagesFailed { channel_id, error: e });
                    }
                }
            });
        }

        Command::SendMessage { channel_id, content, reply_to } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.send_message(channel_id, &content, reply_to).await {
                    Ok(m) => {
                        let _ = ev.send(UiEvent::MessageCreated(m));
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Toast { kind: ToastKind::Error, text: e });
                    }
                }
            });
        }

        Command::SendAttachments { channel_id, content, reply_to, files } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest
                    .send_message_with_files(channel_id, &content, reply_to, &files)
                    .await
                {
                    Ok(m) => {
                        let _ = ev.send(UiEvent::MessageCreated(m));
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Toast { kind: ToastKind::Error, text: e });
                    }
                }
            });
        }

        Command::SendPoll {
            channel_id,
            question,
            answers,
            allow_multiselect,
            duration,
        } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest
                    .send_poll(
                        channel_id,
                        &question,
                        &answers,
                        allow_multiselect,
                        duration,
                    )
                    .await
                {
                    Ok(m) => {
                        let _ = ev.send(UiEvent::MessageCreated(m));
                        let _ = ev.send(UiEvent::PollSendResult { result: Ok(()) });
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::PollSendResult {
                            result: Err(e.clone()),
                        });
                    }
                }
            });
        }

        Command::VotePoll {
            channel_id,
            message_id,
            answer_ids,
        } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest
                    .set_poll_vote(channel_id, message_id, &answer_ids)
                    .await;
                if let Err(e) = &result {
                    tracing::warn!("poll vote failed: {e}");
                }
                let _ = ev.send(UiEvent::PollVoteResult {
                    channel_id,
                    message_id,
                    result,
                });
            });
        }

        Command::ToggleReaction { channel_id, message_id, emoji, add } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = if add {
                    rest.add_reaction(channel_id, message_id, &emoji).await
                } else {
                    rest.remove_reaction(channel_id, message_id, &emoji).await
                };
                if let Err(e) = result {
                    let _ = ev.send(UiEvent::Toast { kind: ToastKind::Error, text: e });
                }
            });
        }

        Command::DeleteMessage { channel_id, message_id } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.delete_message(channel_id, message_id).await {
                    Ok(()) => {
                        // Update the feed immediately instead of waiting for
                        // the gateway MESSAGE_DELETE echo (duplicate-safe:
                        // the store just drops the matching message).
                        let _ = ev.send(UiEvent::MessageDeleted { channel_id, message_id });
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Toast { kind: ToastKind::Error, text: e });
                    }
                }
            });
        }

        Command::EditMessage {
            channel_id,
            message_id,
            content,
        } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.edit_message(channel_id, message_id, &content).await {
                    Ok(m) => {
                        let _ = ev.send(UiEvent::MessageUpdated(m));
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Toast {
                            kind: ToastKind::Error,
                            text: e,
                        });
                    }
                }
            });
        }

        Command::LoadMessagesAround {
            channel_id,
            message_id,
        } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.messages_around(channel_id, message_id).await;
                let _ = ev.send(UiEvent::MessagesAround { channel_id, result });
            });
        }

        Command::SetPinned {
            channel_id,
            message_id,
            pinned,
        } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.set_pinned(channel_id, message_id, pinned).await {
                    Ok(()) => {
                        let _ = ev.send(UiEvent::MessagePinned {
                            channel_id,
                            message_id,
                            pinned,
                        });
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Toast {
                            kind: ToastKind::Error,
                            text: e,
                        });
                    }
                }
            });
        }

        Command::LoadRelationships => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.relationships().await {
                    Ok(relationships) => {
                        let _ = ev.send(UiEvent::RelationshipsLoaded { relationships });
                    }
                    Err(e) => {
                        tracing::warn!("loading relationships failed: {e}");
                    }
                }
            });
        }

        Command::AddFriend { username } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = match rest.add_friend(&username).await {
                    Ok(()) => Ok(format!("Friend request sent to {username}")),
                    Err(e) => Err(e),
                };
                let _ = ev.send(UiEvent::FriendActionResult(result));
            });
        }

        Command::AcceptFriend { user_id } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = match rest.accept_friend(user_id).await {
                    Ok(()) => Ok("Friend request accepted".to_string()),
                    Err(e) => Err(e),
                };
                let _ = ev.send(UiEvent::FriendActionResult(result));
            });
        }

        Command::RemoveRelationship { user_id } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = match rest.remove_relationship(user_id).await {
                    Ok(()) => Ok("Removed".to_string()),
                    Err(e) => Err(e),
                };
                let _ = ev.send(UiEvent::FriendActionResult(result));
            });
        }

        Command::OpenDm { user_id } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.open_dm(user_id).await {
                    Ok(channel) => {
                        let _ = ev.send(UiEvent::DmOpened(channel));
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Toast { kind: ToastKind::Error, text: e });
                    }
                }
            });
        }

        Command::LoadMembers { guild_id, limit } => {
            // The REST member-list endpoint is bot-only and answers user
            // tokens with 50001 Missing Access. The official client asks the
            // gateway instead (op 8 Request Guild Members, empty query); with
            // limit 0 Discord answers with every member across
            // GUILD_MEMBERS_CHUNK dispatches.
            if let Some(s) = session.as_ref() {
                let _ = s.gw_tx.send(json!({
                    "op": 8,
                    "d": {
                        "guild_id": guild_id.to_string(),
                        "query": "",
                        "limit": limit,
                        "presences": true,
                    }
                }));
            }
        }

        Command::LoadPins { channel_id } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.pins(channel_id).await {
                    Ok(pins) => {
                        let _ = ev.send(UiEvent::PinsLoaded { channel_id, pins });
                    }
                    Err(e) => {
                        // Empty list instead of an error toast: an inaccessible
                        // channel simply has no visible pins.
                        tracing::warn!("loading pins for channel {channel_id} failed: {e}");
                        let _ = ev.send(UiEvent::PinsLoaded {
                            channel_id,
                            pins: Vec::new(),
                        });
                    }
                }
            });
        }

        Command::JoinGuild { code } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.join_invite(&code).await;
                let _ = ev.send(UiEvent::JoinGuildResult(result));
            });
        }

        Command::LoadProfile { user_id, guild_id } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.user_profile(user_id, guild_id).await {
                    Ok(profile) => {
                        let _ = ev.send(UiEvent::ProfileLoaded {
                            user_id,
                            profile: Some(profile),
                        });
                    }
                    Err(e) => {
                        tracing::warn!("loading profile for user {user_id} failed: {e}");
                        let _ = ev.send(UiEvent::ProfileLoaded {
                            user_id,
                            profile: None,
                        });
                    }
                }
            });
        }

        Command::SetStatus { status, custom_status } => {
            // Gateway op 3 Presence Update — the exact payload the official
            // client sends when a status is picked from the account menu
            // (`{since: 0, activities: [...], status, afk: false}`), keeping
            // any custom status as a type-4 activity.
            if let Some(s) = session.as_ref() {
                let mut activities = Vec::new();
                if let Some(cs) = custom_status {
                    let mut act = json!({ "type": 4, "name": "Custom Status" });
                    if let Some(text) = cs.text.filter(|t| !t.is_empty()) {
                        act["state"] = json!(text);
                    }
                    if let Some(e) = cs.emoji {
                        act["emoji"] = json!({
                            "name": e.name,
                            "id": e.id,
                            "animated": e.animated,
                        });
                    }
                    activities.push(act);
                }
                let _ = s.gw_tx.send(json!({
                    "op": 3,
                    "d": {
                        "since": 0,
                        "activities": activities,
                        "status": status,
                        "afk": false,
                    }
                }));
            }
        }

        Command::VoiceStateUpdate {
            guild_id,
            channel_id,
            self_mute,
            self_deaf,
            self_video,
        } => {
            // Gateway op 4: `{guild_id: null, channel_id: dm_id, self_mute,
            // self_deaf, self_video}` starts a DM call (and rings the other
            // participants); `channel_id: null` disconnects. For guild calls
            // `guild_id` is included as a string.
            if let Some(s) = session.as_ref() {
                let _ = s.gw_tx.send(json!({
                    "op": 4,
                    "d": {
                        "guild_id": guild_id.map(|g| g.to_string()),
                        "channel_id": channel_id.map(|c| c.to_string()),
                        "self_mute": self_mute,
                        "self_deaf": self_deaf,
                        "self_video": self_video,
                        "self_stream": false,
                    }
                }));
            }
        }

        Command::CreateThread { channel_id, message_id, name } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.create_thread(channel_id, message_id, &name).await;
                if let Err(e) = &result {
                    tracing::warn!("creating thread in {channel_id} failed: {e}");
                }
                let _ = ev.send(UiEvent::ThreadCreated(result));
            });
        }

        Command::JoinThread { thread_id } => {
            let rest = rest.clone();
            tokio::spawn(async move {
                if let Err(e) = rest.join_thread(thread_id).await {
                    tracing::warn!("joining thread {thread_id} failed: {e}");
                }
            });
        }

        Command::LoadArchivedThreads { channel_id } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.archived_threads(channel_id).await {
                    Ok((threads, has_more)) => {
                        let _ = ev.send(UiEvent::ArchivedThreadsLoaded {
                            channel_id,
                            threads,
                            has_more,
                        });
                    }
                    Err(e) => {
                        tracing::warn!("loading archived threads for {channel_id} failed: {e}");
                        let _ = ev.send(UiEvent::ArchivedThreadsLoaded {
                            channel_id,
                            threads: Vec::new(),
                            has_more: false,
                        });
                    }
                }
            });
        }

        Command::LoadTrendingGifs { limit } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.gif_trending(limit).await;
                if let Err(e) = &result {
                    tracing::warn!("loading trending gifs failed: {e}");
                }
                let _ = ev.send(UiEvent::GifResults {
                    kind: aether_common::events::GifQueryKind::Trending,
                    query: String::new(),
                    result,
                });
            });
        }

        Command::SearchGifs { query, limit } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.gif_search(&query, limit).await;
                if let Err(e) = &result {
                    tracing::warn!("searching gifs for {query:?} failed: {e}");
                }
                let _ = ev.send(UiEvent::GifResults {
                    kind: aether_common::events::GifQueryKind::Search,
                    query,
                    result,
                });
            });
        }

        Command::GifSelected { id, query } => {
            let rest = rest.clone();
            tokio::spawn(async move {
                if let Err(e) = rest.gif_select(&id, &query).await {
                    tracing::warn!("reporting selected gif {id} failed: {e}");
                }
            });
        }

        Command::SendSticker { channel_id, sticker_id } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                match rest.send_sticker(channel_id, &sticker_id).await {
                    Ok(m) => {
                        let _ = ev.send(UiEvent::MessageCreated(m));
                    }
                    Err(e) => {
                        let _ = ev.send(UiEvent::Toast { kind: ToastKind::Error, text: e });
                    }
                }
            });
        }

        Command::LoadAccountStanding => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.account_standing().await;
                let _ = ev.send(UiEvent::AccountStandingLoaded { result });
            });
        }

        Command::LoadSessions => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.auth_sessions().await;
                let _ = ev.send(UiEvent::SessionsLoaded { result });
            });
        }

        Command::LogoutSessions { session_id_hashes } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = match rest.logout_sessions(&session_id_hashes).await {
                    Ok(()) => Ok(session_id_hashes),
                    Err(e) => Err(e),
                };
                let _ = ev.send(UiEvent::SessionsLoggedOut { result });
            });
        }

        Command::UpdateAccount {
            kind,
            username,
            email,
            email_token,
            password,
            new_password,
        } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let mut body = serde_json::Map::new();
                if let Some(v) = username {
                    body.insert("username".into(), json!(v));
                }
                if let Some(v) = email {
                    body.insert("email".into(), json!(v));
                }
                if let Some(v) = email_token {
                    body.insert("email_token".into(), json!(v));
                }
                if let Some(v) = password {
                    body.insert("password".into(), json!(v));
                }
                if let Some(v) = new_password {
                    body.insert("new_password".into(), json!(v));
                }
                let result = rest.update_account(&Value::Object(body)).await;
                if let Ok((_, Some(ref token))) = result {
                    // Discord rotates the bearer token after password/email
                    // changes; keep REST on the same session.
                    rest.set_token(Some(token.clone()));
                }
                let _ = ev.send(UiEvent::AccountUpdated { kind, result });
            });
        }

        Command::SendEmailCode => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.send_email_code().await;
                let _ = ev.send(UiEvent::EmailCodeSent(result));
            });
        }

        Command::VerifyEmailCode { code } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.verify_email_code(&code).await;
                let _ = ev.send(UiEvent::EmailCodeVerified(result));
            });
        }

        Command::RemoveAccount { password, delete } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.remove_account(&password, delete).await;
                let _ = ev.send(UiEvent::AccountRemoved { deleted: delete, result });
            });
        }

        Command::RequestDataHarvest { backends } => {
            let rest = rest.clone();
            let ev = ev.clone();
            tokio::spawn(async move {
                let result = rest.request_harvest(&backends).await;
                if let Err(e) = &result {
                    tracing::warn!("harvest request failed: {e}");
                }
                let _ = ev.send(UiEvent::DataHarvestUpdated { result });
            });
        }

        Command::Logout => {
            if let Some(s) = session.take() {
                s.shutdown();
            }
            rest.set_token(None);
            keyring::delete_token();
            let _ = ev.send(UiEvent::Gateway(GatewayState::Disconnected));
            let _ = ev.send(UiEvent::Toast {
                kind: ToastKind::Info,
                text: "Logged out".into(),
            });
        }
    }
}

/// Open the isolated WebView2 sign-in window and forward its captured token.
/// Shared by the "Sign in through the browser" link and the passkey fallback.
fn open_web_login(ev: &Sender<UiEvent>, inner_tx: &flume::Sender<Inner>) {
    let (token_tx, token_rx) = flume::unbounded::<String>();
    aether_auth::webview::open_login(token_tx);
    let _ = ev.send(UiEvent::Login(LoginEvent::WebOpened));
    let _ = ev.send(UiEvent::Login(LoginEvent::Busy(
        "Waiting for the browser sign-in window…".into(),
    )));
    let ev = ev.clone();
    let inner_tx = inner_tx.clone();
    tokio::spawn(async move {
        let mut token_seen = false;
        while let Ok(msg) = token_rx.recv_async().await {
            if let Some(text) = msg.strip_prefix("note:") {
                let _ = ev.send(UiEvent::Toast { kind: ToastKind::Info, text: text.to_string() });
            } else if let Some(diag) = msg.strip_prefix("diag:") {
                tracing::info!("[webview] {diag}");
            } else if let Some(detail) = msg.strip_prefix("webview-failed:") {
                let _ = ev.send(UiEvent::Login(LoginEvent::Failed(format!(
                    "Could not open the sign-in window: {detail}"
                ))));
                return;
            } else if let Some(tok) = msg.strip_prefix("token:") {
                if !token_seen {
                    token_seen = true;
                    finish_login(&ev, &inner_tx, tok.to_string());
                }
            }
        }
        let _ = ev.send(UiEvent::Login(LoginEvent::Failed(
            "Sign-in window was closed".into(),
        )));
    });
}

/// Shared tail of every successful login: persist token, notify UI, connect.
fn finish_login(ev: &Sender<UiEvent>, inner_tx: &flume::Sender<Inner>, token: String) {
    if let Err(e) = keyring::save_token(&token) {
        tracing::warn!("failed to store token in OS keyring: {e}");
    }
    let _ = ev.send(UiEvent::Login(LoginEvent::Success));
    let _ = ev.send(UiEvent::Toast {
        kind: ToastKind::Success,
        text: "Signed in".into(),
    });
    let _ = inner_tx.send(Inner::StartSession(token));
}
