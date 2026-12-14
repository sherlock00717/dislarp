//! Direct File Download-style rules for the Send Stickers As Links plugin.
//!
//! Upstream's SendStickersAsLinks plugin lets a sticker that Discord won't
//! let this account send as a sticker (a custom sticker the account can't
//! send where it is looking) go as a link to its media instead: the link
//! goes into the chat box, or is sent directly when that setting is on.
//! Animated stickers only go as links when "send animated stickers" is
//! on, and links go in a channel without embed permission only when
//! "ignore embed permissions" is on.

use crate::chat::Sticker;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The plugin's settings, as the upstream plugin stores them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Send the sticker link in a message directly instead of putting it in
    /// the chat box.
    pub send_directly: bool,
    /// Send sticker links regardless of embed permissions, meaning links
    /// will not turn into images.
    pub ignore_embed_permissions: bool,
    /// Send animated stickers: they only send their first picture.
    pub should_send_animated_stickers: bool,
    /// Highlight animated stickers in the picker.
    pub should_highlight_animated: bool,
    /// The size of the sticker in pixels for the link.
    pub sticker_size: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            send_directly: false,
            ignore_embed_permissions: false,
            should_send_animated_stickers: false,
            should_highlight_animated: true,
            sticker_size: 160,
        }
    }
}

/// Whether the Send Stickers As Links plugin is enabled right now.
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Set whether the Send Stickers As Links plugin is enabled.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// Whether the Send Stickers As Links plugin is enabled.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[cfg(not(test))]
static HELD: Mutex<Option<Settings>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    // Each test keeps its own, out of the way of the tests beside it.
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

/// Sets the plugin's settings.
pub fn set(settings: Settings) {
    held(|held| *held = settings);
}

/// The plugin's settings, or the defaults when none are set.
pub fn settings() -> Settings {
    held(|held| held.clone())
}

/// Whether a sticker is animated: anything but a PNG. Discord's
/// `format_type`: 1 PNG, 2 APNG, 3 Lottie, 4 GIF.
pub fn is_animated(sticker: &Sticker) -> bool {
    sticker.format != 1
}

/// Whether a sticker is a Lottie animation.
pub fn is_lottie(sticker: &Sticker) -> bool {
    sticker.format == 3
}

/// Whether a sticker is highlighted in the picker: animated but not a
/// Lottie.
pub fn is_highlight_candidate(sticker: &Sticker) -> bool {
    is_animated(sticker) && !is_lottie(sticker)
}

/// The link to a sticker's media, at `size`.
pub fn sticker_link_url(sticker: &Sticker, size: u32) -> String {
    format!(
        "https://media.discordapp.net/stickers/{}.webp?size={}&quality=lossless",
        sticker.id, size
    )
}

/// What should happen when a sticker this account may not send as a
/// sticker goes to be sent anyway.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendLinkDecision {
    /// Send the sticker's link, as the message `url`.
    SendAsLink(String),
    /// The sticker is animated but animated stickers are switched off.
    SkipAnimated,
    /// The channel has no embed permission to let a link turn into an
    /// image, and links are not being sent regardless of it.
    SkipEmbedPerms,
}

/// Whether a sticker this account may not send as a sticker is sent as a
/// link instead, and if so, the link to send.
pub fn should_send_as_link(
    sticker: &Sticker,
    settings: &Settings,
    channel_has_embed_links: bool,
) -> SendLinkDecision {
    if is_animated(sticker) && !settings.should_send_animated_stickers {
        return SendLinkDecision::SkipAnimated;
    }
    if !channel_has_embed_links && !settings.ignore_embed_permissions {
        return SendLinkDecision::SkipEmbedPerms;
    }
    SendLinkDecision::SendAsLink(sticker_link_url(sticker, settings.sticker_size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sticker(id: &str, format: u64) -> Sticker {
        Sticker {
            id: id.into(),
            name: format!("sticker {id}"),
            format,
            picture: String::new(),
            usable: true,
            tags: String::new(),
        }
    }

    #[test]
    fn png_is_not_animated() {
        assert!(!is_animated(&sticker("1", 1)));
    }

    #[test]
    fn apng_gif_and_lottie_are_animated() {
        assert!(is_animated(&sticker("1", 2)));
        assert!(is_animated(&sticker("1", 4)));
        assert!(is_animated(&sticker("1", 3)));
    }

    #[test]
    fn only_format_3_is_lottie() {
        assert!(is_lottie(&sticker("1", 3)));
        assert!(!is_lottie(&sticker("1", 1)));
        assert!(!is_lottie(&sticker("1", 2)));
        assert!(!is_lottie(&sticker("1", 4)));
    }

    #[test]
    fn only_apng_and_gif_are_highlight_candidates() {
        assert!(is_highlight_candidate(&sticker("1", 2)));
        assert!(is_highlight_candidate(&sticker("1", 4)));
        assert!(!is_highlight_candidate(&sticker("1", 1)));
        assert!(!is_highlight_candidate(&sticker("1", 3)));
    }

    #[test]
    fn link_url_names_the_sticker_and_size() {
        let url = sticker_link_url(&sticker("777", 1), 160);
        assert_eq!(
            url,
            "https://media.discordapp.net/stickers/777.webp?size=160&quality=lossless"
        );
    }

    #[test]
    fn animated_stickers_are_skipped_unless_sent() {
        let sticker = sticker("1", 2);
        assert_eq!(
            should_send_as_link(&sticker, &Settings::default(), true),
            SendLinkDecision::SkipAnimated
        );
        let settings = Settings {
            should_send_animated_stickers: true,
            ..Settings::default()
        };
        assert_eq!(
            should_send_as_link(&sticker, &settings, true),
            SendLinkDecision::SendAsLink(sticker_link_url(&sticker, 160))
        );
    }

    #[test]
    fn links_need_embed_permission_unless_ignored() {
        let sticker = sticker("1", 1);
        assert_eq!(
            should_send_as_link(&sticker, &Settings::default(), false),
            SendLinkDecision::SkipEmbedPerms
        );
        let settings = Settings {
            ignore_embed_permissions: true,
            ..Settings::default()
        };
        assert_eq!(
            should_send_as_link(&sticker, &settings, false),
            SendLinkDecision::SendAsLink(sticker_link_url(&sticker, 160))
        );
        assert_eq!(
            should_send_as_link(&sticker, &Settings::default(), true),
            SendLinkDecision::SendAsLink(sticker_link_url(&sticker, 160))
        );
    }

    #[test]
    fn settings_default_matches_upstream() {
        let settings = Settings::default();
        assert!(!settings.send_directly);
        assert!(!settings.ignore_embed_permissions);
        assert!(!settings.should_send_animated_stickers);
        assert!(settings.should_highlight_animated);
        assert_eq!(settings.sticker_size, 160);
    }

    #[test]
    fn enabled_follows_the_setter() {
        set_enabled(true);
        assert!(enabled());
        set_enabled(false);
        assert!(!enabled());
    }

    #[test]
    fn settings_round_trip() {
        let value = Settings {
            send_directly: true,
            should_highlight_animated: false,
            sticker_size: 128,
            ..Settings::default()
        };
        set(value.clone());
        assert_eq!(settings(), value);
    }
}
