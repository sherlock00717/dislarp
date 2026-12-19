//! Staff Tag: opt-in plugin that marks server staff in the timeline.
//!
//! Staff are members with Administrator, Manage Server, Manage Channels or
//! Manage Messages in the server the message was sent in.

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Whether permission bits grant one of the four staff permissions.
pub fn is_staff(bits: u64) -> bool {
    #[cfg(feature = "discord")]
    {
        use dislarp_discord::ready::permission::{
            ADMINISTRATOR, MANAGE_CHANNELS, MANAGE_GUILD, MANAGE_MESSAGES,
        };
        bits & (ADMINISTRATOR | MANAGE_GUILD | MANAGE_CHANNELS | MANAGE_MESSAGES) != 0
    }
    #[cfg(not(feature = "discord"))]
    {
        let _ = bits;
        false
    }
}

#[cfg(all(test, feature = "discord"))]
mod tests {
    use super::*;

    #[test]
    fn staff_bits_cover_the_four_permissions_only() {
        use dislarp_discord::ready::permission::{
            ADMINISTRATOR, MANAGE_CHANNELS, MANAGE_GUILD, MANAGE_MESSAGES, SEND_MESSAGES,
            VIEW_CHANNEL,
        };
        assert!(is_staff(ADMINISTRATOR));
        assert!(is_staff(MANAGE_GUILD));
        assert!(is_staff(MANAGE_CHANNELS));
        assert!(is_staff(MANAGE_MESSAGES));
        assert!(!is_staff(0));
        assert!(!is_staff(SEND_MESSAGES | VIEW_CHANNEL));
    }
}
