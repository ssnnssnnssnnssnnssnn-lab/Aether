//! Texture store: bridges the async image cache to egui textures.
//!
//! The UI requests a URL; a dedicated thread + runtime fetches/decodes it via
//! `aether_cache::ImageCache` (and the bundled-asset decoder) and posts the
//! decoded frames back. Static images, emoji sprites and stickers are all
//! represented as an [`Animation`]: still images have one frame, animated
//! stickers carry their full frame sequence + delays. The UI thread only does
//! the (cheap) texture upload during `pump()`, and swaps the GPU pixels of the
//! single per-URL texture as animation frames advance.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aether_cache::{Animation, ImageCache};
use eframe::egui::{self, Color32, ColorImage, Context, Pos2, Rect, TextureHandle, TextureOptions};
use eframe::epaint::Vec2;

use crate::theme;
use aether_models::user::default_accent;

/// One uploaded texture plus its decoded frames. Static textures stay in the
/// map for the lifetime of the app; animated stickers are evicted once they
/// haven't been painted for a while (e.g. a closed picker) so decoded frame
/// memory stays bounded.
struct Media {
    handle: TextureHandle,
    anim: Arc<Animation>,
    current: usize,
    started: Instant,
    last_used: Instant,
}

/// Async image cache ↔ egui texture bridge. Interior mutability lets the
/// many views that only hold `&AetherApp` request textures without
/// fighting the borrow checker.
pub struct TextureStore {
    map: Mutex<HashMap<String, Media>>,
    inflight: Mutex<HashSet<String>>,
    /// URLs whose fetch/decode failed recently → timestamp. Prevents a broken
    /// avatar/custom-emoji URL from being re-requested on every frame while
    /// still allowing a retry after a short cooldown.
    failed: Mutex<HashMap<String, Instant>>,
    req_tx: flume::Sender<String>,
    res_rx: flume::Receiver<(String, Option<Arc<Animation>>)>,
}

impl Default for TextureStore {
    fn default() -> Self {
        Self::new()
    }
}

impl TextureStore {
    pub fn new() -> Self {
        let (req_tx, req_rx) = flume::unbounded::<String>();
        let (res_tx, res_rx) = flume::unbounded();
        std::thread::Builder::new()
            .name("aether-images".into())
            .spawn(move || {
                let rt = tokio_util_runtime();
                rt.block_on(async move {
                    let cache = ImageCache::new();
                    while let Ok(url) = req_rx.recv_async().await {
                        let cache = cache.clone();
                        let res_tx = res_tx.clone();
                        tokio::spawn(async move {
                            // Bundled emoji / sticker assets are embedded in the
                            // binary: decode straight from memory instead of HTTP.
                            let res: Option<Arc<Animation>> =
                                if let Some(path) = crate::store::local_file_path(&url) {
                                    // Local file (composer upload previews, demo
                                    // attachments): decode from disk on the
                                    // blocking pool so large photos don't stall
                                    // other image loads.
                                    let path = path.to_string();
                                    tokio::task::spawn_blocking(move || {
                                        decode_local_file_image(&path)
                                    })
                                    .await
                                    .ok()
                                    .flatten()
                                } else if crate::assets::is_bundle_url(&url) {
                                    crate::assets::load_bundle_animation(&url).map(Arc::new)
                                } else if url.contains("/stickers/")
                                    && url
                                        .split(['?', '#'])
                                        .next()
                                        .unwrap_or(&url)
                                        .to_ascii_lowercase()
                                        .ends_with(".json")
                                {
                                    // Lottie sticker: rasterize the JSON frames
                                    // on the image thread (capped at 30 fps).
                                    cache.get_lottie_animation(&url, 320).await.ok()
                                } else if url.contains("/stickers/") {
                                    // Custom guild stickers: the media CDN serves
                                    // PNG/APNG/GIF (downscaled to 320px, frame
                                    // delays preserved).
                                    cache.get_animation_sized(&url, 320).await.ok()
                                } else if is_animated_media_url(&url) {
                                    // Chat GIFs, animated WebP previews and
                                    // Discord's proxied GIF embeds: decode every
                                    // frame at up to 800px so they animate inline.
                                    cache.get_animation_sized(&url, 800).await.ok()
                                } else if is_small_static_url(&url) {
                                    // Avatars, guild/channel icons and emoji
                                    // sprites stay compact (256px is plenty for
                                    // the largest 152px avatar size).
                                    cache
                                        .get(&url)
                                        .await
                                        .ok()
                                        .map(|img| Arc::new(Animation::still((*img).clone())))
                                } else if url.contains("/banners/") {
                                    // Profile banners are displayed up to 300px+
                                    // wide; decode at up to 1024px so they stay
                                    // sharp instead of being upscaled from 160.
                                    cache
                                        .get_sized(&url, 1024)
                                        .await
                                        .ok()
                                        .map(|img| Arc::new(Animation::still((*img).clone())))
                                } else {
                                    // Image attachments, embed images and other
                                    // full-size static media: decode at native
                                    // resolution (capped at 2048px), never at
                                    // avatar/thumbnail size.
                                    cache
                                        .get_media(&url)
                                        .await
                                        .ok()
                                        .map(|img| Arc::new(Animation::still((*img).clone())))
                                };
                            let _ = res_tx.send((url, res));
                        });
                    }
                });
            })
            .expect("failed to spawn image loader thread");
        Self {
            map: Mutex::new(HashMap::new()),
            inflight: Mutex::new(HashSet::new()),
            failed: Mutex::new(HashMap::new()),
            req_tx,
            res_rx,
        }
    }

