//! Dislarp's application state and native network services, independent of the UI.
//! Matrix and Discord are the `matrix` and `discord` Cargo features.
// Matrix sync's encrypted-event futures exceed rustc's default trait depth.
#![recursion_limit = "256"]
// A build without networks only runs the preview and device checks.
#![cfg_attr(not(any(feature = "matrix", feature = "discord")), allow(dead_code))]

use anyhow::Context;
/// The Discord protocol, for clients that hand the application Discord's
/// state themselves, as the UI's tests do.
#[cfg(feature = "discord")]
pub use dislarp_discord;

/// Parity tests for the rebuilt plugins: fixture-driven, offline, and gated
/// to test builds so production crates stay untouched.
#[cfg(test)]
mod plugin_parity;

pub mod application;
mod audio_io;
pub use audio_io::{set_windows_effects, silence_audio};
pub mod backend;
pub mod background_image;
pub mod background_video;
pub mod better_animations;
pub mod blocks;
pub mod call_details;
#[cfg(feature = "matrix")]
pub mod calls;
pub mod camera;
pub mod chat;
pub mod chat_names;
pub mod cli;
#[cfg(feature = "discord")]
pub mod clip;
pub mod clock;
#[cfg(feature = "discord")]
mod declick;
#[cfg(feature = "discord")]
pub mod decode;
#[cfg(feature = "discord")]
mod dereverb;
pub mod direct_file_download;
pub mod discord;
#[cfg(feature = "discord")]
pub mod discord_audio;
#[cfg(feature = "discord")]
pub mod discord_link;
#[cfg(feature = "discord")]
pub mod discord_text;
#[cfg(feature = "discord")]
mod discord_video;
#[cfg(feature = "discord")]
mod discord_voice;
pub mod dominant_colour;
pub mod emoji;
#[cfg(feature = "discord")]
pub mod encode;
#[cfg(feature = "matrix")]
pub mod experiment;
pub mod extra_images;
pub mod frames;
pub mod gif_provider;
pub mod keybinds;
pub mod layout_file;
pub mod leveling;
pub mod links;
pub mod logging;
#[cfg(feature = "discord")]
mod lottie;
#[cfg(feature = "matrix")]
mod matrix_chat;
#[cfg(feature = "matrix")]
mod matrix_media;
#[cfg(feature = "matrix")]
mod matrix_video;
#[cfg(feature = "matrix")]
mod matrix_voice;
pub mod mention;
pub mod message_logger;
pub mod meter;
pub mod network;
pub mod new_tags;
pub mod noise;
pub mod ogg_mux;
pub mod organization;
pub mod picture;
#[cfg(feature = "discord")]
pub mod playback;
pub mod plugins;
pub mod push_to_talk;
pub mod read_all_notifications;
#[cfg(feature = "discord")]
pub mod ring;
pub mod runtime;
pub mod search_words;
pub mod send_stickers_as_links;
#[cfg(feature = "matrix")]
pub mod session;
#[cfg(feature = "discord")]
pub mod soundboard;
pub mod sounds;
pub mod spoiler;
pub mod staff_tag;
#[cfg(feature = "discord")]
pub mod stream_audio;
#[cfg(feature = "discord")]
pub mod stream_worker;
pub mod theme;
pub mod themes;
pub mod translator;
#[cfg(feature = "discord")]
pub mod video;
#[cfg(feature = "discord")]
pub mod video_player;
pub mod voice;
#[cfg(feature = "matrix")]
pub mod voice_demo;
#[cfg(feature = "discord")]
mod voice_message;
pub mod voice_messages;
pub mod voice_modules;
pub mod voice_roster;
pub mod volume;
pub mod zoom;

/// Install the TLS provider before starting Matrix or calling services.
pub fn init_tls() -> anyhow::Result<()> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow::anyhow!("could not initialize the TLS provider"))
}

