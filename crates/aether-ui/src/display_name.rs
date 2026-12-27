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
//! - Module `16371`: contrast adjustment `998304::lZ` against
//!   `BACKGROUND_BASE_LOW` (TOON uses `#333`), default palettes `750656` /
//!   `430571`, and stop formulas: GRADIENT/GLOW `10..90%` over the whole span
//!   (`to bottom right`), PRISM `n+1` stops at `100*t/n%` with the first color
//!   repeated at the end, repeated horizontally with cycle
//!   `max(nameLength ch, 38px)` and animated 0 -> -cycle over 2s linear.
//!   The reference PRISM name (`discordnamestyle.png`) is reproduced with
//!   `[#666666, #9502fd, #666666, #9502fd, #666666]` in 8Bit.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, FontId,
    Painter, Pos2, Rect, TextFormat, TextureHandle, Vec2,
};
use eframe::epaint::text::{Galley, LayoutJob, LayoutSection, TextWrapping};

use aether_models::DisplayNameStyles;
use unicode_segmentation::UnicodeSegmentation;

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

const EFFECT_SOLID: u32 = 1;
const EFFECT_GRADIENT: u32 = 2;
const EFFECT_NEON: u32 = 3;
const EFFECT_TOON: u32 = 4;
const EFFECT_POP: u32 = 5;
const EFFECT_GLOW: u32 = 6;
const EFFECT_PRISM: u32 = 7;
const EFFECT_GUMMY: u32 = 8;

/// Official `16371` uses `--background-base-low` for contrast adjustments
/// (all theme-dark family tokens are very dark, so the reference colors pass
/// unchanged). Aether's dark base-low corresponds to `theme::GUILD_BG()`.
fn contrast_bg() -> Color32 {
    crate::theme::palette().background_base_low
}
/// Official `16371`: TOON always checks contrast against `#333333` instead of
/// the page background.
const TOON_CONTRAST_BG: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);

fn js_round(x: f64) -> f64 {
    // JavaScript Math.round (half up), unlike Rust's round (half away from 0).
    (x + 0.5).floor()
}

