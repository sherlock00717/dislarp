use super::*;

impl<'a> Page<'a> {
    pub(super) fn message_logger_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let mut parts = vec![form::heading(theme, "Logging")];
        let settings = dislarp_core::message_logger::settings();
        parts.push(form::note(
            theme,
            format!(
                "Keeps deleted messages and earlier edits in memory on this device only. Nothing is sent off this device. Holds at most {} messages until Dislarp closes or you clear the log. Kept now: {}.",
                dislarp_core::message_logger::CAP,
                dislarp_core::message_logger::len()
            ),
        ));
        for (setting, label, description) in [
            (
                "keep_deleted",
                "Keep deleted messages",
                "Show deleted messages in the chat.",
            ),
            (
                "keep_edits",
                "Keep edit history",
                "Keep each earlier wording of edited messages.",
            ),
            (
                "log_deleted_attachments",
                "Mark attachments removed by edits",
                "Show attachments an edit removed.",
            ),
            (
                "inline_edits",
                "Show earlier wordings inline",
                "Display earlier wordings directly under the current text.",
            ),
            (
                "collapse",
                "Collapse kept deleted messages",
                "Fold several deleted messages into one line.",
            ),
            (
                "ignore_bots",
                "Ignore bots",
                "Leave bot messages out of the log.",
            ),
            (
                "ignore_own",
                "Ignore your own messages",
                "Do not log messages sent by this account.",
            ),
            (
                "delete_style",
                "Use a red overlay for deleted messages",
                "Highlight deletions with a red overlay instead of red text.",
            ),
        ] {
            let value = match setting {
                "keep_deleted" => settings.keep_deleted,
                "keep_edits" => settings.keep_edits,
                "log_deleted_attachments" => settings.log_deleted_attachments,
                "inline_edits" => settings.inline_edits,
                "collapse" => settings.collapse,
                "ignore_bots" => settings.ignore_bots,
                "ignore_own" => settings.ignore_own,
                _ => settings.delete_style == dislarp_core::message_logger::DeleteStyle::Overlay,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::MessageLoggerSetting(setting.to_string(), !value),
                    ))),
                )
                .description(description.to_string())
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Ignored IDs"));
        for (which, label, values, helper) in [
            (
                "people",
                "Ignored people (IDs)",
                &settings.ignore_people,
                "Right-click a person → Copy ID. IDs may be separated by commas or newlines.",
            ),
            (
                "channels",
                "Ignored channels (IDs)",
                &settings.ignore_channels,
                "Right-click a channel → Copy ID. Ignore the channel or its parent category.",
            ),
            (
                "servers",
                "Ignored servers (IDs)",
                &settings.ignore_servers,
                "Right-click a server → Copy ID.",
            ),
        ] {
            let joined = values.join(", ");
            let which = which.to_string();
            parts.push(
                plugin_field(theme, format!("plugin-logger-{which}"), label, &joined)
                    .on_input(move |value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::MessageLoggerList(
                            which.clone(),
                            value,
                        )))
                    })
                    .into(),
            );
            parts.push(form::note(theme, helper));
        }
        parts.push(form::heading(theme, "Clear one channel or message"));
        for (which, label, value, helper) in [
            (
                "channel",
                "Channel ID to clear",
                self.s.logger_clear_channel.clone(),
                "Right-click a channel → Copy ID.",
            ),
            (
                "message",
                "Message ID to clear",
                self.s.logger_clear_message.clone(),
                "Right-click a message → Copy ID.",
            ),
        ] {
            let which = which.to_string();
            parts.push(
                plugin_field(theme, format!("plugin-logger-clear-{which}"), label, &value)
                    .on_input(move |value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::LoggerClearDraft(
                            which.clone(),
                            value,
                        )))
                    })
                    .into(),
            );
            parts.push(form::note(theme, helper));
        }
        parts.push(
            row![
                controls::action(
                    theme,
                    "Clear channel",
                    controls::Kind::Plain,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::ClearLoggerChannel(self.s.logger_clear_channel.clone())
                    ))),
                ),
                controls::action(
                    theme,
                    "Clear message",
                    controls::Kind::Plain,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::ClearLoggerMessage(self.s.logger_clear_message.clone())
                    ))),
                ),
                controls::action(
                    theme,
                    "Clear kept messages",
                    controls::Kind::Danger,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::ClearMessageLogger
                    ))),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
        parts
    }
}
