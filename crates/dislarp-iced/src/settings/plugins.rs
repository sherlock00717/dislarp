//! Settings > Plugins: the built-in plugins and any imported packs, with
//! toggles. Plugins are data-only in v1: enabling records state and runs
//! the plugin's hooks where implemented; no downloaded code is ever run.
//!
//! Imported packs are untrusted data: they go through a preview + confirm
//! step before install, and are limited to theme/keybind content (Ui
//! permission) only.

use dislarp_core::plugins::{MAX_PACK_BYTES, PluginClass, register_builtins, sanitize_field};
use iced::{
    Element, Task,
    widget::{button, column, row, text, text_input},
};

use super::{Event as SettingsEvent, Page, Settings};
use crate::{
    app::Message,
    ctx::Cx,
    form::{self, switch},
};

#[derive(Clone, Debug)]
pub enum Event {
    Toggle(String, bool),
    /// The risky-plugin warning dialog's answers.
    RiskyConfirm,
    RiskyCancel,
    /// The privacy-plugin consent dialog's answers.
    PrivacyConfirm,
    PrivacyCancel,
    /// A Message Logger ignore-list field changed.
    MessageLoggerList(String, String),
    /// Clear the Message Logger's kept messages.
    ClearMessageLogger,
    /// A Translator settings field changed.
    TranslatorField(String, String),
    /// The text typed into Translator's explicit translate box.
    TranslatorInput(String),
    /// Translate the typed text now (the person pressed Translate).
    TranslateSubmit,
    /// The result of a translation request.
    TranslateDone(Result<String, String>),
    /// Clear Translator's in-memory cache.
    ClearTranslatorCache,
    /// A per-channel language draft field changed ("channel", "source",
    /// or "target").
    TranslatorChannelField(String, String),
    /// Save the channel id and languages in the draft fields.
    AddTranslatorChannel,
    /// Remove a channel's saved languages, by channel id.
    RemoveTranslatorChannel(String),
    ToggleTranslatorAuto(String, bool),
    /// Choose the GIF Provider Switcher's provider ("discord", "tenor" or
    /// "giphy").
    GifProviderUse(String),
    /// A GIF Provider Switcher settings field changed.
    GifProviderField(String, String),
    /// Clear the saved GIF Provider Switcher key, choice and timeout.
    ClearGifProvider,
    /// Voice Messages maximum length field changed.
    VoiceMessageMaxDuration(String),
    /// Clear the saved Voice Messages settings.
    ClearVoiceMessages,
    MessageLoggerSetting(String, bool),
    SendStickersAsLinksSetting(String, bool),
    SendStickersAsLinksStickerSize(u32),
    ImportFile,
    FileChosen(Option<String>),
    ImportPath(String),
    LoadPath,
    ImportPaste(String),
    /// Fetch the online plugin-pack index over HTTPS.
    FetchIndex,
    /// The online index request's answer.
    IndexLoaded(Result<Vec<dislarp_core::plugins::PluginPackIndexEntry>, String>),
    /// Fetch one index entry's pack, after its SHA-256 is checked.
    FetchEntry(dislarp_core::plugins::PluginPackIndexEntry),
    /// One online pack's download result.
    EntryFetched(
        dislarp_core::plugins::PluginPackIndexEntry,
        Result<Vec<u8>, String>,
    ),
    PreviewConfirm,
    PreviewCancel,
    RemovePack(String),
}

/// A Message Logger switch's new value, as the settings to set.
fn message_logger_setting(
    setting: &str,
    on: bool,
) -> Option<dislarp_core::message_logger::Settings> {
    let mut settings = dislarp_core::message_logger::settings();
    match setting {
        "keep_deleted" => settings.keep_deleted = on,
        "keep_edits" => settings.keep_edits = on,
        "collapse" => settings.collapse = on,
        "ignore_bots" => settings.ignore_bots = on,
        "ignore_own" => settings.ignore_own = on,
        _ => return None,
    }
    Some(settings)
}

/// A Send Stickers As Links switch's new value, as the settings to set.
fn send_stickers_as_links_setting(
    setting: &str,
    on: bool,
) -> Option<dislarp_core::send_stickers_as_links::Settings> {
    let mut settings = dislarp_core::send_stickers_as_links::settings();
    match setting {
        "send_directly" => settings.send_directly = on,
        "ignore_embed_permissions" => settings.ignore_embed_permissions = on,
        "should_send_animated_stickers" => settings.should_send_animated_stickers = on,
        "should_highlight_animated" => settings.should_highlight_animated = on,
        _ => return None,
    }
    Some(settings)
}

