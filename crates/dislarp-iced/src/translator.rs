//! The window's side of the Translator: per-channel automatic translation
//! for new messages in the open room, and the translation line under each
//! message while it waits, shows its result, or shows an error.
//!
//! Only new messages in the open channel are sent for Auto, and only while
//! the Translator plugin is on and that channel has Auto on. Code blocks and
//! URLs are stripped by the core, which also enforces the per-minute caps.
//! History already loaded when a room opens is not sent.

use std::collections::{HashMap, HashSet};

use iced::Task;

use dislarp_core::application::Action;

use crate::app::{App, Message};

/// What separates the texts a message's translation carries: the body, the
/// reply it quotes, and each embed's title, description, field names and
/// values, and footer. The provider returns the parts in the same order, so
/// the line can show each one where the message has it.
pub(crate) const SEP: &str = "\n__DISLARP_TRANSLATION_SEGMENT__\n";

/// One part of a message sent for translation, with where it belongs in the
/// message: the body, the reply's quote, or an embed's title/description,
/// field name/value, or footer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// The message body.
    Body,
    /// The message reply's quoted message.
    Reply,
    /// An embed's title, at `embed`.
    EmbedTitle { embed: usize },
    /// An embed's description, at `embed`.
    EmbedDescription { embed: usize },
    /// An embed field's name at `embed`, field `field`.
    EmbedFieldName { embed: usize, field: usize },
    /// An embed field's value at `embed`, field `field`.
    EmbedFieldValue { embed: usize, field: usize },
    /// An embed's footer, at `embed`.
    EmbedFooter { embed: usize },
}

/// What a message's translation holds: the languages it went between and
/// the parts sent, kept so the line and any embeds can put each translated
/// part back where the original had it.
#[derive(Clone, Debug)]
pub struct Entry {
    /// The room (channel or thread) the message belongs to.
    pub room: String,
    /// The source language as a code (`auto` stays `auto`).
    pub source: String,
    /// The target language as a code.
    pub target: String,
    /// The parts sent, in order, with their places in the message.
    pub parts: Vec<(Part, String)>,
}

impl Entry {
    /// The text sent, the parts joined by [`SEP`].
    pub fn payload(&self) -> String {
        self.parts
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>()
            .join(SEP)
    }
}

/// What a message's translation shows under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The request was sent and no answer came back yet.
    Pending,
    /// The translated text.
    Done(String),
    /// Why the request failed.
    Error(String),
}

impl State {
    /// The text a message shows for this state, if any.
    pub fn line(&self) -> Option<String> {
        match self {
            Self::Pending => Some("Translating…".to_string()),
            Self::Done(text) => Some(format!("Translated: {text}")),
            Self::Error(error) => Some(format!("Translation failed: {error}")),
        }
    }
}

/// What a translated message puts back in its body, reply quote and
/// embeds, laid out once when the answer arrives so the message can borrow
/// it for the whole frame it's drawn in.
#[derive(Clone, Debug, Default)]
pub struct Rendered {
    /// The translated body, if the message had one.
    pub body: Option<crate::markdown::Body>,
    /// The translated reply quote, if the message had one.
    pub reply: Option<String>,
    /// The translated embeds, in the message's embed order.
    pub embeds: Vec<(dislarp_core::chat::Embed, crate::timeline::EmbedText)>,
}

/// The open room's translation lines, by message item, and the messages
/// already offered to Auto or translated by hand.
#[derive(Default)]
pub struct Translations {
    /// The room the items belong to; a different room clears the rest.
    pub room: Option<String>,
    /// The state shown under each message item.
    pub states: HashMap<String, State>,
    /// What each message was sent as, and between which languages, so the
    /// translated body, reply and embeds can go back to their places.
    requests: HashMap<String, Entry>,
    /// The translated body, reply and embeds laid out, by message item.
    rendered: HashMap<String, Rendered>,
    /// Items already tried in this room, so Auto sends each new message
    /// once, even when the answer was cached, skipped or failed.
    attempted: HashSet<String>,
    /// An outgoing message is being translated for this room before sending.
    pub outgoing: Option<String>,
}

impl Translations {
    /// The state shown under message `item`, if any.
    pub fn state(&self, item: &str) -> Option<&State> {
        self.states.get(item)
    }

