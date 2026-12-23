//! Shared rich profile blocks used by the profile popout card and the DM
//! profile panel: Rich Presence activity card, About Me, connections, server
//! roles, etc. Blocks are measured first (so callers can size a card), then
//! drawn in order at a given x/y/width.

use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Vec2};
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

pub fn draw(app: &AetherApp, painter: &Painter, x: f32, y0: f32, w: f32, blocks: &[Block]) -> f32 {
    let mut y = y0;
    for b in blocks {
        match b {
            Block::Gap(_) => {}
            Block::Divider => {
                theme::hdivider(painter, y + 5.0, x + 2.0, x + w - 2.0, theme::DIVIDER);
            }
            Block::Label(text) => {
                painter.text(
                    Pos2::new(x + 2.0, y + 1.0),
                    Align2::LEFT_TOP,
                    text,
                    FontId::proportional(10.5),
                    theme::TEXT_MUTED,
                );
            }
            Block::Line { text, size, color } => {
                theme::text_fit(
                    painter,
                    Pos2::new(x + 2.0, y + *size * 0.5 + 1.0),
                    Align2::LEFT_CENTER,
                    text,
                    *size,
                    *color,
                    w - 4.0,
                );
            }
            Block::Text { galley } => {
                painter.galley(Pos2::new(x + 2.0, y), galley.clone(), theme::TEXT_NORMAL);
            }
            Block::Activity(activity) => draw_activity(app, painter, x, y, w, activity),
            Block::Connections(accounts) => {
                let mut cy = y;
                for acc in accounts {
                    let row = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(w, 24.0));
                    theme::round_rect(painter, row, 4.0, theme::c(0x1e1f22));
                    let kind = capitalize_kind(&acc.kind);
                    let mut text = if acc.name.is_empty() {
                        kind
                    } else {
                        format!("{kind} · {}", acc.name)
                    };
                    if acc.verified {
                        text.push_str("  ✓");
                    }
                    theme::text_fit(
                        painter,
                        Pos2::new(row.left() + 10.0, row.center().y),
                        Align2::LEFT_CENTER,
                        &text,
                        12.5,
                        theme::TEXT_NORMAL,
                        w - 20.0,
                    );
                    cy += 28.0;
                }
            }
            Block::Roles(roles) => {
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
                        theme::TEXT_NORMAL,
                    );
                    cx += width + 6.0;
                }
            }
        }
        y += block_height(b);
    }
    y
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
                theme::TEXT_MUTED,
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
    let mut lines: Vec<(String, f32, Color32)> = vec![(title, 14.0, theme::TEXT_BRIGHT)];
    if let Some(d) = details {
        lines.push((d, 12.5, theme::TEXT_NORMAL));
    }
    if let Some(s) = state {
        lines.push((s, 12.0, theme::TEXT_MUTED));
    }
    if let Some(t) = time {
        lines.push((t, 11.5, theme::TEXT_FAINT));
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
