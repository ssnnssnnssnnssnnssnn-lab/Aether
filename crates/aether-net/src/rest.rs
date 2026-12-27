//! Thin async REST client for the endpoints Aether actually uses.

use aether_models::{
    AuthSession, Channel, HarvestStatus, Message, Relationship, SafetyHub, User, UserProfile,
};
use aether_common::endpoints::{self, API_BASE};
use aether_common::events::{ForgotPasswordMethod, OutgoingFile, PollDraftAnswer};
pub use aether_common::events::PageAnswer;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::RwLock;

pub use base64::Engine as _;

/// Official web login/reset pages run on API v9; auth recovery endpoints and
/// the immediate password PATCH use the same version.
const AUTH_API_BASE: &str = "https://discord.com/api/v9";

pub struct RestClient {
    http: reqwest::Client,
    token: RwLock<Option<String>>,
}

#[derive(Debug)]
pub enum LoginOutcome {
    Token(String),
    MfaRequired { ticket: String },
    Failed(String),
}

/// Result of redeeming an emailed recovery link.
#[derive(Debug)]
pub enum ResetOutcome {
    LoggedIn(String),
    MfaRequired {
        token: String,
        ticket: String,
        methods: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetLinkKind {
    PasswordReset,
    OneTimeLogin,
}

#[derive(Deserialize)]
struct LoginResp {
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    mfa: bool,
    #[serde(default)]
    ticket: Option<String>,
    #[serde(default)]
    message: Option<String>,
}

impl RestClient {
    pub fn new() -> Self {
        // Match the official Discord web/desktop client's request fingerprint:
        // a browser User-Agent plus Discord's own client headers. Without
        // these, user-token requests to message/member endpoints come back as
        // 50001 Missing Access (and repeated calls can get the token reset).
        use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
        let mut headers = HeaderMap::new();
        let mut add = |name: &'static str, value: &str| {
            if let Ok(v) = HeaderValue::from_str(value) {
                headers.insert(HeaderName::from_static(name), v);
            }
        };
        add("user-agent", endpoints::USER_AGENT);
        add("x-super-properties", &endpoints::super_properties());
        add("x-installation-id", endpoints::installation_id());
        add("x-discord-locale", "en-US");
        add("x-discord-timezone", endpoints::local_timezone());
        add("x-debug-options", "bugReporterEnabled");
        add("accept", "*/*");
        add("accept-language", "en-US,en;q=0.9");
        add("referer", "https://discord.com/channels/@me");
        // Chrome client hints, consistent with USER_AGENT / BROWSER_VERSION.
        add("sec-ch-ua", &endpoints::sec_ch_ua());
        add("sec-ch-ua-mobile", "?0");
        add("sec-ch-ua-platform", "\"Windows\"");
        add("priority", "u=1, i");
        let http = reqwest::Client::builder()
            .default_headers(headers)
            .build()
            .expect("failed to build http client");
        Self {
            http,
            token: RwLock::new(None),
        }
    }

    /// Send a request, waiting out a single HTTP 429 (Retry-After) instead of
    /// surfacing an error the user might retry by hand (repeat requests are
    /// what trip Discord's anti-abuse limits).
    async fn send_with_retry(rb: reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
        let backup = rb.try_clone();
        let resp = rb.send().await.map_err(|e| e.to_string())?;
        if resp.status().as_u16() == 429 {
            let wait = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .unwrap_or(1.0)
                .clamp(0.2, 10.0);
            tracing::warn!("rate limited (429); retrying once after {wait:.1}s");
            tokio::time::sleep(std::time::Duration::from_secs_f32(wait)).await;
            if let Some(rb) = backup {
                return rb.send().await.map_err(|e| e.to_string());
            }
        }
        Ok(resp)
    }

    pub fn set_token(&self, token: Option<String>) {
        *self.token.write().unwrap() = token;
    }

    fn authed(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{API_BASE}{path}");
        let rb = self.http.request(method, url);
        match self.token.read().unwrap().as_deref() {
            Some(t) => rb.header("Authorization", t),
            None => rb,
        }
    }

    pub async fn get_json(&self, path: &str) -> Result<Value, String> {
        let resp = Self::send_with_retry(self.authed(reqwest::Method::GET, path)).await?;
        let result = error_for_status(resp).await;
        if let Err(e) = &result {
            tracing::warn!("GET {path} failed: {e}");
        }
        result
    }

    pub async fn post_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.post_json_ctx(path, body, None).await
    }

    /// POST with an optional `X-Context-Properties` location (the official
    /// client tells anti-abuse where an action was started from).
    pub async fn post_json_ctx(
        &self,
        path: &str,
        body: &Value,
        ctx_location: Option<&str>,
    ) -> Result<Value, String> {
        let mut rb = self
            .authed(reqwest::Method::POST, path)
            .header("Origin", endpoints::ORIGIN)
            .json(body);
        if let Some(loc) = ctx_location {
            rb = rb.header("X-Context-Properties", endpoints::context_properties(loc));
        }
        let resp = Self::send_with_retry(rb).await?;
        let result = error_for_status(resp).await;
        if let Err(e) = &result {
            tracing::warn!("POST {path} failed: {e}");
        }
        result
    }

