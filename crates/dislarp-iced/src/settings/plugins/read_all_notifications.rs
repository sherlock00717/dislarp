use super::*;

impl<'a> Page<'a> {
    pub(super) fn read_all_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::read_all_notifications::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![];
        for (setting, label) in [
            ("add_clear_button", "Add a Clear button to Mentions"),
            ("confirm_clear", "Ask before clearing reads"),
            ("batch_guilds", "Left-click marks unread servers read"),
            (
                "batch_muted",
                "Left-click marks every server read (including muted)",
            ),
            ("batch_dms", "Left-click also marks unread DMs read"),
        ] {
            let value = match setting {
                "add_clear_button" => settings.add_clear_button,
                "confirm_clear" => settings.confirm_clear,
                "batch_guilds" => settings.batch_guilds,
                "batch_muted" => settings.batch_muted,
                _ => settings.batch_dms,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::PluginSetting(
                            "read-all-notifications-button".to_string(),
                            setting.to_string(),
                            (!value).to_string(),
                        ),
                    ))),
                )
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Servers to skip"));
        let blacklist = settings.blacklist.join(", ");
        parts.push(
            plugin_field(
                theme,
                "plugin-read-all-blacklist",
                "Server IDs, comma-separated",
                &blacklist,
            )
            .on_input(move |value| {
                crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                    "read-all-notifications-button".to_string(),
                    "blacklist".to_string(),
                    value,
                )))
            })
            .into(),
        );
        parts.push(form::note(
            theme,
            "Blacklisted servers are skipped by bulk reads.",
        ));
        parts
    }
}
