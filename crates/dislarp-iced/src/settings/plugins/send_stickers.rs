use super::*;

impl<'a> Page<'a> {
    pub(super) fn send_stickers_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::send_stickers_as_links::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![];
        for (setting, label, description) in [
            (
                "send_directly",
                "Send links directly",
                "Send the sticker link as your message instead of uploading the sticker.",
            ),
            (
                "ignore_embed_permissions",
                "Ignore embed permissions",
                "Send sticker links even without Embed Links permission.",
            ),
            (
                "should_send_animated_stickers",
                "Send animated stickers as links",
                "Also turn animated stickers into links.",
            ),
            (
                "should_highlight_animated",
                "Highlight animated stickers",
                "Wrap animated sticker links in a highlight.",
            ),
        ] {
            let value = match setting {
                "send_directly" => settings.send_directly,
                "ignore_embed_permissions" => settings.ignore_embed_permissions,
                "should_highlight_animated" => settings.should_highlight_animated,
                _ => settings.should_send_animated_stickers,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::SendStickersAsLinksSetting(setting.to_string(), !value),
                    ))),
                )
                .description(description.to_string())
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Sticker size"));
        let size = dislarp_core::send_stickers_as_links::snap_sticker_size(settings.sticker_size);
        parts.push(
            controls::slider("Sticker size", size, 160, move |value| {
                crate::app::settings(SettingsEvent::Plugins(
                    Event::SendStickersAsLinksStickerSize(value),
                ))
            })
            .marks(vec![
                (80, "80 px".to_string()),
                (100, "100 px".to_string()),
                (128, "128 px".to_string()),
                (160, "160 px".to_string()),
            ])
            .shown(format!("{size} px"))
            .view(theme),
        );
        parts.push(form::note(
            theme,
            "Links request the sticker at 80, 100, 128 or 160 px.",
        ));
        parts
    }
}
