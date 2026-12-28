//! Better Chat Names: cosmetic display of guild channel names.
//!
//! Clean re-implementation of BetterDiscord's BetterChatNames by Break
//! (v1.9.3, inspired by Niemiets' DashToSpaceInChannelName). The rules, in
//! the original's order, are:
//!
//! 1. optionally strip emoji (an `Extended_Pictographic` with one adjacent
//!    `-`/`_` before and one `-`/`_`/`┃` after, or a `FE0F 20E3` keycap tail);
//! 2. optionally replace each `-` and `_` with a space, one for one, with no
//!    collapsing or trimming;
//! 3. optionally uppercase every letter at the start of the text or after a
//!    character that is not a letter and not an apostrophe (`'` / `’`);
//! 4. optionally apply the comma-separated capitalisation overrides word by
//!    word, skipping a lowercase override on the first word.
//!
//! Upstream only patches guild channels (sidebar, header, composer placeholder,
//! channel mentions and `document.title`), never users, servers, roles or DMs;
//! voice, thread and stage names are patched only while `patchUnrestricted` is
//! on. Only the text drawn on screen changes; names sent to Discord are never
//! altered.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::chat::{ChatRoom, MarkKind};

/// Upstream's default comma-separated overrides.
pub const DEFAULT_OVERRIDES: &str = "and, or, of, the, for, to, at, a, FAQ, VC, GitHub";

/// Better Chat Names' settings, with upstream's defaults.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "Capitalise Words": uppercase word starts and apply overrides.
    pub capitalise: bool,
    /// "Remove Dashes and Underscores": `-` and `_` become spaces.
    #[serde(alias = "removeDashes")]
    pub remove_dashes: bool,
    /// "Remove Emojis": strip pictographs and their adjoining separators.
    #[serde(alias = "removeEmojis")]
    pub remove_emojis: bool,
    /// "Patch Unrestricted Channels": also format voice, thread and stage names.
    #[serde(alias = "patchUnrestricted")]
    pub patch_unrestricted: bool,
    /// "Capitalisation Overrides": comma-separated words with fixed case.
    #[serde(alias = "capitalOverrides")]
    pub capital_overrides: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            capitalise: true,
            remove_dashes: true,
            remove_emojis: false,
            patch_unrestricted: true,
            capital_overrides: DEFAULT_OVERRIDES.to_owned(),
        }
    }
}

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Serialises tests that turn the plugin on and off.
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub(crate) fn test_guard() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(not(test))]
static HELD: Mutex<Option<Settings>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    // Each test keeps its own settings, out of the way of the tests beside it.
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

/// Sets whether the plugin formats names shown on screen.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Replaces the plugin's settings.
pub fn set(settings: Settings) {
    held(|held| *held = settings);
}

/// The plugin's settings, or the defaults when none are set.
pub fn settings() -> Settings {
    held(|held| held.clone())
}

/// Updates one setting in place.
pub fn update(change: impl FnOnce(&mut Settings)) {
    held(|held| change(held));
}

pub fn capitalise() -> bool {
    settings().capitalise
}

pub fn set_capitalise(on: bool) {
    update(|settings| settings.capitalise = on);
}

pub fn remove_dashes() -> bool {
    settings().remove_dashes
}

pub fn set_remove_dashes(on: bool) {
    update(|settings| settings.remove_dashes = on);
}

pub fn remove_emojis() -> bool {
    settings().remove_emojis
}

pub fn set_remove_emojis(on: bool) {
    update(|settings| settings.remove_emojis = on);
}

pub fn patch_unrestricted() -> bool {
    settings().patch_unrestricted
}

pub fn set_patch_unrestricted(on: bool) {
    update(|settings| settings.patch_unrestricted = on);
}

pub fn capital_overrides() -> String {
    settings().capital_overrides
}

pub fn set_capital_overrides(overrides: impl Into<String>) {
    update(|settings| settings.capital_overrides = overrides.into());
}

/// Formats a name for display when the plugin is on; otherwise returns it
/// unchanged.
pub fn display(name: &str) -> Cow<'_, str> {
    if !enabled() {
        return Cow::Borrowed(name);
    }
    Cow::Owned(format(name))
}

/// Formats a name as [`display`] does with explicit settings, bypassing the
/// global settings (but still respecting the enabled switch).
pub fn display_with<'a>(name: &'a str, settings: &Settings) -> Cow<'a, str> {
    if !enabled() {
        return Cow::Borrowed(name);
    }
    Cow::Owned(format_with(name, settings))
}