    /// Shows `state` under message `item`.
    pub fn set(&mut self, item: &str, state: State) {
        self.states.insert(item.to_string(), state);
    }

    /// Remembers what `item` was sent as and between which languages, so
    /// its result's parts can go back to body, reply and embeds.
    pub fn set_request(&mut self, item: &str, entry: Entry) {
        self.requests.insert(item.to_string(), entry);
    }

    /// The request for message `item`, if one is shown.
    pub fn request(&self, item: &str) -> Option<&Entry> {
        self.requests.get(item)
    }

    /// Remembers `item`'s translated body, reply and embeds, laid out.
    pub fn set_rendered(&mut self, item: &str, rendered: Rendered) {
        self.rendered.insert(item.to_string(), rendered);
    }

    /// `item`'s translated body, reply and embeds, if laid out.
    pub fn rendered(&self, item: &str) -> Option<&Rendered> {
        self.rendered.get(item)
    }

    /// Forgets the line and the request under message `item`, without letting
    /// Auto send it again.
    pub fn remove(&mut self, item: &str) {
        self.states.remove(item);
        self.requests.remove(item);
        self.rendered.remove(item);
    }
}

/// The settings a room translates with: per-channel and per-server overrides
/// when `use_per_chat` is on, otherwise the general settings (no overrides).
/// Guild overrides are keyed by guild id and apply to its channels that have
/// no channel entry of their own, as upstream Translator's `guildLanguages`.
pub fn effective_settings(
    settings: &dislarp_core::translator::Settings,
    room: &str,
) -> dislarp_core::translator::Settings {
    if !settings.use_per_chat {
        return settings.clone();
    }
    dislarp_core::translator::settings_for_channel(settings, room)
}

/// Whether the message hover's quick-translate button is on.
pub fn quick_translate_enabled(settings: &dislarp_core::translator::Settings) -> bool {
    dislarp_core::translator::enabled() && settings.add_quick_translate_button
}

/// Whether the composer's translate button is on.
pub fn translate_button_enabled(settings: &dislarp_core::translator::Settings) -> bool {
    dislarp_core::translator::enabled() && settings.add_translate_button
}

/// Whether any part of `message` (its body, reply quote or embeds) has text
/// worth sending to a translator.
pub fn has_content(message: &dislarp_core::chat::ChatMessage) -> bool {
    !message.body.is_empty()
        || message
            .reply
            .as_ref()
            .is_some_and(|reply| !reply.body.is_empty())
        || message.embeds.iter().any(|embed| {
            !embed.title.is_empty()
                || !embed.description.is_empty()
                || !embed.footer.is_empty()
                || embed
                    .fields
                    .iter()
                    .any(|field| !field.name.is_empty() || !field.value.is_empty())
        })
}

