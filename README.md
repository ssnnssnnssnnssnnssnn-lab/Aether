# Aether

A native desktop chat client written in Rust, with a Discord-style dark UI and
official-client behaviour. It runs on Windows 10/11 (64-bit).

> **Disclaimer.** Aether is an unofficial third-party client. Using Discord
> through a non-official client may violate Discord's Terms of Service and can
> put your account at risk. It ships with no credentials and talks only to
> official Discord domains. The UI can be explored offline with built-in demo
> data (**Just exploring? Open the UI with demo data** on the login screen).

## Install

1. Download the latest **`Aether-Setup-<version>.exe`** from
   [Releases](https://github.com/ssnnssnnssnnssnnssnn-lab/Aether/releases).
2. Run the installer. It installs for the current user by default, creates
   Start Menu and optional Desktop shortcuts, and registers an uninstaller.
3. Launch **Aether** from the Start Menu.

The Microsoft Edge WebView2 Runtime is only needed for the embedded Discord
login page (it is preinstalled on Windows 11 and most Windows 10 systems).

## Features

- **Official startup flow**: centered 300×350 frameless Discord splash window
  with the bundled animated connecting WebP, updater status text, and progress
  bar states, resizing into the main client, then the official full-window
  connecting screen (64-frame animated spinner, "Did you know" tips, and the
  10-second connection-problems footer) before login or the main UI.
- **Discord-style shell**: frameless title bar, guild rail, channel/DM sidebar,
  virtualized message feed, member list, DM profile panel and floating account
  panel.
- **Login options**: email/password, 2FA code, passkey, QR remote-auth,
  in-app password recovery (redeem Discord's emailed reset or one-time login
  link inside Aether and set a new password without opening Discord), and
  sign-in through Discord's own login page (for CAPTCHA).
- **Messaging**: replies, mentions, threads, pinned messages, message search,
  reactions, spoiler reveals, markdown, message delete flow, group DMs, and
  image/GIF attachments rendered inline.
- **Polls**: official Create a Poll modal (question, answers with optional
  emoji, multiple answers, duration), poll cards with radio/checkbox voting,
  live results, Remove Vote / Show results, optimistic updates and gateway
  vote sync, plus the official PollsIcon in the composer "+" menu.
- **Emoji, stickers and GIFs**: full default emoji picker with search, custom
  guild emoji tokens, default and custom stickers (PNG, APNG, GIF, Lottie) and
  a Klipy GIF picker.
- **Friends & profiles**: friends, pending requests, blocked users, add-friend,
  rich presence, and real profiles from Discord's API.
- **Nitro display-name styles**: official display-name fonts, palettes and
  contrast adjustment, smooth gradient rendering for Solid, Gradient, Glow,
  Neon, Toon, Pop, Gummy and animated flowing Prism name effects.
- **Settings**: modal settings window with Account, Data & Privacy, Billing,
  Voice & Video, Appearance, Notifications, Game Activity, Connected Apps and
  more, including Account Standing, logged-in devices, and account editing.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Enter` | Send message |
| `Shift+Enter` | New line |
| `Ctrl+K` | Quick switcher |
| `Ctrl+F` | Focus channel search |
| `Ctrl+,` | Open/close settings |
| `Esc` | Close popover / dialog / settings |
| `Alt+Left` / `Alt+Right` | Navigate back/forward |

## Build from source

Requirements: Rust (stable, MSVC toolchain) and
[Inno Setup 6](https://jrsoftware.org/isinfo.php) for the installer.

```powershell
cargo test --workspace
cargo build --release
```

The binary is written to `target\release\aether.exe`. The embedded browser
login also needs `vendor\WebView2Loader.dll` next to the executable.

### Build the Windows installer

```powershell
winget install --id JRSoftware.InnoSetup -e
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
```

Output:

- `dist\Aether-Setup-<version>.exe`
- `dist\SHA256SUMS-<version>.txt`

Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds the
installer on a Windows runner and attaches it to a GitHub Release.

## Project layout

| Path | Purpose |
| --- | --- |
| `crates/aether` | Application entry point |
| `crates/aether-ui` | egui interface, views, markdown and theme |
| `crates/aether-net` | REST API, gateway and background network actor |
| `crates/aether-auth` | Login, passkey, QR and WebView sign-in |
| `crates/aether-models` | Discord data models |
| `crates/aether-cache` | Image and animation decoding cache |
| `crates/aether-common` | Endpoints, events and shared helpers |
| `installer/` | Inno Setup installer script |
| `scripts/` | Installer build script |
| `assets/` | App icon |
