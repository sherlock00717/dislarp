//! Direct File Download-style rules for the Send Stickers As Links plugin.
//!
//! Upstream's SendStickersAsLinks 2.3.6 plugin lets a sticker that Discord
//! won't let this account send as a sticker (a custom sticker the account
//! can't send where it is looking) go as a link to its media instead: the
//! link goes into the chat box, or is sent directly when that setting is on.
//! Animated stickers only go as links when "send animated stickers" is on,
//! and links go in a channel without embed permission only when "ignore
//! embed permissions" is on.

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

/// The slider's markers, as upstream's `StickerSize` component has them.
pub const SIZE_MARKERS: [u32; 4] = [80, 100, 128, 160];

/// The fallback size when a value is outside the markers, as upstream's
/// `sizes.find((s) => e <= s) ?? sizes[sizes.length - 1]`.
pub const DEFAULT_STICKER_SIZE: u32 = 160;

/// Snaps `size` up to the next marker, as upstream's slider does
/// (`sizes.find(s => value <= s) ?? 160`).
pub fn snap_sticker_size(size: u32) -> u32 {
    SIZE_MARKERS
        .iter()
        .copied()
        .find(|marker| size <= *marker)
        .unwrap_or(DEFAULT_STICKER_SIZE)
}

/// The info toast upstream shows when an animated sticker is blocked.
pub const SKIP_ANIMATED_MESSAGE: &str = "You have disabled animated stickers in settings.";
/// The info toast upstream shows when embed permission blocks a link.
pub const SKIP_EMBED_MESSAGE: &str = "Missing Embed Permissions";
/// The error toast upstream shows when a direct send fails and the link is
/// put back in the composer.
pub const DIRECT_FAILED_MESSAGE: &str = "Could not send directly.";

/// Discord's `USE_EXTERNAL_EMOJIS` bit, which upstream treats as granted
/// while the plugin is enabled.
pub const USE_EXTERNAL_EMOJIS: u64 = 1 << 18;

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

/// Whether a sticker has one of the formats `sticker_at` knows (PNG, APNG,
/// Lottie or GIF).
pub fn has_known_format(sticker: &Sticker) -> bool {
    matches!(sticker.format, 1..=4)
}

/// Discord's sticker asset URL for `sticker` at `size`, as upstream's
/// `getStickerAssetUrl(sticker, { size })` returns it. None when the sticker
/// has no known format, so the caller uses the `.webp` fallback.
pub fn sticker_asset_url(sticker: &Sticker, size: u32) -> Option<String> {
    if !has_known_format(sticker) {
        return None;
    }
    #[cfg(feature = "discord")]
    {
        Some(dislarp_discord::ready::sticker_at(
            &sticker.id,
            sticker.format,
            size,
        ))
    }
    #[cfg(not(feature = "discord"))]
    {
        let extension = match sticker.format {
            3 => "json",
            4 => "gif",
            _ => "png",
        };
        Some(format!(
            "https://cdn.discordapp.com/stickers/{}.{extension}?size={size}",
            sticker.id
        ))
    }
}

/// The link to a sticker's media, at `size`. Prefers Discord's
/// format-aware asset URL (as upstream's `getStickerAssetUrl` does), and
/// falls back to upstream's hardcoded `.webp?size=&quality=lossless` only
/// when the sticker has no format Dislarp knows.
pub fn sticker_link_url(sticker: &Sticker, size: u32) -> String {
    let size = snap_sticker_size(size);
    if let Some(url) = sticker_asset_url(sticker, size) {
        return url;
    }
    format!(
        "https://media.discordapp.net/stickers/{}.webp?size={size}&quality=lossless",
        sticker.id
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

impl SendLinkDecision {
    /// The toast upstream shows for a skipped link, if it skips one.
    pub fn message(&self) -> Option<&'static str> {
        match self {
            Self::SendAsLink(_) => None,
            Self::SkipAnimated => Some(SKIP_ANIMATED_MESSAGE),
            Self::SkipEmbedPerms => Some(SKIP_EMBED_MESSAGE),
        }
    }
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

/// What clicking/sending a sticker should do, with both the sendability
/// gate and the plugin's rules in one place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendPlan {
    /// It is sendable (or the plugin is off): send it as a normal sticker.
    SendSticker,
    /// It is not sendable and the plugin converts it: send this link,
    /// directly as a message when `direct` is true, else into the composer.
    SendLink { url: String, direct: bool },
    /// Animated stickers are disabled.
    SkipAnimated,
    /// The channel lacks Embed Links and the bypass is off.
    SkipEmbedPerms,
}

impl SendPlan {
    /// The toast shown for a skipped conversion.
    pub fn message(&self) -> Option<&'static str> {
        match self {
            Self::SkipAnimated => Some(SKIP_ANIMATED_MESSAGE),
            Self::SkipEmbedPerms => Some(SKIP_EMBED_MESSAGE),
            _ => None,
        }
    }
}