    pub async fn put_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.put_json_ctx(path, body, None).await
    }

    pub async fn put_json_ctx(
        &self,
        path: &str,
        body: &Value,
        ctx_location: Option<&str>,
    ) -> Result<Value, String> {
        let mut rb = self
            .authed(reqwest::Method::PUT, path)
            .header("Origin", endpoints::ORIGIN)
            .json(body);
        if let Some(loc) = ctx_location {
            rb = rb.header("X-Context-Properties", endpoints::context_properties(loc));
        }
        let resp = Self::send_with_retry(rb).await?;
        let result = error_for_status(resp).await;
        if let Err(e) = &result {
            tracing::warn!("PUT {path} failed: {e}");
        }
        result
    }

    /// PUT with no request body (reactions: `PUT .../reactions/{emoji}/@me`).
    pub async fn put_empty(&self, path: &str) -> Result<Value, String> {
        let rb = self
            .authed(reqwest::Method::PUT, path)
            .header("Origin", endpoints::ORIGIN);
        let resp = Self::send_with_retry(rb).await?;
        let result = error_for_status(resp).await;
        if let Err(e) = &result {
            tracing::warn!("PUT {path} failed: {e}");
        }
        result
    }

    /// PATCH with a JSON body (account edits: `PATCH /users/@me`).
    pub async fn patch_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        let rb = self
            .authed(reqwest::Method::PATCH, path)
            .header("Origin", endpoints::ORIGIN)
            .json(body);
        let resp = Self::send_with_retry(rb).await?;
        let result = error_for_status(resp).await;
        if let Err(e) = &result {
            tracing::warn!("PATCH {path} failed: {e}");
        }
        result
    }

    /// `GET /safety-hub/@me` — Account Standing.
    pub async fn account_standing(&self) -> Result<SafetyHub, String> {
        let v = self.get_json("/safety-hub/@me").await?;
        serde_json::from_value(v).map_err(|e| format!("bad standing payload: {e}"))
    }

    /// `GET /auth/sessions` — logged-in devices.
    pub async fn auth_sessions(&self) -> Result<Vec<AuthSession>, String> {
        let v = self.get_json("/auth/sessions").await?;
        let sessions = v.get("user_sessions").cloned().unwrap_or(Value::Array(vec![]));
        serde_json::from_value(sessions).map_err(|e| format!("bad sessions payload: {e}"))
    }

    /// `POST /auth/sessions/logout` with `{session_id_hashes}`.
    pub async fn logout_sessions(&self, hashes: &[String]) -> Result<(), String> {
        if hashes.is_empty() {
            return Ok(());
        }
        self.post_json(
            "/auth/sessions/logout",
            &json!({ "session_id_hashes": hashes }),
        )
        .await
        .map(|_| ())
    }

    /// `PATCH /users/@me` — returns the updated user and a replacement token
    /// when Discord rotates it (password / email changes).
    pub async fn update_account(
        &self,
        body: &Value,
    ) -> Result<(User, Option<String>), String> {
        let mut v = self.patch_json("/users/@me", body).await?;
        let token = v
            .get("token")
            .and_then(Value::as_str)
            .map(str::to_string);
        if let Some(obj) = v.as_object_mut() {
            obj.remove("token");
        }
        let user: User = serde_json::from_value(v).map_err(|e| format!("bad user payload: {e}"))?;
        Ok((user, token))
    }

    /// `PUT /users/@me/email` — send the email-change verification code to
    /// the current email address.
    pub async fn send_email_code(&self) -> Result<(), String> {
        self.put_json("/users/@me/email", &json!({})).await.map(|_| ())
    }

    /// `POST /users/@me/email/verify-code` — exchange the code for an email
    /// token.
    pub async fn verify_email_code(&self, code: &str) -> Result<String, String> {
        let v = self
            .post_json("/users/@me/email/verify-code", &json!({ "code": code }))
            .await?;
        v.get("token")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "Discord did not return an email token".to_string())
    }

    /// `POST /users/@me/disable` or `/users/@me/delete` with the password.
    pub async fn remove_account(&self, password: &str, delete: bool) -> Result<(), String> {
        let path = if delete {
            "/users/@me/delete"
        } else {
            "/users/@me/disable"
        };
        self.post_json(path, &json!({ "password": password }))
            .await
            .map(|_| ())
    }

    /// `GET /users/@me/harvest` — current data-export status.
    pub async fn harvest_status(&self) -> Result<HarvestStatus, String> {
        let v = self.get_json("/users/@me/harvest").await?;
        serde_json::from_value(v).map_err(|e| format!("bad harvest payload: {e}"))
    }

    /// `POST /users/@me/harvest` — request a new data export.
    pub async fn request_harvest(&self, backends: &[String]) -> Result<HarvestStatus, String> {
        let v = self
            .post_json("/users/@me/harvest", &json!({ "backends": backends }))
            .await?;
        serde_json::from_value(v).map_err(|e| format!("bad harvest payload: {e}"))
    }

    pub async fn delete(&self, path: &str) -> Result<Value, String> {
        self.delete_ctx(path, None).await
    }

    pub async fn delete_ctx(&self, path: &str, ctx_location: Option<&str>) -> Result<Value, String> {
        let mut rb = self
            .authed(reqwest::Method::DELETE, path)
            .header("Origin", endpoints::ORIGIN);
        if let Some(loc) = ctx_location {
            rb = rb.header("X-Context-Properties", endpoints::context_properties(loc));
        }
        let resp = Self::send_with_retry(rb).await?;
        let result = error_for_status(resp).await;
        if let Err(e) = &result {
            tracing::warn!("DELETE {path} failed: {e}");
        }
        result
    }

    /// `POST /auth/login` — email/phone + password.
    pub async fn login(&self, login: &str, password: &str) -> Result<LoginOutcome, String> {
        #[derive(Serialize)]
        struct LoginReq<'a> {
            login: &'a str,
            password: &'a str,
            undelete: bool,
            // Optional fields must be omitted (like JSON.stringify drops
            // undefined values in the official client). Sending explicit
            // `null` here makes Discord reject the request with 50035
            // "Invalid Form Body".
            #[serde(skip_serializing_if = "Option::is_none")]
            login_source: Option<String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            gift_code_sku_id: Option<String>,
        }
        let resp = self
            .http
            .post(format!("{API_BASE}/auth/login"))
            .header("Origin", endpoints::ORIGIN)
            .header("Referer", endpoints::WEB_LOGIN_URL)
            .json(&LoginReq {
                login,
                password,
                undelete: false,
                login_source: None,
                gift_code_sku_id: None,
            })
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);

        let parsed: LoginResp = serde_json::from_value(body.clone()).unwrap_or(LoginResp {
            token: None,
            mfa: false,
            ticket: None,
            message: None,
        });

        // MFA challenge: `{mfa: true, ticket}` (HTTP 200 or 400 depending on
        // the account's factors). Handle it before treating missing token as
        // an error.
        if parsed.mfa {
            if let Some(ticket) = parsed.ticket {
                return Ok(LoginOutcome::MfaRequired { ticket });
            }
        }
        if let Some(t) = parsed.token {
            return Ok(LoginOutcome::Token(t));
        }
        if status.is_success() {
            return Ok(LoginOutcome::Failed(
                "Login succeeded but no token was returned".into(),
            ));
        }

        // Captcha challenge (400 with `captcha_key`). Aether cannot solve
        // hCaptcha inline; point the user at the embedded/browser login page.
        if body.get("captcha_key").is_some() {
            return Ok(LoginOutcome::Failed(
                "Discord asked for a captcha. Use \"Sign in with Discord's page (passkey, CAPTCHA)\" below."
                    .into(),
            ));
        }

        // Surface field-level validation errors instead of a bare
        // "Invalid Form Body" when Discord includes them.
        let msg = body["message"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("Login failed (HTTP {status})"));
        let details = discord_error_details(&body);
        if details.is_empty() {
            Ok(LoginOutcome::Failed(msg))
        } else {
            Ok(LoginOutcome::Failed(format!("{msg} ({})", details.join("; "))))
        }
    }

    /// `POST /auth/mfa/totp`.
    /// `POST /auth/forgot` with `{login}` - requests a recovery email for
    /// the account matching the login (email or phone). Uses the same API
    /// version (v9) and browser Origin/Referer as Discord's official web login
    /// page. Discord's response `method` says whether the email carries a
    /// standard reset link or a one-time login link (which may be additional).
    pub async fn forgot_password(&self, login: &str) -> Result<ForgotPasswordMethod, String> {
        let rb = self
            .http
            .post("https://discord.com/api/v9/auth/forgot")
            .header("Origin", endpoints::ORIGIN)
            .header("Referer", endpoints::WEB_LOGIN_URL)
            .json(&json!({ "login": login }));
        let resp = Self::send_with_retry(rb).await?;
        let body = error_for_status(resp).await?;
        Ok(match body["method"].as_str() {
            Some("one_time_login") => ForgotPasswordMethod::OneTimeLogin,
            _ => ForgotPasswordMethod::PasswordReset,
        })
    }

    /// The account's Discord server order. Official `SortedGuildStore` reads
    /// `PreloadedUserSettings.guild_folders` (`GET /users/@me/settings-proto/1`,
    /// field 14): folders in display order flattened to their `guild_ids`,
    /// ignoring guilds in folders that no longer exist. Falls back to the
    /// legacy `/users/@me/settings` `guild_folders` JSON when needed.
    pub async fn guild_order(&self) -> Result<Vec<u64>, String> {
        if let Ok(v) = self.get_json("/users/@me/settings-proto/1").await {
            if let Some(encoded) = v.get("settings").and_then(Value::as_str) {
                if let Ok(order) = parse_guild_order_proto_b64(encoded) {
                    if !order.is_empty() {
                        return Ok(order);
                    }
                }
            }
        }
        let v = self.get_json("/users/@me/settings").await?;
        let mut order = Vec::new();
        if let Some(folders) = v.get("guild_folders").and_then(Value::as_array) {
            for folder in folders {
                if let Some(ids) = folder.get("guild_ids").and_then(Value::as_array) {
                    for id in ids {
                        if let Some(gid) = id
                            .as_str()
                            .and_then(|s| s.parse::<u64>().ok())
                            .or_else(|| id.as_u64())
                        {
                            order.push(gid);
                        }
                    }
                }
            }
        }
        Ok(order)
    }

    /// Most-used reaction emojis from Discord's `FrecencyUserSettings`
    /// (`GET /users/@me/settings-proto/2`, `emoji_reaction_frecency` field 13).
    pub async fn reaction_frecency(&self) -> Result<Vec<(String, f64, u32)>, String> {
        let v = self.get_json("/users/@me/settings-proto/2").await?;
        let Some(encoded) = v.get("settings").and_then(Value::as_str) else {
            return Ok(Vec::new());
        };
        parse_reaction_frecency_proto_b64(encoded)
    }

    /// Redeem an emailed recovery link and set a new password entirely inside
    /// Aether:
    /// - `https://discord.com/reset#token=...` → `POST /auth/reset`
    /// - `https://discord.com/login/one-time?token=...` → `POST
    ///   /auth/one-time-login` followed by `PATCH /users/@me` to set the
    ///   password (Discord treats `password` as setting it for a passwordless
    ///   account).
    /// Raw tokens are accepted too (treated as a password-reset token).
    pub async fn reset_password_with_link(
        &self,
        link: &str,
        new_password: &str,
    ) -> Result<ResetOutcome, String> {
        let cleaned = normalize_link_text(link);
        // Prefer a real recovery URL found in the pasted text. This handles
        // both a single link and a whole copied email (which often contains a
        // standard Reset Password link plus a one-time login link). A direct
        // link is recognized only when the Discord recovery domain is the URL
        // itself, not an encoded/embedded target inside a tracking URL.
        let direct = prefer_reset_link(find_recovery_candidates(&cleaned));
        let (kind, token) = if let Some(found) = direct {
            found
        } else if let Some(url) = extract_http_url(&cleaned) {
            // Email clients often wrap links in click-tracking or safe-link
            // URLs; follow redirects / unwrap the wrapper to get the token.
            self.resolve_email_link(&url).await?
        } else {
            parse_reset_link(&cleaned)?
        };
        match kind {
            ResetLinkKind::PasswordReset => self
                .reset_password(&token, new_password)
                .await
                .map_err(|e| format!("Password reset failed: {e}")),
            ResetLinkKind::OneTimeLogin => {
                let auth_token = self
                    .one_time_login(&token)
                    .await
                    .map_err(|e| format!("One-time login failed: {e}"))?;
                let token = self
                    .set_password_with_token(&auth_token, new_password)
                    .await
                    .map_err(|e| {
                        format!(
                            "Setting new password failed: {e} (if this account already has a password, paste the Reset Password link from the email instead)"
                        )
                    })?;
                Ok(ResetOutcome::LoggedIn(token))
            }
        }
    }

    /// Resolve a Discord email click-tracking/safe-link URL to its recovery
    /// token and kind.
    async fn resolve_email_link(
        &self,
        link: &str,
    ) -> Result<(ResetLinkKind, String), String> {
        let parsed = url::Url::parse(link).ok();
        let host = parsed
            .as_ref()
            .and_then(|u| u.host_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let host_ok = host == "discord.com"
            || host.ends_with(".discord.com")
            || host == "discordapp.com"
            || host.ends_with(".discordapp.com");
        if !host_ok {
            // Gmail/Outlook and other mail providers wrap links in their own
            // redirector with the target in a query parameter. Unwrap that
            // without fetching the third-party page.
            if let Some(parsed) = parsed.as_ref() {
                for (k, v) in parsed.query_pairs() {
                    let key = k.to_ascii_lowercase();
                    if !matches!(
                        key.as_str(),
                        "url" | "q" | "u" | "target" | "redirect" | "redirect_to"
                            | "dest" | "to" | "link" | "href"
                    ) {
                        continue;
                    }
                    let v = v.trim().to_string();
                    let lower = v.to_ascii_lowercase();
                    if (lower.starts_with("http://")
                        || lower.starts_with("https://")
                        || lower.starts_with("discord://"))
                        && !find_recovery_candidates(&normalize_link_text(&v)).is_empty()
                    {
                        return parse_reset_link(&v);
                    }
                }
            }
            return Err("That link is not a Discord recovery link".into());
        }
        let rb = self
            .http
            .get(link)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8");
        let resp = Self::send_with_retry(rb).await?;
        let final_url = resp.url().to_string();
        if let Some(found) = prefer_reset_link(find_recovery_candidates(&normalize_link_text(
            &final_url,
        ))) {
            return Ok(found);
        }
        let body = resp.text().await.unwrap_or_default();
        let body = normalize_link_text(&body);
        if let Some(found) = prefer_reset_link(find_recovery_candidates(&body)) {
            return Ok(found);
        }
        let unescaped = body.replace("\\/", "/");
        if let Some(found) = prefer_reset_link(find_recovery_candidates(&unescaped)) {
            return Ok(found);
        }
        Err("Could not find a recovery token in that link; paste the full link from the email (or click it once in your browser and copy the address bar URL).".into())
    }

    /// `POST /auth/reset` with `{token, password, source}`. Returns a new
    /// session token, or an MFA challenge (`ticket` + supported methods).
    pub async fn reset_password(
        &self,
        token: &str,
        new_password: &str,
    ) -> Result<ResetOutcome, String> {
        let rb = self
            .http
            .post(format!("{AUTH_API_BASE}/auth/reset"))
            .header("Origin", endpoints::ORIGIN)
            .header("Referer", "https://discord.com/reset")
            .json(&json!({
                "token": token,
                "password": new_password,
                "source": "/reset",
            }));
        let resp = Self::send_with_retry(rb).await?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            tracing::warn!("POST {AUTH_API_BASE}/auth/reset failed: HTTP {status}, body={body}");
            return Err(format_discord_error(status, &body));
        }
        if let Some(tok) = body["token"].as_str().filter(|t| !t.is_empty()) {
            return Ok(ResetOutcome::LoggedIn(tok.to_string()));
        }
        if body["mfa"].as_bool() == Some(true) {
            let ticket = body["ticket"].as_str().unwrap_or("").to_string();
            let mut methods = Vec::new();
            for name in ["totp", "backup", "sms", "webauthn"] {
                if body[name].as_bool() == Some(true) {
                    methods.push(name.to_string());
                }
            }
            if !methods.contains(&"totp".to_string()) && !methods.contains(&"backup".to_string()) {
                if methods.is_empty() {
                    methods.push("totp".into());
                    methods.push("backup".into());
                }
            }
            return Ok(ResetOutcome::MfaRequired {
                token: token.to_string(),
                ticket,
                methods,
            });
        }
        Err("Discord did not return an authentication token".into())
    }

    /// Finish an MFA-protected `/auth/reset` with the authenticator/backup
    /// code entered in Aether.
    pub async fn submit_reset_mfa(
        &self,
        token: &str,
        new_password: &str,
        ticket: &str,
        code: &str,
        method: &str,
    ) -> Result<String, String> {
        let rb = self
            .http
            .post(format!("{AUTH_API_BASE}/auth/reset"))
            .header("Origin", endpoints::ORIGIN)
            .header("Referer", "https://discord.com/reset")
            .json(&json!({
                "token": token,
                "password": new_password,
                "source": "/reset",
                "ticket": ticket,
                "code": code,
                "method": method,
            }));
        let resp = Self::send_with_retry(rb).await?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            return Err(format_discord_error(status, &body));
        }
        body["token"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .ok_or_else(|| "Discord did not return an authentication token".into())
    }

    /// `POST /auth/one-time-login` with the ticket from an emailed one-time
    /// login link.
    pub async fn one_time_login(&self, ticket: &str) -> Result<String, String> {
        let rb = self
            .http
            .post(format!("{AUTH_API_BASE}/auth/one-time-login"))
            .header("Origin", endpoints::ORIGIN)
            .header("Referer", endpoints::WEB_LOGIN_URL)
            .json(&json!({ "ticket": ticket }));
        let resp = Self::send_with_retry(rb).await?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            tracing::warn!(
                "POST {AUTH_API_BASE}/auth/one-time-login failed: HTTP {status}, body={body}, ticket_len={}, ticket_parts={}",
                ticket.len(),
                ticket.split('.').count()
            );
            return Err(map_one_time_login_error(status, &body));
        }
        body["token"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .ok_or_else(|| "Discord did not return an authentication token".into())
    }

    /// Set a password immediately after a one-time login. For passwordless
    /// accounts Discord's `PATCH /users/@me` treats `password` as setting the
    /// initial password; if the account already has a password, Discord
    /// requires the current password (so the standard reset link must be used).
    async fn set_password_with_token(
        &self,
        auth_token: &str,
        new_password: &str,
    ) -> Result<String, String> {
        let rb = self
            .http
            .patch(format!("{AUTH_API_BASE}/users/@me"))
            .header("Authorization", auth_token)
            .header("Origin", endpoints::ORIGIN)
            .header("Referer", "https://discord.com/channels/@me")
            .json(&json!({ "password": new_password }));
        let resp = Self::send_with_retry(rb).await?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            tracing::warn!(
                "PATCH {AUTH_API_BASE}/users/@me password update failed: HTTP {status}, body={body}"
            );
            return Err(format_discord_error(status, &body));
        }
        Ok(body["token"]
            .as_str()
            .filter(|t| !t.is_empty())
            .unwrap_or(auth_token)
            .to_string())
    }

    pub async fn totp(&self, code: &str, ticket: &str) -> Result<String, String> {
        let resp = self
            .http
            .post(format!("{API_BASE}/auth/mfa/totp"))
            .header("Origin", endpoints::ORIGIN)
            .header("Referer", endpoints::WEB_LOGIN_URL)
            .json(&json!({ "code": code, "ticket": ticket }))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let body = error_for_status(resp).await?;
        body["token"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| "mfa response did not contain a token".into())
    }

    pub async fn messages(
        &self,
        channel_id: u64,
        before: Option<u64>,
        limit: u32,
    ) -> Result<Vec<Message>, String> {
        let mut path = format!("/channels/{channel_id}/messages?limit={limit}");
        if let Some(b) = before {
            path.push_str(&format!("&before={b}"));
        }
        let body = self.get_json(&path).await?;
        serde_json::from_value(body).map_err(|e| format!("bad messages payload: {e}"))
    }

    pub async fn send_message(
        &self,
        channel_id: u64,
        content: &str,
        reply_to: Option<u64>,
    ) -> Result<Message, String> {
        // Discord's `nonce` is echoed back in MESSAGE_CREATE and must be at
        // most 25 characters. A nanosecond timestamp is 19 digits, so it fits;
        // the old `aether-<nanos>` prefix pushed it to 26 and every send was
        // rejected with 50035 "Invalid Form Body".
        let nonce = chrono::Utc::now()
            .timestamp_nanos_opt()
            .unwrap_or(0)
            .to_string();
        let mut payload = json!({ "content": content, "nonce": nonce, "tts": false });
        if let Some(reply_id) = reply_to {
            // Same shape the official client sends for replies.
            payload["message_reference"] = json!({
                "message_id": reply_id.to_string(),
                "channel_id": channel_id.to_string(),
                "fail_if_not_exists": false,
            });
        }
        let body = self
            .post_json(&format!("/channels/{channel_id}/messages"), &payload)
            .await?;
        serde_json::from_value(body).map_err(|e| format!("bad message payload: {e}"))
    }

    /// Send a message with attached local files using Discord's
    /// `multipart/form-data` convention: a `payload_json` field carrying the
    /// message body (incl. `attachments` metadata with 0-based `id`s) and one
    /// `files[n]` field per attachment.
    pub async fn send_message_with_files(
        &self,
        channel_id: u64,
        content: &str,
        reply_to: Option<u64>,
        files: &[OutgoingFile],
    ) -> Result<Message, String> {
        if files.is_empty() {
            return self.send_message(channel_id, content, reply_to).await;
        }
        let nonce = chrono::Utc::now()
            .timestamp_nanos_opt()
            .unwrap_or(0)
            .to_string();
        let mut payload = json!({ "content": content, "nonce": nonce, "tts": false });
        if let Some(reply_id) = reply_to {
            payload["message_reference"] = json!({
                "message_id": reply_id.to_string(),
                "channel_id": channel_id.to_string(),
                "fail_if_not_exists": false,
            });
        }
        payload["attachments"] = Value::Array(
            files
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    json!({
                        "id": i,
                        "filename": f.filename,
                        "description": Value::Null,
                    })
                })
                .collect(),
        );

        let mut loaded: Vec<(String, String, Vec<u8>)> = Vec::with_capacity(files.len());
        for f in files {
            let path = f.path.clone();
            let display = f.filename.clone();
            let bytes = match tokio::task::spawn_blocking(move || std::fs::read(&path)).await {
                Ok(Ok(bytes)) => bytes,
                Ok(Err(e)) => return Err(format!("Failed to read {display}: {e}")),
                Err(e) => return Err(format!("Failed to read {display}: {e}")),
            };
            loaded.push((f.filename.clone(), upload_content_type(f), bytes));
        }
        let parts: Vec<(&str, &str, &[u8])> = loaded
            .iter()
            .map(|(name, ct, bytes)| (name.as_str(), ct.as_str(), bytes.as_slice()))
            .collect();
        let total_bytes: usize = loaded.iter().map(|f| f.2.len()).sum();
        let boundary = format!("----AetherBoundary{nonce}{:x}", total_bytes);
        let body = build_message_multipart_body(&payload, &boundary, &parts);
        let rb = self
            .authed(
                reqwest::Method::POST,
                &format!("/channels/{channel_id}/messages"),
            )
            .header("Origin", endpoints::ORIGIN)
            .header(
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(body);
        let resp = Self::send_with_retry(rb).await?;
        let result = error_for_status(resp).await;
        if let Err(e) = &result {
            tracing::warn!("POST /channels/{channel_id}/messages (upload) failed: {e}");
        }
        let body = result?;
        serde_json::from_value(body).map_err(|e| format!("bad message payload: {e}"))
    }

    /// Delete a message (own messages in guilds/DMs).
    pub async fn delete_message(&self, channel_id: u64, message_id: u64) -> Result<(), String> {
        self.delete(&format!("/channels/{channel_id}/messages/{message_id}"))
            .await
            .map(|_| ())
    }

    /// Edit one of our own messages (`PATCH /channels/{id}/messages/{mid}`).
    pub async fn edit_message(
        &self,
        channel_id: u64,
        message_id: u64,
        content: &str,
    ) -> Result<Message, String> {
        let body = self
            .patch_json(
                &format!("/channels/{channel_id}/messages/{message_id}"),
                &json!({ "content": content }),
            )
            .await?;
        serde_json::from_value(body).map_err(|e| format!("bad message payload: {e}"))
    }

    /// Messages around a specific message id (official jump-to-message uses
    /// `around=<id>&limit=50`).
    pub async fn messages_around(
        &self,
        channel_id: u64,
        message_id: u64,
    ) -> Result<Vec<Message>, String> {
        let path = format!("/channels/{channel_id}/messages?around={message_id}&limit=50");
        let body = self.get_json(&path).await?;
        serde_json::from_value(body).map_err(|e| format!("bad messages payload: {e}"))
    }

    /// Pin/unpin a message (`PUT`/`DELETE /channels/{id}/pins/{mid}`).
    pub async fn set_pinned(
        &self,
        channel_id: u64,
        message_id: u64,
        pinned: bool,
    ) -> Result<(), String> {
        let path = format!("/channels/{channel_id}/pins/{message_id}");
        if pinned {
            self.put_json(&path, &json!({})).await.map(|_| ())
        } else {
            self.delete(&path).await.map(|_| ())
        }
    }

    /// Create a poll message (`POST /channels/{id}/messages` with the official
    /// `poll` object: question, answers, allow_multiselect, duration hours and
    /// layout_type; content is empty like `sendPollMessage`).
    pub async fn send_poll(
        &self,
        channel_id: u64,
        question: &str,
        answers: &[PollDraftAnswer],
        allow_multiselect: bool,
        duration: u32,
    ) -> Result<Message, String> {
        let nonce = chrono::Utc::now()
            .timestamp_nanos_opt()
            .unwrap_or(0)
            .to_string();
        let answers_json: Vec<Value> = answers
            .iter()
            .filter_map(|a| {
                let text = a.text.trim();
                if text.is_empty() {
                    return None;
                }
                let mut media = serde_json::Map::new();
                media.insert("text".into(), json!(text));
                if let Some(emoji) = a.emoji.as_deref().filter(|e| !e.is_empty()) {
                    media.insert("emoji".into(), json!({ "name": emoji }));
                }
                Some(json!({ "poll_media": Value::Object(media) }))
            })
            .collect();
        let payload = json!({
            "content": "",
            "tts": false,
            "poll": {
                "question": { "text": question.trim() },
                "answers": answers_json,
                "allow_multiselect": allow_multiselect,
                "duration": duration,
                "layout_type": 1,
            },
            "nonce": nonce,
        });
        let body = self
            .post_json_ctx(
                &format!("/channels/{channel_id}/messages"),
                &payload,
                Some("poll_creation"),
            )
            .await?;
        serde_json::from_value(body).map_err(|e| format!("bad message payload: {e}"))
    }

    /// Submit or replace our vote on a poll
    /// (`PUT /channels/{cid}/polls/{mid}/answers/@me` with `{answer_ids}`).
    pub async fn set_poll_vote(
        &self,
        channel_id: u64,
        message_id: u64,
        answer_ids: &[u32],
    ) -> Result<(), String> {
        self.put_json(
            &format!("/channels/{channel_id}/polls/{message_id}/answers/@me"),
            &json!({ "answer_ids": answer_ids }),
        )
        .await
        .map(|_| ())
    }

    /// End a poll early (`POST /channels/{cid}/polls/{mid}/expire`).
    pub async fn expire_poll(&self, channel_id: u64, message_id: u64) -> Result<(), String> {
        self.post_json(
            &format!("/channels/{channel_id}/polls/{message_id}/expire"),
            &json!({}),
        )
        .await
        .map(|_| ())
    }

    /// Send a sticker message (`POST /channels/{id}/messages` with
    /// `sticker_ids` — the same payload the official client sends).
    pub async fn send_sticker(&self, channel_id: u64, sticker_id: &str) -> Result<Message, String> {
        let nonce = chrono::Utc::now()
            .timestamp_nanos_opt()
            .unwrap_or(0)
            .to_string();
        let payload = json!({
            "sticker_ids": [sticker_id],
            "nonce": nonce,
            "tts": false,
        });
        let body = self
            .post_json(&format!("/channels/{channel_id}/messages"), &payload)
            .await?;
        serde_json::from_value(body).map_err(|e| format!("bad message payload: {e}"))
    }

    /// Trending GIFs (`GET /gifs/trending-gifs`) — the exact query the
    /// official client sends (`media_format`, `locale`, `limit`).
    pub async fn gif_trending(&self, limit: u32) -> Result<Vec<aether_common::events::GifItem>, String> {
        let path = format!(
            "{}?media_format=webm&locale=en-US&limit={limit}",
            endpoints::GIFS_TRENDING_GIFS
        );
        let rb = self.authed(reqwest::Method::GET, &path);
        let resp = Self::send_with_retry(rb).await?;
        let body = error_for_status(resp).await?;
        parse_gif_items(body)
    }

    /// Search GIFs (`GET /gifs/search`).
    pub async fn gif_search(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<aether_common::events::GifItem>, String> {
        let path = format!(
            "{}?q={}&media_format=webm&locale=en-US&limit={limit}",
            endpoints::GIFS_SEARCH,
            query_encode(query)
        );
        let rb = self.authed(reqwest::Method::GET, &path);
        let resp = Self::send_with_retry(rb).await?;
        let body = error_for_status(resp).await?;
        parse_gif_items(body)
    }

    /// Report a selected GIF (`POST /gifs/select`), matching the official
    /// client's `{id, q}` body. Fire-and-forget; errors only logged.
    pub async fn gif_select(&self, id: &str, q: &str) -> Result<(), String> {
        let rb = self
            .authed(reqwest::Method::POST, endpoints::GIFS_SELECT)
            .header("Origin", endpoints::ORIGIN)
            .json(&json!({ "id": id, "q": q }));
        let resp = Self::send_with_retry(rb).await?;
        error_for_status(resp).await.map(|_| ())
    }

    /// Create a thread. With `message_id` the thread is started from that
    /// message (`POST /channels/{c}/messages/{m}/threads`), otherwise a
    /// standalone public thread is created (`POST /channels/{c}/threads`,
    /// type 11, 1 day auto-archive — the same calls the official client makes).
    pub async fn create_thread(
        &self,
        channel_id: u64,
        message_id: Option<u64>,
        name: &str,
    ) -> Result<Channel, String> {
        let (path, payload) = match message_id {
            Some(mid) => (
                format!("/channels/{channel_id}/messages/{mid}/threads"),
                json!({ "name": name, "auto_archive_duration": 1440 }),
            ),
            None => (
                format!("/channels/{channel_id}/threads"),
                json!({ "name": name, "type": 11, "auto_archive_duration": 1440, "invitable": false }),
            ),
        };
        let body = self.post_json(&path, &payload).await?;
        serde_json::from_value(body).map_err(|e| format!("bad thread payload: {e}"))
    }

    /// Join a thread so it appears in the sidebar / gets push events:
    /// `PUT /channels/{thread_id}/thread-members/@me` (204 No Content).
    pub async fn join_thread(&self, thread_id: u64) -> Result<(), String> {
        self.put_empty(&format!("/channels/{thread_id}/thread-members/@me"))
            .await
            .map(|_| ())
    }

    /// Archived public threads of a channel
    /// (`GET /channels/{id}/threads/archived/public`).
    pub async fn archived_threads(&self, channel_id: u64) -> Result<(Vec<Channel>, bool), String> {
        let body = self
            .get_json(&format!("/channels/{channel_id}/threads/archived/public?limit=50"))
            .await?;
        let threads: Vec<Channel> = serde_json::from_value(body["threads"].clone())
            .map_err(|e| format!("bad archived threads payload: {e}"))?;
        let has_more = body["has_more"].as_bool().unwrap_or(false);
        Ok((threads, has_more))
    }

    pub async fn add_reaction(
        &self,
        channel_id: u64,
        message_id: u64,
        emoji: &str,
    ) -> Result<(), String> {
        self.put_empty(&format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}/@me",
            encode_emoji(emoji)
        ))
        .await
        .map(|_| ())
    }

    pub async fn remove_reaction(
        &self,
        channel_id: u64,
        message_id: u64,
        emoji: &str,
    ) -> Result<(), String> {
        self.delete(&format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}/@me",
            encode_emoji(emoji)
        ))
        .await
        .map(|_| ())
    }

    /// Friend / blocked / pending-request list.
    pub async fn relationships(&self) -> Result<Vec<Relationship>, String> {
        let body = self.get_json("/users/@me/relationships").await?;
        serde_json::from_value(body).map_err(|e| format!("bad relationships payload: {e}"))
    }

    /// Send a friend request by username (`POST /users/@me/relationships`).
    /// Sent with `X-Context-Properties: {"location":"Add Friend"}` exactly
    /// like the official Add Friend form.
    pub async fn add_friend(&self, username: &str) -> Result<(), String> {
        self.post_json_ctx(
            "/users/@me/relationships",
            &json!({ "username": username, "discriminator": Value::Null }),
            Some("Add Friend"),
        )
        .await
        .map(|_| ())
    }

    /// Accept an incoming friend request (`PUT /users/@me/relationships/{id}`).
    pub async fn accept_friend(&self, user_id: u64) -> Result<(), String> {
        self.put_json_ctx(
            &format!("/users/@me/relationships/{user_id}"),
            &json!({ "confirm_stranger_request": true }),
            Some("Friends"),
        )
        .await
        .map(|_| ())
    }

    /// Remove a friend / cancel or ignore a request / unblock.
    pub async fn remove_relationship(&self, user_id: u64) -> Result<(), String> {
        self.delete_ctx(
            &format!("/users/@me/relationships/{user_id}"),
            Some("Friends"),
        )
        .await
        .map(|_| ())
    }

    /// Open (create or fetch) the DM channel with a user.
    pub async fn open_dm(&self, user_id: u64) -> Result<Channel, String> {
        let body = self
            .post_json(
                "/users/@me/channels",
                &json!({ "recipient_id": user_id.to_string() }),
            )
            .await?;
        serde_json::from_value(body).map_err(|e| format!("bad dm payload: {e}"))
    }

    pub async fn pins(&self, channel_id: u64) -> Result<Vec<Message>, String> {
        let body = self.get_json(&format!("/channels/{channel_id}/pins")).await?;
        serde_json::from_value(body).map_err(|e| format!("bad pins payload: {e}"))
    }

    /// Full user profile (bio, pronouns, banner, mutuals, connections) — the
    /// same endpoint the official client calls when opening a profile.
    pub async fn user_profile(
        &self,
        user_id: u64,
        guild_id: Option<u64>,
    ) -> Result<UserProfile, String> {
        let mut path = format!(
            "/users/{user_id}/profile?with_mutual_guilds=true&with_mutual_friends=true&with_mutual_friends_count=true"
        );
        if let Some(gid) = guild_id {
            path.push_str(&format!("&guild_id={gid}"));
        }
        let body = self.get_json(&path).await?;
        serde_json::from_value(body).map_err(|e| format!("bad profile payload: {e}"))
    }

    /// Accept an invite (`POST /invites/{code}`); returns the guild name.
    pub async fn join_invite(&self, code: &str) -> Result<String, String> {
        let body = self
            .post_json_ctx(&format!("/invites/{code}"), &json!({}), Some("Join Guild"))
            .await?;
        Ok(body["guild"]["name"].as_str().unwrap_or("the server").to_string())
    }

    pub async fn dm_channels(&self) -> Result<Vec<Channel>, String> {
        let body = self.get_json("/users/@me/channels").await?;
        serde_json::from_value(body).map_err(|e| format!("bad dm payload: {e}"))
    }

    /// Relay one request from the embedded login page to Discord's API as the
    /// client itself (RustCord's `page_request`): one connection, one identity,
    /// the page's own headers on top. Only `https://discord.com/api/vN/...`
    /// is ever allowed.
    ///
    /// Returns the answer to give the page (with a sign-in's `token` field
    /// stripped, since the token goes to the client, never the page) together
    /// with the token itself when the answer carried one.
    pub async fn page_request(
        &self,
        method: &str,
        url: &str,
        headers: &[(String, String)],
        body: Option<&str>,
    ) -> Result<(PageAnswer, Option<String>), String> {
        let target = discord_api_url(url).ok_or_else(|| "not a Discord API address".to_string())?;

        let method = reqwest::Method::from_bytes(method.to_ascii_uppercase().as_bytes())
            .map_err(|_| format!("bad method {method}"))?;

        let mut builder = self
            .http
            .request(method, target.as_str())
            .header("Origin", endpoints::ORIGIN)
            .header("X-Discord-Locale", "en-US")
            .header("X-Discord-Timezone", "Etc/UTC");
        for (name, value) in headers {
            let lower = name.to_ascii_lowercase();
            if lower == "authorization" {
                // The page never sends a login: it would change hands.
                continue;
            }
            if lower.starts_with("sec-")
                || lower.starts_with("proxy-")
                || matches!(
                    lower.as_str(),
                    "host"
                        | "connection"
                        | "content-length"
                        | "cookie"
                        | "user-agent"
                        | "origin"
                        | "referer"
                        | "accept-encoding"
                        | "accept-language"
                        | "accept-charset"
                        | "te"
                        | "trailer"
                        | "transfer-encoding"
                        | "upgrade"
                        | "via"
                        | "keep-alive"
                        | "expect"
                        | "date"
                        | "dnt"
                        | "priority"
                        | "access-control-request-headers"
                        | "access-control-request-method"
                        | "x-super-properties"
                )
            {
                continue;
            }
            builder = builder.header(name.as_str(), value.as_str());
        }
        if let Some(body) = body {
            builder = builder.header("Content-Type", "application/json");
            builder = builder.body(body.to_string());
        }

        let resp = builder.send().await.map_err(|e| e.to_string())?;
        let status = resp.status();
        let status_text = status
            .canonical_reason()
            .unwrap_or("")
            .to_string();

        let mut out_headers: Vec<(String, String)> = Vec::new();
        for (name, value) in resp.headers() {
            let name = name.as_str().to_ascii_lowercase();
            if matches!(name.as_str(), "set-cookie" | "set-cookie2" | "content-encoding" | "content-length" | "transfer-encoding") {
                continue;
            }
            if let Ok(v) = value.to_str() {
                out_headers.push((name, v.to_string()));
            }
        }

        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        let (body, base64, token) = match String::from_utf8(bytes.to_vec()) {
            Ok(text) => {
                let token = extract_token(&text);
                let stripped = match token {
                    Some(_) => strip_token(&text),
                    None => text,
                };
                (stripped, false, token)
            }
            Err(_) => (
                base64::engine::general_purpose::STANDARD.encode(&bytes),
                true,
                None,
            ),
        };

        Ok((
            PageAnswer {
                id: String::new(),
                error: false,
                held: false,
                status: status.as_u16(),
                status_text,
                headers: out_headers,
                body,
                base64,
            },
            token,
        ))
    }
}

