//! Official Discord colored file-type icons for attachment upload previews
//! and sent file cards (web build 698700, CSS module `83342` -> `_sBdlOA` /
//! `719` -> `_9z-XO`). The PNGs were rasterised from the client's own SVG
//! asset paths (`/assets/<hash>.svg` for each `icon_sBdlOA.<type>` class).

use eframe::egui::{self, Color32, Painter, Pos2, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTypeIcon {
    Unknown,
    Acrobat,
    Archive,
    Code,
    Document,
    Spreadsheet,
    Audio,
    Video,
    Webcode,
    Photoshop,
}

impl FileTypeIcon {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Acrobat => "acrobat",
            Self::Archive => "archive",
            Self::Code => "code",
            Self::Document => "document",
            Self::Spreadsheet => "spreadsheet",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Webcode => "webcode",
            Self::Photoshop => "photoshop",
        }
    }

    pub const fn png(self) -> &'static [u8] {
        match self {
            Self::Unknown => include_bytes!("../assets/file_types/unknown.png"),
            Self::Acrobat => include_bytes!("../assets/file_types/acrobat.png"),
            Self::Archive => include_bytes!("../assets/file_types/archive.png"),
            Self::Code => include_bytes!("../assets/file_types/code.png"),
            Self::Document => include_bytes!("../assets/file_types/document.png"),
            Self::Spreadsheet => include_bytes!("../assets/file_types/spreadsheet.png"),
            Self::Audio => include_bytes!("../assets/file_types/audio.png"),
            Self::Video => include_bytes!("../assets/file_types/video.png"),
            Self::Webcode => include_bytes!("../assets/file_types/webcode.png"),
            Self::Photoshop => include_bytes!("../assets/file_types/photoshop.png"),
        }
    }

    /// Classify a file the way Discord's attachment renderer chooses a file
    /// icon (`getFileType`): by extension first, then MIME family fallback.
    pub fn classify(filename: &str, content_type: Option<&str>) -> Self {
        let ext = filename
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        let by_ext = match ext.as_str() {
            "pdf" => Some(Self::Acrobat),
            "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" => Some(Self::Archive),
            "rs" | "c" | "h" | "cc" | "cpp" | "hpp" | "cxx" | "cs" | "java" | "go" | "rb"
            | "php" | "swift" | "kt" | "kts" | "sh" | "bash" | "zsh" | "bat" | "ps1" | "sql"
            | "lua" | "pl" | "r" | "m" | "mm" | "scala" | "dart" => Some(Self::Code),
            "html" | "htm" | "css" | "scss" | "sass" | "less" | "js" | "mjs" | "cjs" | "jsx"
            | "ts" | "tsx" | "json" | "xml" | "yaml" | "yml" | "vue" | "svelte" => {
                Some(Self::Webcode)
            }
            "doc" | "docx" | "txt" | "md" | "markdown" | "rtf" | "odt" | "pages" | "tex"
            | "log" => Some(Self::Document),
            "xls" | "xlsx" | "csv" | "tsv" | "ods" | "numbers" => Some(Self::Spreadsheet),
            "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "wma" | "opus" | "mid" | "midi" => {
                Some(Self::Audio)
            }
            "mp4" | "mov" | "webm" | "mkv" | "avi" | "m4v" | "mpg" | "mpeg" | "wmv" | "flv" => {
                Some(Self::Video)
            }
            "psd" => Some(Self::Photoshop),
            _ => None,
        };
        if let Some(kind) = by_ext {
            return kind;
        }
        let ct = content_type.unwrap_or("").to_ascii_lowercase();
        if ct == "application/pdf" {
            Self::Acrobat
        } else if ct.contains("zip")
            || ct.contains("rar")
            || ct.contains("7z")
            || ct.contains("tar")
            || ct.contains("gzip")
        {
            Self::Archive
        } else if ct.contains("spreadsheet") || ct.contains("excel") || ct == "text/csv" {
            Self::Spreadsheet
        } else if ct == "text/html"
            || ct == "text/css"
            || ct.contains("javascript")
            || ct.contains("json")
            || ct.contains("xml")
        {
            Self::Webcode
        } else if ct.starts_with("audio/") {
            Self::Audio
        } else if ct.starts_with("video/") {
            Self::Video
        } else if ct.contains("photoshop") {
            Self::Photoshop
        } else if ct.starts_with("text/") || ct.contains("word") || ct.contains("document") {
            Self::Document
        } else if ct.starts_with("image/") {
            // Images normally render as a thumbnail; this is the fallback
            // sheet when the thumbnail can't be decoded.
            Self::Unknown
        } else {
            Self::Unknown
        }
    }
}

fn texture(p: &Painter, icon: FileTypeIcon) -> Option<egui::TextureHandle> {
    let ctx = p.ctx();
    let id = egui::Id::new(("aether-file-type-icon", icon.name()));
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(tex);
    }
    let img = image::load_from_memory(icon.png()).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let pixels = egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        img.as_raw(),
    );
    let handle = ctx.load_texture(
        format!("file-type-{}", icon.name()),
        pixels,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// Paint the colored 3:4 file-sheet icon filling `rect`.
pub fn draw(p: &Painter, icon: FileTypeIcon, rect: Rect) {
    if let Some(tex) = texture(p, icon) {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        p.image(tex.id(), rect, uv, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_official_upload_categories() {
        assert_eq!(FileTypeIcon::classify("spec.pdf", None), FileTypeIcon::Acrobat);
        assert_eq!(FileTypeIcon::classify("build.zip", None), FileTypeIcon::Archive);
        assert_eq!(FileTypeIcon::classify("main.rs", None), FileTypeIcon::Code);
        assert_eq!(FileTypeIcon::classify("index.html", None), FileTypeIcon::Webcode);
        assert_eq!(FileTypeIcon::classify("notes.md", None), FileTypeIcon::Document);
        assert_eq!(FileTypeIcon::classify("budget.xlsx", None), FileTypeIcon::Spreadsheet);
        assert_eq!(FileTypeIcon::classify("clip.mp3", None), FileTypeIcon::Audio);
        assert_eq!(FileTypeIcon::classify("demo.mp4", None), FileTypeIcon::Video);
        assert_eq!(FileTypeIcon::classify("mockup.psd", None), FileTypeIcon::Photoshop);
        assert_eq!(FileTypeIcon::classify("data.bin", None), FileTypeIcon::Unknown);
        assert_eq!(
            FileTypeIcon::classify("unknown-extension", Some("application/pdf")),
            FileTypeIcon::Acrobat
        );
    }

    #[test]
    fn all_embedded_icons_decode_to_official_size() {
        for icon in [
            FileTypeIcon::Unknown,
            FileTypeIcon::Acrobat,
            FileTypeIcon::Archive,
            FileTypeIcon::Code,
            FileTypeIcon::Document,
            FileTypeIcon::Spreadsheet,
            FileTypeIcon::Audio,
            FileTypeIcon::Video,
            FileTypeIcon::Webcode,
            FileTypeIcon::Photoshop,
        ] {
            let img = image::load_from_memory(icon.png()).expect("file type png decodes");
            assert_eq!((img.width(), img.height()), (144, 192), "{icon:?}");
        }
    }
}
