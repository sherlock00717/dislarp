//! Settings > Plugins: the built-in plugins and any imported packs, with
//! toggles. Plugins are data-only in v1: enabling records state and runs
//! the plugin's hooks where implemented; no downloaded code is ever run.
//!
//! Imported packs are untrusted data: they go through a preview + confirm
//! step before install, and are limited to theme/keybind content (Ui
//! permission) only.

mod better_animations;
mod better_chat_names;
mod clear_urls;
mod direct_file_download;
mod embed_more_images;
mod fake_nitro;
mod fake_profile_themes;
mod gif_provider;
mod message_logger;
mod read_all_notifications;
mod send_stickers;
mod staff_tag;
mod translator;
mod voice_messages;

use dislarp_core::plugins::{
    MAX_PACK_BYTES, PluginClass, PluginManifest, PluginPermission, register_builtins,
    sanitize_field,
};
use iced::{
    Alignment, Element, Length, Task,
    widget::{Space, button, column, container, row, text, text_input},
};

use super::{Event as SettingsEvent, Page, PluginConfirm, Settings};
use crate::{
    app::Message,
    controls,
    ctx::Cx,
    fonts::BOLD,
    form::{self, switch},
    theme::Theme,
};

/// Discord's media proxy sizes, labelled as the FakeNitro size pickers show
/// them. Order matches `fake_nitro::MEDIA_SIZES`.
const FAKE_NITRO_SIZE_LABELS: [&str; 11] = [
    "16 px", "32 px", "48 px", "56 px", "64 px", "96 px", "128 px", "160 px", "256 px", "512 px",
    "1024 px",
];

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
    /// Clear one channel's log entries, by channel id.
    ClearLoggerChannel(String),
    /// Clear one message's history, by message id.
    ClearLoggerMessage(String),
    /// The id typed into the Message Logger's clear draft.
    LoggerClearDraft(String, String),
    /// A Translator settings field changed.
    TranslatorField(String, String),
    /// The text typed into Translator's explicit translate box.
    TranslatorInput(String),
    /// Copy the last translation to the clipboard.
    TranslatorCopyResult,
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
    /// Remove a server's saved languages, by guild id.
    RemoveTranslatorServer(String),
    ToggleTranslatorAuto(String, bool),
    /// Open/close a plugin's advanced settings disclosure.
    TogglePluginAdvanced(String),
    /// Choose the GIF Provider Switcher's provider ("discord"/"klipy",
    /// "tenor" or "giphy").
    GifProviderUse(String),
    /// A GIF Provider Switcher settings field changed.
    GifProviderField(String, String),
    /// Clear the saved GIF Provider Switcher key, choice and timeout.
    ClearGifProvider,
    /// A Voice Messages microphone setting changed.
    VoiceMessagesSetting(String, bool),
    /// Voice Messages maximum length field changed.
    VoiceMessageMaxDuration(String),
    /// Clear the saved Voice Messages settings.
    ClearVoiceMessages,
    MessageLoggerSetting(String, bool),
    SendStickersAsLinksSetting(String, bool),
    SendStickersAsLinksStickerSize(u32),
    /// A plugin sub-setting changed: (plugin id, field, value). Values are
    /// "true"/"false", a number, or text, depending on the field.
    PluginSetting(String, String, String),
    /// The answer to a destructive action's confirmation dialog.
    ConfirmPlugin(PluginConfirm),
    CancelPluginConfirm,
    /// Open a plugin's own settings window, by plugin id.
    OpenPlugin(String),
    /// Close the plugin settings window.
    ClosePlugin,
    /// A Fake Profile Themes color field changed ("primary" or "accent").
    FakeThemeColour(String, String),
    /// Open or close a Fake Profile Themes color's picker ("primary",
    /// "accent", or none to close).
    FakeThemePicker(Option<String>),
    /// A color chosen on the open Fake Profile Themes picker's pad.
    FakeThemeHsv(crate::widgets::Hsv),
    /// Copy the local Fake Profile Themes colors as 3y3 text.
    FakeThemeCopy,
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

/// Tell every core module that reads plugin state what the registry now
/// says, so a toggle (and its consent answer) applies immediately rather
/// than only after a restart.
fn sync_plugin_hooks(cx: &mut Cx<'_>) {
    crate::plugins::send_stickers_as_links_from_plugins(cx.plugins);
    crate::plugins::fake_nitro_from_plugins(cx.plugins);
    crate::plugins::translator_from_plugins(cx.plugins);
    crate::plugins::gif_provider_from_plugins(cx.plugins);
    crate::plugins::voice_messages_from_plugins(cx.plugins);
    crate::plugins::display_plugins_from_registry(cx.plugins);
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
        "delete_style" => {
            settings.delete_style = if on {
                dislarp_core::message_logger::DeleteStyle::Overlay
            } else {
                dislarp_core::message_logger::DeleteStyle::Text
            }
        }
        "inline_edits" => settings.inline_edits = on,
        "log_deleted_attachments" => settings.log_deleted_attachments = on,
        _ => return None,
    }
    Some(settings)
}

