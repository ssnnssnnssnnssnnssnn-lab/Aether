//! Shared rich profile blocks used by the profile popout card and the DM
//! profile panel: Rich Presence activity card, About Me, connections, server
//! roles, etc. Blocks are measured first (so callers can size a card), then
//! drawn in order at a given x/y/width.

use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Vec2};
use eframe::epaint::text::Galley;

use aether_models::{Activity, ConnectedAccount};

use crate::app::AetherApp;
use crate::theme;

pub enum Block {
    Gap(f32),
    Divider,
    /// Small uppercase section heading (ABOUT ME, MEMBER SINCE, ROLES…).
    Label(String),
    /// Single-line text (ellipsized to the available width).
    Line { text: String, size: f32, color: Color32 },
    /// Wrapped multi-line text (galley laid out at the card width).
    Text { galley: Arc<Galley> },
    /// Rich presence activity card (image + title/details/state/time).
    Activity(Activity),
    /// Connected accounts (Steam, Spotify, GitHub…).
    Connections(Vec<ConnectedAccount>),
    /// Server role chips.
    Roles(Vec<(String, Option<u32>)>),
}

fn block_height(b: &Block) -> f32 {
    match b {
        Block::Gap(g) => *g,
        Block::Divider => 11.0,
        Block::Label(_) => 19.0,
        Block::Line { size, .. } => *size + 7.0,
        Block::Text { galley } => galley.size().y + 8.0,
        Block::Activity(_) => 70.0,
        Block::Connections(a) => (a.len() as f32) * 28.0 + 4.0,
        Block::Roles(_) => 26.0,
    }
}

pub fn total_height(blocks: &[Block]) -> f32 {
    blocks.iter().map(block_height).sum()
}

/// Build a wrapped text block using the context's font layout.
pub fn wrapped(ctx: &egui::Context, text: &str, size: f32, color: Color32, wrap_w: f32) -> Block {
    let galley = ctx.fonts(|f| {
        f.layout(
            text.to_string(),
            FontId::proportional(size),
            color,
            wrap_w.max(40.0),
        )
    });
    Block::Text { galley }
}

