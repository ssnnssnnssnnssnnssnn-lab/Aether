//! Central place for every remote endpoint Aether talks to, plus the client
//! fingerprint (super properties / headers) shared by REST, the gateway and
//! the login flows.
//!
//! Discord's anti-abuse system compares every request's `X-Super-Properties`,
//! User-Agent, client hints and gateway IDENTIFY against the official web
//! client and against each other. Inconsistent or stale fingerprints get
//! user tokens restricted (`50001 Missing Access`), flagged for suspicious
//! activity, or revoked outright (401 REST / gateway close 4004). Everything
//! here is therefore kept in one place and in sync:
//!   * one current browser version (Chrome 159, matching the installed
//!     browser on this machine) and the current Discord web build number;
//!   * one persistent installation id + timezone;
//!   * per-launch `client_launch_id`, `launch_signature` (vanilla bitmask, no
//!     client-mod bits set) and `client_heartbeat_session_id`, reused for the
//!     lifetime of the process on both REST and the gateway.

use base64::Engine as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

pub const API_BASE: &str = "https://discord.com/api/v10";
pub const GATEWAY_URL: &str = "wss://gateway.discord.gg/?v=10&encoding=json";
pub const REMOTE_AUTH_URL: &str = "wss://remote-auth-gateway.discord.gg/?v=2";
pub const WEB_LOGIN_URL: &str = "https://discord.com/login";
pub const ORIGIN: &str = "https://discord.com";

/// Current Discord web client build number (from discord.com/app, Dec 2026).
pub const CLIENT_BUILD_NUMBER: u64 = 698700;
/// Browser version reported in super properties. Must match `USER_AGENT`'s
/// major version; Chrome 159 is the browser installed on this machine.
pub const BROWSER_VERSION: &str = "159.0.8154.112";
/// Chrome-on-Windows user agent, matching the official Discord web client.
pub const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";
/// Web client gateway capabilities (Dec 2026).
pub const WEB_CAPABILITIES: u64 = 1767421;

/// Passkey (WebAuthn) login, exactly as Discord's own login page uses it:
///   1. `POST /auth/passwordless/start`  → { challenge, ticket }
///   2. platform-authenticator assertion (Windows Hello)
///   3. `POST /auth/conditional/finish`  → { credential, ticket } → { token }
pub const PASSKEY_CHALLENGE: &str = "/auth/passwordless/start";
pub const PASSKEY_VERIFY: &str = "/auth/conditional/finish";

/// GIF picker endpoints (official Klipy-backed provider, web build 698700).
pub const GIFS_TRENDING_GIFS: &str = "/gifs/trending-gifs";
pub const GIFS_SEARCH: &str = "/gifs/search";
pub const GIFS_SELECT: &str = "/gifs/select";

// ── Random UUID helpers (no extra crate needed) ─────────────────────────────

fn random_uuid_bytes() -> [u8; 16] {
    static COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut bytes = [0u8; 16];
    for chunk in bytes.chunks_mut(8) {
        // `RandomState` is seeded from OS entropy per instance; mixing in the
        // clock, pid and a monotonic counter makes every call unique.
        let mut h = RandomState::new().build_hasher();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        h.write_u64(nanos);
        h.write_u64(std::process::id() as u64);
        h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    // UUID version 4 + RFC 4122 variant bits.
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    bytes
}

fn random_uuid_v4() -> String {
    format_uuid(&random_uuid_bytes())
}

fn format_uuid(b: &[u8; 16]) -> String {
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

// ── Stable client identity ──────────────────────────────────────────────────

/// Persistent installation id (stored under %LOCALAPPDATA%\Aether). Sent as
/// `X-Installation-Id` and included in the gateway IDENTIFY properties.
pub fn installation_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let path = std::env::var_os("LOCALAPPDATA")
            .map(|d| std::path::PathBuf::from(d).join("Aether").join("installation_id"));
        if let Some(p) = &path {
            if let Ok(existing) = std::fs::read_to_string(p) {
                let s = existing.trim().to_string();
                if s.len() >= 32 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                    return s;
                }
            }
        }
        let id = random_uuid_v4();
        if let Some(p) = &path {
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(p, &id);
        }
        id
    })
}

/// Per-launch UUID (`client_launch_id`), constant for this process.
pub fn client_launch_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(random_uuid_v4)
}

/// Per-launch persisted-analytics heartbeat session id.
pub fn heartbeat_session_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(random_uuid_v4)
}

