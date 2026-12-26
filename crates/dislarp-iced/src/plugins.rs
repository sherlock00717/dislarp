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

/// Whether a Risky plugin is on and was acknowledged through its warning
/// dialog. A stored enable without the acknowledgement does not count.
pub fn risky_enabled(plugins: &dislarp_core::plugins::PluginRegistry, id: &str) -> bool {
    plugins.is_enabled(id) && plugins.is_risky_acknowledged(id)
}

/// Set the Send Stickers As Links plugin's enabled state from the
/// registry, so core call sites (`pick_sticker`) can tell whether the
/// plugin's rules apply.
pub fn send_stickers_as_links_from_plugins(plugins: &dislarp_core::plugins::PluginRegistry) {
    dislarp_core::send_stickers_as_links::set_enabled(risky_enabled(
        plugins,
        "send-stickers-as-links",
    ));
}

/// Set the fake-Nitro overrides from the registry at startup: each applies
/// only when its plugin is on and was acknowledged.
pub fn fake_nitro_from_plugins(plugins: &dislarp_core::plugins::PluginRegistry) {
    dislarp_core::plugins::fake_nitro::set_fake_nitro(risky_enabled(plugins, "fake-nitro"));
    dislarp_core::plugins::fake_nitro::set_fake_profile_themes(risky_enabled(
        plugins,
        "fake-profile-themes",
    ));
}

/// Set the Translator plugin's enabled state from the registry.
pub fn translator_from_plugins(plugins: &dislarp_core::plugins::PluginRegistry) {
    dislarp_core::translator::set_enabled(plugins.is_enabled("translator"));
}

/// Set the GIF Provider Switcher plugin's enabled state from the registry.
pub fn gif_provider_from_plugins(plugins: &dislarp_core::plugins::PluginRegistry) {
    dislarp_core::gif_provider::set_enabled(plugins.is_enabled("gif-provider-switcher"));
}

/// Set the Voice Messages plugin's enabled state from the registry.
pub fn voice_messages_from_plugins(plugins: &dislarp_core::plugins::PluginRegistry) {
    dislarp_core::voice_messages::set_enabled(plugins.is_enabled("voice-messages"));
}

/// Set Better Chat Names, Embed More Images, Staff Tag, Read All
/// Notifications and Better Animations from the registry.
pub fn display_plugins_from_registry(plugins: &dislarp_core::plugins::PluginRegistry) {
    dislarp_core::chat_names::set_enabled(plugins.is_enabled("better-chat-names"));
    dislarp_core::extra_images::set_enabled(plugins.is_enabled("embed-more-images"));
    dislarp_core::staff_tag::set_enabled(plugins.is_enabled("staff-tag"));
    dislarp_core::read_all_notifications::set_enabled(
        plugins.is_enabled("read-all-notifications-button"),
    );
    dislarp_core::better_animations::set_enabled(plugins.is_enabled("better-animations"));
    // Risky plugins only apply when they were acknowledged through the
    // warning dialog; a saved toggle alone is not enough.
    dislarp_core::plugins::fake_nitro::set_fake_nitro(risky_enabled(plugins, "fake-nitro"));
    dislarp_core::plugins::fake_nitro::set_fake_profile_themes(risky_enabled(
        plugins,
        "fake-profile-themes",
    ));
}

