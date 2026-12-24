//! Aether — native desktop chat client (Rust + egui/eframe).
//!
//! Run with:
//!   cargo run -p aether          (login screen; demo data available in-app)
//!   cargo run -p aether -- --demo
//!   RUST_LOG=debug cargo run -p aether

// GUI-subsystem app: no console window when launched from Explorer/Start Menu.
#![cfg_attr(
    all(windows, not(debug_assertions)),
    windows_subsystem = "windows"
)]

use aether_net::Net;
use aether_ui::app::AetherApp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    // Hidden mode: `aether --web-login` runs just the sign-in WebView2 window.
    // The main app spawns this as a child process (see aether_auth::webview).
    if std::env::args().any(|a| a == "--web-login") {
        return aether_auth::webview::run_login_window().map_err(|e| e.into());
    }

    // Debug aid: AETHER_DEBUG_PASSKEY=1 runs the native passkey flow once at
    // startup (challenge + Windows Hello) and prints the outcome.
    if std::env::var("AETHER_DEBUG_PASSKEY").as_deref() == Ok("1") {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        match rt.block_on(aether_auth::passkey::login()) {
            Ok(token) => println!("PASSKEY-LOGIN-OK token={}…", &token[..token.len().min(8)]),
            Err(e) => println!("PASSKEY-LOGIN-ERR {e}"),
        }
        return Ok(());
    }

    // Debug aid: AETHER_DEBUG_WEBVIEW=2 starts the full app and opens the sign-in
    // window from the background (reproduces the in-app passkey/CAPTCHA click path).
    if std::env::var("AETHER_DEBUG_WEBVIEW").as_deref() == Ok("2") {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let (tx, _rx) = flume::unbounded::<String>();
            aether_auth::webview::open_login(tx);
            let _ = tx; // keep channel open; messages are dropped
        });
    }

    // Persist panics to a file: release builds are GUI-subsystem (no console).
    let log_path = std::env::temp_dir().join("aether-crash.log");
    let hook_path = log_path.clone();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into());
        let msg = format!(
            "--- panic at {} ---\n{}\nbacktrace:\n{}\n",
            location,
            payload,
            std::backtrace::Backtrace::force_capture()
        );
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&hook_path)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(msg.as_bytes())
            });
    }));

    // Debug aid: `aether --crop <in.png> <out.png> <x> <y> <w> <h>` crops a PNG
    // (used to zoom into UI screenshots during review).
    if let Some(a) = std::env::args().nth(1) {
        if a == "--crop" {
            let args: Vec<String> = std::env::args().collect();
            let img = image::open(&args[2]).expect("open input");
            let cropped = img.crop_imm(
                args[4].parse().unwrap(),
                args[5].parse().unwrap(),
                args[6].parse().unwrap(),
                args[7].parse().unwrap(),
            );
            cropped.save(&args[3]).expect("save output");
            return Ok(());
        }
        // Debug aid: `aether --scan <in.png> <y>` prints color runs on a row;
        // `aether --scanx <in.png> <x>` prints runs down a column.
        if a == "--scan" || a == "--scanx" {
            let img = image::open(std::env::args().nth(2).unwrap()).expect("open input").to_rgba8();
            let at: u32 = std::env::args().nth(3).unwrap().parse().unwrap();
            let (w, h) = (img.width(), img.height());
            let mut runs: Vec<((u8, u8, u8, u8), u32)> = Vec::new();
            for i in 0..if a == "--scan" { w } else { h } {
                let px: (u8, u8, u8, u8) = if a == "--scan" {
                    img.get_pixel(i, at).0.into()
                } else {
                    img.get_pixel(at, i).0.into()
                };
                match runs.last_mut() {
                    Some((last, n)) if *last == px => *n += 1,
                    _ => runs.push((px, 1)),
                }
            }
            for ((r, g, b, _aa), n) in runs {
                if true {
                    println!("#{r:02x}{g:02x}{b:02x} x{n}");
                }
            }
            return Ok(());
        }
    }

    let net = Net::spawn();
    let start_demo = std::env::args().any(|a| a == "--demo");
    let with_splash = aether_ui::views::splash::should_show(start_demo);

    // The official Discord splash window is 300x350 (300x300 on macOS),
    // frameless, non-resizable and centered. Once startup finishes the app
    // resizes this same viewport to the 1400x860 main client.
    let (initial_size, min_size) = if with_splash {
        (
            [aether_ui::views::splash::WIDTH, aether_ui::views::splash::HEIGHT],
            [aether_ui::views::splash::WIDTH, aether_ui::views::splash::HEIGHT],
        )
    } else {
        ([1400.0, 860.0], [960.0, 560.0])
    };

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Aether")
            .with_inner_size(initial_size)
            .with_min_inner_size(min_size)
            .with_resizable(!with_splash)
            // Frameless: the app draws Discord's own title bar (back/forward,
            // centered context title, window controls) and edge resize zones.
            .with_decorations(false),
        // Match Discord's `center: true` on the splash (and center the main
        // window on first launch too).
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Aether",
        options,
        Box::new(move |cc| {
            Ok(Box::new(AetherApp::new(cc, net, start_demo)) as Box<dyn eframe::App>)
        }),
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}
