use super::*;

impl<'a> Page<'a> {
    pub(super) fn fake_nitro_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::plugins::fake_nitro::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![];
        for (setting, label, description) in [
            (
                "enable_emoji_bypass",
                "Enable Emoji Bypass",
                "Allows sending fake emojis (also bypasses missing permission to use custom emojis in chat).",
            ),
            (
                "transform_emojis",
                "Transform Emojis",
                "Renders received fake emoji links as emoji.",
            ),
            (
                "enable_sticker_bypass",
                "Enable Sticker Bypass",
                "Allows sending fake stickers (also bypasses missing permission to use stickers in chat).",
            ),
            (
                "transform_stickers",
                "Transform Stickers",
                "Renders received fake sticker links as stickers.",
            ),
            (
                "transform_compound_sentence",
                "Transform Compound Sentence",
                "Also transforms messages that contain more than the fake emoji or sticker.",
            ),
            (
                "enable_stream_quality_bypass",
                "Enable Stream Quality Bypass",
                "Allows streaming in Nitro quality.",
            ),
            (
                "use_hyper_links",
                "Use HyperLinks",
                "Sends [text](url) instead of a bare URL.",
            ),
            (
                "disable_embed_permission_check",
                "Disable Embed Permission Check",
                "Suppresses the confirmation for sending a link without Embed Links permission.",
            ),
        ] {
            let value = match setting {
                "enable_emoji_bypass" => settings.enable_emoji_bypass,
                "transform_emojis" => settings.transform_emojis,
                "enable_sticker_bypass" => settings.enable_sticker_bypass,
                "transform_stickers" => settings.transform_stickers,
                "transform_compound_sentence" => settings.transform_compound_sentence,
                "enable_stream_quality_bypass" => settings.enable_stream_quality_bypass,
                "use_hyper_links" => settings.use_hyper_links,
                _ => settings.disable_embed_permission_check,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::PluginSetting(
                            "fake-nitro".to_string(),
                            setting.to_string(),
                            (!value).to_string(),
                        ),
                    ))),
                )
                .description(description)
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Media sizes"));
        let sizes = dislarp_core::plugins::fake_nitro::MEDIA_SIZES;
        for (setting, label, value) in [
            ("emoji_size", "Emoji Size", settings.emoji_size()),
            ("sticker_size", "Sticker Size", settings.sticker_size()),
        ] {
            let current = sizes.iter().position(|&size| size == value).unwrap_or(0);
            let field = setting.to_string();
            parts.push(form::heading(
                theme,
                format!("{label}: {} px", sizes[current]),
            ));
            parts.push(controls::choices_within(
                theme,
                &FAKE_NITRO_SIZE_LABELS,
                current,
                560.0,
                move |index| {
                    crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                        "fake-nitro".to_string(),
                        field.clone(),
                        sizes[index].to_string(),
                    )))
                },
            ));
        }
        parts.push(form::heading(theme, "HyperLink Text"));
        parts.push(
            plugin_field(
                theme,
                "plugin-fake-nitro-link-text",
                "Text for links; {{NAME}} becomes the emoji or sticker name",
                &settings.hyper_link_text,
            )
            .on_input(move |value| {
                crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                    "fake-nitro".to_string(),
                    "hyper_link_text".to_string(),
                    value,
                )))
            })
            .into(),
        );
        parts.push(form::note(
            theme,
            "Used while Use HyperLinks is on; {{NAME}} is replaced with the emoji or sticker's name.",
        ));
        parts
    }
}