    pub fn request(&self, url: &str) {
        if self.map.lock().unwrap().contains_key(url) {
            return;
        }
        {
            let mut failed = self.failed.lock().unwrap();
            if let Some(t) = failed.get(url) {
                if t.elapsed() < Duration::from_secs(30) {
                    return;
                }
                failed.remove(url);
            }
        }
        if !self.inflight.lock().unwrap().insert(url.to_string()) {
            return;
        }
        let _ = self.req_tx.send(url.to_string());
    }

    /// Upload finished decodes to GPU textures. Cheap; call once per frame.
    pub fn pump(&self, ctx: &Context) {
        let mut uploaded = false;
        while let Ok((url, anim)) = self.res_rx.try_recv() {
            self.inflight.lock().unwrap().remove(&url);
            let Some(anim) = anim else {
                self.failed.lock().unwrap().insert(url, Instant::now());
                continue;
            };
            if anim.frames.is_empty() {
                self.failed.lock().unwrap().insert(url, Instant::now());
                continue;
            }
            self.failed.lock().unwrap().remove(&url);
            let handle =
                ctx.load_texture(url.clone(), anim.frames[0].clone(), TextureOptions::LINEAR);
            let now = Instant::now();
            self.map.lock().unwrap().insert(
                url,
                Media { handle, anim, current: 0, started: now, last_used: now },
            );
            uploaded = true;
        }
        if uploaded {
            ctx.request_repaint();
        }
        // Drop animated entries that haven't been painted for a while (e.g.
        // stickers from a closed sticker picker) to release decoded frames.
        let mut map = self.map.lock().unwrap();
        map.retain(|_, m| {
            !m.anim.is_animated() || m.last_used.elapsed() < Duration::from_secs(20)
        });
    }

    /// Current texture handle for `url` (for still images, or the currently
    /// displayed frame of an animation). Does not advance animation frames.
    pub fn get(&self, url: &str) -> Option<TextureHandle> {
        let mut map = self.map.lock().unwrap();
        let m = map.get_mut(url)?;
        m.last_used = Instant::now();
        Some(m.handle.clone())
    }

