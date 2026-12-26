use super::*;

impl<'a> Page<'a> {
    pub(super) fn better_chat_names_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::chat_names::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![];
        for (setting, label, description) in [
            (
                "capitalise",
                "Capitalise words",
                "Capitalise words in displayed names.",
            ),
            (
                "remove_dashes",
                "Remove dashes and underscores",
                "Replace dashes and underscores with spaces.",
            ),
            (
                "remove_emojis",
                "Remove emojis",
                "Remove emojis from displayed names.",
            ),
            (
                "patch_unrestricted",
                "Patch unrestricted channels",
                "Tidy names in channels where nicknames are hidden.",
            ),
        ] {
            let value = match setting {
                "capitalise" => settings.capitalise,
                "remove_dashes" => settings.remove_dashes,
                "remove_emojis" => settings.remove_emojis,
                _ => settings.patch_unrestricted,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::PluginSetting(
                            "better-chat-names".to_string(),
                            setting.to_string(),
                            (!value).to_string(),
                        ),
                    ))),
                )
                .description(description.to_string())
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Capitalisation overrides"));
        parts.push(
            plugin_field(
                theme,
                "plugin-chat-names-overrides",
                "Comma-separated words with fixed case",
                &settings.capital_overrides,
            )
            .on_input(move |value| {
                crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                    "better-chat-names".to_string(),
                    "capital_overrides".to_string(),
                    value,
                )))
            })
            .into(),
        );
        parts
    }
}
