//! Discord-flavoured markdown: block parsing + inline styling rendered into
//! egui `LayoutJob`s. Supports code blocks, quotes, headings, lists, bold /
//! italic / underline / strike, inline code, spoilers, links, mentions,
//! `@everyone/@here`, custom emoji names and `<t:UNIX:STYLE>` timestamps.

use eframe::egui::{
    self,
    text::{CCursor, LayoutJob, LayoutSection, TextWrapping},
    Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, TextFormat, Vec2,
};
use std::collections::{HashMap, HashSet};

use crate::theme;

// ── Model ───────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Block {
    Paragraph(Vec<Seg>),
    Quote(Vec<Seg>),
    Code { lang: String, code: String },
    Heading { level: u8, segs: Vec<Seg> },
    List { items: Vec<Vec<Seg>>, ordered: bool },
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub text: String,
    pub style: SegStyle,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SegStyle {
    Text,
    Code,
    Bold,
    Italic,
    Underline,
    Strike,
    Spoiler(u64),
    Link(String),
    /// Custom guild emoji token `<:name:id>` (static) or `<a:name:id>`
    /// (animated), rendered as an inline CDN image.
    CustomEmoji { id: String, name: String, animated: bool },
    Mention,
    Timestamp,
    Everyone,
}

/// Resolvers for mention ids / spoiler state, passed by the caller.
pub struct Resolve<'a> {
    pub users: &'a HashMap<u64, String>,
    pub channels: &'a HashMap<u64, String>,
    pub spoilers_revealed: &'a HashSet<u64>,
    /// Texture store used to paint the official emoji PNG sprites inline in
    /// message text (`None` renders plain text, e.g. for previews/tests).
    pub textures: Option<&'a crate::textures::TextureStore>,
}

pub struct RenderResult {
    pub links: Vec<String>,
    pub spoilers_clicked: Vec<u64>,
}

// ── Block parsing ───────────────────────────────────────────────────────────