    /// Texture handle for `url` with animation playback: computes the frame for
    /// the current time, swaps the texture pixels when the frame changes and
    /// schedules the next repaint so animated stickers loop smoothly. Still
    /// images behave exactly like [`Self::get`].
    pub fn get_animated(&self, ctx: &Context, url: &str) -> Option<TextureHandle> {
        self.request(url);
        let now = Instant::now();
        let (mut handle, new_frame, wait_ms) = {
            let mut map = self.map.lock().unwrap();
            let m = map.get_mut(url)?;
            m.last_used = now;
            if !m.anim.is_animated() {
                return Some(m.handle.clone());
            }
            let total = m.anim.total_ms().max(1);
            let elapsed = now.duration_since(m.started).as_millis() as u64;
            let t = elapsed % total;
            let mut acc = 0u64;
            let mut idx = m.anim.frames.len() - 1;
            let mut remaining = 1u64;
            for (i, &d) in m.anim.delays_ms.iter().enumerate() {
                let d = d.max(1) as u64;
                if t < acc + d {
                    idx = i;
                    remaining = acc + d - t;
                    break;
                }
                acc += d;
            }
            let new_frame = if idx != m.current {
                m.current = idx;
                Some(m.anim.frames[idx].clone())
            } else {
                None
            };
            (m.handle.clone(), new_frame, remaining)
        };
        if let Some(frame) = new_frame {
            handle.set(frame, TextureOptions::LINEAR);
        }
        // Cap the wakeup interval at ~60 fps; the displayed frame is still
        // chosen from the real elapsed time, so playback speed is exact.
        ctx.request_repaint_after(Duration::from_millis(wait_ms.clamp(1, 16)));
        Some(handle)
    }
}

/// True for URLs whose bytes may be an animated GIF/WebP (message GIFs,
/// picker previews, proxied image embeds). Avatars stay on the fast still
/// path since they're painted with [`TextureStore::get`].
/// Small static assets that are always painted inside a compact avatar/icon
/// slot (and cropped into circles/squircles).
fn is_small_static_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("/avatars/")
        || lower.contains("/embed/avatars/")
        || lower.contains("/icons/")
        || lower.contains("/channel-icons/")
        || lower.contains("/role-icons/")
        || lower.contains("/emojis/")
        || lower.contains("/app-assets/")
}

fn is_animated_media_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if lower.contains("/avatars/") || lower.contains("/embed/avatars/") {
        return false;
    }
    let path = lower.split(['?', '#']).next().unwrap_or(&lower);
    path.ends_with(".gif") || path.ends_with(".webp")
}

/// Decode a local image file for previews/demo attachments. Animated
/// GIF/WebP/APNG keep their frames via the cache decoder; still images go
/// through the `image` crate and are capped at 800px on the longest side.
fn decode_local_file_image(path: &str) -> Option<Arc<Animation>> {
    let bytes = std::fs::read(path).ok()?;
    if let Ok(anim) = aether_cache::decode_animation(&bytes, 800) {
        return Some(Arc::new(anim));
    }
    let img = image::load_from_memory(&bytes).ok()?;
    let img = if img.width().max(img.height()) > 800 {
        img.thumbnail(800, 800)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let color = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
    Some(Arc::new(Animation::still(color)))
}

fn tokio_util_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("image loader runtime")
}

/// Visual presence indicator, mirroring Discord's `StatusIcon`.
///
/// `Offline` is also used for `Invisible` (the official client renders the same
/// grey ring glyph for both — `INVISIBLE`, `UNKNOWN` and `OFFLINE` all map to
/// `STATUS_OFFLINE`), and `Streaming` is `Online` with a live type-1 streaming
/// activity (the purple play-button circle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusIcon {
    Online,
    Idle,
    Dnd,
    Offline,
    Streaming,
}

impl StatusIcon {
    pub fn from_status(s: aether_models::PresenceStatus) -> Self {
        use aether_models::PresenceStatus as P;
        match s {
            P::Online => StatusIcon::Online,
            P::Idle => StatusIcon::Idle,
            P::Dnd => StatusIcon::Dnd,
            P::Offline | P::Invisible => StatusIcon::Offline,
        }
    }