/// What sending `sticker` should do: only a sticker whose sendability is not
/// SENDABLE is converted, and only while the plugin is enabled. A sendable
/// sticker always goes through unchanged ("If sticker can be sent as normal
/// sticker, it will be").
pub fn plan_send(
    sticker: &Sticker,
    settings: &Settings,
    sendable: bool,
    channel_has_embed_links: bool,
    plugin_enabled: bool,
) -> SendPlan {
    if sendable || !plugin_enabled {
        return SendPlan::SendSticker;
    }
    match should_send_as_link(sticker, settings, channel_has_embed_links) {
        SendLinkDecision::SendAsLink(url) => SendPlan::SendLink {
            url,
            direct: settings.send_directly,
        },
        SendLinkDecision::SkipAnimated => SendPlan::SkipAnimated,
        SendLinkDecision::SkipEmbedPerms => SendPlan::SkipEmbedPerms,
    }
}

/// Whether a picker tile is clickable: usable stickers always are, and a
/// locked one is while the plugin is enabled so its click can be converted
/// into a link (upstream's `isSendableSticker => true` patch).
pub fn clickable(usable: bool, plugin_enabled: bool) -> bool {
    usable || plugin_enabled
}

/// Whether a sticker should be converted to a link: only when the plugin is
/// enabled and its sendability is not SENDABLE.
pub fn should_convert(usable: bool, plugin_enabled: bool) -> bool {
    plugin_enabled && !usable
}

/// Upstream's `DiscordPermissions.can` patch: `USE_EXTERNAL_EMOJIS` counts as
/// granted while the plugin is enabled, every other permission is unchanged.
pub fn permission_granted(held: bool, permission: u64, plugin_enabled: bool) -> bool {
    held || (plugin_enabled && permission == USE_EXTERNAL_EMOJIS)
}

/// A sticker attached to a composer message (`attachments.stickerIds`):
/// upstream strips `stickerIds` when the sticker is unsendable and sends its
/// link instead. Returns the link and delivery mode, or None to leave the
/// sticker alone. The attachment patch calls `sendStickerAsLink` directly,
/// so the animated/embed gates are not applied here, faithfully.
///
/// Parity only: Dislarp's composer keeps plain text drafts and never attaches
/// `stickerIds` to a message, so nothing in the pick or send path calls this.
/// The picker and direct-send paths use [`plan_send`] and [`insert_link`];
/// this type, [`composer_sticker_link`] and [`strip_sticker_id`] stay to match
/// upstream's rules and tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerStickerLink {
    pub url: String,
    pub direct: bool,
}

/// Decides what to do with a composer-attached sticker. `sendable` is the
/// sticker's Discord sendability; when false and the plugin is enabled the
/// first sticker id is stripped and its link is delivered.
///
/// Parity helper only: Dislarp never attaches `stickerIds` to a composer
/// message (see [`ComposerStickerLink`]); the picker uses [`plan_send`].
pub fn composer_sticker_link(
    sticker: &Sticker,
    settings: &Settings,
    sendable: bool,
    plugin_enabled: bool,
) -> Option<ComposerStickerLink> {
    if sendable || !plugin_enabled {
        return None;
    }
    Some(ComposerStickerLink {
        url: sticker_link_url(sticker, settings.sticker_size),
        direct: settings.send_directly,
    })
}

