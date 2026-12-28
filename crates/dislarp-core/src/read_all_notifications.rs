//! ReadAllNotificationsButton: clear all unread servers and DMs, and clear
//! the recent mentions popout.
//!
//! A clean re-implementation of the behaviour of BetterDiscord's
//! ReadAllNotificationsButton by DevilBro (Mirco Wittrien), which is GPL v2:
//! only the observable behaviour and defaults are reproduced, no original
//! code is copied. The plugin adds a circular "read all" tile at the top of
//! the server rail with a right-click menu of target sets, a server
//! blacklist, an optional confirmation, and a Clear button in the Mentions
//! popout that deletes recent mentions one per second.

use crate::chat::{ChatRoom, ChatServer};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The plugin id in the registry and `plugins.json`.
pub const PLUGIN_ID: &str = "read-all-notifications-button";

/// How long between mention deletions, as the plugin's `i * 1000` ms.
pub const CLEAR_INTERVAL_MS: u64 = 1000;
/// How many times a mention deletion is retried, as the plugin's retries.
pub const DELETE_RETRIES: u8 = 2;

/// The plugin's settings, with the upstream defaults except where noted
/// (`batch_dms` defaults on in Dislarp; see the field and the tests).
///
/// Upstream keeps `addClearButton`/`confirmClear` under `general` and
/// `guilds`/`muted`/`dms` under `batch` (with `blacklist` beside them);
/// Dislarp's page and layout keep the fields flat, so the JSON reads both
/// shapes and writes the upstream nested camelCase one plus its flat fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Add the Clear button to the recent mentions popout (upstream
    /// `general.addClearButton`).
    pub add_clear_button: bool,
    /// Ask before clearing reads or mentions (`general.confirmClear`).
    pub confirm_clear: bool,
    /// Left click marks unread servers read (`batch.guilds`).
    pub batch_guilds: bool,
    /// Left click targets all servers rather than only unread ones
    /// (`batch.muted`; upstream switches the left-click set to every guild).
    pub batch_muted: bool,
    /// Left click also marks unread DMs read (`batch.dms`, turned on here so
    /// a plain left click really covers everything unread).
    pub batch_dms: bool,
    /// Server ids excluded from every server bulk call.
    pub blacklist: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawGeneral {
    #[serde(rename = "addClearButton", alias = "add_clear_button")]
    add_clear_button: Option<bool>,
    #[serde(rename = "confirmClear", alias = "confirm_clear")]
    confirm_clear: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawBatch {
    #[serde(alias = "batch_guilds")]
    guilds: Option<bool>,
    #[serde(alias = "batch_muted")]
    muted: Option<bool>,
    #[serde(alias = "batch_dms")]
    dms: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawSettings {
    general: Option<RawGeneral>,
    batch: Option<RawBatch>,
    #[serde(rename = "addClearButton", alias = "add_clear_button")]
    add_clear_button: Option<bool>,
    #[serde(rename = "confirmClear", alias = "confirm_clear")]
    confirm_clear: Option<bool>,
    #[serde(rename = "batchGuilds", alias = "batch_guilds")]
    batch_guilds: Option<bool>,
    #[serde(rename = "batchMuted", alias = "batch_muted")]
    batch_muted: Option<bool>,
    #[serde(rename = "batchDms", alias = "batch_dms")]
    batch_dms: Option<bool>,
    blacklist: Vec<String>,
}

impl Serialize for Settings {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct General {
            add_clear_button: bool,
            confirm_clear: bool,
        }

        #[derive(Serialize)]
        struct Batch {
            guilds: bool,
            muted: bool,
            dms: bool,
        }

        let mut state = serializer.serialize_struct("Settings", 8)?;
        state.serialize_field(
            "general",
            &General {
                add_clear_button: self.add_clear_button,
                confirm_clear: self.confirm_clear,
            },
        )?;
        state.serialize_field(
            "batch",
            &Batch {
                guilds: self.batch_guilds,
                muted: self.batch_muted,
                dms: self.batch_dms,
            },
        )?;
        state.serialize_field("addClearButton", &self.add_clear_button)?;
        state.serialize_field("confirmClear", &self.confirm_clear)?;
        state.serialize_field("batchGuilds", &self.batch_guilds)?;
        state.serialize_field("batchMuted", &self.batch_muted)?;
        state.serialize_field("batchDms", &self.batch_dms)?;
        state.serialize_field("blacklist", &self.blacklist)?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawSettings::deserialize(deserializer)?;
        let defaults = Self::default();
        let general = raw.general.unwrap_or_default();
        let batch = raw.batch.unwrap_or_default();
        Ok(Self {
            add_clear_button: general
                .add_clear_button
                .or(raw.add_clear_button)
                .unwrap_or(defaults.add_clear_button),
            confirm_clear: general
                .confirm_clear
                .or(raw.confirm_clear)
                .unwrap_or(defaults.confirm_clear),
            batch_guilds: batch
                .guilds
                .or(raw.batch_guilds)
                .unwrap_or(defaults.batch_guilds),
            batch_muted: batch
                .muted
                .or(raw.batch_muted)
                .unwrap_or(defaults.batch_muted),
            batch_dms: batch.dms.or(raw.batch_dms).unwrap_or(defaults.batch_dms),
            blacklist: raw.blacklist,
        })
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            add_clear_button: true,
            confirm_clear: false,
            batch_guilds: true,
            batch_muted: false,
            batch_dms: true,
            blacklist: Vec::new(),
        }
    }
}