    /// Presence-dot colour. Discord's StatusIcon resolves the raw palette
    /// tokens `GREEN_NEW_38`, `YELLOW_NEW_30`, `RED_NEW_46`, `NEUTRAL_34` and
    /// `PLATFORM_TWITCH` (dark theme).
    pub fn color(self) -> Color32 {
        match self {
            StatusIcon::Online => theme::STATUS_ONLINE,
            StatusIcon::Idle => theme::STATUS_IDLE,
            StatusIcon::Dnd => theme::STATUS_DND,
            StatusIcon::Offline => theme::STATUS_OFFLINE,
            StatusIcon::Streaming => theme::STATUS_STREAMING,
        }
    }
}

/// Paint Discord's official status mask glyph inside `rect`, in `color`.
///
/// These are the exact shapes from the web client's inline SVG sprite
/// (`<mask id="svg-mask-status-*">`, `maskContentUnits="objectBoundingBox"`,
/// viewBox 0 0 1 1):
/// - online:    `<circle cx=.5 cy=.5 r=.5/>`
/// - idle:      circle minus `<circle cx=.25 cy=.25 r=.375/>` (top-left bite)
/// - dnd:       circle minus `<rect x=.125 y=.375 w=.75 h=.25 rx=.125/>`
/// - offline:   circle minus `<circle cx=.5 cy=.5 r=.25/>` (a ring)
/// - streaming: circle minus `<polygon points=".35,.25 .78301275,.5 .35,.75"/>`
///
/// The mask cut-outs are transparent, so whatever is behind shows through;
/// pass that colour as `bg` to reproduce the exact look on a solid surface.
pub fn status_glyph(p: &egui::Painter, rect: Rect, icon: StatusIcon, color: Color32, bg: Color32) {
    let d = rect.width().min(rect.height());
    let c = rect.center();
    let r = d / 2.0;
    match icon {
        StatusIcon::Online => {
            p.circle_filled(c, r, color);
        }
        StatusIcon::Idle => {
            p.circle_filled(c, r, color);
            p.circle_filled(
                Pos2::new(rect.left() + 0.25 * d, rect.top() + 0.25 * d),
                0.375 * d,
                bg,
            );
        }
        StatusIcon::Dnd => {
            p.circle_filled(c, r, color);
            let bar = Rect::from_min_size(
                Pos2::new(rect.left() + 0.125 * d, rect.top() + 0.375 * d),
                Vec2::new(0.75 * d, 0.25 * d),
            );
            p.rect_filled(bar, 0.125 * d, bg);
        }
        StatusIcon::Offline => {
            p.circle_filled(c, r, color);
            p.circle_filled(c, 0.25 * d, bg);
        }
        StatusIcon::Streaming => {
            p.circle_filled(c, r, color);
            let tri = vec![
                Pos2::new(rect.left() + 0.35 * d, rect.top() + 0.25 * d),
                Pos2::new(rect.left() + 0.783_012_75 * d, rect.top() + 0.5 * d),
                Pos2::new(rect.left() + 0.35 * d, rect.top() + 0.75 * d),
            ];
            p.add(egui::Shape::convex_polygon(tri, bg, egui::Stroke::NONE));
        }
    }
}

/// Discord's avatar size spec table (`{size, status, stroke, offset}`),
/// recovered from the web client's avatar module (SIZE_16 … SIZE_152).
const AVATAR_STATUS_SPECS: &[(f32, f32, f32, f32)] = &[
    (16.0, 6.0, 2.0, 0.0),
    (20.0, 6.0, 2.0, 0.0),
    (24.0, 8.0, 3.0, 0.0),
    (32.0, 10.0, 3.0, 0.0),
    (40.0, 12.0, 4.0, 0.0),
    (44.0, 12.0, 4.0, 0.0),
    (48.0, 12.0, 4.0, 0.0),
    (56.0, 14.0, 4.0, 2.0),
    (72.0, 16.0, 6.0, 4.0),
    (80.0, 16.0, 6.0, 4.0),
    (96.0, 20.0, 8.0, 6.0),
    (120.0, 24.0, 8.0, 8.0),
    (152.0, 30.0, 10.0, 10.0),
];

