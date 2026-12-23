//! Native passkey (WebAuthn) login with the Windows Hello platform
//! authenticator — the exact flow Discord's own login page uses:
//!
//!   1. `POST /auth/passwordless/start` → `{ challenge, ticket }`
//!      (`challenge` is a JSON string of the WebAuthn request options:
//!      `{"publicKey": {challenge, timeout, rpId, allowCredentials,
//!      userVerification, extensions}}`)
//!   2. Windows Hello assertion (`webauthn-authenticator-rs`, `win10` backend —
//!      wraps the OS `WebAuthNAuthenticatorGetAssertion` API). This is where
//!      the "Sign in with a Passkey" button goes straight to the Hello prompt:
//!      the request options come back with an empty `allowCredentials`, so the
//!      OS shows the discoverable-credential picker.
//!   3. `POST /auth/conditional/finish` with `{ credential, ticket }` → the
//!      response carries the session token, which the caller stores.
//!
//! Endpoint and payload shapes were taken from Discord's live web bundle
//! (`WEBAUTHN_PASSWORDLESS_CHALLENGE` / `WEBAUTHN_CONDITIONAL_UI_LOGIN`) and
//! verified against the live API with a plain HTTP client.

use serde_json::{json, Value};
use url::Url;

use aether_common::endpoints::{
    API_BASE, ORIGIN, PASSKEY_CHALLENGE, PASSKEY_VERIFY, WEB_LOGIN_URL,
};

use webauthn_authenticator_rs::prelude::WebauthnAuthenticator;
use webauthn_authenticator_rs::win10::Win10;
use webauthn_rs_proto::{PublicKeyCredential, RequestChallengeResponse};

/// Strings that mean "the prompt went away without a credential" (dismissed,
/// no matching passkey, or the machine has no platform authenticator).
const DISMISS_HINTS: [&str; 6] = [
    "canceled",
    "cancelled",
    "cancel",
    "no credential",
    "not found",
    "internal failure",
];

pub async fn login() -> Result<String, String> {
    let started = std::time::Instant::now();
    let http = reqwest::Client::builder()
        .user_agent(aether_common::endpoints::USER_AGENT)
        .build()
        .map_err(|e| format!("http client: {e}"))?;

    // 1. Ask Discord for this login's WebAuthn challenge.
    let start = post_json(&http, PASSKEY_CHALLENGE, &json!({}))
        .await
        .map_err(|e| format!("couldn't start passkey sign-in: {e}"))?;
    tracing::debug!("passkey: challenge received in {:?}", started.elapsed());

    let challenge_json = start["challenge"]
        .as_str()
        .ok_or("Discord's passkey challenge was missing the challenge")?
        .to_string();
    let ticket = start["ticket"]
        .as_str()
        .ok_or("Discord's passkey challenge was missing the ticket")?
        .to_string();

    let options: RequestChallengeResponse =
        serde_json::from_str(&challenge_json).map_err(|e| {
            format!("couldn't read Discord's passkey challenge: {e}")
        })?;

    // 2. Windows Hello: the OS platform authenticator signs the challenge.
    //    (The click that got us here is meant to land directly in this prompt.)
    let origin = Url::parse(ORIGIN).map_err(|e| format!("bad origin: {e}"))?;
    let mut hello = Win10::default();
    let hello_started = std::time::Instant::now();
    let assertion: PublicKeyCredential = hello.do_authentication(origin, options).map_err(|e| {
        let text = e.to_string().to_lowercase();
        if DISMISS_HINTS.iter().any(|h| text.contains(h)) {
            "Windows Hello was dismissed, or no passkey was found on this device — \
             click Sign in with a Passkey to try again"
                .to_string()
        } else {
            format!("Windows Hello passkey sign-in failed: {e}")
        }
    })?;
    tracing::debug!(
        "passkey: Windows Hello returned a credential in {:?}",
        hello_started.elapsed()
    );

    // 3. Send the assertion back for the session token. Discord takes the
    // credential as a JSON *string* (like the challenge), not a nested object.
    let credential = serde_json::to_string(&assertion)
        .map_err(|e| format!("couldn't serialize the passkey assertion: {e}"))?;
    let verify_started = std::time::Instant::now();
    let verify = post_json(
        &http,
        PASSKEY_VERIFY,
        &json!({ "credential": credential, "ticket": ticket, "source": Value::Null }),
    )
    .await
    .map_err(|e| format!("Discord didn't accept the passkey: {e}"))?;
    tracing::debug!(
        "passkey: token exchanged in {:?} (total {:?})",
        verify_started.elapsed(),
        started.elapsed()
    );

    verify["token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "Discord's passkey answer carried no token".into())
}

/// POST a JSON body to Discord with the identity a browser would send.
async fn post_json(http: &reqwest::Client, path: &str, body: &Value) -> Result<Value, String> {
    let resp = http
        .post(format!("{API_BASE}{path}"))
        .header("Content-Type", "application/json")
        .header("Origin", ORIGIN)
        .header("Referer", WEB_LOGIN_URL)
        .header("X-Super-Properties", aether_common::endpoints::super_properties())
        .header("X-Installation-Id", aether_common::endpoints::installation_id())
        .header("X-Discord-Locale", "en-US")
        .header("X-Discord-Timezone", aether_common::endpoints::local_timezone())
        .header("X-Debug-Options", "bugReporterEnabled")
        .header("Accept-Language", "en-US,en;q=0.9")
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    let payload: Value = resp.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        Ok(payload)
    } else {
        Err(payload_message(&payload).unwrap_or_else(|| format!("HTTP {status}")))
    }
}

fn payload_message(body: &Value) -> Option<String> {
    body["message"].as_str().map(str::to_string)
}