/// Removes the first sticker id from `sticker_ids`, as upstream sets
/// `attachments.stickerIds = void 0` after reading its first id. Returns the
/// removed id, if there was one.
///
/// Parity helper only: Dislarp's composer has no attached `stickerIds` for the
/// picker to strip; [`composer_sticker_link`] is its sole caller.
pub fn strip_sticker_id(sticker_ids: &mut Vec<String>) -> Option<String> {
    if sticker_ids.is_empty() {
        return None;
    }
    let id = sticker_ids.remove(0);
    sticker_ids.clear();
    Some(id)
}

/// Appends a link to a composer draft, as upstream's `INSERT_TEXT` does,
/// separated from any existing text by one space.
pub fn insert_link(existing: &str, url: &str) -> String {
    if existing.is_empty() {
        url.to_owned()
    } else {
        format!("{existing} {url}")
    }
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
    fn link_url_is_format_aware() {
        let png = sticker_link_url(&sticker("777", 1), 160);
        assert!(png.contains("/stickers/777.png?size=160"), "{png}");
        let gif = sticker_link_url(&sticker("777", 4), 128);
        assert!(gif.contains("/stickers/777.gif?size=128"), "{gif}");
        let lottie = sticker_link_url(&sticker("777", 3), 100);
        assert!(lottie.contains("/stickers/777.json"), "{lottie}");
        let apng = sticker_link_url(&sticker("777", 2), 80);
        assert!(apng.contains("/stickers/777.png?size=80"), "{apng}");
    }

    #[test]
    fn link_url_falls_back_to_webp_only_without_a_format() {
        let unknown = sticker_link_url(&sticker("777", 0), 160);
        assert_eq!(
            unknown,
            "https://media.discordapp.net/stickers/777.webp?size=160&quality=lossless"
        );
        // A value between markers snaps up, as upstream's slider does.
        let snapped = sticker_link_url(&sticker("777", 0), 101);
        assert!(
            snapped.ends_with(".webp?size=128&quality=lossless"),
            "{snapped}"
        );
    }

    #[test]
    fn sticker_size_snaps_up_to_markers() {
        assert_eq!(snap_sticker_size(0), 80);
        assert_eq!(snap_sticker_size(80), 80);
        assert_eq!(snap_sticker_size(81), 100);
        assert_eq!(snap_sticker_size(100), 100);
        assert_eq!(snap_sticker_size(101), 128);
        assert_eq!(snap_sticker_size(128), 128);
        assert_eq!(snap_sticker_size(137), 160);
        assert_eq!(snap_sticker_size(160), 160);
        assert_eq!(snap_sticker_size(999), 160);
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
        // DMs and group DMs pass the embed gate because Dislarp gives them
        // `can_embed_links = true`; the caller passes that in.
        assert!(matches!(
            should_send_as_link(&sticker, &Settings::default(), true),
            SendLinkDecision::SendAsLink(_)
        ));
    }

    #[test]
    fn sendable_stickers_always_send_as_stickers() {
        let sticker = sticker("1", 1);
        let settings = Settings {
            send_directly: true,
            ..Settings::default()
        };
        assert_eq!(
            plan_send(&sticker, &settings, true, false, true),
            SendPlan::SendSticker
        );
        // Locked sticker, plugin off: unchanged (the UI blocks it).
        assert_eq!(
            plan_send(&sticker, &Settings::default(), false, true, false),
            SendPlan::SendSticker
        );
    }

    #[test]
    fn plan_converts_only_unsendable_stickers_when_enabled() {
        let sticker = sticker("1", 1);
        let settings = Settings {
            send_directly: true,
            ..Settings::default()
        };
        assert_eq!(
            plan_send(&sticker, &settings, false, true, true),
            SendPlan::SendLink {
                url: sticker_link_url(&sticker, 160),
                direct: true
            }
        );
        let insert = Settings::default();
        assert_eq!(
            plan_send(&sticker, &insert, false, true, true),
            SendPlan::SendLink {
                url: sticker_link_url(&sticker, 160),
                direct: false
            }
        );
    }

    #[test]
    fn plan_skips_carry_upstream_toasts() {
        let animated = sticker("1", 2);
        assert_eq!(
            plan_send(&animated, &Settings::default(), false, true, true),
            SendPlan::SkipAnimated
        );
        assert_eq!(
            SendPlan::SkipAnimated.message(),
            Some("You have disabled animated stickers in settings.")
        );
        let png = sticker("1", 1);
        assert_eq!(
            plan_send(&png, &Settings::default(), false, false, true),
            SendPlan::SkipEmbedPerms
        );
        assert_eq!(
            SendPlan::SkipEmbedPerms.message(),
            Some("Missing Embed Permissions")
        );
    }

    #[test]
    fn picker_clickability_allows_locked_stickers_when_enabled() {
        // The picker tile gate: usable always, locked only with plugin on.
        assert!(clickable(true, false));
        assert!(!clickable(false, false));
        assert!(clickable(false, true));
        assert!(should_convert(false, true));
        assert!(!should_convert(true, true), "sendable stays a sticker");
        assert!(!should_convert(false, false));
    }

    #[test]
    fn external_emojis_permission_is_patched_while_enabled() {
        assert!(permission_granted(true, USE_EXTERNAL_EMOJIS, false));
        assert!(!permission_granted(false, USE_EXTERNAL_EMOJIS, false));
        assert!(permission_granted(false, USE_EXTERNAL_EMOJIS, true));
        assert!(!permission_granted(false, 1 << 11, true));
    }

    #[test]
    fn composer_sticker_attachment_plan() {
        let sticker = sticker("42", 2);
        let settings = Settings::default();
        // Sendable: untouched.
        assert_eq!(composer_sticker_link(&sticker, &settings, true, true), None);
        // Plugin off: untouched.
        assert_eq!(
            composer_sticker_link(&sticker, &settings, false, false),
            None
        );
        // Unsendable with plugin on: stripped and linked, bypassing gates.
        assert_eq!(
            composer_sticker_link(&sticker, &settings, false, true),
            Some(ComposerStickerLink {
                url: sticker_link_url(&sticker, 160),
                direct: false
            })
        );
        let direct = Settings {
            send_directly: true,
            should_send_animated_stickers: false,
            ..Settings::default()
        };
        assert_eq!(
            composer_sticker_link(&sticker, &direct, false, true),
            Some(ComposerStickerLink {
                url: sticker_link_url(&sticker, 160),
                direct: true
            })
        );
        let mut ids = vec!["42".to_owned(), "43".to_owned()];
        assert_eq!(strip_sticker_id(&mut ids), Some("42".to_owned()));
        assert!(ids.is_empty());
        assert_eq!(strip_sticker_id(&mut ids), None);
    }

    #[test]
    fn direct_send_plan_and_failure_notice_match_the_picker_path() {
        // The picker's plan carries `send_directly` through; a direct link's
        // failure puts DIRECT_FAILED_MESSAGE up and the link back in the
        // composer (application/stickers.rs `sticker_direct_failed`).
        let png = sticker("1", 1);
        let direct = Settings {
            send_directly: true,
            ..Settings::default()
        };
        assert_eq!(
            plan_send(&png, &direct, false, true, true),
            SendPlan::SendLink {
                url: sticker_link_url(&png, 160),
                direct: true,
            }
        );
        assert_eq!(
            SendPlan::SendLink {
                url: sticker_link_url(&png, 160),
                direct: true,
            }
            .message(),
            None,
            "a converted link shows no skip toast"
        );
        assert_eq!(DIRECT_FAILED_MESSAGE, "Could not send directly.");
        assert_eq!(
            composer_sticker_link(&png, &direct, false, true).map(|link| link.direct),
            Some(true)
        );
        // Dislarp's composer has no attached stickerIds: stripping an empty
        // list is the no-op the picker relies on.
        assert_eq!(strip_sticker_id(&mut Vec::new()), None);
    }

    #[test]
    fn linker_appends_to_existing_draft() {
        assert_eq!(insert_link("", "https://x"), "https://x");
        assert_eq!(insert_link("hi", "https://x"), "hi https://x");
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