pub fn parse(content: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut quote: Vec<String> = Vec::new();
    let mut list_items: Vec<Vec<Seg>> = Vec::new();
    let mut list_ordered = false;

    macro_rules! flush_para {
        () => {
            if !para.is_empty() {
                let joined = para.join("\n");
                blocks.push(Block::Paragraph(inline(&joined, 0)));
                para.clear();
            }
        };
    }
    macro_rules! flush_quote {
        () => {
            if !quote.is_empty() {
                let joined = quote.join("\n");
                blocks.push(Block::Quote(inline(&joined, 0)));
                quote.clear();
            }
        };
    }
    macro_rules! flush_list {
        () => {
            if !list_items.is_empty() {
                blocks.push(Block::List {
                    items: std::mem::take(&mut list_items),
                    ordered: list_ordered,
                });
            }
        };
    }

    let mut lines = content.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_start();

        if let Some(rest) = trimmed.strip_prefix("```") {
            flush_para!();
            flush_quote!();
            flush_list!();
            let lang = rest.trim().to_string();
            let mut code_lines: Vec<String> = Vec::new();
            let closed = loop {
                match lines.next() {
                    Some(l) if l.trim_end() == "```" => break true,
                    Some(l) => code_lines.push(l.to_string()),
                    None => break false,
                }
            };
            let _ = closed;
            blocks.push(Block::Code { lang, code: code_lines.join("\n") });
            continue;
        }

        if trimmed.is_empty() {
            flush_para!();
            flush_quote!();
            flush_list!();
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("> ") {
            flush_para!();
            flush_list!();
            quote.push(rest.to_string());
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("# ") {
            flush_para!();
            flush_quote!();
            flush_list!();
            blocks.push(Block::Heading { level: 1, segs: inline(rest, 0) });
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            flush_para!();
            flush_quote!();
            flush_list!();
            blocks.push(Block::Heading { level: 2, segs: inline(rest, 0) });
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("### ") {
            flush_para!();
            flush_quote!();
            flush_list!();
            blocks.push(Block::Heading { level: 3, segs: inline(rest, 0) });
            continue;
        }

        let ordered_item = trimmed
            .split_once(". ")
            .filter(|(n, _)| !n.is_empty() && n.chars().all(|ch| ch.is_ascii_digit()));
        if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            flush_para!();
            flush_quote!();
            if list_ordered {
                flush_list!();
            }
            list_ordered = false;
            list_items.push(inline(rest, 0));
            continue;
        } else if let Some((_, rest)) = ordered_item {
            flush_para!();
            flush_quote!();
            if !list_ordered {
                flush_list!();
            }
            list_ordered = true;
            list_items.push(inline(rest, 0));
            continue;
        }

        flush_quote!();
        flush_list!();
        para.push(line.to_string());
    }
    flush_para!();
    flush_quote!();
    flush_list!();
    blocks
}

// ── Inline parsing ──────────────────────────────────────────────────────────

struct InlineParser {
    segs: Vec<Seg>,
    buf: String,
    stack: Vec<SegStyle>,
    spoiler_counter: u64,
}

impl InlineParser {
    fn flush(&mut self) {
        if !self.buf.is_empty() {
            let style = self.stack.last().cloned().unwrap_or(SegStyle::Text);
            self.segs.push(Seg { text: std::mem::take(&mut self.buf), style });
        }
    }

    fn text(&mut self, rest: &mut Vec<char>) {
        let ch = rest.remove(0);
        self.buf.push(ch);
    }
}

pub fn inline(text: &str, spoiler_base: u64) -> Vec<Seg> {
    let mut p = InlineParser {
        segs: Vec::new(),
        buf: String::new(),
        stack: Vec::new(),
        spoiler_counter: spoiler_base,
    };
    let mut chars: Vec<char> = text.chars().collect();

    while !chars.is_empty() {
        let rest_str: String = chars.iter().take(24).collect();

        // closing delimiters first
        let top = p.stack.last().cloned();
        match &top {
            Some(SegStyle::Bold) if rest_str.starts_with("**") => {
                p.flush();
                p.stack.pop();
                chars.drain(0..2);
                continue;
            }
            Some(SegStyle::Underline) if rest_str.starts_with("__") => {
                p.flush();
                p.stack.pop();
                chars.drain(0..2);
                continue;
            }
            Some(SegStyle::Italic) if rest_str.starts_with('*') => {
                p.flush();
                p.stack.pop();
                chars.drain(0..1);
                continue;
            }
            Some(SegStyle::Italic) if rest_str.starts_with('_') => {
                p.flush();
                p.stack.pop();
                chars.drain(0..1);
                continue;
            }
            Some(SegStyle::Strike) if rest_str.starts_with("~~") => {
                p.flush();
                p.stack.pop();
                chars.drain(0..2);
                continue;
            }
            Some(SegStyle::Spoiler(_)) if rest_str.starts_with("||") => {
                p.flush();
                p.stack.pop();
                chars.drain(0..2);
                continue;
            }
            _ => {}
        }

        if rest_str.starts_with("\\") && chars.len() > 1 {
            let ch = chars[1];
            p.buf.push(ch);
            chars.drain(0..2);
            continue;
        }

        if rest_str.starts_with("`") && p.stack.is_empty() {
            // code span
            if let Some(end_rel) = chars[1..].iter().position(|&ch| ch == '`') {
                p.flush();
                let code: String = chars[1..1 + end_rel].iter().collect();
                p.segs.push(Seg { text: code, style: SegStyle::Code });
                chars.drain(0..end_rel + 2);
                continue;
            }
        }

        if rest_str.starts_with("**") {
            p.flush();
            p.stack.push(SegStyle::Bold);
            chars.drain(0..2);
            continue;
        }
        if rest_str.starts_with("__") {
            p.flush();
            p.stack.push(SegStyle::Underline);
            chars.drain(0..2);
            continue;
        }
        if rest_str.starts_with("~~") {
            p.flush();
            p.stack.push(SegStyle::Strike);
            chars.drain(0..2);
            continue;
        }
        if rest_str.starts_with("||") {
            p.flush();
            p.spoiler_counter += 1;
            p.stack.push(SegStyle::Spoiler(p.spoiler_counter));
            chars.drain(0..2);
            continue;
        }
        if rest_str.starts_with('*') {
            p.flush();
            p.stack.push(SegStyle::Italic);
            chars.drain(0..1);
            continue;
        }
        if rest_str.starts_with('_') {
            p.flush();
            p.stack.push(SegStyle::Italic);
            chars.drain(0..1);
            continue;
        }

        if rest_str.starts_with("<t:") {
            if let Some(seg) = parse_timestamp(&mut chars) {
                p.flush();
                p.segs.push(seg);
                continue;
            }
        }

        if rest_str.starts_with("<@") || rest_str.starts_with("<@!") {
            if let Some(seg) = parse_mention_user(&mut chars) {
                p.flush();
                p.segs.push(seg);
                continue;
            }
        }
        if rest_str.starts_with("<#") {
            if let Some(seg) = parse_mention_channel(&mut chars) {
                p.flush();
                p.segs.push(seg);
                continue;
            }
        }

        if rest_str.starts_with("http://") || rest_str.starts_with("https://") {
            let len = chars
                .iter()
                .position(|&ch| ch.is_whitespace())
                .unwrap_or(chars.len());
            let url: String = chars[..len].iter().collect();
            let url = url.trim_end_matches(&[')', '>', ']'][..]).to_string();
            p.flush();
            p.segs.push(Seg { text: url.clone(), style: SegStyle::Link(url) });
            chars.drain(0..len);
            continue;
        }
        if rest_str.starts_with("<http") {
            if let Some(end) = rest_str.find('>') {
                let url: String = chars[1..end].iter().collect();
                p.flush();
                p.segs.push(Seg { text: url.clone(), style: SegStyle::Link(url) });
                chars.drain(0..end + 1);
                continue;
            }
        }

        if rest_str.starts_with("@everyone") || rest_str.starts_with("@here") {
            let word = if rest_str.starts_with("@everyone") { "@everyone" } else { "@here" };
            p.flush();
            p.segs.push(Seg { text: word.to_string(), style: SegStyle::Everyone });
            chars.drain(0..word.len());
            continue;
        }

        if rest_str.starts_with("<:") || rest_str.starts_with("<a:") {
            if let Some(seg) = parse_custom_emoji(&mut chars) {
                p.flush();
                p.segs.push(seg);
                continue;
            }
        }

        if rest_str.starts_with(':') {
            if let Some(len) = emoji_len(&rest_str) {
                let name: String = chars[1..len - 1].iter().collect();
                let unicode = emoji_unicode(&name);
                p.flush();
                p.segs.push(Seg { text: unicode, style: SegStyle::Text });
                chars.drain(0..len);
                continue;
            }
        }

        p.text(&mut chars);
    }
    p.flush();
    p.segs
}

/// Parse `<:name:id>` (static) / `<a:name:id>` (animated) custom emoji.
fn parse_custom_emoji(chars: &mut Vec<char>) -> Option<Seg> {
    let animated = chars.get(1) == Some(&'a');
    let prefix_len = if animated { 3 } else { 2 }; // "<a:" or "<:"
    if chars.first() != Some(&'<') || chars.get(prefix_len - 1) != Some(&':') {
        return None;
    }
    let close = chars.iter().position(|&c| c == '>')?;
    if close <= prefix_len || close > 100 {
        return None;
    }
    let inner: String = chars[prefix_len..close].iter().collect();
    let (name, id) = inner.split_once(':')?;
    if name.is_empty() || name.chars().count() > 32 {
        return None;
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '~'))
    {
        return None;
    }
    if id.is_empty() || id.len() > 24 || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let id_num: u64 = id.parse().ok()?;
    chars.drain(0..close + 1);
    Some(Seg {
        text: String::new(),
        style: SegStyle::CustomEmoji {
            id: id_num.to_string(),
            name: name.to_string(),
            animated,
        },
    })
}

