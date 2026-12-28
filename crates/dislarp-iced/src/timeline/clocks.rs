//! The times the timeline shows, moved on as they turn: each minute while
//! something shows one, each midnight for the messages' days.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};

use dislarp_core::chat::ChatMessage;
use iced::Task;

use crate::app::{App, Message};

/// BetterAnimations: how long a fresh row waits, unbuilt, before it is
/// forgotten (so scrolling old rows into view never plays their entrance).
pub(crate) const ROW_READY_MS: u64 = 1_500;
/// BetterAnimations: the stagger between rows entering together.
pub(crate) const ROW_STAGGER_MS: u64 = 24;
/// The most rows a stagger spaces out; later rows share the last slot.
const ROW_MAX_ORDER: u32 = 12;
/// How many message items arrival tracking remembers.
const ROW_TRACKED: usize = 4_096;
/// Slack after an entrance's stagger and duration before it stops wrapping.
const ROW_ACTIVE_SLACK_MS: u64 = 250;
/// The most rows animated at once; older ones are dropped first.
const ROW_ACTIVE: usize = 256;

/// Which rows just appeared: BetterAnimations' Messages surface animates
/// newly arrived messages and a freshly loaded history, not every row that
/// happens to scroll into the virtualized window.
#[derive(Default)]
struct RowMotion {
    /// Message items seen by [`note_rows`], to tell new rows from old ones.
    seen: HashSet<String>,
    /// The same items in arrival order, for bounded eviction.
    queue: VecDeque<String>,
    /// Rows noted as fresh and not yet built, by item: stagger order and
    /// the time after which they no longer enter with motion.
    ready: HashMap<String, (u32, u64)>,
    /// Rows whose entrance has started, by item: stagger order and the time
    /// after which their wrapper may stop being built. Keeping the wrapper
    /// until then lets an in-flight `reveal` finish rather than snap to rest.
    active: HashMap<String, (u32, u64)>,
}

impl RowMotion {
    fn prune(&mut self, now_ms: u64) {
        self.ready.retain(|_, (_, until)| *until > now_ms);
        self.active.retain(|_, (_, until)| *until > now_ms);
    }
}

static ROWS: Mutex<Option<RowMotion>> = Mutex::new(None);

fn with_rows<T>(with: impl FnOnce(&mut RowMotion) -> T) -> T {
    let mut guard = ROWS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    with(guard.get_or_insert_with(RowMotion::default))
}

/// Notes the timeline's messages at `now_ms`: a batch with nothing seen
/// before is an initial load and staggers all its rows; otherwise only
/// messages appended after the known ones are new arrivals and animate,
/// while prepended history is marked seen silently.
pub(crate) fn note_rows(messages: &[Arc<ChatMessage>], now_ms: u64) {
    let items: Vec<&str> = messages
        .iter()
        .map(|message| message.item.as_str())
        .filter(|item| !item.is_empty())
        .collect();
    if items.is_empty() {
        return;
    }
    with_rows(|state| {
        state.prune(now_ms);
        let known: Vec<bool> = items
            .iter()
            .map(|item| state.seen.contains(*item))
            .collect();
        let mut fresh: Vec<(String, u32)> = Vec::new();
        if !known.iter().any(|known| *known) {
            for (index, item) in items.iter().enumerate() {
                fresh.push(((*item).to_owned(), (index as u32).min(ROW_MAX_ORDER)));
            }
        } else {
            let first_known = known.iter().position(|known| *known).unwrap_or(0);
            let last_known = known.iter().rposition(|known| *known).unwrap_or(0);
            let mut arrivals = 0u32;
            for (index, item) in items.iter().enumerate() {
                if known[index] {
                    continue;
                }
                if index > last_known && index >= first_known {
                    fresh.push(((*item).to_owned(), arrivals.min(ROW_MAX_ORDER)));
                    arrivals = arrivals.saturating_add(1);
                }
            }
        }
        for item in &items {
            if state.seen.insert((*item).to_owned()) {
                state.queue.push_back((*item).to_owned());
            }
        }
        for (item, order) in fresh {
            if state.active.contains_key(&item) {
                continue;
            }
            state
                .ready
                .entry(item)
                .or_insert((order, now_ms.saturating_add(ROW_READY_MS)));
        }
        while state.seen.len() > ROW_TRACKED {
            let Some(oldest) = state.queue.pop_front() else {
                break;
            };
            state.seen.remove(&oldest);
            state.ready.remove(&oldest);
            state.active.remove(&oldest);
        }
    });
}

