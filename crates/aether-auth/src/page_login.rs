//! Embedded login page (RustCord's login system).
//!
//! Discord's own login page (`https://discord.com/login`) is loaded in a
//! WebView2 **child of the application window** — not a separate browser
//! window — and every request the page makes to Discord's API is relayed to
//! the net actor, which performs it as the client itself (one connection, one
//! identity; RustCord found that a login born in a browser engine and reused
//! by the client gets invalidated moments later).
//!
//! The page therefore handles password + 2FA, CAPTCHA, the QR flow and
//! passkeys (the OS platform authenticator prompts natively in-page) exactly
//! like RustCord. The session token is taken from the sign-in answer on the
//! Rust side and stripped before the answer reaches the page.

use flume::Sender as FlumeSender;
use wry::dpi::{PhysicalPosition, PhysicalSize, Position, Size};
use wry::WebViewBuilder;

use aether_common::endpoints::WEB_LOGIN_URL;
use aether_common::events::{Command, PageAnswer};

const MAX_PAGE_REQUEST: usize = 256 * 1024;

/// A raw Win32 window handle wrapper, so `build_as_child` can take the parent
/// HWND found with `FindWindow` (eframe doesn't expose the handle itself).
pub struct ParentWindow(std::ptr::NonNull<std::ffi::c_void>);

impl ParentWindow {
    pub fn new(hwnd: *mut std::ffi::c_void) -> Option<Self> {
        std::ptr::NonNull::new(hwnd).map(Self)
    }
}

unsafe impl Send for ParentWindow {}
unsafe impl Sync for ParentWindow {}