/// What a message is sent as, between its resolved source and target, if
/// anything in it is worth translating. `None` when the plugin is off, the
/// two languages are the same, or the message has no text.
pub fn entry_for(
    settings: &dislarp_core::translator::Settings,
    message: &dislarp_core::chat::ChatMessage,
    room: &str,
) -> Option<Entry> {
    if !dislarp_core::translator::enabled() || !has_content(message) {
        return None;
    }
    let effective = effective_settings(settings, room);
    let source = dislarp_core::translator::resolve_source(&effective.source_language);
    let target = dislarp_core::translator::resolve_target(&effective.target_language);
    if source == target {
        return None;
    }
    let mut parts = Vec::new();
    if !message.body.is_empty() {
        parts.push((Part::Body, message.body.clone()));
    }
    if let Some(reply) = &message.reply
        && !reply.body.is_empty()
    {
        parts.push((Part::Reply, reply.body.clone()));
    }
    for (embed, embed_data) in message.embeds.iter().enumerate() {
        if !embed_data.title.is_empty() {
            parts.push((Part::EmbedTitle { embed }, embed_data.title.clone()));
        }
        if !embed_data.description.is_empty() {
            parts.push((
                Part::EmbedDescription { embed },
                embed_data.description.clone(),
            ));
        }
        for (field, field_data) in embed_data.fields.iter().enumerate() {
            if !field_data.name.is_empty() {
                parts.push((
                    Part::EmbedFieldName { embed, field },
                    field_data.name.clone(),
                ));
            }
            if !field_data.value.is_empty() {
                parts.push((
                    Part::EmbedFieldValue { embed, field },
                    field_data.value.clone(),
                ));
            }
        }
        if !embed_data.footer.is_empty() {
            parts.push((Part::EmbedFooter { embed }, embed_data.footer.clone()));
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(Entry {
        room: room.to_string(),
        source,
        target,
        parts,
    })
}

/// The settings to translate `entry` with: the room's effective settings with
/// its source and target pinned to the entry's.
pub fn directed(
    entry: &Entry,
    base: &dislarp_core::translator::Settings,
) -> dislarp_core::translator::Settings {
    let mut settings = effective_settings(base, &entry.room);
    settings.source_language.clone_from(&entry.source);
    settings.target_language.clone_from(&entry.target);
    settings
}

/// The parts of a translated message, in the order of `entry`'s parts. A
/// provider that keeps the separators gives each part; one that doesn't gives
/// the whole translation to the first part and nothing to the rest.
pub fn parts(entry: &Entry, translated: &str) -> Vec<String> {
    let mut out: Vec<String> = entry.parts.iter().map(|(_, text)| text.clone()).collect();
    let split: Vec<&str> = translated.split(SEP).collect();
    if split.len() == out.len() {
        for (text, part) in out.iter_mut().zip(split) {
            *text = part.trim().to_string();
        }
    } else if let Some(first) = split.first() {
        out[0] = first.trim().to_string();
        out[1..].fill(String::new());
    }
    out
}

/// Translate one message through the plugin, remembering its request so the
/// line and embeds can be put back. Returns a task that answers with
/// `Message::Translated`.
pub fn translate_message(app: &mut App, item: &str) -> Task<Message> {
    translate_request(app, item)
}

/// Hover quick-translate: the same translation, from the message's own
/// hover bar or content button.
pub fn quick_translate(app: &mut App, item: &str) -> Task<Message> {
    translate_request(app, item)
}

fn translate_request(app: &mut App, item: &str) -> Task<Message> {
    let Some(message) = app.client.state().message(item) else {
        return Task::none();
    };
    let in_aside = app
        .aside
        .as_deref()
        .is_some_and(|aside| aside.messages.iter().any(|message| message.item == item));
    let room = if in_aside {
        app.aside
            .as_ref()
            .map(|aside| aside.room.clone())
            .unwrap_or_default()
    } else {
        message
            .channel_id
            .clone()
            .or(app.client.state().selected.clone())
            .unwrap_or_default()
    };
    let settings = dislarp_core::translator::settings();
    let Some(entry) = entry_for(&settings, message, &room) else {
        // Auto source can't tell the text is already in the target
        // language; say so instead of looking dead.
        let effective = effective_settings(&settings, &room);
        if dislarp_core::translator::enabled() && has_content(message) {
            let source = dislarp_core::translator::resolve_source(&effective.source_language);
            let target = dislarp_core::translator::resolve_target(&effective.target_language);
            if source == target {
                let name =
                    dislarp_core::translator::language_name(&target).unwrap_or(target.as_str());
                app.client.dispatch(Action::Notice(format!(
                    "Already in {name} — nothing to translate."
                )));
            }
        }
        return Task::none();
    };
    app.translations
        .room
        .clone_from(&app.client.state().selected);
    app.translations.set_request(item, entry.clone());
    app.translations.set(item, State::Pending);
    let payload = entry.payload();
    let directed = directed(&entry, &settings);
    let item = item.to_string();
    Task::perform(
        async move { dislarp_core::translator::translate(&payload, &directed).await },
        move |result| Message::Translated {
            item,
            result: result.map(Some),
        },
    )
}

/// Translate `text` with `settings`, resolving auto/discord targets and
/// validating the request first. For the composer's button and selection.
pub async fn translate_text(
    settings: &dislarp_core::translator::Settings,
    text: &str,
) -> Result<String, String> {
    let mut directed = settings.clone();
    directed.source_language = dislarp_core::translator::resolve_source(&directed.source_language);
    directed.target_language = dislarp_core::translator::resolve_target(&directed.target_language);
    if directed.source_language == directed.target_language {
        return Ok(text.to_string());
    }
    dislarp_core::translator::prepare(&directed, text)?;
    dislarp_core::translator::translate(text, &directed).await
}

/// The Google Translate page the selection's "Open in Google" row opens:
/// auto source, the settings' target, the text. As the original's
/// `getGoogleTranslatePageURL`, the fragment is `<source>/<target>/<text>`
/// with no spaces around the slashes, and the text is percent-encoded.
pub fn google_translate_url(source: &str, target: &str, text: &str) -> String {
    let source = dislarp_core::translator::resolve_source(source);
    let target = dislarp_core::translator::resolve_target(target);
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            encoded.push('%');
            encoded.push(HEX[usize::from(byte >> 4)] as char);
            encoded.push(HEX[usize::from(byte & 0x0F)] as char);
        }
    }
    format!("https://translate.google.com/#{source}/{target}/{encoded}")
}

