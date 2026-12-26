use super::*;

impl<'a> Page<'a> {
    pub(super) fn gif_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::gif_provider::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![form::heading(theme, "Provider")];
        let names = ["Tenor", "Giphy", "Klipy (Discord)"];
        let current = match settings.provider {
            dislarp_core::gif_provider::Provider::Tenor => 0,
            dislarp_core::gif_provider::Provider::Giphy => 1,
            dislarp_core::gif_provider::Provider::Discord => 2,
        };
        parts.push(
            text(format!("Current GIF provider: {}", names[current]))
                .size(13)
                .color(theme.text)
                .into(),
        );
        parts.push(form::note(
            theme,
            "Built-in public keys mean no account or key setup; you can optionally use your own Tenor or Giphy key instead, and searches go straight to the provider you pick. Tenor and Giphy receive your search words over HTTPS; Discord's native Klipy picker does not. The provider can also be switched inside the GIF picker; results stay in memory until the picker closes.",
        ));
        let labels = ["Use Tenor (default)", "Use Giphy", "Use Klipy (Discord)"];
        let ids = ["tenor", "giphy", "klipy"];
        parts.push(controls::choices(theme, &labels, current, move |index| {
            crate::app::settings(SettingsEvent::Plugins(Event::GifProviderUse(
                ids[index].to_string(),
            )))
        }));
        parts.push(form::heading(theme, "API keys (optional)"));
        parts.push(form::note(
            theme,
            "Leave these empty to use the built-in public keys. Your own key is saved in layout.json on this device and sent only to that provider.",
        ));
        for (which, placeholder, value) in [
            (
                "tenor_api_key",
                "Tenor API key (optional; empty uses built-in)",
                settings.tenor_api_key.clone(),
            ),
            (
                "giphy_api_key",
                "Giphy API key (optional; empty uses built-in)",
                settings.giphy_api_key.clone(),
            ),
        ] {
            let which = which.to_string();
            parts.push(
                plugin_field(theme, format!("plugin-gif-{which}"), placeholder, &value)
                    .on_input(move |value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::GifProviderField(
                            which.clone(),
                            value,
                        )))
                    })
                    .into(),
            );
        }
        parts.push(form::heading(theme, "Timeout"));
        let min = dislarp_core::gif_provider::MIN_TIMEOUT_SECS;
        let max = dislarp_core::gif_provider::MAX_TIMEOUT_SECS;
        let shown = settings.timeout_secs.clamp(min, max);
        let position = (shown - min) as u32;
        let steps = (max - min) as u32;
        parts.push(
            controls::slider("Request timeout", position, steps, move |value| {
                crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                    "gif-provider-switcher".to_string(),
                    "timeout_secs".to_string(),
                    (value as u64 + min).to_string(),
                )))
            })
            .shown(format!("{shown} s"))
            .view(theme),
        );
        parts.push(form::note(
            theme,
            "How long the picker waits for a GIF provider before showing an error.",
        ));
        parts.push(
            controls::action(
                theme,
                "Clear saved GIF provider",
                controls::Kind::Danger,
                Some(crate::app::settings(SettingsEvent::Plugins(
                    Event::ClearGifProvider,
                ))),
            )
            .into(),
        );
        parts
    }
}