/// `(status icon size, cutout stroke, corner offset)` for an avatar of `size`
/// px — the nearest official avatar size spec.
pub fn avatar_status_spec(size: f32) -> (f32, f32, f32) {
    AVATAR_STATUS_SPECS
        .iter()
        .min_by(|a, b| (a.0 - size).abs().total_cmp(&(b.0 - size).abs()))
        .map(|&(_, status, stroke, offset)| (status, stroke, offset))
        .unwrap_or((10.0, 3.0, 0.0))
}

/// Paint an avatar (texture if cached, else a colored initial circle) with an
/// optional presence status indicator in the bottom-right corner.
///
/// Geometry matches the official client: the status box is `status` px square
/// and sits `offset` px in from the avatar's bottom-right corner; the avatar
/// mask carves a circular notch of `status + 2*stroke` px around it, painted
/// here as a `panel_bg` disc, and the mask glyph is painted on top.
pub fn avatar(
    p: &egui::Painter,
    rect: Rect,
    textures: &TextureStore,
    user: &aether_models::User,
    status: Option<StatusIcon>,
    panel_bg: Color32,
) {
    avatar_with_opacity(p, rect, textures, user, status, panel_bg, 1.0);
}

/// [`avatar`] with a group opacity multiplier (0.0–1.0). Used for offline
/// members: Discord's member list renders offline rows at `.3` opacity and
/// restores full opacity on hover (`.offline:hover{opacity:1}`).
pub fn avatar_with_opacity(
    p: &egui::Painter,
    rect: Rect,
    textures: &TextureStore,
    user: &aether_models::User,
    status: Option<StatusIcon>,
    panel_bg: Color32,
    opacity: f32,
) {
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut painted = false;
    if let Some(url) = user.avatar_url(64) {
        textures.request(&url);
        if let Some(tex) = textures.get(&url) {
            p.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            );
            painted = true;
        }
    }
    if !painted {
        let accent = default_accent(user.id);
        p.circle_filled(
            rect.center(),
            rect.width() / 2.0,
            Color32::from_rgba_unmultiplied(
                ((accent >> 16) & 0xff) as u8,
                ((accent >> 8) & 0xff) as u8,
                (accent & 0xff) as u8,
                alpha,
            ),
        );
        let initial = user
            .display_name()
            .chars()
            .next()
            .map(|ch| ch.to_ascii_uppercase())
            .unwrap_or('?');
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initial.to_string(),
            egui::FontId::proportional(rect.width() * 0.62),
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        );
    }
    // Nitro avatar decoration overlay: official `--decoration-to-avatar-ratio`
    // is 1.2x the avatar box, centred on the avatar.
    if let Some(url) = user.avatar_decoration_url(256) {
        textures.request(&url);
        if let Some(tex) = textures.get(&url) {
            let deco = Rect::from_center_size(rect.center(), rect.size() * 1.2);
            p.image(
                tex.id(),
                deco,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            );
        }
    }
    if let Some(icon) = status {
        let size = rect.width().min(rect.height());
        let (status_px, stroke, offset) = avatar_status_spec(size);
        let box_rect = Rect::from_min_size(
            Pos2::new(
                rect.right() - status_px - offset,
                rect.bottom() - status_px - offset,
            ),
            Vec2::splat(status_px),
        );
        // Circular notch cut out of the avatar (status + 2*stroke diameter).
        // The notch is transparency, not paint, so it stays `panel_bg`.
        p.circle_filled(box_rect.center(), status_px / 2.0 + stroke, panel_bg);
        let color = if alpha == 255 {
            icon.color()
        } else {
            Color32::from_rgba_unmultiplied(
                icon.color().r(),
                icon.color().g(),
                icon.color().b(),
                alpha,
            )
        };
        status_glyph(p, box_rect, icon, color, panel_bg);
    }
}

