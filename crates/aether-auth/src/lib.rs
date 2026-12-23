//! `aether-auth`: authentication flows for Aether.
//!
//! - [`keyring`]: OS keyring token storage
//! - [`qr`]: QR / remote-auth login over its own WebSocket
//! - [`passkey`]: native WebAuthn (Windows Hello) assertion flow
//! - [`webview`]: isolated WebView2 window for CAPTCHA / OAuth / browser login

pub mod keyring;
pub mod page_login;
pub mod passkey;
pub mod qr;
pub mod webview;
