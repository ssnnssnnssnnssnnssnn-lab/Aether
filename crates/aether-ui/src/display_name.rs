//! Official Discord fonts + Nitro Display Name Styles renderer.
//!
//! Evidence (build 698700):
//! - 48 `@font-face` declarations from CSS module `952007` (gg sans, gg mono,
//!   Noto Sans, Source Code Pro, ABC Ginto, and every display-name font).
//! - Display-name font enum / CSS class map (`559949`, `73392`, `516064`,
//!   CSS module `908907`): CHERRY_BOMB=Sakura, CHICLE=Jellybean,
//!   MUSEO_MODERNO=Modern, NEO_CASTEL=Medieval, PIXELIFY=8Bit,
//!   SINISTRE=Vampyre, ZILLA_SLAB=Tempo, PLAYPEN_SANS=Monkey Bars,
//!   ORBITRON=Mainframe, NEW_ROCKER=Headbang, KALAM=Journal,
//!   HEXAGON=Pricedown, DEFAULT=gg sans.
//! - Effect enum (`508425`): SOLID=1, GRADIENT=2, NEON=3, TOON=4, POP=5,
//!   GLOW=6, PRISM=7, GUMMY=8 and shade derivation `501803::f` / CSS `908907`.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Painter,
    Pos2, Rect, TextFormat, Vec2,
};
use eframe::epaint::text::{LayoutJob, LayoutSection, TextWrapping};

use aether_models::DisplayNameStyles;