/// Where Dislarp keeps its sessions and local settings unless given --data-dir.
pub fn default_directory() -> anyhow::Result<std::path::PathBuf> {
    let new = directories::ProjectDirs::from("io.github", "sherlock00717", "Dislarp")
        .map(|dirs| dirs.data_local_dir().to_owned())
        .context("could not find an application data directory; pass --data-dir")?;
    if let Some(old) = directories::ProjectDirs::from("io.github", "dislarp", "Dislarp")
        .map(|dirs| dirs.data_local_dir().to_owned())
        && let Err(error) = migrate_legacy_data_dir(&old, &new)
    {
        tracing::warn!("could not migrate legacy Dislarp data: {error}");
    }
    Ok(new)
}

/// Copies a legacy data directory into the new one once, without overwriting
/// any existing Dislarp data. Returns `Ok(true)` when a migration happened.
///
/// The copy is staged beside the new directory and renamed into place only
/// once it is complete, so a failure part-way (a file it may not read, a full
/// disk) leaves no half-migrated directory that would make the next start
/// skip the rest.
pub fn migrate_legacy_data_dir(
    old: &std::path::Path,
    new: &std::path::Path,
) -> anyhow::Result<bool> {
    if new.exists() {
        return Ok(false);
    }
    if !old.exists() {
        return Ok(false);
    }
    let name = new
        .file_name()
        .context("the new data directory has no name")?;
    let staging = new.with_file_name(format!(".{}-migrating", name.to_string_lossy()));
    // A staging directory left by a failed run is replaced, never merged.
    match std::fs::remove_dir_all(&staging) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("could not create {}", parent.display()))?;
    }
    copy_dir_recursive(old, &staging)?;
    std::fs::write(staging.join(".dislarp-migrated"), b"")
        .with_context(|| format!("could not write to {}", staging.display()))?;
    if let Err(error) = std::fs::rename(&staging, new) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error).with_context(|| format!("could not move {}", staging.display()));
    }
    Ok(true)
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dst).with_context(|| format!("could not create {}", dst.display()))?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dest = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dest)?;
        } else if ty.is_file() && !dest.exists() {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// The person's Pictures folder, as the desktop names it: the XDG user
/// directory on Linux, and the known folder on Windows and macOS, which
/// follows a Pictures folder moved to OneDrive.
pub fn pictures_directory() -> Option<std::path::PathBuf> {
    directories::UserDirs::new()?
        .picture_dir()
        .map(std::path::Path::to_path_buf)
}

/// Keeps the cookies Discord sets, and the account as last seen, in `root`
/// across restarts. A missing `root` is made readable only by its owner
/// first, as the Matrix session store asks of it; the caches' folders
/// would otherwise make it with the default permissions.
#[cfg(feature = "discord")]
pub fn keep_discord_files(root: &std::path::Path) {
    let mut folder = std::fs::DirBuilder::new();
    folder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    if let Err(error) = folder.create(root) {
        tracing::warn!(%error, "could not create the data folder");
    }
    dislarp_discord::cookies::keep_in(root.join("discord-cookies.json"));
    dislarp_discord::cache::keep_in(root.join("discord-account.json"));
}

/// Check linked native services without a session, network request or audio device.
pub async fn check_build() {
    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    #[cfg(feature = "matrix")]
    {
        calls::check_native_build();
        let _ = matrix_sdk::Client::builder();
    }
    #[cfg(feature = "discord")]
    {
        let _ = dislarp_discord::voice::live_microphone();
        check_opus();
    }
}

/// Encodes a tone with Opus and decodes it again. Discord calls' Opus is the
/// libopus inside libwebrtc's archive, called directly, so this checks it
/// links and works on each platform.
#[cfg(feature = "discord")]
fn check_opus() {
    const RATE: u32 = 48_000;
    const FRAME: usize = RATE as usize / 50;
    let tone: Vec<f32> = (0..FRAME)
        .flat_map(|at| {
            let sample = 0.5 * (at as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin();
            [sample, sample]
        })
        .collect();
    let mut encoder =
        dislarp_discord::opus::Encoder::new(2, dislarp_discord::opus::Application::Audio, 128_000)
            .expect("an Opus encoder");
    let mut decoder = dislarp_discord::opus::Decoder::new(2).expect("an Opus decoder");
    let mut packet = [0u8; 4000];
    let mut decoded = vec![0i16; FRAME * 2];
    // The first frames are mostly the encoder's lookahead.
    for _ in 0..5 {
        let size = encoder
            .encode_float(&tone, &mut packet)
            .expect("Opus encodes");
        let frames = decoder
            .decode(&packet[..size], &mut decoded, false)
            .expect("Opus decodes");
        assert_eq!(frames, FRAME, "Opus decoded the wrong length");
    }
    let peak = decoded.iter().fold(0f32, |peak, &sample| {
        peak.max(f32::from(sample).abs() / 32_768.0)
    });
    assert!(peak > 0.3, "Opus lost the tone: its peak is {peak}");
}

/// Cargo runs library tests from the crate directory; retain workspace-local fixtures.
#[cfg(all(test, feature = "matrix"))]
fn test_data_directory() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(".local")
}

#[cfg(test)]
mod data_dir_tests {
    use super::*;

    /// A temp folder for the legacy data, and a fresh path for the new one.
    fn paths() -> (tempfile::TempDir, tempfile::TempDir, std::path::PathBuf) {
        let old = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let new = parent.path().join("new");
        (old, parent, new)
    }

    #[test]
    fn a_legacy_data_dir_is_moved_once() {
        let (old, _parent, new) = paths();
        std::fs::write(old.path().join("settings.json"), "{}").unwrap();
        assert!(migrate_legacy_data_dir(old.path(), &new).unwrap());
        assert!(new.join("settings.json").exists());
        assert!(new.join(".dislarp-migrated").exists());
        // A second call does nothing: the new data stays.
        assert!(!migrate_legacy_data_dir(old.path(), &new).unwrap());
    }

    #[test]
    fn a_failure_leaves_no_half_migrated_directory() {
        let (old, _parent, new) = paths();
        std::fs::write(old.path().join("settings.json"), "{}").unwrap();
        // Something at the staging path that the copy can't replace.
        let staging = new.with_file_name(".new-migrating");
        std::fs::write(&staging, "in the way").unwrap();
        assert!(migrate_legacy_data_dir(old.path(), &new).is_err());
        assert!(!new.exists(), "the new directory isn't half-made");
        assert!(staging.exists(), "and nothing was moved over the blocker");
        // Once it's out of the way, the next start migrates everything.
        std::fs::remove_file(&staging).unwrap();
        assert!(migrate_legacy_data_dir(old.path(), &new).unwrap());
        assert!(new.join("settings.json").exists());
        assert!(!staging.exists(), "the staging copy is renamed, not left");
    }

    #[test]
    fn a_staging_copy_left_by_an_earlier_failure_is_replaced() {
        let (old, _parent, new) = paths();
        std::fs::write(old.path().join("settings.json"), "{}").unwrap();
        let staging = new.with_file_name(".new-migrating");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("junk"), "from a failure").unwrap();
        assert!(migrate_legacy_data_dir(old.path(), &new).unwrap());
        assert!(new.join("settings.json").exists());
        assert!(!new.join("junk").exists(), "the stale copy wasn't merged");
        assert!(!staging.exists());
    }

    #[test]
    fn an_existing_new_data_is_not_overwritten() {
        let (old, _parent, new) = paths();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("settings.json"), "mine").unwrap();
        assert!(!migrate_legacy_data_dir(old.path(), &new).unwrap());
        assert_eq!(
            std::fs::read_to_string(new.join("settings.json")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn a_missing_legacy_dir_moves_nothing() {
        let (_old, _parent, new) = paths();
        assert!(
            !migrate_legacy_data_dir(std::path::Path::new("/nonexistent-legacy"), &new).unwrap()
        );
        assert!(!new.exists());
    }
}