/// Apply the saved plugin sub-settings from layout at startup: every plugin
/// module's switches (its on/off follows the saved plugin state), the Send
/// Stickers As Links switches, and the Translator settings and enabled state.
pub fn apply_saved_plugin_settings(
    layout: &crate::layout::Layout,
    plugins: &dislarp_core::plugins::PluginRegistry,
) {
    let mut logger = layout
        .message_logger
        .clone()
        .unwrap_or(dislarp_core::message_logger::Settings::OFF);
    logger.on = plugins.is_enabled("message-logger");
    dislarp_core::message_logger::set(logger);
    if let Some(settings) = &layout.send_stickers_as_links {
        dislarp_core::send_stickers_as_links::set(settings.clone());
    }
    if let Some(settings) = &layout.fake_nitro {
        dislarp_core::plugins::fake_nitro::set(settings.clone());
    }
    if let Some(settings) = &layout.fake_profile_themes {
        dislarp_core::plugins::fake_profile_themes::set(settings.clone());
    }
    if let Some(settings) = &layout.better_chat_names {
        dislarp_core::chat_names::set(settings.clone());
    }
    if let Some(settings) = &layout.staff_tag {
        dislarp_core::staff_tag::set(settings.clone());
    }
    if let Some(settings) = &layout.read_all_notifications {
        dislarp_core::read_all_notifications::set(settings.clone());
    }
    if let Some(settings) = &layout.embed_more_images {
        dislarp_core::extra_images::set(settings.clone());
    }
    if let Some(settings) = &layout.better_animations {
        dislarp_core::better_animations::set(settings.clone());
    }
    display_plugins_from_registry(plugins);
    // Translator's `$discord` target follows the account locale from the
    // Discord snapshot (`show_snapshot` feeds it as READY arrives); startup
    // keeps the existing/default locale until then instead of hardcoding
    // the compiled-in HTTP locale.
    if let Some(settings) = &layout.translator {
        dislarp_core::translator::set(settings.clone());
    }
    if let Some(settings) = &layout.gif_provider {
        dislarp_core::gif_provider::set(settings.clone());
    }
    if let Some(settings) = &layout.voice_messages
        && let Err(error) = dislarp_core::voice_messages::set(*settings)
    {
        tracing::warn!(%error, "could not apply saved voice message settings");
    }
    send_stickers_as_links_from_plugins(plugins);
    fake_nitro_from_plugins(plugins);
    translator_from_plugins(plugins);
    gif_provider_from_plugins(plugins);
    voice_messages_from_plugins(plugins);
}