/// Strict Discord API address check: `https://discord.com/api/v<digits>/...`.
fn discord_api_url(url: &str) -> Option<String> {
    let u = reqwest::Url::parse(url).ok()?;
    let version = u.path().strip_prefix("/api/v")?;
    let digits = version.find('/')?;
    let plain = u.scheme() == "https"
        && u.host_str() == Some("discord.com")
        && u.port().is_none()
        && u.username().is_empty()
        && u.password().is_none();
    (plain && digits > 0 && version[..digits].bytes().all(|b| b.is_ascii_digit())).then(
        || u.to_string(),
    )
}

/// The token a sign-in answer carries (only from sign-in routes).
fn extract_token(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body).ok()?;
    let token = v.get("token")?.as_str()?;
    (16..=2048).contains(&token.len())
        .then(|| token.to_string())
        .filter(|t| !t.contains(char::is_whitespace))
}

/// Remove the token from a sign-in answer before the page sees it.
fn strip_token(body: &str) -> String {
    match serde_json::from_str::<Value>(body) {
        Ok(Value::Object(mut map)) => {
            map.remove("token");
            Value::Object(map).to_string()
        }
        _ => body.to_string(),
    }
}

impl Default for RestClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Percent-encode an emoji for the reactions route: unicode emojis become
/// UTF-8 percent-encoded, custom `name:id` emojis keep letters/digits/`:`.
fn encode_emoji(emoji: &str) -> String {
    let mut out = String::new();
    for b in emoji.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// RFC 3986 query-component encoding (unreserved characters pass through).
fn query_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

#[derive(Deserialize)]
struct GifApiItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    gif_src: String,
    #[serde(default)]
    src: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    title: String,
}