impl raw_window_handle::HasWindowHandle for ParentWindow {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        use raw_window_handle::{RawWindowHandle, Win32WindowHandle};
        let mut handle =
            Win32WindowHandle::new(std::num::NonZeroIsize::new(self.0.as_ptr() as isize).unwrap());
        handle.hinstance = None;
        let raw = RawWindowHandle::Win32(handle);
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

/// The embedded login page. Created on the UI thread next to the parent window.
pub struct PageLogin {
    view: wry::WebView,
    answer_fn: String,
    capability: String,
    pub notes: Vec<String>,
}

fn random_hex(bytes: usize) -> String {
    // Deterministic-ish nonce source good enough for a per-view capability tag.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut state = nanos as u64 ^ 0x9E37_79B9_7F4A_7C15;
    let mut out = String::new();
    for _ in 0..bytes {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        out.push_str(&format!("{:02x}", (state >> 33) as u8));
    }
    out
}

impl PageLogin {
    /// Create the login page as a child of `parent`, relaying the page's API
    /// requests through `net_tx` (the net actor answers them).
    pub fn new(
        parent: &ParentWindow,
        background: (u8, u8, u8),
        net_tx: FlumeSender<Command>,
        on_link: impl Fn(String) + 'static,
    ) -> Result<Self, String> {
        let capability = format!("{}:", random_hex(16));
        let answer_fn = format!("__rustcord_{}", random_hex(12));
        let api_prefix = format!("api:{capability}");
        let note_prefix = format!("note:{capability}");

        let script = build_init_script(&capability, &answer_fn, MAX_PAGE_REQUEST);

        let net_tx_api = net_tx.clone();
        let ipc_api = api_prefix.clone();
        let ipc_note = note_prefix.clone();
        let view = WebViewBuilder::new()
            .with_url(WEB_LOGIN_URL)
            .with_user_agent(aether_common::endpoints::USER_AGENT)
            .with_incognito(true)
            .with_devtools(false)
            .with_background_color((background.0, background.1, background.2, 255))
            .with_initialization_script(script)
            .with_navigation_handler(move |url: String| {
                if allowed_navigation(&url) {
                    return true;
                }
                if url.starts_with("http") {
                    on_link(url.clone());
                }
                false
            })
            .with_new_window_req_handler(|url: String, _| {
                if url.starts_with("http") {
                    // Handled by the navigation handler path in practice; deny
                    // in-engine popups so everything stays in one window.
                    let _ = url;
                }
                wry::NewWindowResponse::Deny
            })
            .with_ipc_handler(move |req| {
                let body = req.into_body();
                if let Some(payload) = body.strip_prefix(&ipc_api) {
                    // {"id","method","url","headers","body"}
                    if let Ok(call) = serde_json::from_str::<serde_json::Value>(payload) {
                        if payload.len() <= MAX_PAGE_REQUEST {
                            let id = call["id"].as_str().unwrap_or_default().to_string();
                            let method = call["method"].as_str().unwrap_or("GET").to_string();
                            let url = call["url"].as_str().unwrap_or_default().to_string();
                            let headers: Vec<(String, String)> = call["headers"]
                                .as_array()
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|pair| {
                                            let arr = pair.as_array()?;
                                            Some((
                                                arr.first()?.as_str()?.to_string(),
                                                arr.get(1)?.as_str()?.to_string(),
                                            ))
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            let body = call["body"].as_str().map(String::from);
                            let _ = net_tx_api.send(Command::PageRequest {
                                id,
                                method,
                                url,
                                headers,
                                body,
                            });
                        }
                    }
                } else if let Some(note) = body.strip_prefix(&ipc_note) {
                    tracing::info!("[login page] {note}");
                }
            })
            .build_as_child(parent)
            .map_err(|e| format!("could not build the login page (WebView2 runtime?): {e}"))?;

        Ok(Self {
            view,
            answer_fn,
            capability,
            notes: Vec::new(),
        })
    }

    /// Move/resize the page with its parent window (physical pixels).
    pub fn set_bounds(&self, x: i32, y: i32, width: u32, height: u32) {
        let _ = self.view.set_bounds(wry::Rect {
            position: Position::Physical(PhysicalPosition::new(x, y)),
            size: Size::Physical(PhysicalSize::new(width, height)),
        });
    }

    /// Hand one answer to the page (called on the UI thread).
    pub fn deliver(&self, answer: &PageAnswer) {
        let json = serde_json::to_string(answer).unwrap_or_else(|_| r#"{"error":true}"#.into());
        let _ = self
            .view
            .evaluate_script(&format!("window.{0}&&window.{0}({json});", self.answer_fn));
    }

    /// Hide the page and empty it so Discord's app stops loading behind us.
    pub fn retire(&self) {
        let _ = self.view.set_visible(false);
        let _ = self.view.load_url("about:blank");
    }

    #[allow(dead_code)]
    pub fn capability(&self) -> &str {
        &self.capability
    }
}

/// Which navigations stay in the page: Discord (and hCaptcha's assets), like
/// RustCord's `allowed_navigation`.
fn allowed_navigation(url: &str) -> bool {
    match url::Url::parse(url) {
        Ok(u) => {
            let host = u.host_str().unwrap_or("");
            (host == "discord.com" || host.ends_with(".discord.com") || host == "newassets.hcaptcha.com")
                && (u.scheme() == "https" || url == "about:blank")
                || url == "about:blank"
        }
        Err(_) => url == "about:blank",
    }
}

/// The initialization script: relay the page's Discord API traffic to the
/// client, keep passkey sign-in working in an embedded engine, and read the
/// login's outcome. Modeled on RustCord's `login-handoff.js`.
fn build_init_script(capability: &str, answer_fn: &str, max_request: usize) -> String {
    let js = r#"
(function () {
  "use strict";
  var CAP = "__CAP__";
  var ANSWER = "__ANSWER__";
  var MAX = __MAX__;
  var waiting = {};
  var lastId = 0;
  var delivered = false;

  var post = function (message) { try { window.ipc.postMessage(message); } catch (e) {} };

  // The client's answer for a relayed request arrives here.
  window[ANSWER] = function (id, answer) {
    var settle = waiting[id];
    if (settle) { delete waiting[id]; settle(answer); }
  };

  var relay = function (method, url, headers, body) {
    return new Promise(function (resolve) {
      var id = (++lastId) + "-" + Math.random().toString(36).slice(2);
      var timer = setTimeout(function () { delete waiting[id]; resolve({ error: true }); }, 90000);
      waiting[id] = function (a) { clearTimeout(timer); resolve(a); };
      var message = JSON.stringify({ id: id, method: method, url: url, headers: headers, body: body });
      if (new TextEncoder().encode(message).length > MAX) { delete waiting[id]; clearTimeout(timer); resolve({ error: true }); return; }
      post("api:" + CAP + message);
    });
  };

  // Only Discord's API is relayed; everything else the page fetches itself.
  var isApi = function (u) {
    try {
      var x = new URL(u, location.href);
      return x.origin === "https://discord.com" && /^\/api\/v\d+\//.test(x.pathname);
    } catch (e) { return false; }
  };

  var asResponse = function (a) {
    if (a.held) return new Response("", { status: 204, statusText: "No Content" });
    if (a.error) return new Response("", { status: 0 });
    var h = new Headers();
    for (var i = 0; i < (a.headers || []).length; i++) {
      try { h.append(a.headers[i][0], a.headers[i][1]); } catch (e) {}
    }
    var text = a.base64 ? atob(a.body) : a.body;
    return new Response(text, { status: a.status, statusText: a.statusText, headers: h });
  };

  // A sign-in answer carries the token: the client takes it and never gives it
  // to the page, so we note what Discord asked for next (2FA, captcha) only.
  var inspect = function (a) {
    if (a.held || a.error) return;
    if (a.status < 400) {
      try {
        var d = JSON.parse(a.base64 ? atob(a.body) : a.body);
        if (d && d.mfa === true) post("note:" + CAP + "Discord asked for a 2FA code");
        else if (d && d.captcha_key) post("note:" + CAP + "Discord asked for a captcha");
      } catch (e) {}
    }
  };

  var collectHeaders = function (h) {
    var out = [];
    var add = function (n, v) { out.push([String(n), String(v)]); };
    if (!h) return out;
    if (typeof h.forEach === "function") { h.forEach(function (v, n) { add(n, v); }); }
    else if (Array.isArray(h)) { for (var i = 0; i < h.length; i++) add(h[i][0], h[i][1]); }
    else { for (var k in h) add(k, h[k]); }
    return out;
  };

  var readBody = function (body) {
    return new Promise(function (resolve) {
      if (body === undefined || body === null) return resolve(null);
      if (typeof body === "string") return resolve(body);
      try { new Response(body).text().then(resolve, function () { resolve(null); }); }
      catch (e) { resolve(null); }
    });
  };

  // fetch
  var nativeFetch = window.fetch;
  if (nativeFetch) {
    window.fetch = function (input, init) {
      var method = (init && init.method) || (input && input.method) || "GET";
      var url = typeof input === "string" ? new URL(input, location.href).href
        : (input && input.url) || String(input);
      if (!isApi(url)) return nativeFetch(input, init);
      var headers = collectHeaders(init && init.headers);
      if (input && input.headers) headers = headers.concat(collectHeaders(input.headers));
      return readBody(init && init.body).then(function (body) {
        return relay(String(method).toUpperCase(), url, headers, body).then(function (a) {
          inspect(a);
          return asResponse(a);
        });
      });
    };
  }

  // XMLHttpRequest (Discord's login page mostly uses this)
  var XHR = XMLHttpRequest.prototype;
  var xopen = XHR.open, xsend = XHR.send, xset = XHR.setRequestHeader;
  var xurls = new WeakMap(), xcalls = new WeakMap();
  var OWN = ["readyState", "status", "statusText", "response", "responseText",
             "responseXML", "responseURL", "getResponseHeader", "getAllResponseHeaders"];
  var put = function (xhr, vals, gets) {
    for (var k in vals) Object.defineProperty(xhr, k, { value: vals[k], configurable: true });
    for (var g in (gets || {})) Object.defineProperty(xhr, g, { get: gets[g], configurable: true });
  };
  var fire = function (xhr, t, sz) {
    try {
      xhr.dispatchEvent(t === "readystatechange" ? new Event(t)
        : new ProgressEvent(t, sz === undefined ? {} : { lengthComputable: true, loaded: sz, total: sz }));
    } catch (e) {}
  };
  var isText = function (xhr) { return xhr.responseType === "" || xhr.responseType === "text"; };
  var textOnly = function (xhr, get) {
    return function () {
      if (!isText(xhr)) throw new DOMException("InvalidStateError");
      return get();
    };
  };
  var dead = function (xhr, call) {
    put(xhr, { readyState: 4, status: 0, statusText: "", responseURL: "", responseXML: null,
               getResponseHeader: function () { return null; },
               getAllResponseHeaders: function () { return ""; } },
      { response: function () { return isText(xhr) ? "" : null; },
        responseText: textOnly(xhr, function () { return ""; }) });
    fire(xhr, "readystatechange");
    fire(xhr, "error");
    fire(xhr, "loadend");
  };
  XHR.open = function (m, u) {
    for (var i = 0; i < OWN.length; i++) delete this[OWN[i]];
    var prev = xcalls.get(this);
    if (prev) prev.done = true;
    xcalls.delete(this);
    xurls.set(this, String(u));
    if (isApi(String(u))) {
      var call = { method: String(m).toUpperCase(), url: new URL(String(u), location.href).href,
                   headers: [], done: false };
      xcalls.set(this, call);
    }
    return xopen.apply(this, arguments);
  };
  XHR.setRequestHeader = function (n, v) {
    xset.apply(this, arguments);
    var call = xcalls.get(this);
    if (!call) return;
    var same = null;
    for (var i = 0; i < call.headers.length; i++) {
      if (call.headers[i][0].toLowerCase() === String(n).toLowerCase()) same = call.headers[i];
    }
    if (same) same[1] += ", " + String(v);
    else call.headers.push([String(n), String(v)]);
  };
  XHR.send = function (body) {
    var xhr = this;
    var call = xcalls.get(this);
    if (!call) return xsend.apply(this, arguments);
    call.done = true;
    var live = function () { return xcalls.get(xhr) === call && !call.done; };
    fire(this, "loadstart");
    readBody(body).then(function (text) {
      relay(call.method, call.url, call.headers, text).then(function (a) {
        inspect(a);
        if (a.error || a.held) { dead(xhr, call); return; }
        var hdrs = a.headers || [];
        var hget = function (n) {
          var w = String(n).toLowerCase(), vals = [];
          for (var i = 0; i < hdrs.length; i++) {
            if (hdrs[i][0].toLowerCase() === w) vals.push(hdrs[i][1]);
          }
          return vals.length ? vals.join(", ") : null;
        };
        var text2 = a.base64 ? atob(a.body) : a.body;
        var typed;
        put(xhr, { readyState: 2, status: a.status, statusText: a.statusText,
                   responseURL: call.url, responseXML: null,
                   getResponseHeader: hget,
                   getAllResponseHeaders: function () {
                     return hdrs.map(function (h) { return h[0] + ": " + h[1] + "\r\n"; }).join("");
                   } },
          { response: function () {
              if (xhr.readyState < 3) return isText(xhr) ? "" : null;
              if (typed === undefined) {
                var t = xhr.responseType;
                if (t === "" || t === "text") typed = text2;
                else if (t === "json") { try { typed = JSON.parse(text2); } catch (e) { typed = null; } }
                else typed = null;
              }
              return typed;
            },
            responseText: textOnly(xhr, function () { return text2; }) });
        fire(xhr, "readystatechange");
        if (!live()) return;
        put(xhr, { readyState: 3 });
        fire(xhr, "readystatechange");
        fire(xhr, "progress", text2.length);
        call.done = true;
        put(xhr, { readyState: 4 });
        fire(xhr, "readystatechange");
        fire(xhr, "load", text2.length);
        fire(xhr, "loadend", text2.length);
      });
    });
  };

  // Passkeys in an embedded engine: conditional mediation (silent autofill)
  // answers immediately, Discord rejects it and the passkey sign-in wedges.
  // Declining it keeps the page's "Sign in with a passkey" link working, and
  // that link prompts the platform authenticator (Windows Hello) natively.
  if (window.PublicKeyCredential) {
    try { PublicKeyCredential.isConditionalMediationAvailable = function () { return Promise.resolve(false); }; } catch (e) {}
    try {
      var caps = PublicKeyCredential.getClientCapabilities;
      if (typeof caps === "function") {
        PublicKeyCredential.getClientCapabilities = function () {
          return caps.call(PublicKeyCredential).then(function (c) {
            var merged = {}; for (var k in c) merged[k] = c[k];
            merged.conditionalGet = false;
            return merged;
          });
        };
      }
    } catch (e) {}
  }
  if (navigator.credentials && navigator.credentials.get) {
    var nativeGet = navigator.credentials.get.bind(navigator.credentials);
    navigator.credentials.get = function (options) {
      var passkey = !!(options && options.publicKey);
      var conditional = !!(options && options.mediation === "conditional");
      if (passkey && conditional) {
        return Promise.reject(new DOMException("Passkey autofill isn't available.", "NotAllowedError"));
      }
      if (passkey) post("note:" + CAP + "passkey: waiting for the platform authenticator");
      return nativeGet(options).then(function (result) {
        if (passkey) post("note:" + CAP + "passkey accepted");
        return result;
      }, function (error) {
        var name = error && error.name;
        var dismissed = name === "NotAllowedError" || name === "AbortError";
        if (passkey) post("note:" + CAP + "passkey: " + name + (dismissed ? " (dismissed)" : ""));
        throw error;
      });
    };
  }
})();
"#;
    js.replace("__CAP__", capability)
        .replace("__ANSWER__", answer_fn)
        .replace("__MAX__", &max_request.to_string())
}

/// Find the application's main window (our own title) for `build_as_child`.
#[cfg(windows)]
pub fn find_main_window_hwnd(title: &str) -> Option<*mut std::ffi::c_void> {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd.is_null() {
        None
    } else {
        Some(hwnd as *mut std::ffi::c_void)
    }
}

#[cfg(not(windows))]
pub fn find_main_window_hwnd(_title: &str) -> Option<*mut std::ffi::c_void> {
    None
}

/// The parent window's client rectangle in screen coordinates.
#[cfg(windows)]
pub fn client_rect_screen(hwnd: *mut std::ffi::c_void) -> Option<(i32, i32, u32, u32)> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
    unsafe {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetClientRect(hwnd as *mut _, &mut rect) == 0 {
            return None;
        }
        let mut point = POINT { x: 0, y: 0 };
        ClientToScreen(hwnd as *mut _, &mut point);
        Some((
            point.x,
            point.y,
            (rect.right - rect.left) as u32,
            (rect.bottom - rect.top) as u32,
        ))
    }
}

#[cfg(not(windows))]
pub fn client_rect_screen(_hwnd: *mut std::ffi::c_void) -> Option<(i32, i32, u32, u32)> {
    None
}