fn srgb_channel_to_linear(c: u8) -> f64 {
    let v = c as f64 / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// tinycolor2 `luminance()`.
fn luminance(c: Color32) -> f64 {
    0.2126 * srgb_channel_to_linear(c.r())
        + 0.7152 * srgb_channel_to_linear(c.g())
        + 0.0722 * srgb_channel_to_linear(c.b())
}

/// tinycolor2 `contrast(a, b)`.
fn contrast_ratio(a: Color32, b: Color32) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// tinycolor2 HSL conversion: hue in degrees [0, 360), saturation/lightness
/// in [0, 1]. Matches module `998304::o`.
fn rgb_to_hsl(c: Color32) -> (f64, f64, f64) {
    let r = c.r() as f64 / 255.0;
    let g = c.g() as f64 / 255.0;
    let b = c.b() as f64 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let hue = if (max - r).abs() < f64::EPSILON {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
    } else if (max - g).abs() < f64::EPSILON {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (hue * 360.0, s, l)
}

fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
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

/// tinycolor2 `hslToRgb` + `Math.round(255 * x)` (module `998304::d`).
fn hsl_to_rgb(h: f64, s: f64, l: f64) -> Color32 {
    let h = h / 360.0;
    let (r, g, b) = if s == 0.0 {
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
    let u = |v: f64| js_round(v * 255.0).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(u(r), u(g), u(b))
}

/// Official `998304::lZ` contrast adjustment used by module `16371` before
/// any display-name effect is painted. Each iteration re-reads HSL from the
/// rounded RGB color and increments/decrements lightness by 0.05, exactly like
/// tinycolor2 `get("hsl.l")` / `set("hsl.l", ...)`.
fn lz_adjust(
    foreground: Color32,
    background: Color32,
    ratio: f64,
    saturation_factor: f64,
) -> Color32 {
    let mut fg = foreground;
    let mut bg = background;
    if saturation_factor < 1.0 {
        let (h, s, l) = rgb_to_hsl(fg);
        fg = hsl_to_rgb(h, s * saturation_factor, l);
        let (h, s, l) = rgb_to_hsl(bg);
        bg = hsl_to_rgb(h, s * saturation_factor, l);
    }
    let dark_bg = luminance(bg) <= 0.5;
    let mut contrast = contrast_ratio(fg, bg);
    for _ in 0..10 {
        if contrast >= ratio {
            break;
        }
        let (h, s, l) = rgb_to_hsl(fg);
        if dark_bg {
            if l < 0.95 {
                fg = hsl_to_rgb(h, s, l + 0.05);
            } else {
                break;
            }
        } else if l > 0.05 {
            fg = hsl_to_rgb(h, s, l - 0.05);
        } else {
            break;
        }
        contrast = contrast_ratio(fg, bg);
    }
    fg
}

/// Official `898985::_` minContrastRatio map.
fn min_contrast_ratio(effect_id: u32) -> f64 {
    match effect_id {
        EFFECT_GRADIENT | EFFECT_GLOW | EFFECT_PRISM => 2.5,
        EFFECT_NEON | EFFECT_TOON | EFFECT_POP | EFFECT_GUMMY => 3.0,
        _ => 3.0,
    }
}

/// Official `501803::f` (`$0`) shade derivation.
struct Shades {
    main: Color32,
    light1: Color32,
    light2: Color32,
    #[allow(dead_code)]
    dark1: Color32,
    dark2: Color32,
    toon_stroke: Color32,
    neon_stroke: Color32,
}

fn shades(main: Color32) -> Shades {
    let (h, s, l) = rgb_to_hsl(main);
    let light1 = hsl_to_rgb(h, s, (1.2 * l).min(1.0));
    let light2 = hsl_to_rgb(h, s, (1.6 * l).min(1.0));
    let dark1 = hsl_to_rgb(h, s, (0.6 * l).max(0.0));
    let dark2 = hsl_to_rgb(h, s, (0.2 * l).max(0.0));
    let toon_stroke = hsl_to_rgb(h, s, (0.4 * l).max(0.12));
    // tinycolor `.set("hsl.s", ...).set("hsl.l", ...)` rounds to RGB between
    // the two property writes, so recompute HSL before setting lightness.
    let neon_sat = hsl_to_rgb(h, (1.2 * s).min(1.0), l);
    let (nh, ns, _) = rgb_to_hsl(neon_sat);
    let neon_stroke = hsl_to_rgb(nh, ns, (l + 0.1).min(0.6));
    Shades {
        main,
        light1,
        light2,
        dark1,
        dark2,
        toon_stroke,
        neon_stroke,
    }
}

/// Official palettes/defaults from modules `750656` / `430571` when the
/// payload contains no custom colors.
fn default_colors(effect_id: u32, default_color: Color32) -> Vec<Color32> {
    match effect_id {
        // Wf[0]
        EFFECT_GRADIENT | EFFECT_GLOW => vec![hex(2797222), hex(16_762_000)],
        // NEON
        EFFECT_NEON => vec![hex(6_888_941)],
        // TOON
        EFFECT_TOON => vec![hex(0xf42098)],
        // POP
        EFFECT_POP => vec![hex(1_036_166)],
        // NU[0]
        EFFECT_PRISM => vec![
            hex(0xfe9242),
            hex(3_534_206),
            hex(0xffe047),
            hex(0xff4cd2),
            hex(5_793_266),
        ],
        // lU[0]
        EFFECT_GUMMY => vec![
            hex(0xe9a9d5),
            hex(0xa9ddf0),
            hex(0xb9a7ee),
            hex(0xb9eacb),
        ],
        _ => vec![default_color],
    }
}

#[derive(Clone, Copy, Debug)]
struct GradientStop {
    color: Color32,
    pos: f32,
}

/// Official GRADIENT/GLOW stops (`16371` function `H`): one stop per color at
/// `10 + 80 * i / (n - 1)%`; a single color is duplicated (CSS defaults 0/100).
fn gradient_stops(colors: &[Color32]) -> Vec<GradientStop> {
    match colors.len() {
        0 => Vec::new(),
        1 => vec![
            GradientStop { color: colors[0], pos: 0.0 },
            GradientStop { color: colors[0], pos: 1.0 },
        ],
        n => colors
            .iter()
            .enumerate()
            .map(|(i, color)| GradientStop {
                color: *color,
                pos: 0.1 + 0.8 * i as f32 / (n - 1) as f32,
            })
            .collect(),
    }
}

/// Official PRISM stops (`16371`): `n + 1` stops at `100 * t / n %` with
/// `colors[t % n]`; the last stop repeats the first color, making the tile
/// seamless when repeated horizontally (`background-repeat: repeat`).
fn prism_stops(colors: &[Color32]) -> Vec<GradientStop> {
    let n = colors.len();
    if n == 0 {
        return Vec::new();
    }
    (0..=n)
        .map(|t| {
            // JS `${(100 * t / n).toFixed(3)}%`
            let pct = js_round(100.0 * t as f64 / n as f64 * 1000.0) / 1000.0;
            GradientStop {
                color: colors[t % n],
                pos: (pct / 100.0) as f32,
            }
        })
        .collect()
}

fn sample_stops(stops: &[GradientStop], t: f32, fallback: Color32) -> Color32 {
    let Some(first) = stops.first() else {
        return fallback;
    };
    let last = stops.last().expect("non-empty");
    if t <= first.pos {
        return first.color;
    }
    if t >= last.pos {
        return last.color;
    }
    for pair in stops.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if t >= a.pos && t <= b.pos {
            let span = b.pos - a.pos;
            if span <= f32::EPSILON {
                return b.color;
            }
            return mix(a.color, b.color, (t - a.pos) / span);
        }
    }
    last.color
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
    colors: Option<&[Color32]>,
) -> LayoutJob {
    let mut sections = Vec::new();
    for (idx, (byte, ch)) in name.char_indices().enumerate() {
        let end = byte + ch.len_utf8();
        let color = colors
            .and_then(|c| c.get(idx).copied())
            .unwrap_or(Color32::PLACEHOLDER);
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

fn snap_to_pixel(p: &Painter, pos: Pos2) -> Pos2 {
    let ppp = p.ctx().pixels_per_point();
    Pos2::new((pos.x * ppp).round() / ppp, (pos.y * ppp).round() / ppp)
}

struct CachedNameTexture {
    handle: TextureHandle,
}

thread_local! {
    static NAME_TEXTURES: std::cell::RefCell<std::collections::HashMap<u64, CachedNameTexture>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

#[allow(clippy::too_many_arguments)]
fn texture_key(
    p: &Painter,
    name: &str,
    font_id: u32,
    size: f32,
    max_width: Option<f32>,
    effect: u32,
    colors: &[Color32],
    layer: &str,
    glyph_shift: Vec2,
    extra_bottom: f32,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mgr = p.ctx().tex_manager();
    (Arc::as_ptr(&mgr) as usize).hash(&mut h);
    name.hash(&mut h);
    font_id.hash(&mut h);
    size.to_bits().hash(&mut h);
    p.ctx().pixels_per_point().to_bits().hash(&mut h);
    max_width.map(f32::to_bits).hash(&mut h);
    effect.hash(&mut h);
    colors.len().hash(&mut h);
    for c in colors {
        c.r().hash(&mut h);
        c.g().hash(&mut h);
        c.b().hash(&mut h);
        c.a().hash(&mut h);
    }
    layer.hash(&mut h);
    glyph_shift.x.to_bits().hash(&mut h);
    glyph_shift.y.to_bits().hash(&mut h);
    extra_bottom.to_bits().hash(&mut h);
    h.finish()
}

/// Rasterize the laid-out glyph coverage into a CPU texture whose pixels are
/// sampled from `sampler` at each physical pixel center. This reproduces CSS
/// `background-clip: text` gradients (including smooth diagonal/repeating
/// stops and the official animated PRISM phase) without relying on egui's
/// per-section flat text colors. The sketch's font atlas only provides glyph
/// coverage; the resulting RGBA image is uploaded once (or updated per frame
/// for animated PRISM) and painted as an ordinary egui image.
#[allow(clippy::too_many_arguments)]
fn paint_sampled_text(
    p: &Painter,
    galley: &Galley,
    rect: &Rect,
    key: u64,
    animated: bool,
    glyph_shift: Vec2,
    extra_bottom: f32,
    sampler: &dyn Fn(Pos2) -> Color32,
) {
    if galley.rows.is_empty() {
        return;
    }
    let ppp = p.ctx().pixels_per_point();
    let origin = snap_to_pixel(p, rect.min);
    let size = galley.size();
    let img_w = (size.x * ppp).ceil().max(1.0) as usize;
    let img_h = ((size.y + extra_bottom) * ppp).ceil().max(1.0) as usize;
    if img_w == 0 || img_h == 0 {
        return;
    }
    let mut pixels = vec![Color32::TRANSPARENT; img_w * img_h];

    // Glyph coverage lives in epaint's font atlas. Hold the atlas lock only
    // while copying coverage; sampler callbacks never touch the fonts.
    let atlas = p.ctx().fonts(|f| f.texture_atlas());
    let atlas = atlas.lock();
    let atlas_img = atlas.image();
    let [aw, ah] = atlas_img.size;
    for row in &galley.rows {
        let row_mesh = &row.visuals.mesh;
        for quad in row_mesh.vertices.chunks_exact(4) {
            let v0 = quad[0];
            let v1 = quad[1];
            let v2 = quad[2];
            let ux0 = v0.uv.x.round() as i32;
            let uy0 = v0.uv.y.round() as i32;
            let ux1 = v1.uv.x.round() as i32;
            let uy1 = v2.uv.y.round() as i32;
            let gw = ux1 - ux0;
            let gh = uy1 - uy0;
            if gw <= 0 || gh <= 0 {
                continue;
            }
            let qmin = row.pos + v0.pos.to_vec2() + glyph_shift;
            let qx = (qmin.x * ppp).round() as i32;
            let qy = (qmin.y * ppp).round() as i32;
            for gy in 0..gh {
                let ay = uy0 + gy;
                if ay < 0 || ay as usize >= ah {
                    continue;
                }
                let iy = qy + gy;
                if iy < 0 || iy as usize >= img_h {
                    continue;
                }
                for gx in 0..gw {
                    let ax = ux0 + gx;
                    if ax < 0 || ax as usize >= aw {
                        continue;
                    }
                    let ix = qx + gx;
                    if ix < 0 || ix as usize >= img_w {
                        continue;
                    }
                    let src = atlas_img.pixels[ay as usize * aw + ax as usize];
                    let alpha = src.a();
                    if alpha == 0 {
                        continue;
                    }
                    let world = origin
                        + Vec2::new(
                            (ix as f32 + 0.5) / ppp,
                            (iy as f32 + 0.5) / ppp,
                        );
                    let color = sampler(world);
                    let dst = pixels[iy as usize * img_w + ix as usize];
                    if dst.a() == 0 {
                        pixels[iy as usize * img_w + ix as usize] =
                            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
                    } else {
                        let sa = alpha as f32 / 255.0;
                        let da = dst.a() as f32 / 255.0;
                        let oa = sa + da * (1.0 - sa);
                        if oa > 0.0 {
                            let r = color.r() as f32 * sa + dst.r() as f32 * (1.0 - sa);
                            let g = color.g() as f32 * sa + dst.g() as f32 * (1.0 - sa);
                            let b = color.b() as f32 * sa + dst.b() as f32 * (1.0 - sa);
                            pixels[iy as usize * img_w + ix as usize] = Color32::from_rgba_premultiplied(
                                r.round().clamp(0.0, 255.0) as u8,
                                g.round().clamp(0.0, 255.0) as u8,
                                b.round().clamp(0.0, 255.0) as u8,
                                (oa * 255.0).round().clamp(0.0, 255.0) as u8,
                            );
                        }
                    }
                }
            }
        }
    }
    drop(atlas);
    if pixels.iter().all(|c| c.a() == 0) {
        return;
    }
    let image = ColorImage::new([img_w, img_h], pixels);
    let options = egui::TextureOptions::NEAREST;
    let tex_id = NAME_TEXTURES.with(|cache| {
        let mut map = cache.borrow_mut();
        if map.len() > 512 && !map.contains_key(&key) {
            map.clear();
        }
        if let Some(entry) = map.get_mut(&key) {
            if animated {
                entry.handle.set(image, options);
            }
            entry.handle.id()
        } else {
            let handle = p
                .ctx()
                .load_texture(format!("aether-display-name-{key:016x}"), image, options);
            let id = handle.id();
            map.insert(key, CachedNameTexture { handle });
            id
        }
    });
    let draw_rect = Rect::from_min_size(
        origin,
        Vec2::new(img_w as f32 / ppp, img_h as f32 / ppp),
    );
    p.image(
        tex_id,
        draw_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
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
    let effect = styles.effect_id();
    let family = font_family_for_id(font_id);
    let spacing = letter_spacing_em(font_id);

    // `16371`: colors.filter(fF) -> filter integer 0..0xffffff, then contrast
    // adjust against BACKGROUND_BASE_LOW (or #333 for TOON).
    let raw_colors: Vec<Color32> = styles
        .colors
        .iter()
        .copied()
        .filter(|c| *c <= 0xFF_FFFF)
        .map(hex)
        .collect();
    let has_raw_colors = !raw_colors.is_empty();
    let palette = if has_raw_colors {
        raw_colors
    } else {
        default_colors(effect, default_color)
    };
    let bg = if effect == EFFECT_TOON {
        TOON_CONTRAST_BG
    } else {
        contrast_bg()
    };
    let ratio = min_contrast_ratio(effect);
    let colors: Vec<Color32> = if matches!(effect, EFFECT_SOLID | 1001..=1004) && !has_raw_colors {
        vec![default_color]
    } else {
        palette
            .into_iter()
            .map(|c| lz_adjust(c, bg, ratio, 1.0))
            .collect()
    };
    let main = colors.first().copied().unwrap_or(default_color);

    if effect == EFFECT_GUMMY {
        // Official `16371` Gummy path: one span per grapheme, cycling the
        // adjusted palette for non-whitespace graphemes only.
        let mut per_char = Vec::with_capacity(name.chars().count());
        let mut color_idx = 0usize;
        for ch in name.chars() {
            if ch.is_whitespace() {
                per_char.push(default_color);
            } else {
                per_char.push(colors[color_idx % colors.len().max(1)]);
                color_idx += 1;
            }
        }
        let job = build_job(name, family, size, spacing, max_width, Some(&per_char));
        let galley = p.layout_job(job);
        let rect = galley_rect(pos, align, galley.size());
        p.galley(rect.min, galley, default_color);
        return rect;
    }

    let job = build_job(name, family.clone(), size, spacing, max_width, None);
    let galley = p.layout_job(job);
    let rect = galley_rect(pos, align, galley.size());
    let origin = snap_to_pixel(p, rect.min);

    match effect {
        EFFECT_GRADIENT | EFFECT_GLOW => {
            // CSS `.gradient`: linear-gradient(to bottom right, stops) with
            // background-size 100% auto and background-clip text. For a box of
            // W x H, t = 0.5 + ((x-cx) + (y-cy)) / (W + H).
            let stops = gradient_stops(&colors);
            let box_rect = Rect::from_min_size(origin, galley.size());
            let denom = (box_rect.width() + box_rect.height()).max(0.001);
            let center = box_rect.center();
            let sampler = |pos: Pos2| {
                let t = 0.5 + ((pos.x - center.x) + (pos.y - center.y)) / denom;
                sample_stops(&stops, t, main)
            };
            let key = texture_key(
                p, name, font_id, size, max_width, effect, &colors, "gradient",
                Vec2::ZERO, 0.0,
            );
            paint_sampled_text(p, &galley, &rect, key, false, Vec2::ZERO, 0.0, &sampler);
            rect
        }
        EFFECT_PRISM => {
            // CSS `.prism`: repeating 90deg linear gradient, cycle
            // max(nameLength ch, 38px), animated background-position-x from 0
            // to -cycle over 2s linear. The last stop repeats color[0], so the
            // repeat boundary is seamless.
            let stops = prism_stops(&colors);
            let ch = p
                .ctx()
                .fonts(|f| f.glyph_width(&FontId::new(size, family.clone()), '0'));
            let name_len = UnicodeSegmentation::graphemes(name, true).count().max(1);
            let cycle = ((name_len as f32 * ch).max(38.0)).max(0.001);
            let time = p.ctx().input(|i| i.time);
            let phase = (time / 2.0).rem_euclid(1.0) as f32;
            // The tile starts at `box_left - phase * cycle`.
            let shift = phase * cycle;
            let box_left = origin.x;
            let sampler = |pos: Pos2| {
                let local = pos.x - box_left + shift;
                let t = (local / cycle).rem_euclid(1.0);
                sample_stops(&stops, t, main)
            };
            let key = texture_key(
                p, name, font_id, size, max_width, effect, &colors, "prism",
                Vec2::ZERO, 0.0,
            );
            paint_sampled_text(p, &galley, &rect, key, true, Vec2::ZERO, 0.0, &sampler);
            p.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
            rect
        }
        EFFECT_TOON => {
            // CSS `.toon`: toon-stroke outline + `:before` vertical gradient
            // (background-size 100% 400% shows the first 25% of the full stop
            // list: white 0, light2 8%, light1 15%, main 25% -> 0/32/60/100%).
            let s = shades(main);
            let stroke_width = 1.6 + 0.04 * size;
            for off in ring(stroke_width) {
                p.galley(rect.min + off, galley.clone(), s.toon_stroke);
            }
            p.galley(rect.min, galley.clone(), s.toon_stroke);
            let stops = vec![
                GradientStop { color: Color32::WHITE, pos: 0.0 },
                GradientStop { color: s.light2, pos: 0.32 },
                GradientStop { color: s.light1, pos: 0.6 },
                GradientStop { color: s.main, pos: 1.0 },
            ];
            let box_rect = Rect::from_min_size(origin, galley.size());
            let h = box_rect.height().max(0.001);
            let sampler = |pos: Pos2| {
                let t = ((pos.y - box_rect.top()) / h).clamp(0.0, 1.0);
                sample_stops(&stops, t, s.main)
            };
            let key = texture_key(
                p, name, font_id, size, max_width, effect, &colors, "toon-fill",
                Vec2::ZERO, 0.0,
            );
            paint_sampled_text(p, &galley, &rect, key, false, Vec2::ZERO, 0.0, &sampler);
            rect
        }
        EFFECT_POP => {
            // CSS `.pop`: white face + dark2 stroke, and a `:before` shadow
            // translated down 0.08em with a light1/main gradient (bottom left,
            // background-size 200% 200%, background-position 100% 0).
            let s = shades(main);
            let drop = Vec2::new(0.0, 0.08 * size);
            let shadow_stops = vec![
                GradientStop { color: s.light1, pos: 0.0 },
                GradientStop { color: s.light1, pos: 0.06 },
                GradientStop { color: s.main, pos: 0.20 },
                GradientStop { color: s.main, pos: 0.50 },
                GradientStop { color: s.light1, pos: 0.56 },
                GradientStop { color: s.main, pos: 0.70 },
                GradientStop { color: s.main, pos: 1.0 },
            ];
            let box_rect =
                Rect::from_min_size(origin, galley.size()).translate(drop);
            let w = box_rect.width().max(0.001);
            let h = box_rect.height().max(0.001);
            let cx = box_rect.left();
            let cy = box_rect.center().y;
            let sampler = |pos: Pos2| {
                let t = 0.5 + (-(pos.x - cx) + (pos.y - cy)) / (2.0 * (w + h));
                sample_stops(&shadow_stops, t, s.main)
            };
            let key = texture_key(
                p, name, font_id, size, max_width, effect, &colors, "pop-shadow",
                drop, drop.y + 2.0,
            );
            paint_sampled_text(p, &galley, &rect, key, false, drop, drop.y + 2.0, &sampler);
            let stroke_width = 1.2 + 0.04 * size;
            for off in ring(stroke_width) {
                p.galley(rect.min + off, galley.clone(), s.dark2);
            }
            p.galley(rect.min, galley.clone(), Color32::WHITE);
            rect
        }
        EFFECT_NEON => {
            // CSS `.neon`: white fill, neon-stroke outline and
            // `text-shadow: 0 0 calc(4px + .12em) main-color`.
            let s = shades(main);
            let stroke_width = 1.0 + 0.04 * size;
            let glow_radius = 4.0 + 0.12 * size;
            let glow_col = Color32::from_rgba_unmultiplied(main.r(), main.g(), main.b(), 65);
            let glow_far = Color32::from_rgba_unmultiplied(main.r(), main.g(), main.b(), 35);
            for off in ring(glow_radius * 0.55) {
                p.galley(rect.min + off, galley.clone(), glow_col);
            }
            for off in ring(glow_radius) {
                p.galley(rect.min + off, galley.clone(), glow_far);
            }
            for off in ring(stroke_width) {
                p.galley(rect.min + off, galley.clone(), s.neon_stroke);
            }
            p.galley(rect.min, galley.clone(), Color32::WHITE);
            rect
        }
        _ => {
            // SOLID (1) and unknown/test effects.
            let color = if has_raw_colors { main } else { default_color };
            p.galley(rect.min, galley, color);
            rect
        }
    }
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

    #[test]
    fn contrast_adjustment_matches_official_tinycolor_algorithm() {
        let purple = hex(0x9502fd);
        let gray = hex(0x666666);
        // Reference screenshot background (#1e1f22, the old dark base).
        let bg = hex(0x1e1f22);
        // Reference PRISM colors already pass the 2.5 contrast ratio.
        assert_eq!(lz_adjust(purple, bg, min_contrast_ratio(EFFECT_PRISM), 1.0), purple);
        assert_eq!(lz_adjust(gray, bg, min_contrast_ratio(EFFECT_PRISM), 1.0), gray);
        // Black on TOON's #333 background is lifted by 0.05 lightness per step.
        assert_eq!(
            lz_adjust(Color32::BLACK, TOON_CONTRAST_BG, 3.0, 1.0),
            hex(0x828282)
        );
        // Blurple against base-low already passes SOLID's 3.0 ratio.
        assert_eq!(
            lz_adjust(hex(0x5865f2), bg, min_contrast_ratio(EFFECT_SOLID), 1.0),
            hex(0x5865f2)
        );
        // saturationFactor < 1 desaturates before contrast adjustment.
        assert_eq!(
            lz_adjust(purple, bg, min_contrast_ratio(EFFECT_PRISM), 0.5),
            hex(0x8a41be)
        );
    }

    #[test]
    fn official_gradient_and_prism_stop_formulas() {
        let c0 = hex(0x112233);
        let c1 = hex(0x445566);
        let c2 = hex(0x778899);
        let g = gradient_stops(&[c0, c1, c2]);
        let pos: Vec<f32> = g.iter().map(|s| s.pos).collect();
        assert!((pos[0] - 0.1).abs() < 1e-6);
        assert!((pos[1] - 0.5).abs() < 1e-6);
        assert!((pos[2] - 0.9).abs() < 1e-6);
        assert_eq!(sample_stops(&g, 0.05, Color32::BLACK), c0);
        assert_eq!(sample_stops(&g, 0.5, Color32::BLACK), c1);
        assert_eq!(sample_stops(&g, 0.95, Color32::BLACK), c2);
        // Single color duplicates into a flat stop pair.
        let one = gradient_stops(&[c0]);
        assert_eq!(one.len(), 2);
        assert_eq!(sample_stops(&one, 0.42, Color32::BLACK), c0);

        let prism_colors = [c0, c1, c2, c1, c0];
        let p = prism_stops(&prism_colors);
        assert_eq!(p.len(), 6);
        assert_eq!(p[0].pos, 0.0);
        assert_eq!(p[5].pos, 1.0);
        assert_eq!(p[5].color, c0); // last stop repeats colors[0]
        assert!((p[1].pos - 0.2).abs() < 1e-6);
        assert_eq!(sample_stops(&p, 0.2, Color32::BLACK), c1);
    }

    #[test]
    fn prism_reference_screenshot_pattern_is_reproduced() {
        // Reference screenshot `discordnamestyle.png`: 5 colors
        // [#666666, #9502fd, #666666, #9502fd, #666666] in PRISM, 8 grapheme
        // cycle ~= 91.5px (8ch at ~20px 8Bit), captured mid-animation. Stops
        // are G 0%, P 20%, G 40%, P 60%, G 80%, G 100%.
        let gray = hex(0x666666);
        let purple = hex(0x9502fd);
        let raw = [gray, purple, gray, purple, gray];
        let bg = hex(0x1e1f22);
        let colors: Vec<Color32> = raw
            .into_iter()
            .map(|c| lz_adjust(c, bg, min_contrast_ratio(EFFECT_PRISM), 1.0))
            .collect();
        assert_eq!(colors, raw);
        let stops = prism_stops(&colors);
        let cycle = 91.5_f32;
        let phase = 14.3_f32 / cycle; // tile origin 1291.7, box left 1306
        let sample_at_x = |x_offset: f32| {
            let local = x_offset + phase * cycle;
            let t = (local / cycle).rem_euclid(1.0);
            sample_stops(&stops, t, purple)
        };
        // Purple peaks at offsets 4, 40.6, 95.5; gray stops/plateau at
        // offsets 22.3, 58.9..77.2.
        assert_eq!(sample_at_x(4.0), purple);
        assert_eq!(sample_at_x(22.3), gray);
        assert_eq!(sample_at_x(40.6), purple);
        assert_eq!(sample_at_x(60.0), gray);
        assert_eq!(sample_at_x(70.0), gray);
        assert_eq!(sample_at_x(77.2), gray);
        assert_eq!(sample_at_x(95.5), purple);
    }

    #[test]
    fn official_shade_derivation_matches_module_501803() {
        let s = shades(hex(0x9502fd));
        assert_eq!(s.main, hex(0x9502fd));
        assert_eq!(s.light1, hex(0xaa35fd));
        assert_eq!(s.light2, hex(0xd59afe));
        assert_eq!(s.dark1, hex(0x590198));
        assert_eq!(s.dark2, hex(0x1e0033));
        assert_eq!(s.toon_stroke, hex(0x3c0165));
        assert_eq!(s.neon_stroke, hex(0xaa33ff));
    }

    #[test]
    fn paint_name_renders_all_effects_without_panicking() {
        let ctx = Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            for effect_id in [
                EFFECT_SOLID,
                EFFECT_GRADIENT,
                EFFECT_NEON,
                EFFECT_TOON,
                EFFECT_POP,
                EFFECT_GLOW,
                EFFECT_PRISM,
                EFFECT_GUMMY,
            ] {
                let styles = DisplayNameStyles {
                    font_id: Some(8),
                    effect_id: Some(effect_id),
                    colors: vec![0x9502fd, 0x666666],
                };
                let rect = paint_name(
                    &painter,
                    Pos2::new(10.0, 10.0),
                    Align2::LEFT_TOP,
                    "steepmas",
                    Some(&styles),
                    20.0,
                    Color32::WHITE,
                    None,
                );
                assert!(rect.width() > 0.0 && rect.height() > 0.0);
            }
        });
    }
}
