//! Embed More Images: local-only previews for attachments Discord shows as
//! plain files, by their extension.
//!
//! The original plugin (Knew, v1.14) watches Discord's non-visual attachment
//! cards for links ending (after any query or fragment) in one of thirteen
//! image extensions, independent of the content type Discord gave the file,
//! and embeds them locally. It also shows an uppercase format badge, on by
//! default (`enableFormatExtension`).
//!
//! Dislarp classifies such attachments in `dislarp-discord`'s message parser
//! while this plugin is enabled, so the ordinary picture pipeline previews
//! them; BMP, ICO and CUR still decode only while the plugin is on, while
//! JPEG/PNG/GIF/WebP/APNG stay on always. AVIF is recognised for the badge
//! and classification and decodes through Dislarp's bundled FFmpeg/dav1d
//! path when the `discord` feature is present; without that feature its
//! preview falls back to the file card.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

/// The thirteen extensions the original matches, without their dots.
pub const EXTENSIONS: [&str; 13] = [
    "webp", "apng", "png", "jpe", "jfif", "jif", "jfi", "avif", "bmp", "dib", "rle", "ico", "cur",
];

/// The plugin's settings, with upstream's default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "Enable format extension indicator": show the uppercase extension badge.
    #[serde(alias = "enableFormatExtension")]
    pub enable_format_extension: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enable_format_extension: true,
        }
    }
}

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Serialises tests that turn the plugin on and off.
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub(crate) fn test_guard() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(not(test))]
static HELD: Mutex<Option<Settings>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    static HELD: Mutex<Option<Settings>> = const { Mutex::new(None) };
}

fn held<T>(with: impl FnOnce(&mut Settings) -> T) -> T {
    let run = |cell: &Mutex<Option<Settings>>| {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(guard.get_or_insert_with(Settings::default))
    };
    #[cfg(not(test))]
    return run(&HELD);
    #[cfg(test)]
    return HELD.with(run);
}

/// Sets whether the plugin is on. Also tells the Discord message parser, so
/// file-only attachments with the extra extensions are classified as pictures
/// while it is on.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    #[cfg(feature = "discord")]
    dislarp_discord::message::set_extra_image_previews(on);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set(settings: Settings) {
    held(|held| *held = settings);
}

pub fn settings() -> Settings {
    held(|held| held.clone())
}

pub fn update(change: impl FnOnce(&mut Settings)) {
    held(|held| change(held));
}

pub fn enable_format_extension() -> bool {
    settings().enable_format_extension
}

pub fn set_enable_format_extension(on: bool) {
    update(|settings| settings.enable_format_extension = on);
}

/// The lower-case extension of `name` (a file name or URL) when it is one of
/// the thirteen the original matches. Query strings and fragments are
/// stripped first, and matching is case-insensitive.
pub fn preview_extension(name: &str) -> Option<&'static str> {
    let path = name.split(['?', '#']).next().unwrap_or(name);
    let file = path.rsplit('/').next().unwrap_or(path);
    let (_, extension) = file.rsplit_once('.')?;
    let extension = extension.to_ascii_lowercase();
    EXTENSIONS
        .iter()
        .copied()
        .find(|&candidate| candidate == extension)
}

/// Whether `name` has one of the plugin's image extensions.
pub fn is_extra_image(name: &str) -> bool {
    preview_extension(name).is_some()
}

/// The uppercase format label for `name`, when the plugin is on and the
/// format indicator setting is enabled; `None` otherwise.
pub fn format_badge(name: &str) -> Option<String> {
    if !enabled() || !enable_format_extension() {
        return None;
    }
    preview_extension(name).map(str::to_ascii_uppercase)
}

