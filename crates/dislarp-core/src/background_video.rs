//! Chat background video (Phase 9).
//!
//! Stores the person's chosen background video and how it is played, persisted
//! in local storage only. The UI/playback layer reads this state; the core
//! owns the model and validation.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BackgroundVideoFit {
    #[default]
    Cover,
    Contain,
    Stretch,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackgroundVideo {
    /// Path or URL of the video to play behind the chat.
    pub source: String,
    pub fit: BackgroundVideoFit,
    /// 0.0 (silent) .. 1.0 (full volume).
    pub volume: f32,
    pub muted: bool,
    pub looping: bool,
    /// 0.0 (invisible) .. 1.0 (fully opaque).
    pub opacity: f32,
    pub enabled: bool,
}

impl Default for BackgroundVideo {
    fn default() -> Self {
        Self {
            source: String::new(),
            fit: BackgroundVideoFit::Cover,
            volume: 0.0,
            muted: true,
            looping: true,
            opacity: 0.4,
            enabled: false,
        }
    }
}

impl BackgroundVideo {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            enabled: true,
            ..Self::default()
        }
    }

    pub fn normalize(&mut self) {
        self.volume = self.volume.clamp(0.0, 1.0);
        self.opacity = self.opacity.clamp(0.0, 1.0);
        if self.source.trim().is_empty() {
            self.enabled = false;
        }
        if self.muted {
            // muted takes precedence; keep volume as configured for unmute.
        }
    }

    pub fn is_usable(&self) -> bool {
        self.enabled && !self.source.trim().is_empty()
    }

    pub fn effective_volume(&self) -> f32 {
        if self.muted { 0.0 } else { self.volume }
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct BackgroundVideoState {
    pub video: Option<BackgroundVideo>,
}

impl BackgroundVideoState {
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

    pub fn set(&mut self, video: Option<BackgroundVideo>) {
        self.video = video.map(|mut v| {
            v.normalize();
            v
        });
    }

    pub fn clear(&mut self) {
        self.video = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tmp_path() -> PathBuf {
        std::env::temp_dir().join(format!("dislarp-bgvid-{}.json", std::process::id()))
    }

    #[test]
    fn default_disabled() {
        let v = BackgroundVideo::default();
        assert!(!v.is_usable());
        assert!(v.muted);
        assert!(v.looping);
    }

    #[test]
    fn new_enables() {
        let v = BackgroundVideo::new("/tmp/bg.mp4");
        assert!(v.is_usable());
    }

    #[test]
    fn normalize_clamps() {
        let mut v = BackgroundVideo {
            source: "x".into(),
            fit: BackgroundVideoFit::Stretch,
            volume: 5.0,
            muted: false,
            looping: false,
            opacity: -1.0,
            enabled: true,
        };
        v.normalize();
        assert_eq!(v.volume, 1.0);
        assert_eq!(v.opacity, 0.0);
    }

    #[test]
    fn effective_volume_muted() {
        let v = BackgroundVideo {
            source: "x".into(),
            fit: BackgroundVideoFit::Cover,
            volume: 0.8,
            muted: true,
            looping: true,
            opacity: 0.4,
            enabled: true,
        };
        assert_eq!(v.effective_volume(), 0.0);
    }

    #[test]
    fn empty_source_disables() {
        let mut v = BackgroundVideo {
            source: "  ".into(),
            fit: BackgroundVideoFit::Cover,
            volume: 0.5,
            muted: false,
            looping: true,
            opacity: 0.4,
            enabled: true,
        };
        v.normalize();
        assert!(!v.is_usable());
    }

    #[test]
    fn persists_and_loads() {
        let path = tmp_path();
        let _ = std::fs::remove_file(&path);
        {
            let mut s = BackgroundVideoState::new();
            s.set(Some(BackgroundVideo::new("/tmp/bg.mp4")));
            s.save(&path).unwrap();
        }
        let s = BackgroundVideoState::load(&path);
        assert!(s.video.is_some());
        assert_eq!(s.video.unwrap().source, "/tmp/bg.mp4");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_missing_defaults() {
        let s = BackgroundVideoState::load(std::path::Path::new("/tmp/nope-bgvid.json"));
        assert!(s.video.is_none());
    }

    #[test]
    fn clear_removes() {
        let mut s = BackgroundVideoState::new();
        s.set(Some(BackgroundVideo::new("x")));
        s.clear();
        assert!(s.video.is_none());
    }
}