fn parse_timestamp(chars: &mut Vec<char>) -> Option<Seg> {
    // <t:UNIX:STYLE>
    let close = chars.iter().position(|&ch| ch == '>')?;
    let inner: String = chars[3..close].iter().collect();
    let mut parts = inner.split(':');
    let unix: i64 = parts.next()?.parse().ok()?;
    let style = parts.next().unwrap_or("f").chars().next().unwrap_or('f');
    let text = format_timestamp(unix, style);
    chars.drain(0..close + 1);
    Some(Seg { text, style: SegStyle::Timestamp })
}

fn parse_mention_user(chars: &mut Vec<char>) -> Option<Seg> {
    let close = chars.iter().position(|&ch| ch == '>')?;
    let inner: String = chars[2..close].iter().collect();
    let id: u64 = inner.trim_start_matches('!').parse().ok()?;
    chars.drain(0..close + 1);
    Some(Seg { text: format!("\u{1}<@u:{id}"), style: SegStyle::Mention })
}

fn parse_mention_channel(chars: &mut Vec<char>) -> Option<Seg> {
    let close = chars.iter().position(|&ch| ch == '>')?;
    let id: u64 = chars[2..close].iter().collect::<String>().parse().ok()?;
    chars.drain(0..close + 1);
    Some(Seg { text: format!("\u{1}<@c:{id}"), style: SegStyle::Mention })
}

/// `<t:…>` rendering, matching Discord's styles.
pub fn format_timestamp(unix: i64, style: char) -> String {
    use chrono::{Local, TimeZone};
    let dt = Local
        .timestamp_opt(unix, 0)
        .single()
        .unwrap_or_else(chrono::Local::now);
    match style {
        't' => dt.format("%H:%M").to_string(),
        'T' => dt.format("%H:%M:%S").to_string(),
        'd' => dt.format("%d/%m/%Y").to_string(),
        'D' => dt.format("%B %-d, %Y").to_string(),
        'f' => dt.format("%B %-d, %Y %H:%M").to_string(),
        'F' => dt.format("%A, %B %-d, %Y %H:%M").to_string(),
        'R' => relative(unix),
        _ => dt.format("%B %-d, %Y %H:%M").to_string(),
    }
}

fn relative(unix: i64) -> String {
    use chrono::{Local, TimeZone};
    let dt = match Local.timestamp_opt(unix, 0).single() {
        Some(dt) => dt,
        None => return "unknown".into(),
    };
    let secs = (dt - Local::now()).num_seconds();
    let (n, unit) = if secs < 0 {
        let s = -secs;
        if s < 60 { (s, "second") } else if s < 3600 { (s / 60, "minute") } else if s < 86400 { (s / 3600, "hour") } else { (s / 86400, "day") }
    } else if secs < 60 {
        (secs, "second")
    } else if secs < 3600 {
        (secs / 60, "minute")
    } else if secs < 86400 {
        (secs / 3600, "hour")
    } else {
        (secs / 86400, "day")
    };
    let plural = if n == 1 { "" } else { "s" };
    if secs < 0 {
        format!("{n} {unit}{plural} ago")
    } else {
        format!("in {n} {unit}{plural}")
    }
}

fn emoji_len(rest: &str) -> Option<usize> {
    // :name: — name must be 2..=32 chars, alnum + underscores (+ / - as in
    // Discord aliases such as `+1`, `-1`, `e-mail`); unknown names stay text.
    let close = rest[1..].find(':')? + 1;
    let name = &rest[1..close];
    if (2..=32).contains(&name.len())
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '+' | '-'))
    {
        Some(close + 1)
    } else {
        None
    }
}

