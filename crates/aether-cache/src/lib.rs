//! In-memory media cache (moka) with background fetch + decode.
//!
//! All network I/O and image decoding happen on the async runtime; the UI
//! thread only ever receives fully decoded `egui::ColorImage`s. Avatars are
//! circle-cropped and guild icons squircle-cropped to alpha so they can be
//! painted directly with `Painter::image`.


use image::AnimationDecoder;
use moka::future::Cache;
use std::io::Cursor;
use std::sync::Arc;

/// A still or animated image decoded into egui-ready frames. Still images have
/// a single frame (and a zero delay); animated WebP / APNG stickers carry one
/// frame per animation frame plus its display duration in milliseconds.
#[derive(Clone)]
pub struct Animation {
    pub frames: Vec<egui::ColorImage>,
    pub delays_ms: Vec<u32>,
}

impl Animation {
    pub fn still(img: egui::ColorImage) -> Self {
        Self { frames: vec![img], delays_ms: vec![0] }
    }

    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    pub fn total_ms(&self) -> u64 {
        self.delays_ms.iter().map(|&d| d.max(1) as u64).sum()
    }

    fn weight_bytes(&self) -> u32 {
        let px: usize = self
            .frames
            .iter()
            .map(|f| f.size[0] * f.size[1] * 4)
            .sum();
        px.min(u32::MAX as usize) as u32
    }
}

#[derive(Clone)]
pub struct ImageCache {
    cache: Cache<String, Arc<egui::ColorImage>>,
    anim_cache: Cache<String, Arc<Animation>>,
    http: reqwest::Client,
}

#[derive(Clone, Copy, PartialEq)]
enum Crop {
    Circle,
    Squircle,
    None,
}

