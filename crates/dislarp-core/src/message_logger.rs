//! The Message Logger plugin: a message someone deletes stays in the chat,
//! marked as deleted, and one they edit keeps its earlier wordings with the
//! time each was replaced. Only what Dislarp had already seen can be kept,
//! and only in memory, up to [`CAP`] messages, the oldest going first.
//!
//! The channel tells the log what it saw (`discord_text/open_channel.rs`)
//! and marks the rows it draws; the timeline draws deleted styling, inline
//! edit history and the edit-history dialog from what the log holds.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;

use crate::chat::ChatMessage;

/// The most messages the log holds.
pub const CAP: usize = 2000;

/// The most earlier wordings kept per message; the oldest goes first.
pub const MOST_EDITS: usize = 20;

/// How a kept deleted message is drawn: red text, as Vencord's default, or
/// a red 15% overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeleteStyle {
    #[default]
    Text,
    Overlay,
}

/// One earlier wording of a message and when Discord replaced it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Edit {
    /// When the edit happened, in Unix milliseconds.
    #[serde(rename = "timestamp", alias = "timestampMs", alias = "timestamp_ms")]
    pub timestamp_ms: u64,
    /// The wording it replaced.
    pub content: String,
}

/// The three ignore lists are comma-separated strings upstream (Vencord's
/// `OptionType.STRING`); Dislarp keeps them as ids but reads both that
/// string and an older JSON array, and writes the upstream string.
mod id_list {
    use std::fmt;

    use serde::de::{self, SeqAccess, Visitor};
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(ids: &[String], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&ids.join(","))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<String>, D::Error> {
        struct Ids;

        impl<'de> Visitor<'de> for Ids {
            type Value = Vec<String>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a comma-separated id string or a list of ids")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(value
                    .split([',', ' ', '\n', '\r'])
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
                    .collect())
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut ids = Vec::new();
                while let Some(id) = seq.next_element::<String>()? {
                    ids.push(id);
                }
                Ok(ids)
            }
        }

        deserializer.deserialize_any(Ids)
    }
}

/// What the plugin's page says, with Vencord's defaults and setting keys.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The plugin is on at all.
    pub on: bool,
    /// Deleted messages: red text (the default) or a red overlay.
    #[serde(rename = "deleteStyle", alias = "delete_style")]
    pub delete_style: DeleteStyle,
    #[serde(rename = "ignoreBots", alias = "ignore_bots")]
    pub ignore_bots: bool,
    #[serde(rename = "ignoreSelf", alias = "ignoreOwn", alias = "ignore_own")]
    pub ignore_own: bool,
    /// `logDeletes`: keep deleted messages in the chat.
    #[serde(rename = "logDeletes", alias = "keepDeleted", alias = "keep_deleted")]
    pub keep_deleted: bool,
    /// `logEdits`: keep earlier wordings of edited messages.
    #[serde(rename = "logEdits", alias = "keepEdits", alias = "keep_edits")]
    pub keep_edits: bool,
    /// `logDeletedAttachments`: mark attachments an edit removed.
    #[serde(rename = "logDeletedAttachments", alias = "log_deleted_attachments")]
    pub log_deleted_attachments: bool,
    /// `inlineEdits`: show earlier wordings under the current content.
    #[serde(rename = "inlineEdits", alias = "inline_edits")]
    pub inline_edits: bool,
    /// `collapseDeleted`: fold kept deleted messages together.
    #[serde(
        rename = "collapseDeleted",
        alias = "collapse",
        alias = "collapsed_deleted"
    )]
    pub collapse: bool,
    /// Discord ids of people, channels and servers to leave alone.
    #[serde(
        rename = "ignoreUsers",
        alias = "ignorePeople",
        alias = "ignore_people",
        with = "id_list"
    )]
    pub ignore_people: Vec<String>,
    #[serde(rename = "ignoreChannels", alias = "ignore_channels", with = "id_list")]
    pub ignore_channels: Vec<String>,
    #[serde(
        rename = "ignoreGuilds",
        alias = "ignoreServers",
        alias = "ignore_servers",
        with = "id_list"
    )]
    pub ignore_servers: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self::OFF
    }
}