/// Whether the plugin is enabled right now.
static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[cfg(not(test))]
static HELD: Mutex<Option<Settings>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    // Each test keeps its own, out of the way of the tests beside it.
    static HELD: Mutex<Option<Settings>> = const { Mutex::new(None) };
}

fn held<T>(with: impl FnOnce(&mut Settings) -> T) -> T {
    let run = |cell: &Mutex<Option<Settings>>| {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(guard.get_or_insert_with(Settings::default))
    };
    #[cfg(not(test))]
    return run(&HELD);
    #[cfg(test)]
    return HELD.with(run);
}

/// Sets the plugin's settings.
pub fn set(settings: Settings) {
    held(|held| *held = settings);
}

/// The plugin's settings, or the defaults when none are set.
pub fn settings() -> Settings {
    held(|held| held.clone())
}

/// The right-click menu's targets, in the upstream order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Unread,
    Pinged,
    Muted,
    AllServers,
    Dms,
}

impl Target {
    /// The menu's rows, with upstream's English labels.
    pub const MENU: [(Target, &'static str); 5] = [
        (Target::Unread, "Unread servers"),
        (Target::Pinged, "Pinged servers"),
        (Target::Muted, "Muted servers"),
        (Target::AllServers, "All servers"),
        (Target::Dms, "DMs"),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Target::Unread => "Unread servers",
            Target::Pinged => "Pinged servers",
            Target::Muted => "Muted servers",
            Target::AllServers => "All servers",
            Target::Dms => "DMs",
        }
    }
}

/// One channel's read state, flattened so the selection rules can be tested
/// without building a whole `ChatRoom`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelState {
    pub id: String,
    pub unread: bool,
    pub mentions: bool,
    pub muted: bool,
}

impl ChannelState {
    pub fn from_room(room: &ChatRoom) -> Self {
        Self {
            id: room.id.clone(),
            unread: room.unread > 0 || room.mentions > 0,
            mentions: room.mentions > 0,
            muted: room.muted,
        }
    }

    pub fn from_parts(id: impl Into<String>, unread: bool, mentions: bool, muted: bool) -> Self {
        Self {
            id: id.into(),
            unread,
            mentions,
            muted,
        }
    }
}

/// One server's read state, flattened for the selection rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildState {
    pub id: String,
    pub muted: bool,
    pub channels: Vec<ChannelState>,
}

