//! Official Discord client icon set.
//!
//! Every Aether UI icon now maps to the corresponding vector icon extracted
//! from the official Discord client (web build 698700) and rasterised into the
//! generated [`crate::official_icon_catalog`]. `Icon::Named("...")` can address
//! any of the 673 bundled official icons directly.

use eframe::egui::{Color32, Painter, Pos2, Rect, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    Hash,
    Speaker,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    ChevronLeft,
    Plus,
    Gear,
    Mic,
    MicOff,
    Headphones,
    HeadphonesOff,
    Search,
    Bell,
    Pin,
    Users,
    Inbox,
    Help,
    Threads,
    Gif,
    Emoji,
    Attach,
    Close,
    Key,
    Qr,
    Compass,
    Dm,
    Check,
    Logout,
    Send,
    Esc,
    Discord,
    Phone,
    Video,
    AddUser,
    Reply,
    Trash,
    Sticker,
    Pencil,
    Shield,
    Palette,
    User,
    // Settings sidebar glyphs (2025 settings redesign).
    Gem,
    Gift,
    Card,
    Accessibility,
    Language,
    Gamepad,
    Link,
    Window,
    /// Three horizontal dots (hover bar "More").
    More,
    /// Two overlapping rounded rectangles (Copy Text / Copy Link).
    Copy,
    /// Chat bubble with an unread dot (Mark Unread).
    MarkUnread,
    /// Official Discord PollsIcon (composer "+" menu / poll affordances).
    Poll,
    /// Any icon in the official catalog by snake_case key.
    Named(&'static str),
}

impl Icon {
    /// Official catalog key for this icon.
    pub fn official_name(self) -> &'static str {
        match self {
            Icon::Home => "home",
            Icon::Hash => "hashmark",
            Icon::Speaker => "voice_normal",
            Icon::ChevronDown => "chevron_small_down",
            Icon::ChevronUp => "chevron_small_up",
            Icon::ChevronRight => "chevron_small_right",
            Icon::ChevronLeft => "chevron_small_left",
            Icon::Plus => "plus_medium",
            Icon::Gear => "settings",
            Icon::Mic => "microphone",
            Icon::MicOff => "microphone_slash",
            Icon::Headphones => "headphones",
            Icon::HeadphonesOff => "headphones_slash",
            Icon::Search => "magnifying_glass",
            Icon::Bell => "bell",
            Icon::Pin => "pin",
            Icon::Users => "group",
            Icon::Inbox => "inbox",
            Icon::Help => "circle_question",
            Icon::Threads => "thread",
            Icon::Gif => "gif",
            Icon::Emoji => "reaction",
            Icon::Attach => "plus_medium",
            Icon::Close => "x_small",
            Icon::Key => "key",
            Icon::Qr => "qr_code",
            Icon::Compass => "compass",
            Icon::Dm => "chat",
            Icon::Check => "checkmark_small",
            Icon::Logout => "door_exit",
            Icon::Send => "send_message",
            Icon::Esc => "keyboard",
            Icon::Discord => "clyde",
            Icon::Phone => "phone_call",
            Icon::Video => "video",
            Icon::AddUser => "user_plus",
            Icon::Reply => "arrow_angle_left_up",
            Icon::Trash => "trash",
            Icon::Sticker => "sticker",
            Icon::Pencil => "pencil",
            Icon::Shield => "shield",
            Icon::Palette => "paint_palette",
            Icon::User => "user",
            Icon::Gem => "boost_gem",
            Icon::Gift => "gift",
            Icon::Card => "credit_card",
            Icon::Accessibility => "accessibility",
            Icon::Language => "language",
            Icon::Gamepad => "game_controller",
            Icon::Link => "link",
            Icon::Window => "window_launch",
            Icon::More => "more_horizontal",
            Icon::Copy => "copy",
            Icon::MarkUnread => "chat_mark_unread",
            Icon::Poll => "polls",
            Icon::Named(name) => name,
        }
    }
}

/// Paint an official Discord icon into `rect`, tinted with `color`.
pub fn draw(p: &Painter, icon: Icon, rect: Rect, color: Color32, _sw: f32) {
    crate::official_icons::draw_named(p, icon.official_name(), rect, color);
}

/// Draw an icon centred in a square of `size` px around `center`.
pub fn draw_centered(p: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    draw(
        p,
        icon,
        Rect::from_center_size(center, Vec2::splat(size)),
        color,
        1.8,
    );
}

/// Discord's Clyde mark: rounded controller-face with two eyes and bottom
/// prongs. Kept for callers that need the cutout eyes over a custom fill.
pub fn draw_clyde(p: &Painter, rect: Rect, fg: Color32, bg: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    p.rect_filled(
        Rect::from_center_size(Pos2::new(c.x, c.y - 0.03 * s), Vec2::new(0.86 * s, 0.64 * s)),
        0.25 * s,
        fg,
    );
    for sx in [-1.0f32, 1.0] {
        p.rect_filled(
            Rect::from_center_size(
                Pos2::new(c.x + sx * 0.30 * s, c.y + 0.27 * s),
                Vec2::new(0.26 * s, 0.19 * s),
            ),
            0.09 * s,
            fg,
        );
    }
    p.rect_filled(
        Rect::from_center_size(Pos2::new(c.x, c.y + 0.30 * s), Vec2::new(0.24 * s, 0.13 * s)),
        0.06 * s,
        fg,
    );
    p.circle_filled(Pos2::new(c.x - 0.17 * s, c.y - 0.02 * s), 0.075 * s, bg);
    p.circle_filled(Pos2::new(c.x + 0.17 * s, c.y - 0.02 * s), 0.075 * s, bg);
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ui_icon_maps_to_the_official_catalog() {
        let all = [
            Icon::Home, Icon::Hash, Icon::Speaker, Icon::ChevronDown, Icon::ChevronUp,
            Icon::ChevronRight, Icon::ChevronLeft, Icon::Plus, Icon::Gear, Icon::Mic,
            Icon::MicOff, Icon::Headphones, Icon::HeadphonesOff, Icon::Search, Icon::Bell,
            Icon::Pin, Icon::Users, Icon::Inbox, Icon::Help, Icon::Threads, Icon::Gif,
            Icon::Emoji, Icon::Attach, Icon::Close, Icon::Key, Icon::Qr, Icon::Compass,
            Icon::Dm, Icon::Check, Icon::Logout, Icon::Send, Icon::Esc, Icon::Discord,
            Icon::Phone, Icon::Video, Icon::AddUser, Icon::Reply, Icon::Trash, Icon::Sticker,
            Icon::Pencil, Icon::Shield, Icon::Palette, Icon::User, Icon::Gem, Icon::Gift,
            Icon::Card, Icon::Accessibility, Icon::Language, Icon::Gamepad, Icon::Link,
            Icon::Window, Icon::More, Icon::Copy, Icon::MarkUnread, Icon::Poll,
        ];
        for icon in all {
            let name = icon.official_name();
            assert!(
                crate::official_icon_catalog::find(name).is_some(),
                "missing official icon {name} for {icon:?}"
            );
        }
        assert!(crate::official_icon_catalog::ALL.len() >= 670);
        for key in ["gif", "sticker", "reaction", "shop", "nitro_wheel", "attachment"] {
            let asset = crate::official_icon_catalog::find(key)
                .unwrap_or_else(|| panic!("missing catalog icon {key}"));
            let img = image::load_from_memory(asset.png).expect("catalog png decodes");
            assert_eq!(img.width(), 72);
        }
    }
}