/// All 48 font files declared by the official client (`@font-face` in
/// CSS module 952007), converted from WOFF2 to TTF and bundled into Aether.
pub static FONT_FILES: &[(&str, &[u8])] = &[
    ("ABC_Ginto_Nord_800", include_bytes!("../assets/fonts/ABC_Ginto_Nord_800.ttf")),
    ("ABC_Ginto_Nord_800_italic", include_bytes!("../assets/fonts/ABC_Ginto_Nord_800_italic.ttf")),
    ("ABC_Ginto_Discord_Nord_700", include_bytes!("../assets/fonts/ABC_Ginto_Discord_Nord_700.ttf")),
    ("ABC_Ginto_Discord_Nord_700_italic", include_bytes!("../assets/fonts/ABC_Ginto_Discord_Nord_700_italic.ttf")),
    ("ABC_Ginto_Discord_Nord_900_italic", include_bytes!("../assets/fonts/ABC_Ginto_Discord_Nord_900_italic.ttf")),
    ("ABC_Ginto_Discord_400", include_bytes!("../assets/fonts/ABC_Ginto_Discord_400.ttf")),
    ("ABC_Ginto_Discord_500", include_bytes!("../assets/fonts/ABC_Ginto_Discord_500.ttf")),
    ("gg_sans_400", include_bytes!("../assets/fonts/gg_sans_400.ttf")),
    ("gg_sans_400_italic", include_bytes!("../assets/fonts/gg_sans_400_italic.ttf")),
    ("gg_sans_500", include_bytes!("../assets/fonts/gg_sans_500.ttf")),
    ("gg_sans_500_italic", include_bytes!("../assets/fonts/gg_sans_500_italic.ttf")),
    ("gg_sans_600", include_bytes!("../assets/fonts/gg_sans_600.ttf")),
    ("gg_sans_600_italic", include_bytes!("../assets/fonts/gg_sans_600_italic.ttf")),
    ("gg_sans_700", include_bytes!("../assets/fonts/gg_sans_700.ttf")),
    ("gg_sans_700_italic", include_bytes!("../assets/fonts/gg_sans_700_italic.ttf")),
    ("gg_sans_800", include_bytes!("../assets/fonts/gg_sans_800.ttf")),
    ("gg_sans_800_italic", include_bytes!("../assets/fonts/gg_sans_800_italic.ttf")),
    ("gg_mono_400", include_bytes!("../assets/fonts/gg_mono_400.ttf")),
    ("gg_mono_700", include_bytes!("../assets/fonts/gg_mono_700.ttf")),
    ("Noto_Sans_400", include_bytes!("../assets/fonts/Noto_Sans_400.ttf")),
    ("Noto_Sans_400_italic", include_bytes!("../assets/fonts/Noto_Sans_400_italic.ttf")),
    ("Noto_Sans_500", include_bytes!("../assets/fonts/Noto_Sans_500.ttf")),
    ("Noto_Sans_500_italic", include_bytes!("../assets/fonts/Noto_Sans_500_italic.ttf")),
    ("Noto_Sans_600", include_bytes!("../assets/fonts/Noto_Sans_600.ttf")),
    ("Noto_Sans_600_italic", include_bytes!("../assets/fonts/Noto_Sans_600_italic.ttf")),
    ("Noto_Sans_700", include_bytes!("../assets/fonts/Noto_Sans_700.ttf")),
    ("Noto_Sans_700_italic", include_bytes!("../assets/fonts/Noto_Sans_700_italic.ttf")),
    ("Noto_Sans_800", include_bytes!("../assets/fonts/Noto_Sans_800.ttf")),
    ("Noto_Sans_800_italic", include_bytes!("../assets/fonts/Noto_Sans_800_italic.ttf")),
    ("Source_Code_Pro_400", include_bytes!("../assets/fonts/Source_Code_Pro_400.ttf")),
    ("Source_Code_Pro_700", include_bytes!("../assets/fonts/Source_Code_Pro_700.ttf")),
    ("Corinthia_400", include_bytes!("../assets/fonts/Corinthia_400.ttf")),
    ("Fraunces_300-800", include_bytes!("../assets/fonts/Fraunces_300-800.ttf")),
    ("Munro_400", include_bytes!("../assets/fonts/Munro_400.ttf")),
    ("Delicious_Handrawn_400", include_bytes!("../assets/fonts/Delicious_Handrawn_400.ttf")),
    ("Sakura_400", include_bytes!("../assets/fonts/Sakura_400.ttf")),
    ("Jellybean_400", include_bytes!("../assets/fonts/Jellybean_400.ttf")),
    ("Medieval_400", include_bytes!("../assets/fonts/Medieval_400.ttf")),
    ("Modern_500", include_bytes!("../assets/fonts/Modern_500.ttf")),
    ("8Bit_400", include_bytes!("../assets/fonts/8Bit_400.ttf")),
    ("Vampyre_400", include_bytes!("../assets/fonts/Vampyre_400.ttf")),
    ("Tempo_600", include_bytes!("../assets/fonts/Tempo_600.ttf")),
    ("Monkey_Bars_700", include_bytes!("../assets/fonts/Monkey_Bars_700.ttf")),
    ("Mainframe_700", include_bytes!("../assets/fonts/Mainframe_700.ttf")),
    ("Headbang_400", include_bytes!("../assets/fonts/Headbang_400.ttf")),
    ("Journal_700", include_bytes!("../assets/fonts/Journal_700.ttf")),
    ("Pricedown_700", include_bytes!("../assets/fonts/Pricedown_700.ttf")),
    ("AI_Visual_Identity_Glyphs_400", include_bytes!("../assets/fonts/AI_Visual_Identity_Glyphs_400.ttf")),
];