impl GuildState {
    pub fn from_server(server: &ChatServer, rooms: &[&ChatRoom]) -> Self {
        let channels = server
            .channels
            .iter()
            .filter_map(|id| {
                rooms
                    .iter()
                    .find(|room| room.id == *id)
                    .map(|room| ChannelState::from_room(room))
            })
            .collect();
        Self {
            id: server.id.clone(),
            muted: server.muted,
            channels,
        }
    }

    pub fn has_unread(&self) -> bool {
        self.channels
            .iter()
            .any(|channel| channel.unread || channel.mentions)
    }

    pub fn has_mentions(&self) -> bool {
        self.channels.iter().any(|channel| channel.mentions)
    }

    /// Upstream's `getMuted`: the server, a category or any channel muted.
    pub fn is_muted(&self) -> bool {
        self.muted || self.channels.iter().any(|channel| channel.muted)
    }
}

/// Whether `server` is on the blacklist.
pub fn is_blacklisted(server: &str, settings: &Settings) -> bool {
    settings.blacklist.iter().any(|id| id == server)
}

/// The room ids a target marks read, in the order they should be sent.
///
/// Server targets skip blacklisted servers and only gather channels that
/// carry the target's state; `AllServers` gathers every channel of every
/// non-blacklisted server (as marking a guild read does). `Dms` gathers
/// every unread DM (Dislarp deviation: upstream's `getPingedDMs` only took
/// pinged ones, which left plain unread DMs untouched by a "DMs" clear).
pub fn select(
    guilds: &[GuildState],
    dms: &[ChannelState],
    target: Target,
    settings: &Settings,
) -> Vec<String> {
    if target == Target::Dms {
        return dms
            .iter()
            .filter(|dm| dm.unread || dm.mentions)
            .map(|dm| dm.id.clone())
            .collect();
    }
    let mut rooms = Vec::new();
    for guild in guilds {
        if is_blacklisted(&guild.id, settings) {
            continue;
        }
        match target {
            Target::Unread => {
                for channel in &guild.channels {
                    if channel.unread || channel.mentions {
                        rooms.push(channel.id.clone());
                    }
                }
            }
            Target::Pinged => {
                for channel in &guild.channels {
                    if channel.mentions {
                        rooms.push(channel.id.clone());
                    }
                }
            }
            Target::Muted => {
                if guild.is_muted() {
                    for channel in &guild.channels {
                        rooms.push(channel.id.clone());
                    }
                }
            }
            Target::AllServers => {
                for channel in &guild.channels {
                    rooms.push(channel.id.clone());
                }
            }
            Target::Dms => unreachable!(),
        }
    }
    rooms
}

/// What a left click on the read-all tile marks read: upstream runs its
/// batches, the unread servers (or all servers when `batch_muted` is set),
/// then unread DMs when `batch_dms` is set. Duplicates are removed in order.
pub fn left_click(guilds: &[GuildState], dms: &[ChannelState], settings: &Settings) -> Vec<String> {
    let mut targets = Vec::new();
    if settings.batch_guilds {
        let target = if settings.batch_muted {
            Target::AllServers
        } else {
            Target::Unread
        };
        targets.extend(select(guilds, dms, target, settings));
    }
    if settings.batch_dms {
        targets.extend(select(guilds, dms, Target::Dms, settings));
    }
    let mut seen = std::collections::HashSet::new();
    targets.retain(|id| seen.insert(id.clone()));
    targets
}

/// Whether an action must ask first (`confirmClear`).
pub fn needs_confirm(settings: &Settings) -> bool {
    settings.confirm_clear
}

/// The endpoint that deletes one recent mention record:
/// `DELETE /users/@me/mentions/{message_id}`.
pub fn mention_delete_path(message_id: &str) -> String {
    format!("/users/@me/mentions/{message_id}")
}

/// Extracts the Discord message id from a timeline item as Dislarp stores
/// it (`d:<snowflake>`), falling back to a trailing numeric segment.
pub fn mention_message_id(item: &str) -> Option<String> {
    let id = item.strip_prefix("d:").unwrap_or(item);
    let id = id.rsplit(':').next().unwrap_or(id);
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_digit())).then(|| id.to_owned())
}