pub fn draw(app: &AetherApp, ui: &mut egui::Ui, x: f32, y0: f32, w: f32, blocks: &[Block]) -> f32 {
    let mut y = y0;
    for b in blocks {
        match b {
            Block::Gap(_) => {}
            Block::Divider => {
                theme::hdivider(ui.painter(), y + 5.0, x + 2.0, x + w - 2.0, theme::DIVIDER());
            }
            Block::Label(text) => {
                ui.painter().text(
                    Pos2::new(x + 2.0, y + 1.0),
                    Align2::LEFT_TOP,
                    text,
                    FontId::proportional(10.5),
                    theme::TEXT_MUTED(),
                );
            }
            Block::Line { text, size, color } => {
                theme::text_fit(
                    ui.painter(),
                    Pos2::new(x + 2.0, y + *size * 0.5 + 1.0),
                    Align2::LEFT_CENTER,
                    text,
                    *size,
                    *color,
                    w - 4.0,
                );
            }
            Block::Text { galley } => {
                ui.painter()
                    .galley(Pos2::new(x + 2.0, y), galley.clone(), theme::TEXT_NORMAL());
            }
            Block::Activity(activity) => {
                let painter = ui.painter().clone();
                draw_activity(app, &painter, x, y, w, activity);
            }
            Block::Connections(accounts) => {
                let mut cy = y;
                for acc in accounts {
                    let row = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(w, 24.0));
                    let url = connection_url(acc);
                    let clickable = url.is_some();
                    let resp = ui.interact(
                        row,
                        Id::new("profile-connection")
                            .with(acc.kind.clone())
                            .with(acc.id.clone()),
                        if clickable {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let resp = if clickable {
                        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                    } else {
                        resp
                    };
                    let hovered = resp.hovered() && clickable;
                    let bg = if hovered {
                        theme::rgba(0x97979f, 31)
                    } else {
                        theme::c(0x1e1f22)
                    };
                    let painter = ui.painter();
                    theme::round_rect(painter, row, 4.0, bg);
                    let kind = capitalize_kind(&acc.kind);
                    let text = if acc.name.is_empty() {
                        kind.clone()
                    } else {
                        format!("{kind} · {}", acc.name)
                    };
                    let icon_space = if clickable { 18.0 } else { 0.0 };
                    let fg = if hovered {
                        theme::TEXT_BRIGHT()
                    } else {
                        theme::TEXT_NORMAL()
                    };
                    theme::text_fit(
                        painter,
                        Pos2::new(row.left() + 10.0, row.center().y),
                        Align2::LEFT_CENTER,
                        &text,
                        12.5,
                        fg,
                        (w - 20.0 - icon_space).max(20.0),
                    );
                    if acc.verified {
                        // Draw the verification check as a vector glyph (the
                        // Unicode ✓ is not part of Discord's bundled fonts).
                        let tw = theme::measure(painter, &text, FontId::proportional(12.5))
                            .x
                            .min((w - 34.0 - icon_space).max(0.0));
                        crate::icons::draw(
                            painter,
                            crate::icons::Icon::Check,
                            Rect::from_center_size(
                                Pos2::new(row.left() + 10.0 + tw + 12.0, row.center().y),
                                Vec2::splat(13.0),
                            ),
                            theme::TEXT_MUTED(),
                            1.7,
                        );
                    }
                    if clickable {
                        crate::icons::draw(
                            painter,
                            crate::icons::Icon::Link,
                            Rect::from_center_size(
                                Pos2::new(row.right() - 12.0, row.center().y),
                                Vec2::splat(12.0),
                            ),
                            if hovered {
                                theme::TEXT_BRIGHT()
                            } else {
                                theme::TEXT_MUTED()
                            },
                            1.5,
                        );
                    }
                    let resp = resp.on_hover_text(format!("Open {kind} profile"));
                    let clicked = resp.clicked();
                    if clicked {
                        if let Some(url) = url {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        }
                    }
                    cy += 28.0;
                }
            }
            Block::Roles(roles) => {
                let painter = ui.painter();
                let mut cx = x + 2.0;
                for (name, color) in roles {
                    let width = theme::measure(painter, name, FontId::proportional(11.0)).x + 26.0;
                    if cx + width > x + w {
                        break;
                    }
                    let chip = Rect::from_min_size(Pos2::new(cx, y), Vec2::new(width, 20.0));
                    theme::round_rect(painter, chip, 9.0, theme::c(0x2b2d31));
                    painter.circle_filled(Pos2::new(cx + 10.0, chip.center().y), 3.5, {
                        let c = color.unwrap_or(0x949ba4);
                        Color32::from_rgb(
                            ((c >> 16) & 0xff) as u8,
                            ((c >> 8) & 0xff) as u8,
                            (c & 0xff) as u8,
                        )
                    });
                    painter.text(
                        Pos2::new(cx + 18.0, chip.center().y),
                        Align2::LEFT_CENTER,
                        name,
                        FontId::proportional(11.0),
                        theme::TEXT_NORMAL(),
                    );
                    cx += width + 6.0;
                }
            }
        }
        y += block_height(b);
    }
    y
}

fn encode_uri(s: &str, keep_colon: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved || (keep_colon && b == b':') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// External profile URL for a connected account, matching the official
/// client's platform `getPlatformUserUrl` implementations (build 698700,
/// platform registry in the web bundle around module `573648`).
pub fn connection_url(acc: &ConnectedAccount) -> Option<String> {
    let kind = acc.kind.to_ascii_lowercase();
    let id = acc.id.trim();
    let name = acc.name.trim();
    let url = match kind.as_str() {
        "twitch" => format!("https://www.twitch.tv/{}", encode_uri(name, false)),
        "youtube" => format!(
            "https://www.youtube.com/channel/{}",
            encode_uri(id, false)
        ),
        "bluesky" => format!("https://bsky.app/profile/{}", encode_uri(id, true)),
        "steam" => format!(
            "https://steamcommunity.com/profiles/{}",
            encode_uri(id, false)
        ),
        "reddit" => format!("https://www.reddit.com/u/{}", encode_uri(name, false)),
        "twitter_legacy" => format!("https://twitter.com/{}", encode_uri(name, false)),
        "twitter" => format!("https://x.com/{}", encode_uri(name, false)),
        "spotify" => format!(
            "https://open.spotify.com/user/{}",
            encode_uri(id, false)
        ),
        "github" => format!("https://github.com/{}", encode_uri(name, false)),
        "roblox" => format!(
            "https://roblox.com/users/{}/profile",
            encode_uri(id, false)
        ),
        "ebay" => format!("https://www.ebay.com/usr/{}", encode_uri(name, false)),
        "tiktok" => {
            if name.is_empty() {
                return None;
            }
            format!("https://www.tiktok.com/@{}", encode_uri(name, false))
        }
        "instagram" => format!("https://www.instagram.com/{}", encode_uri(name, false)),
        "facebook" => format!("https://www.facebook.com/{}", encode_uri(name, false)),
        "paypal" => {
            if name.is_empty() {
                return None;
            }
            format!("https://www.paypal.me/{}", encode_uri(name, false))
        }
        "skype" => format!("skype:{}?userinfo", encode_uri(id, false)),
        _ => {
            if id.starts_with("https://") || id.starts_with("http://") {
                id.to_string()
            } else {
                return None;
            }
        }
    };
    Some(url)
}

fn draw_activity(app: &AetherApp, painter: &Painter, x: f32, y: f32, w: f32, act: &Activity) {
    let img_size = 60.0;
    let img = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(img_size));
    let tex = act.large_image_url().and_then(|url| {
        app.textures.request(&url);
        app.textures.get(&url)
    });
    match tex {
        Some(t) => {
            theme::round_rect(painter, img, 10.0, theme::c(0x1e1f22));
            painter.image(
                t.id(),
                img,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => {
            theme::round_rect(painter, img, 12.0, theme::c(0x1e1f22));
            let initial = act
                .name
                .chars()
                .next()
                .map(|c| c.to_uppercase().collect::<String>())
                .unwrap_or_default();
            painter.text(
                img.center(),
                Align2::CENTER_CENTER,
                initial,
                FontId::proportional(24.0),
                theme::TEXT_MUTED(),
            );
        }
    }
    // Small secondary badge (album / app icon) in the bottom-right corner.
    if let Some(t) = act.small_image_url().and_then(|url| {
        app.textures.request(&url);
        app.textures.get(&url)
    }) {
        let small = Rect::from_min_size(
            Pos2::new(img.right() - 22.0, img.bottom() - 22.0),
            Vec2::splat(22.0),
        );
        painter.circle_filled(small.center(), 12.0, theme::c(0x232428));
        painter.image(
            t.id(),
            small.shrink(2.0),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let (title, details, state, time) = act.card_lines(now_ms);
    let tx = x + img_size + 12.0;
    let tw = (w - img_size - 12.0).max(40.0);
    let mut lines: Vec<(String, f32, Color32)> = vec![(title, 14.0, theme::TEXT_BRIGHT())];
    if let Some(d) = details {
        lines.push((d, 12.5, theme::TEXT_NORMAL()));
    }
    if let Some(s) = state {
        lines.push((s, 12.0, theme::TEXT_MUTED()));
    }
    if let Some(t) = time {
        lines.push((t, 11.5, theme::TEXT_FAINT()));
    }
    let mut ly = y + 2.0;
    for (text, size, color) in lines {
        if ly + size > y + 70.0 {
            break;
        }
        theme::text_fit(
            painter,
            Pos2::new(tx, ly + size * 0.5 + 1.0),
            Align2::LEFT_CENTER,
            &text,
            size,
            color,
            tw,
        );
        ly += size + 4.5;
    }
}

pub fn capitalize_kind(kind: &str) -> String {
    match kind.to_ascii_lowercase().as_str() {
        "steam" => "Steam".into(),
        "spotify" => "Spotify".into(),
        "github" => "GitHub".into(),
        "youtube" => "YouTube".into(),
        "twitch" => "Twitch".into(),
        "twitter" => "Twitter".into(),
        "reddit" => "Reddit".into(),
        "epicgames" => "Epic Games".into(),
        "battlenet" => "Battle.net".into(),
        "riotgames" => "Riot Games".into(),
        "leagueoflegends" => "League of Legends".into(),
        "tiktok" => "TikTok".into(),
        "playstation" => "PlayStation".into(),
        "xbox" => "Xbox".into(),
        "crunchyroll" => "Crunchyroll".into(),
        "roblox" => "Roblox".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(kind: &str, id: &str, name: &str) -> ConnectedAccount {
        ConnectedAccount {
            kind: kind.into(),
            id: id.into(),
            name: name.into(),
            verified: false,
        }
    }

    #[test]
    fn connected_account_urls_match_official_platforms() {
        assert_eq!(connection_url(&acc("github", "1", "nyx-dev")).as_deref(), Some("https://github.com/nyx-dev"));
        assert_eq!(connection_url(&acc("steam", "76561198000000000", "Nyx")).as_deref(), Some("https://steamcommunity.com/profiles/76561198000000000"));
        assert_eq!(connection_url(&acc("spotify", "nyxuser", "Nyx")).as_deref(), Some("https://open.spotify.com/user/nyxuser"));
        assert_eq!(connection_url(&acc("twitter", "1", "nyx")).as_deref(), Some("https://x.com/nyx"));
        assert_eq!(connection_url(&acc("twitter_legacy", "1", "nyx")).as_deref(), Some("https://twitter.com/nyx"));
        assert_eq!(connection_url(&acc("youtube", "UC123", "Nyx")).as_deref(), Some("https://www.youtube.com/channel/UC123"));
        assert_eq!(connection_url(&acc("twitch", "1", "nyx")).as_deref(), Some("https://www.twitch.tv/nyx"));
        assert_eq!(connection_url(&acc("reddit", "1", "nyx")).as_deref(), Some("https://www.reddit.com/u/nyx"));
        assert_eq!(connection_url(&acc("roblox", "42", "nyx")).as_deref(), Some("https://roblox.com/users/42/profile"));
        assert_eq!(connection_url(&acc("bluesky", "nyx.bsky.social", "Nyx")).as_deref(), Some("https://bsky.app/profile/nyx.bsky.social"));
        assert_eq!(connection_url(&acc("battlenet", "1", "Nyx")), None);
    }
}