fn emoji_unicode(name: &str) -> String {
    // Every official Discord shortcode + alias resolves from the bundled
    // default emoji manifest; unknown names stay as literal `:name:`.
    crate::assets::shortcode_to_unicode(name)
        .map(str::to_string)
        .unwrap_or_else(|| format!(":{name}:"))
}

/// One emoji run found in plain text: byte range, char range and its
/// bundled official sprite.
struct EmojiRun {
    byte_start: usize,
    byte_len: usize,
    char_start: usize,
    char_len: usize,
    entry: &'static crate::assets::EmojiEntry,
}

fn is_skin_tone(c: char) -> bool {
    ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

/// Locate every unicode emoji sequence that has a bundled official sprite.
/// Longest match wins (ZWJ sequences, flags, keycaps); a trailing variation
/// selector or skin-tone modifier is consumed with its base emoji.
fn emoji_ranges(text: &str) -> Vec<EmojiRun> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i].1;
        let keycap_base = matches!(ch, '0'..='9' | '#' | '*')
            && chars
                .get(i + 1)
                .map(|(_, n)| *n == '\u{20E3}' || *n == '\u{FE0F}')
                .unwrap_or(false);
        // All emoji code points are non-ASCII (plus keycap bases above).
        let candidate = (!ch.is_ascii() && ch as u32 >= 0x00A9) || keycap_base;
        let mut matched: Option<(usize, &'static crate::assets::EmojiEntry)> = None;
        if candidate {
            let max_len = (chars.len() - i).min(12);
            for k in (1..=max_len).rev() {
                let mut cand = String::new();
                for (_, c) in &chars[i..i + k] {
                    cand.push(*c);
                }
                if let Some(e) = crate::assets::emoji_for_unicode(&cand) {
                    let mut len = k;
                    // Consume a variation selector / skin-tone modifier after
                    // a base emoji whose exact variant isn't bundled.
                    if len == 1
                        && chars.get(i + 1).map(|(_, c)| *c == '\u{FE0F}' || is_skin_tone(*c)).unwrap_or(false)
                    {
                        len = 2;
                    }
                    matched = Some((len, e));
                    break;
                }
            }
            // Keycaps: `1️⃣` may be stored as `1⃣` (without VS16).
            if matched.is_none() && keycap_base {
                let mut len = 2usize;
                let mut cand = String::new();
                cand.push(ch);
                if chars.get(i + 1).map(|(_, c)| *c == '\u{FE0F}').unwrap_or(false)
                    && chars.get(i + 2).map(|(_, c)| *c == '\u{20E3}').unwrap_or(false)
                {
                    len = 3;
                    cand.push('\u{FE0F}');
                }
                cand.push('\u{20E3}');
                if let Some(e) = crate::assets::emoji_for_unicode(&cand) {
                    matched = Some((len, e));
                }
            }
        }
        if let Some((len, entry)) = matched {
            let byte_start = chars[i].0;
            let byte_end = chars.get(i + len).map(|(b, _)| *b).unwrap_or(text.len());
            out.push(EmojiRun {
                byte_start,
                byte_len: byte_end - byte_start,
                char_start: i,
                char_len: len,
                entry,
            });
            i += len;
        } else {
            i += 1;
        }
    }
    out
}

/// Emoji runs that should render as sprites in this segment (never inside
/// code spans or still-hidden spoilers).
fn seg_emoji_runs(seg: &Seg, resolved: &Resolve, text: &str) -> Vec<EmojiRun> {
    match &seg.style {
        SegStyle::Code => Vec::new(),
        SegStyle::Spoiler(id) if !resolved.spoilers_revealed.contains(id) => Vec::new(),
        _ => emoji_ranges(text),
    }
}

/// Fixed-width inline emoji slot: the layout text gets one placeholder glyph
/// per emoji run (transparent, with extra letter spacing so the slot equals
/// the sprite width) and the official PNG is painted over it. This gives
/// flags, skin-tone and ZWJ sequences the same square 22px footprint as in
/// the official client instead of their raw multi-glyph width.
const EMOJI_PLACEHOLDER: char = '\u{1F600}';
const EMOJI_SPRITE_SCALE: f32 = 1.42;
/// egui's NotoEmoji fallback advance is ~1.053 × font size.
const EMOJI_GLYPH_ADVANCE: f32 = 1.0533;