/// Apply one Better Animations general setting. Per-surface animation packs
/// are managed by the animation packs and Settings → Appearance.
fn set_better_animations_field(
    settings: &mut dislarp_core::better_animations::Settings,
    field: &str,
    value: &str,
) -> bool {
    let on = bool_value(value).unwrap_or(false);
    match field {
        "quick_preview" => settings.general.quick_preview = on,
        "disable_hints" => settings.general.disable_hints = on,
        "prioritize_animation_smoothness" => settings.general.prioritize_animation_smoothness = on,
        "cache_user_settings_sections" => settings.general.cache_user_settings_sections = on,
        "preload_layers" => settings.general.preload_layers = on,
        "suppress_errors" => {
            settings.general.suppress_errors = match value.trim() {
                "animation" => dislarp_core::better_animations::SuppressErrors::Animation,
                "all" => dislarp_core::better_animations::SuppressErrors::All,
                _ => dislarp_core::better_animations::SuppressErrors::Nothing,
            }
        }
        "switch_cooldown_duration" => {
            settings.general.switch_cooldown_duration = value
                .trim()
                .parse::<u16>()
                .unwrap_or(dislarp_core::better_animations::DEFAULT_SWITCH_COOLDOWN_MS)
        }
        "default_duration" => {
            settings.general.default_duration = value
                .trim()
                .parse::<u16>()
                .unwrap_or(dislarp_core::better_animations::DEFAULT_DURATION)
        }
        _ => return false,
    }
    true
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

/// A Voice Messages microphone setting, as the settings to set.
fn voice_messages_setting(
    setting: &str,
    on: bool,
) -> Option<dislarp_core::voice_messages::Settings> {
    let mut settings = dislarp_core::voice_messages::settings();
    match setting {
        "noise_suppression" => settings.noise_suppression = on,
        "echo_cancellation" => settings.echo_cancellation = on,
        _ => return None,
    }
    Some(settings)
}

fn bool_value(value: &str) -> Option<bool> {
    match value.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn set_fake_nitro_field(
    settings: &mut dislarp_core::plugins::fake_nitro::Settings,
    field: &str,
    value: &str,
) -> bool {
    match field {
        "enable_emoji_bypass" => match bool_value(value) {
            Some(on) => settings.enable_emoji_bypass = on,
            None => return false,
        },
        "emoji_size" => match value.trim().parse::<u32>() {
            Ok(size) => settings.emoji_size = size,
            Err(_) => return false,
        },
        "transform_emojis" => match bool_value(value) {
            Some(on) => settings.transform_emojis = on,
            None => return false,
        },
        "enable_sticker_bypass" => match bool_value(value) {
            Some(on) => settings.enable_sticker_bypass = on,
            None => return false,
        },
        "sticker_size" => match value.trim().parse::<u32>() {
            Ok(size) => settings.sticker_size = size,
            Err(_) => return false,
        },
        "transform_stickers" => match bool_value(value) {
            Some(on) => settings.transform_stickers = on,
            None => return false,
        },
        "transform_compound_sentence" => match bool_value(value) {
            Some(on) => settings.transform_compound_sentence = on,
            None => return false,
        },
        "enable_stream_quality_bypass" => match bool_value(value) {
            Some(on) => settings.enable_stream_quality_bypass = on,
            None => return false,
        },
        "use_hyper_links" => match bool_value(value) {
            Some(on) => settings.use_hyper_links = on,
            None => return false,
        },
        "hyper_link_text" => settings.hyper_link_text = value.to_string(),
        "disable_embed_permission_check" => match bool_value(value) {
            Some(on) => settings.disable_embed_permission_check = on,
            None => return false,
        },
        _ => return false,
    }
    true
}

fn set_fake_profile_themes_field(
    settings: &mut dislarp_core::plugins::fake_profile_themes::Settings,
    field: &str,
    value: &str,
) -> bool {
    match field {
        "nitro_first" => settings.nitro_first = bool_value(value).unwrap_or(false),
        _ => return false,
    }
    true
}

fn set_chat_names_field(
    settings: &mut dislarp_core::chat_names::Settings,
    field: &str,
    value: &str,
) -> bool {
    match field {
        "capitalise" => settings.capitalise = bool_value(value).unwrap_or(false),
        "remove_dashes" => settings.remove_dashes = bool_value(value).unwrap_or(false),
        "remove_emojis" => settings.remove_emojis = bool_value(value).unwrap_or(false),
        "patch_unrestricted" => settings.patch_unrestricted = bool_value(value).unwrap_or(false),
        "capital_overrides" => settings.capital_overrides = value.to_string(),
        _ => return false,
    }
    true
}

fn set_staff_tag_field(
    settings: &mut dislarp_core::staff_tag::Settings,
    field: &str,
    value: &str,
) -> bool {
    let (section, rest) = field.split_once('.').unwrap_or((field, ""));
    let on = bool_value(value).unwrap_or(false);
    match (section, rest) {
        ("general", "use_crown") => settings.general.use_crown = on,
        ("general", "use_role_color") => settings.general.use_role_color = on,
        ("general", "use_black_font") => settings.general.use_black_font = on,
        ("general", "ignore_bots") => settings.general.ignore_bots = on,
        ("general", "ignore_myself") => settings.general.ignore_myself = on,
        ("tag_types", "owners") => settings.tag_types.owners = on,
        ("tag_types", "group_owners") => settings.tag_types.group_owners = on,
        ("tag_types", "thread_creators") => settings.tag_types.thread_creators = on,
        ("tag_types", "forum_creators") => settings.tag_types.forum_creators = on,
        ("tag_types", "admins") => settings.tag_types.admins = on,
        ("tag_types", "management_g") => settings.tag_types.management_g = on,
        ("tag_types", "management_c") => settings.tag_types.management_c = on,
        ("tag_types", "management_t") => settings.tag_types.management_t = on,
        ("tag_types", "management_e") => settings.tag_types.management_e = on,
        ("tag_types", "management_r") => settings.tag_types.management_r = on,
        ("tag_types", "management_u") => settings.tag_types.management_u = on,
        ("tag_types", "management_v") => settings.tag_types.management_v = on,
        ("tag_types", "management_m") => settings.tag_types.management_m = on,
        ("tag_places", "chat") => settings.tag_places.chat = on,
        ("tag_places", "member_list") => settings.tag_places.member_list = on,
        ("tag_places", "voice_list") => settings.tag_places.voice_list = on,
        ("tag_places", "user_popout") => settings.tag_places.user_popout = on,
        ("tag_places", "user_profile") => settings.tag_places.user_profile = on,
        ("custom_titles", "owner") => {
            *settings
                .custom_titles
                .get_mut(dislarp_core::staff_tag::TagType::Owner)
                .unwrap() = value.to_string()
        }
        ("custom_titles", "group_owner") => {
            *settings
                .custom_titles
                .get_mut(dislarp_core::staff_tag::TagType::GroupOwner)
                .unwrap() = value.to_string()
        }
        ("custom_titles", "forum_creator") => {
            *settings
                .custom_titles
                .get_mut(dislarp_core::staff_tag::TagType::ForumCreator)
                .unwrap() = value.to_string()
        }
        ("custom_titles", "thread_creator") => {
            *settings
                .custom_titles
                .get_mut(dislarp_core::staff_tag::TagType::ThreadCreator)
                .unwrap() = value.to_string()
        }
        ("custom_titles", "admin") => {
            *settings
                .custom_titles
                .get_mut(dislarp_core::staff_tag::TagType::Admin)
                .unwrap() = value.to_string()
        }
        ("custom_titles", "management") => {
            *settings
                .custom_titles
                .get_mut(dislarp_core::staff_tag::TagType::Management)
                .unwrap() = value.to_string()
        }
        _ => return false,
    }
    true
}

fn set_read_all_field(
    settings: &mut dislarp_core::read_all_notifications::Settings,
    field: &str,
    value: &str,
) -> bool {
    match field {
        "add_clear_button" => settings.add_clear_button = bool_value(value).unwrap_or(false),
        "confirm_clear" => settings.confirm_clear = bool_value(value).unwrap_or(false),
        "batch_guilds" => settings.batch_guilds = bool_value(value).unwrap_or(false),
        "batch_muted" => settings.batch_muted = bool_value(value).unwrap_or(false),
        "batch_dms" => settings.batch_dms = bool_value(value).unwrap_or(false),
        "blacklist" => {
            settings.blacklist = value
                .split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(str::to_owned)
                .collect();
        }
        _ => return false,
    }
    true
}

fn set_extra_images_field(
    settings: &mut dislarp_core::extra_images::Settings,
    field: &str,
    value: &str,
) -> bool {
    match field {
        "enable_format_extension" => {
            settings.enable_format_extension = bool_value(value).unwrap_or(false)
        }
        _ => return false,
    }
    true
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
                // it silently. Its answer acknowledges, then enables. A
                // Privacy plugin asks what it keeps first; the answer applies
                // the plugin and its action (ClearURLs turns tracking
                // stripping on) together.
                if id == "clear-urls" && !on {
                    // Turning Clear URLs off must reach the app immediately;
                    // the privacy guard below is only for enabling.
                    let _ = cx.plugins.disable("clear-urls");
                    cx.dispatch(dislarp_core::application::Action::StripTracking(false));
                    sync_plugin_hooks(cx);
                    cx.touch();
                    return Task::none();
                }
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
                let changed = if on {
                    cx.plugins.enable(&id)
                } else {
                    cx.plugins.disable(&id)
                };
                match changed {
                    Ok(()) => {
                        if id == "clear-urls" {
                            cx.dispatch(dislarp_core::application::Action::StripTracking(on));
                        }
                        sync_plugin_hooks(cx);
                        if id == "message-logger" {
                            let mut settings = dislarp_core::message_logger::settings();
                            settings.on = on;
                            dislarp_core::message_logger::set(settings.clone());
                            cx.layout.message_logger = Some(settings.clone());
                            cx.keep("message_logger", &settings);
                        }
                        if id == "voice-messages" {
                            let settings = dislarp_core::voice_messages::settings();
                            cx.layout.voice_messages = Some(settings.clone());
                            cx.keep("voice_messages", &settings);
                        }
                        if id == "better-animations" {
                            let settings = dislarp_core::better_animations::settings();
                            cx.layout.better_animations = Some(settings.clone());
                            cx.keep("better_animations", &settings);
                        }
                        if on {
                            self.clear_plugin_note(&id);
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, plugin = %id, "plugin enable failed");
                        self.plugin_import_error = Some(error);
                    }
                }
            }
            Event::PrivacyConfirm => {
                if let Some(id) = self.plugin_privacy_pending.take() {
                    match cx.plugins.enable(&id) {
                        Ok(()) => {
                            // Enabling a privacy plugin is consent to what it
                            // does; ClearURLs' action must be applied now, not
                            // only on the next restart.
                            if id == "clear-urls" {
                                cx.dispatch(dislarp_core::application::Action::StripTracking(true));
                            }
                            sync_plugin_hooks(cx);
                            if id == "message-logger" {
                                let mut settings = dislarp_core::message_logger::settings();
                                settings.on = true;
                                dislarp_core::message_logger::set(settings.clone());
                                cx.layout.message_logger = Some(settings.clone());
                                cx.keep("message_logger", &settings);
                            }
                            if id == "voice-messages" {
                                let settings = dislarp_core::voice_messages::settings();
                                cx.layout.voice_messages = Some(settings.clone());
                                cx.keep("voice_messages", &settings);
                            }
                            self.plugin_import_error = None;
                        }
                        Err(error) => {
                            tracing::warn!(%error, plugin = %id, "plugin enable failed");
                            self.plugin_import_error = Some(error);
                        }
                    }
                }
            }
            Event::PrivacyCancel => {
                self.plugin_privacy_pending = None;
            }
            Event::RiskyConfirm => {
                if let Some(id) = self.plugin_risky_pending.take() {
                    match cx.plugins.acknowledge_risky(&id) {
                        Ok(()) => match cx.plugins.enable(&id) {
                            Ok(()) => {
                                sync_plugin_hooks(cx);
                                self.plugin_import_error = None;
                            }
                            Err(error) => {
                                tracing::warn!(%error, plugin = %id, "plugin enable failed");
                                self.plugin_import_error = Some(error);
                            }
                        },
                        Err(error) => self.plugin_import_error = Some(error),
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
                self.plugin_confirm = Some(PluginConfirm::ClearMessageLogger);
                self.set_plugin_note(
                    "message-logger",
                    "Clearing the Message Logger deletes the messages it keeps. This cannot be undone.",
                );
                cx.touch();
            }
            Event::ClearLoggerChannel(channel) => {
                if channel.trim().is_empty() {
                    self.set_plugin_note(
                        "message-logger",
                        "Type a channel ID first. Right-click a channel → Copy ID.",
                    );
                    cx.touch();
                    return Task::none();
                }
                self.plugin_confirm = Some(PluginConfirm::ClearLoggerChannel(channel.clone()));
                self.set_plugin_note(
                    "message-logger",
                    format!("Clearing the log for channel {channel} deletes its kept messages and edits. This cannot be undone."),
                );
                cx.touch();
            }
            Event::ClearLoggerMessage(item) => {
                if item.trim().is_empty() {
                    self.set_plugin_note(
                        "message-logger",
                        "Type a message ID first. Right-click a message → Copy ID.",
                    );
                    cx.touch();
                    return Task::none();
                }
                self.plugin_confirm = Some(PluginConfirm::ClearLoggerMessage(item.clone()));
                self.set_plugin_note(
                    "message-logger",
                    format!("Clearing message {item}'s history deletes its kept edits and deleted attachments. This cannot be undone."),
                );
                cx.touch();
            }
            Event::LoggerClearDraft(which, value) => {
                match which.as_str() {
                    "channel" => self.logger_clear_channel = value,
                    "message" => self.logger_clear_message = value,
                    _ => {}
                }
                cx.touch();
            }
            Event::TranslatorField(which, value) => {
                let mut settings = dislarp_core::translator::settings();
                match which.as_str() {
                    "endpoint" => settings.endpoint = value.trim().to_string(),
                    "api_key" => settings.api_key = value.trim().to_string(),
                    "region" => settings.region = value.trim().to_string(),
                    "deepl_paid" => settings.deepl_paid = value.trim() == "true",
                    "openai_model" => settings.openai_model = value.trim().to_string(),
                    "source" => settings.source_language = value.trim().to_string(),
                    "target" => settings.target_language = value.trim().to_string(),
                    "engine" => match dislarp_core::translator::Engine::from_id(&value) {
                        Some(engine) => settings.engine = engine,
                        None => return Task::none(),
                    },
                    "backup" => {
                        settings.backup_engine =
                            if value.trim() == "----" || value.trim().is_empty() {
                                None
                            } else {
                                match dislarp_core::translator::Engine::from_id(&value) {
                                    Some(engine) => Some(engine),
                                    None => return Task::none(),
                                }
                            };
                    }
                    "prefixes" => {
                        settings.prefixes = dislarp_core::translator::parse_prefix_list(&value);
                    }
                    "exceptions" => {
                        settings.exceptions = value
                            .split(',')
                            .map(str::trim)
                            .filter(|entry| !entry.is_empty())
                            .map(str::to_owned)
                            .collect();
                    }
                    "send_original" => settings.send_original = value.trim() == "true",
                    "show_original" => settings.show_original = value.trim() == "true",
                    "use_spoiler_in_original" => {
                        settings.use_spoiler_in_original = value.trim() == "true";
                    }
                    "use_per_chat" => settings.use_per_chat = value.trim() == "true",
                    "add_translate_button" => {
                        settings.add_translate_button = value.trim() == "true"
                    }
                    "add_quick_translate_button" => {
                        settings.add_quick_translate_button = value.trim() == "true"
                    }
                    "timeout" => match value.trim().parse::<u64>() {
                        Ok(seconds)
                            if (dislarp_core::translator::MIN_TIMEOUT_SECS
                                ..=dislarp_core::translator::MAX_TIMEOUT_SECS)
                                .contains(&seconds) =>
                        {
                            settings.timeout_secs = seconds;
                        }
                        _ => {
                            self.set_plugin_note(
                                "translator",
                                format!(
                                    "Timeout must be between {} and {} seconds.",
                                    dislarp_core::translator::MIN_TIMEOUT_SECS,
                                    dislarp_core::translator::MAX_TIMEOUT_SECS
                                ),
                            );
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
                            self.set_plugin_note(
                                "translator",
                                format!(
                                    "Maximum text length must be between {} and {} characters.",
                                    dislarp_core::translator::MIN_MAX_CHARS,
                                    dislarp_core::translator::MAX_MAX_CHARS
                                ),
                            );
                            cx.touch();
                            return Task::none();
                        }
                    },
                    _ => return Task::none(),
                }
                dislarp_core::translator::set(settings.clone());
                cx.layout.translator = Some(settings.clone());
                cx.keep("translator", &settings);
                self.clear_plugin_note("translator");
            }
            Event::TranslatorInput(value) => {
                self.plugin_translate_input = value;
            }
            Event::TranslateSubmit => {
                if self.plugin_translate_input.trim().is_empty() {
                    self.plugin_translate_error = Some("Type some text to translate.".to_string());
                    cx.touch();
                    return Task::none();
                }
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
            Event::TranslatorCopyResult => {
                if let Some(result) = &self.plugin_translate_result {
                    return iced::clipboard::write(result.clone());
                }
                cx.touch();
            }
            Event::TranslateDone(result) => {
                match result {
                    Ok(translated) => {
                        self.plugin_translate_result = Some(translated);
                        self.plugin_translate_error = None;
                    }
                    Err(error) => {
                        self.plugin_translate_result = None;
                        self.plugin_translate_error = Some(error);
                    }
                }
                cx.touch();
            }
            Event::ClearTranslatorCache => {
                self.plugin_confirm = Some(PluginConfirm::ClearTranslatorCache);
                self.set_plugin_note(
                    "translator",
                    "Clearing the translation cache deletes translations held in memory. This cannot be undone.",
                );
                cx.touch();
            }
            Event::TranslatorChannelField(which, value) => match which.as_str() {
                "channel" => self.translator_channel_id = value,
                "source" => self.translator_channel_source = value,
                "target" => self.translator_channel_target = value,
                "scope" => self.translator_language_scope = value,
                _ => {}
            },
            Event::AddTranslatorChannel => {
                let id = self.translator_channel_id.trim().to_string();
                let target = self.translator_channel_target.trim().to_string();
                let source = self.translator_channel_source.trim().to_string();
                let server = self.translator_language_scope == "server";
                if id.is_empty() || target.is_empty() {
                    self.set_plugin_note(
                        "translator",
                        if server {
                            "Enter a server id and a target language."
                        } else {
                            "Enter a channel id and a target language."
                        },
                    );
                } else {
                    let mut settings = dislarp_core::translator::settings();
                    let entry = dislarp_core::translator::ChannelLanguage {
                        source: if source.is_empty() {
                            "auto".to_string()
                        } else {
                            source
                        },
                        target,
                        auto: false,
                    };
                    if server {
                        settings.guild_languages.insert(id.clone(), entry);
                    } else {
                        settings.channel_languages.insert(id.clone(), entry);
                    }
                    dislarp_core::translator::set(settings.clone());
                    cx.layout.translator = Some(settings.clone());
                    cx.keep("translator", &settings);
                    self.set_plugin_note(
                        "translator",
                        if server {
                            format!("Saved the server's languages for {id}.")
                        } else {
                            format!("Saved the channel's languages for {id}.")
                        },
                    );
                    self.translator_channel_id.clear();
                    self.translator_channel_target.clear();
                    self.translator_channel_source.clear();
                }
                cx.touch();
            }
            Event::ToggleTranslatorAuto(channel, on) => {
                let mut settings = dislarp_core::translator::settings();
                let entry = settings
                    .channel_languages
                    .get_mut(&channel)
                    .or_else(|| settings.guild_languages.get_mut(&channel));
                if let Some(entry) = entry {
                    entry.auto = on;
                    let server = !settings.channel_languages.contains_key(&channel);
                    dislarp_core::translator::set(settings.clone());
                    cx.layout.translator = Some(settings);
                    cx.keep("translator", &cx.layout.translator);
                    self.set_plugin_note(
                        "translator",
                        if on {
                            format!(
                                "Automatic translation is on for {} {channel}; new messages there and outgoing messages are sent to the selected engine (Google by default, no key needed), up to 10 incoming messages and 5000 characters per minute. Results or errors show under each message.",
                                if server { "server" } else { "channel" }
                            )
                        } else {
                            format!(
                                "Automatic translation is off for {} {channel}.",
                                if server { "server" } else { "channel" }
                            )
                        },
                    );
                }
                cx.touch();
            }
            Event::RemoveTranslatorChannel(channel) => {
                self.plugin_confirm = Some(PluginConfirm::RemoveTranslatorChannel(channel));
                cx.touch();
            }
            Event::RemoveTranslatorServer(server) => {
                self.plugin_confirm = Some(PluginConfirm::RemoveTranslatorServer(server));
                cx.touch();
            }
            Event::PluginSetting(plugin, field, value) => {
                let applied = match plugin.as_str() {
                    "fake-nitro" => {
                        let mut settings = dislarp_core::plugins::fake_nitro::settings();
                        let ok = set_fake_nitro_field(&mut settings, &field, &value);
                        if ok {
                            dislarp_core::plugins::fake_nitro::set(settings.clone());
                            cx.layout.fake_nitro = Some(settings.clone());
                            cx.keep("fake_nitro", &settings);
                        }
                        ok
                    }
                    "fake-profile-themes" => {
                        let mut settings = dislarp_core::plugins::fake_profile_themes::settings();
                        let ok = set_fake_profile_themes_field(&mut settings, &field, &value);
                        if ok {
                            dislarp_core::plugins::fake_profile_themes::set(settings.clone());
                            cx.layout.fake_profile_themes = Some(settings.clone());
                            cx.keep("fake_profile_themes", &settings);
                        }
                        ok
                    }
                    "better-chat-names" => {
                        let mut settings = dislarp_core::chat_names::settings();
                        let ok = set_chat_names_field(&mut settings, &field, &value);
                        if ok {
                            dislarp_core::chat_names::set(settings.clone());
                            cx.layout.better_chat_names = Some(settings.clone());
                            cx.keep("better_chat_names", &settings);
                        }
                        ok
                    }
                    "staff-tag" => {
                        let mut settings = dislarp_core::staff_tag::settings();
                        let ok = set_staff_tag_field(&mut settings, &field, &value);
                        if ok {
                            dislarp_core::staff_tag::set(settings.clone());
                            cx.layout.staff_tag = Some(settings.clone());
                            cx.keep("staff_tag", &settings);
                        }
                        ok
                    }
                    "read-all-notifications-button" => {
                        let mut settings = dislarp_core::read_all_notifications::settings();
                        let ok = set_read_all_field(&mut settings, &field, &value);
                        if ok {
                            dislarp_core::read_all_notifications::set(settings.clone());
                            cx.layout.read_all_notifications = Some(settings.clone());
                            cx.keep("read_all_notifications", &settings);
                        }
                        ok
                    }
                    "embed-more-images" => {
                        let mut settings = dislarp_core::extra_images::settings();
                        let ok = set_extra_images_field(&mut settings, &field, &value);
                        if ok {
                            dislarp_core::extra_images::set(settings.clone());
                            cx.layout.embed_more_images = Some(settings.clone());
                            cx.keep("embed_more_images", &settings);
                        }
                        ok
                    }
                    "better-animations" => {
                        let mut settings = dislarp_core::better_animations::settings();
                        let ok = set_better_animations_field(&mut settings, &field, &value);
                        if ok {
                            dislarp_core::better_animations::set(settings.clone());
                            cx.layout.better_animations = Some(settings.clone());
                            cx.keep("better_animations", &settings);
                        }
                        ok
                    }
                    "gif-provider-switcher" => {
                        let mut settings = dislarp_core::gif_provider::settings();
                        let ok = match field.as_str() {
                            "timeout_secs" => match value.trim().parse::<u64>() {
                                Ok(seconds)
                                    if (dislarp_core::gif_provider::MIN_TIMEOUT_SECS
                                        ..=dislarp_core::gif_provider::MAX_TIMEOUT_SECS)
                                        .contains(&seconds) =>
                                {
                                    settings.timeout_secs = seconds;
                                    true
                                }
                                _ => false,
                            },
                            _ => false,
                        };
                        if ok {
                            dislarp_core::gif_provider::set(settings.clone());
                            cx.layout.gif_provider = Some(settings.clone());
                            cx.keep("gif_provider", &settings);
                        }
                        ok
                    }
                    _ => false,
                };
                if applied {
                    self.clear_plugin_note(&plugin);
                } else {
                    self.set_plugin_note(
                        &plugin,
                        format!("Could not apply “{field}”. Check the value and try again."),
                    );
                }
                cx.touch();
            }
            Event::TogglePluginAdvanced(plugin) => {
                self.toggle_plugin_advanced(&plugin);
                cx.touch();
            }
            Event::OpenPlugin(plugin) => {
                if plugin == "fake-profile-themes" {
                    // Upstream seeds its pickers from the account's bio 3y3
                    // and fetches the profile when the window opens.
                    let colors = cx
                        .state()
                        .account_profile
                        .as_ref()
                        .map(|profile| profile.bio.as_str())
                        .and_then(dislarp_core::plugins::fake_profile_themes::decode)
                        .unwrap_or([0, 0]);
                    self.fake_theme_primary = format!("#{:06x}", colors[0]);
                    self.fake_theme_accent = format!("#{:06x}", colors[1]);
                    self.fake_theme_picker = None;
                    self.fake_theme_hsv = [0.0; 3];
                    cx.dispatch(dislarp_core::application::Action::LoadOwnProfile);
                }
                self.plugin_open = Some(plugin);
                cx.touch();
            }
            Event::ClosePlugin => {
                self.plugin_open = None;
                self.plugin_confirm = None;
                self.fake_theme_picker = None;
                cx.touch();
            }
            Event::FakeThemeColour(which, value) => {
                match which.as_str() {
                    "primary" => {
                        if self.fake_theme_picker.as_deref() == Some("primary")
                            && let Some(colour) = dislarp_core::application::parse_colour(&value)
                                .ok()
                                .flatten()
                        {
                            self.fake_theme_hsv = crate::widgets::rgb_hsv(colour);
                        }
                        self.fake_theme_primary = value;
                    }
                    "accent" => {
                        if self.fake_theme_picker.as_deref() == Some("accent")
                            && let Some(colour) = dislarp_core::application::parse_colour(&value)
                                .ok()
                                .flatten()
                        {
                            self.fake_theme_hsv = crate::widgets::rgb_hsv(colour);
                        }
                        self.fake_theme_accent = value;
                    }
                    _ => return Task::none(),
                }
                self.clear_plugin_note("fake-profile-themes");
                cx.touch();
            }
            Event::FakeThemePicker(which) => {
                let opening = which
                    .as_deref()
                    .filter(|slot| matches!(*slot, "primary" | "accent"));
                if let Some(slot) = opening
                    && self.fake_theme_picker.as_deref() != Some(slot)
                {
                    self.fake_theme_picker = Some(slot.to_string());
                    let text = if slot == "primary" {
                        &self.fake_theme_primary
                    } else {
                        &self.fake_theme_accent
                    };
                    self.fake_theme_hsv = fake_profile_themes::picker_hsv(text);
                    cx.touch();
                    return iced::widget::operation::focus(iced::widget::Id::new(
                        crate::settings::appearance::COLOUR_CODE,
                    ));
                }
                if self.fake_theme_picker.take().is_some() {
                    cx.touch();
                }
            }
            Event::FakeThemeHsv(hsv) => {
                let Some(slot) = self.fake_theme_picker.clone() else {
                    return Task::none();
                };
                let hex = fake_profile_themes::picked_hex(hsv);
                match slot.as_str() {
                    "primary" => self.fake_theme_primary = hex,
                    "accent" => self.fake_theme_accent = hex,
                    _ => return Task::none(),
                }
                self.fake_theme_hsv = hsv;
                self.clear_plugin_note("fake-profile-themes");
                cx.touch();
            }
            Event::FakeThemeCopy => {
                match fake_profile_themes::encode_fields(
                    &self.fake_theme_primary,
                    &self.fake_theme_accent,
                ) {
                    Ok(encoded) => {
                        self.set_plugin_note(
                            "fake-profile-themes",
                            "Copied 3y3 to clipboard!",
                        );
                        cx.touch();
                        return iced::clipboard::write(encoded);
                    }
                    Err(error) => {
                        self.set_plugin_note("fake-profile-themes", error);
                        cx.touch();
                    }
                }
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
                if let Some(error) = dislarp_core::gif_provider::validate(&settings).err() {
                    self.set_plugin_note("gif-provider-switcher", error);
                } else {
                    self.clear_plugin_note("gif-provider-switcher");
                }
                cx.touch();
            }
            Event::GifProviderField(which, value) => {
                let mut settings = dislarp_core::gif_provider::settings();
                match which.as_str() {
                    "tenor_api_key" => settings.tenor_api_key = value.trim().to_string(),
                    "giphy_api_key" => settings.giphy_api_key = value.trim().to_string(),
                    _ => return Task::none(),
                }
                dislarp_core::gif_provider::set(settings.clone());
                cx.layout.gif_provider = Some(settings.clone());
                cx.keep("gif_provider", &settings);
                if let Some(error) = dislarp_core::gif_provider::validate(&settings).err() {
                    self.set_plugin_note("gif-provider-switcher", error);
                } else {
                    self.clear_plugin_note("gif-provider-switcher");
                }
                cx.touch();
            }
            Event::ClearGifProvider => {
                self.plugin_confirm = Some(PluginConfirm::ClearGifProvider);
                self.set_plugin_note(
                    "gif-provider-switcher",
                    "Clearing resets the provider to Tenor, clears custom keys, and resets the timeout to 15 seconds. Built-in keys are never removed.",
                );
                cx.touch();
            }
            Event::VoiceMessagesSetting(setting, on) => {
                if let Some(settings) = voice_messages_setting(&setting, on) {
                    if let Err(error) = dislarp_core::voice_messages::set(settings.clone()) {
                        self.set_plugin_note("voice-messages", error);
                        cx.touch();
                        return Task::none();
                    }
                    cx.layout.voice_messages = Some(settings.clone());
                    cx.keep("voice_messages", &settings);
                    self.clear_plugin_note("voice-messages");
                    cx.touch();
                }
            }
            Event::VoiceMessageMaxDuration(value) => {
                let mut settings = dislarp_core::voice_messages::settings();
                match value.trim().parse::<u64>() {
                    Ok(seconds)
                        if seconds == 0
                            || (dislarp_core::voice_messages::MIN_MAX_DURATION_SECS
                                ..=dislarp_core::voice_messages::MAX_MAX_DURATION_SECS)
                                .contains(&seconds) =>
                    {
                        settings.max_duration_secs = seconds;
                    }
                    _ => {
                        self.set_plugin_note(
                            "voice-messages",
                            "Maximum voice message length must be 0 (no limit) or between 5 and 600 seconds.",
                        );
                        cx.touch();
                        return Task::none();
                    }
                }
                if let Err(error) = dislarp_core::voice_messages::set(settings) {
                    self.set_plugin_note("voice-messages", error);
                    cx.touch();
                    return Task::none();
                }
                cx.layout.voice_messages = Some(settings);
                cx.keep("voice_messages", settings);
                self.clear_plugin_note("voice-messages");
                cx.touch();
            }
            Event::ClearVoiceMessages => {
                dislarp_core::voice_messages::clear_settings();
                let settings = dislarp_core::voice_messages::settings();
                cx.layout.voice_messages = Some(settings);
                cx.keep("voice_messages", settings);
                self.set_plugin_note(
                    "voice-messages",
                    "Cleared the saved voice message settings.",
                );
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
                settings.sticker_size =
                    dislarp_core::send_stickers_as_links::snap_sticker_size(size);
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
                self.plugin_confirm = Some(PluginConfirm::RemovePack(id));
                cx.touch();
            }
            Event::ConfirmPlugin(confirm) => {
                match confirm {
                    PluginConfirm::ClearMessageLogger => {
                        dislarp_core::message_logger::clear();
                        self.clear_plugin_note("message-logger");
                        self.set_plugin_note(
                            "message-logger",
                            "Cleared the Message Logger's kept messages.",
                        );
                        cx.dispatch(dislarp_core::application::Action::RefreshLogger);
                    }
                    PluginConfirm::ClearLoggerChannel(channel) => {
                        dislarp_core::message_logger::clear_channel(&channel);
                        self.clear_plugin_note("message-logger");
                        self.set_plugin_note(
                            "message-logger",
                            &format!("Cleared the log for channel {channel}."),
                        );
                        cx.dispatch(dislarp_core::application::Action::RefreshLogger);
                    }
                    PluginConfirm::ClearLoggerMessage(item) => {
                        dislarp_core::message_logger::clear_message(&item);
                        self.clear_plugin_note("message-logger");
                        self.set_plugin_note(
                            "message-logger",
                            &format!("Cleared the history for message {item}."),
                        );
                        cx.dispatch(dislarp_core::application::Action::RefreshLogger);
                    }
                    PluginConfirm::ClearTranslatorCache => {
                        dislarp_core::translator::clear_cache();
                        self.clear_plugin_note("translator");
                        self.plugin_translate_result = None;
                        self.set_plugin_note("translator", "Cleared the translation cache.");
                    }
                    PluginConfirm::ClearGifProvider => {
                        let settings = dislarp_core::gif_provider::Settings::default();
                        dislarp_core::gif_provider::set(settings.clone());
                        cx.layout.gif_provider = Some(settings.clone());
                        cx.keep("gif_provider", &settings);
                        self.clear_plugin_note("gif-provider-switcher");
                        self.set_plugin_note(
                            "gif-provider-switcher",
                            "Cleared the saved GIF provider settings; Tenor returns with its built-in key.",
                        );
                    }
                    PluginConfirm::RemoveTranslatorChannel(channel) => {
                        let mut settings = dislarp_core::translator::settings();
                        settings.channel_languages.remove(&channel);
                        dislarp_core::translator::set(settings.clone());
                        cx.layout.translator = Some(settings.clone());
                        cx.keep("translator", &settings);
                        self.clear_plugin_note("translator");
                        self.set_plugin_note(
                            "translator",
                            &format!("Removed the saved languages for channel {channel}."),
                        );
                    }
                    PluginConfirm::RemoveTranslatorServer(server) => {
                        let mut settings = dislarp_core::translator::settings();
                        settings.guild_languages.remove(&server);
                        dislarp_core::translator::set(settings.clone());
                        cx.layout.translator = Some(settings.clone());
                        cx.keep("translator", &settings);
                        self.clear_plugin_note("translator");
                        self.set_plugin_note(
                            "translator",
                            &format!("Removed the saved languages for server {server}."),
                        );
                    }
                    PluginConfirm::RemovePack(id) => {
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
                                    && let Some(sc) =
                                        crate::shortcuts::Shortcut::ALL.iter().find(|s| {
                                            s.label().eq_ignore_ascii_case(action)
                                                || format!("{s:?}").eq_ignore_ascii_case(action)
                                        })
                                {
                                    cx.layout.prefs.default_shortcut_overrides.remove(sc);
                                }
                            }
                            cx.keep(
                                "default_shortcut_overrides",
                                &cx.layout.prefs.default_shortcut_overrides,
                            );
                            crate::shortcuts::set_overrides(
                                &cx.layout.prefs.default_shortcut_overrides,
                            );
                        }
                        match cx.plugins.unregister_pack(&id) {
                            Ok(()) => {
                                self.plugin_import_error = None;
                                self.set_plugin_note(
                                    &id,
                                    "Removed the imported pack and its applied content.",
                                );
                            }
                            Err(error) => self.plugin_import_error = Some(error),
                        }
                    }
                }
                self.plugin_confirm = None;
                cx.touch();
            }
            Event::CancelPluginConfirm => {
                self.plugin_confirm = None;
                cx.touch();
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

/// A built-in plugin's own words: what it does, who wrote it and what to
/// know about it. The registry deliberately has no description field, so
/// this map is the UI's copy keyed by plugin id.
struct PluginInfo {
    description: &'static str,
    author: &'static str,
    help: &'static str,
}

fn plugin_info(id: &str) -> PluginInfo {
    match id {
        "direct-file-download" => PluginInfo {
            description: "Saves Discord attachment files straight to disk instead of opening them in a browser.",
            author: "I'm not playing in real life",
            help: "Only Discord's own CDN hosts are accepted; downloads keep the file name and never run code.",
        },
        "message-logger" => PluginInfo {
            description: "Keeps deleted messages and earlier edits visible in this client.",
            author: "rushii, Ven, AutumnVN, Nickyux, Kyuuhachi, sadan, f3tch",
            help: "Everything stays in memory on this device and is cleared when Dislarp closes or you clear the log.",
        },
        "translator" => PluginInfo {
            description: "Translates messages on demand, or automatically in channels you choose.",
            author: "DevilBro (Mirco Wittrien)",
            help: "Google works with no key. DeepSeek and OpenAI-compatible need your own key; LibreTranslate needs its endpoint, and OpenAI-compatible takes an optional endpoint override.",
        },
        "gif-provider-switcher" => PluginInfo {
            description: "Uses Tenor or Giphy for the GIF picker instead of Discord's default.",
            author: "Lunascape, Ven",
            help: "Built-in public keys mean no account or key setup; you can optionally use your own Tenor or Giphy key instead, and searches go straight to the provider you pick.",
        },
        "voice-messages" => PluginInfo {
            description: "Records and sends voice messages from your microphone.",
            author: "Ven, Vap, Nickyux",
            help: "Recordings stay in memory until Send; the length limit and microphone settings are saved on this device.",
        },
        "clear-urls" => PluginInfo {
            description: "Removes tracking parameters from links.",
            author: "adryd, thororen",
            help: "It only removes tracking parameters from links; it keeps no history and needs no account.",
        },
        "send-stickers-as-links" => PluginInfo {
            description: "Sends stickers as image links so they work without permission.",
            author: "Skamt",
            help: "Risky because it can bypass sticker/embed checks; the options control when links are sent.",
        },
        "embed-more-images" => PluginInfo {
            description: "Shows images in more places and formats.",
            author: "Knew",
            help: "Local extension matching; AVIF is recognized but this build has no AVIF decoder, so that preview falls back.",
        },
        "better-chat-names" => PluginInfo {
            description: "Reads server nicknames more naturally (capitalisation, separators).",
            author: "Break",
            help: "Changes how names are shown; it never changes the underlying Discord name.",
        },
        "staff-tag" => PluginInfo {
            description: "Shows a staff badge next to staff names.",
            author: "DevilBro (Mirco Wittrien)",
            help: "Shows a crown or role-coloured STAFF tag in chat, member list, voice list, profiles and popouts, per server permissions and your title settings.",
        },
        "fake-nitro" => PluginInfo {
            description: "Sends fake emojis and stickers, and bypasses emoji, sticker and stream-quality limits locally.",
            author: "ArjixWasTaken, D3SOX, Ven, fawn, Captain, Nuckyz, AutumnVN, sadan",
            help: "Risky: it lets this client use emojis and stickers across servers and stream in Nitro quality; other people see no difference and enabling asks you to accept the Discord risk. It never spoofs your account's real subscription.",
        },
        "fake-profile-themes" => PluginInfo {
            description: "Lets you set a profile theme without Nitro; visible only in this client.",
            author: "Alyxia Sother, Remty",
            help: "Reads the invisible 3y3 text; it does not change your bio.",
        },
        "read-all-notifications-button" => PluginInfo {
            description: "Adds a Read all button to the server list and a Clear button to the Mentions tab.",
            author: "DevilBro",
            help: "Bulk read actions are optional per scope and can be confirmed; blacklisted servers are skipped.",
        },
        "better-animations" => PluginInfo {
            description: "Smoother, configurable animations across the client.",
            author: "okdevme, arg0NNY",
            help: "General settings are here; per-surface packs are managed by the animation packs. This plugin must be on for them to apply.",
        },
        _ => PluginInfo {
            description: "A built-in plugin that changes how Dislarp works when it is on.",
            author: "Dislarp",
            help: "It needs no account and keeps its settings on this device.",
        },
    }
}

/// Human permission wording, never the raw enum name.
fn permission_words(permission: PluginPermission) -> &'static str {
    match permission {
        PluginPermission::Network => "uses the internet",
        PluginPermission::Storage => "saves settings on this device",
        PluginPermission::Ui => "changes the interface",
        PluginPermission::Clipboard => "reads and writes the clipboard",
    }
}

fn permission_summary(manifest: &PluginManifest) -> String {
    if manifest.permissions.is_empty() {
        return "no permissions".to_string();
    }
    manifest
        .permissions
        .iter()
        .map(|permission| permission_words(*permission))
        .collect::<Vec<_>>()
        .join("; ")
}

fn class_label(class: PluginClass) -> &'static str {
    match class {
        PluginClass::Safe => "Safe",
        PluginClass::Privacy => "Privacy",
        PluginClass::Risky => "Risky (needs acknowledgement)",
        PluginClass::Pack => "Pack",
    }
}

fn advanced_plugin(id: &str) -> bool {
    matches!(id, "translator")
}

/// A plugin window's note while the plugin is off.
fn disabled_plugin_note(id: &str) -> Option<&'static str> {
    match id {
        "message-logger" => {
            Some("Enable the Message Logger plugin to keep deleted messages and edits.")
        }
        "translator" => Some("Enable the Translator plugin to translate messages."),
        "gif-provider-switcher" => {
            Some("Enable the GIF Provider Switcher plugin to use another GIF provider.")
        }
        "voice-messages" => {
            Some("Enable the Voice Messages plugin to record and send voice messages.")
        }
        "send-stickers-as-links" => {
            Some("Enable the Send Stickers As Links plugin to use these options.")
        }
        "direct-file-download" => {
            Some("Enable Direct File Download to accept Discord attachment downloads.")
        }
        "clear-urls" => {
            Some("Enable Clear URLs to strip tracking parameters from links before they open.")
        }
        "embed-more-images" => {
            Some("Enable Embed More Images to preview more image formats in chat.")
        }
        "better-chat-names" => Some("Enable Better Chat Names to tidy displayed names."),
        "staff-tag" => Some("Enable Staff Tag to show owner/admin/moderator tags."),
        "read-all-notifications-button" => {
            Some("Enable Read All Notifications Button to add bulk read controls.")
        }
        "fake-nitro" => Some(
            "Enable FakeNitro to send custom emojis and stickers without Nitro and stream in Nitro quality in this client. Other people see no difference.",
        ),
        "fake-profile-themes" => Some("Enable Fake Profile Themes to apply 3y3 theme colours."),
        "better-animations" => Some("Enable Better Animations to use its motion settings."),
        _ => None,
    }
}

/// A form field inside a plugin window: 14 px text on the sunken ground.
fn plugin_field<'a, M: Clone + 'a>(
    theme: &Theme,
    id: impl Into<iced::widget::Id>,
    placeholder: &str,
    value: &str,
) -> text_input::TextInput<'a, M> {
    controls::field(theme, id, placeholder, value, false, true)
        .size(14)
        .padding([8, 10])
}