/// Ensure a media URL from the GIF API is absolute (`reqwest` needs a scheme;
/// the official client strips `https:` for `<img>`/`<video>` tags).
fn absolute_media_url(u: String) -> String {
    if u.starts_with("//") {
        format!("https:{u}")
    } else {
        u
    }
}

/// Parse the official `{width, height, src, gif_src, url, id, title}` GIF
/// array. With `media_format=webm`, `src` is the `.webm` video and `gif_src`
/// is the animated `.webp` still used by Aether's image decoder.
fn parse_gif_items(body: Value) -> Result<Vec<aether_common::events::GifItem>, String> {
    let raw: Vec<GifApiItem> =
        serde_json::from_value(body).map_err(|e| format!("bad gifs payload: {e}"))?;
    Ok(raw
        .into_iter()
        .map(|g| aether_common::events::GifItem {
            id: g.id,
            url: g.url,
            gif_src: absolute_media_url(g.gif_src),
            src: absolute_media_url(g.src),
            width: g.width,
            height: g.height,
            title: g.title,
        })
        .collect())
}

fn format_discord_error(status: reqwest::StatusCode, body: &Value) -> String {
    let msg = body["message"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| format!("HTTP {status}"));
    let details = discord_error_details(body);
    if details.is_empty() {
        msg
    } else {
        format!("{msg} ({})", details.join("; "))
    }
}