/// Whether `item` is waiting to enter, or is still inside its entrance.
pub(crate) fn row_is_fresh(item: &str, now_ms: u64) -> bool {
    with_rows(|state| {
        state
            .ready
            .get(item)
            .is_some_and(|(_, until)| now_ms < *until)
            || state
                .active
                .get(item)
                .is_some_and(|(_, until)| now_ms < *until)
    })
}

/// Claims `item`'s entrance when it is built: returns its stagger order
/// once and keeps returning it while the entrance runs for `duration_ms`
/// (plus its stagger and a little slack), then lets the wrapper go.
pub(crate) fn claim_row(item: &str, now_ms: u64, duration_ms: u64) -> Option<u32> {
    with_rows(|state| {
        state.prune(now_ms);
        if let Some(&(order, until)) = state.active.get(item)
            && now_ms < until
        {
            return Some(order);
        }
        let (order, ready_until) = state.ready.remove(item)?;
        if now_ms >= ready_until {
            return None;
        }
        let delay = ROW_STAGGER_MS.saturating_mul(u64::from(order));
        let until = now_ms
            .saturating_add(delay)
            .saturating_add(duration_ms)
            .saturating_add(ROW_ACTIVE_SLACK_MS);
        if state.active.len() >= ROW_ACTIVE
            && let Some(oldest) = state
                .active
                .iter()
                .min_by_key(|(_, (_, until))| *until)
                .map(|(item, _)| item.clone())
        {
            state.active.remove(&oldest);
        }
        state.active.insert(item.to_owned(), (order, until));
        Some(order)
    })
}

/// The timers of the clocks on screen: one to the next minute while
/// something shows minutes (a busy voice channel's call, an open poll,
/// the Activity panel's cards, Active Now, the account's game), one to the
/// next midnight while a timeline shows; and what of the first the lists
/// worked out as they were made.
#[derive(Default)]
pub struct Clocks {
    pub minute_armed: bool,
    pub day_armed: bool,
    /// A sidebar row shows its call's length; a loaded poll counts down.
    pub calls: bool,
    pub polls: bool,
    /// Scroll bookkeeping, kept here with the timeline's other copied-by-
    /// default memory: the rows last reported as in view (and whether at
    /// the end), and the rows last checked for pictures, with when.
    pub scroll: ScrollMemory,
}

/// What scrolling last told the core and last asked pictures about, so a
/// scroll frame neither reports unchanged rows nor scans for pictures.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollMemory {
    pub reported: Option<(usize, usize, bool)>,
    pub asked: Option<(usize, usize)>,
    pub asked_at: Option<std::time::Instant>,
}

/// How long until the next whole minute, a little past it.
pub(super) fn to_next_minute() -> Duration {
    let ms = dislarp_core::clock::now_ms();
    Duration::from_millis(60_000 - ms % 60_000 + 50)
}

/// How long until the next local midnight, a little past it.
pub(super) fn to_next_midnight() -> Duration {
    let now = chrono::Local::now();
    let tomorrow = now
        .date_naive()
        .succ_opt()
        .and_then(|day| day.and_hms_opt(0, 0, 1));
    tomorrow
        .and_then(|midnight| midnight.and_local_timezone(chrono::Local).earliest())
        .and_then(|midnight| (midnight - now).to_std().ok())
        .unwrap_or(Duration::from_secs(3600))
}

/// The clock message times are shown on: 12-hour, and with seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub twelve_hour: bool,
    pub seconds: bool,
}

impl Clock {
    /// When a message was sent, as its author line says it: the core's own
    /// words for one without a time.
    pub fn sent(self, message: &ChatMessage, now: u64) -> String {
        if message.timestamp == 0 {
            return message.time.clone();
        }
        dislarp_core::clock::sent(message.timestamp, now, self.twelve_hour, self.seconds)
    }

    /// When a forwarded message's original was sent; none when unknown.
    pub fn forwarded(self, message: &ChatMessage, now: u64) -> Option<Arc<str>> {
        let timestamp = message.forward_origin.as_ref()?.timestamp;
        (timestamp != 0)
            .then(|| dislarp_core::clock::forwarded(timestamp, now, self.twelve_hour).into())
    }
}

/// Whether something on screen shows minutes.
pub(super) fn minutes_shown(app: &App) -> bool {
    app.timeline.clocks.calls
        || app.timeline.clocks.polls
        || (crate::header::members_shown(app) && !app.roster.activity_cards.is_empty())
        || crate::active_now::active_now_minutes(app)
        || crate::status::popover_playing(app)
}