enum InlineSource {
    Bundled(&'static crate::assets::EmojiEntry),
    Custom { id: String, animated: bool },
}

struct InlineEmoji {
    /// Char index of the placeholder glyph in the layout job text.
    char_start: usize,
    source: InlineSource,
}

/// Paint official emoji PNG sprites over the placeholder glyph slots of a
/// laid-out galley. No-op until the texture has decoded; the next frame
/// picks it up.
fn paint_inline_emoji(
    ui: &egui::Ui,
    galley: &egui::epaint::Galley,
    base: Pos2,
    emojis: &[InlineEmoji],
    textures: &crate::textures::TextureStore,
    font_size: f32,
) {
    if emojis.is_empty() {
        return;
    }
    // (first char index, glyph count) for each placed row.
    let mut row_info: Vec<(usize, usize)> = Vec::with_capacity(galley.rows.len());
    let mut acc = 0usize;
    for placed in &galley.rows {
        let n = placed.row.glyphs.len();
        row_info.push((acc, n));
        acc += placed.row.char_count_including_newline();
    }
    let sprite = (font_size * EMOJI_SPRITE_SCALE).max(18.0);
    let extra = (font_size * (EMOJI_SPRITE_SCALE - EMOJI_GLYPH_ADVANCE)).max(0.0);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    for emoji in emojis {
        let cs = emoji.char_start;
        let mut found: Option<(usize, usize)> = None;
        for (idx, &(start, n)) in row_info.iter().enumerate() {
            if cs >= start && cs < start + n {
                found = Some((idx, start));
                break;
            }
        }
        let Some((row_idx, row_start)) = found else {
            continue;
        };
        let placed = &galley.rows[row_idx];
        let g = &placed.row.glyphs[cs - row_start];
        let slot = g.advance_width + extra;
        let cx = base.x + placed.pos.x + g.pos.x + slot * 0.5;
        let cy = base.y + placed.pos.y + placed.row.size.y * 0.5;
        let (url, tex) = match &emoji.source {
            InlineSource::Bundled(entry) => {
                let url = crate::assets::emoji_url(&entry.file);
                textures.request(&url);
                let tex = textures.get(&url);
                (url, tex)
            }
            InlineSource::Custom { id, animated } => {
                let url = crate::assets::custom_emoji_url(id, *animated);
                let tex = textures.get_animated(ui.ctx(), &url);
                (url, tex)
            }
        };
        let _ = url;
        if let Some(tex) = tex {
            let r = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(sprite));
            ui.painter().image(tex.id(), r, uv, Color32::WHITE);
        }
    }
}

// ── Rendering ───────────────────────────────────────────────────────────────

struct SegFmt {
    font: FontId,
    color: Color32,
    background: Option<Color32>,
    underline: bool,
    strikethrough: bool,
    italics: bool,
}

/// Visual + display text for one segment. Mention sentinels (`\u{1}<@u:ID>`)
/// are resolved to display names here; spoilers flip on reveal state.
fn seg_visual(seg: &Seg, resolved: &Resolve) -> (String, SegFmt) {
    let body = FontId::proportional(theme::FONT_MESSAGE);
    let mono = FontId::monospace(13.5);
    let normal = SegFmt {
        font: body.clone(),
        color: theme::TEXT_NORMAL(),
        background: None,
        underline: false,
        strikethrough: false,
        italics: false,
    };
    match &seg.style {
        SegStyle::Text => (seg.text.clone(), normal),
        SegStyle::Bold => (seg.text.clone(), normal),
        SegStyle::Italic => (seg.text.clone(), SegFmt { italics: true, ..normal }),
        SegStyle::Underline => (seg.text.clone(), SegFmt { underline: true, ..normal }),
        SegStyle::Strike => (seg.text.clone(), SegFmt { strikethrough: true, ..normal }),
        SegStyle::Code => (
            seg.text.clone(),
            SegFmt { font: mono, color: theme::TEXT_NORMAL(), background: Some(theme::CODE_BG()), ..normal },
        ),
        SegStyle::Link(_href) => (
            seg.text.clone(),
            SegFmt { color: theme::TEXT_LINK(), underline: true, ..normal },
        ),
        SegStyle::CustomEmoji { name, .. } => (format!(":{name}:"), normal),
        SegStyle::Mention => {
            let name = seg
                .text
                .strip_prefix('\u{1}')
                .and_then(|tag| tag.strip_prefix("<@u:"))
                .and_then(|s| s.parse::<u64>().ok())
                .and_then(|id| resolved.users.get(&id).cloned())
                .or_else(|| {
                    seg.text
                        .strip_prefix('\u{1}')
                        .and_then(|tag| tag.strip_prefix("<@c:"))
                        .and_then(|s| s.parse::<u64>().ok())
                        .and_then(|id| resolved.channels.get(&id).cloned())
                })
                .unwrap_or_else(|| seg.text.clone());
            (
                name,
                SegFmt { color: theme::TEXT_MENTION(), background: Some(theme::mention_bg()), ..normal },
            )
        }
        SegStyle::Timestamp | SegStyle::Everyone => (
            seg.text.clone(),
            SegFmt { color: theme::TEXT_MENTION(), background: Some(theme::mention_bg()), ..normal },
        ),
        SegStyle::Spoiler(id) => {
            if resolved.spoilers_revealed.contains(id) {
                (seg.text.clone(), normal)
            } else {
                (
                    seg.text.clone(),
                    SegFmt {
                        color: theme::SPOILER_HIDDEN(),
                        background: Some(theme::SPOILER_HIDDEN()),
                        ..normal
                    },
                )
            }
        }
    }
}

