use super::*;

impl<'a> Page<'a> {
    pub(super) fn better_animations_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::better_animations::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![form::note(
            theme,
            "General Better Animations settings. Per-surface animation packs and their speeds are managed by the animation packs; this plugin must be on for them to apply.",
        )];
        for (setting, label, description) in [
            (
                "quick_preview",
                "Quick preview",
                "Upstream/Discord UI compatibility only: saved with the plugin settings, but it does not change Dislarp's motion.",
            ),
            (
                "disable_hints",
                "Disable animation hints",
                "Upstream/Discord UI compatibility only: saved with the plugin settings, but it does not change Dislarp's motion.",
            ),
            (
                "prioritize_animation_smoothness",
                "Prioritize smoothness",
                "The core switch controller uses this to delay heavy work until a switch animation finishes; Dislarp's iced transitions do not defer work for it yet.",
            ),
            (
                "cache_user_settings_sections",
                "Cache user settings",
                "Upstream/Discord UI compatibility only: saved with the plugin settings, but it does not change Dislarp's motion.",
            ),
            (
                "preload_layers",
                "Preload layers",
                "Upstream/Discord UI compatibility only: saved with the plugin settings, but it does not change Dislarp's motion.",
            ),
        ] {
            let value = match setting {
                "quick_preview" => settings.general.quick_preview,
                "disable_hints" => settings.general.disable_hints,
                "prioritize_animation_smoothness" => {
                    settings.general.prioritize_animation_smoothness
                }
                "cache_user_settings_sections" => settings.general.cache_user_settings_sections,
                _ => settings.general.preload_layers,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::PluginSetting(
                            "better-animations".to_string(),
                            setting.to_string(),
                            (!value).to_string(),
                        ),
                    ))),
                )
                .description(description.to_string())
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Suppress errors"));
        parts.push(form::note(
            theme,
            "Upstream/Discord UI compatibility only: saved with the plugin settings, but Dislarp has no BetterAnimations runtime errors to suppress.",
        ));
        let suppress = match settings.general.suppress_errors {
            dislarp_core::better_animations::SuppressErrors::Nothing => 0,
            dislarp_core::better_animations::SuppressErrors::Animation => 1,
            dislarp_core::better_animations::SuppressErrors::All => 2,
        };
        parts.push(controls::choices(
            theme,
            &["None", "Animation", "All"],
            suppress,
            move |index| {
                let value = ["none", "animation", "all"][index].to_string();
                crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                    "better-animations".to_string(),
                    "suppress_errors".to_string(),
                    value,
                )))
            },
        ));
        parts.push(form::heading(theme, "Switch cooldown"));
        let cooldown = settings.general.switch_cooldown_duration.clamp(100, 2000);
        parts.push(
            controls::slider(
                "Switch cooldown",
                u32::from(cooldown - 100),
                1900,
                move |value| {
                    crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                        "better-animations".to_string(),
                        "switch_cooldown_duration".to_string(),
                        (value as u16 + 100).to_string(),
                    )))
                },
            )
            .shown(format!("{cooldown} ms"))
            .view(theme),
        );
        parts.push(form::note(theme, "100-2000 ms between surface switches."));
        parts.push(form::heading(theme, "Default duration"));
        let duration = settings.general.default_duration.clamp(
            dislarp_core::better_animations::MIN_ANIMATION_DURATION,
            dislarp_core::better_animations::MAX_ANIMATION_DURATION,
        );
        parts.push(
            controls::slider(
                "Default duration",
                u32::from(duration - dislarp_core::better_animations::MIN_ANIMATION_DURATION),
                u32::from(
                    dislarp_core::better_animations::MAX_ANIMATION_DURATION
                        - dislarp_core::better_animations::MIN_ANIMATION_DURATION,
                ),
                move |value| {
                    crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                        "better-animations".to_string(),
                        "default_duration".to_string(),
                        (value as u16 + dislarp_core::better_animations::MIN_ANIMATION_DURATION)
                            .to_string(),
                    )))
                },
            )
            .shown(format!("{duration} ms"))
            .view(theme),
        );
        parts.push(form::note(
            theme,
            "100-5000 ms for animations without their own duration.",
        ));
        parts
    }
}