impl Settings {
    pub(in crate::settings) fn plugins_event(
        &mut self,
        event: Event,
        cx: &mut Cx<'_>,
    ) -> Task<Message> {
        // Ensure built-ins are registered on the shared registry (idempotent).
        if cx.plugins.list().is_empty() {
            register_builtins(cx.plugins);
            cx.plugins.restore_packs();
        }
        match event {
            Event::Toggle(id, on) => {
                // A Risky plugin needs the warning dialog first: never enable
                // it silently. Its answer acknowledges, then enables.
                if on {
                    let class = cx
                        .plugins
                        .list()
                        .iter()
                        .find(|m| m.id == id)
                        .map(|m| m.class);
                    if class == Some(PluginClass::Risky) && !cx.plugins.is_risky_acknowledged(&id) {
                        self.plugin_risky_pending = Some(id);
                        cx.touch();
                        return Task::none();
                    }
                    if class == Some(PluginClass::Privacy) {
                        self.plugin_privacy_pending = Some(id);
                        cx.touch();
                        return Task::none();
                    }
                }
                if id == "clear-urls" {
                    cx.dispatch(dislarp_core::application::Action::StripTracking(on));
                }
                if on {
                    if let Err(e) = cx.plugins.enable(&id) {
                        tracing::warn!(%e, plugin = %id, "plugin enable failed");
                        self.plugin_import_error = Some(e);
                    }
                } else if let Err(e) = cx.plugins.disable(&id) {
                    tracing::warn!(%e, plugin = %id, "plugin disable failed");
                }
                crate::plugins::send_stickers_as_links_from_plugins(cx.plugins);
                crate::plugins::translator_from_plugins(cx.plugins);
                crate::plugins::gif_provider_from_plugins(cx.plugins);
                crate::plugins::voice_messages_from_plugins(cx.plugins);
                crate::plugins::display_plugins_from_registry(cx.plugins);
                if id == "message-logger" {
                    let settings = dislarp_core::message_logger::settings();
                    cx.layout.message_logger = Some(settings.clone());
                    cx.keep("message_logger", &settings);
                }
            }
            Event::PrivacyConfirm => {
                if let Some(id) = self.plugin_privacy_pending.take() {
                    if let Err(e) = cx.plugins.enable(&id) {
                        tracing::warn!(%e, plugin = %id, "plugin enable failed");
                        self.plugin_import_error = Some(e);
                    } else {
                        self.plugin_import_error = None;
                        crate::plugins::translator_from_plugins(cx.plugins);
                        crate::plugins::gif_provider_from_plugins(cx.plugins);
                        crate::plugins::voice_messages_from_plugins(cx.plugins);
                        if id == "message-logger" {
                            let settings = dislarp_core::message_logger::settings();
                            cx.layout.message_logger = Some(settings.clone());
                            cx.keep("message_logger", &settings);
                        }
                    }
                }
            }
            Event::PrivacyCancel => {
                self.plugin_privacy_pending = None;
            }
            Event::RiskyConfirm => {
                if let Some(id) = self.plugin_risky_pending.take() {
                    if let Err(e) = cx.plugins.acknowledge_risky(&id) {
                        self.plugin_import_error = Some(e);
                    } else if let Err(e) = cx.plugins.enable(&id) {
                        tracing::warn!(%e, plugin = %id, "plugin enable failed");
                        self.plugin_import_error = Some(e);
                    } else {
                        self.plugin_import_error = None;
                        crate::plugins::send_stickers_as_links_from_plugins(cx.plugins);
                    }
                }
            }
            Event::RiskyCancel => {
                self.plugin_risky_pending = None;
            }
            Event::MessageLoggerSetting(setting, on) => {
                if let Some(settings) = message_logger_setting(&setting, on) {
                    dislarp_core::message_logger::set(settings.clone());
                    cx.layout.message_logger = Some(settings.clone());
                    cx.keep("message_logger", &settings);
                }
            }
            Event::MessageLoggerList(which, value) => {
                let ids = dislarp_core::message_logger::Settings::ids(&value);
                let mut settings = dislarp_core::message_logger::settings();
                match which.as_str() {
                    "people" => settings.ignore_people = ids,
                    "channels" => settings.ignore_channels = ids,
                    "servers" => settings.ignore_servers = ids,
                    _ => {}
                }
                dislarp_core::message_logger::set(settings.clone());
                cx.layout.message_logger = Some(settings.clone());
                cx.keep("message_logger", &settings);
            }
            Event::ClearMessageLogger => {
                dislarp_core::message_logger::clear();
                self.plugin_note = Some("Cleared the Message Logger's kept messages.".to_string());
            }
            Event::TranslatorField(which, value) => {
                let mut settings = dislarp_core::translator::settings();
                match which.as_str() {
                    "endpoint" => settings.endpoint = value.trim().to_string(),
                    "api_key" => settings.api_key = value.trim().to_string(),
                    "source" => settings.source_language = value.trim().to_string(),
                    "target" => settings.target_language = value.trim().to_string(),
                    "timeout" => match value.trim().parse::<u64>() {
                        Ok(seconds)
                            if (dislarp_core::translator::MIN_TIMEOUT_SECS
                                ..=dislarp_core::translator::MAX_TIMEOUT_SECS)
                                .contains(&seconds) =>
                        {
                            settings.timeout_secs = seconds;
                        }
                        _ => {
                            self.plugin_note = Some(format!(
                                "Timeout must be between {} and {} seconds.",
                                dislarp_core::translator::MIN_TIMEOUT_SECS,
                                dislarp_core::translator::MAX_TIMEOUT_SECS
                            ));
                            cx.touch();
                            return Task::none();
                        }
                    },
                    "max_chars" => match value.trim().parse::<usize>() {
                        Ok(chars)
                            if (dislarp_core::translator::MIN_MAX_CHARS
                                ..=dislarp_core::translator::MAX_MAX_CHARS)
                                .contains(&chars) =>
                        {
                            settings.max_chars = chars;
                        }
                        _ => {
                            self.plugin_note = Some(format!(
                                "Maximum text length must be between {} and {} characters.",
                                dislarp_core::translator::MIN_MAX_CHARS,
                                dislarp_core::translator::MAX_MAX_CHARS
                            ));
                            cx.touch();
                            return Task::none();
                        }
                    },
                    _ => return Task::none(),
                }
                dislarp_core::translator::set(settings.clone());
                cx.layout.translator = Some(settings.clone());
                cx.keep("translator", &settings);
                self.plugin_note = None;
            }
            Event::TranslatorInput(value) => {
                self.plugin_translate_input = value;
            }
            Event::TranslateSubmit => {
                // Consent comes first: the translate box and the message
                // menu's Translate row only show while the plugin is on,
                // but a stale action must not send text either.
                if !dislarp_core::translator::enabled() {
                    self.plugin_translate_result = None;
                    self.plugin_translate_error =
                        Some("Enable the Translator plugin to translate messages.".to_string());
                    cx.touch();
                    return Task::none();
                }
                let text = self.plugin_translate_input.clone();
                let settings = dislarp_core::translator::settings();
                self.plugin_translate_result = None;
                if let Err(error) = dislarp_core::translator::prepare(&settings, &text) {
                    self.plugin_translate_error = Some(error);
                    cx.touch();
                    return Task::none();
                }
                self.plugin_translate_error = None;
                cx.touch();
                return Task::perform(
                    async move { dislarp_core::translator::translate(&text, &settings).await },
                    |result| {
                        crate::app::settings(SettingsEvent::Plugins(Event::TranslateDone(result)))
                    },
                );
            }
            Event::TranslateDone(result) => match result {
                Ok(translated) => {
                    self.plugin_translate_result = Some(translated);
                    self.plugin_translate_error = None;
                }
                Err(error) => {
                    self.plugin_translate_result = None;
                    self.plugin_translate_error = Some(error);
                }
            },
            Event::ClearTranslatorCache => {
                dislarp_core::translator::clear_cache();
                self.plugin_translate_result = None;
                self.plugin_note = Some("Cleared the translation cache.".to_string());
            }
            Event::TranslatorChannelField(which, value) => match which.as_str() {
                "channel" => self.translator_channel_id = value,
                "source" => self.translator_channel_source = value,
                "target" => self.translator_channel_target = value,
                _ => {}
            },
            Event::AddTranslatorChannel => {
                let channel = self.translator_channel_id.trim().to_string();
                let target = self.translator_channel_target.trim().to_string();
                let source = self.translator_channel_source.trim().to_string();
                if channel.is_empty() || target.is_empty() {
                    self.plugin_note =
                        Some("Enter a channel id and a target language.".to_string());
                } else {
                    let mut settings = dislarp_core::translator::settings();
                    settings.channel_languages.insert(
                        channel,
                        dislarp_core::translator::ChannelLanguage {
                            source: if source.is_empty() {
                                "auto".to_string()
                            } else {
                                source
                            },
                            target,
                            auto: false,
                        },
                    );
                    dislarp_core::translator::set(settings.clone());
                    cx.layout.translator = Some(settings.clone());
                    cx.keep("translator", &settings);
                    self.plugin_note = Some("Saved the channel's languages.".to_string());
                    self.translator_channel_id.clear();
                    self.translator_channel_target.clear();
                    self.translator_channel_source.clear();
                }
                cx.touch();
            }
            Event::ToggleTranslatorAuto(channel, on) => {
                let mut settings = dislarp_core::translator::settings();
                if let Some(entry) = settings.channel_languages.get_mut(&channel) {
                    entry.auto = on;
                    dislarp_core::translator::set(settings.clone());
                    cx.layout.translator = Some(settings);
                    cx.keep("translator", &cx.layout.translator);
                    self.plugin_note = Some(if on {
                        format!(
                            "Automatic translation is on for {channel}; new messages there are sent to your endpoint up to 10 per minute and 5000 characters per minute, and results or errors show under each message. Your provider may charge for these requests."
                        )
                    } else {
                        format!("Automatic translation is off for {channel}.")
                    });
                }
                cx.touch();
            }
            Event::RemoveTranslatorChannel(channel) => {
                let mut settings = dislarp_core::translator::settings();
                settings.channel_languages.remove(&channel);
                dislarp_core::translator::set(settings.clone());
                cx.layout.translator = Some(settings.clone());
                cx.keep("translator", &settings);
                self.plugin_note = Some("Removed the channel's languages.".to_string());
                cx.touch();
            }
            Event::GifProviderUse(provider) => {
                let Some(provider) = dislarp_core::gif_provider::Provider::from_id(&provider)
                else {
                    return Task::none();
                };
                let mut settings = dislarp_core::gif_provider::settings();
                settings.provider = provider;
                dislarp_core::gif_provider::set(settings.clone());
                cx.layout.gif_provider = Some(settings.clone());
                cx.keep("gif_provider", &settings);
                self.plugin_note = dislarp_core::gif_provider::validate(&settings).err();
                cx.touch();
            }
            Event::GifProviderField(which, value) => {
                let mut settings = dislarp_core::gif_provider::settings();
                match which.as_str() {
                    "api_key" => settings.api_key = value.trim().to_string(),
                    "timeout" => match value.trim().parse::<u64>() {
                        Ok(seconds)
                            if (dislarp_core::gif_provider::MIN_TIMEOUT_SECS
                                ..=dislarp_core::gif_provider::MAX_TIMEOUT_SECS)
                                .contains(&seconds) =>
                        {
                            settings.timeout_secs = seconds;
                        }
                        _ => {
                            self.plugin_note = Some(format!(
                                "Timeout must be between {} and {} seconds.",
                                dislarp_core::gif_provider::MIN_TIMEOUT_SECS,
                                dislarp_core::gif_provider::MAX_TIMEOUT_SECS
                            ));
                            cx.touch();
                            return Task::none();
                        }
                    },
                    _ => return Task::none(),
                }
                dislarp_core::gif_provider::set(settings.clone());
                cx.layout.gif_provider = Some(settings.clone());
                cx.keep("gif_provider", &settings);
                self.plugin_note = dislarp_core::gif_provider::validate(&settings).err();
                cx.touch();
            }
            Event::ClearGifProvider => {
                let settings = dislarp_core::gif_provider::Settings::default();
                dislarp_core::gif_provider::set(settings.clone());
                cx.layout.gif_provider = Some(settings.clone());
                cx.keep("gif_provider", &settings);
                self.plugin_note = Some("Cleared the saved GIF provider settings.".to_string());
                cx.touch();
            }
            Event::VoiceMessageMaxDuration(value) => {
                let mut settings = dislarp_core::voice_messages::settings();
                match value.trim().parse::<u64>() {
                    Ok(seconds)
                        if (dislarp_core::voice_messages::MIN_MAX_DURATION_SECS
                            ..=dislarp_core::voice_messages::MAX_MAX_DURATION_SECS)
                            .contains(&seconds) =>
                    {
                        settings.max_duration_secs = seconds;
                    }
                    _ => {
                        self.plugin_note = Some(format!(
                            "Maximum voice message length must be between {} and {} seconds.",
                            dislarp_core::voice_messages::MIN_MAX_DURATION_SECS,
                            dislarp_core::voice_messages::MAX_MAX_DURATION_SECS
                        ));
                        cx.touch();
                        return Task::none();
                    }
                }
                if let Err(error) = dislarp_core::voice_messages::set(settings) {
                    self.plugin_note = Some(error);
                    cx.touch();
                    return Task::none();
                }
                cx.layout.voice_messages = Some(settings);
                cx.keep("voice_messages", settings);
                self.plugin_note = None;
                cx.touch();
            }
            Event::ClearVoiceMessages => {
                dislarp_core::voice_messages::clear_settings();
                let settings = dislarp_core::voice_messages::settings();
                cx.layout.voice_messages = Some(settings);
                cx.keep("voice_messages", settings);
                self.plugin_note = Some("Cleared the saved voice message settings.".to_string());
                cx.touch();
            }
            Event::SendStickersAsLinksSetting(setting, on) => {
                if let Some(settings) = send_stickers_as_links_setting(&setting, on) {
                    dislarp_core::send_stickers_as_links::set(settings.clone());
                    cx.layout.send_stickers_as_links = Some(settings.clone());
                    cx.keep("send_stickers_as_links", &settings);
                }
            }
            Event::SendStickersAsLinksStickerSize(size) => {
                let mut settings = dislarp_core::send_stickers_as_links::settings();
                settings.sticker_size = size;
                dislarp_core::send_stickers_as_links::set(settings.clone());
                cx.layout.send_stickers_as_links = Some(settings.clone());
                cx.keep("send_stickers_as_links", &settings);
            }
            Event::ImportFile => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose a plugin pack")
                            .pick_file()
                            .await
                            .map(|f| f.path().to_string_lossy().into_owned())
                    },
                    |path| crate::app::settings(SettingsEvent::Plugins(Event::FileChosen(path))),
                );
            }
            Event::FileChosen(path) => {
                if let Some(p) = path {
                    self.plugin_path = p;
                    self.try_preview_path();
                }
            }
            Event::ImportPath(p) => {
                self.plugin_path = p;
            }
            Event::LoadPath => {
                self.try_preview_path();
            }
            Event::ImportPaste(s) => {
                self.plugin_paste = s;
                self.try_preview_paste();
            }
            Event::FetchIndex => {
                if self.plugin_index_loading {
                    return Task::none();
                }
                self.plugin_index_loading = true;
                self.plugin_index_error = None;
                cx.touch();
                return Task::perform(
                    dislarp_core::plugins::PluginRegistry::fetch_plugin_pack_index(),
                    |result| {
                        crate::app::settings(SettingsEvent::Plugins(Event::IndexLoaded(result)))
                    },
                );
            }
            Event::IndexLoaded(result) => {
                self.plugin_index_loading = false;
                match result {
                    Ok(entries) => {
                        self.plugin_index_entries = entries;
                        self.plugin_index_error = None;
                    }
                    Err(error) => {
                        self.plugin_index_error = Some(error);
                    }
                }
            }
            Event::FetchEntry(entry) => {
                if entry
                    .sha256
                    .as_deref()
                    .is_none_or(|sha| sha.trim().is_empty())
                {
                    self.plugin_index_error = Some(format!(
                        "Pack {} has no SHA-256 in the index; refusing to fetch an unverified pack.",
                        sanitize_field(&entry.name, 128)
                    ));
                    cx.touch();
                    return Task::none();
                }
                self.plugin_index_error = None;
                cx.touch();
                return Task::perform(
                    async move {
                        let entry = entry.clone();
                        let result =
                            dislarp_core::plugins::PluginRegistry::fetch_plugin_pack_entry(&entry)
                                .await;
                        (entry, result)
                    },
                    |(entry, result)| {
                        crate::app::settings(SettingsEvent::Plugins(Event::EntryFetched(
                            entry, result,
                        )))
                    },
                );
            }
            Event::EntryFetched(entry, result) => {
                if let Err(error) = &result {
                    self.plugin_preview = None;
                    self.plugin_index_error = Some(error.clone());
                    cx.touch();
                    return Task::none();
                }
                let Ok(bytes) = result else {
                    return Task::none();
                };
                if bytes.len() > MAX_PACK_BYTES {
                    self.plugin_preview = None;
                    self.plugin_index_error = Some(format!(
                        "plugin pack too large: {} bytes (max {})",
                        bytes.len(),
                        MAX_PACK_BYTES
                    ));
                    cx.touch();
                    return Task::none();
                }
                // Check the hash again before any parsing of the bytes.
                if let Err(error) = dislarp_core::plugins::verify_pack_sha256(
                    &entry.url,
                    &bytes,
                    entry.sha256.as_deref(),
                ) {
                    self.plugin_preview = None;
                    self.plugin_index_error = Some(error);
                    cx.touch();
                    return Task::none();
                }
                match std::str::from_utf8(&bytes) {
                    Ok(json) => match dislarp_core::plugins::parse_plugin_pack_str(json) {
                        Ok(mut pack) => {
                            pack.sha256 = entry.sha256;
                            self.plugin_preview = Some(pack);
                            self.plugin_index_error = None;
                            self.plugin_import_error = None;
                        }
                        Err(error) => {
                            self.plugin_preview = None;
                            self.plugin_index_error = Some(error);
                        }
                    },
                    Err(error) => {
                        self.plugin_preview = None;
                        self.plugin_index_error =
                            Some(format!("plugin pack is not valid UTF-8: {error}"));
                    }
                }
            }
            Event::PreviewConfirm => {
                if let Some(pack) = self.plugin_preview.take() {
                    // Register first: a pack that validation or duplicate
                    // detection refuses must not leave a half-applied theme or
                    // keybind behind.
                    if let Err(e) = cx.plugins.register_pack(pack.clone()) {
                        self.plugin_import_error = Some(e);
                        cx.touch();
                        return Task::none();
                    }
                    // Apply side effects based on kind.
                    match pack.kind {
                        dislarp_core::plugins::PackKind::Theme => {
                            if let Some(t) = &pack.theme {
                                // Build a Custom theme.
                                let base = dislarp_core::theme::find(&t.base)
                                    .unwrap_or(&dislarp_core::theme::YAP_BUILT_IN);
                                let mut theme = base.theme;
                                if let Some(dark) = t.dark {
                                    theme.dark = dark;
                                }
                                let mut parts = dislarp_core::theme::Parts::default();
                                for (token, value) in &t.colours {
                                    if let Some(colour) = dislarp_core::theme::parse(value) {
                                        if let Some(idx) = dislarp_core::theme::token_index(token) {
                                            if let Some(slot) = theme.colour_mut(idx) {
                                                *slot = colour;
                                            }
                                        } else if let Some(slot) = parts.own_mut(
                                            dislarp_core::theme::Parts::TOKENS
                                                .iter()
                                                .position(|p| p == token)
                                                .unwrap_or(usize::MAX),
                                        ) {
                                            *slot = Some(colour);
                                        }
                                    }
                                }
                                let id = dislarp_core::theme::new_id(&cx.themes.custom);
                                cx.themes.custom.push(dislarp_core::theme::Custom {
                                    id: id.clone(),
                                    name: if t.name.trim().is_empty() {
                                        pack.name.clone()
                                    } else {
                                        t.name.clone()
                                    },
                                    base: base.id,
                                    theme,
                                    parts,
                                    creator: None,
                                    folder: None,
                                });
                                cx.layout.custom_themes.clone_from(&cx.themes.custom);
                                cx.keep("custom_themes", &cx.themes.custom);
                                // contrast warning
                                let last = cx.themes.custom.last().unwrap();
                                if !dislarp_core::theme::contrast_ok(&last.theme) {
                                    self.plugin_import_error = Some(
                                        "Warning: imported theme may be unreadable (low contrast)."
                                            .to_string(),
                                    );
                                }
                                cx.plugins.set_pack_installed_theme(&pack.id, Some(id));
                            }
                        }
                        dislarp_core::plugins::PackKind::Keybinds => {
                            if let Some(kb) = &pack.keybinds {
                                let mut applied = Vec::new();
                                // Conflict check against reserved shortcuts (warn only).
                                let mut conflicts = Vec::new();
                                for (action, combo) in kb {
                                    // map action name to iced Shortcut
                                    let shortcut =
                                        crate::shortcuts::Shortcut::ALL.iter().find(|s| {
                                            s.label().eq_ignore_ascii_case(action)
                                                || format!("{:?}", s).eq_ignore_ascii_case(action)
                                        });
                                    if shortcut.is_none() {
                                        conflicts.push(format!("unknown action '{}'", action));
                                        continue;
                                    }
                                    let sc = shortcut.unwrap();
                                    // parse combo into a core Shortcut (best-effort, Linux scancodes)
                                    if let Some(core_sc) = parse_combo_to_core_shortcut(combo) {
                                        cx.layout
                                            .prefs
                                            .default_shortcut_overrides
                                            .insert(*sc, core_sc);
                                        applied.push(format!("{}={}", action, combo));
                                    } else {
                                        conflicts.push(format!("unparseable combo '{}'", combo));
                                    }
                                }
                                if !conflicts.is_empty() {
                                    self.plugin_import_error = Some(format!(
                                        "Conflicts/warnings: {}",
                                        conflicts.join("; ")
                                    ));
                                }
                                cx.keep(
                                    "default_shortcut_overrides",
                                    &cx.layout.prefs.default_shortcut_overrides,
                                );
                                crate::shortcuts::set_overrides(
                                    &cx.layout.prefs.default_shortcut_overrides,
                                );
                                cx.plugins.set_pack_installed_keybinds(&pack.id, applied);
                            }
                        }
                        dislarp_core::plugins::PackKind::Plugin => {}
                    }
                    self.plugin_paste.clear();
                }
            }
            Event::PreviewCancel => {
                self.plugin_preview = None;
                self.plugin_import_error = None;
            }
            Event::RemovePack(id) => {
                // Unapply side effects first.
                if let Some(p) = cx.plugins.packs().iter().find(|p| p.id == id).cloned() {
                    if let Some(tid) = &p.installed_theme_id {
                        cx.themes.custom.retain(|c| c.id != *tid);
                        cx.layout.custom_themes.clone_from(&cx.themes.custom);
                        cx.keep("custom_themes", &cx.themes.custom);
                    }
                    // Remove keybind overrides applied by this pack.
                    for entry in &p.installed_keybinds {
                        if let Some((action, _)) = entry.split_once('=')
                            && let Some(sc) = crate::shortcuts::Shortcut::ALL.iter().find(|s| {
                                s.label().eq_ignore_ascii_case(action)
                                    || format!("{:?}", s).eq_ignore_ascii_case(action)
                            })
                        {
                            cx.layout.prefs.default_shortcut_overrides.remove(sc);
                        }
                    }
                    cx.keep(
                        "default_shortcut_overrides",
                        &cx.layout.prefs.default_shortcut_overrides,
                    );
                    crate::shortcuts::set_overrides(&cx.layout.prefs.default_shortcut_overrides);
                }
                if let Err(e) = cx.plugins.unregister_pack(&id) {
                    self.plugin_import_error = Some(e);
                } else {
                    self.plugin_import_error = None;
                }
            }
        }
        cx.touch();
        Task::none()
    }

    fn try_preview_path(&mut self) {
        let path = self.plugin_path.clone();
        if path.trim().is_empty() {
            return;
        }
        match std::fs::read_to_string(&path) {
            Ok(json) => self.set_preview_from_json(&json),
            Err(e) => {
                self.plugin_preview = None;
                self.plugin_import_error = Some(format!("could not read file: {e}"));
            }
        }
    }

    fn try_preview_paste(&mut self) {
        let json = self.plugin_paste.clone();
        if json.trim().is_empty() {
            return;
        }
        self.set_preview_from_json(&json);
    }

    fn set_preview_from_json(&mut self, json: &str) {
        if json.len() > MAX_PACK_BYTES {
            self.plugin_preview = None;
            self.plugin_import_error = Some(format!(
                "plugin pack too large: {} bytes (max {})",
                json.len(),
                MAX_PACK_BYTES
            ));
            return;
        }
        match dislarp_core::plugins::parse_plugin_pack_str(json) {
            Ok(pack) => {
                self.plugin_preview = Some(pack);
                self.plugin_import_error = None;
            }
            Err(e) => {
                self.plugin_preview = None;
                self.plugin_import_error = Some(e);
            }
        }
    }
}

