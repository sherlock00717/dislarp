//! Chat background image (Phase 6).
//!
//! Stores the person's chosen background image and how it is drawn, persisted
//! in local storage only. The UI reads this state to paint the chat stage;
//! the core owns the model and validation.

use crate::background_video::BackgroundVideo;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The largest image file the window is asked to decode as a background.
pub const MAX_BACKGROUND_BYTES: u64 = 64 << 20;

/// Which single window background source is chosen: none, an image or a
/// video. A window draws at most one background at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundType {
    #[default]
    None,
    Image,
    Video,
}

/// Enforces that an image and a video are never both chosen or usable.
///
/// A usable video wins over an image because it draws above it; otherwise an
/// image is kept and the video cleared (even a disabled one, so only one
/// source stays stored). Returns whether the other slot was cleared.
pub fn exclusive(image: &mut Option<BackgroundImage>, video: &mut Option<BackgroundVideo>) -> bool {
    if image.is_none() || video.is_none() {
        return false;
    }
    if video.as_ref().is_some_and(BackgroundVideo::is_usable) {
        *image = None;
    } else {
        *video = None;
    }
    true
}

/// Why `source` can't be drawn as a background, or `Ok(())` when it can.
///
/// Only local image files are accepted: a path that doesn't exist, is a
/// directory, is too large, or isn't a PNG, JPEG, WebP, GIF or BMP is refused
/// before the window tries to decode it.
pub fn check_source(source: &str) -> Result<(), String> {
    let source = source.trim();
    if source.is_empty() {
        return Err("No image was chosen.".to_string());
    }
    if source.starts_with("http://") || source.starts_with("https://") {
        return Err("Background images must be a local file.".to_string());
    }
    let path = Path::new(source);
    let meta =
        std::fs::metadata(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} isn't a file.", path.display()));
    }
    if meta.len() > MAX_BACKGROUND_BYTES {
        return Err(format!(
            "{} is {} MiB; the most is {} MiB.",
            path.display(),
            meta.len() >> 20,
            MAX_BACKGROUND_BYTES >> 20
        ));
    }
    let mut head = [0u8; 12];
    let read = std::fs::File::open(path)
        .and_then(|mut file| std::io::Read::read(&mut file, &mut head))
        .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    if !looks_like_image(&head[..read]) {
        return Err(format!(
            "{} isn't a PNG, JPEG, WebP, GIF or BMP image.",
            path.display()
        ));
    }
    Ok(())
}