/// Tests that change the shared Translator settings take this lock so the
/// settings page test beside them sees its own values.
#[cfg(test)]
pub(crate) static TRANSLATOR_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Tests that change the shared GIF Provider Switcher settings take this lock
/// so the settings page test beside them sees its own values.
#[cfg(test)]
pub(crate) static GIF_PROVIDER_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Tests that change the shared Voice Messages settings take this lock so
/// the settings page test beside them sees its own values.
#[cfg(test)]
pub(crate) static VOICE_MESSAGES_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> dislarp_core::plugins::PluginRegistry {
        let mut reg = dislarp_core::plugins::PluginRegistry::new(None);
        dislarp_core::plugins::register_builtins(&mut reg);
        reg
    }

    #[test]
    fn all_fourteen_builtins_are_registered() {
        let reg = registry();
        let ids: Vec<&str> = reg.list().iter().map(|m| m.id.as_str()).collect();
        let expected = [
            "better-animations",
            "better-chat-names",
            "clear-urls",
            "direct-file-download",
            "embed-more-images",
            "fake-nitro",
            "fake-profile-themes",
            "gif-provider-switcher",
            "message-logger",
            "read-all-notifications-button",
            "send-stickers-as-links",
            "staff-tag",
            "translator",
            "voice-messages",
        ];
        assert_eq!(ids.len(), 14);
        for id in expected {
            assert!(ids.contains(&id), "{id} is registered");
        }
        assert_eq!(reg.risky_plugins().len(), 3);
        // Built-ins start off until the person enables them.
        for id in expected {
            assert!(!reg.is_enabled(id), "{id} starts disabled");
        }
        assert!(!strip_tracking_from_plugins(&reg));
    }

    #[test]
    fn saved_risky_toggle_without_ack_does_not_enable() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path: std::path::PathBuf =
            std::env::temp_dir().join(format!("dislarp-risky-{nanos}.json"));
        let saved = r#"{
            "enabled": {
                "fake-nitro": true,
                "fake-profile-themes": true,
                "send-stickers-as-links": true
            }
        }"#;
        std::fs::write(&path, saved).unwrap();
        let mut reg = dislarp_core::plugins::PluginRegistry::new(Some(path.clone()));
        dislarp_core::plugins::register_builtins(&mut reg);
        // The stored toggles load, but without an acknowledgement they must
        // not switch any risky override on.
        assert!(reg.is_enabled("fake-nitro"));
        assert!(!risky_enabled(&reg, "fake-nitro"));
        assert!(!risky_enabled(&reg, "fake-profile-themes"));
        assert!(!risky_enabled(&reg, "send-stickers-as-links"));
        fake_nitro_from_plugins(&reg);
        send_stickers_as_links_from_plugins(&reg);
        display_plugins_from_registry(&reg);
        assert!(!dislarp_core::plugins::fake_nitro::enabled());
        assert!(!dislarp_core::plugins::fake_nitro::profile_themes_enabled());
        assert!(!dislarp_core::send_stickers_as_links::enabled());
        // Acknowledging the saved toggle is what lets it apply.
        reg.acknowledge_risky("fake-nitro").unwrap();
        fake_nitro_from_plugins(&reg);
        assert!(dislarp_core::plugins::fake_nitro::enabled());
        // Leave the shared overrides off for the tests beside this one.
        dislarp_core::plugins::fake_nitro::set_fake_nitro(false);
        dislarp_core::plugins::fake_nitro::set_fake_profile_themes(false);
        dislarp_core::send_stickers_as_links::set_enabled(false);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn display_plugins_follow_registry_state() {
        let mut reg = registry();
        display_plugins_from_registry(&reg);
        assert!(!dislarp_core::chat_names::enabled());
        assert!(!dislarp_core::extra_images::enabled());
        assert!(!dislarp_core::staff_tag::enabled());
        assert!(!dislarp_core::read_all_notifications::enabled());
        assert!(!dislarp_core::better_animations::enabled());
        let ids = [
            "better-chat-names",
            "embed-more-images",
            "staff-tag",
            "read-all-notifications-button",
            "better-animations",
        ];
        for id in ids {
            reg.enable(id).unwrap();
        }
        display_plugins_from_registry(&reg);
        assert!(dislarp_core::chat_names::enabled());
        assert!(dislarp_core::extra_images::enabled());
        assert!(dislarp_core::staff_tag::enabled());
        assert!(dislarp_core::read_all_notifications::enabled());
        assert!(dislarp_core::better_animations::enabled());
        // FakeNitro and Fake Profile Themes stay off without acknowledgement,
        // even while unrelated display plugins are on.
        assert!(!dislarp_core::plugins::fake_nitro::enabled());
        assert!(!dislarp_core::plugins::fake_nitro::profile_themes_enabled());
        for id in ids {
            reg.disable(id).unwrap();
        }
        display_plugins_from_registry(&reg);
        assert!(!dislarp_core::chat_names::enabled());
        assert!(!dislarp_core::extra_images::enabled());
        assert!(!dislarp_core::staff_tag::enabled());
        assert!(!dislarp_core::read_all_notifications::enabled());
        assert!(!dislarp_core::better_animations::enabled());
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
    fn voice_messages_settings_and_enabled_state_restore() {
        let _guard = VOICE_MESSAGES_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _start_guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut reg = registry();
        let saved = dislarp_core::voice_messages::Settings {
            max_duration_secs: 45,
            ..Default::default()
        };
        let layout = crate::layout::Layout {
            voice_messages: Some(saved),
            ..Default::default()
        };
        let _ =
            dislarp_core::voice_messages::set(dislarp_core::voice_messages::Settings::default());
        dislarp_core::voice_messages::set_enabled(false);
        apply_saved_plugin_settings(&layout, &reg);
        assert_eq!(dislarp_core::voice_messages::settings(), saved);
        assert!(!dislarp_core::voice_messages::enabled());
        reg.enable("voice-messages").unwrap();
        voice_messages_from_plugins(&reg);
        assert!(dislarp_core::voice_messages::enabled());
        reg.disable("voice-messages").unwrap();
        voice_messages_from_plugins(&reg);
        assert!(!dislarp_core::voice_messages::enabled());
        dislarp_core::voice_messages::clear_settings();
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

    #[test]
    fn risky_overrides_need_enabled_and_acknowledged() {
        let mut reg = registry();
        fake_nitro_from_plugins(&reg);
        send_stickers_as_links_from_plugins(&reg);
        assert!(!dislarp_core::plugins::fake_nitro::enabled());
        assert!(!dislarp_core::send_stickers_as_links::enabled());
        // A stored enable without the acknowledgement leaves them off.
        reg.acknowledge_risky("fake-nitro").unwrap();
        reg.enable("fake-nitro").unwrap();
        assert!(reg.is_enabled("fake-nitro"));
        fake_nitro_from_plugins(&reg);
        assert!(dislarp_core::plugins::fake_nitro::enabled());
        reg.disable("fake-nitro").unwrap();
        fake_nitro_from_plugins(&reg);
        assert!(!dislarp_core::plugins::fake_nitro::enabled());
        reg.revoke_risky_acknowledgement("fake-nitro");
        assert!(!risky_enabled(&reg, "fake-nitro"));
        reg.acknowledge_risky("fake-profile-themes").unwrap();
        reg.enable("fake-profile-themes").unwrap();
        fake_nitro_from_plugins(&reg);
        // Fake Profile Themes alone must never grant FakeNitro's bypasses.
        assert!(!dislarp_core::plugins::fake_nitro::enabled());
        assert!(dislarp_core::plugins::fake_nitro::profile_themes_enabled());
        reg.revoke_risky_acknowledgement("fake-profile-themes");
        fake_nitro_from_plugins(&reg);
        assert!(!dislarp_core::plugins::fake_nitro::enabled());
        assert!(!dislarp_core::plugins::fake_nitro::profile_themes_enabled());
        reg.acknowledge_risky("send-stickers-as-links").unwrap();
        reg.enable("send-stickers-as-links").unwrap();
        send_stickers_as_links_from_plugins(&reg);
        assert!(dislarp_core::send_stickers_as_links::enabled());
        reg.revoke_risky_acknowledgement("send-stickers-as-links");
        send_stickers_as_links_from_plugins(&reg);
        assert!(!dislarp_core::send_stickers_as_links::enabled());
        // Leave the shared overrides off for the tests beside this one.
        dislarp_core::plugins::fake_nitro::set_fake_nitro(false);
        dislarp_core::plugins::fake_nitro::set_fake_profile_themes(false);
        dislarp_core::send_stickers_as_links::set_enabled(false);
    }

    #[test]
    fn translator_settings_and_enabled_state_restore() {
        let _guard = TRANSLATOR_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _start_guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut reg = registry();
        let translator_settings = dislarp_core::translator::Settings {
            endpoint: "https://translate.example.org/translate".into(),
            api_key: "user-supplied-key".into(),
            target_language: "fr".into(),
            max_chars: 120,
            ..Default::default()
        };
        let layout = crate::layout::Layout {
            translator: Some(translator_settings.clone()),
            ..Default::default()
        };
        apply_saved_plugin_settings(&layout, &reg);
        // The plugin is off in the registry, so it stays off while its fields
        // come back.
        assert_eq!(dislarp_core::translator::settings(), translator_settings);
        assert!(!dislarp_core::translator::enabled());
        reg.enable("translator").unwrap();
        apply_saved_plugin_settings(&layout, &reg);
        assert!(dislarp_core::translator::enabled());
        reg.disable("translator").unwrap();
        translator_from_plugins(&reg);
        assert!(!dislarp_core::translator::enabled());
        // Leave the shared settings at defaults for the tests beside this one.
        dislarp_core::translator::set(dislarp_core::translator::Settings::default());
        dislarp_core::translator::set_enabled(false);
    }

    #[test]
    fn gif_provider_settings_and_enabled_state_restore() {
        let _guard = GIF_PROVIDER_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _start_guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut reg = registry();
        let gif_settings = dislarp_core::gif_provider::Settings {
            provider: dislarp_core::gif_provider::Provider::Tenor,
            api_key: "user-supplied-key".into(),
            tenor_api_key: "user-tenor-key".into(),
            giphy_api_key: "user-giphy-key".into(),
            timeout_secs: 20,
        };
        let layout = crate::layout::Layout {
            gif_provider: Some(gif_settings.clone()),
            ..Default::default()
        };
        apply_saved_plugin_settings(&layout, &reg);
        // The plugin is off in the registry, so it stays off while its fields
        // come back.
        assert_eq!(dislarp_core::gif_provider::settings(), gif_settings);
        assert!(!dislarp_core::gif_provider::enabled());
        assert!(dislarp_core::gif_provider::active().is_none());
        reg.enable("gif-provider-switcher").unwrap();
        apply_saved_plugin_settings(&layout, &reg);
        assert!(dislarp_core::gif_provider::enabled());
        assert_eq!(
            dislarp_core::gif_provider::active().map(|s| s.provider),
            Some(dislarp_core::gif_provider::Provider::Tenor)
        );
        reg.disable("gif-provider-switcher").unwrap();
        gif_provider_from_plugins(&reg);
        assert!(!dislarp_core::gif_provider::enabled());
        // Leave the shared settings at defaults for the tests beside this one.
        dislarp_core::gif_provider::set(dislarp_core::gif_provider::Settings::default());
        dislarp_core::gif_provider::set_enabled(false);
    }

    #[test]
    fn saved_plugin_settings_restore_with_plugin_state() {
        let mut reg = registry();
        let mut logger = dislarp_core::message_logger::Settings::OFF;
        logger.ignore_bots = true;
        let sticker_settings = dislarp_core::send_stickers_as_links::Settings {
            send_directly: true,
            ..Default::default()
        };
        let layout = crate::layout::Layout {
            message_logger: Some(logger),
            send_stickers_as_links: Some(sticker_settings),
            ..Default::default()
        };
        apply_saved_plugin_settings(&layout, &reg);
        // The plugin is off in the registry, so the logger is off even though
        // its switches came back.
        assert!(dislarp_core::message_logger::settings().ignore_bots);
        assert!(!dislarp_core::message_logger::settings().on);
        assert!(dislarp_core::send_stickers_as_links::settings().send_directly);
        reg.enable("message-logger").unwrap();
        apply_saved_plugin_settings(&layout, &reg);
        assert!(dislarp_core::message_logger::settings().on);
        reg.disable("message-logger").unwrap();
        apply_saved_plugin_settings(&layout, &reg);
        assert!(!dislarp_core::message_logger::settings().on);
        // Leave the shared settings at defaults for the tests beside this one.
        dislarp_core::message_logger::set(dislarp_core::message_logger::Settings::OFF);
        dislarp_core::send_stickers_as_links::set(Default::default());
        dislarp_core::send_stickers_as_links::set_enabled(false);
    }

    #[test]
    fn apply_saved_plugin_settings_preserves_account_translator_locale() {
        let reg = registry();
        let layout = crate::layout::Layout {
            translator: Some(dislarp_core::translator::Settings::default()),
            ..Default::default()
        };
        // The account locale from Discord's READY is not overwritten by the
        // compiled-in client locale when saved plugin settings are applied.
        dislarp_core::translator::set_discord_locale("fr-FR");
        apply_saved_plugin_settings(&layout, &reg);
        assert_eq!(dislarp_core::translator::discord_locale(), "fr-FR");
        assert_eq!(dislarp_core::translator::resolve_target("$discord"), "fr");
        dislarp_core::translator::set_discord_locale("en");
    }
}