/// Formats a window title as upstream's `patchAppTitle` does: only while a
/// guild room is selected, never in a DM or on the app's own title.
pub fn display_title<'a>(title: &'a str, in_guild: bool) -> Cow<'a, str> {
    if !enabled() || !in_guild {
        return Cow::Borrowed(title);
    }
    Cow::Owned(format_with(title, &settings()))
}

/// [`display_title`] with explicit settings, for tests and previews.
pub fn display_title_with<'a>(title: &'a str, in_guild: bool, settings: &Settings) -> Cow<'a, str> {
    if !enabled() || !in_guild {
        return Cow::Borrowed(title);
    }
    Cow::Owned(format_with(title, settings))
}

/// Whether a room's name is a surface upstream patches: a channel-like room,
/// not a DM (and never a one-to-one DM's person's name), and not a
/// voice/stage channel or thread unless `patch_unrestricted` is on.
pub fn patches_room(room: &ChatRoom, settings: &Settings) -> bool {
    if room.direct {
        return false;
    }
    let restricted = room.voice || room.parent.is_some() || room.mark.kind == MarkKind::Stage;
    !restricted || settings.patch_unrestricted
}

/// Formats `room`'s name for its row, header or label, applying upstream's
/// guild-only and unrestricted-channel rules.
pub fn display_for_room<'a>(room: &ChatRoom, name: &'a str) -> Cow<'a, str> {
    if !enabled() {
        return Cow::Borrowed(name);
    }
    let settings = settings();
    if !patches_room(room, &settings) {
        return Cow::Borrowed(name);
    }
    Cow::Owned(format_with(name, &settings))
}

/// [`display_for_room`] with explicit settings, for tests and previews.
pub fn display_for_room_with<'a>(
    room: &ChatRoom,
    name: &'a str,
    settings: &Settings,
) -> Cow<'a, str> {
    if !enabled() || !patches_room(room, settings) {
        return Cow::Borrowed(name);
    }
    Cow::Owned(format_with(name, settings))
}

/// Formats a channel name on a surface with no room at hand, such as a channel
/// mention or Browse Channels. `restricted` marks a thread, voice or stage
/// channel, which upstream leaves alone unless `patch_unrestricted` is on.
pub fn display_channel<'a>(name: &'a str, restricted: bool) -> Cow<'a, str> {
    if !enabled() {
        return Cow::Borrowed(name);
    }
    let settings = settings();
    if restricted && !settings.patch_unrestricted {
        return Cow::Borrowed(name);
    }
    Cow::Owned(format_with(name, &settings))
}

/// The cosmetic form with the current settings: upstream's `patchText`.
pub fn format(name: &str) -> String {
    format_with(name, &settings())
}

/// The pure formatter: applies the settings' rules in upstream's order.
pub fn format_with(name: &str, settings: &Settings) -> String {
    let mut text: Cow<'_, str> = Cow::Borrowed(name);
    if settings.remove_emojis {
        text = Cow::Owned(strip_emojis(&text));
    }
    if settings.remove_dashes {
        text = Cow::Owned(
            text.chars()
                .map(|ch| if ch == '-' || ch == '_' { ' ' } else { ch })
                .collect(),
        );
    }
    if settings.capitalise {
        text = Cow::Owned(uppercase_word_starts(&text));
        if !settings.capital_overrides.is_empty() {
            text = Cow::Owned(apply_overrides(&text, &settings.capital_overrides));
        }
    }
    text.into_owned()
}

/// Whether `ch` is a Unicode letter (`L`) for upstream's `\p{L}` rule. Rust's
/// alphabetic test includes letter numbers (`Nl`, such as Roman numerals) and
/// combining marks with `Other_Alphabetic`, neither of which `\p{L}` matches.
fn is_letter(ch: char) -> bool {
    ch.is_alphabetic() && !is_combining_mark(ch) && !matches!(ch, '\u{2160}'..='\u{218F}')
}