impl ImageCache {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent("Aether/0.1")
            .build()
            .unwrap_or_default();
        Self {
            cache: Cache::builder()
                .max_capacity(128 * 1024 * 1024) // decoded bytes budget
                .weigher(|_k: &String, v: &Arc<egui::ColorImage>| {
                    (v.size[0] * v.size[1] * 4).min(u32::MAX as usize) as u32
                })
                .build(),
            anim_cache: Cache::builder()
                .max_capacity(256 * 1024 * 1024) // decoded animation frames budget
                .weigher(|_k: &String, v: &Arc<Animation>| v.weight_bytes())
                .build(),
            http,
        }
    }

    /// Fetch, decode, crop and cache (small avatar/icon/emoji size).
    /// Never blocks the caller's thread for long.
    pub async fn get(&self, url: &str) -> Result<Arc<egui::ColorImage>, String> {
        let crop = Self::crop_for_url(url);
        self.get_cached(url, 256, crop).await
    }

    /// Fetch, decode, crop and cache at an explicit longest-side pixel cap.
    /// Used for higher-resolution static assets (profile banners, avatar
    /// decorations) while avatars/icons keep their compact textures.
    pub async fn get_sized(
        &self,
        url: &str,
        max_px: u32,
    ) -> Result<Arc<egui::ColorImage>, String> {
        let crop = Self::crop_for_url(url);
        self.get_cached(url, max_px, crop).await
    }

    /// Fetch and decode a full-resolution static media image (image
    /// attachments, embed images, external static previews). Capped at 2048px
    /// on the longest side for memory safety, never downscaled to avatar size
    /// and never cropped.
    pub async fn get_media(&self, url: &str) -> Result<Arc<egui::ColorImage>, String> {
        self.get_cached(url, 2048, Crop::None).await
    }

    fn crop_for_url(url: &str) -> Crop {
        if url.contains("/avatars/") || url.contains("/embed/avatars/") {
            Crop::Circle
        } else if url.contains("/icons/") || url.contains("/guilds/") || url.contains("/banners/") {
            Crop::Squircle
        } else {
            Crop::None
        }
    }

    async fn get_cached(
        &self,
        url: &str,
        max_px: u32,
        crop: Crop,
    ) -> Result<Arc<egui::ColorImage>, String> {
        let key = format!("{max_px}:{url}");
        if let Some(hit) = self.cache.get(&key).await {
            return Ok(hit);
        }
        let bytes = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("image fetch {url}: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("image read {url}: {e}"))?;

        let img =
            tokio::task::spawn_blocking(move || decode_and_crop(&bytes, crop, max_px))
                .await
                .map_err(|e| format!("decode task panicked: {e}"))??;

        let img = Arc::new(img);
        self.cache.insert(key, img.clone()).await;
        Ok(img)
    }

    /// Fetch and decode an animated image (APNG / animated WebP), falling back
    /// to a single-frame [`Animation`] for still images. Used for custom
    /// (non-bundled) Discord stickers served from the media CDN.
    pub async fn get_animation(&self, url: &str) -> Result<Arc<Animation>, String> {
        self.get_animation_sized(url, 160).await
    }

    /// Fetch and rasterize a Lottie sticker (Discord serves Lottie as
    /// `/stickers/{id}.json`). Frames are rendered to RGBA at up to `max_px`
    /// and capped at 30 fps so stickers animate smoothly without heavy work.
    pub async fn get_lottie_animation(&self, url: &str, max_px: u32) -> Result<Arc<Animation>, String> {
        let key = format!("lottie:{max_px}:{url}");
        if let Some(hit) = self.anim_cache.get(&key).await {
            return Ok(hit);
        }
        let bytes = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("lottie fetch {url}: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("lottie read {url}: {e}"))?;
        let anim = tokio::task::spawn_blocking(move || decode_lottie_animation(&bytes, max_px))
            .await
            .map_err(|e| format!("lottie task panicked: {e}"))??;
        let anim = Arc::new(anim);
        self.anim_cache.insert(key, anim.clone()).await;
        Ok(anim)
    }

    /// Like [`Self::get_animation`] with an explicit longest-side downscale
    /// cap. Used for chat GIFs (larger) versus stickers (160px).
    pub async fn get_animation_sized(&self, url: &str, max_px: u32) -> Result<Arc<Animation>, String> {
        let key = format!("{max_px}:{url}");
        if let Some(hit) = self.anim_cache.get(&key).await {
            return Ok(hit);
        }
        let bytes = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("image fetch {url}: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("image read {url}: {e}"))?;
        let anim = tokio::task::spawn_blocking(move || decode_animation(&bytes, max_px))
            .await
            .map_err(|e| format!("decode task panicked: {e}"))??;
        let anim = Arc::new(anim);
        self.anim_cache.insert(key, anim.clone()).await;
        Ok(anim)
    }
}

/// Rasterize a Discord Lottie sticker (JSON) into an [`Animation`] using the
/// pure-Rust `rasterlottie` renderer. Playback is capped at 30 fps.
pub fn decode_lottie_animation(bytes: &[u8], max_px: u32) -> Result<Animation, String> {
    use rasterlottie::{Animation as LottieAnimation, RenderConfig, Renderer};
    let text = std::str::from_utf8(bytes).map_err(|e| format!("lottie utf8: {e}"))?;
    let anim = LottieAnimation::from_json_str(text).map_err(|e| format!("lottie parse: {e}"))?;
    if anim.width == 0 || anim.height == 0 {
        return Err("lottie canvas is empty".into());
    }
    let prepared = Renderer::default()
        .prepare(&anim)
        .map_err(|e| format!("lottie prepare: {e}"))?;
    let src_fps = anim.frame_rate.max(1.0);
    let duration = ((anim.out_point - anim.in_point).max(0.0) / src_fps).max(1.0 / src_fps);
    let fps = src_fps.min(30.0).max(1.0);
    let frame_count = ((duration * fps).round() as usize).clamp(1, 90);
    let delay = ((1000.0 / fps).round() as u32).max(1);
    let longest = anim.width.max(anim.height) as f32;
    let scale = if longest > max_px as f32 {
        max_px as f32 / longest
    } else {
        1.0
    };
    let mut cfg = RenderConfig::default();
    cfg.background.r = 0;
    cfg.background.g = 0;
    cfg.background.b = 0;
    cfg.background.a = 0;
    cfg.scale = scale;
    let mut frames = Vec::with_capacity(frame_count);
    let mut delays = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let t = if frame_count > 1 {
            anim.in_point + (anim.out_point - anim.in_point) * (i as f32 / frame_count as f32)
        } else {
            anim.in_point
        };
        let frame = prepared
            .render_frame(t, cfg)
            .map_err(|e| format!("lottie render: {e}"))?;
        let img = egui::ColorImage::from_rgba_unmultiplied(
            [frame.width as usize, frame.height as usize],
            &frame.pixels,
        );
        frames.push(img);
        delays.push(delay);
    }
    if frames.is_empty() {
        return Err("lottie produced no frames".into());
    }
    if frames.len() == 1 {
        delays[0] = 0;
    }
    Ok(Animation { frames, delays_ms: delays })
}

/// Decode an animated GIF / WebP / APNG (or a still image of those formats)
/// from memory into an [`Animation`], downscaling frames whose longest side
/// exceeds `max_px`. Frame delays of zero fall back to 100 ms.
pub fn decode_animation(bytes: &[u8], max_px: u32) -> Result<Animation, String> {
    if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return decode_gif_animation(bytes, max_px);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return decode_webp_animation(bytes, max_px);
    }
    if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return decode_png_animation(bytes, max_px);
    }
    Err("unsupported animated image format".into())
}