/// Offers new messages in the open room to per-channel Auto translation.
/// Returns the translation requests' tasks.
pub fn sync(app: &mut App, messages_changed: bool, switched: bool) -> Task<Message> {
    let selected = app.client.state().selected.clone();
    if switched || app.translations.room != selected {
        app.translations.room.clone_from(&selected);
        app.translations.states.clear();
        app.translations.attempted.clear();
        if selected.is_some() {
            for message in app.client.state().messages.iter() {
                app.translations.attempted.insert(message.item.clone());
            }
        }
        return Task::none();
    }
    if !messages_changed || !dislarp_core::translator::enabled() {
        return Task::none();
    }
    let Some(room) = selected else {
        return Task::none();
    };
    let settings = dislarp_core::translator::settings();
    let effective = effective_settings(&settings, &room);
    if dislarp_core::translator::auto_target(&effective, &room).is_none() {
        return Task::none();
    }
    let messages = app.client.state().messages.clone();
    let mut tasks = Vec::new();
    for message in messages.iter() {
        if message.body.trim().is_empty() || message.deleted {
            continue;
        }
        if !app.translations.attempted.insert(message.item.clone()) {
            continue;
        }
        app.translations.set(&message.item, State::Pending);
        let item = message.item.clone();
        let text = message.body.clone();
        let settings = effective.clone();
        let room = room.clone();
        tasks.push(Task::perform(
            async move { dislarp_core::translator::auto_translate(&text, &settings, &room).await },
            move |result| Message::Translated { item, result },
        ));
    }
    Task::batch(tasks)
}

