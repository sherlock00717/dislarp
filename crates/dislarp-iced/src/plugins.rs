//! Plugin behaviour hooks.
//!
//! A built-in plugin's behaviour at a call site is applied only when the
//! plugin is enabled; the check lives here so the call sites cannot drift.

/// The outgoing message text at a send path: when the ClearURLs plugin is
/// enabled, clean its http(s) URLs; otherwise the text is unchanged.
#[allow(dead_code, reason = "kept for tests and future reuse")]
pub fn outgoing_text(plugins: &dislarp_core::plugins::PluginRegistry, text: &str) -> String {
    if plugins.is_enabled("clear-urls") {
        dislarp_core::plugins::clean_text(text)
    } else {
        text.to_owned()
    }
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
    fn outgoing_text_off_when_clear_urls_disabled() {
        // clear-urls is now on by default; disable it to test the off path.
        let mut reg = registry();
        reg.disable("clear-urls").unwrap();
        assert!(!reg.is_enabled("clear-urls"));
        let text = "See https://example.com/x?utm_source=1 now";
        assert_eq!(outgoing_text(&reg, text), text);
    }

    #[test]
    fn outgoing_text_cleans_when_clear_urls_enabled() {
        let mut reg = registry();
        reg.enable("clear-urls").unwrap();
        let text = "See https://example.com/x?utm_source=1 now";
        assert_eq!(outgoing_text(&reg, text), "See https://example.com/x now");
    }
}