/// Launch signature: a v4 UUID with the vanilla-client bitmask applied so no
/// "client mod detected" bits (Vencord, BetterDiscord, …) are set.
pub fn launch_signature() -> &'static str {
    static SIG: OnceLock<String> = OnceLock::new();
    SIG.get_or_init(|| {
        const VANILLA_BITMASK: [u8; 16] = [
            0xff, 0x7f, 0xef, 0xef, 0xf7, 0xef, 0x47, 0xff, 0x9f, 0x7e, 0xff, 0xbf, 0xfe,
            0xff, 0xf7, 0xff,
        ];
        let mut b = random_uuid_bytes();
        for i in 0..16 {
            b[i] &= VANILLA_BITMASK[i];
        }
        format_uuid(&b)
    })
}

/// The machine's real IANA timezone (e.g. "Asia/Kolkata"); sent as
/// `X-Discord-Timezone` so it matches the local IP/clock.
pub fn local_timezone() -> &'static str {
    static TZ: OnceLock<String> = OnceLock::new();
    TZ.get_or_init(|| iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".to_string()))
}

/// Value for Chrome's `sec-ch-ua` client hint, consistent with `USER_AGENT`.
pub fn sec_ch_ua() -> String {
    let major = BROWSER_VERSION.split('.').next().unwrap_or("159");
    format!("\"Chromium\";v=\"{major}\", \"Not=A?Brand\";v=\"24\", \"Google Chrome\";v=\"{major}\"")
}

// ── Super properties ────────────────────────────────────────────────────────

fn super_properties_body() -> String {
    format!(
        concat!(
            r#"{{"os":"Windows","browser":"Chrome","device":"","system_locale":"en-US","#,
            r#""has_client_mods":false,"browser_user_agent":"{ua}","browser_version":"{bv}","#,
            r#""os_version":"10","referrer":"","referring_domain":"","referrer_current":"","#,
            r#""referring_domain_current":"","release_channel":"stable","#,
            r#""client_build_number":{build},"client_event_source":null,"#,
            r#""client_launch_id":"{launch}","launch_signature":"{sig}","#,
            r#""client_heartbeat_session_id":"{beat}","client_app_state":"focused"}}"#
        ),
        ua = USER_AGENT,
        bv = BROWSER_VERSION,
        build = CLIENT_BUILD_NUMBER,
        launch = client_launch_id(),
        sig = launch_signature(),
        beat = heartbeat_session_id(),
    )
}

/// The `X-Super-Properties` header: base64 of the web client's property
/// object, matching the official field set and order.
pub fn super_properties() -> String {
    base64::engine::general_purpose::STANDARD.encode(super_properties_body())
}

/// Gateway IDENTIFY `properties`: the super properties plus `installation_id`.
pub fn identify_properties() -> serde_json::Value {
    let mut value: serde_json::Value =
        serde_json::from_str(&super_properties_body()).unwrap_or_default();
    if let Some(obj) = value.as_object_mut() {
        obj.insert(
            "installation_id".into(),
            serde_json::Value::String(installation_id().to_string()),
        );
    }
    value
}

/// `X-Context-Properties` header: base64 of `{"location":"<location>"}` —
/// tells Discord's anti-abuse where an action was initiated from (Add Friend
/// form, Friends list, profile, invite join…), exactly like the official
/// client does for relationship mutations.
pub fn context_properties(location: &str) -> String {
    let body = format!(r#"{{"location":"{location}"}}"#);
    base64::engine::general_purpose::STANDARD.encode(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn super_properties_match_browser_identity() {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(super_properties())
            .unwrap();
        let v: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(v["browser_user_agent"], USER_AGENT);
        assert_eq!(v["browser_version"], BROWSER_VERSION);
        assert_eq!(v["client_build_number"], CLIENT_BUILD_NUMBER);
        assert_eq!(v["has_client_mods"], false);
        assert_eq!(v["client_app_state"], "focused");
        assert_eq!(v["client_launch_id"].as_str().unwrap().len(), 36);
        assert_eq!(v["launch_signature"].as_str().unwrap().len(), 36);
        assert_eq!(v["client_heartbeat_session_id"].as_str().unwrap().len(), 36);
        // One fingerprint per process: super properties and gateway
        // identify payload share the same launch ids.
        let ident = identify_properties();
        assert_eq!(ident["client_launch_id"], v["client_launch_id"]);
        assert_eq!(ident["launch_signature"], v["launch_signature"]);
        assert_eq!(ident["installation_id"], installation_id());
        // UA and browser_version must agree on the browser major version.
        let ua_major = USER_AGENT
            .split("Chrome/")
            .nth(1)
            .and_then(|s| s.split('.').next())
            .unwrap();
        assert_eq!(BROWSER_VERSION.split('.').next().unwrap(), ua_major);
    }

    #[test]
    fn context_properties_are_base64_json() {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(context_properties("Add Friend"))
            .unwrap();
        let v: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(v["location"], "Add Friend");
    }

    #[test]
    fn installation_id_is_stable_uuid() {
        let a = installation_id();
        assert_eq!(a.len(), 36);
        assert_eq!(a, installation_id());
    }
}
