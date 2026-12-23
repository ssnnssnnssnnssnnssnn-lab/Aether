//! Isolated WebView2 window (via `wry` + `tao`) for web-dependent flows:
//! CAPTCHA challenges, OAuth2 handshakes and any passkey prompt that is
//! easier to complete in a browser environment.
//!
//! For the login flow we point it at discord.com/login; the page itself
//! handles CAPTCHA/2FA/passkeys, so this path works end-to-end even when the
//! native flows change.
//!
//! The window runs in a **separate child process** (`aether --web-login`)
//! rather than a second thread: eframe owns one event loop on the main
//! thread, and a second tao/winit event loop in the same process crashes the
//! app on open. Messages come back over the child's stdout as lines:
//! `token:<session-token>` / `note:<text>` / `diag:<text>` / `hb`.
//!
//! The token is polled from the Rust side with
//! `WebView::evaluate_script_with_callback`: injected scripts are not
//! reliably re-run after SPA navigations, which silently broke polling
//! from inside the page.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flume::Sender;

/// Open the sign-in window by spawning a detached child process, forwarding
/// its reported lines through `token_tx` (see module docs for the protocol).
pub fn open_login(token_tx: Sender<String>) {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            let _ = token_tx.send(format!("note:could not locate the Aether executable: {e}"));
            return;
        }
    };
    let parent_pid = std::process::id();
    std::thread::Builder::new()
        .name("aether-webview".into())
        .spawn(move || {
            let mut child = match Command::new(exe)
                .arg("--web-login")
                .arg("--parent")
                .arg(parent_pid.to_string())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(c) => c,
                Err(e) => {
                    let _ = token_tx
                        .send(format!("webview-failed: could not start sign-in window: {e}"));
                    return;
                }
            };
            if let Some(stdout) = child.stdout.take() {
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    match line {
                        Ok(l) if !l.is_empty() => {
                            if token_tx.send(l).is_err() {
                                break;
                            }
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
            }
            let _ = child.wait();
        })
        .ok();
}