/// Register the entire official Discord font set with egui. Default
/// proportional text becomes **gg sans**, monospace becomes **gg mono**, and
/// every display-name font gets its own `FontFamily::Name` family with the
/// gg sans / Noto Sans chain for glyphs outside the display face.
pub fn install_fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    // Keep egui's bundled emoji font solely as a symbol/emoji fallback; drop
    // the generic Ubuntu/Hack defaults so Discord fonts are authoritative.
    let emoji = defs.font_data.remove("NotoEmoji-Regular");
    let emoji_icons = defs.font_data.remove("emoji-icon-font");
    defs.font_data.clear();
    defs.families.clear();

    for (key, bytes) in FONT_FILES {
        defs.font_data.insert(
            (*key).to_string(),
            Arc::new(FontData::from_static(bytes)),
        );
    }
    let mut fallback = vec![
        "gg_sans_400".to_string(),
        "gg_sans_500".to_string(),
        "gg_sans_600".to_string(),
        "gg_sans_700".to_string(),
        "gg_sans_800".to_string(),
        "Noto_Sans_400".to_string(),
        "Noto_Sans_500".to_string(),
        "Noto_Sans_600".to_string(),
        "Noto_Sans_700".to_string(),
        "Noto_Sans_800".to_string(),
    ];
    if let Some(font) = emoji {
        defs.font_data.insert("NotoEmoji-Regular".to_string(), font);
        fallback.push("NotoEmoji-Regular".into());
    }
    if let Some(font) = emoji_icons {
        defs.font_data.insert("emoji-icon-font".to_string(), font);
        fallback.push("emoji-icon-font".into());
    }

    // Official Discord's CSS font stacks fall back to the operating system's
    // sans-serif fonts (`Helvetica Neue`, `Helvetica`, `Arial`, plus per-script
    // Windows fonts for CJK / Thai / Indic / symbols). Load the equivalent
    // Windows system faces at runtime (no redistribution needed) so names and
    // status text in any script or Mathematical/Symbol Unicode block render
    // instead of tofu boxes.
    let system_fallbacks: &[(&str, &[&str])] = &[
        ("sys_segoeui", &["segoeui.ttf"]),
        ("sys_seguisym", &["seguisym.ttf"]),
        ("sys_seguiemj", &["seguiemj.ttf"]),
        ("sys_segoeuib", &["segoeuib.ttf"]),
        ("sys_malgun", &["malgun.ttf"]),
        ("sys_yugoth", &["YuGothR.ttc"]),
        ("sys_msyh", &["msyh.ttc"]),
        ("sys_nirmala", &["Nirmala.ttc"]),
        ("sys_leelawadee", &["Leelawadee UI.ttf", "LeelawUI.ttf", "LeelaUIb.ttf"]),
        ("sys_ebrima", &["ebrima.ttf"]),
        ("sys_gadugi", &["gadugi.ttf"]),
        ("sys_arial", &["arial.ttf"]),
        ("sys_simsun", &["simsun.ttc"]),
    ];
    for (key, candidates) in system_fallbacks {
        if let Some(data) = load_system_font(candidates) {
            defs.font_data.insert((*key).to_string(), Arc::new(data));
            fallback.push((*key).to_string());
        }
    }

    defs.families
        .insert(FontFamily::Proportional, fallback.clone());
    defs.families.insert(
        FontFamily::Monospace,
        vec![
            "gg_mono_400".into(),
            "gg_mono_700".into(),
            "Source_Code_Pro_400".into(),
            "Source_Code_Pro_700".into(),
            "Noto_Sans_400".into(),
            "NotoEmoji-Regular".into(),
        ],
    );

    // Every individual face is addressable as its own family (used for the
    // display-name fonts below; fallback chain keeps missing glyphs readable).
    for (key, _) in FONT_FILES {
        let mut chain = vec![(*key).to_string()];
        if *key != "gg_sans_400" {
            chain.extend(fallback.iter().cloned());
        }
        defs.families
            .insert(FontFamily::Name(Arc::from(*key)), chain);
    }
    ctx.set_fonts(defs);
}

/// Load a Windows system font from `%WINDIR%\Fonts` (first candidate that
/// exists). Used only as a glyph fallback after Discord's bundled fonts,
/// mirroring the official client's CSS `sans-serif` / language font stacks.
fn load_system_font(candidates: &[&str]) -> Option<FontData> {
    let windir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    let dir = windir.join("Fonts");
    for name in candidates {
        let path = dir.join(name);
        if let Ok(bytes) = std::fs::read(&path) {
            if bytes.len() > 256 {
                return Some(FontData {
                    font: std::borrow::Cow::Owned(bytes),
                    index: 0,
                    tweak: Default::default(),
                });
            }
        }
    }
    None
}

