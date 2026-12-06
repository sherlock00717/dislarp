//! Chat background image (Phase 6).
//!
//! Stores the person's chosen background image and how it is drawn, persisted
//! in local storage only. The UI reads this state to paint the chat stage;
//! the core owns the model and validation.

use serde::{Deserialize, Serialize};
use std::path::Path;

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
}