impl<'a> Page<'a> {
    pub(in crate::settings) fn plugins_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let mut parts: Vec<Element<'a, Message>> = vec![form::title(theme, "Plugins")];
        parts.push(
            text("Built-in plugins and imported data-only packs. Toggles are saved locally. Risky plugins require acknowledgement to enable.")
                .size(13)
                .color(theme.muted)
                .into(),
        );

        // Online packs: HTTPS only, hash checked before parsing, preview and
        // explicit Install, never automatically updated.
        parts.push(text("Online packs").size(14).color(theme.text).into());
        parts.push(
            text("Loads the pack index from the Dislarp repository over HTTPS. Nothing downloads until you press Fetch, the SHA-256 is verified before the pack is read, and each pack is shown for preview and explicit Install. Nothing updates by itself.")
                .size(12)
                .color(theme.muted)
                .into(),
        );
        let load_label = if self.s.plugin_index_loading {
            "Loading online packs…"
        } else {
            "Load online packs"
        };
        let load = button(text(load_label).size(12));
        let load = if self.s.plugin_index_loading {
            load
        } else {
            load.on_press(crate::app::settings(SettingsEvent::Plugins(
                Event::FetchIndex,
            )))
        };
        parts.push(load.into());
        if let Some(err) = &self.s.plugin_index_error {
            parts.push(text(err.clone()).size(12).color(theme.danger_text).into());
        }
        for entry in &self.s.plugin_index_entries {
            let name = sanitize_field(&entry.name, 128);
            let version = sanitize_field(&entry.version, 32);
            let id = sanitize_field(&entry.id, 64);
            let sha = entry
                .sha256
                .as_deref()
                .map(|sha| sanitize_field(sha, 64))
                .unwrap_or_else(|| "none (fetch refused)".to_string());
            parts.push(
                text(format!("{} v{} · {:?} · {}", name, version, entry.kind, id))
                    .size(13)
                    .color(theme.text)
                    .into(),
            );
            parts.push(
                text(format!("SHA-256: {sha}"))
                    .size(11)
                    .color(theme.muted)
                    .into(),
            );
            parts.push(
                button(text("Fetch").size(12))
                    .on_press(crate::app::settings(SettingsEvent::Plugins(
                        Event::FetchEntry(entry.clone()),
                    )))
                    .into(),
            );
        }

