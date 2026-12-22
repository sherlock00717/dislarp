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

use crate::app::{App, Message};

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

/// The open room's translation lines, by message item, and the messages
/// already offered to Auto or translated by hand.
#[derive(Default)]
pub struct Translations {
    /// The room the items belong to; a different room clears the rest.
    pub room: Option<String>,
    /// The state shown under each message item.
    pub states: HashMap<String, State>,
    /// Items already tried in this room, so Auto sends each new message
    /// once, even when the answer was cached, skipped or failed.
    attempted: HashSet<String>,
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

    /// Forgets the line under message `item`, without letting Auto send it
    /// again.
    pub fn remove(&mut self, item: &str) {
        self.states.remove(item);
    }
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
    if dislarp_core::translator::auto_target(&settings, &room).is_none() {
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
        let settings = settings.clone();
        let room = room.clone();
        tasks.push(Task::perform(
            async move { dislarp_core::translator::auto_translate(&text, &settings, &room).await },
            move |result| Message::Translated { item, result },
        ));
    }
    Task::batch(tasks)
}