/// Official display-name font id -> bundled face key.
pub fn font_face_for_id(font_id: u32) -> Option<&'static str> {
    match font_id {
        1 => Some("Delicious_Handrawn_400"), // BANGERS (legacy)
        2 => Some("Fraunces_300-800"),       // BIO_RHYME (legacy)
        3 => Some("Sakura_400"),             // CHERRY_BOMB
        4 => Some("Jellybean_400"),          // CHICLE
        5 => Some("Corinthia_400"),          // COMPAGNON (legacy)
        6 => Some("Modern_500"),             // MUSEO_MODERNO
        7 => Some("Medieval_400"),           // NEO_CASTEL
        8 => Some("8Bit_400"),               // PIXELIFY
        9 => Some("Munro_400"),              // RIBES (legacy)
        10 => Some("Vampyre_400"),           // SINISTRE
        12 => Some("Tempo_600"),             // ZILLA_SLAB
        13 => Some("Monkey_Bars_700"),       // PLAYPEN_SANS
        14 => Some("Mainframe_700"),         // ORBITRON
        15 => Some("Headbang_400"),          // NEW_ROCKER
        16 => Some("Journal_700"),           // KALAM
        17 => Some("Pricedown_700"),         // HEXAGON (official class map: pricedown)
        _ => None,                           // DEFAULT=11 / UNSPECIFIED
    }
}

pub fn font_family_for_id(font_id: u32) -> FontFamily {
    font_face_for_id(font_id)
        .map(|face| FontFamily::Name(Arc::from(face)))
        .unwrap_or(FontFamily::Proportional)
}

fn letter_spacing_em(font_id: u32) -> f32 {
    // CSS module 908907 `.dnsFont_OAgVZM` rules.
    match font_id {
        3 => 0.04,  // cherryBomb / Sakura
        6 => 0.01,  // museoModerno
        7 => 0.02,  // neoCastel
        8 => 0.02,  // pixelify
        10 => 0.01, // sinistre
        12 => 0.03, // zillaSlab / Tempo
        14 => 0.03, // orbitron / Mainframe
        _ => 0.0,
    }
}

fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, ((c >> 8) & 0xff) as u8, (c & 0xff) as u8)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn gradient_sample(colors: &[Color32], t: f32, fallback: Color32) -> Color32 {
    if colors.is_empty() {
        return fallback;
    }
    if colors.len() == 1 {
        return colors[0];
    }
    let t = t.clamp(0.0, 1.0);
    // Official CSS: stops span 10%..90%, first to last.
    let pos = 0.1 + 0.8 * t;
    let scaled = ((pos - 0.1) / 0.8).clamp(0.0, 1.0) * (colors.len() - 1) as f32;
    let i = scaled.floor() as usize;
    let frac = scaled - i as f32;
    if i >= colors.len() - 1 {
        colors[colors.len() - 1]
    } else {
        mix(colors[i], colors[i + 1], frac)
    }
}