/// Plain-text rendering of message content for previews (Mentions inbox,
/// snippets): mentions resolve to display names and markdown markers are
/// stripped. Works on the same parser/renderer as the chat feed.
pub fn plain_text(content: &str, resolved: &Resolve) -> String {
    fn segs(segs: &[Seg], resolved: &Resolve, out: &mut String) {
        for seg in segs {
            let (text, _) = seg_visual(seg, resolved);
            out.push_str(&text);
        }
    }
    let mut out = String::new();
    for block in parse(content) {
        match block {
            Block::Paragraph(s) | Block::Quote(s) | Block::Heading { segs: s, .. } => {
                segs(&s, resolved, &mut out);
                out.push(' ');
            }
            Block::Code { code, .. } => {
                out.push_str(&code.replace('\n', " "));
                out.push(' ');
            }
            Block::List { items, .. } => {
                for item in items {
                    segs(&item, resolved, &mut out);
                    out.push(' ');
                }
            }
        }
    }
    out.trim().to_string()
}

/// Render blocks into `ui`; returns interactions for the caller to apply.
pub fn render(ui: &mut egui::Ui, blocks: &[Block], resolved: &Resolve) -> RenderResult {
    let mut out = RenderResult { links: Vec::new(), spoilers_clicked: Vec::new() };
    let width = ui.available_width();

    for block in blocks {
        match block {
            Block::Paragraph(segs) => render_segs(ui, segs, resolved, width, &mut out),
            Block::Quote(segs) => {
                let start = ui.cursor().min;
                ui.vertical(|ui| {
                    render_segs(ui, segs, resolved, width - 16.0, &mut out);
                });
                let end = ui.cursor().min;
                let bar_rect = Rect::from_min_size(
                    Pos2::new(start.x + 2.0, start.y + 1.0),
                    Vec2::new(4.0, (end.y - start.y - 2.0).max(4.0)),
                );
                theme::round_rect(ui.painter(), bar_rect, 2.0, theme::c(0x4e5058));
            }
            Block::Code { code, .. } => {
                let lines: Vec<&str> = code.lines().collect();
                let line_h = 18.0;
                let inner_w = width - 24.0;
                let h = (lines.len().max(1) as f32) * line_h + 12.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
                theme::round_rect(ui.painter(), rect, 4.0, theme::CODE_BG());
                let mut job = LayoutJob::default();
                for (i, line) in lines.iter().enumerate() {
                    let start = job.text.len();
                    job.text.push_str(line);
                    let end = job.text.len();
                    job.sections.push(LayoutSection {
                        leading_space: 0.0,
                        byte_range: start..end,
                        format: TextFormat {
                            font_id: FontId::monospace(13.0),
                            color: theme::TEXT_NORMAL(),
                            ..Default::default()
                        },
                    });
                    if i + 1 < lines.len() {
                        job.text.push('\n');
                    }
                }
                job.wrap = TextWrapping {
                    max_width: inner_w.max(40.0),
                    ..Default::default()
                };
                let galley = ui.painter().layout_job(job);
                ui.painter()
                    .galley(Pos2::new(rect.left() + 8.0, rect.top() + 6.0), galley, theme::TEXT_NORMAL());
            }
            Block::Heading { level, segs } => {
                let size = match level {
                    1 => 22.0,
                    2 => 19.0,
                    _ => 16.5,
                };
                let mut styled: Vec<Seg> = segs.clone();
                for s in &mut styled {
                    if s.style == SegStyle::Text {
                        s.style = SegStyle::Bold;
                    }
                }
                let built = build_job_full(&styled, resolved, width, size);
                let galley = ui.painter().layout_job(built.job);
                let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.min, galley.clone(), theme::TEXT_BRIGHT());
                if let Some(textures) = resolved.textures {
                    paint_inline_emoji(ui, &galley, rect.min, &built.emojis, textures, size);
                }
            }
            Block::List { items, ordered } => {
                for (i, item) in items.iter().enumerate() {
                    let bullet = if *ordered { format!("{}.", i + 1) } else { "•".to_string() };
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(
                            Vec2::new(18.0, theme::MESSAGE_LINE_HEIGHT),
                            Sense::hover(),
                        );
                        ui.painter().text(
                            Pos2::new(r.right(), r.center().y),
                            Align2::RIGHT_CENTER,
                            bullet,
                            FontId::proportional(theme::FONT_MESSAGE),
                            theme::TEXT_NORMAL(),
                        );
                        render_segs(ui, item, resolved, width - 26.0, &mut out);
                    });
                }
            }
        }
    }
    out
}

/// Screen-space rect of the byte range [a, b) within a laid-out galley.
fn seg_rect(galley: &egui::epaint::Galley, a: usize, b: usize, base: Rect) -> Rect {
    let total: &str = galley.text();
    let cs = total[..a.min(total.len())].chars().count();
    let ce = total[..b.min(total.len())].chars().count().max(cs + 1);
    let first = galley.pos_from_cursor(CCursor::new(cs));
    let last = galley.pos_from_cursor(CCursor::new(ce - 1));
    let union = first.union(last);
    Rect::from_min_max(
        Pos2::new(base.min.x + union.min.x, base.min.y + union.min.y),
        Pos2::new(base.min.x + union.max.x, base.min.y + union.max.y),
    )
}