/// Arms the timer to the next minute while something shows minutes,
/// and to the next midnight while a timeline shows: one wake each,
/// no interval running for nothing.
pub fn arm_clocks(app: &mut App) -> Task<Message> {
    let mut tasks = Vec::new();
    if !app.timeline.clocks.minute_armed && minutes_shown(app) {
        app.timeline.clocks.minute_armed = true;
        app.minute = dislarp_core::clock::now_ms() / 1000 / 60 * 60;
        tasks.push(crate::after(to_next_minute(), Message::Minute));
    }
    if !app.timeline.clocks.day_armed && !app.timeline.messages.is_empty() {
        app.timeline.clocks.day_armed = true;
        tasks.push(crate::after(to_next_midnight(), Message::Day));
    }
    Task::batch(tasks)
}

/// The minute turned: the clocks that show it move on.
pub fn minute_turned(app: &mut App) -> Task<Message> {
    app.timeline.clocks.minute_armed = false;
    app.minute = dislarp_core::clock::now_ms() / 1000 / 60 * 60;
    app.timeline.clocks.polls = crate::polls::open_poll(&app.timeline.messages, app.minute);
    crate::members::make_activity_cards(app);
    arm_clocks(app)
}

/// The day turned: each message's time is worked out again, so
/// today's read as yesterday's. The rows keep their text and heights.
pub fn day_turned(app: &mut App) -> Task<Message> {
    app.timeline.clocks.day_armed = false;
    let prefs = &app.layout.prefs;
    let clock = Clock {
        twelve_hour: prefs.twelve_hour_clock,
        seconds: prefs.clock_seconds,
    };
    let now = dislarp_core::clock::now_ms() / 1000;
    for (look, message) in app
        .timeline
        .looks
        .iter_mut()
        .zip(app.timeline.messages.iter())
    {
        look.time = clock.sent(message, now).into();
        look.forward_time = clock.forwarded(message, now);
    }
    if let Some(aside) = &mut app.aside {
        for (look, message) in aside.looks.iter_mut().zip(aside.messages.iter()) {
            look.time = clock.sent(message, now).into();
            look.forward_time = clock.forwarded(message, now);
        }
    }
    arm_clocks(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(item: &str) -> Arc<ChatMessage> {
        Arc::new(ChatMessage {
            item: item.into(),
            author: "ann".into(),
            sender: "ann".into(),
            ..ChatMessage::default()
        })
    }

    #[test]
    fn initial_rows_stagger_and_only_later_arrivals_enter_again() {
        let now = dislarp_core::clock::now_ms();
        let batch = vec![
            message("clocks-motion-a"),
            message("clocks-motion-b"),
            message("clocks-motion-c"),
        ];
        note_rows(&batch, now);
        assert_eq!(claim_row("clocks-motion-a", now, 400), Some(0));
        assert_eq!(claim_row("clocks-motion-b", now, 400), Some(1));
        assert_eq!(claim_row("clocks-motion-c", now, 400), Some(2));
        assert_eq!(
            claim_row("clocks-motion-b", now + 10, 400),
            Some(1),
            "a rebuild during the entrance keeps its wrapper and order"
        );
        let mut appended = batch;
        appended.push(message("clocks-motion-new"));
        note_rows(&appended, now + 20);
        assert_eq!(
            claim_row("clocks-motion-new", now + 20, 400),
            Some(0),
            "a new arrival enters alone"
        );
        note_rows(&appended, now + 30);
        assert!(
            !row_is_fresh("clocks-motion-a", now + 10_000),
            "old rows stop wrapping once their entrance is over"
        );
    }

    #[test]
    fn prepended_history_is_marked_seen_without_an_entrance() {
        let now = dislarp_core::clock::now_ms();
        let batch = vec![message("clocks-hist-b"), message("clocks-hist-c")];
        note_rows(&batch, now);
        assert_eq!(claim_row("clocks-hist-b", now, 400), Some(0));
        let mut older = vec![message("clocks-hist-a0"), message("clocks-hist-a1")];
        older.extend(batch);
        note_rows(&older, now + 10);
        assert!(
            !row_is_fresh("clocks-hist-a0", now + 10),
            "messages loaded above the window do not animate when scrolled to"
        );
        assert_eq!(claim_row("clocks-hist-a0", now + 10, 400), None);
    }
}