/// Discord returns `404: Not Found` (or code 20049) from
/// `/auth/one-time-login` when a ticket is expired, already consumed, or
/// malformed; a fresh, never-opened recovery email is required.
fn map_one_time_login_error(status: reqwest::StatusCode, body: &Value) -> String {
    let code = body.get("code").and_then(Value::as_i64);
    if status.as_u16() == 404 || code == Some(20049) {
        "this link is expired, already used, or invalid. Request a fresh recovery email, then paste its Reset Password link (https://discord.com/reset#token=...). One-time links work only once and must not be opened in Discord or a browser first.".into()
    } else {
        format_discord_error(status, body)
    }
}

/// Normalize text pasted from an email: decode the HTML entities that show up
/// in copied links, strip invisible characters, and turn line breaks into
/// spaces so URL scanning treats each link as one token.
fn normalize_link_text(input: &str) -> String {
    let s = input
        .replace("&amp;", "&")
        .replace("&#38;", "&")
        .replace("&#x26;", "&")
        .replace("&#X26;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    s.chars()
        .filter(|c| {
            !matches!(
                c,
                '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}' | '\u{2060}' | '\u{00ad}'
            )
        })
        .map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Pull the `token` query/fragment value out of a recovery URL without being
/// confused by surrounding prose or punctuation.
fn extract_token_from_url(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let idx = lower.find("token=")?;
    let rest = &url[idx + "token=".len()..];
    let bytes = rest.as_bytes();
    let mut raw = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' && i + 2 < bytes.len() {
            let hi = bytes[i + 1] as char;
            let lo = bytes[i + 2] as char;
            if hi.is_ascii_hexdigit() && lo.is_ascii_hexdigit() {
                raw.push('%');
                raw.push(hi);
                raw.push(lo);
                i += 3;
                continue;
            }
        }
        if !b.is_ascii() {
            break;
        }
        let c = b as char;
        if b.is_ascii_alphanumeric()
            || matches!(c, '-' | '_' | '.' | '~' | '+' | '/' | '=')
        {
            raw.push(c);
            i += 1;
        } else {
            break;
        }
    }
    let decoded = percent_decode(&raw);
    let token = decoded
        .trim_matches(|c: char| {
            matches!(
                c,
                '"' | '\'' | '<' | '>' | '`' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';'
                    | ':' | '!' | '?'
            )
        })
        .trim_end_matches('.')
        .to_string();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// Find real Discord recovery URLs in pasted text (a single link, or a whole
/// email containing both a reset link and a one-time login link).
fn find_recovery_candidates(text: &str) -> Vec<(ResetLinkKind, String)> {
    const PATTERNS: [(&str, ResetLinkKind); 5] = [
        ("discord.com/reset", ResetLinkKind::PasswordReset),
        (
            "discord.com/login/one-time",
            ResetLinkKind::OneTimeLogin,
        ),
        ("discordapp.com/reset", ResetLinkKind::PasswordReset),
        (
            "discordapp.com/login/one-time",
            ResetLinkKind::OneTimeLogin,
        ),
        (
            "discord://login/one-time",
            ResetLinkKind::OneTimeLogin,
        ),
    ];
    let lower = text.to_ascii_lowercase();
    let mut hits: Vec<(usize, ResetLinkKind)> = Vec::new();
    for (pat, kind) in PATTERNS {
        for (idx, _) in lower.match_indices(pat) {
            if pat.starts_with("discord://") {
                if let Some(prev) = text[..idx].chars().next_back() {
                    if prev.is_ascii_alphanumeric() || prev == '_' || prev == '-' {
                        continue;
                    }
                }
                hits.push((idx, kind));
            } else if lower[..idx].ends_with("https://") {
                hits.push((idx - "https://".len(), kind));
            } else if lower[..idx].ends_with("http://") {
                hits.push((idx - "http://".len(), kind));
            }
        }
    }
    hits.sort_by_key(|(start, _)| *start);
    hits.dedup_by_key(|(start, _)| *start);
    let mut out = Vec::new();
    for (start, kind) in hits {
        let rest = &text[start..];
        let end = rest
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '"' | '\'' | '<' | '>' | '`' | '(' | ')' | '[' | ']' | '{' | '}'
                    )
            })
            .unwrap_or(rest.len());
        let url = rest[..end].trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '!' | '?' | '.'));
        if let Some(token) = extract_token_from_url(url) {
            out.push((kind, token));
        }
    }
    out
}

