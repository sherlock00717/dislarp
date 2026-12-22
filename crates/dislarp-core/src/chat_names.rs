//! Better Chat Names: cosmetic display of channel and chat names.
//!
//! Clean re-implementation of BetterDiscord's BetterChatNames by Break
//! (inspired by Niemiets' DashToSpaceInChannelName): capitalise each word and
//! turn dashes and underscores into spaces. Only the text drawn on screen
//! changes; real names sent to Discord are never altered.

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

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

/// Sets whether the plugin formats names shown on screen.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Formats a name for display when the plugin is on; otherwise returns it
/// unchanged. Empty names and names with no letters stay as they are.
pub fn display(name: &str) -> Cow<'_, str> {
    if !enabled() {
        return Cow::Borrowed(name);
    }
    Cow::Owned(format(name))
}

/// The cosmetic form: split words at spaces, dashes and underscores, make
/// the first character of each word uppercase (keeping the rest as typed),
/// and join them with single spaces.
pub fn format(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut start_word = true;
    for ch in name.chars() {
        if ch == '-' || ch == '_' || ch.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            start_word = true;
            continue;
        }
        if start_word {
            for upper in ch.to_uppercase() {
                out.push(upper);
            }
            start_word = false;
        } else {
            out.push(ch);
        }
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_dashes_underscores_and_capitals() {
        assert_eq!(format("general-chat"), "General Chat");
        assert_eq!(format("dev_announcements-2026"), "Dev Announcements 2026");
        assert_eq!(format("camelCase-name"), "CamelCase Name");
        assert_eq!(format("  spaced__out--now  "), "Spaced Out Now");
        assert_eq!(format(""), "");
        assert_eq!(format("---"), "");
        assert_eq!(format("россия-новости"), "Россия Новости");
    }

    #[test]
    fn disabled_keeps_the_real_name() {
        let _guard = super::test_guard();
        set_enabled(false);
        assert_eq!(display("general-chat"), "general-chat");
        set_enabled(true);
        assert_eq!(display("general-chat"), "General Chat");
        assert_eq!(display(""), "");
        set_enabled(false);
    }
}