/// The original's outgoing translation: a configured `$fr`/`$de`/`$es`/`$jp`
/// prefix translates the rest of the draft to that language even when the
/// channel is off, and a channel with Auto on translates the whole draft.
/// Returns `None` when the message should be sent unchanged.
pub fn outgoing_send(app: &mut App, text: &str) -> Option<Task<Message>> {
    if !dislarp_core::translator::enabled() || text.trim().is_empty() {
        return None;
    }
    let room = app.client.state().selected.clone()?;
    let settings = dislarp_core::translator::settings();
    if dislarp_core::translator::is_exception(&settings, text) {
        return None;
    }
    let auto = dislarp_core::translator::outgoing_enabled(&settings, &room);
    let prefixed = dislarp_core::translator::send_prefix(&settings, text).is_some();
    if !auto && !prefixed {
        return None;
    }
    if app.translations.outgoing.is_some() {
        return Some(Task::none());
    }
    app.translations.outgoing = Some(room.clone());
    let text = text.to_string();
    let message_room = room.clone();
    Some(Task::perform(
        async move { dislarp_core::translator::translate_outgoing(&text, &settings, &room, auto).await },
        move |result| Message::OutgoingTranslated {
            room: message_room,
            result,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        Entry, Part, State, Translations, effective_settings, google_translate_url, has_content,
    };
    use dislarp_core::chat::{ChatMessage, Embed, EmbedField, Reply};
    use dislarp_core::translator::{ChannelLanguage, Settings};

    fn message(body: &str) -> ChatMessage {
        ChatMessage {
            body: body.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn state_lines_match_the_ui_copy() {
        assert_eq!(State::Pending.line().as_deref(), Some("Translating…"));
        assert_eq!(
            State::Done("bonjour".into()).line().as_deref(),
            Some("Translated: bonjour")
        );
        assert_eq!(
            State::Error("boom".into()).line().as_deref(),
            Some("Translation failed: boom")
        );
    }

    #[test]
    fn translations_track_items_and_forget_them() {
        let mut translations = Translations::default();
        assert!(translations.state("m1").is_none());

        translations.set("m1", State::Pending);
        assert_eq!(translations.state("m1"), Some(&State::Pending));

        translations.set("m1", State::Done("ok".into()));
        assert_eq!(translations.state("m1"), Some(&State::Done("ok".into())));

        let entry = Entry {
            room: "general".into(),
            source: "auto".into(),
            target: "fr".into(),
            parts: vec![(Part::Body, "hello".into())],
        };
        translations.set_request("m1", entry);
        translations.set_rendered("m1", super::Rendered::default());
        assert!(translations.request("m1").is_some());
        assert!(translations.rendered("m1").is_some());

        translations.remove("m1");
        assert!(translations.state("m1").is_none());
        assert!(translations.request("m1").is_none());
        assert!(translations.rendered("m1").is_none());
    }

    #[test]
    fn per_chat_settings_use_channel_languages_only_when_enabled() {
        let settings = Settings {
            source_language: "auto".into(),
            target_language: "en".into(),
            channel_languages: [(
                "general".to_string(),
                ChannelLanguage {
                    source: "fr".into(),
                    target: "de".into(),
                    auto: false,
                },
            )]
            .into_iter()
            .collect(),
            ..Settings::default()
        };
        let on = effective_settings(&settings, "general");
        assert_eq!(on.source_language, "fr");
        assert_eq!(on.target_language, "de");
        let mut off = settings.clone();
        off.use_per_chat = false;
        let effective = effective_settings(&off, "general");
        assert_eq!(effective.source_language, "auto");
        assert_eq!(effective.target_language, "en");

        // A server override applies to its channels unless a channel entry
        // overrides it.
        let mut with_guild = settings;
        with_guild.guild_languages.insert(
            "10".to_string(),
            ChannelLanguage {
                source: "en".into(),
                target: "es".into(),
                auto: false,
            },
        );
        let inherited = effective_settings(&with_guild, "discord:10:11");
        assert_eq!(inherited.source_language, "en");
        assert_eq!(inherited.target_language, "es");
        // An explicit channel entry still wins.
        let channel = effective_settings(&with_guild, "general");
        assert_eq!(channel.target_language, "de");
    }

    #[test]
    fn google_page_url_is_fragment_shaped_and_encoded() {
        assert_eq!(
            google_translate_url("auto", "fr", "Hello world & café"),
            "https://translate.google.com/#auto/fr/Hello%20world%20%26%20caf%C3%A9"
        );
        // `$discord` resolves to a concrete code before it reaches the URL.
        assert!(
            google_translate_url("auto", "$discord", "hi")
                .starts_with("https://translate.google.com/#auto/")
        );
        assert!(!google_translate_url("auto", "$discord", "hi").contains("$discord"));
        assert_eq!(
            google_translate_url("en", "de", "a/b#c?d=e"),
            "https://translate.google.com/#en/de/a%2Fb%23c%3Fd%3De"
        );
    }

    #[test]
    fn has_content_finds_body_reply_and_embed_text() {
        assert!(!has_content(&message("")));
        assert!(has_content(&message("hello")));
        let mut reply = message("");
        reply.reply = Some(Reply {
            author: "Sam".into(),
            body: "quoted".into(),
            ..Default::default()
        });
        assert!(has_content(&reply));
        let mut embed = message("");
        embed.embeds = vec![Embed {
            title: "Title".into(),
            ..Default::default()
        }];
        assert!(has_content(&embed));
        let mut field = message("");
        field.embeds = vec![Embed {
            fields: vec![EmbedField {
                name: "Name".into(),
                value: "Value".into(),
                inline: false,
            }],
            ..Default::default()
        }];
        assert!(has_content(&field));
        let mut empty_embed = message("");
        empty_embed.embeds = vec![Embed::default()];
        assert!(!has_content(&empty_embed));
    }
}