/// Whether a format can be decoded in this build, by extension (without its
/// dot). It carries PNG/APNG, JPEG and its aliases, GIF, WebP, BMP's DIB/RLE
/// variants, ICO/CUR, and AVIF through the bundled FFmpeg/dav1d path when the
/// `discord` feature is compiled in. SVG, TIFF, HEIF and anything unknown
/// have no decoder, so their preview falls over to the ordinary file card.
pub fn decodable_extension(extension: &str) -> bool {
    let extension = extension.trim_start_matches('.').to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "png"
            | "apng"
            | "jpg"
            | "jpeg"
            | "jpe"
            | "jfif"
            | "jif"
            | "jfi"
            | "gif"
            | "webp"
            | "bmp"
            | "dib"
            | "rle"
            | "ico"
            | "cur"
    ) || (extension == "avif" && cfg!(feature = "discord"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_upstream_extensions_case_insensitively() {
        for extension in EXTENSIONS {
            assert_eq!(
                preview_extension(&format!("file.{extension}")),
                Some(extension)
            );
            let upper = extension.to_ascii_uppercase();
            assert_eq!(preview_extension(&format!("FILE.{upper}")), Some(extension));
        }
        for extension in [
            "webp", "apng", "png", "jpe", "jfif", "jif", "jfi", "avif", "bmp", "dib", "rle", "ico",
            "cur",
        ] {
            assert_eq!(
                preview_extension(&format!("/a/b/c.{extension}")),
                Some(extension)
            );
        }
    }

    #[test]
    fn strips_queries_and_fragments_before_matching() {
        assert_eq!(
            preview_extension("https://cdn.discordapp.com/attachments/1/2/photo.BMP?ex=abc&is=1"),
            Some("bmp")
        );
        assert_eq!(
            preview_extension("https://cdn.discordapp.com/attachments/1/2/icon.ico#top"),
            Some("ico")
        );
        assert_eq!(preview_extension("scan.JFIF?download=1#page"), Some("jfif"));
    }

    #[test]
    fn rejects_other_and_missing_extensions() {
        for name in [
            "photo.jpg",
            "photo.jpeg",
            "anim.gif",
            "vector.svg",
            "notes.txt",
            "no-extension",
            "trailing.",
            "dir.bmp/file",
            "file.bmp/",
            "https://example.test/image.png?format=bmp",
        ] {
            if name.contains("?") {
                // Query parameters are ignored, so the path's extension wins.
                assert_eq!(preview_extension(name), Some("png"), "{name}");
            } else {
                assert_eq!(preview_extension(name), None, "{name}");
            }
        }
    }

    #[test]
    fn badge_follows_enabled_and_setting() {
        let _guard = super::test_guard();
        set_enabled(false);
        assert_eq!(format_badge("photo.avif"), None);
        set_enabled(true);
        assert!(enable_format_extension());
        assert_eq!(format_badge("photo.avif").as_deref(), Some("AVIF"));
        assert_eq!(format_badge("icon.cur").as_deref(), Some("CUR"));
        assert_eq!(format_badge("photo.jpg"), None);
        set_enable_format_extension(false);
        assert_eq!(format_badge("photo.avif"), None);
        set_enable_format_extension(true);
        set_enabled(false);
        // The saved default remains true; the original's load-time bug that
        // forced an explicit false back on is not repeated.
        assert!(Settings::default().enable_format_extension);
    }

    #[test]
    fn decodable_extensions_are_only_the_bundled_formats() {
        let avif = cfg!(feature = "discord");
        for extension in EXTENSIONS {
            let expected = extension != "avif" || avif;
            assert_eq!(decodable_extension(extension), expected, "{extension}");
            assert_eq!(
                decodable_extension(&extension.to_ascii_uppercase()),
                expected,
                "{extension}"
            );
            assert_eq!(
                decodable_extension(&format!(".{extension}")),
                expected,
                "{extension}"
            );
        }
        for extension in ["svg", "tiff", "heic", "exe", "", "png?"] {
            assert!(!decodable_extension(extension), "{extension}");
        }
        assert!(decodable_extension("jpg"));
        assert!(decodable_extension("jpeg"));
        assert!(decodable_extension("gif"));
    }

    /// The original's `href.split(/[?#]/)[0]` plus `endsWith(".ext")` / the
    /// uppercased extension, over the same thirteen entries.
    fn upstream_matches(href: &str) -> Option<&'static str> {
        let bare = href.split(['?', '#']).next().unwrap_or(href);
        EXTENSIONS.iter().copied().find(|extension| {
            bare.ends_with(&format!(".{extension}"))
                || bare.ends_with(&format!(".{}", extension.to_ascii_uppercase()))
        })
    }

    #[test]
    fn url_matching_agrees_with_upstream_suffix_rules() {
        for href in [
            "https://cdn.discordapp.com/attachments/1/2/photo.bmp",
            "https://cdn.discordapp.com/attachments/1/2/photo.BMP?ex=abc&is=1",
            "https://cdn.discordapp.com/attachments/1/2/icon.ico#top",
            "https://cdn.discordapp.com/attachments/1/2/scan.JFIF?download=1#page",
            "https://cdn.discordapp.com/attachments/1/2/.cur",
            "https://cdn.discordapp.com/attachments/1/2/file.tar.DIB",
            "https://cdn.discordapp.com/attachments/1/2/file.png?format=bmp",
            "https://example.test/image.rle/",
            "https://example.test/dir.bmp/file",
            "https://example.test/photo.jpg",
            "https://example.test/photo.jpeg",
            "https://example.test/photo.svg",
            "https://example.test/no-extension",
            "file.bmp",
            "file.bmp.",
            "file.bmp?",
            "file.bmp#",
        ] {
            assert_eq!(preview_extension(href), upstream_matches(href), "{href}");
        }
        // Mixed case is a deliberate improvement over upstream's lower/upper
        // pair; the format compared is the same.
        for href in [
            "https://cdn.discordapp.com/attachments/1/2/photo.Bmp",
            "photo.JfIf?x=1",
        ] {
            assert!(preview_extension(href).is_some(), "{href}");
        }
    }

    #[test]
    fn settings_match_upstream_key_and_default() {
        let empty: Settings = serde_json::from_str("{}").unwrap();
        assert!(empty.enable_format_extension);
        let upstream: Settings =
            serde_json::from_str(r#"{"enableFormatExtension":false}"#).unwrap();
        assert!(!upstream.enable_format_extension);
        let saved = serde_json::to_string(&upstream).unwrap();
        assert_eq!(saved, r#"{"enable_format_extension":false}"#);
        assert_eq!(serde_json::from_str::<Settings>(&saved).unwrap(), upstream);
        // An explicit false survives a reload, unlike the original's
        // `load(...) || true` bug.
        assert!(
            !serde_json::from_str::<Settings>(&saved)
                .unwrap()
                .enable_format_extension
        );
    }

    #[cfg(feature = "discord")]
    #[test]
    fn discord_parser_keeps_the_same_extension_table() {
        assert_eq!(
            EXTENSIONS,
            dislarp_discord::message::PREVIEW_EXTENSIONS,
            "extra_images::EXTENSIONS and dislarp-discord's copy must stay equal"
        );
        for href in [
            "photo.bmp",
            "photo.BMP?ex=1",
            "icon.ico#top",
            "scan.JFIF?download=1#page",
            "https://cdn.discordapp.com/attachments/1/2/pic.AVIF?ex=1&is=2#frag",
            "dir.bmp/file",
            "file.bmp/",
            "photo.jpg",
            "file.png?format=bmp",
        ] {
            assert_eq!(
                preview_extension(href),
                dislarp_discord::message::preview_extension(href),
                "{href}"
            );
        }
    }

    #[test]
    fn settings_accessors_round_trip() {
        assert!(enable_format_extension());
        set_enable_format_extension(false);
        assert!(!enable_format_extension());
        set_enable_format_extension(true);
        set(Settings {
            enable_format_extension: false,
        });
        assert!(!settings().enable_format_extension);
        set(Settings::default());
        assert!(decodable_extension("png"));
        assert_eq!(decodable_extension("AVIF"), cfg!(feature = "discord"));
    }

    #[test]
    fn direct_avif_is_recognised_for_badge_and_decodes_with_discord() {
        let _guard = super::test_guard();
        // Direct AVIF URLs with query/fragment still classify and badge.
        assert_eq!(
            preview_extension("https://cdn.discordapp.com/attachments/1/2/pic.AVIF?ex=1&is=2#frag"),
            Some("avif")
        );
        assert_eq!(decodable_extension("avif"), cfg!(feature = "discord"));
        assert_eq!(decodable_extension("AvIf"), cfg!(feature = "discord"));
        for extension in EXTENSIONS
            .into_iter()
            .filter(|ext| *ext != "avif" || cfg!(feature = "discord"))
        {
            assert!(decodable_extension(extension), "{extension}");
        }
        set_enabled(true);
        set_enable_format_extension(true);
        assert_eq!(
            format_badge("https://cdn.example/pic.avif?x=1").as_deref(),
            Some("AVIF")
        );
        set_enable_format_extension(false);
        assert_eq!(format_badge("https://cdn.example/pic.avif?x=1"), None);
        set_enable_format_extension(true);
        set_enabled(false);
    }

    #[cfg(feature = "discord")]
    #[test]
    fn still_avif_preview_decodes_through_the_bundled_decoder() {
        let _guard = super::test_guard();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/fixtures/still.avif");
        let data = std::fs::read(path).expect("still AVIF fixture");
        set_enabled(true);
        let picture = crate::chat::decode_picture(&data, 360, 270).expect("still AVIF decodes");
        set_enabled(false);
        assert_eq!((picture.width, picture.height), (8, 6));
        assert!(picture.animation.is_none(), "a still AVIF is not animated");
        assert!(
            picture
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );
        let [red, green, blue, _] = picture.rgba[..4] else {
            unreachable!()
        };
        assert!((40..=70).contains(&red), "red {red}");
        assert!((80..=125).contains(&green), "green {green}");
        assert!((130..=180).contains(&blue), "blue {blue}");
    }
}