/// Paint a texture clipped to a circle using a textured disc mesh (maps the
/// square texture's inscribed circle). Used for square group DM icon assets
/// (custom channel icons / bundled default group tiles), which the official
/// client masks into the round DM avatar shape via CSS/SVG masks.
fn image_circle(p: &egui::Painter, rect: Rect, texture: egui::TextureId, tint: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    let uv = |pos: Pos2| {
        egui::Pos2::new(
            ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
            ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0),
        )
    };
    let segs = 48u32;
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: c,
        uv: uv(c),
        color: tint,
    });
    for i in 0..=segs {
        let a = i as f32 / segs as f32 * std::f32::consts::TAU;
        let pos = Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r);
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv: uv(pos),
            color: tint,
        });
    }
    for i in 0..segs {
        mesh.indices.extend_from_slice(&[0, 1 + i, 2 + i]);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Paint a presence status glyph at the bottom-right of an avatar, carving the
/// circular notch out with the surrounding panel colour.
fn paint_avatar_status(p: &egui::Painter, rect: Rect, icon: StatusIcon, bg: Color32) {
    let size = rect.width().min(rect.height());
    let (status_px, stroke, offset) = avatar_status_spec(size);
    let box_rect = Rect::from_min_size(
        Pos2::new(
            rect.right() - status_px - offset,
            rect.bottom() - status_px - offset,
        ),
        Vec2::splat(status_px),
    );
    p.circle_filled(box_rect.center(), status_px / 2.0 + stroke, bg);
    status_glyph(p, box_rect, icon, icon.color(), bg);
}

/// Official diagonal facepile (web client modules 954376 + 478063): two
/// overlapping circular recipient avatars. Back avatar diameter = size/1.5 at
/// the top-left; front avatar diameter = floor(size/1.5) centred at
/// (size/3 + front/2, size/3 + front/2), with a background halo of radius
/// `3 + front/2` cut out around it so the two PFPs stay visually separated.
fn diagonal_facepile(
    p: &egui::Painter,
    rect: Rect,
    textures: &TextureStore,
    recipients: &[aether_models::User],
    panel_bg: Color32,
    status: Option<StatusIcon>,
) {
    let size = rect.width().min(rect.height());
    let origin = Pos2::new(rect.center().x - size / 2.0, rect.center().y - size / 2.0);
    let back_size = size / 1.5;
    let front_size = back_size.floor();
    let front_center = Pos2::new(
        origin.x + size / 3.0 + front_size / 2.0,
        origin.y + size / 3.0 + front_size / 2.0,
    );
    if let Some(u) = recipients.first() {
        let back_rect = Rect::from_min_size(origin, Vec2::splat(back_size));
        avatar(p, back_rect, textures, u, None, panel_bg);
    }
    p.circle_filled(front_center, 3.0 + front_size / 2.0, panel_bg);
    if let Some(u) = recipients.get(1) {
        let front_rect = Rect::from_center_size(front_center, Vec2::splat(front_size));
        avatar(p, front_rect, textures, u, None, panel_bg);
    }
    if let Some(icon) = status {
        paint_avatar_status(p, rect, icon, panel_bg);
    }
}

/// Paint a group DM icon exactly like the official `ChannelAvatar`:
/// - custom channel icon (`channel.icon`) → CDN `/channel-icons/{id}/{hash}`;
/// - no icon and ≥2 recipients → diagonal facepile of the first two PFPs;
/// - otherwise → one of the 8 bundled official default group DM tiles chosen
///   by the channel snowflake timestamp modulo 8.
/// Custom icons / default tiles are masked into the same circular shape as
/// avatars; a presence dot (online if any recipient is online) can be shown.
pub fn group_avatar(
    p: &egui::Painter,
    rect: Rect,
    textures: &TextureStore,
    channel: &aether_models::Channel,
    panel_bg: Color32,
    status: Option<StatusIcon>,
) {
    if channel.recipients.len() >= 2 && channel.icon.is_none() {
        diagonal_facepile(p, rect, textures, &channel.recipients[..2], panel_bg, status);
        return;
    }
    let url = channel
        .icon_url(128)
        .unwrap_or_else(|| crate::assets::group_dm_avatar_url(channel.id));
    textures.request(&url);
    let size = rect.width().min(rect.height());
    if let Some(tex) = textures.get(&url) {
        image_circle(p, rect, tex.id(), Color32::WHITE);
    } else {
        // Loading placeholder: filled disc with a group glyph.
        p.circle_filled(rect.center(), size / 2.0, theme::BLURPLE);
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "G",
            egui::FontId::proportional(size * 0.5),
            Color32::from_gray(235),
        );
    }
    if let Some(icon) = status {
        paint_avatar_status(p, rect, icon, panel_bg);
    }
}

