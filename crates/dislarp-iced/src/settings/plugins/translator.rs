use super::*;

impl<'a> Page<'a> {
    pub(super) fn translator_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::translator::settings();
        let advanced_open = self.s.plugin_advanced.contains("translator");
        let mut parts: Vec<Element<'a, Message>> = vec![];
        parts.push(form::note(
            theme,
            "Text is sent when you press Translate, use Translate in a message's menu, use an outgoing $fr/$de/$es/$jp prefix, turn on translate-on-send/Auto for a channel, or use a $xx search prefix. Outgoing translation appends the original as a quote or spoiler when chosen. Incoming Auto is off by default, skips code blocks and URLs, and sends at most 10 messages and 5000 characters per minute. Translations show under the message; the cache holds at most 50 texts in memory until Dislarp closes or you clear it. Settings are saved in layout.json on this device.",
        ));
        parts.push(form::heading(theme, "Engine"));
        let labels: Vec<&'static str> = dislarp_core::translator::Engine::ALL
            .iter()
            .map(|engine| engine.label())
            .collect();
        let current = dislarp_core::translator::Engine::ALL
            .iter()
            .position(|engine| *engine == settings.engine)
            .unwrap_or(0);
        parts.push(controls::choices_within(
            theme,
            &labels,
            current,
            560.0,
            move |index| {
                let engine = dislarp_core::translator::Engine::ALL[index];
                crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                    "engine".into(),
                    engine.id().to_string(),
                )))
            },
        ));
        parts.push(form::note(
            theme,
            "Google needs no key. DeepSeek and OpenAI-compatible need your own key; LibreTranslate needs its endpoint, and OpenAI-compatible accepts an optional endpoint override.",
        ));
        if advanced_plugin("translator") {
            parts.push(
                controls::action(
                    theme,
                    if advanced_open {
                        "Hide advanced settings"
                    } else {
                        "Advanced settings"
                    },
                    controls::Kind::Ghost,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::TogglePluginAdvanced("translator".into()),
                    ))),
                )
                .into(),
            );
        }
        if advanced_open {
            parts.push(form::heading(theme, "Backup engine"));
            let mut backup_labels: Vec<&'static str> = vec!["No backup"];
            let mut backup_ids: Vec<&'static str> = vec!["----"];
            for engine in dislarp_core::translator::Engine::ALL {
                if engine != settings.engine {
                    backup_labels.push(engine.label());
                    backup_ids.push(engine.id());
                }
            }
            let backup_current = match settings.backup_engine {
                Some(engine) => backup_labels
                    .iter()
                    .position(|label| *label == engine.label())
                    .unwrap_or(0),
                None => 0,
            };
            parts.push(controls::choices(
                theme,
                &backup_labels,
                backup_current,
                move |index| {
                    crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                        "backup".into(),
                        backup_ids[index].to_string(),
                    )))
                },
            ));
            if settings.engine.needs_endpoint() {
                let placeholder = if settings.engine.requires_endpoint() {
                    "Endpoint URL (required for LibreTranslate)"
                } else {
                    "Endpoint URL (optional; empty uses OpenAI's endpoint)"
                };
                parts.push(
                    plugin_field(
                        theme,
                        "plugin-translator-endpoint",
                        placeholder,
                        &settings.endpoint,
                    )
                    .on_input(|value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                            "endpoint".into(),
                            value,
                        )))
                    })
                    .into(),
                );
            }
            if settings.engine != dislarp_core::translator::Engine::Google {
                let placeholder = if settings.engine.needs_key() {
                    "API key (required for this engine)"
                } else {
                    "API key (optional override)"
                };
                parts.push(
                    plugin_field(
                        theme,
                        "plugin-translator-api-key",
                        placeholder,
                        &settings.api_key,
                    )
                    .on_input(|value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                            "api_key".into(),
                            value,
                        )))
                    })
                    .into(),
                );
            }
            if settings.engine == dislarp_core::translator::Engine::Microsoft {
                parts.push(
                    plugin_field(
                        theme,
                        "plugin-translator-region",
                        "Microsoft region (global or e.g. westus2)",
                        &settings.region,
                    )
                    .on_input(|value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                            "region".into(),
                            value,
                        )))
                    })
                    .into(),
                );
            }
            if settings.engine == dislarp_core::translator::Engine::DeepL {
                parts.push(
                    switch(
                        "Use DeepL's paid endpoint".to_string(),
                        settings.deepl_paid,
                        Some(crate::app::settings(SettingsEvent::Plugins(
                            Event::TranslatorField(
                                "deepl_paid".into(),
                                (!settings.deepl_paid).to_string(),
                            ),
                        ))),
                    )
                    .description("Free by default; enable to use api.deepl.com.".to_string())
                    .view(self.cx.look),
                );
            }
            if settings.engine == dislarp_core::translator::Engine::OpenAICompatible {
                parts.push(
                    plugin_field(
                        theme,
                        "plugin-translator-openai-model",
                        "OpenAI model (blank uses the engine default)",
                        &settings.openai_model,
                    )
                    .on_input(|value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                            "openai_model".into(),
                            value,
                        )))
                    })
                    .into(),
                );
            }
        }
        parts.push(form::heading(theme, "Languages"));
        for (which, label, value) in [
            (
                "source",
                "Source language (or auto)",
                settings.source_language.clone(),
            ),
            (
                "target",
                "Target language (or $discord)",
                settings.target_language.clone(),
            ),
        ] {
            let which = which.to_string();
            parts.push(
                plugin_field(theme, format!("plugin-translator-{which}"), label, &value)
                    .on_input(move |value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                            which.clone(),
                            value,
                        )))
                    })
                    .into(),
            );
        }
        for (which, label, description, value) in [
            (
                "send_original",
                "Also send the original message",
                "Outgoing translations quote or spoiler the original when this is on.",
                settings.send_original,
            ),
            (
                "use_spoiler_in_original",
                "Use spoilers instead of a quote for the original",
                "Hide the original behind a spoiler.",
                settings.use_spoiler_in_original,
            ),
            (
                "show_original",
                "Show the original with a translation",
                "Show the source text beside its translation.",
                settings.show_original,
            ),
            (
                "use_per_chat",
                "Per-chat translation toggle",
                "Remember whether automatic translation is on for each chat.",
                settings.use_per_chat,
            ),
            (
                "add_translate_button",
                "Show the composer translate button",
                "Adds a Translate button to the message composer.",
                settings.add_translate_button,
            ),
            (
                "add_quick_translate_button",
                "Show the quick translate button on messages",
                "Shows a quick Translate button when hovering over a message.",
                settings.add_quick_translate_button,
            ),
        ] {
            let which = which.to_string();
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::TranslatorField(which, (!value).to_string()),
                    ))),
                )
                .description(description.to_string())
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Limits and prefixes"));
        for (which, label, value) in [
            (
                "timeout",
                "Timeout seconds (1-60)",
                settings.timeout_secs.to_string(),
            ),
            (
                "max_chars",
                "Max text characters (1-5000)",
                settings.max_chars.to_string(),
            ),
        ] {
            let which = which.to_string();
            parts.push(
                plugin_field(theme, format!("plugin-translator-{which}"), label, &value)
                    .on_input(move |value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                            which.clone(),
                            value,
                        )))
                    })
                    .into(),
            );
        }
        for (which, label, value) in [
            (
                "prefixes",
                "Outgoing prefixes (e.g. $fr=fr, $de=de, $es=es, $jp=ja)",
                dislarp_core::translator::format_prefix_list(&settings.prefixes),
            ),
            (
                "exceptions",
                "Exception starts (e.g. !)",
                settings.exceptions.join(", "),
            ),
        ] {
            let which = which.to_string();
            parts.push(
                plugin_field(theme, format!("plugin-translator-{which}"), label, &value)
                    .on_input(move |value| {
                        crate::app::settings(SettingsEvent::Plugins(Event::TranslatorField(
                            which.clone(),
                            value,
                        )))
                    })
                    .into(),
            );
        }
        parts.push(form::heading(theme, "Cache"));
        parts.push(form::note(
            theme,
            format!(
                "Translation cache on this device: {} of {} entries (memory only).",
                dislarp_core::translator::cache_len(),
                dislarp_core::translator::CACHE_CAP
            ),
        ));
        parts.push(
            controls::action(
                theme,
                "Clear translation cache",
                controls::Kind::Danger,
                Some(crate::app::settings(SettingsEvent::Plugins(
                    Event::ClearTranslatorCache,
                ))),
            )
            .into(),
        );
        let server_scope = self.s.translator_language_scope == "server";
        parts.push(form::heading(theme, "Per-channel and per-server languages"));
        parts.push(form::note(
            theme,
            "A channel or server id with its source (auto if empty) and target. Server entries apply to the server's channels that have no channel entry of their own. Auto is off by default; turn it on to translate new incoming messages in that channel (or server) and outgoing messages sent there (unless a message starts with !). Results and errors show under each message. Code blocks and URLs are never sent by incoming Auto; at most 10 messages and 5000 characters per minute.",
        ));
        parts.push(controls::choices(
            theme,
            &["Channel", "Server"],
            if server_scope { 1 } else { 0 },
            move |index| {
                crate::app::settings(SettingsEvent::Plugins(Event::TranslatorChannelField(
                    "scope".into(),
                    if index == 0 { "channel" } else { "server" }.to_string(),
                )))
            },
        ));
        for (channel, lang) in &settings.channel_languages {
            let channel_id = channel.clone();
            parts.push(
                row![
                    text(format!("{} -> {} ({})", lang.source, lang.target, channel))
                        .size(13)
                        .color(theme.text)
                        .width(Length::Fill),
                    controls::action(
                        theme,
                        if lang.auto { "Auto: on" } else { "Auto: off" },
                        controls::Kind::Ghost,
                        Some(crate::app::settings(SettingsEvent::Plugins(
                            Event::ToggleTranslatorAuto(channel_id.clone(), !lang.auto)
                        ))),
                    )
                    .small(),
                    controls::action(
                        theme,
                        "Remove",
                        controls::Kind::Danger,
                        Some(crate::app::settings(SettingsEvent::Plugins(
                            Event::RemoveTranslatorChannel(channel_id)
                        ))),
                    )
                    .small(),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        for (server, lang) in &settings.guild_languages {
            let server_id = server.clone();
            parts.push(
                row![
                    text(format!(
                        "{} -> {} (server {})",
                        lang.source, lang.target, server
                    ))
                    .size(13)
                    .color(theme.text)
                    .width(Length::Fill),
                    controls::action(
                        theme,
                        if lang.auto { "Auto: on" } else { "Auto: off" },
                        controls::Kind::Ghost,
                        Some(crate::app::settings(SettingsEvent::Plugins(
                            Event::ToggleTranslatorAuto(server_id.clone(), !lang.auto)
                        ))),
                    )
                    .small(),
                    controls::action(
                        theme,
                        "Remove",
                        controls::Kind::Danger,
                        Some(crate::app::settings(SettingsEvent::Plugins(
                            Event::RemoveTranslatorServer(server_id)
                        ))),
                    )
                    .small(),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        let id_placeholder = if server_scope {
            "Server id"
        } else {
            "Channel id"
        };
        for (placeholder, value, which) in [
            (id_placeholder, &self.s.translator_channel_id, "channel"),
            ("Source (auto)", &self.s.translator_channel_source, "source"),
            (
                "Target (e.g. en)",
                &self.s.translator_channel_target,
                "target",
            ),
        ] {
            let which = which.to_string();
            parts.push(
                plugin_field(
                    theme,
                    format!("plugin-translator-channel-{which}"),
                    placeholder,
                    value,
                )
                .on_input(move |value| {
                    crate::app::settings(SettingsEvent::Plugins(Event::TranslatorChannelField(
                        which.clone(),
                        value,
                    )))
                })
                .into(),
            );
        }
        parts.push(
            controls::action(
                theme,
                if server_scope {
                    "Add server languages"
                } else {
                    "Add channel languages"
                },
                controls::Kind::Plain,
                Some(crate::app::settings(SettingsEvent::Plugins(
                    Event::AddTranslatorChannel,
                ))),
            )
            .into(),
        );
        parts.push(form::heading(theme, "Translate a message"));
        parts.push(
            plugin_field(
                theme,
                "plugin-translator-text",
                "Text to translate",
                &self.s.plugin_translate_input,
            )
            .on_input(|value| {
                crate::app::settings(SettingsEvent::Plugins(Event::TranslatorInput(value)))
            })
            .into(),
        );
        parts.push(
            controls::action(
                theme,
                "Translate",
                controls::Kind::Primary,
                Some(crate::app::settings(SettingsEvent::Plugins(
                    Event::TranslateSubmit,
                ))),
            )
            .into(),
        );
        if self.s.plugin_translate_input.trim().is_empty() {
            parts.push(form::note(theme, "Type some text to translate."));
        }
        if let Some(error) = &self.s.plugin_translate_error {
            parts.push(form::note_in(error.clone(), theme.danger_text));
        }
        if let Some(result) = &self.s.plugin_translate_result {
            parts.push(
                row![
                    text(format!("Translation: {result}"))
                        .size(14)
                        .color(theme.text)
                        .width(Length::Fill),
                    controls::action(
                        theme,
                        "Copy",
                        controls::Kind::Ghost,
                        Some(crate::app::settings(SettingsEvent::Plugins(
                            Event::TranslatorCopyResult
                        ))),
                    )
                    .small(),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        parts
    }
}
