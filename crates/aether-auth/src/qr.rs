//! QR / remote-auth login (`wss://remote-auth-gateway.discord.gg/?v=2`).
//!
//! Handshake (community-documented protocol):
//!   server → hello { heartbeat_interval }
//!   client → { op: "init", args: { origin, embedded_browser, … } }
//!   server → { op: "nonce", nonce }
//!   client → { op: "pubkey", args: { public_key } }        (SPKI DER, base64)
//!   → UI renders https://discord.com/ra/<nonce> as a QR code
//!   server → { op: "pending_ticket" }                       (QR scanned)
//!   server → { op: "pending_user", args: { user_payload } } (user confirmed identity)
//!   server → { op: "confirmed", args: { user_payload, ticket } }
//!   client → { op: "request_token", args: { ticket } }
//!   server → { op: "token", args: { token } }               (encrypted blob)
//!
//! The token blob layout is: version(1) | salt(16) | ephemeral P-256
//! pubkey compressed (33) | iv(12) | AES-256-GCM ciphertext+tag.
//! Key = HKDF-SHA256(ikm = ECDH(our priv, blob eph), salt, info =
//! "discord-client-token-signing-key").

use aether_models::User;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use hkdf::Hkdf;
use p256::ecdh::EphemeralSecret;
use p256::elliptic_curve::Generate;
use p256::pkcs8::EncodePublicKey;
use p256::PublicKey;
use serde_json::{json, Value};
use sha2::Sha256;
use std::time::Duration;
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::connect_async;

use aether_common::endpoints::{ORIGIN, REMOTE_AUTH_URL};
use aether_common::events::{QrEvent, UiEvent};

pub async fn run_session(
    ev: flume::Sender<UiEvent>,
    done: flume::Sender<String>,
    mut cancel: watch::Receiver<bool>,
) {
    if let Err(e) = session(ev.clone(), done, &mut cancel).await {
        let _ = ev.send(UiEvent::Qr(QrEvent::Failed(e)));
    }
}

async fn session(
    ev: flume::Sender<UiEvent>,
    done: flume::Sender<String>,
    cancel: &mut watch::Receiver<bool>,
) -> Result<(), String> {
    let (ws, _) = connect_async(REMOTE_AUTH_URL)
        .await
        .map_err(|e| format!("remote-auth connect failed: {e}"))?;
    let (mut write, mut read) = ws.split();

    let secret = EphemeralSecret::generate();
    let public = secret.public_key();
    let spki = public
        .to_public_key_der()
        .map_err(|e| format!("spki encode: {e}"))?
        .as_bytes()
        .to_vec();
    let spki_b64 = B64.encode(&spki);

    // hello
    let first = read
        .next()
        .await
        .ok_or_else(|| "remote-auth closed early".to_string())?
        .map_err(|e| format!("remote-auth hello: {e}"))?;
    let hello: Value = frame_json(&first)?;
    let hb_ms = hello["heartbeat_interval"].as_u64().unwrap_or(41250);

    write
        .send(Message::text(
            json!({
                "op": "init",
                "args": {
                    "origin": ORIGIN,
                    "embedded_browser": "Aether",
                    "embedded_browser_version": "0.1",
                }
            })
            .to_string(),
        ))
        .await
        .map_err(|e| format!("remote-auth write: {e}"))?;

    loop {
        tokio::select! {
            frame = read.next() => {
                let msg = match frame {
                    Some(Ok(m)) => m,
                    _ => return Err("remote-auth connection lost".into()),
                };
                if let Message::Ping(p) = &msg {
                    write.send(Message::Pong(p.clone())).await
                        .map_err(|e| format!("remote-auth write: {e}"))?;
                    continue;
                }
                let v = frame_json(&msg)?;
                let op = v["op"].as_str().unwrap_or("").to_string();
                match op.as_str() {
                    "nonce" => {
                        let nonce = v["nonce"].as_str().unwrap_or_default().to_string();
                        send_json(&mut write, &json!({ "op": "pubkey", "args": { "public_key": spki_b64 } })).await?;
                        let _ = ev.send(UiEvent::Qr(QrEvent::Waiting(format!("{ORIGIN}/ra/{nonce}"))));
                    }
                    "pending_ticket" => {}
                    "pending_user" => {
                        let user = parse_user_payload(&v["args"]["user_payload"]);
                        let _ = ev.send(UiEvent::Qr(QrEvent::Scanned { user: user.display_name().to_string() }));
                    }
                    "confirmed" => {
                        let ticket = v["args"]["ticket"].as_str().unwrap_or_default().to_string();
                        send_json(&mut write, &json!({ "op": "request_token", "args": { "ticket": ticket } })).await?;
                    }
                    "token" => {
                        let blob = v["args"]["token"].as_str().unwrap_or_default();
                        let token = decrypt_token(&secret, blob)?;
                        let _ = done.send(token);
                        return Ok(());
                    }
                    "cancelled" | "timeout" => {
                        let _ = ev.send(UiEvent::Qr(QrEvent::Cancelled));
                        return Ok(());
                    }
                    _ => {}
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(hb_ms.max(1000))) => {
                send_json(&mut write, &json!({ "op": "heartbeat" })).await?;
            }
            _ = cancel.changed() => {
                if *cancel.borrow() {
                    return Ok(());
                }
            }
        }
    }
}

fn parse_user_payload(b64payload: &Value) -> User {
    let raw = b64payload.as_str().unwrap_or_default();
    match B64.decode(raw).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()) {
        Some(v) => serde_json::from_value(v).unwrap_or_default(),
        None => User::default(),
    }
}

/// Decrypt the remote-auth token blob with our ECDH secret.
fn decrypt_token(secret: &EphemeralSecret, token_b64: &str) -> Result<String, String> {
    let data = B64
        .decode(token_b64)
        .map_err(|e| format!("token blob is not base64: {e}"))?;
    if data.len() < 62 + 16 {
        return Err("token blob too short".into());
    }
    if data[0] != 1 {
        return Err(format!("unsupported token blob version {}", data[0]));
    }
    let salt = &data[1..17];
    let eph = PublicKey::from_sec1_bytes(&data[17..50])
        .map_err(|_| "token blob has bad ephemeral key".to_string())?;
    let shared = secret.diffie_hellman(&eph);
    let hk = Hkdf::<Sha256>::new(Some(salt), shared.raw_secret_bytes());
    let mut key = [0u8; 32];
    hk.expand(b"discord-client-token-signing-key", &mut key)
        .map_err(|e| format!("hkdf: {e}"))?;
    let mk = Key::<Aes256Gcm>::try_from(key.as_slice()).expect("hkdf yields a 32-byte key");
let cipher = Aes256Gcm::new(&mk);
    let nonce_owned = Nonce::try_from(&data[50..62]).expect("12-byte nonce");
    let nonce = &nonce_owned;
    let plain = cipher
        .decrypt(nonce, &data[62..])
        .map_err(|_| "token decrypt failed (tag mismatch)".to_string())?;
    String::from_utf8(plain).map_err(|_| "token is not utf-8".into())
}

async fn send_json<S>(write: &mut S, v: &Value) -> Result<(), String>
where
    S: futures_util::Sink<Message> + Unpin,
    S::Error: std::fmt::Display,
{
    write
        .send(Message::text(v.to_string()))
        .await
        .map_err(|e| format!("remote-auth write: {e}"))
}

fn frame_json(m: &Message) -> Result<Value, String> {
    match m {
        Message::Text(t) => serde_json::from_str(t.as_str())
            .map_err(|e| format!("bad remote-auth json: {e}")),
        _ => Err("unexpected remote-auth frame".into()),
    }
}