/// Paint a status glyph only (diameter `2 * radius`) centred at `center`.
pub fn status_dot(p: &egui::Painter, center: Pos2, radius: f32, icon: StatusIcon, bg: Color32) {
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    status_glyph(p, rect, icon, icon.color(), bg);
}

/// Paint an image attachment / embed image, scaled to fit max_size.
pub fn image_fit(ui: &mut egui::Ui, textures: &TextureStore, url: &str, max_size: Vec2) {
    textures.request(url);
    if let Some(tex) = textures.get(url) {
        let size = tex.size_vec2();
        let scale = (max_size.x / size.x).min(max_size.y / size.y).min(1.0);
        let draw = Vec2::new(size.x * scale, size.y * scale);
        let (rect, _) = ui.allocate_exact_size(draw, egui::Sense::hover());
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(max_size.x.min(240.0), 120.0), egui::Sense::hover());
        theme::round_rect(ui.painter(), rect, 6.0, theme::c(0x2b2d31));
        theme::text_at(
            ui.painter(),
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "loading image…",
            12.0,
            theme::TEXT_MUTED(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_models::PresenceStatus as P;

    #[test]
    fn status_icon_matches_official_mapping() {
        assert_eq!(StatusIcon::from_status(P::Online), StatusIcon::Online);
        assert_eq!(StatusIcon::from_status(P::Idle), StatusIcon::Idle);
        assert_eq!(StatusIcon::from_status(P::Dnd), StatusIcon::Dnd);
        assert_eq!(StatusIcon::from_status(P::Offline), StatusIcon::Offline);
        // The official mask selection sends INVISIBLE to the offline glyph.
        assert_eq!(StatusIcon::from_status(P::Invisible), StatusIcon::Offline);
        // Presence-dot raw palette tokens from the web client's StatusIcon.
        assert_eq!(StatusIcon::Online.color(), theme::c(0x45a366)); // GREEN_NEW_38
        assert_eq!(StatusIcon::Idle.color(), theme::c(0xffc04e)); // YELLOW_NEW_30
        assert_eq!(StatusIcon::Dnd.color(), theme::c(0xda3e44)); // RED_NEW_46
        assert_eq!(StatusIcon::Offline.color(), theme::c(0x84858d)); // NEUTRAL_34
        assert_eq!(StatusIcon::Streaming.color(), theme::c(0x9147ff)); // PLATFORM_TWITCH
    }

    #[test]
    fn avatar_status_spec_follows_official_size_table() {
        // {size, status, stroke, offset} from the web client's avatar module.
        assert_eq!(avatar_status_spec(16.0), (6.0, 2.0, 0.0));
        assert_eq!(avatar_status_spec(24.0), (8.0, 3.0, 0.0));
        assert_eq!(avatar_status_spec(32.0), (10.0, 3.0, 0.0));
        assert_eq!(avatar_status_spec(40.0), (12.0, 4.0, 0.0));
        assert_eq!(avatar_status_spec(48.0), (12.0, 4.0, 0.0));
        assert_eq!(avatar_status_spec(56.0), (14.0, 4.0, 2.0));
        assert_eq!(avatar_status_spec(80.0), (16.0, 6.0, 4.0));
        assert_eq!(avatar_status_spec(96.0), (20.0, 8.0, 6.0));
        assert_eq!(avatar_status_spec(120.0), (24.0, 8.0, 8.0));
        assert_eq!(avatar_status_spec(152.0), (30.0, 10.0, 10.0));
    }
}