/// Decode a GIF (single frame or animated) with the `image` crate's GIF
/// decoder; delays come from the Graphic Control Extension.
fn decode_gif_animation(bytes: &[u8], max_px: u32) -> Result<Animation, String> {
    let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
        .map_err(|e| format!("gif decode: {e}"))?;
    let frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|e| format!("gif animation decode: {e}"))?;
    if frames.is_empty() {
        return Err("gif contained no frames".into());
    }
    let mut out_frames = Vec::with_capacity(frames.len());
    let mut delays = Vec::with_capacity(frames.len());
    for f in frames {
        let (num, den) = f.delay().numer_denom_ms();
        delays.push(frame_delay_ms(num, den));
        out_frames.push(color_from_rgba(f.into_buffer(), max_px));
    }
    if out_frames.len() == 1 {
        delays[0] = 0;
    }
    Ok(Animation { frames: out_frames, delays_ms: delays })
}

fn decode_webp_animation(bytes: &[u8], max_px: u32) -> Result<Animation, String> {
    let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))
        .map_err(|e| format!("webp decode: {e}"))?;
    if !decoder.has_animation() {
        let img = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
            .map_err(|e| format!("webp decode: {e}"))?;
        return Ok(Animation::still(color_from_dynamic(img, max_px)));
    }
    let frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|e| format!("webp animation decode: {e}"))?;
    if frames.is_empty() {
        return Err("webp animation contained no frames".into());
    }
    let mut out_frames = Vec::with_capacity(frames.len());
    let mut delays = Vec::with_capacity(frames.len());
    for f in frames {
        let (num, den) = f.delay().numer_denom_ms();
        delays.push(frame_delay_ms(num, den));
        out_frames.push(color_from_rgba(f.into_buffer(), max_px));
    }
    if out_frames.len() == 1 {
        delays[0] = 0;
    }
    Ok(Animation { frames: out_frames, delays_ms: delays })
}

fn decode_png_animation(bytes: &[u8], max_px: u32) -> Result<Animation, String> {
    let decoder = image::codecs::png::PngDecoder::new(Cursor::new(bytes))
        .map_err(|e| format!("png decode: {e}"))?;
    let is_apng = decoder.is_apng().map_err(|e| format!("png decode: {e}"))?;
    if !is_apng {
        let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(|e| format!("png decode: {e}"))?;
        return Ok(Animation::still(color_from_dynamic(img, max_px)));
    }
    let frames = decoder
        .apng()
        .map_err(|e| format!("apng decode: {e}"))?
        .into_frames()
        .collect_frames()
        .map_err(|e| format!("apng decode: {e}"))?;
    if frames.is_empty() {
        return Err("apng contained no frames".into());
    }
    let mut out_frames = Vec::with_capacity(frames.len());
    let mut delays = Vec::with_capacity(frames.len());
    for f in frames {
        let (num, den) = f.delay().numer_denom_ms();
        delays.push(frame_delay_ms(num, den));
        out_frames.push(color_from_rgba(f.into_buffer(), max_px));
    }
    if out_frames.len() == 1 {
        delays[0] = 0;
    }
    Ok(Animation { frames: out_frames, delays_ms: delays })
}

fn frame_delay_ms(num: u32, den: u32) -> u32 {
    if num == 0 || den == 0 {
        return 100;
    }
    ((num as f64 / den as f64).round() as u32).max(10)
}

fn target_dims(w: u32, h: u32, max_px: u32) -> (u32, u32) {
    let longest = w.max(h);
    if longest <= max_px || longest == 0 {
        return (w, h);
    }
    let scale = max_px as f64 / longest as f64;
    (
        ((w as f64 * scale).round() as u32).max(1),
        ((h as f64 * scale).round() as u32).max(1),
    )
}