        // Import section
        parts.push(text("Import a pack").size(14).color(theme.text).into());
        parts.push(
            row![
                button(text("Choose file…").size(12)).on_press(crate::app::settings(
                    SettingsEvent::Plugins(Event::ImportFile)
                )),
                form::field(theme, "plugin-path", "File path", &self.s.plugin_path)
                    .on_input(
                        |v| crate::app::settings(SettingsEvent::Plugins(Event::ImportPath(v)))
                    )
                    .width(iced::Length::Fill),
                button(text("Load").size(12)).on_press(crate::app::settings(
                    SettingsEvent::Plugins(Event::LoadPath)
                )),
            ]
            .spacing(6)
            .into(),
        );
        parts.push(
            text("Or paste pack JSON:")
                .size(12)
                .color(theme.muted)
                .into(),
        );
        parts.push(
            text_input("Paste pack JSON here…", &self.s.plugin_paste)
                .on_input(|v| crate::app::settings(SettingsEvent::Plugins(Event::ImportPaste(v))))
                .padding(6)
                .into(),
        );

        if let Some(err) = &self.s.plugin_import_error {
            parts.push(text(err.clone()).size(12).color(theme.danger_text).into());
        }

        // Preview card
        if let Some(pack) = &self.s.plugin_preview {
            parts.push(text("Preview").size(14).color(theme.text).into());
            let name = sanitize_field(&pack.name, 128);
            let author = pack.author.clone().map(|a| sanitize_field(&a, 128));
            let desc = pack.description.clone().map(|d| sanitize_field(&d, 512));
            let ver = sanitize_field(&pack.version, 32);
            let sha = pack.sha256.clone().unwrap_or_else(|| "—".to_string());
            parts.push(
                text(format!("Name: {}", name))
                    .size(13)
                    .color(theme.text)
                    .into(),
            );
            parts.push(
                text(format!(
                    "Author: {}",
                    author.unwrap_or_else(|| "—".to_string())
                ))
                .size(13)
                .color(theme.text)
                .into(),
            );
            parts.push(
                text(format!("Version: {}", ver))
                    .size(13)
                    .color(theme.text)
                    .into(),
            );
            if let Some(d) = desc {
                parts.push(
                    text(format!("Description: {}", d))
                        .size(13)
                        .color(theme.text)
                        .into(),
                );
            }
            parts.push(
                text(format!("SHA-256: {}", sha))
                    .size(12)
                    .color(theme.muted)
                    .into(),
            );
            // Show what a keybind pack changes and any skipped bindings.
            if pack.kind == dislarp_core::plugins::PackKind::Keybinds
                && let Some(kb) = &pack.keybinds
            {
                let mut skipped = Vec::new();
                for action in kb.keys() {
                    let known = crate::shortcuts::Shortcut::ALL.iter().any(|sc| {
                        sc.label().eq_ignore_ascii_case(action)
                            || format!("{:?}", sc).eq_ignore_ascii_case(action)
                    });
                    if !known {
                        skipped.push(action.clone());
                    }
                }
                parts.push(text("Keybinds:").size(13).color(theme.text).into());
                for (action, combo) in kb {
                    parts.push(
                        text(format!("  - {} -> {}", action, combo))
                            .size(12)
                            .color(theme.muted)
                            .into(),
                    );
                }
                if !skipped.is_empty() {
                    parts.push(
                        text(format!(
                            "Skipped bindings (unknown action): {}",
                            skipped.join(", ")
                        ))
                        .size(12)
                        .color(theme.danger_text)
                        .into(),
                    );
                }
            }
            // Show what a theme pack changes.
            if pack.kind == dislarp_core::plugins::PackKind::Theme
                && let Some(t) = &pack.theme
            {
                parts.push(
                    text(format!(
                        "Theme: {} (base {}, dark={})",
                        t.name,
                        t.base,
                        t.dark.unwrap_or(false)
                    ))
                    .size(13)
                    .color(theme.text)
                    .into(),
                );
                parts.push(
                    text(format!(
                        "  colours: {}",
                        t.colours.keys().cloned().collect::<Vec<_>>().join(", ")
                    ))
                    .size(12)
                    .color(theme.muted)
                    .into(),
                );
            }
            if !pack.plugins.is_empty() {
                parts.push(text("Plugins:").size(13).color(theme.text).into());
            }
            for m in &pack.plugins {
                let perms: Vec<String> = m.permissions.iter().map(|p| format!("{:?}", p)).collect();
                parts.push(
                    text(format!(
                        "  - {} (v{}, Pack) permissions: {}",
                        sanitize_field(&m.name, 128),
                        sanitize_field(&m.version, 32),
                        if perms.is_empty() {
                            "none".to_string()
                        } else {
                            perms.join(", ")
                        }
                    ))
                    .size(12)
                    .color(theme.muted)
                    .into(),
                );
            }
            parts.push(
                row![
                    button(text("Install").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Plugins(Event::PreviewConfirm)
                    )),
                    button(text("Cancel").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Plugins(Event::PreviewCancel)
                    )),
                ]
                .spacing(6)
                .into(),
            );
        }

        let reg = &self.cx.plugins;
        // Working (implemented) plugins first, as toggles.
        let working: Vec<_> = reg
            .list()
            .iter()
            .filter(|m| reg.is_implemented(&m.id))
            .cloned()
            .collect();
        if !working.is_empty() {
            parts.push(text("Available").size(14).color(theme.text).into());
            for m in &working {
                let on = reg.is_enabled(&m.id);
                let perms: Vec<String> = m.permissions.iter().map(|p| format!("{:?}", p)).collect();
                let desc = format!(
                    "v{} · permissions: {}",
                    m.version,
                    if perms.is_empty() {
                        "none".to_string()
                    } else {
                        perms.join(", ")
                    }
                );
                parts.push(
                    switch(
                        m.name.clone(),
                        on,
                        Some(crate::app::settings(SettingsEvent::Plugins(Event::Toggle(
                            m.id.clone(),
                            !on,
                        )))),
                    )
                    .description(desc)
                    .view(self.cx.look),
                );
                // The Message Logger's own switches, from the core module's
                // settings.
                if m.id == "message-logger" {
                    let settings = dislarp_core::message_logger::settings();
                    parts.push(
                        text(format!(
                            "Keeps deleted messages and earlier edits in memory on this device only. Nothing is sent off this device. Holds at most {} messages, with at most {} earlier wordings each, until Dislarp closes or you clear the log. Kept now: {}.",
                            dislarp_core::message_logger::CAP,
                            dislarp_core::message_logger::MOST_EDITS,
                            dislarp_core::message_logger::len()
                        ))
                        .size(12)
                        .color(theme.muted)
                        .into(),
                    );
                    for (setting, label) in [
                        ("keep_deleted", "Keep deleted messages"),
                        ("keep_edits", "Keep edit history"),
                        ("collapse", "Collapse kept deleted messages"),
                        ("ignore_bots", "Ignore bots"),
                        ("ignore_own", "Ignore your own messages"),
                    ] {
                        let value = match setting {
                            "keep_deleted" => settings.keep_deleted,
                            "keep_edits" => settings.keep_edits,
                            "ignore_bots" => settings.ignore_bots,
                            "ignore_own" => settings.ignore_own,
                            _ => settings.collapse,
                        };
                        parts.push(
                            switch(
                                label.to_string(),
                                value,
                                Some(crate::app::settings(SettingsEvent::Plugins(
                                    Event::MessageLoggerSetting(setting.to_string(), !value),
                                ))),
                            )
                            .description("Message Logger")
                            .view(self.cx.look),
                        );
                    }
                    for (which, label, values) in [
                        ("people", "Ignored people (IDs)", &settings.ignore_people),
                        (
                            "channels",
                            "Ignored channels (IDs)",
                            &settings.ignore_channels,
                        ),
                        ("servers", "Ignored servers (IDs)", &settings.ignore_servers),
                    ] {
                        let joined = values.join(", ");
                        let which = which.to_string();
                        parts.push(
                            text_input(label, &joined)
                                .on_input(move |value| {
                                    crate::app::settings(SettingsEvent::Plugins(
                                        Event::MessageLoggerList(which.clone(), value),
                                    ))
                                })
                                .padding(6)
                                .into(),
                        );
                    }
                    parts.push(
                        button(text("Clear kept messages").size(12))
                            .on_press(crate::app::settings(SettingsEvent::Plugins(
                                Event::ClearMessageLogger,
                            )))
                            .into(),
                    );
                    if let Some(note) = &self.s.plugin_note {
                        parts.push(text(note.clone()).size(12).color(theme.muted).into());
                    }
                }
                if m.id == "translator" {
                    let settings = dislarp_core::translator::settings();
                    parts.push(
                        text("Translator sends message text to the HTTPS endpoint you set, with its source and target language and your API key. Text is sent only when you press Translate, use Translate in a message's menu or a $xx search prefix, or turn on Auto for a channel. Auto is off by default, skips code blocks and URLs, and sends at most 10 messages and 5000 characters per minute. Your provider may charge for these requests. Translations show under the message; the cache holds at most 50 texts in memory until Dislarp closes or you clear it. Your endpoint and key are saved in layout.json on this device.")
                            .size(12)
                            .color(theme.muted)
                            .into(),
                    );
                    for (which, label, value) in [
                        (
                            "endpoint",
                            "Endpoint URL (https://...)",
                            settings.endpoint.clone(),
                        ),
                        (
                            "api_key",
                            "API key (saved on this device)",
                            settings.api_key.clone(),
                        ),
                        (
                            "source",
                            "Source language (or auto)",
                            settings.source_language.clone(),
                        ),
                        (
                            "target",
                            "Target language",
                            settings.target_language.clone(),
                        ),
                    ] {
                        let which = which.to_string();
                        parts.push(
                            text_input(label, &value)
                                .on_input(move |value| {
                                    crate::app::settings(SettingsEvent::Plugins(
                                        Event::TranslatorField(which.clone(), value),
                                    ))
                                })
                                .padding(6)
                                .into(),
                        );
                    }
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
                            text_input(label, &value)
                                .on_input(move |value| {
                                    crate::app::settings(SettingsEvent::Plugins(
                                        Event::TranslatorField(which.clone(), value),
                                    ))
                                })
                                .padding(6)
                                .into(),
                        );
                    }
                    parts.push(
                        text(format!(
                            "Translation cache on this device: {} of {} entries (memory only).",
                            dislarp_core::translator::cache_len(),
                            dislarp_core::translator::CACHE_CAP
                        ))
                        .size(12)
                        .color(theme.muted)
                        .into(),
                    );
                    parts.push(
                        button(text("Clear translation cache").size(12))
                            .on_press(crate::app::settings(SettingsEvent::Plugins(
                                Event::ClearTranslatorCache,
                            )))
                            .into(),
                    );
                    // Per-channel languages: saved in layout.json.
                    parts.push(
                        text("Per-channel languages")
                            .size(13)
                            .color(theme.text)
                            .into(),
                    );
                    parts.push(
                        text("A channel id with its source (auto if empty) and target. Auto: off by default; turn it on to send new messages in that channel to your provider automatically. Results and errors show under each message. Code blocks and URLs are never sent; at most 10 messages and 5000 characters per minute. Your provider may charge for requests.")
                            .size(12)
                            .color(theme.muted)
                            .into(),
                    );
                    for (channel, lang) in &settings.channel_languages {
                        let channel_id = channel.clone();
                        let remove = button(text("Remove").size(11)).on_press(
                            crate::app::settings(SettingsEvent::Plugins(
                                Event::RemoveTranslatorChannel(channel_id.clone()),
                            )),
                        );
                        let toggle =
                            button(text(if lang.auto { "Auto: on" } else { "Auto: off" }).size(11))
                                .on_press(crate::app::settings(SettingsEvent::Plugins(
                                    Event::ToggleTranslatorAuto(channel_id, !lang.auto),
                                )));
                        parts.push(
                            row![
                                text(format!("{} -> {} ({})", lang.source, lang.target, channel))
                                    .size(12)
                                    .color(theme.muted),
                                toggle,
                                remove
                            ]
                            .spacing(6)
                            .into(),
                        );
                    }
                    for (placeholder, value, which) in [
                        ("Channel id", &self.s.translator_channel_id, "channel"),
                        ("Source (auto)", &self.s.translator_channel_source, "source"),
                        (
                            "Target (e.g. en)",
                            &self.s.translator_channel_target,
                            "target",
                        ),
                    ] {
                        let which = which.to_string();
                        parts.push(
                            text_input(placeholder, value)
                                .on_input(move |value| {
                                    crate::app::settings(SettingsEvent::Plugins(
                                        Event::TranslatorChannelField(which.clone(), value),
                                    ))
                                })
                                .padding(6)
                                .into(),
                        );
                    }
                    parts.push(
                        button(text("Add channel languages").size(12))
                            .on_press(crate::app::settings(SettingsEvent::Plugins(
                                Event::AddTranslatorChannel,
                            )))
                            .into(),
                    );
                    if on {
                        parts.push(
                            text("Translate a message")
                                .size(12)
                                .color(theme.muted)
                                .into(),
                        );
                        parts.push(
                            text_input("Text to translate", &self.s.plugin_translate_input)
                                .on_input(|value| {
                                    crate::app::settings(SettingsEvent::Plugins(
                                        Event::TranslatorInput(value),
                                    ))
                                })
                                .padding(6)
                                .into(),
                        );
                        parts.push(
                            button(text("Translate").size(12))
                                .on_press(crate::app::settings(SettingsEvent::Plugins(
                                    Event::TranslateSubmit,
                                )))
                                .into(),
                        );
                        if let Some(error) = &self.s.plugin_translate_error {
                            parts
                                .push(text(error.clone()).size(12).color(theme.danger_text).into());
                        }
                        if let Some(result) = &self.s.plugin_translate_result {
                            parts.push(
                                text(format!("Translation: {result}"))
                                    .size(13)
                                    .color(theme.text)
                                    .into(),
                            );
                        }
                    } else {
                        parts.push(
                            text("Enable the Translator plugin to translate messages.")
                                .size(12)
                                .color(theme.muted)
                                .into(),
                        );
                    }
                    if let Some(note) = &self.s.plugin_note {
                        parts.push(text(note.clone()).size(12).color(theme.muted).into());
                    }
                }
                if m.id == "gif-provider-switcher" {
                    let settings = dislarp_core::gif_provider::settings();
                    parts.push(
                        text("When you choose Tenor or Giphy, the GIF picker sends your search words and your API key to that provider over HTTPS instead of Discord. Discord does not get those searches. Your choice and key are saved in layout.json on this device; GIF results stay in memory until the picker closes. No API key is built in; you supply your own.")
                            .size(12)
                            .color(theme.muted)
                            .into(),
                    );
                    parts.push(
                        text(format!(
                            "Current GIF provider: {}",
                            settings.provider.label()
                        ))
                        .size(12)
                        .color(theme.muted)
                        .into(),
                    );
                    parts.push(
                        row![
                            button(text("Use Discord").size(12)).on_press(crate::app::settings(
                                SettingsEvent::Plugins(Event::GifProviderUse(
                                    "discord".to_string()
                                ),)
                            )),
                            button(text("Use Tenor").size(12)).on_press(crate::app::settings(
                                SettingsEvent::Plugins(Event::GifProviderUse("tenor".to_string()),)
                            )),
                            button(text("Use Giphy").size(12)).on_press(crate::app::settings(
                                SettingsEvent::Plugins(Event::GifProviderUse("giphy".to_string()),)
                            )),
                        ]
                        .spacing(6)
                        .into(),
                    );
                    parts.push(
                        text_input(
                            "GIF provider API key (saved on this device)",
                            &settings.api_key,
                        )
                        .on_input(|value| {
                            crate::app::settings(SettingsEvent::Plugins(Event::GifProviderField(
                                "api_key".to_string(),
                                value,
                            )))
                        })
                        .padding(6)
                        .into(),
                    );
                    parts.push(
                        text_input(
                            "GIF provider timeout seconds (1-60)",
                            &settings.timeout_secs.to_string(),
                        )
                        .on_input(|value| {
                            crate::app::settings(SettingsEvent::Plugins(Event::GifProviderField(
                                "timeout".to_string(),
                                value,
                            )))
                        })
                        .padding(6)
                        .into(),
                    );
                    parts.push(
                        button(text("Clear saved GIF provider").size(12))
                            .on_press(crate::app::settings(SettingsEvent::Plugins(
                                Event::ClearGifProvider,
                            )))
                            .into(),
                    );
                    if !on {
                        parts.push(
                            text("Enable the GIF Provider Switcher plugin to use another GIF provider.")
                                .size(12)
                                .color(theme.muted)
                                .into(),
                        );
                    }
                    if let Some(note) = &self.s.plugin_note {
                        parts.push(text(note.clone()).size(12).color(theme.muted).into());
                    }
                }
                if m.id == "voice-messages" {
                    let settings = dislarp_core::voice_messages::settings();
                    parts.push(
                        text("Record from your microphone and send the recording to Discord as a voice message. Audio stays in memory until you press Send, then only the recording and waveform go to Discord; nothing is saved to disk. Only the maximum length is saved in layout.json on this device.")
                            .size(12)
                            .color(theme.muted)
                            .into(),
                    );
                    parts.push(
                        text_input(
                            "Maximum voice message seconds (5-600)",
                            &settings.max_duration_secs.to_string(),
                        )
                        .on_input(|value| {
                            crate::app::settings(SettingsEvent::Plugins(
                                Event::VoiceMessageMaxDuration(value),
                            ))
                        })
                        .padding(6)
                        .into(),
                    );
                    parts.push(
                        button(text("Clear saved voice message settings").size(12))
                            .on_press(crate::app::settings(SettingsEvent::Plugins(
                                Event::ClearVoiceMessages,
                            )))
                            .into(),
                    );
                    if !on {
                        parts.push(
                            text("Enable the Voice Messages plugin to record and send voice messages.")
                                .size(12)
                                .color(theme.muted)
                                .into(),
                        );
                    }
                    if let Some(note) = &self.s.plugin_note {
                        parts.push(text(note.clone()).size(12).color(theme.muted).into());
                    }
                }
                if m.id == "send-stickers-as-links" {
                    let settings = dislarp_core::send_stickers_as_links::settings();
                    for (setting, label) in [
                        ("send_directly", "Send links directly"),
                        ("ignore_embed_permissions", "Ignore embed permissions"),
                        (
                            "should_send_animated_stickers",
                            "Send animated stickers as links",
                        ),
                        ("should_highlight_animated", "Highlight animated stickers"),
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
                            .description("Send Stickers As Links")
                            .view(self.cx.look),
                        );
                    }
                    // The sticker size slider.
                    let size = settings.sticker_size;
                    let slider = iced::widget::slider(80..=160u32, size, move |value| {
                        crate::app::settings(SettingsEvent::Plugins(
                            Event::SendStickersAsLinksStickerSize(value),
                        ))
                    });
                    parts.push(row![text("Sticker Size"), slider].spacing(8).into());
                }
            }
        }
        // Planned (not-yet-implemented) plugins: names only, no toggles.
        let planned: Vec<_> = reg
            .list()
            .iter()
            .filter(|m| !reg.is_implemented(&m.id))
            .map(|m| m.name.clone())
            .collect();
        if !planned.is_empty() {
            parts.push(text("Planned").size(14).color(theme.text).into());
            for name in &planned {
                parts.push(text(name.clone()).size(13).color(theme.muted).into());
            }
        }
        let packs = reg.packs();
        if !packs.is_empty() {
            parts.push(text("Installed packs").size(14).color(theme.text).into());
            for p in packs {
                parts.push(
                    row![
                        text(format!("{} v{} ({})", p.name, p.version, p.id))
                            .size(13)
                            .color(theme.text),
                        button(text("Remove").size(12)).on_press(crate::app::settings(
                            SettingsEvent::Plugins(Event::RemovePack(p.id.clone()))
                        )),
                    ]
                    .spacing(6)
                    .into(),
                );
            }
        }
        column(parts).spacing(8).into()
    }
}