/// The plugin settings window's header line for one plugin.
fn plugin_meta(manifest: &PluginManifest) -> String {
    let info = plugin_info(&manifest.id);
    format!(
        "By {} · {} · Permissions: {}",
        info.author,
        class_label(manifest.class),
        permission_summary(manifest)
    )
}

impl<'a> Page<'a> {
    /// A plugin's card: its name, description, author and permissions in a
    /// clickable card with its own enable switch beside them.
    fn plugin_card(self, manifest: &PluginManifest, on: bool) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let info = plugin_info(&manifest.id);
        let body = column![
            row![
                text(manifest.name.clone())
                    .size(15)
                    .font(BOLD)
                    .color(theme.text)
                    .width(Length::Fill),
                text(class_label(manifest.class))
                    .size(12)
                    .color(theme.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(info.description).size(13).color(theme.secondary),
            row![
                text(format!("By {}", info.author))
                    .size(12)
                    .color(theme.muted),
                Space::new().width(Length::Fill),
                text(permission_summary(manifest))
                    .size(12)
                    .color(theme.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(4)
        .width(Length::Fill);
        let open = crate::app::settings(SettingsEvent::Plugins(Event::OpenPlugin(
            manifest.id.clone(),
        )));
        let face = button(body)
            .padding(12)
            .width(Length::Fill)
            .on_press(open)
            .style(controls::lit_style(None, theme.hover, 6.0));
        let toggle = form::toggle(
            theme,
            on,
            Some(crate::app::settings(SettingsEvent::Plugins(Event::Toggle(
                manifest.id.clone(),
                !on,
            )))),
        );
        let rest = theme.raised;
        let edge = theme.line;
        container(
            row![
                face,
                container(toggle).padding(iced::Padding {
                    left: 12.0,
                    right: 12.0,
                    ..iced::Padding::ZERO
                })
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(rest.into()),
            border: crate::style::edge(edge, 8.0),
            ..Default::default()
        })
        .into()
    }

    pub(in crate::settings) fn plugins_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let mut parts: Vec<Element<'a, Message>> = vec![
            form::title(theme, "Plugins"),
            form::note(
                theme,
                "Built-in plugins and imported data-only packs. Click a plugin to open its own settings; use the switch to turn it on or off. Privacy plugins ask what they keep before enabling, and risky ones ask you to accept the Discord risk.",
            ),
        ];

        let reg = &self.cx.plugins;
        let working: Vec<_> = reg
            .list()
            .into_iter()
            .filter(|m| reg.is_implemented(&m.id))
            .cloned()
            .collect();
        parts.push(form::heading(theme, "Built-in plugins"));
        if working.is_empty() {
            parts.push(form::note(
                theme,
                "No plugins are registered on this build. Built-in plugins should always appear here; reinstall or update Dislarp if this stays empty.",
            ));
        } else {
            let mut cards = column![].spacing(8).width(Length::Fill);
            for m in &working {
                let on = reg.is_enabled(&m.id);
                cards = cards.push(self.plugin_card(m, on));
            }
            parts.push(cards.into());
        }

        // Installed packs.
        let packs = reg.packs();
        if !packs.is_empty() {
            parts.push(form::heading(theme, "Installed packs"));
            let mut rows = column![].spacing(8).width(Length::Fill);
            for p in packs {
                rows = rows.push(form::card(
                    theme,
                    row![
                        text(format!("{} v{} ({})", p.name, p.version, p.id))
                            .size(13)
                            .color(theme.text)
                            .width(Length::Fill),
                        controls::action(
                            theme,
                            "Remove",
                            controls::Kind::Danger,
                            Some(crate::app::settings(SettingsEvent::Plugins(
                                Event::RemovePack(p.id.clone())
                            ))),
                        )
                        .small(),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ));
            }
            parts.push(rows.into());
        }

        parts.push(self.packs_section());
        form::page(parts)
    }

    /// Packs: the online index, import from a file or JSON, and the preview
    /// of a pack before it is installed.
    fn packs_section(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let mut parts: Vec<Element<'a, Message>> = vec![form::heading(theme, "Online packs")];
        parts.push(form::note(
            theme,
            "Loads the pack index from the Dislarp repository over HTTPS. Nothing downloads until you press Fetch, the SHA-256 is verified before the pack is read, and each pack is shown for preview and explicit Install. Nothing updates by itself.",
        ));
        parts.push(
            controls::action(
                theme,
                if self.s.plugin_index_loading {
                    "Loading online packs…"
                } else {
                    "Load online packs"
                },
                controls::Kind::Plain,
                (!self.s.plugin_index_loading)
                    .then(|| crate::app::settings(SettingsEvent::Plugins(Event::FetchIndex))),
            )
            .into(),
        );
        if let Some(err) = &self.s.plugin_index_error {
            parts.push(form::note_in(err.clone(), theme.danger_text));
        }
        let mut entries = column![].spacing(8).width(Length::Fill);
        for entry in &self.s.plugin_index_entries {
            let name = sanitize_field(&entry.name, 128);
            let version = sanitize_field(&entry.version, 32);
            let id = sanitize_field(&entry.id, 64);
            let sha = entry
                .sha256
                .as_deref()
                .map(|sha| sanitize_field(sha, 64))
                .unwrap_or_else(|| "none (fetch refused)".to_string());
            entries = entries.push(form::card(
                theme,
                column![
                    row![
                        text(format!("{} v{} · {:?} · {}", name, version, entry.kind, id))
                            .size(13)
                            .color(theme.text)
                            .width(Length::Fill),
                        controls::action(
                            theme,
                            "Fetch",
                            controls::Kind::Plain,
                            Some(crate::app::settings(SettingsEvent::Plugins(
                                Event::FetchEntry(entry.clone())
                            ))),
                        )
                        .small(),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(format!("SHA-256: {sha}")).size(11).color(theme.muted),
                ]
                .spacing(4),
            ));
        }
        if self.s.plugin_index_entries.is_empty() {
            // Nothing loaded yet: no empty card.
        } else {
            parts.push(entries.into());
        }

        parts.push(form::heading(theme, "Import a pack"));
        parts.push(
            row![
                controls::action(
                    theme,
                    "Choose file…",
                    controls::Kind::Plain,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::ImportFile
                    ))),
                ),
                plugin_field(theme, "plugin-path", "File path", &self.s.plugin_path)
                    .on_input(
                        |v| crate::app::settings(SettingsEvent::Plugins(Event::ImportPath(v)))
                    )
                    .width(Length::Fill),
                controls::action(
                    theme,
                    "Load",
                    controls::Kind::Plain,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::LoadPath
                    ))),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
        parts.push(form::note(theme, "Or paste pack JSON:"));
        parts.push(
            plugin_field(
                theme,
                "plugin-paste",
                "Paste pack JSON here…",
                &self.s.plugin_paste,
            )
            .on_input(|v| crate::app::settings(SettingsEvent::Plugins(Event::ImportPaste(v))))
            .into(),
        );
        if let Some(err) = &self.s.plugin_import_error {
            parts.push(form::note_in(err.clone(), theme.danger_text));
        }

        if let Some(pack) = &self.s.plugin_preview {
            parts.push(form::heading(theme, "Preview"));
            let name = sanitize_field(&pack.name, 128);
            let author = pack.author.clone().map(|a| sanitize_field(&a, 128));
            let desc = pack.description.clone().map(|d| sanitize_field(&d, 512));
            let ver = sanitize_field(&pack.version, 32);
            let sha = pack.sha256.clone().unwrap_or_else(|| "—".to_string());
            let mut info_rows = column![
                text(format!("Name: {name}")).size(13).color(theme.text),
                text(format!(
                    "Author: {}",
                    author.unwrap_or_else(|| "—".to_string())
                ))
                .size(13)
                .color(theme.text),
                text(format!("Version: {ver}")).size(13).color(theme.text),
            ]
            .spacing(4);
            if let Some(d) = desc {
                info_rows =
                    info_rows.push(text(format!("Description: {d}")).size(13).color(theme.text));
            }
            info_rows = info_rows.push(text(format!("SHA-256: {sha}")).size(11).color(theme.muted));
            parts.push(form::card(theme, info_rows));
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
                    parts.push(form::note_in(
                        format!("Skipped bindings (unknown action): {}", skipped.join(", ")),
                        theme.danger_text,
                    ));
                }
            }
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
                parts.push(form::note(
                    theme,
                    format!(
                        "  colours: {}",
                        t.colours.keys().cloned().collect::<Vec<_>>().join(", ")
                    ),
                ));
            }
            if !pack.plugins.is_empty() {
                parts.push(
                    text("Plugins in this pack")
                        .size(13)
                        .color(theme.text)
                        .into(),
                );
            }
            for m in &pack.plugins {
                parts.push(form::note(
                    theme,
                    format!(
                        "  - {} (v{}) — {}",
                        sanitize_field(&m.name, 128),
                        sanitize_field(&m.version, 32),
                        permission_summary(m)
                    ),
                ));
            }
            parts.push(form::note_in(
                "Preview ready — review the details, then Install when you are happy. Nothing is applied before Install.",
                theme.live,
            ));
            parts.push(
                row![
                    controls::action(
                        theme,
                        "Install",
                        controls::Kind::Primary,
                        Some(crate::app::settings(SettingsEvent::Plugins(
                            Event::PreviewConfirm
                        ))),
                    ),
                    controls::action(
                        theme,
                        "Cancel",
                        controls::Kind::Ghost,
                        Some(crate::app::settings(SettingsEvent::Plugins(
                            Event::PreviewCancel
                        ))),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
        }

        // Planned (not-yet-implemented) plugins: names only, no toggles.
        let reg = &self.cx.plugins;
        let planned: Vec<_> = reg
            .list()
            .into_iter()
            .filter(|m| !reg.is_implemented(&m.id))
            .cloned()
            .collect();
        if !planned.is_empty() {
            parts.push(form::heading(theme, "Not implemented"));
            for m in &planned {
                let info = plugin_info(&m.id);
                parts.push(text(m.name.clone()).size(13).color(theme.text).into());
                parts.push(form::note(theme, info.description));
                parts.push(form::note(
                    theme,
                    "This built-in is not implemented yet; it stays off.",
                ));
            }
        }
        column(parts).spacing(12).width(Length::Fill).into()
    }

    /// The plugin settings window over the Plugins page, when one is open.
    pub(in crate::settings) fn plugin_window(self) -> Option<Element<'a, Message>> {
        let id = self.s.plugin_open.as_deref()?;
        let reg = &self.cx.plugins;
        let manifest = reg.list().into_iter().find(|m| m.id == id).cloned()?;
        let theme = self.cx.look.theme;
        let on = reg.is_enabled(&manifest.id);
        let info = plugin_info(&manifest.id);
        let close = || crate::app::settings(SettingsEvent::Plugins(Event::ClosePlugin));
        let mut parts: Vec<Element<'a, Message>> = vec![
            self.cx
                .look
                .dialog_head(format!("{} settings", manifest.name), close()),
            text(info.description).size(14).color(theme.text).into(),
            form::note(theme, plugin_meta(&manifest)),
            form::note(theme, info.help),
            switch(
                "Enabled",
                on,
                Some(crate::app::settings(SettingsEvent::Plugins(Event::Toggle(
                    manifest.id.clone(),
                    !on,
                )))),
            )
            .description(if on {
                "On. The settings below apply while the plugin is on."
            } else {
                "Off. Turn it on to use its settings."
            })
            .view(self.cx.look),
        ];
        if on {
            parts.extend(self.plugin_settings(&manifest.id));
        } else if let Some(disabled) = disabled_plugin_note(&manifest.id) {
            parts.push(form::note(theme, disabled));
        }
        if let Some(note) = self.s.plugin_note(&manifest.id) {
            parts.push(form::note_in(note.to_string(), theme.accent));
        }
        parts.push(
            row![
                Space::new().width(Length::Fill),
                controls::action(
                    theme,
                    "Back to plugins",
                    controls::Kind::Ghost,
                    Some(close())
                )
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
        let width = (self.cx.look.window.width - 32.0).min(620.0);
        Some(self.cx.look.framed(parts, width, close()))
    }

    /// A destructive plugin action's confirmation, over the page or window.
    pub(in crate::settings) fn plugin_confirm_dialog(self) -> Option<Element<'a, Message>> {
        let confirm = self.s.plugin_confirm.clone()?;
        let theme = self.cx.look.theme;
        let (what, warning) = match &confirm {
            PluginConfirm::ClearMessageLogger => (
                "This deletes every message the Message Logger keeps in memory.".to_string(),
                "They are not written to disk, so nothing is lost elsewhere.".to_string(),
            ),
            PluginConfirm::ClearLoggerChannel(channel) => (
                format!("This deletes the log entries for channel {channel}."),
                "They are not written to disk, so nothing is lost elsewhere.".to_string(),
            ),
            PluginConfirm::ClearLoggerMessage(item) => (
                format!("This deletes the saved history for message {item}."),
                "They are not written to disk, so nothing is lost elsewhere.".to_string(),
            ),
            PluginConfirm::ClearTranslatorCache => (
                "This deletes the translations held in memory.".to_string(),
                "They are not saved anywhere; translating again refills the cache.".to_string(),
            ),
            PluginConfirm::ClearGifProvider => (
                "This resets the GIF provider to Tenor and the timeout to 15 seconds.".to_string(),
                "Custom Tenor and Giphy keys are cleared too; built-in keys are never removed or sent to you.".to_string(),
            ),
            PluginConfirm::RemoveTranslatorChannel(channel) => (
                format!("This removes the saved languages for channel {channel}."),
                "Messages in that channel go back to the general source and target.".to_string(),
            ),
            PluginConfirm::RemoveTranslatorServer(server) => (
                format!("This removes the saved languages for server {server}."),
                "Its channels go back to the general source and target unless they have their own.".to_string(),
            ),
            PluginConfirm::RemovePack(id) => (
                format!("This removes imported pack {id} and un-applies its theme or keybinds."),
                "Changes it applied cannot be restored from this dialog.".to_string(),
            ),
        };
        let cancel = || crate::app::settings(SettingsEvent::Plugins(Event::CancelPluginConfirm));
        let mut parts: Vec<Element<'a, Message>> = vec![
            self.cx.look.dialog_head("Are you sure?", cancel()),
            text(what).size(14).color(theme.text).into(),
            form::note(theme, warning),
        ];
        let plugin_id = match &confirm {
            PluginConfirm::ClearMessageLogger
            | PluginConfirm::ClearLoggerChannel(_)
            | PluginConfirm::ClearLoggerMessage(_) => Some("message-logger"),
            PluginConfirm::ClearTranslatorCache
            | PluginConfirm::RemoveTranslatorChannel(_)
            | PluginConfirm::RemoveTranslatorServer(_) => Some("translator"),
            PluginConfirm::ClearGifProvider => Some("gif-provider-switcher"),
            PluginConfirm::RemovePack(id) => Some(id.as_str()),
        };
        if let Some(note) = plugin_id.and_then(|id| self.s.plugin_note(id)) {
            parts.push(form::note(theme, note.to_string()));
        }
        parts.push(
            row![
                Space::new().width(Length::Fill),
                controls::action(theme, "Cancel", controls::Kind::Ghost, Some(cancel())),
                controls::action(
                    theme,
                    "Confirm",
                    controls::Kind::Danger,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::ConfirmPlugin(confirm)
                    ))),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
        let width = (self.cx.look.window.width - 32.0).min(440.0);
        Some(self.cx.look.framed(parts, width, cancel()))
    }

    /// The controls inside a plugin's own settings window.
    fn plugin_settings(self, id: &str) -> Vec<Element<'a, Message>> {
        match id {
            "message-logger" => self.message_logger_settings(),
            "translator" => self.translator_settings(),
            "gif-provider-switcher" => self.gif_settings(),
            "voice-messages" => self.voice_settings(),
            "send-stickers-as-links" => self.send_stickers_settings(),
            "direct-file-download" => self.direct_file_settings(),
            "clear-urls" => self.clear_urls_settings(),
            "embed-more-images" => self.embed_more_settings(),
            "better-chat-names" => self.better_chat_names_settings(),
            "staff-tag" => self.staff_tag_settings(),
            "read-all-notifications-button" => self.read_all_settings(),
            "fake-nitro" => self.fake_nitro_settings(),
            "fake-profile-themes" => self.fake_profile_themes_settings(),
            "better-animations" => self.better_animations_settings(),
            _ => Vec::new(),
        }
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
    use super::disabled_plugin_note;
    use super::parse_combo_to_core_shortcut;
    use super::plugin_info;
    use super::set_fake_nitro_field;
    use dislarp_core::plugins::fake_nitro;

    #[test]
    fn every_builtin_plugin_has_card_copy_and_an_off_note() {
        for id in [
            "direct-file-download",
            "message-logger",
            "translator",
            "gif-provider-switcher",
            "voice-messages",
            "clear-urls",
            "send-stickers-as-links",
            "embed-more-images",
            "better-chat-names",
            "staff-tag",
            "fake-nitro",
            "fake-profile-themes",
            "read-all-notifications-button",
            "better-animations",
        ] {
            let info = plugin_info(id);
            assert!(!info.description.is_empty(), "{id} description");
            assert!(!info.author.is_empty(), "{id} author");
            assert!(!info.help.is_empty(), "{id} help");
            assert!(disabled_plugin_note(id).is_some(), "{id} off note");
        }
    }

    #[test]
    fn fake_nitro_settings_wire_all_eleven_fields() {
        let mut defaults = fake_nitro::Settings::default();
        assert!(!set_fake_nitro_field(
            &mut defaults,
            "enable_emoji_bypass",
            "maybe"
        ));
        assert!(
            defaults.enable_emoji_bypass,
            "bad bool leaves the field alone"
        );

        let mut settings = fake_nitro::Settings::default();
        for (field, value) in [
            ("enable_emoji_bypass", "false"),
            ("emoji_size", "128"),
            ("transform_emojis", "false"),
            ("enable_sticker_bypass", "false"),
            ("sticker_size", "96"),
            ("transform_stickers", "false"),
            ("transform_compound_sentence", "true"),
            ("enable_stream_quality_bypass", "false"),
            ("use_hyper_links", "false"),
            ("hyper_link_text", "[{{NAME}}]"),
            ("disable_embed_permission_check", "true"),
        ] {
            assert!(set_fake_nitro_field(&mut settings, field, value), "{field}");
        }
        assert_eq!(
            settings,
            fake_nitro::Settings {
                enable_emoji_bypass: false,
                emoji_size: 128,
                transform_emojis: false,
                enable_sticker_bypass: false,
                sticker_size: 96,
                transform_stickers: false,
                transform_compound_sentence: true,
                enable_stream_quality_bypass: false,
                use_hyper_links: false,
                hyper_link_text: "[{{NAME}}]".to_string(),
                disable_embed_permission_check: true,
            }
        );
        assert!(!set_fake_nitro_field(&mut settings, "emoji_size", "wide"));
        assert!(!set_fake_nitro_field(&mut settings, "unknown", "true"));
    }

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
