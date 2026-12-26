use super::*;

impl<'a> Page<'a> {
    pub(super) fn embed_more_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::extra_images::settings();
        vec![
            switch(
                "Show the extension badge".to_string(),
                settings.enable_format_extension,
                Some(crate::app::settings(SettingsEvent::Plugins(
                    Event::PluginSetting(
                        "embed-more-images".to_string(),
                        "enable_format_extension".to_string(),
                        (!settings.enable_format_extension).to_string(),
                    ),
                ))),
            )
            .description("Show a small badge with the image's file extension.".to_string())
            .view(self.cx.look),
            form::note(
                theme,
                "Local extension matching; AVIF previews decode through Dislarp's bundled decoder.",
            ),
        ]
    }
}