/// When an email contains both links, prefer the standard Reset Password link:
/// it can change the password on every account, whereas the one-time login
/// link only signs in and is single-use.
fn prefer_reset_link(
    candidates: Vec<(ResetLinkKind, String)>,
) -> Option<(ResetLinkKind, String)> {
    if let Some(found) = candidates
        .iter()
        .find(|(kind, _)| *kind == ResetLinkKind::PasswordReset)
    {
        return Some(found.clone());
    }
    candidates.into_iter().next()
}

fn extract_http_url(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let https = lower.find("https://");
    let http = lower.find("http://");
    let idx = match (https, http) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };
    let rest = &text[idx..];
    let end = rest
        .find(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '"' | '\'' | '<' | '>' | '`' | '(' | ')' | '[' | ']' | '{' | '}'
                )
        })
        .unwrap_or(rest.len());
    let url = rest[..end].trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '!' | '?' | '.'));
    if url.is_empty() {
        None
    } else {
        Some(url.to_string())
    }
}

/// Raw tokens from both flows have three dot-separated parts, so decode the
/// first part: one-time tickets encode a snowflake user id (all digits), while
/// reset tokens encode a JSON blob (`{"id":...}`).
fn classify_raw_token(token: &str) -> ResetLinkKind {
    let first = token.split('.').next().unwrap_or("");
    if !first.is_empty()
        && first
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(first)
            .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(first))
            .or_else(|_| base64::engine::general_purpose::STANDARD.decode(first))
            .ok();
        if let Some(bytes) = decoded {
            if let Ok(text) = std::str::from_utf8(&bytes) {
                let text = text.trim();
                if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
                    return ResetLinkKind::OneTimeLogin;
                }
                if text.starts_with('{') {
                    return ResetLinkKind::PasswordReset;
                }
            }
        }
    }
    ResetLinkKind::PasswordReset
}

/// Parse an emailed recovery link (or raw token) into its token and kind.
pub fn parse_reset_link(input: &str) -> Result<(ResetLinkKind, String), String> {
    let cleaned = normalize_link_text(input);
    if cleaned.is_empty() {
        return Err("Paste the link from the Discord email first".into());
    }
    let candidates = find_recovery_candidates(&cleaned);
    if !candidates.is_empty() {
        if let Some(found) = prefer_reset_link(candidates) {
            return Ok(found);
        }
    }
    let raw = cleaned
        .trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | '`'))
        .trim();
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("discord://")
    {
        return Err("That link does not contain a recovery token".into());
    }
    if raw.is_empty() || raw.chars().any(|c| c.is_whitespace()) {
        return Err("That link does not contain a recovery token".into());
    }
    let token = raw.to_string();
    let kind = classify_raw_token(&token);
    Ok((kind, token))
}

fn proto_varint(data: &[u8], i: &mut usize) -> Option<u64> {
    let mut out = 0u64;
    let mut shift = 0u32;
    while *i < data.len() && shift < 70 {
        let b = data[*i];
        *i += 1;
        out |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Some(out);
        }
        shift += 7;
    }
    None
}

fn proto_skip(data: &[u8], i: &mut usize, wire: u8) -> Option<()> {
    match wire {
        0 => {
            proto_varint(data, i)?;
        }
        1 => {
            *i = i.checked_add(8)?;
        }
        2 => {
            let len = proto_varint(data, i)? as usize;
            *i = i.checked_add(len)?;
        }
        5 => {
            *i = i.checked_add(4)?;
        }
        _ => return None,
    }
    (*i <= data.len()).then_some(())
}

fn proto_len_slice<'a>(data: &'a [u8], i: &mut usize) -> Option<&'a [u8]> {
    let len = proto_varint(data, i)? as usize;
    let end = i.checked_add(len)?;
    let slice = data.get(*i..end)?;
    *i = end;
    Some(slice)
}

fn parse_proto_guild_folder(data: &[u8]) -> Option<Vec<u64>> {
    let mut i = 0usize;
    let mut ids = Vec::new();
    while i < data.len() {
        let tag = proto_varint(data, &mut i)?;
        let field = tag >> 3;
        let wire = (tag & 7) as u8;
        if field == 1 && wire == 2 {
            let packed = proto_len_slice(data, &mut i)?;
            if packed.len() % 8 != 0 {
                return None;
            }
            for chunk in packed.chunks_exact(8) {
                ids.push(u64::from_le_bytes(chunk.try_into().ok()?));
            }
        } else if field == 1 && wire == 1 {
            let end = i.checked_add(8)?;
            let slice = data.get(i..end)?;
            ids.push(u64::from_le_bytes(slice.try_into().ok()?));
            i = end;
        } else {
            proto_skip(data, &mut i, wire)?;
        }
    }
    Some(ids)
}

fn parse_proto_guild_folders(data: &[u8]) -> Option<Vec<u64>> {
    let mut i = 0usize;
    let mut folders: Vec<Vec<u64>> = Vec::new();
    let mut positions: Vec<u64> = Vec::new();
    while i < data.len() {
        let tag = proto_varint(data, &mut i)?;
        let field = tag >> 3;
        let wire = (tag & 7) as u8;
        match (field, wire) {
            (1, 2) => {
                let folder = proto_len_slice(data, &mut i)?;
                folders.push(parse_proto_guild_folder(folder)?);
            }
            (2, 2) => {
                let packed = proto_len_slice(data, &mut i)?;
                if packed.len() % 8 != 0 {
                    return None;
                }
                for chunk in packed.chunks_exact(8) {
                    positions.push(u64::from_le_bytes(chunk.try_into().ok()?));
                }
            }
            (2, 1) => {
                let end = i.checked_add(8)?;
                let slice = data.get(i..end)?;
                positions.push(u64::from_le_bytes(slice.try_into().ok()?));
                i = end;
            }
            _ => proto_skip(data, &mut i, wire)?,
        }
    }
    let mut order = Vec::new();
    if !folders.is_empty() {
        for folder in folders {
            order.extend(folder);
        }
    } else {
        order.extend(positions);
    }
    Some(order)
}