impl Settings {
    /// Upstream's defaults with the plugin itself off: what the core does
    /// before the page tells it, and what a fresh enable starts from.
    pub const OFF: Self = Self {
        on: false,
        delete_style: DeleteStyle::Text,
        ignore_bots: true,
        ignore_own: false,
        keep_deleted: true,
        keep_edits: true,
        log_deleted_attachments: true,
        inline_edits: true,
        collapse: false,
        ignore_people: Vec::new(),
        ignore_channels: Vec::new(),
        ignore_servers: Vec::new(),
    };

    /// Ids from a list separated by commas, spaces or lines.
    pub fn ids(list: &str) -> Vec<String> {
        list.split([',', ' ', '\n', '\r'])
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .collect()
    }

    fn skips(&self, me: &str, author: &str, bot: bool, is_edit: bool) -> bool {
        (self.ignore_bots && bot)
            || (self.ignore_own && !me.is_empty() && author == me)
            || self.ignore_people.iter().any(|id| id == author)
            || if is_edit {
                !self.keep_edits
            } else {
                !self.keep_deleted
            }
    }

    /// Whether the page says to leave this channel, its parent category,
    /// or its server, alone.
    fn skips_place(&self, guild: &str, channel: &str, parent: &str) -> bool {
        self.ignore_channels.iter().any(|id| id == channel)
            || (!parent.is_empty() && self.ignore_channels.iter().any(|id| id == parent))
            || (!guild.is_empty() && self.ignore_servers.iter().any(|id| id == guild))
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Entry {
    deleted: bool,
    /// Earlier wordings, oldest first, each with the edit's time.
    edits: Vec<Edit>,
    /// When Dislarp first logged an edit of this message: the "not logged"
    /// original tab compares the message's send time with this.
    started_ms: Option<u64>,
    /// The names of attachments an edit removed.
    deleted_attachments: Vec<String>,
    /// The Discord channel the message was seen in.
    channel: String,
}

/// What the logger remembers.
#[derive(Debug, Default)]
pub struct Log {
    entries: HashMap<String, Entry>,
    /// Message ids, in the order the log first heard of them.
    order: VecDeque<String>,
    cap: usize,
}

impl Log {
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            ..Self::default()
        }
    }

    fn entry(&mut self, id: &str, channel: &str) -> &mut Entry {
        if !self.entries.contains_key(id) {
            self.order.push_back(id.to_owned());
            self.entries.insert(id.to_owned(), Entry::default());
            while self.order.len() > self.cap.max(1) {
                if let Some(oldest) = self.order.pop_front() {
                    self.entries.remove(&oldest);
                }
            }
        }
        let entry = self.entries.get_mut(id).expect("just inserted");
        if entry.channel.is_empty() && !channel.is_empty() {
            channel.clone_into(&mut entry.channel);
        }
        entry
    }

    /// A message was deleted: whether the log keeps it in the chat.
    pub fn delete(&mut self, set: &Settings, me: &str, author: &str, bot: bool, id: &str) -> bool {
        self.delete_in(set, me, author, bot, id, "")
    }

    pub fn delete_in(
        &mut self,
        set: &Settings,
        me: &str,
        author: &str,
        bot: bool,
        id: &str,
        channel: &str,
    ) -> bool {
        if !set.on || set.skips(me, author, bot, false) {
            return false;
        }
        let entry = self.entry(id, channel);
        entry.deleted = true;
        true
    }