fn rgb_to_hsl(c: Color32) -> (f32, f32, f32) {
    let r = c.r() as f32 / 255.0;
    let g = c.g() as f32 / 255.0;
    let b = c.b() as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < f32::EPSILON {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
    } else if (max - g).abs() < f32::EPSILON {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, s, l)
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Color32 {
    let (r, g, b) = if s.abs() < f32::EPSILON {
        (l, l, l)
    } else {
        let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let p = 2.0 * l - q;
        (
            hue_to_rgb(p, q, h + 1.0 / 3.0),
            hue_to_rgb(p, q, h),
            hue_to_rgb(p, q, h - 1.0 / 3.0),
        )
    };
    Color32::from_rgb(
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Official `501803::f` shade derivation for SOLID/NEON/TOON/POP/GUMMY.
struct Shades {
    main: Color32,
    light1: Color32,
    light2: Color32,
    dark1: Color32,
    dark2: Color32,
    toon_stroke: Color32,
    neon_stroke: Color32,
}

fn shades(main: Color32) -> Shades {
    let (h, s, l) = rgb_to_hsl(main);
    Shades {
        main,
        light1: hsl_to_rgb(h, s, (l * 1.2).min(1.0)),
        light2: hsl_to_rgb(h, s, (l * 1.6).min(1.0)),
        dark1: hsl_to_rgb(h, s, (l * 0.6).max(0.0)),
        dark2: hsl_to_rgb(h, s, (l * 0.2).max(0.0)),
        toon_stroke: hsl_to_rgb(h, s, (l * 0.4).max(0.12)),
        neon_stroke: hsl_to_rgb(h, (s * 1.2).min(1.0), (l + 0.1).min(0.6)),
    }
}

/// Default palettes from module `750656` / `430571` when colors are omitted.
fn default_colors(effect_id: u32, default_color: Color32) -> Vec<Color32> {
    match effect_id {
        2 | 6 => vec![hex(2797222), hex(16_762_000)], // GRADIENT / GLOW
        3 => vec![hex(6888941)],                       // NEON
        4 => vec![hex(0xf42098)],                      // TOON
        5 => vec![hex(1036166)],                       // POP
        7 => vec![
            hex(0xfe9242),
            hex(3534206),
            hex(0xffe047),
            hex(0xff4cd2),
            hex(5793266),
        ],
        8 => vec![
            hex(0xe9a9d5),
            hex(0xa9ddf0),
            hex(0xb9a7ee),
            hex(0xb9eacb),
        ],
        _ => vec![default_color],
    }
}

fn ring(radius: f32) -> [Vec2; 8] {
    [
        Vec2::new(radius, 0.0),
        Vec2::new(-radius, 0.0),
        Vec2::new(0.0, radius),
        Vec2::new(0.0, -radius),
        Vec2::new(radius * 0.707, radius * 0.707),
        Vec2::new(-radius * 0.707, radius * 0.707),
        Vec2::new(radius * 0.707, -radius * 0.707),
        Vec2::new(-radius * 0.707, -radius * 0.707),
    ]
}

#[allow(clippy::too_many_arguments)]
fn build_job(
    name: &str,
    family: FontFamily,
    size: f32,
    spacing: f32,
    max_width: Option<f32>,
    color_at: &dyn Fn(usize, usize, char) -> Color32,
) -> LayoutJob {
    let total = name.chars().count().max(1);
    let mut sections = Vec::new();
    for (idx, (byte, ch)) in name.char_indices().enumerate() {
        let end = byte + ch.len_utf8();
        let color = color_at(idx, total, ch);
        sections.push(LayoutSection {
            leading_space: 0.0,
            byte_range: byte..end,
            format: TextFormat {
                font_id: FontId::new(size, family.clone()),
                extra_letter_spacing: spacing * size,
                color,
                ..Default::default()
            },
        });
    }
    LayoutJob {
        text: name.to_owned(),
        sections,
        wrap: TextWrapping {
            max_width: max_width.unwrap_or(f32::INFINITY),
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        },
        break_on_newline: false,
        ..Default::default()
    }
}

fn galley_rect(pos: Pos2, align: Align2, size: Vec2) -> Rect {
    let x = match align.x() {
        Align::Min => pos.x,
        Align::Center => pos.x - size.x / 2.0,
        Align::Max => pos.x - size.x,
    };
    let y = match align.y() {
        Align::Min => pos.y,
        Align::Center => pos.y - size.y / 2.0,
        Align::Max => pos.y - size.y,
    };
    Rect::from_min_size(Pos2::new(x, y), size)
}

/// Paint a user display name with its Nitro style (font, colors, effect).
/// Plain names take egui's normal text path so existing layout is unchanged.
/// Returns the laid-out main text rect (used by callers for timestamps and
/// spacing).
#[allow(clippy::too_many_arguments)]
pub fn paint_name(
    p: &Painter,
    pos: Pos2,
    align: Align2,
    name: &str,
    styles: Option<&DisplayNameStyles>,
    size: f32,
    default_color: Color32,
    max_width: Option<f32>,
) -> Rect {
    let Some(styles) = styles else {
        return paint_plain(p, pos, align, name, size, default_color, max_width);
    };
    if !styles.has_effect() {
        return paint_plain(p, pos, align, name, size, default_color, max_width);
    }
    let font_id = styles.font_id();
    let family = font_family_for_id(font_id);
    let spacing = letter_spacing_em(font_id);
    let effect = styles.effect_id();
    let raw_colors: Vec<Color32> = styles
        .colors
        .iter()
        .copied()
        .filter(|c| *c <= 0xFF_FFFF)
        .map(hex)
        .collect();
    let raw_has_colors = !raw_colors.is_empty();
    let colors = if raw_colors.is_empty() {
        default_colors(effect, default_color)
    } else {
        raw_colors
    };
    let main = colors.first().copied().unwrap_or(default_color);

    let make = |color_at: &dyn Fn(usize, usize, char) -> Color32| {
        p.layout_job(build_job(name, family.clone(), size, spacing, max_width, color_at))
    };

    match effect {
        2 | 6 => {
            // GRADIENT / GLOW: gradient across colors; GLOW adds a soft halo.
            let job = build_job(
                name,
                family.clone(),
                size,
                spacing,
                max_width,
                &|idx, total, _| {
                    let t = if total <= 1 {
                        0.0
                    } else {
                        idx as f32 / (total - 1) as f32
                    };
                    gradient_sample(&colors, t, default_color)
                },
            );
            let galley = p.layout_job(job);
            let rect = galley_rect(pos, align, galley.size());
            if effect == 6 {
                let glow_main = Color32::from_rgba_unmultiplied(main.r(), main.g(), main.b(), 70);
                let glow = make(&|_, _, _| glow_main);
                let r = size * 0.16;
                for off in ring(r) {
                    p.galley(rect.min + off, glow.clone(), match_icon_color());
                }
            }
            p.galley(rect.min, galley, match_icon_color());
            rect
        }
        3 => {
            // NEON: white fill, bright neon stroke, main-color glow.
            let s = shades(main);
            let glow = make(&|_, _, _| Color32::from_rgba_unmultiplied(main.r(), main.g(), main.b(), 90));
            let stroke = make(&|_, _, _| s.neon_stroke);
            let fill = make(&|_, _, _| Color32::WHITE);
            let rect = galley_rect(pos, align, fill.size());
            for off in ring(size * 0.16) {
                p.galley(rect.min + off, glow.clone(), match_icon_color());
            }
            for off in ring(1.0 + 0.04 * size) {
                p.galley(rect.min + off, stroke.clone(), match_icon_color());
            }
            p.galley(rect.min, fill, match_icon_color());
            rect
        }
        4 => {
            // TOON: gradient fill with a dark outline.
            let s = shades(main);
            let stroke = make(&|_, _, _| s.toon_stroke);
            let fill = make(&|idx, total, _| {
                let t = if total <= 1 {
                    0.0
                } else {
                    idx as f32 / (total - 1) as f32
                };
                gradient_sample(&[s.light2, s.light1, s.main], t, s.main)
            });
            let rect = galley_rect(pos, align, fill.size());
            for off in ring(1.6 + 0.04 * size) {
                p.galley(rect.min + off, stroke.clone(), match_icon_color());
            }
            p.galley(rect.min, fill, match_icon_color());
            rect
        }
        5 => {
            // POP: white face, dark outline and a colored 3D shadow below.
            let s = shades(main);
            let face = make(&|_, _, _| Color32::WHITE);
            let rect = galley_rect(pos, align, face.size());
            let shadow = make(&|idx, total, _| {
                let t = if total <= 1 {
                    0.0
                } else {
                    idx as f32 / (total - 1) as f32
                };
                gradient_sample(&[s.light1, s.main], t, s.main)
            });
            let shadow_stroke = make(&|_, _, _| s.dark2);
            let face_stroke = make(&|_, _, _| s.dark2);
            let drop = Vec2::new(0.0, size * 0.08);
            for off in ring(1.2 + 0.04 * size) {
                p.galley(rect.min + drop + off, shadow_stroke.clone(), match_icon_color());
            }
            p.galley(rect.min + drop, shadow, match_icon_color());
            for off in ring(1.2 + 0.04 * size) {
                p.galley(rect.min + off, face_stroke.clone(), match_icon_color());
            }
            p.galley(rect.min, face, match_icon_color());
            rect
        }
        7 => {
            // PRISM: repeating rainbow across characters.
            let job = build_job(
                name,
                family.clone(),
                size,
                spacing,
                max_width,
                &|idx, total, _| {
                    let t = if total <= 1 {
                        0.0
                    } else {
                        idx as f32 / total as f32
                    };
                    gradient_sample(&colors, t, main)
                },
            );
            let galley = p.layout_job(job);
            let rect = galley_rect(pos, align, galley.size());
            p.galley(rect.min, galley, match_icon_color());
            rect
        }
        8 => {
            // GUMMY: per-letter palette cycling (whitespace is not colored
            // and does not advance the palette index).
            let mut color_idx = 0usize;
            let mut per_char: Vec<Color32> = Vec::new();
            for ch in name.chars() {
                if ch.is_whitespace() {
                    per_char.push(default_color);
                } else {
                    per_char.push(colors[color_idx % colors.len()]);
                    color_idx += 1;
                }
            }
            let job = build_job(
                name,
                family.clone(),
                size,
                spacing,
                max_width,
                &|idx, _, _| per_char.get(idx).copied().unwrap_or(default_color),
            );
            let galley = p.layout_job(job);
            let rect = galley_rect(pos, align, galley.size());
            p.galley(rect.min, galley, match_icon_color());
            rect
        }
        _ => {
            // SOLID (1) and unknown effects.
            let color = if raw_has_colors {
                main
            } else {
                default_color
            };
            let job = build_job(
                name,
                family.clone(),
                size,
                spacing,
                max_width,
                &|_, _, _| color,
            );
            let galley = p.layout_job(job);
            let rect = galley_rect(pos, align, galley.size());
            p.galley(rect.min, galley, match_icon_color());
            rect
        }
    }
}

fn match_icon_color() -> Color32 {
    // Explicit section colors always win; fallback only matters on empty
    // galleys, where any opaque color is equivalent.
    Color32::WHITE
}

fn paint_plain(
    p: &Painter,
    pos: Pos2,
    align: Align2,
    name: &str,
    size: f32,
    color: Color32,
    max_width: Option<f32>,
) -> Rect {
    let font = FontId::proportional(size);
    if let Some(max_w) = max_width {
        let fitted = crate::theme::fit_text(p, name, &font, max_w);
        p.text(pos, align, fitted, font, color)
    } else {
        p.text(pos, align, name, font, color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_font_ids_match_official_css_mapping() {
        assert_eq!(font_face_for_id(11), None); // DEFAULT -> gg sans
        assert_eq!(font_face_for_id(3), Some("Sakura_400"));
        assert_eq!(font_face_for_id(4), Some("Jellybean_400"));
        assert_eq!(font_face_for_id(6), Some("Modern_500"));
        assert_eq!(font_face_for_id(7), Some("Medieval_400"));
        assert_eq!(font_face_for_id(8), Some("8Bit_400"));
        assert_eq!(font_face_for_id(10), Some("Vampyre_400"));
        assert_eq!(font_face_for_id(12), Some("Tempo_600"));
        assert_eq!(font_face_for_id(13), Some("Monkey_Bars_700"));
        assert_eq!(font_face_for_id(14), Some("Mainframe_700"));
        assert_eq!(font_face_for_id(15), Some("Headbang_400"));
        assert_eq!(font_face_for_id(16), Some("Journal_700"));
        assert_eq!(font_face_for_id(17), Some("Pricedown_700"));
    }

    #[test]
    fn all_discord_woff2_font_faces_are_bundled() {
        assert_eq!(FONT_FILES.len(), 48);
        assert!(FONT_FILES.iter().any(|(k, _)| *k == "gg_sans_400"));
        assert!(FONT_FILES.iter().any(|(k, _)| *k == "gg_mono_400"));
        assert!(FONT_FILES.iter().any(|(k, _)| *k == "Noto_Sans_400"));
        assert!(FONT_FILES.iter().any(|(k, _)| *k == "Sakura_400"));
        for (key, bytes) in FONT_FILES {
            assert!(bytes.len() > 500, "font {key} missing/empty");
        }
    }

    #[test]
    fn multilingual_names_use_windows_fallback_fonts_without_tofu() {
        let ctx = Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let samples = [
                "김민준",     // Korean
                "你好世界",   // Chinese
                "こんにちは", // Japanese
                "مرحبا",      // Arabic
                "שלום",       // Hebrew
                "नमस्ते",      // Devanagari
                "สวัสดี",       // Thai
                "𝔸𝕩𝕖𝕝",       // Mathematical alphanumeric symbols
                "★彡",         // Symbols
                "🙂",          // Emoji
            ];
            let latin = ctx.fonts(|f| {
                f.layout_no_wrap("A".to_string(), FontId::proportional(20.0), Color32::WHITE)
            });
            let latin_height = latin.rows[0].glyphs[0].font_impl_height;
            for text in samples {
                let galley = ctx.fonts(|f| {
                    f.layout_no_wrap(
                        text.to_string(),
                        FontId::proportional(20.0),
                        Color32::WHITE,
                    )
                });
                assert!(galley.size().x > 0.0, "sample {text:?} did not layout");
                // Each non-Latin sample must resolve to a fallback face rather
                // than gg sans' .notdef box (same face metrics as Latin).
                if !text.is_ascii() && std::path::Path::new(r"C:\Windows\Fonts\segoeui.ttf").exists() {
                    let tall = galley
                        .rows
                        .iter()
                        .flat_map(|r| r.glyphs.iter())
                        .any(|g| (g.font_impl_height - latin_height).abs() > 0.01);
                    assert!(tall, "sample {text:?} fell back to gg sans .notdef");
                }
            }
        });
    }

    #[test]
    fn every_discord_font_and_display_style_layouts_in_egui() {
        let ctx = Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            for (key, _) in FONT_FILES {
                let family = FontFamily::Name(Arc::from(*key));
                let galley = ctx.fonts(|f| {
                    f.layout_no_wrap(
                        "Aether 123".to_string(),
                        FontId::new(16.0, family),
                        Color32::WHITE,
                    )
                });
                assert!(galley.size().x > 0.0, "font {key} failed to layout");
            }
            for font_id in 1..=17u32 {
                let family = font_family_for_id(font_id);
                let galley = ctx.fonts(|f| {
                    f.layout_no_wrap(
                        "Display Name".to_string(),
                        FontId::new(16.0, family),
                        Color32::WHITE,
                    )
                });
                assert!(
                    galley.size().x > 0.0,
                    "display name font id {font_id} failed to layout"
                );
            }
        });
    }
}