/// Approximate the Unicode combining-mark blocks that also carry
/// `Other_Alphabetic`, which Rust's `is_alphabetic` treats as letters.
fn is_combining_mark(ch: char) -> bool {
    matches!(
        ch,
        '\u{0300}'..='\u{036F}'
            | '\u{0483}'..='\u{0489}'
            | '\u{0591}'..='\u{05BD}'
            | '\u{05BF}'
            | '\u{05C1}'..='\u{05C2}'
            | '\u{05C4}'..='\u{05C5}'
            | '\u{05C7}'
            | '\u{0610}'..='\u{061A}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{06D6}'..='\u{06DC}'
            | '\u{06DF}'..='\u{06E4}'
            | '\u{06E7}'..='\u{06E8}'
            | '\u{06EA}'..='\u{06ED}'
            | '\u{0900}'..='\u{0903}'
            | '\u{093A}'..='\u{093C}'
            | '\u{093E}'..='\u{094F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{3099}'..='\u{309A}'
            | '\u{FE20}'..='\u{FE2F}'
            | '\u{E0100}'..='\u{E01EF}'
    )
}

/// Emulates `/([-_]?\p{Extended_Pictographic}[-_┃]?)|(\uFE0F\u20E3)/gu`.
fn strip_emojis(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        // \uFE0F\u20E3: the variation selector and enclosing keycap.
        if chars[at] == '\u{FE0F}' && chars.get(at + 1) == Some(&'\u{20E3}') {
            at += 2;
            continue;
        }
        // [-_]?\p{Extended_Pictographic}[-_┃]?
        let mut picto = at;
        if matches!(chars[at], '-' | '_')
            && chars.get(at + 1).is_some_and(|&next| is_pictographic(next))
        {
            picto = at + 1;
        }
        if is_pictographic(chars[picto]) {
            at = picto + 1;
            if chars
                .get(at)
                .is_some_and(|&next| matches!(next, '-' | '_' | '┃'))
            {
                at += 1;
            }
            continue;
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// Approximates `\p{Extended_Pictographic}`: the base characters of every
/// emoji the `emojis` crate knows, excluding ASCII keycap bases, regional
/// indicators, skin-tone modifiers and joiners/selectors.
fn is_pictographic(ch: char) -> bool {
    static PICTORAPHIC: OnceLock<HashSet<char>> = OnceLock::new();
    let set = PICTORAPHIC.get_or_init(|| {
        emojis::iter()
            .filter_map(|emoji| emoji.as_str().chars().next())
            .filter(|&ch| {
                !ch.is_ascii()
                    && !('\u{1F1E6}'..='\u{1F1FF}').contains(&ch)
                    && !('\u{1F3FB}'..='\u{1F3FF}').contains(&ch)
                    && !matches!(ch, '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}')
            })
            .collect()
    });
    set.contains(&ch)
}

/// Emulates `/(?<=(^|[^\p{L}'’]))\p{L}/gu`: uppercase every letter that starts
/// the text or follows anything that is neither a letter nor an apostrophe.
fn uppercase_word_starts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut boundary = true;
    for ch in text.chars() {
        if is_letter(ch) {
            if boundary {
                out.extend(ch.to_uppercase());
            } else {
                out.push(ch);
            }
            boundary = false;
        } else {
            out.push(ch);
            boundary = ch != '\'' && ch != '’';
        }
    }
    out
}

/// Emulates `/\b\p{L}+\b/gu` (JavaScript's ASCII `\b`) with the override map.
fn apply_overrides(text: &str, overrides: &str) -> String {
    let map: HashMap<String, String> = overrides
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(|word| (word.to_lowercase(), word.to_owned()))
        .collect();
    if map.is_empty() {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    // JavaScript's `\w` (and so `\b`) is ASCII-only even under `/u`.
    let is_word_char = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
    let has_boundary = |at: usize| -> bool {
        let before = at > 0 && is_word_char(chars[at - 1]);
        let after = at < chars.len() && is_word_char(chars[at]);
        before != after
    };
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut words = 0usize;
    while at < chars.len() {
        let mut matched = None;
        if is_letter(chars[at]) && has_boundary(at) {
            let mut end = at + 1;
            while end < chars.len() && is_letter(chars[end]) {
                end += 1;
            }
            // `\p{L}+` is greedy and backtracks to the last boundary inside
            // a mixed-script word: "café" matches just "caf", because `\b`
            // sees the accented letter as a non-word character.
            while end > at && !has_boundary(end) {
                end -= 1;
            }
            if end > at {
                matched = Some(end);
            }
        }
        if let Some(end) = matched {
            let word: String = chars[at..end].iter().collect();
            at = end;
            words += 1;
            let lower = word.to_lowercase();
            // The first word keeps sentence case when its override is written
            // all-lowercase (e.g. "and", "of", "the").
            if let Some(override_word) = map.get(&lower)
                && !(words == 1 && override_word == &lower)
            {
                out.push_str(override_word);
            } else {
                out.push_str(&word);
            }
        } else {
            out.push(chars[at]);
            at += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::Network;

    fn formatted(name: &str) -> String {
        format_with(name, &Settings::default())
    }

    #[test]
    fn formats_dashes_underscores_and_capitals() {
        assert_eq!(formatted("general-chat"), "General Chat");
        assert_eq!(
            formatted("dev_announcements-2026"),
            "Dev Announcements 2026"
        );
        assert_eq!(formatted("camelCase-name"), "CamelCase Name");
        assert_eq!(formatted("  spaced__out--now  "), "  Spaced  Out  Now  ");
        assert_eq!(formatted(""), "");
        assert_eq!(formatted("---"), "   ");
        assert_eq!(formatted("россия-новости"), "Россия Новости");
    }

    #[test]
    fn upstream_default_vectors() {
        assert_eq!(formatted("general-chat"), "General Chat");
        assert_eq!(formatted("cats-and-dogs"), "Cats and Dogs");
        assert_eq!(formatted("the-best-of-the-best"), "The Best of the Best");
        assert_eq!(formatted("github-actions"), "GitHub Actions");
        assert_eq!(formatted("faq-vc-guide"), "FAQ VC Guide");
        assert_eq!(formatted("(test)"), "(Test)");
        assert_eq!(formatted("/commands"), "/Commands");
        assert_eq!(formatted("hello—world"), "Hello—World");
        assert_eq!(formatted("2fast"), "2Fast");
        assert_eq!(formatted("foo.bar-baz"), "Foo.Bar Baz");
        assert_eq!(formatted("-x--y_"), " X  Y ");
        assert_eq!(formatted("don't-stop"), "Don't Stop");
        assert_eq!(formatted("rock'n'roll"), "Rock'n'roll");
        // A leading apostrophe stops the first letter from capitalising, as
        // upstream's lookbehind does.
        assert_eq!(formatted("'quoted'"), "'quoted'");
    }

    #[test]
    fn removes_emojis_and_adjoining_separators() {
        let settings = Settings {
            remove_emojis: true,
            ..Settings::default()
        };
        assert_eq!(format_with("🔥-general", &settings), "General");
        assert_eq!(format_with("-🔥-general", &settings), "General");
        // The adjacent separator is consumed with the emoji, as upstream's
        // regex does; a separator beyond it still becomes a space.
        assert_eq!(format_with("cats🔥_dogs", &settings), "Catsdogs");
        assert_eq!(format_with("a_🔥┃b", &settings), "Ab");
        assert_eq!(format_with("a🔥┃-b", &settings), "A B");
        assert_eq!(format_with("1\u{FE0F}\u{20E3}-chan", &settings), "1 Chan");
        // Without the option the pictograph stays, and the dash becomes a
        // space as usual.
        assert_eq!(formatted("🔥-general"), "🔥 General");
        // Non-pictographic ASCII and digits are not stripped.
        assert_eq!(format_with("a-0-b", &settings), "A 0 B");
    }

    #[test]
    fn settings_control_each_step() {
        let bare = Settings {
            capitalise: false,
            remove_dashes: false,
            remove_emojis: false,
            patch_unrestricted: true,
            capital_overrides: String::new(),
        };
        assert_eq!(format_with("general-chat", &bare), "general-chat");
        let spaces_only = Settings {
            capitalise: false,
            ..Settings::default()
        };
        assert_eq!(format_with("cats-and-dogs", &spaces_only), "cats and dogs");
        let caps_only = Settings {
            remove_dashes: false,
            ..Settings::default()
        };
        assert_eq!(format_with("cats-and-dogs", &caps_only), "Cats-and-Dogs");
        let no_overrides = Settings {
            capital_overrides: String::new(),
            ..Settings::default()
        };
        assert_eq!(format_with("cats-and-dogs", &no_overrides), "Cats And Dogs");
        let custom = Settings {
            capital_overrides: "and, iPhone, api".into(),
            ..Settings::default()
        };
        assert_eq!(
            format_with("iphone-and-api-guide", &custom),
            "iPhone and api Guide"
        );
        // Overrides do not apply to non-Latin words because JS \b is ASCII.
        assert_eq!(
            format_with("россия-и-новости", &Settings::default()),
            "Россия И Новости"
        );
    }

    #[test]
    fn upstream_edge_and_option_vectors() {
        // Additional vectors derived from the upstream regexes.
        let cases: &[(&str, &str)] = &[
            ("a--b", "A  B"),
            ("-x", " X"),
            ("x-", "X "),
            ("__a__", "  A  "),
            ("foo_bar--baz", "Foo Bar  Baz"),
            ("l’été-name", "L’été Name"),
            ("don’t-stop", "Don’t Stop"),
            ("''quoted", "''quoted"),
            ("a’b-c", "A’b C"),
            ("россия-and-dogs", "Россия And Dogs"),
            ("a1-and", "A1 And"),
            ("and1", "And1"),
            ("(and)", "(And)"),
            ("THE-best", "THE Best"),
            ("API-guide", "API Guide"),
            ("api-guide", "Api Guide"),
            ("iPhone-And-API-guide", "IPhone and API Guide"),
            ("and-or-of-the-for-to-at-a", "And or of the for to at a"),
            // `\b` is ASCII-only: the ASCII prefix of a word ending in an
            // accented letter is still a match for overrides, and counts as
            // a word for the first-word exception.
            ("x-andé", "X andé"),
            ("1россия2-and", "1Россия2 and"),
        ];
        for (input, expected) in cases {
            assert_eq!(formatted(input), *expected, "{input}");
        }
        let custom = Settings {
            capital_overrides: "caf, CAF, foo, FOO, and, api, API, iPhone, mac".into(),
            ..Settings::default()
        };
        assert_eq!(format_with("café", &custom), "CAFé");
        assert_eq!(format_with("x-café", &custom), "X CAFé");
        assert_eq!(format_with("bar-fooé", &custom), "Bar FOOé");
        // Empty/duplicate override entries: whitespace-only is no map, and
        // later duplicates win.
        let whitespace = Settings {
            capital_overrides: " , , ".into(),
            ..Settings::default()
        };
        assert_eq!(format_with("cats-and-dogs", &whitespace), "Cats And Dogs");
        let duplicates = Settings {
            capital_overrides: "api, API".into(),
            ..Settings::default()
        };
        assert_eq!(format_with("api-guide", &duplicates), "API Guide");
        let caps_off = Settings {
            capitalise: false,
            capital_overrides: "and, API".into(),
            ..Settings::default()
        };
        assert_eq!(format_with("cats-and-dogs", &caps_off), "cats and dogs");
    }

    #[test]
    fn emoji_edge_vectors() {
        let with_emojis = Settings {
            remove_emojis: true,
            ..Settings::default()
        };
        assert_eq!(format_with("🔥", &with_emojis), "");
        assert_eq!(format_with("©-chan", &with_emojis), "Chan");
        // A keycap needs both the variation selector and enclosing mark; the
        // standalone enclosing mark stays.
        assert_eq!(
            format_with("1\u{20E3}-chan", &with_emojis),
            "1\u{20E3} Chan"
        );
        assert_eq!(format_with("a\u{FE0F}\u{20E3}b", &with_emojis), "Ab");
        // Regional indicators are not Extended_Pictographic.
        assert_eq!(format_with("🇺🇸-general", &with_emojis), "🇺🇸 General");
        // Emoji stripping combines with the other switches independently.
        let no_dashes = Settings {
            remove_emojis: true,
            remove_dashes: false,
            ..Settings::default()
        };
        assert_eq!(format_with("🔥-gen-eral", &no_dashes), "Gen-Eral");
        let no_caps = Settings {
            remove_emojis: true,
            capitalise: false,
            ..Settings::default()
        };
        assert_eq!(format_with("🔥-general", &no_caps), "general");
    }

    #[test]
    fn display_with_and_room_with_honor_enabled_and_settings() {
        let _guard = super::test_guard();
        let emoji = Settings {
            remove_emojis: true,
            ..Settings::default()
        };
        set_enabled(false);
        assert!(matches!(
            display_with("🔥-general", &emoji),
            Cow::Borrowed("🔥-general")
        ));
        set_enabled(true);
        set(Settings {
            capitalise: false,
            ..Settings::default()
        });
        // The explicit settings are used, not the global ones.
        assert_eq!(display_with("🔥-general", &emoji), "General");
        assert_eq!(display_with("cats-and-dogs", &emoji), "Cats and Dogs");
        let mut guild = room(Network::Discord, false);
        guild.name = "cats-and-dogs".into();
        let mut restricted = room(Network::Discord, false);
        restricted.voice = true;
        let mut dm = room(Network::Discord, true);
        dm.name = "cats-and-dogs".into();
        let default = Settings::default();
        let gated_off = Settings {
            patch_unrestricted: false,
            ..Settings::default()
        };
        assert_eq!(
            display_for_room_with(&guild, &guild.name, &default),
            "Cats and Dogs"
        );
        assert_eq!(
            display_for_room_with(&restricted, &restricted.name, &gated_off),
            "cats-and-dogs"
        );
        assert_eq!(
            display_for_room_with(&restricted, &restricted.name, &default),
            "Cats and Dogs"
        );
        assert_eq!(
            display_for_room_with(&dm, &dm.name, &default),
            "cats-and-dogs"
        );
        assert!(patches_room(&guild, &default));
        assert!(!patches_room(&dm, &default));
        assert!(!patches_room(&restricted, &gated_off));
        set_enabled(false);
    }

    #[test]
    fn window_title_formats_only_in_guilds_like_upstream() {
        let _guard = super::test_guard();
        let guild_title = "Dislarp | #general-chat";
        let dm_title = "Dislarp | bob";
        set_enabled(false);
        assert!(matches!(display_title(guild_title, true), Cow::Borrowed(_)));
        set_enabled(true);
        set(Settings::default());
        assert_eq!(display_title(guild_title, true), "Dislarp | #General Chat");
        // Upstream's document.title example.
        assert_eq!(
            display_title("Discord | #general-chat", true),
            "Discord | #General Chat"
        );
        assert_eq!(display_title(dm_title, false), dm_title);
        assert_eq!(display_title("Dislarp", true), "Dislarp");
        let mut custom = Settings {
            remove_emojis: true,
            ..Settings::default()
        };
        custom.capital_overrides = "FAQ, iPhone".into();
        assert_eq!(
            display_title_with("Dislarp | #faq-🔥", true, &custom),
            "Dislarp | #FAQ"
        );
        assert_eq!(
            display_title_with("Dislarp | #faq-🔥", false, &custom),
            "Dislarp | #faq-🔥"
        );
        set_enabled(false);
    }

    #[test]
    fn settings_accept_upstream_camel_case_json_and_defaults() {
        let parsed: Settings = serde_json::from_str(
            r#"{
                "capitalise": false,
                "removeDashes": false,
                "removeEmojis": true,
                "patchUnrestricted": false,
                "capitalOverrides": "API, iPhone"
            }"#,
        )
        .unwrap();
        assert_eq!(
            parsed,
            Settings {
                capitalise: false,
                remove_dashes: false,
                remove_emojis: true,
                patch_unrestricted: false,
                capital_overrides: "API, iPhone".into(),
            }
        );
        let missing: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(missing, Settings::default());
    }

    #[test]
    fn settings_defaults_and_accessors() {
        let defaults = Settings::default();
        assert!(defaults.capitalise);
        assert!(defaults.remove_dashes);
        assert!(!defaults.remove_emojis);
        assert!(defaults.patch_unrestricted);
        assert_eq!(defaults.capital_overrides, DEFAULT_OVERRIDES);
        assert!(capitalise());
        assert!(remove_dashes());
        assert!(!remove_emojis());
        assert!(patch_unrestricted());
        let _ = capital_overrides();
        set_remove_emojis(true);
        assert!(remove_emojis());
        set_remove_emojis(false);
        set_capitalise(true);
        set_remove_dashes(true);
        set_patch_unrestricted(true);
        set_capital_overrides(DEFAULT_OVERRIDES);
    }

    fn room(network: Network, direct: bool) -> ChatRoom {
        ChatRoom {
            id: "discord:1:2".into(),
            network,
            capabilities: Network::Discord.capabilities(),
            name: "cats-and-dogs".into(),
            direct,
            voice: false,
            voice_limit: None,
            encrypted: false,
            members: 0,
            unread: 0,
            mentions: 0,
            muted: false,
            last_read: None,
            locked: false,
            join_locked: false,
            read_only: false,
            can_attach: true,
            can_embed_links: true,
            reacts: crate::chat::Reacts::Any,
            slowmode: 0,
            slowed: false,
            timed_out_until: None,
            category: String::new(),
            category_id: None,
            request: false,
            person: None,
            people: vec![],
            ringing: vec![],
            call_region: None,
            incoming: false,
            avatar: None,
            group_avatars: None,
            decoration: None,
            nameplate: None,
            style: None,
            upload_limit: 0,
            presence: None,
            activity: None,
            activities: Default::default(),
            parent: None,
            forum: false,
            mark: Default::default(),
            unlisted: false,
            tag: None,
            official: false,
            empty: false,
            preview: None,
            voice_started: None,
        }
    }

    #[test]
    fn gates_rooms_like_upstream() {
        let _guard = super::test_guard();
        set_enabled(false);
        let guild = room(Network::Discord, false);
        let dm = room(Network::Discord, true);
        assert_eq!(display_for_room(&guild, "cats-and-dogs"), "cats-and-dogs");
        set_enabled(true);
        assert_eq!(display_for_room(&guild, "cats-and-dogs"), "Cats and Dogs");
        // DMs and group DMs are never touched; non-DM rooms on another
        // network (a Matrix room) are channel-like and still formatted.
        assert_eq!(display_for_room(&dm, "cats-and-dogs"), "cats-and-dogs");
        let matrix = room(Network::Matrix, false);
        assert_eq!(display_for_room(&matrix, "cats-and-dogs"), "Cats and Dogs");
        let matrix_dm = room(Network::Matrix, true);
        assert_eq!(
            display_for_room(&matrix_dm, "cats-and-dogs"),
            "cats-and-dogs"
        );
        // Voice, thread and stage names wait for patchUnrestricted.
        let mut voice = room(Network::Discord, false);
        voice.voice = true;
        let mut thread = room(Network::Discord, false);
        thread.parent = Some("discord:1:3".into());
        let mut stage = room(Network::Discord, false);
        stage.mark.kind = MarkKind::Stage;
        for restricted in [&voice, &thread, &stage] {
            assert_eq!(
                display_for_room(restricted, "cats-and-dogs"),
                "Cats and Dogs"
            );
            set_patch_unrestricted(false);
            assert_eq!(
                display_for_room(restricted, "cats-and-dogs"),
                "cats-and-dogs"
            );
            set_patch_unrestricted(true);
        }
        // A normal channel is still formatted even with patchUnrestricted off.
        set_patch_unrestricted(false);
        assert_eq!(display_for_room(&guild, "cats-and-dogs"), "Cats and Dogs");
        assert_eq!(display_channel("cats-and-dogs", false), "Cats and Dogs");
        assert_eq!(display_channel("cats-and-dogs", true), "cats-and-dogs");
        set_patch_unrestricted(true);
        assert_eq!(display_channel("cats-and-dogs", true), "Cats and Dogs");
        set_enabled(false);
    }

    #[test]
    fn scratch_fuzz_against_node() {
        // The corpus is a developer-machine artifact left in scratch while the
        // Node reference implementation was being compared; skip without it.
        let Ok(raw) =
            std::fs::read_to_string("/home/sherlock/.hermes/cache/scratch/bcn/vectors.json")
        else {
            return;
        };
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let mut settings = Vec::new();
        for v in doc["settingsList"].as_array().unwrap() {
            settings.push(Settings {
                capitalise: v["capitalise"].as_bool().unwrap(),
                remove_dashes: v["removeDashes"].as_bool().unwrap(),
                remove_emojis: v["removeEmojis"].as_bool().unwrap(),
                patch_unrestricted: true,
                capital_overrides: v["capitalOverrides"].as_str().unwrap().to_owned(),
            });
        }
        let mut shown = 0;
        let mut count = 0;
        for case in doc["out"].as_array().unwrap() {
            let input = case["input"].as_str().unwrap();
            let k = case["settings"].as_u64().unwrap() as usize;
            let expected = case["output"].as_str().unwrap();
            let got = format_with(input, &settings[k]);
            if got != expected {
                count += 1;
                if shown < 30 {
                    shown += 1;
                    eprintln!("k={k} input={input:?} node={expected:?} rust={got:?}");
                }
            }
        }
        assert_eq!(count, 0, "{count} mismatches");
    }

    #[test]
    fn disabled_keeps_the_real_name() {
        let _guard = super::test_guard();
        set_enabled(false);
        assert_eq!(display("general-chat"), "general-chat");
        set_enabled(true);
        assert_eq!(display("general-chat"), "General Chat");
        assert_eq!(display("cats-and-dogs"), "Cats and Dogs");
        assert_eq!(display(""), "");
        set_enabled(false);
    }
}