fn looks_like_image(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP")
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || bytes.starts_with(b"BM")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BackgroundImageFit {
    #[default]
    Cover,
    Contain,
    Stretch,
    Tile,
    Center,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackgroundImage {
    /// Path or URL of the image to draw behind the chat.
    pub source: String,
    pub fit: BackgroundImageFit,
    /// 0.0 (invisible) .. 1.0 (fully opaque).
    pub opacity: f32,
    /// Gaussian blur radius in pixels applied before drawing.
    pub blur: f32,
    pub enabled: bool,
}

impl Default for BackgroundImage {
    fn default() -> Self {
        Self {
            source: String::new(),
            fit: BackgroundImageFit::Cover,
            opacity: 0.35,
            blur: 0.0,
            enabled: false,
        }
    }
}

impl BackgroundImage {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            enabled: true,
            ..Self::default()
        }
    }

    /// Clamp the tunable values to sane ranges.
    pub fn normalize(&mut self) {
        self.opacity = self.opacity.clamp(0.0, 1.0);
        if self.blur < 0.0 {
            self.blur = 0.0;
        }
        if self.source.trim().is_empty() {
            self.enabled = false;
        }
    }

    pub fn is_usable(&self) -> bool {
        self.enabled && !self.source.trim().is_empty()
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct BackgroundImageState {
    pub image: Option<BackgroundImage>,
}

impl BackgroundImageState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn set(&mut self, image: Option<BackgroundImage>) {
        self.image = image.map(|mut i| {
            i.normalize();
            i
        });
    }

    pub fn clear(&mut self) {
        self.image = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tmp_path() -> PathBuf {
        std::env::temp_dir().join(format!("dislarp-bgimg-{}.json", std::process::id()))
    }

    #[test]
    fn default_disabled() {
        let img = BackgroundImage::default();
        assert!(!img.is_usable());
    }

    #[test]
    fn new_enables() {
        let img = BackgroundImage::new("/tmp/wall.png");
        assert!(img.is_usable());
        assert_eq!(img.opacity, 0.35);
    }

    #[test]
    fn normalize_clamps() {
        let mut img = BackgroundImage {
            source: "x".into(),
            fit: BackgroundImageFit::Tile,
            opacity: 2.0,
            blur: -5.0,
            enabled: true,
        };
        img.normalize();
        assert_eq!(img.opacity, 1.0);
        assert_eq!(img.blur, 0.0);
    }

    #[test]
    fn empty_source_disables() {
        let mut img = BackgroundImage {
            source: "   ".into(),
            fit: BackgroundImageFit::Cover,
            opacity: 0.5,
            blur: 0.0,
            enabled: true,
        };
        img.normalize();
        assert!(!img.is_usable());
    }

    fn write_tmp(name: &str, bytes: &[u8]) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("dislarp-bgimg-{}-{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn check_source_accepts_each_supported_image() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 0, 0];
        let webp = *b"RIFF\0\0\0\0WEBPVP8 ";
        let gif = *b"GIF89a\0\0";
        let bmp = *b"BM\0\0\0";
        for (name, bytes) in [
            ("a.png", &png[..]),
            ("a.jpg", &jpeg[..]),
            ("a.webp", &webp[..]),
            ("a.gif", &gif[..]),
            ("a.bmp", &bmp[..]),
        ] {
            let path = write_tmp(name, bytes);
            assert_eq!(
                check_source(path.to_str().unwrap()),
                Ok(()),
                "{name} is an image"
            );
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn check_source_refuses_what_the_window_cannot_draw() {
        assert!(check_source("").is_err());
        assert!(check_source("https://example.com/a.png").is_err());
        assert!(check_source("/no/such/background.png").is_err());
        assert!(check_source(std::env::temp_dir().to_str().unwrap()).is_err());
        let text = write_tmp("not-an-image.png", b"not an image");
        assert!(
            check_source(text.to_str().unwrap()).is_err(),
            "a text file isn't an image"
        );
        let _ = std::fs::remove_file(&text);
    }

    #[test]
    fn check_source_refuses_an_oversized_file() {
        let path =
            std::env::temp_dir().join(format!("dislarp-bgimg-{}-huge.png", std::process::id()));
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(MAX_BACKGROUND_BYTES + 1).unwrap();
        assert!(check_source(path.to_str().unwrap()).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn persists_and_loads() {
        let path = tmp_path();
        let _ = std::fs::remove_file(&path);
        {
            let mut s = BackgroundImageState::new();
            s.set(Some(BackgroundImage::new("/tmp/w.png")));
            s.save(&path).unwrap();
        }
        let s = BackgroundImageState::load(&path);
        assert!(s.image.is_some());
        assert_eq!(s.image.unwrap().source, "/tmp/w.png");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_missing_defaults() {
        let s = BackgroundImageState::load(std::path::Path::new("/tmp/nope-bgimg.json"));
        assert!(s.image.is_none());
    }

    #[test]
    fn clear_removes() {
        let mut s = BackgroundImageState::new();
        s.set(Some(BackgroundImage::new("x")));
        s.clear();
        assert!(s.image.is_none());
    }

    #[test]
    fn exclusive_keeps_only_one_source() {
        let mut image = Some(BackgroundImage::new("/tmp/a.png"));
        let mut video = Some(BackgroundVideo::new("/tmp/a.mp4"));
        assert!(exclusive(&mut image, &mut video));
        assert!(image.is_none(), "an enabled video clears the image");
        assert_eq!(video.unwrap().source, "/tmp/a.mp4");

        let mut image = Some(BackgroundImage::new("/tmp/a.png"));
        let mut video = Some(BackgroundVideo::new("/tmp/a.mp4"));
        video.as_mut().unwrap().enabled = false;
        assert!(exclusive(&mut image, &mut video));
        assert!(video.is_none(), "a disabled video is cleared for the image");
        assert_eq!(image.unwrap().source, "/tmp/a.png");

        let mut image = Some(BackgroundImage::new("/tmp/a.png"));
        let mut video = None;
        assert!(!exclusive(&mut image, &mut video), "one source unchanged");
        assert!(image.is_some());

        let mut image = None;
        let mut video = Some(BackgroundVideo::new("/tmp/a.mp4"));
        assert!(!exclusive(&mut image, &mut video));
        assert!(video.is_some());
    }

    #[test]
    fn background_type_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&BackgroundType::None).unwrap(),
            "\"none\""
        );
        assert_eq!(
            serde_json::to_string(&BackgroundType::Video).unwrap(),
            "\"video\""
        );
    }
}
