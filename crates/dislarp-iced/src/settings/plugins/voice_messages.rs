use super::*;

impl<'a> Page<'a> {
    pub(super) fn voice_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::voice_messages::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![form::note(
            theme,
            "Record from your microphone and send the recording to Discord as a voice message. Audio stays in memory until you press Send, then only the recording and waveform go to Discord; nothing is saved to disk. Noise suppression is on by default; noise suppression and the maximum length are saved in layout.json on this device.",
        )];
        parts.push(
            switch(
                "Noise suppression".to_string(),
                settings.noise_suppression,
                Some(crate::app::settings(SettingsEvent::Plugins(
                    Event::VoiceMessagesSetting(
                        "noise_suppression".to_string(),
                        !settings.noise_suppression,
                    ),
                ))),
            )
            .description("Reduce background noise while recording.".to_string())
            .view(self.cx.look),
        );
        parts.push(
            switch(
                "Echo cancellation".to_string(),
                settings.echo_cancellation,
                Some(crate::app::settings(SettingsEvent::Plugins(
                    Event::VoiceMessagesSetting(
                        "echo_cancellation".to_string(),
                        !settings.echo_cancellation,
                    ),
                ))),
            )
            .description(
                "Saved for upstream compatibility; this build leaves echo cancellation to your system's audio stack."
                    .to_string(),
            )
            .view(self.cx.look),
        );
        parts.push(form::heading(theme, "Maximum length"));
        parts.push(
            plugin_field(
                theme,
                "plugin-voice-max-duration",
                "0 = no limit, otherwise 5-600 seconds",
                &settings.max_duration_secs.to_string(),
            )
            .on_input(|value| {
                crate::app::settings(SettingsEvent::Plugins(Event::VoiceMessageMaxDuration(
                    value,
                )))
            })
            .into(),
        );
        parts.push(form::note(
            theme,
            "0 means no limit; values 1-4 and above 600 are refused with a note. A recording is previewed with its duration and waveform before Send; Cancel or closing discards it.",
        ));
        parts.push(
            controls::action(
                theme,
                "Clear saved voice message settings",
                controls::Kind::Danger,
                Some(crate::app::settings(SettingsEvent::Plugins(
                    Event::ClearVoiceMessages,
                ))),
            )
            .into(),
        );
        parts
    }
}