/// Decode `settings` from `GET /users/@me/settings-proto/1` and pull the
/// `guild_folders` field (14) guild ids in display order.
pub fn parse_guild_order_proto_b64(encoded: &str) -> Result<Vec<u64>, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(encoded))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(encoded))
        .map_err(|e| format!("bad settings-proto base64: {e}"))?;
    let mut i = 0usize;
    while i < bytes.len() {
        let tag = proto_varint(&bytes, &mut i).ok_or("truncated settings proto tag")?;
        let field = tag >> 3;
        let wire = (tag & 7) as u8;
        if field == 14 && wire == 2 {
            let data = proto_len_slice(&bytes, &mut i).ok_or("truncated guild_folders field")?;
            return parse_proto_guild_folders(data).ok_or_else(|| "bad guild_folders proto".into());
        }
        proto_skip(&bytes, &mut i, wire).ok_or("bad settings proto field")?;
    }
    Ok(Vec::new())
}

/// Decode `settings` from `GET /users/@me/settings-proto/2` and pull the
/// `emoji_reaction_frecency` field (13), returning `(emoji key, score, uses)`.
pub fn parse_reaction_frecency_proto_b64(
    encoded: &str,
) -> Result<Vec<(String, f64, u32)>, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(encoded))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(encoded))
        .map_err(|e| format!("bad settings-proto base64: {e}"))?;
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < bytes.len() {
        let tag = proto_varint(&bytes, &mut i).ok_or("truncated settings proto tag")?;
        let field = tag >> 3;
        let wire = (tag & 7) as u8;
        if field == 13 && wire == 2 {
            let data = proto_len_slice(&bytes, &mut i).ok_or("truncated frecency field")?;
            out = parse_proto_emoji_frecency(data).ok_or("bad emoji_reaction_frecency proto")?;
        } else {
            proto_skip(&bytes, &mut i, wire).ok_or("bad settings proto field")?;
        }
    }
    out.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    Ok(out)
}

fn parse_proto_emoji_frecency(data: &[u8]) -> Option<Vec<(String, f64, u32)>> {
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < data.len() {
        let tag = proto_varint(data, &mut i)?;
        let field = tag >> 3;
        let wire = (tag & 7) as u8;
        if field == 1 && wire == 2 {
            let entry = proto_len_slice(data, &mut i)?;
            if let Some(item) = parse_proto_frecency_entry(entry) {
                out.push(item);
            }
        } else {
            proto_skip(data, &mut i, wire)?;
        }
    }
    Some(out)
}

fn parse_proto_frecency_entry(data: &[u8]) -> Option<(String, f64, u32)> {
    let mut i = 0usize;
    let mut key = String::new();
    let mut score = 0.0_f64;
    let mut uses = 0u32;
    while i < data.len() {
        let tag = proto_varint(data, &mut i)?;
        let field = tag >> 3;
        let wire = (tag & 7) as u8;
        if field == 1 && wire == 2 {
            let key_bytes = proto_len_slice(data, &mut i)?;
            key = String::from_utf8_lossy(key_bytes).into_owned();
        } else if field == 2 && wire == 2 {
            let item = proto_len_slice(data, &mut i)?;
            let (item_score, item_uses) = parse_proto_frecency_item(item)?;
            score = item_score;
            uses = item_uses;
        } else {
            proto_skip(data, &mut i, wire)?;
        }
    }
    if key.is_empty() {
        return None;
    }
    Some((key, score, uses))
}

fn parse_proto_frecency_item(data: &[u8]) -> Option<(f64, u32)> {
    let mut i = 0usize;
    let mut total_uses = 0u32;
    let mut frecency = 0.0_f64;
    let mut score = 0.0_f64;
    while i < data.len() {
        let tag = proto_varint(data, &mut i)?;
        let field = tag >> 3;
        let wire = (tag & 7) as u8;
        match (field, wire) {
            (1, 0) => {
                total_uses = proto_varint(data, &mut i).unwrap_or(0) as u32;
            }
            (3 | 4, 5) => {
                let end = i.checked_add(4)?;
                let bytes: [u8; 4] = data.get(i..end)?.try_into().ok()?;
                i = end;
                let v = f32::from_le_bytes(bytes) as f64;
                if field == 3 {
                    frecency = v;
                } else {
                    score = v;
                }
            }
            (3 | 4, 1) => {
                let end = i.checked_add(8)?;
                let bytes: [u8; 8] = data.get(i..end)?.try_into().ok()?;
                i = end;
                let v = f64::from_le_bytes(bytes);
                if field == 3 {
                    frecency = v;
                } else {
                    score = v;
                }
            }
            (3 | 4, 0) => {
                let v = proto_varint(data, &mut i)?;
                let v = if v > i32::MAX as u64 && v <= u32::MAX as u64 {
                    (v as u32 as i32) as f64
                } else {
                    v as f64
                };
                if field == 3 {
                    frecency = v;
                } else {
                    score = v;
                }
            }
            _ => proto_skip(data, &mut i, wire)?,
        }
    }
    let effective = if score > 0.0 {
        score
    } else if frecency > 0.0 {
        frecency
    } else {
        total_uses as f64
    };
    Some((effective, total_uses))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Best-effort MIME type for an upload when the caller did not provide one.
fn upload_content_type(f: &OutgoingFile) -> String {
    if let Some(ct) = f.content_type.as_deref().filter(|s| !s.trim().is_empty()) {
        return ct.to_string();
    }
    let ext = f
        .filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let guessed = match ext.as_str() {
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
        _ => "application/octet-stream",
    };
    guessed.to_string()
}

fn escape_multipart_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '"' => out.push_str("%22"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            _ => out.push(ch),
        }
    }
    out
}

/// Build the multipart/form-data body for `POST /channels/{id}/messages`.
/// Kept pure so the exact wire shape can be unit-tested without network I/O.
fn build_message_multipart_body(
    payload: &Value,
    boundary: &str,
    files: &[(&str, &str, &[u8])],
) -> Vec<u8> {
    let mut body = Vec::new();
    let payload_json = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n",
    );
    body.extend_from_slice(&payload_json);
    body.extend_from_slice(b"\r\n");
    for (idx, (filename, content_type, bytes)) in files.iter().enumerate() {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"files[{idx}]\"; filename=\"{}\"\r\nContent-Type: {content_type}\r\n\r\n",
                escape_multipart_filename(filename)
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

async fn error_for_status(resp: reqwest::Response) -> Result<Value, String> {
    let status = resp.status();
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        Ok(body)
    } else {
        let msg = body["message"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("HTTP {status}"));
        // Discord puts the useful part in `errors` (e.g. which field failed
        // validation and why), so surface it instead of a bare "Invalid Form
        // Body".
        let details = discord_error_details(&body);
        if details.is_empty() {
            Err(msg)
        } else {
            Err(format!("{msg} ({})", details.join("; ")))
        }
    }
}