/// What the Clear button starts: a confirmation, a clear, nothing to clear,
/// or the already-clearing refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClearStart {
    AlreadyClearing,
    Confirm(Vec<String>),
    Empty,
    Start(Vec<String>),
}

/// Decides what pressing Clear does, with the single re-entry guard.
pub fn clear_start(clearing: bool, ids: Vec<String>, confirm: bool) -> ClearStart {
    if clearing {
        return ClearStart::AlreadyClearing;
    }
    let ids: Vec<String> = ids.into_iter().filter(|id| !id.is_empty()).collect();
    if ids.is_empty() {
        return ClearStart::Empty;
    }
    if confirm {
        ClearStart::Confirm(ids)
    } else {
        ClearStart::Start(ids)
    }
}

/// A queue that hands out one mention to delete per second. The first is
/// due immediately, the rest `CLEAR_INTERVAL_MS` apart, matching the
/// upstream `i * 1000` ms schedule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClearSchedule {
    ids: Vec<String>,
    next: usize,
    next_at: Option<u64>,
}

impl ClearSchedule {
    pub fn new(ids: Vec<String>) -> Self {
        Self {
            ids,
            next: 0,
            next_at: None,
        }
    }

    pub fn total(&self) -> usize {
        self.ids.len()
    }

    pub fn remaining(&self) -> usize {
        self.ids.len().saturating_sub(self.next)
    }

    pub fn is_done(&self) -> bool {
        self.next >= self.ids.len()
    }

    /// The next mention to delete if `now_ms` has reached its slot, and the
    /// time it is scheduled for.
    pub fn due(&mut self, now_ms: u64) -> Option<(String, u64)> {
        if self.is_done() {
            return None;
        }
        if let Some(at) = self.next_at
            && now_ms < at
        {
            return None;
        }
        let at = self.next_at.unwrap_or(now_ms);
        let id = self.ids[self.next].clone();
        self.next += 1;
        self.next_at = Some(at.saturating_add(CLEAR_INTERVAL_MS));
        Some((id, at))
    }