/// Build the same job and report per-row text/width for debugging.
fn build_probe_galley(
    ui: &egui::Ui,
    segs: &[Seg],
    resolved: &Resolve,
    width: f32,
) -> String {
    let job = build_job(segs, resolved, width, theme::FONT_MESSAGE);
    let galley = ui.painter().layout_job(job);
    let _ = &galley;
    galley
        .rows
        .iter()
        .map(|r| {
            let all = r
                .glyphs
                .iter()
                .map(|g| format!("{}@{:.1}+{:.1}", g.chr, g.pos.x, g.advance_width))
                .collect::<Vec<_>>()
                .join(" ");
            format!("glyphs[{all}]")
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Test-only: build a job with the given wrap width.
#[cfg(test)]
pub fn build_job_probe(segs: &[Seg], width: f32) -> LayoutJob {
    let hashes: HashMap<u64, String> = HashMap::new();
    let channels: HashMap<u64, String> = HashMap::new();
    let revealed: HashSet<u64> = HashSet::new();
    let resolved = Resolve { users: &hashes, channels: &channels, spoilers_revealed: &revealed, textures: None };
    build_job(segs, &resolved, width, theme::FONT_MESSAGE)
}

struct BuiltJob {
    job: LayoutJob,
    emojis: Vec<InlineEmoji>,
    /// Byte range of each input segment inside `job.text`.
    seg_ranges: Vec<(usize, usize)>,
}

/// Layout a job for rendering: with a texture store available every emoji
/// run becomes one transparent, fixed-width placeholder glyph that is later
/// overpainted with the official PNG sprite.
fn build_job_full(segs: &[Seg], resolved: &Resolve, width: f32, font_size: f32) -> BuiltJob {
    let hide_emoji = resolved.textures.is_some();
    let mut job = LayoutJob::default();
    let mut emojis: Vec<InlineEmoji> = Vec::new();
    let mut seg_ranges: Vec<(usize, usize)> = Vec::with_capacity(segs.len());
    let extra_letter_spacing =
        (font_size * (EMOJI_SPRITE_SCALE - EMOJI_GLYPH_ADVANCE)).max(0.0);
    let mut placeholder_buf = [0u8; 4];
    for seg in segs {
        let (text, mut fmt) = seg_visual(seg, resolved);
        fmt.font.size = font_size;
        let base = TextFormat {
            font_id: fmt.font.clone(),
            color: fmt.color,
            background: fmt.background.unwrap_or(Color32::TRANSPARENT),
            underline: if fmt.underline { Stroke::new(1.0_f32, fmt.color) } else { Stroke::NONE },
            strikethrough: if fmt.strikethrough { Stroke::new(1.0_f32, fmt.color) } else { Stroke::NONE },
            italics: fmt.italics,
            // Official cozy line-height: 1.375rem (22px) for 16px body text;
            // headings scale proportionally instead of inheriting 22px.
            line_height: Some((font_size * 1.375).max(theme::MESSAGE_LINE_HEIGHT)),
            ..Default::default()
        };
        let push = |job: &mut LayoutJob, s: &str, format: TextFormat| {
            if s.is_empty() {
                return;
            }
            let start = job.text.len();
            job.text.push_str(s);
            let end = job.text.len();
            job.sections.push(LayoutSection {
                leading_space: 0.0,
                byte_range: start..end,
                format,
            });
        };
        let seg_start = job.text.len();
        if let SegStyle::CustomEmoji { id, name, animated } = &seg.style {
            if hide_emoji {
                let mut hidden = base;
                hidden.color = Color32::TRANSPARENT;
                hidden.extra_letter_spacing = extra_letter_spacing;
                emojis.push(InlineEmoji {
                    char_start: job.text.chars().count(),
                    source: InlineSource::Custom {
                        id: id.clone(),
                        animated: *animated,
                    },
                });
                push(
                    &mut job,
                    EMOJI_PLACEHOLDER.encode_utf8(&mut placeholder_buf),
                    hidden,
                );
            } else {
                // No texture store (previews/tests): show the shortcode.
                push(&mut job, &format!(":{name}:"), base);
            }
            seg_ranges.push((seg_start, job.text.len()));
            continue;
        }
        if !hide_emoji {
            push(&mut job, &text, base);
        } else {
            let mut pos = 0usize;
            for run in seg_emoji_runs(seg, resolved, &text) {
                push(&mut job, &text[pos..run.byte_start], base.clone());
                let mut hidden = base.clone();
                hidden.color = Color32::TRANSPARENT;
                hidden.extra_letter_spacing = extra_letter_spacing;
                emojis.push(InlineEmoji {
                    char_start: job.text.chars().count(),
                    source: InlineSource::Bundled(run.entry),
                });
                push(
                    &mut job,
                    EMOJI_PLACEHOLDER.encode_utf8(&mut placeholder_buf),
                    hidden,
                );
                pos = run.byte_start + run.byte_len;
            }
            push(&mut job, &text[pos..], base);
        }
        seg_ranges.push((seg_start, job.text.len()));
    }
    job.wrap = TextWrapping { max_width: width.max(40.0), ..Default::default() };
    BuiltJob { job, emojis, seg_ranges }
}

fn build_job(segs: &[Seg], resolved: &Resolve, width: f32, font_size: f32) -> LayoutJob {
    build_job_full(segs, resolved, width, font_size).job
}

fn render_segs(
    ui: &mut egui::Ui,
    segs: &[Seg],
    resolved: &Resolve,
    width: f32,
    out: &mut RenderResult,
) {
    let BuiltJob { job, emojis, seg_ranges } =
        build_job_full(segs, resolved, width, theme::FONT_MESSAGE);
    if std::env::var("AETHER_DEBUG_TEXT").is_ok() {
        let probe = build_probe_galley(ui, segs, resolved, width);
        eprintln!("[md] job={:?} rows={}", job.text, probe);
    }
    let galley = ui.painter().layout_job(job);
    let size = galley.size();
    let (rect, _resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    ui.painter().galley(rect.min, galley.clone(), theme::TEXT_NORMAL());
    if let Some(textures) = resolved.textures {
        paint_inline_emoji(
            ui,
            &galley,
            rect.min,
            &emojis,
            textures,
            theme::FONT_MESSAGE,
        );
    }

    // Interactions: links + hidden spoilers.
    for (idx, seg) in segs.iter().enumerate() {
        let (a, b) = seg_ranges.get(idx).copied().unwrap_or((0, 0));
        match &seg.style {
            SegStyle::Link(href) => {
                let r = seg_rect(&galley, a, b, rect);
                let link_resp = ui.interact(
                    r,
                    egui::Id::new("link").with(idx).with(rect.min.x as i64).with(rect.min.y as i64),
                    Sense::click(),
                );
                if link_resp.clicked() {
                    out.links.push(href.clone());
                }
                if link_resp.hovered() {
                    ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::PointingHand);
                }
            }
            SegStyle::Spoiler(id) => {
                if !resolved.spoilers_revealed.contains(id) {
                    let r = seg_rect(&galley, a, b, rect);
                    let sp = ui.interact(
                        r,
                        egui::Id::new("sp").with(idx).with(rect.min.x as i64).with(rect.min.y as i64),
                        Sense::click(),
                    );
                    if sp.clicked() {
                        out.spoilers_clicked.push(*id);
                    }
                    if sp.hovered() {
                        ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::PointingHand);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(content: &str) -> String {
        let users = HashMap::new();
        let channels = HashMap::new();
        let spoilers = HashSet::new();
        plain_text(
            content,
            &Resolve {
                users: &users,
                channels: &channels,
                spoilers_revealed: &spoilers,
                textures: None,
            },
        )
    }

    #[test]
    fn shortcodes_resolve_from_full_default_emoji_manifest() {
        assert_eq!(plain("ship it :rocket:"), "ship it \u{1F680}");
        assert_eq!(plain("nice :+1:"), "nice \u{1F44D}");
        assert_eq!(plain(":heart: :tada:"), "\u{2764}\u{FE0F} \u{1F389}");
        // Unknown names and code spans stay literal.
        assert_eq!(plain(":this_is_not_real:"), ":this_is_not_real:");
        assert_eq!(plain("`:rocket:`"), ":rocket:");
    }

    #[test]
    fn parses_custom_emoji_tokens() {
        let blocks = parse("hi <:party_blob:123456789012345678> and <a:dance:987654321098765432>");
        let segs = match &blocks[0] {
            Block::Paragraph(s) => s,
            _ => panic!("expected paragraph"),
        };
        let customs: Vec<(&str, &str, bool)> = segs
            .iter()
            .filter_map(|s| match &s.style {
                SegStyle::CustomEmoji { id, name, animated } => {
                    Some((id.as_str(), name.as_str(), *animated))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            customs,
            vec![
                ("123456789012345678", "party_blob", false),
                ("987654321098765432", "dance", true),
            ]
        );
        // Plain-text previews keep a readable shortcode.
        assert_eq!(
            plain("hello <:party_blob:123456789012345678>"),
            "hello :party_blob:"
        );
        // Malformed tokens stay literal.
        assert_eq!(plain("<:nopetoken>"), "<:nopetoken>");
        assert_eq!(plain("`:party:1`"), ":party:1");
    }

    #[test]
    fn emoji_ranges_match_base_skin_tone_flag_and_keycap_sequences() {
        // Thumbs up with skin tone: the base sprite covers both code points.
        let runs = emoji_ranges("hi \u{1F44D}\u{1F3FD}!");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].entry.file, "1f44d.png");
        assert_eq!(runs[0].char_len, 2);
        // US flag (two regional indicators) is a single run.
        let runs = emoji_ranges("\u{1F1FA}\u{1F1F8}");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].entry.names[0], "flag_us");
        // Keycap sequence.
        assert_eq!(emoji_ranges("1\u{FE0F}\u{20E3}").len(), 1);
        // Two adjacent emoji stay two runs.
        assert_eq!(emoji_ranges("\u{1F600}\u{1F680}").len(), 2);
        // Plain text and variation selector alone never match.
        assert!(emoji_ranges("hello world \u{FE0F}").is_empty());
    }
}