/// Flatten a Discord validation-error body into `field: reason` strings.
///
/// Shape: `{"errors": {"nonce": {"_errors": [{"message": "..."}]}}}`.
fn discord_error_details(body: &Value) -> Vec<String> {
    fn walk(prefix: &str, v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(map) => {
                if let Some(errs) = map.get("_errors").and_then(Value::as_array) {
                    for e in errs {
                        if let Some(msg) = e.get("message").and_then(Value::as_str) {
                            let label = if prefix.is_empty() { "body" } else { prefix };
                            out.push(format!("{label}: {msg}"));
                        }
                    }
                }
                for (k, child) in map {
                    if k == "_errors" {
                        continue;
                    }
                    let next = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    walk(&next, child, out);
                }
            }
            Value::Array(items) => {
                for (i, child) in items.iter().enumerate() {
                    walk(&format!("{prefix}[{i}]"), child, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk("", &body["errors"], &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reaction_frecency_reads_field_13() {
        use base64::Engine as _;
        // field 13 (wire 2) -> EmojiFrecency { field 1 map entry {
        //   field 1 key "laughing", field 2 item { field 1 uses=4, field 4 f32 score=800 } } }
        fn varint(mut v: u64, out: &mut Vec<u8>) {
            loop {
                if v < 0x80 {
                    out.push(v as u8);
                    break;
                }
                out.push(((v & 0x7f) as u8) | 0x80);
                v >>= 7;
            }
        }
        fn msg(tag: u64, body: &[u8], out: &mut Vec<u8>) {
            varint(tag << 3 | 2, out);
            varint(body.len() as u64, out);
            out.extend_from_slice(body);
        }
        let mut item = Vec::new();
        varint(1 << 3 | 0, &mut item);
        varint(4, &mut item);
        varint(4 << 3 | 5, &mut item);
        item.extend_from_slice(&800.0f32.to_le_bytes());
        let mut entry = Vec::new();
        msg(1, b"laughing", &mut entry);
        msg(2, &item, &mut entry);
        let mut frec = Vec::new();
        msg(1, &entry, &mut frec);
        let mut settings = Vec::new();
        msg(13, &frec, &mut settings);
        let encoded = base64::engine::general_purpose::STANDARD.encode(&settings);
        let parsed = parse_reaction_frecency_proto_b64(&encoded).unwrap();
        assert_eq!(parsed, vec![("laughing".to_string(), 800.0, 4)]);
    }

    #[test]
    fn parse_reset_links_extracts_tokens_and_kind() {
        let (k, t) = parse_reset_link("https://discord.com/reset#token=abc.def.ghi").unwrap();
        assert_eq!(k, ResetLinkKind::PasswordReset);
        assert_eq!(t, "abc.def.ghi");
        let (k, t) = parse_reset_link("https://discord.com/login/one-time?token=tok%2Ben").unwrap();
        assert_eq!(k, ResetLinkKind::OneTimeLogin);
        assert_eq!(t, "tok+en");
        let (k, t) = parse_reset_link("discord://login/one-time?token=xyz").unwrap();
        assert_eq!(k, ResetLinkKind::OneTimeLogin);
        assert_eq!(t, "xyz");
        let (k, t) = parse_reset_link("eyJpZCI6MSwiZW1haWwiOiJhQGIuYyJ9.sig.sig2").unwrap();
        assert_eq!(k, ResetLinkKind::PasswordReset);
        assert_eq!(t, "eyJpZCI6MSwiZW1haWwiOiJhQGIuYyJ9.sig.sig2");
        assert!(parse_reset_link("").is_err());
        assert!(parse_reset_link("https://discord.com/login").is_err());
    }

    #[test]
    fn parse_reset_link_prefers_reset_link_from_full_email_text() {
        let text = "Reset your password: <https://discord.com/reset#token=eyJpZCI6MX0.abc.def>\nOr log in: https://discord.com/login/one-time?token=MTIz.abc.def";
        let (kind, token) = parse_reset_link(text).unwrap();
        assert_eq!(kind, ResetLinkKind::PasswordReset);
        assert_eq!(token, "eyJpZCI6MX0.abc.def");
    }

    #[test]
    fn parse_one_time_link_trims_wrappers_and_html_entities() {
        let (kind, token) = parse_reset_link(
            "(https://discord.com/login/one-time?token=abc.def.ghi&amp;utm_source=email).",
        )
        .unwrap();
        assert_eq!(kind, ResetLinkKind::OneTimeLogin);
        assert_eq!(token, "abc.def.ghi");
        let (kind, token) =
            parse_reset_link("<https://DISCORD.COM/reset#token=eyJpZCI6MX0.sig.sig2>").unwrap();
        assert_eq!(kind, ResetLinkKind::PasswordReset);
        assert_eq!(token, "eyJpZCI6MX0.sig.sig2");
    }

    #[test]
    fn raw_tokens_are_classified_by_decoded_first_segment() {
        let (kind, _) = parse_reset_link("MTIz.abc.def").unwrap();
        assert_eq!(kind, ResetLinkKind::OneTimeLogin);
        let (kind, _) = parse_reset_link("eyJpZCI6MX0.abc.def").unwrap();
        assert_eq!(kind, ResetLinkKind::PasswordReset);
    }

    #[test]
    fn tracking_url_is_not_mistaken_for_a_direct_recovery_link() {
        let text = "https://click.discord.com/ls/click?upn=abc123&token=tracker-value";
        assert!(find_recovery_candidates(&normalize_link_text(text)).is_empty());
        assert_eq!(extract_http_url(text).unwrap(), text);
    }

    #[test]
    fn one_time_login_404_explains_expired_or_used_link() {
        let msg = map_one_time_login_error(
            reqwest::StatusCode::NOT_FOUND,
            &json!({"message": "404: Not Found", "code": 0}),
        );
        assert!(msg.contains("expired"));
        assert!(msg.contains("Reset Password"));
        let msg = map_one_time_login_error(
            reqwest::StatusCode::BAD_REQUEST,
            &json!({"message": "Invalid one time login ticket", "code": 20049}),
        );
        assert!(msg.contains("already used"));
        let msg = map_one_time_login_error(
            reqwest::StatusCode::INTERNAL_SERVER_ERROR,
            &json!({"message": "oops"}),
        );
        assert_eq!(msg, "oops");
    }

    #[test]
    fn parse_guild_order_proto_flattens_folders_in_display_order() {
        // PreloadedUserSettings field 14 (GuildFolders):
        // folders -> field 1 repeated GuildFolder { guild_ids: packed fixed64 }
        let mut folder_a = Vec::new();
        folder_a.extend_from_slice(&[0x0a, 16]);
        folder_a.extend_from_slice(&111u64.to_le_bytes());
        folder_a.extend_from_slice(&222u64.to_le_bytes());
        let mut folder_b = Vec::new();
        folder_b.extend_from_slice(&[0x0a, 8]);
        folder_b.extend_from_slice(&333u64.to_le_bytes());
        let mut folders = Vec::new();
        folders.push(0x0a);
        folders.push(folder_a.len() as u8);
        folders.extend_from_slice(&folder_a);
        folders.push(0x0a);
        folders.push(folder_b.len() as u8);
        folders.extend_from_slice(&folder_b);
        // Some unrelated top-level field 1 (inbox) before field 14.
        let mut proto = vec![0x0a, 0x02, 0x08, 0x01];
        proto.push(0x72); // field 14, wire type 2
        proto.push(folders.len() as u8);
        proto.extend_from_slice(&folders);
        let encoded = base64::engine::general_purpose::STANDARD.encode(&proto);
        assert_eq!(parse_guild_order_proto_b64(&encoded).unwrap(), vec![111, 222, 333]);
    }

    #[test]
    fn parse_guild_order_proto_uses_positions_when_no_folders() {
        // No folders: GuildFolders field 2 guild_positions packed fixed64.
        let mut inner = vec![0x12, 16];
        inner.extend_from_slice(&44u64.to_le_bytes());
        inner.extend_from_slice(&55u64.to_le_bytes());
        let mut proto = vec![0x72, inner.len() as u8];
        proto.extend_from_slice(&inner);
        let encoded = base64::engine::general_purpose::STANDARD.encode(&proto);
        assert_eq!(parse_guild_order_proto_b64(&encoded).unwrap(), vec![44, 55]);
    }

    #[test]
    fn parse_gif_items_reads_title_and_normalizes_urls() {
        // Shape observed from the live `/gifs/trending-gifs?media_format=webm`
        // response: `src` is the .webm video, `gif_src` the animated .webp.
        let body = json!([{
            "id": "costco-hotdog-2",
            "title": "Costco Hotdog Rocket Launch",
            "url": "https://klipy.com/gifs/costco-hotdog-2",
            "src": "//static.klipy.com/ii/abc/jvaoiq.webm",
            "gif_src": "https://static.klipy.com/ii/abc/jvaoiq.webp",
            "width": 480,
            "height": 270
        }]);
        let items = parse_gif_items(body).expect("parse");
        assert_eq!(items.len(), 1);
        let g = &items[0];
        assert_eq!(g.id, "costco-hotdog-2");
        assert_eq!(g.title, "Costco Hotdog Rocket Launch");
        assert_eq!(g.url, "https://klipy.com/gifs/costco-hotdog-2");
        assert_eq!(g.src, "https://static.klipy.com/ii/abc/jvaoiq.webm");
        assert_eq!(g.gif_src, "https://static.klipy.com/ii/abc/jvaoiq.webp");
        assert_eq!((g.width, g.height), (480, 270));
    }

    #[test]
    fn query_encode_escapes_reserved_characters() {
        assert_eq!(query_encode("rocket launch"), "rocket%20launch");
        assert_eq!(query_encode("a&b=c/d"), "a%26b%3Dc%2Fd");
        assert_eq!(query_encode("happy-dog_1.png~"), "happy-dog_1.png~");
    }

    #[test]
    fn multipart_body_carries_payload_json_and_files() {
        let payload = json!({
            "content": "look",
            "attachments": [{ "id": 0, "filename": "a b.png" }]
        });
        let body = build_message_multipart_body(
            &payload,
            "BOUND",
            &[
                ("a b.png", "image/png", b"\x89PNG"),
                ("notes.txt", "text/plain", b"hello"),
            ],
        );
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains(
            "--BOUND\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n"
        ));
        assert!(text.contains("\"content\":\"look\""));
        assert!(text.contains(
            "name=\"files[0]\"; filename=\"a b.png\"\r\nContent-Type: image/png\r\n\r\n"
        ));
        assert!(text.contains(
            "name=\"files[1]\"; filename=\"notes.txt\"\r\nContent-Type: text/plain\r\n\r\nhello"
        ));
        assert!(text.ends_with("--BOUND--\r\n"));
        // Binary payload bytes are preserved verbatim in the body.
        assert!(body.windows(4).any(|w| w == b"\x89PNG"));
    }

    #[test]
    fn multipart_filenames_escape_quotes_and_newlines() {
        assert_eq!(
            escape_multipart_filename("a\"b\r\nc.txt"),
            "a%22b%0D%0Ac.txt"
        );
    }

    #[test]
    fn upload_content_type_falls_back_to_extension() {
        let custom = OutgoingFile {
            path: std::path::PathBuf::from("x"),
            filename: "x.bin".into(),
            content_type: Some("application/x-custom".into()),
        };
        assert_eq!(upload_content_type(&custom), "application/x-custom");
        let png = OutgoingFile {
            path: std::path::PathBuf::from("x"),
            filename: "photo.PNG".into(),
            content_type: None,
        };
        assert_eq!(upload_content_type(&png), "image/png");
        let unknown = OutgoingFile {
            path: std::path::PathBuf::from("x"),
            filename: "data.weird".into(),
            content_type: Some("  ".into()),
        };
        assert_eq!(upload_content_type(&unknown), "application/octet-stream");
    }
}