    /// When the next deletion is due, if any remain.
    pub fn next_due_at(&self) -> Option<u64> {
        (!self.is_done()).then(|| self.next_at.unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guild(id: &str, muted: bool, channels: &[(&str, bool, bool, bool)]) -> GuildState {
        GuildState {
            id: id.into(),
            muted,
            channels: channels
                .iter()
                .map(|&(id, unread, mentions, muted)| {
                    ChannelState::from_parts(id, unread, mentions, muted)
                })
                .collect(),
        }
    }

    #[test]
    fn defaults_match_the_upstream_plugin() {
        let s = Settings::default();
        assert!(s.add_clear_button);
        assert!(!s.confirm_clear);
        assert!(s.batch_guilds);
        assert!(!s.batch_muted);
        // Dislarp deviation: upstream leaves batch.dms off, which made a plain
        // left click silently ignore unread DMs.
        assert!(s.batch_dms);
        assert!(s.blacklist.is_empty());
    }

    #[test]
    fn server_targets_filter_blacklist_and_pick_their_state() {
        let guilds = [
            guild(
                "g1",
                false,
                &[("c1", true, false, false), ("c2", false, false, false)],
            ),
            guild(
                "g2",
                true,
                &[("c3", false, true, false), ("c4", false, false, false)],
            ),
            guild("black", false, &[("c5", true, true, false)]),
        ];
        let dms = [
            ChannelState::from_parts("dm1", true, true, false),
            ChannelState::from_parts("dm2", true, false, false),
        ];
        let mut settings = Settings::default();
        settings.blacklist.push("black".into());
        assert_eq!(
            select(&guilds, &dms, Target::Unread, &settings),
            vec!["c1", "c3"]
        );
        assert_eq!(select(&guilds, &dms, Target::Pinged, &settings), vec!["c3"]);
        assert_eq!(
            select(&guilds, &dms, Target::Muted, &settings),
            vec!["c3", "c4"]
        );
        assert_eq!(
            select(&guilds, &dms, Target::AllServers, &settings),
            vec!["c1", "c2", "c3", "c4"]
        );
        assert_eq!(
            select(&guilds, &dms, Target::Dms, &settings),
            vec!["dm1", "dm2"]
        );
    }

    #[test]
    fn left_click_follows_batch_switches_and_dedupes() {
        let guilds = [guild(
            "g1",
            false,
            &[("c1", true, false, false), ("c2", false, false, false)],
        )];
        let dms = [ChannelState::from_parts("dm1", true, true, false)];
        let defaults = Settings::default();
        assert_eq!(left_click(&guilds, &dms, &defaults), vec!["c1", "dm1"]);

        let with_muted = Settings {
            batch_muted: true,
            ..Settings::default()
        };
        assert_eq!(
            left_click(&guilds, &dms, &with_muted),
            vec!["c1", "c2", "dm1"]
        );

        let with_dms = Settings {
            batch_guilds: false,
            batch_dms: true,
            ..Settings::default()
        };
        assert_eq!(left_click(&guilds, &dms, &with_dms), vec!["dm1"]);

        let none = Settings {
            batch_guilds: false,
            batch_dms: false,
            ..Settings::default()
        };
        assert!(left_click(&guilds, &dms, &none).is_empty());
    }

    #[test]
    fn muted_server_is_included_by_muted_target() {
        let guilds = [guild("g", false, &[("c", true, false, true)])];
        let settings = Settings::default();
        assert_eq!(select(&guilds, &[], Target::Muted, &settings), vec!["c"]);
    }

    #[test]
    fn confirm_gates_and_menu_labels_match_upstream() {
        let s = Settings::default();
        assert!(!needs_confirm(&s));
        assert!(needs_confirm(&Settings {
            confirm_clear: true,
            ..s
        }));
        let labels: Vec<&str> = Target::MENU.iter().map(|(_, label)| *label).collect();
        assert_eq!(
            labels,
            vec![
                "Unread servers",
                "Pinged servers",
                "Muted servers",
                "All servers",
                "DMs"
            ]
        );
    }

    #[test]
    fn mention_delete_path_and_id_extraction() {
        assert_eq!(
            mention_delete_path("123456789012345678"),
            "/users/@me/mentions/123456789012345678"
        );
        assert_eq!(
            mention_message_id("d:123456789012345678").as_deref(),
            Some("123456789012345678")
        );
        assert_eq!(
            mention_message_id("c:guild:channel:987654321").as_deref(),
            Some("987654321")
        );
        assert_eq!(mention_message_id("e:event"), None);
        assert_eq!(mention_message_id(""), None);
    }

    #[test]
    fn clear_start_guards_confirms_and_handles_empty() {
        assert_eq!(
            clear_start(true, vec!["1".into()], false),
            ClearStart::AlreadyClearing
        );
        assert_eq!(clear_start(false, vec![], false), ClearStart::Empty);
        assert_eq!(
            clear_start(false, vec!["1".into()], true),
            ClearStart::Confirm(vec!["1".into()])
        );
        assert_eq!(
            clear_start(false, vec!["1".into()], false),
            ClearStart::Start(vec!["1".into()])
        );
    }

    #[test]
    fn settings_deserialize_with_defaults_and_blacklist() {
        let settings: Settings = serde_json::from_str(
            r#"{"blacklist":["g1","g2"],"confirm_clear":true,"batch_dms":true}"#,
        )
        .expect("settings JSON");
        assert!(settings.add_clear_button);
        assert!(settings.batch_guilds);
        assert!(!settings.batch_muted);
        assert!(settings.confirm_clear);
        assert!(settings.batch_dms);
        assert_eq!(settings.blacklist, vec!["g1", "g2"]);
    }

    #[test]
    fn settings_use_upstream_nested_camel_case_keys() {
        let settings: Settings = serde_json::from_str(
            r#"{
                "general": {"addClearButton": false, "confirmClear": true},
                "batch": {"guilds": false, "muted": true, "dms": true},
                "blacklist": ["g1"]
            }"#,
        )
        .expect("upstream settings JSON");
        assert!(!settings.add_clear_button);
        assert!(settings.confirm_clear);
        assert!(!settings.batch_guilds);
        assert!(settings.batch_muted);
        assert!(settings.batch_dms);
        assert_eq!(settings.blacklist, vec!["g1"]);
        let json = serde_json::to_value(&settings).unwrap();
        assert_eq!(json["general"]["addClearButton"], false);
        assert_eq!(json["general"]["confirmClear"], true);
        assert_eq!(json["batch"]["guilds"], false);
        assert_eq!(json["batch"]["muted"], true);
        assert_eq!(json["batch"]["dms"], true);
        assert_eq!(json["addClearButton"], false);
        assert_eq!(json["confirmClear"], true);
        assert_eq!(json["batchGuilds"], false);
        assert_eq!(json["batchMuted"], true);
        assert_eq!(json["batchDms"], true);
        let back: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(back, settings);
    }

    #[test]
    fn blacklist_is_exact_and_applies_to_every_server_batch() {
        let guilds = [
            guild("black", false, &[("c1", true, true, false)]),
            guild(
                "g1",
                true,
                &[("c2", true, true, false), ("c3", false, false, true)],
            ),
        ];
        let dms = [ChannelState::from_parts("dm1", true, true, false)];
        let mut settings = Settings {
            batch_dms: true,
            ..Settings::default()
        };
        settings.blacklist.push("black".into());
        assert!(is_blacklisted("black", &settings));
        assert!(!is_blacklisted("g1", &settings));
        assert!(!is_blacklisted(" black", &settings));
        assert_eq!(left_click(&guilds, &dms, &settings), vec!["c2", "dm1"]);
        let all = Settings {
            batch_muted: true,
            ..settings.clone()
        };
        assert_eq!(left_click(&guilds, &dms, &all), vec!["c2", "c3", "dm1"]);
        for target in [
            Target::Unread,
            Target::Pinged,
            Target::Muted,
            Target::AllServers,
        ] {
            let selected = select(&guilds, &dms, target, &settings);
            assert!(
                !selected.iter().any(|room| room == "c1"),
                "{target:?} skipped the blacklisted server: {selected:?}"
            );
        }
        assert_eq!(select(&guilds, &dms, Target::Dms, &settings), vec!["dm1"]);
    }

    #[test]
    fn clear_start_drops_empty_ids_and_schedule_stops_when_done() {
        assert_eq!(
            clear_start(false, vec!["".into(), " 1 ".into()], false),
            ClearStart::Start(vec![" 1 ".into()])
        );
        let mut empty = ClearSchedule::new(Vec::new());
        assert!(empty.is_done());
        assert_eq!(empty.next_due_at(), None);
        assert_eq!(empty.due(0), None);
        let mut schedule = ClearSchedule::new(vec!["a".into(), "b".into()]);
        assert_eq!(schedule.next_due_at(), Some(0));
        assert_eq!(schedule.due(0), Some(("a".into(), 0)));
        assert_eq!(schedule.next_due_at(), Some(1000));
        assert_eq!(schedule.remaining(), 1);
        assert_eq!(schedule.due(1000), Some(("b".into(), 1000)));
        assert_eq!(schedule.next_due_at(), None);
    }

    #[test]
    fn clear_schedule_deletes_one_mention_per_second() {
        let mut schedule = ClearSchedule::new(vec!["a".into(), "b".into(), "c".into()]);
        assert_eq!(schedule.total(), 3);
        assert_eq!(schedule.due(500), Some(("a".into(), 500)));
        assert_eq!(schedule.due(999), None);
        assert_eq!(schedule.due(1000), None);
        assert_eq!(schedule.due(1500), Some(("b".into(), 1500)));
        assert_eq!(schedule.due(2499), None);
        assert_eq!(schedule.due(2500), Some(("c".into(), 2500)));
        assert_eq!(schedule.due(9999), None);
        assert!(schedule.is_done());
        assert_eq!(schedule.remaining(), 0);
    }
}