    /// A message was edited from `old` to `new`; it adds the old wording,
    /// once, however many places hear of the edit, with its timestamp.
    #[allow(
        clippy::too_many_arguments,
        reason = "who wrote it, and the edit's before and after"
    )]
    pub fn edit(
        &mut self,
        set: &Settings,
        me: &str,
        author: &str,
        bot: bool,
        id: &str,
        old: &str,
        new: &str,
    ) {
        self.edit_at(set, me, author, bot, id, old, new, "", 0);
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "who wrote it, where, when, and the edit's before and after"
    )]
    pub fn edit_at(
        &mut self,
        set: &Settings,
        me: &str,
        author: &str,
        bot: bool,
        id: &str,
        old: &str,
        new: &str,
        channel: &str,
        timestamp_ms: u64,
    ) {
        if !set.on || set.skips(me, author, bot, true) || old == new {
            return;
        }
        if self.entries.get(id).is_some_and(|entry| entry.deleted) {
            return;
        }
        let entry = self.entry(id, channel);
        if entry.edits.last().is_some_and(|last| last.content == old) {
            return;
        }
        let at = if timestamp_ms == 0 {
            crate::clock::now_ms()
        } else {
            timestamp_ms
        };
        if entry.started_ms.is_none() {
            entry.started_ms = Some(at);
        }
        entry.edits.push(Edit {
            timestamp_ms: at,
            content: old.to_owned(),
        });
        while entry.edits.len() > MOST_EDITS {
            entry.edits.remove(0);
        }
    }

    /// An edited message's attachments changed: ones no longer there are
    /// marked deleted, as Vencord's `handleUpdateAttachments` does.
    #[allow(
        clippy::too_many_arguments,
        reason = "the log entry and every field the edit carries"
    )]
    pub fn attachments_changed(
        &mut self,
        set: &Settings,
        me: &str,
        author: &str,
        bot: bool,
        id: &str,
        channel: &str,
        old: &[String],
        new: &[String],
        timestamp_ms: u64,
    ) {
        if !set.on || !set.log_deleted_attachments || set.skips(me, author, bot, true) {
            return;
        }
        if self.entries.get(id).is_some_and(|entry| entry.deleted) {
            return;
        }
        let removed: Vec<String> = old
            .iter()
            .filter(|name| !new.iter().any(|kept| kept == *name))
            .cloned()
            .collect();
        if removed.is_empty() {
            return;
        }
        let entry = self.entry(id, channel);
        if entry.started_ms.is_none() && timestamp_ms != 0 {
            entry.started_ms = Some(timestamp_ms);
        }
        for name in removed {
            if !entry.deleted_attachments.contains(&name) {
                entry.deleted_attachments.push(name);
            }
        }
    }

    pub fn is_deleted(&self, id: &str) -> bool {
        self.entries.get(id).is_some_and(|entry| entry.deleted)
    }

    /// The earlier wordings of a message, oldest first.
    pub fn history(&self, id: &str) -> Vec<String> {
        self.entries
            .get(id)
            .map(|entry| {
                entry
                    .edits
                    .iter()
                    .map(|edit| edit.content.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The earlier wordings with their timestamps, oldest first.
    pub fn edits(&self, id: &str) -> Vec<Edit> {
        self.entries
            .get(id)
            .map(|entry| entry.edits.clone())
            .unwrap_or_default()
    }

    pub fn started(&self, id: &str) -> Option<u64> {
        self.entries.get(id).and_then(|entry| entry.started_ms)
    }

    pub fn deleted_attachments(&self, id: &str) -> Vec<String> {
        self.entries
            .get(id)
            .map(|entry| entry.deleted_attachments.clone())
            .unwrap_or_default()
    }

    pub fn has_history(&self, id: &str) -> bool {
        self.entries.get(id).is_some_and(|entry| {
            entry.deleted || !entry.edits.is_empty() || !entry.deleted_attachments.is_empty()
        })
    }

    pub fn channel_has_history(&self, channel: &str) -> bool {
        self.entries.values().any(|entry| {
            entry.channel == channel && {
                entry.deleted || !entry.edits.is_empty() || !entry.deleted_attachments.is_empty()
            }
        })
    }

    /// Forgets one message's history; true if there was any.
    pub fn clear_message(&mut self, id: &str) -> bool {
        if self.entries.remove(id).is_some() {
            self.order.retain(|each| each != id);
            true
        } else {
            false
        }
    }

    /// Forgets every message in `channel` that had history; true if any.
    pub fn clear_channel(&mut self, channel: &str) -> bool {
        let gone: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.channel == channel)
            .map(|(id, _)| id.clone())
            .collect();
        let cleared = !gone.is_empty();
        for id in gone {
            self.entries.remove(&id);
            self.order.retain(|each| each != &id);
        }
        cleared
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

struct Held {
    settings: Settings,
    me: String,
    log: Log,
    /// Counts clears and changes, so the window knows to draw again.
    changes: u64,
    /// Channel id to its parent category id, for the ignore lists.
    parents: HashMap<String, String>,
    /// Messages whose deleted highlight was toggled off locally.
    hidden: HashSet<String>,
}

impl Held {
    fn new() -> Self {
        Self {
            settings: Settings::OFF,
            me: String::new(),
            log: Log::new(CAP),
            changes: 0,
            parents: HashMap::new(),
            hidden: HashSet::new(),
        }
    }

    fn item(id: &str) -> &str {
        id.strip_prefix("d:").unwrap_or(id)
    }
}

#[cfg(not(test))]
static HELD: Mutex<Option<Held>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    // Each test keeps its own, out of the way of the tests beside it.
    static HELD: Mutex<Option<Held>> = const { Mutex::new(None) };
}

fn held<T>(with: impl FnOnce(&mut Held) -> T) -> T {
    let run = |cell: &Mutex<Option<Held>>| {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(guard.get_or_insert_with(Held::new))
    };
    #[cfg(not(test))]
    return run(&HELD);
    #[cfg(test)]
    return HELD.with(run);
}

/// Sets what the page says.
pub fn set(settings: Settings) {
    held(|held| held.settings = settings);
}

/// Whether a deleted message is kept in the chat right now: the plugin and
/// its Keep deleted messages switch are both on.
pub fn keeps_deletions() -> bool {
    held(|held| held.settings.on && held.settings.keep_deleted)
}

/// What the page says now.
pub fn settings() -> Settings {
    held(|held| held.settings.clone())
}

/// Remembers a channel's parent category, so the ignore list can name it.
pub fn note_channel_parent(channel: &str, parent: &str) {
    if channel.is_empty() || parent.is_empty() {
        return;
    }
    held(|held| {
        held.parents.insert(channel.to_owned(), parent.to_owned());
    });
}

/// Whether the page says to leave the channel `channel` of server `guild`
/// alone, including when its parent category is listed: nothing deleted or
/// edited there is kept.
pub fn ignores_place(guild: &str, channel: &str) -> bool {
    held(|held| {
        let parent = held
            .parents
            .get(channel)
            .map(String::as_str)
            .unwrap_or_default();
        held.settings.skips_place(guild, channel, parent)
    })
}

/// Whether `guild`/`channel` (with its parent category) is ignored.
pub fn ignores_place_with_parent(guild: &str, channel: &str, parent: &str) -> bool {
    held(|held| held.settings.skips_place(guild, channel, parent))
}

/// Whether `channel` (or its remembered parent category) is ignored, for
/// the entry points that only receive the Discord channel id.
fn channel_ignored(held: &Held, channel: &str) -> bool {
    if channel.is_empty() {
        return false;
    }
    let parent = held
        .parents
        .get(channel)
        .map(String::as_str)
        .unwrap_or_default();
    held.settings.skips_place("", channel, parent)
}

/// Tells the logger which account is this one, for Ignore your own messages.
pub fn note_me(me: &str) {
    held(|held| {
        if held.me != me {
            me.clone_into(&mut held.me);
        }
    });
}

/// The account this one is, as the last open chat told it; empty before.
pub fn me() -> String {
    held(|held| held.me.clone())
}

/// A message was deleted: whether the chat keeps it, marked as deleted.
pub fn keeps(author: &str, bot: bool, id: &str) -> bool {
    keeps_in("", author, bot, id)
}

/// [`keeps`] with the channel it was said in, recorded for per-channel
/// clearing and the ignore list's parent category.
pub fn keeps_in(channel: &str, author: &str, bot: bool, id: &str) -> bool {
    held(|held| {
        if channel_ignored(held, channel) {
            return false;
        }
        let before = held.log.len();
        let kept = held
            .log
            .delete_in(&held.settings, &held.me, author, bot, id, channel);
        if kept || held.log.len() != before {
            held.changes += 1;
        }
        kept
    })
}

/// A message was edited from `old` to `new`.
pub fn edited(author: &str, bot: bool, id: &str, old: &str, new: &str) {
    edited_in("", author, bot, id, old, new);
}

/// [`edited`] with the channel it was said in and the edit's timestamp.
pub fn edited_in(channel: &str, author: &str, bot: bool, id: &str, old: &str, new: &str) {
    edited_at(channel, author, bot, id, old, new, crate::clock::now_ms());
}

/// [`edited_in`] with an explicit timestamp, in Unix milliseconds.
pub fn edited_at(
    channel: &str,
    author: &str,
    bot: bool,
    id: &str,
    old: &str,
    new: &str,
    timestamp_ms: u64,
) {
    held(|held| {
        if channel_ignored(held, channel) {
            return;
        }
        let before = held.log.history(id).len();
        let attachments_before = held.log.deleted_attachments(id).len();
        held.log.edit_at(
            &held.settings,
            &held.me,
            author,
            bot,
            id,
            old,
            new,
            channel,
            timestamp_ms,
        );
        if held.log.history(id).len() != before
            || held.log.deleted_attachments(id).len() != attachments_before
        {
            held.changes += 1;
        }
    });
}

/// An edit changed a message's attachments: removed ones are marked deleted.
#[allow(
    clippy::too_many_arguments,
    reason = "who, where, and the before and after"
)]
pub fn attachments_changed(
    channel: &str,
    author: &str,
    bot: bool,
    id: &str,
    old: &[String],
    new: &[String],
) {
    held(|held| {
        if channel_ignored(held, channel) {
            return;
        }
        let before = held.log.deleted_attachments(id).len();
        held.log.attachments_changed(
            &held.settings,
            &held.me,
            author,
            bot,
            id,
            channel,
            old,
            new,
            crate::clock::now_ms(),
        );
        if held.log.deleted_attachments(id).len() != before {
            held.changes += 1;
        }
    });
}

/// Marks a row the channel drew: a kept deleted message reads as deleted
/// and takes no replies, reactions, edits, deletion, forwarding or pins.
pub fn mark(row: &mut ChatMessage, id: &str) {
    if !held(|held| held.log.is_deleted(id)) {
        return;
    }
    row.deleted = true;
    row.can_reply = false;
    row.can_edit = false;
    row.can_delete = false;
    row.can_react = false;
    row.can_forward = false;
    row.can_pin = false;
}

/// Whether the timeline row with this item (`d:` and the id) is a message
/// the logger kept after it was deleted.
pub fn is_deleted(item: &str) -> bool {
    held(|held| held.log.is_deleted(Held::item(item)))
}

/// Whether the timeline row `item` has any logged history: deleted, edited
/// or with deleted attachments.
pub fn has_history(item: &str) -> bool {
    held(|held| held.log.has_history(Held::item(item)))
}

/// Whether any message in Discord channel `channel` has logged history.
pub fn channel_has_history(channel: &str) -> bool {
    held(|held| held.log.channel_has_history(channel))
}

/// The earlier wordings of the row with this item, oldest first.
pub fn history(item: &str) -> Vec<String> {
    held(|held| held.log.history(Held::item(item)))
}

/// The earlier wordings of `item` with their timestamps, oldest first.
pub fn edits(item: &str) -> Vec<Edit> {
    held(|held| held.log.edits(Held::item(item)))
}

/// When Dislarp first logged an edit of `item`, in Unix milliseconds.
pub fn started_ms(item: &str) -> Option<u64> {
    held(|held| held.log.started(Held::item(item)))
}

/// The names of attachments `item` lost to edits.
pub fn deleted_attachments(item: &str) -> Vec<String> {
    held(|held| held.log.deleted_attachments(Held::item(item)))
}

/// Whether attachment `name` of `item` was removed by an edit, or belongs
/// to a kept deleted message.
pub fn attachment_deleted(item: &str, name: &str) -> bool {
    held(|held| {
        let id = Held::item(item);
        held.log.is_deleted(id)
            || held
                .log
                .deleted_attachments(id)
                .iter()
                .any(|each| each == name)
    })
}

/// Whether kept deleted messages show as one folded line.
pub fn collapse() -> bool {
    held(|held| held.settings.collapse)
}

/// Whether earlier wordings show inline under a message's content.
pub fn inline_edits() -> bool {
    held(|held| held.settings.inline_edits)
}

/// How deleted messages are styled.
pub fn delete_style() -> DeleteStyle {
    held(|held| held.settings.delete_style)
}

/// Whether `item`'s deleted highlight was toggled off locally.
pub fn highlight_hidden(item: &str) -> bool {
    held(|held| held.hidden.contains(Held::item(item)))
}

/// Toggles `item`'s deleted highlight locally, as Vencord's "Toggle Deleted
/// Highlight" does.
pub fn toggle_highlight(item: &str) {
    held(|held| {
        let id = Held::item(item).to_owned();
        if !held.hidden.remove(&id) {
            held.hidden.insert(id);
        }
        held.changes += 1;
    });
}

/// Forgets one message's history. A kept deleted message disappears from
/// the chat, as Vencord removes it from the store; a live one loses its
/// edits and deleted attachments.
pub fn clear_message(item: &str) -> bool {
    held(|held| {
        let id = Held::item(item).to_owned();
        let cleared = held.log.clear_message(&id);
        held.hidden.remove(&id);
        if cleared {
            held.changes += 1;
        }
        cleared
    })
}

/// Forgets every message's history in Discord channel `channel`.
pub fn clear_channel(channel: &str) -> bool {
    held(|held| {
        let gone: Vec<String> = held
            .log
            .entries
            .iter()
            .filter(|(_, entry)| entry.channel == channel)
            .map(|(id, _)| id.clone())
            .collect();
        let cleared = held.log.clear_channel(channel);
        if cleared {
            for id in gone {
                held.hidden.remove(&id);
            }
            held.changes += 1;
        }
        cleared
    })
}

/// Forgets everything kept.
pub fn clear() {
    held(|held| {
        held.log.clear();
        held.hidden.clear();
        held.changes += 1;
    });
}

/// How many messages the log holds.
pub fn len() -> usize {
    held(|held| held.log.len())
}

/// How often the log changed, for a window to tell when to draw again.
pub fn changes() -> u64 {
    held(|held| held.changes)
}

/// The plugin's menu rows, on a message the log holds something of.
pub fn menu(message: &ChatMessage) -> Vec<(&'static str, &'static str)> {
    if !has_history(&message.item) {
        return Vec::new();
    }
    let mut rows = Vec::new();
    if is_deleted(&message.item) {
        rows.push(("toggle-deleted-highlight", "Toggle Deleted Highlight"));
    }
    rows.push(("clear-message-history", "Clear Message History"));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ChatMessage;

    fn on() -> Settings {
        Settings {
            on: true,
            ..Settings::OFF
        }
    }

    #[test]
    fn upstream_defaults_are_used() {
        let settings = Settings::OFF;
        assert_eq!(settings.delete_style, DeleteStyle::Text);
        assert!(settings.keep_deleted && settings.keep_edits);
        assert!(settings.log_deleted_attachments && settings.inline_edits);
        assert!(settings.ignore_bots);
        assert!(!settings.ignore_own && !settings.collapse && !settings.on);
        let restored: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(restored, Settings::OFF);
    }

    #[test]
    fn settings_use_upstream_camel_case_keys_and_deleted_attachment_format() {
        let restored: Settings = serde_json::from_str(
            r#"{
                "on": true,
                "deleteStyle": "overlay",
                "logDeletes": false,
                "collapseDeleted": true,
                "logEdits": false,
                "logDeletedAttachments": false,
                "inlineEdits": false,
                "ignoreBots": false,
                "ignoreSelf": true,
                "ignoreUsers": "40, 41",
                "ignoreChannels": ["50", "51"],
                "ignoreGuilds": "60"
            }"#,
        )
        .unwrap();
        assert_eq!(restored.delete_style, DeleteStyle::Overlay);
        assert!(!restored.keep_deleted && restored.collapse);
        assert!(!restored.keep_edits && !restored.log_deleted_attachments);
        assert!(!restored.inline_edits && !restored.ignore_bots && restored.ignore_own);
        assert_eq!(restored.ignore_people, ["40", "41"]);
        assert_eq!(restored.ignore_channels, ["50", "51"]);
        assert_eq!(restored.ignore_servers, ["60"]);
        let json = serde_json::to_value(&restored).unwrap();
        assert_eq!(json["deleteStyle"], "overlay");
        assert_eq!(json["logDeletes"], false);
        assert_eq!(json["logEdits"], false);
        assert_eq!(json["logDeletedAttachments"], false);
        assert_eq!(json["inlineEdits"], false);
        assert_eq!(json["ignoreBots"], false);
        assert_eq!(json["ignoreSelf"], true);
        assert_eq!(json["collapseDeleted"], true);
        assert_eq!(json["ignoreUsers"], "40,41");
        assert_eq!(json["ignoreChannels"], "50,51");
        assert_eq!(json["ignoreGuilds"], "60");
    }

    #[test]
    fn a_deleted_message_is_kept_and_marked() {
        let mut log = Log::new(10);
        assert!(log.delete(&on(), "me", "ann", false, "1"));
        assert!(log.is_deleted("1"));
        assert!(!log.is_deleted("2"));
    }

    #[test]
    fn edits_keep_their_order_times_and_do_not_repeat() {
        let mut log = Log::new(10);
        let set = on();
        log.edit_at(&set, "me", "ann", false, "1", "a", "b", "c1", 100);
        log.edit_at(&set, "me", "ann", false, "1", "b", "c", "c1", 200);
        // The same edit heard in a second place.
        log.edit_at(&set, "me", "ann", false, "1", "b", "c", "c1", 300);
        // An edit that changed nothing.
        log.edit_at(&set, "me", "ann", false, "1", "c", "c", "c1", 400);
        assert_eq!(log.history("1"), ["a", "b"]);
        let edits = log.edits("1");
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[0].timestamp_ms, 100);
        assert_eq!(edits[1].timestamp_ms, 200);
        assert_eq!(log.started("1"), Some(100));
        assert_eq!(log.deleted_attachments("1"), Vec::<String>::new());
    }

    #[test]
    fn more_than_twenty_edits_drop_the_oldest() {
        let mut log = Log::new(10);
        let set = on();
        for i in 0..30u32 {
            log.edit_at(
                &set,
                "me",
                "ann",
                false,
                "1",
                &format!("v{i}"),
                &format!("v{}", i + 1),
                "c",
                1_000 + u64::from(i),
            );
        }
        let history = log.history("1");
        assert_eq!(history.len(), MOST_EDITS);
        assert_eq!(history[0], "v10");
        assert_eq!(history[MOST_EDITS - 1], "v29");
        assert_eq!(log.started("1"), Some(1_000));
    }

    #[test]
    fn the_ignore_settings_apply() {
        let mut log = Log::new(10);
        let set = Settings {
            ignore_bots: true,
            ignore_own: true,
            ..on()
        };
        assert!(!log.delete(&set, "me", "robot", true, "1"));
        assert!(!log.delete(&set, "me", "me", false, "2"));
        assert!(log.delete(&set, "me", "ann", false, "3"));
        log.edit(&set, "me", "robot", true, "4", "a", "b");
        log.edit(&set, "me", "me", false, "5", "a", "b");
        assert!(log.history("4").is_empty() && log.history("5").is_empty());
        // Without the settings, bots and your own are kept.
        let loose = Settings {
            ignore_bots: false,
            ignore_own: false,
            ..on()
        };
        assert!(log.delete(&loose, "me", "robot", true, "6"));
        assert!(log.delete(&loose, "me", "me", false, "7"));
    }

    #[test]
    fn listed_people_channels_categories_and_servers_are_left_alone() {
        let mut log = Log::new(10);
        let set = Settings {
            ignore_people: Settings::ids("40, 41"),
            ignore_channels: Settings::ids("50, 51"),
            ignore_servers: Settings::ids("60\n61"),
            ..on()
        };
        assert!(!log.delete(&set, "me", "41", false, "1"));
        log.edit(&set, "me", "40", false, "2", "a", "b");
        assert!(log.history("2").is_empty());
        assert!(log.delete(&set, "me", "42", false, "3"));
        assert!(set.skips_place("1", "50", ""));
        assert!(set.skips_place("1", "9", "51"), "a listed parent category");
        assert!(set.skips_place("61", "9", ""));
        assert!(!set.skips_place("1", "9", "8"));
        // A DM has no server, so an empty server id never matches.
        assert!(!set.skips_place("", "9", ""));
        assert_eq!(Settings::ids(" 1,2 \n\n3 "), ["1", "2", "3"]);
    }

    #[test]
    fn edited_attachments_are_marked_deleted() {
        let mut log = Log::new(10);
        let set = on();
        log.attachments_changed(
            &set,
            "me",
            "ann",
            false,
            "1",
            "c",
            &["a.png".into(), "b.png".into()],
            &["b.png".into(), "c.png".into()],
            50,
        );
        assert_eq!(log.deleted_attachments("1"), ["a.png"]);
        assert!(log.has_history("1"));
        // With logDeletedAttachments off, nothing is marked.
        let off = Settings {
            log_deleted_attachments: false,
            ..on()
        };
        log.attachments_changed(
            &off,
            "me",
            "ann",
            false,
            "2",
            "c",
            &["x.png".into()],
            &[],
            60,
        );
        assert!(log.deleted_attachments("2").is_empty());
    }

    #[test]
    fn the_switches_keep_deletes_and_edits_apart() {
        let mut log = Log::new(10);
        let no_deletes = Settings {
            keep_deleted: false,
            ..on()
        };
        assert!(!log.delete(&no_deletes, "me", "ann", false, "1"));
        let no_edits = Settings {
            keep_edits: false,
            ..on()
        };
        log.edit(&no_edits, "me", "ann", false, "2", "a", "b");
        assert!(log.history("2").is_empty());
        assert!(log.delete(&no_edits, "me", "ann", false, "3"));
    }

    #[test]
    fn off_keeps_nothing() {
        let mut log = Log::new(10);
        assert!(!log.delete(&Settings::OFF, "me", "ann", false, "1"));
        log.edit(&Settings::OFF, "me", "ann", false, "1", "a", "b");
        assert!(log.is_empty());
    }

    #[test]
    fn the_cap_drops_the_oldest_and_clear_empties() {
        let mut log = Log::new(3);
        for id in ["1", "2", "3", "4"] {
            assert!(log.delete(&on(), "me", "ann", false, id));
        }
        assert_eq!(log.len(), 3);
        assert!(!log.is_deleted("1") && log.is_deleted("4"));
        log.clear();
        assert!(log.is_empty());
    }

    #[test]
    fn clearing_one_message_or_a_channel_only_forgets_that_part() {
        let mut log = Log::new(10);
        let set = on();
        log.edit_at(&set, "me", "ann", false, "1", "a", "b", "c1", 10);
        log.edit_at(&set, "me", "ann", false, "2", "a", "b", "c1", 20);
        log.delete_in(&set, "me", "ann", false, "3", "c2");
        assert!(log.clear_message("1"));
        assert!(!log.has_history("1"));
        assert!(log.has_history("2"));
        assert!(log.clear_channel("c1"));
        assert!(!log.has_history("2"));
        assert!(log.is_deleted("3"));
        assert!(log.clear_channel("c2"));
        assert!(log.is_empty());
    }

    #[test]
    fn clearing_a_channel_or_message_also_drops_its_hidden_highlight() {
        set(on());
        note_me("me");
        assert!(keeps_in("c1", "ann", false, "21"));
        assert!(keeps_in("c2", "ann", false, "22"));
        assert!(keeps_in("c3", "ann", false, "23"));
        toggle_highlight("d:21");
        toggle_highlight("d:22");
        toggle_highlight("d:23");
        assert!(clear_channel("c1"));
        assert!(!has_history("d:21"));
        assert!(!highlight_hidden("d:21"));
        assert!(highlight_hidden("d:22"));
        assert!(clear_message("d:22"));
        assert!(!has_history("d:22"));
        assert!(!highlight_hidden("d:22"));
        assert!(highlight_hidden("d:23"));
        assert!(clear_channel("c3"));
        assert!(!highlight_hidden("d:23"));
        set(Settings::OFF);
        clear();
    }

    #[test]
    fn the_global_log_marks_rows_and_clears() {
        set(on());
        note_me("me");
        assert!(keeps("ann", false, "10"));
        edited("ann", false, "11", "old", "new");
        let mut row = ChatMessage {
            item: "d:10".into(),
            can_reply: true,
            can_react: true,
            can_delete: true,
            can_pin: true,
            can_forward: true,
            can_edit: true,
            ..Default::default()
        };
        mark(&mut row, "10");
        assert!(
            row.deleted
                && !row.can_reply
                && !row.can_react
                && !row.can_delete
                && !row.can_pin
                && !row.can_forward
                && !row.can_edit
        );
        assert_eq!(history("d:11"), ["old"]);
        assert_eq!(edits("d:11").len(), 1);
        assert!(has_history("d:11"));
        assert_eq!(len(), 2);
        // Toggling the highlight is local and visible to the view.
        assert!(!highlight_hidden("d:10"));
        toggle_highlight("d:10");
        assert!(highlight_hidden("d:10"));
        let before = changes();
        clear();
        assert_eq!(len(), 0);
        assert!(changes() > before);
        assert!(!has_history("d:11"));
        set(Settings::OFF);
        assert!(!keeps("ann", false, "12"));
    }
}