#[cfg(target_os = "linux")]
fn modifier_scancode(name: &str) -> u32 {
    match name {
        "ctrl" => 29,
        "shift" => 42,
        "alt" => 56,
        "logo" => 125,
        _ => 0,
    }
}

#[cfg(target_os = "windows")]
fn modifier_scancode(name: &str) -> u32 {
    match name {
        "ctrl" => 29,
        "shift" => 42,
        "alt" => 56,
        "logo" => 91,
        _ => 0,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn modifier_scancode(_name: &str) -> u32 {
    0
}

#[cfg(target_os = "linux")]
fn named_key_scancode(name: &str) -> Option<u32> {
    match name {
        "a" => Some(30),
        "b" => Some(48),
        "c" => Some(46),
        "d" => Some(32),
        "e" => Some(18),
        "f" => Some(33),
        "g" => Some(34),
        "h" => Some(35),
        "i" => Some(23),
        "j" => Some(36),
        "k" => Some(37),
        "l" => Some(38),
        "m" => Some(50),
        "n" => Some(49),
        "o" => Some(24),
        "p" => Some(25),
        "q" => Some(16),
        "r" => Some(19),
        "s" => Some(31),
        "t" => Some(20),
        "u" => Some(22),
        "v" => Some(47),
        "w" => Some(17),
        "x" => Some(45),
        "y" => Some(21),
        "z" => Some(44),
        "0" => Some(11),
        "1" => Some(2),
        "2" => Some(3),
        "3" => Some(4),
        "4" => Some(5),
        "5" => Some(6),
        "6" => Some(7),
        "7" => Some(8),
        "8" => Some(9),
        "9" => Some(10),
        "space" => Some(57),
        "enter" => Some(28),
        "tab" => Some(15),
        "esc" | "escape" => Some(1),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
fn named_key_scancode(name: &str) -> Option<u32> {
    // Windows Set 1 scan codes (same as Linux for most letters/digits).
    named_key_scancode_linux(name)
}

#[cfg(target_os = "windows")]
fn named_key_scancode_linux(name: &str) -> Option<u32> {
    match name {
        "a" => Some(30),
        "b" => Some(48),
        "c" => Some(46),
        "d" => Some(32),
        "e" => Some(18),
        "f" => Some(33),
        "g" => Some(34),
        "h" => Some(35),
        "i" => Some(23),
        "j" => Some(36),
        "k" => Some(37),
        "l" => Some(38),
        "m" => Some(50),
        "n" => Some(49),
        "o" => Some(24),
        "p" => Some(25),
        "q" => Some(16),
        "r" => Some(19),
        "s" => Some(31),
        "t" => Some(20),
        "u" => Some(22),
        "v" => Some(47),
        "w" => Some(17),
        "x" => Some(45),
        "y" => Some(21),
        "z" => Some(44),
        "0" => Some(11),
        "1" => Some(2),
        "2" => Some(3),
        "3" => Some(4),
        "4" => Some(5),
        "5" => Some(6),
        "6" => Some(7),
        "7" => Some(8),
        "8" => Some(9),
        "9" => Some(10),
        "space" => Some(57),
        "enter" => Some(28),
        "tab" => Some(15),
        "esc" | "escape" => Some(1),
        _ => None,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn named_key_scancode(_name: &str) -> Option<u32> {
    None
}

fn parse_combo_to_core_shortcut(combo: &str) -> Option<dislarp_core::keybinds::Shortcut> {
    // Linux evdev scancode map for common keys.
    fn scancode_for(name: &str) -> Option<u32> {
        let n = name.trim().to_lowercase();
        // Modifiers
        match n.as_str() {
            "ctrl" | "control" => return Some(modifier_scancode("ctrl")),
            "shift" => return Some(modifier_scancode("shift")),
            "alt" => return Some(modifier_scancode("alt")),
            "logo" | "super" | "meta" | "win" => return Some(modifier_scancode("logo")),
            _ => {}
        }
        named_key_scancode(&n)
    }
    let mut keys = Vec::new();
    for part in combo.split('+') {
        let sc = scancode_for(part)?;
        let name = part.trim().to_string();
        keys.push(dislarp_core::keybinds::Key {
            scancode: sc,
            name,
            trigger: None,
        });
    }
    if keys.is_empty() {
        return None;
    }
    dislarp_core::keybinds::Shortcut::new(keys)
}

#[cfg(test)]
mod tests {
    use super::parse_combo_to_core_shortcut;

    #[test]
    fn parses_valid_combo() {
        let sc = parse_combo_to_core_shortcut("ctrl+shift+m").unwrap();
        assert_eq!(sc.keys().len(), 3);
    }

    #[test]
    fn rejects_invalid_key_name() {
        assert!(parse_combo_to_core_shortcut("ctrl+notakey").is_none());
        assert!(parse_combo_to_core_shortcut("").is_none());
        assert!(parse_combo_to_core_shortcut("foo").is_none());
    }
}