fn color_from_rgba(img: image::RgbaImage, max_px: u32) -> egui::ColorImage {
    let (w, h) = img.dimensions();
    let (tw, th) = target_dims(w, h, max_px);
    let img = if (tw, th) != (w, h) {
        image::imageops::resize(&img, tw, th, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let (w, h) = img.dimensions();
    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw())
}

fn color_from_dynamic(img: image::DynamicImage, max_px: u32) -> egui::ColorImage {
    color_from_rgba(img.to_rgba8(), max_px)
}

fn decode_and_crop(bytes: &[u8], crop: Crop, max_px: u32) -> Result<egui::ColorImage, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("image decode: {e}"))?;
    let rgba_src = img.to_rgba8();
    let (w0, h0) = rgba_src.dimensions();
    let (tw, th) = target_dims(w0, h0, max_px);
    let rgba = if (tw, th) != (w0, h0) {
        image::imageops::resize(&rgba_src, tw, th, image::imageops::FilterType::Lanczos3)
    } else {
        rgba_src
    };
    let (w, h) = rgba.dimensions();
    let mut pixels = rgba.into_raw();
    match crop {
        Crop::Circle => circle_crop(&mut pixels, w, h),
        Crop::Squircle => squircle_crop(&mut pixels, w, h, 0.30),
        Crop::None => {}
    }
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        &pixels,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_media_decodes_at_full_resolution_while_avatars_stay_small() {
        let src = image::RgbaImage::from_pixel(800, 600, image::Rgba([120, 80, 200, 255]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(src)
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();

        // Attachments/embeds go through `get_media` (Crop::None, max 2048):
        // an 800x600 PNG stays 800x600 instead of being blurred up from 160px.
        let media = decode_and_crop(&bytes, Crop::None, 2048).unwrap();
        assert_eq!(media.size, [800, 600]);

        // Avatars/icons stay on the compact path (capped at max_px, preserving
        // aspect ratio).
        let small = decode_and_crop(&bytes, Crop::None, 256).unwrap();
        assert_eq!(small.size, [256, 192]);
    }
}

/// Softly zeroes alpha outside the circle (1px feather).
fn circle_crop(px: &mut [u8], w: u32, h: u32) {
    let (w, h) = (w as f32, h as f32);
    let cx = w / 2.0;
    let cy = h / 2.0;
    let r = w.min(h) / 2.0;
    for y in 0..(h as u32) {
        for x in 0..(w as u32) {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y as usize * w as usize) + x as usize) * 4 + 3;
            if idx + 1 > px.len() {
                continue;
            }
            if dist > r {
                px[idx] = 0;
            } else if dist > r - 1.0 {
                let t = (r - dist).clamp(0.0, 1.0);
                px[idx] = (px[idx] as f32 * t) as u8;
            }
        }
    }
}

/// Rounded-square crop (Discord's squircle uses ~30% corner radius).
fn squircle_crop(px: &mut [u8], w: u32, h: u32, radius_frac: f32) {
    let (w, h) = (w as f32, h as f32);
    let r = (w.min(h) * radius_frac).min(w / 2.0).min(h / 2.0);
    for y in 0..(h as u32) {
        for x in 0..(w as u32) {
            let dx = x as f32 + 0.5;
            let dy = y as f32 + 0.5;
            // Signed-rounded-box corner distance: how far past the inner
            // (non-corner) rectangle this pixel lies, per axis. Zero inside
            // the straight middle band, growing only in the four corners.
            let qx = ((dx - w / 2.0).abs() - (w / 2.0 - r)).max(0.0);
            let qy = ((dy - h / 2.0).abs() - (h / 2.0 - r)).max(0.0);
            let dist = (qx * qx + qy * qy).sqrt();
            let idx = ((y as usize * w as usize) + x as usize) * 4 + 3;
            if idx + 1 > px.len() {
                continue;
            }
            if qx > 0.0 && qy > 0.0 {
                if dist > r {
                    px[idx] = 0;
                } else if dist > r - 1.0 {
                    let t = (r - dist).clamp(0.0, 1.0);
                    px[idx] = (px[idx] as f32 * t) as u8;
                }
            }
        }
    }
}
