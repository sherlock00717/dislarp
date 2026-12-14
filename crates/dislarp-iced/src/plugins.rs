//! Plugin behaviour hooks.
//!
//! A built-in plugin's behaviour at a call site is applied only when the
//! plugin is enabled; the check lives here so the call sites cannot drift.

/// Pure mapping from the ClearURLs plugin's enabled state to the core's
/// `strip_tracking` flag. Kept as a free function so it can be unit-tested
/// without constructing an `App`.
pub fn strip_tracking_from_clear_urls(clear_urls_enabled: bool) -> bool {
    clear_urls_enabled
}

/// Read the ClearURLs plugin's saved state out of a registry and map it to
/// the core's `strip_tracking` flag. `App::new` calls this at startup.
pub fn strip_tracking_from_plugins(plugins: &dislarp_core::plugins::PluginRegistry) -> bool {
    strip_tracking_from_clear_urls(plugins.is_enabled("clear-urls"))
}

/// Set the Send Stickers As Links plugin's enabled state from the
/// registry, so core call sites (`pick_sticker`) can tell whether the
/// plugin's rules apply.
pub fn send_stickers_as_links_from_plugins(plugins: &dislarp_core::plugins::PluginRegistry) {
    dislarp_core::send_stickers_as_links::set_enabled(plugins.is_enabled("send-stickers-as-links"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> dislarp_core::plugins::PluginRegistry {
        let mut reg = dislarp_core::plugins::PluginRegistry::new(None);
        dislarp_core::plugins::register_builtins(&mut reg);
        reg
    }

    #[test]
    fn mapping_is_identity() {
        assert!(!strip_tracking_from_clear_urls(false));
        assert!(strip_tracking_from_clear_urls(true));
    }

    #[test]
    fn strip_tracking_follows_plugin_state() {
        let mut reg = registry();
        reg.enable("clear-urls").unwrap();
        assert!(strip_tracking_from_plugins(&reg));
        reg.disable("clear-urls").unwrap();
        assert!(!strip_tracking_from_plugins(&reg));
    }

    #[test]
    fn persist_and_reload_disabled() {
        use std::path::PathBuf;
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path: PathBuf = std::env::temp_dir().join(format!("dislarp-plugins-{}.json", nanos));
        // start from a fresh registry, disable clear-urls (persists on disable)
        {
            let mut reg = dislarp_core::plugins::PluginRegistry::new(Some(path.clone()));
            dislarp_core::plugins::register_builtins(&mut reg);
            reg.disable("clear-urls").unwrap();
        }
        // reload (constructor reads storage) and check the mapping
        {
            let mut reg = dislarp_core::plugins::PluginRegistry::new(Some(path.clone()));
            dislarp_core::plugins::register_builtins(&mut reg);
            assert!(!reg.is_enabled("clear-urls"));
            assert!(!strip_tracking_from_plugins(&reg));
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn persist_and_reload_enabled() {
        use std::path::PathBuf;
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path: PathBuf = std::env::temp_dir().join(format!("dislarp-plugins-{}.json", nanos));
        {
            let mut reg = dislarp_core::plugins::PluginRegistry::new(Some(path.clone()));
            dislarp_core::plugins::register_builtins(&mut reg);
            reg.enable("clear-urls").unwrap();
        }
        {
            let mut reg = dislarp_core::plugins::PluginRegistry::new(Some(path.clone()));
            dislarp_core::plugins::register_builtins(&mut reg);
            assert!(reg.is_enabled("clear-urls"));
            assert!(strip_tracking_from_plugins(&reg));
        }
        let _ = std::fs::remove_file(&path);
    }
}