/// Entry point for the `--web-login` child process: opens the window on this
/// process's main thread and reports progress on stdout. Only returns if the
/// window/WebView fails to build; otherwise the event loop takes the thread.
pub fn run_login_window() -> Result<(), String> {
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::ControlFlow;
    use tao::window::WindowBuilder;
    use wry::WebViewBuilder;

    let parent_pid = parent_pid_from_args();
    let evloop = tao::event_loop::EventLoopBuilder::<String>::with_user_event().build();
    let proxy = evloop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Aether — Sign in to Discord")
        .with_inner_size(tao::dpi::LogicalSize::new(440.0, 640.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(360.0, 480.0))
        .build(&evloop)
        .map_err(|e| format!("failed to create sign-in window: {e}"))?;

    let token_found = Arc::new(AtomicBool::new(false));
    // Initialization script, modeled on how RustCord (VRonGitHub/RustCord,
    // native Rust Discord client) drives its embedded login page:
    //   1. Clear any stale token on first load so we only ever capture
    //      the token this session's login produces.
    //   2. Passkeys: embedded WebView2 answers "conditional" (autofill)
    //      requests immediately, which Discord rejects and which wedges
    //      the page's passkey sign-in. Declining conditional mediation
    //      keeps the page's "Sign in with a passkey" link working, and
    //      that link triggers the native Windows Hello prompt.
    let js = r#"
(function () {
  try {
    if (sessionStorage.getItem("aether-login") === null) {
      localStorage.clear();
      sessionStorage.setItem("aether-login", "1");
    }
  } catch {}

  if (window.PublicKeyCredential) {
    try { PublicKeyCredential.isConditionalMediationAvailable = () => Promise.resolve(false); } catch {}
    try {
      const caps = PublicKeyCredential.getClientCapabilities;
      if (typeof caps === "function") {
        PublicKeyCredential.getClientCapabilities = () =>
          caps.call(PublicKeyCredential).then(c => Object.assign({}, c, { conditionalGet: false }));
      }
    } catch {}
  }
  if (navigator.credentials && navigator.credentials.get) {
    const get = navigator.credentials.get.bind(navigator.credentials);
    navigator.credentials.get = function (options) {
      const passkey = !!(options && options.publicKey);
      const conditional = !!(options && options.mediation === "conditional");
      if (passkey && conditional) {
        return Promise.reject(new DOMException("Passkey autofill isn't available.", "NotAllowedError"));
      }
      try { if (passkey) window.ipc.postMessage("note:passkey: waiting for Windows Hello"); } catch {}
      return get(options).then(
        result => {
          try { if (passkey) window.ipc.postMessage("diag:passkey accepted"); } catch {}
          return result;
        },
        error => {
          const name = error && error.name;
          const dismiss = name === "NotAllowedError" || name === "AbortError";
          try {
            if (passkey) window.ipc.postMessage((dismiss ? "diag:" : "note:") + "passkey: " + name);
          } catch {}
          throw error;
        }
      );
    };
  }
})();
"#;

    let webview = WebViewBuilder::new()
        .with_url(aether_common::endpoints::WEB_LOGIN_URL)
        .with_initialization_script(js)
        .with_ipc_handler(move |req| {
            // Passkey / CAPTCHA diagnostics from the page: forward to parent.
            let body = req.into_body();
            if body.starts_with("note:") || body.starts_with("diag:") {
                let _ = report(&body);
            }
        })
        .build(&window)
        .map_err(|e| format!("failed to build sign-in webview (WebView2 runtime?): {e}"))?;

    // Poll for the session token from Rust (robust across page navigations),
    // and heartbeat so a dead parent (broken pipe) closes this window.
    let mut last_poll = Instant::now() - Duration::from_secs(1);
    evloop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Poll;
        match event {
            Event::UserEvent(msg) if msg == "done" => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(_) => {}
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::MainEventsCleared => {
                window.request_redraw();
                // Watchdog: never outlive the main app.
                if let Some(pid) = parent_pid {
                    if !process_alive(pid) {
                        *control_flow = ControlFlow::Exit;
                        return;
                    }
                }
                if last_poll.elapsed() < Duration::from_millis(700) {
                    return;
                }
                last_poll = Instant::now();

                // heartbeat: a write error here also means the parent is gone.
                if report("hb").is_err() {
                    *control_flow = ControlFlow::Exit;
                    return;
                }
                if token_found.load(Ordering::SeqCst) {
                    return;
                }
                let proxy = proxy.clone();
                let found = token_found.clone();
                let _ = webview.evaluate_script_with_callback(
                    r#"(() => { try {
                        var t = (localStorage.getItem('token') || '').replace(/^"|"$/g, '');
                        return JSON.stringify({ url: location.href, token: t });
                    } catch (e) { return JSON.stringify({ url: '', token: '' }); } })()"#,
                    move |result: String| {
                        if found.swap(true, Ordering::SeqCst) {
                            return;
                        }
                        let token: String = serde_json::from_str::<serde_json::Value>(&result)
                            .ok()
                            .and_then(|v| v["token"].as_str().map(String::from))
                            .unwrap_or_default();
                        if !token.is_empty() {
                            let _ = report(&format!("token:{token}"));
                            let _ = proxy.send_event("done".into());
                        } else {
                            found.store(false, Ordering::SeqCst);
                        }
                    },
                );
            }
            _ => {}
        }
    });
}

/// Write a protocol line to the parent process over stdout.
fn report(line: &str) -> std::io::Result<()> {
    let mut lock = std::io::stdout().lock();
    writeln!(lock, "{line}")?;
    lock.flush()
}

/// The main app's PID, passed as `--parent <pid>` by the spawner.
fn parent_pid_from_args() -> Option<u32> {
    let mut args = std::env::args();
    while let Some(arg) = args.next() {
        if arg == "--parent" {
            return args.next().and_then(|v| v.parse::<u32>().ok());
        }
    }
    None
}

/// Cheap liveness check: a process handle with SYNCHRONIZE is signalled as
/// soon as the process exits (or fails to open if it's already gone).
#[cfg(windows)]
fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};
    const PROCESS_SYNCHRONIZE: u32 = 0x0010_0000;
    const WAIT_TIMEOUT: u32 = 0x0000_0102;
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return false;
        }
        let status = WaitForSingleObject(handle, 0);
        let _ = CloseHandle(handle);
        status == WAIT_TIMEOUT
    }
}

#[cfg(not(windows))]
fn process_alive(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}