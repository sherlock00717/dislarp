//! Built-in shortcuts for the focused window. Custom global keybinds
//! remain the desktop watcher's responsibility.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use dislarp_core::application::Navigation;
use iced::{
    Task,
    keyboard::{Key, Modifiers, key},
};
use serde::{Deserialize, Serialize};

use crate::{
    app::{App, Message},
    picker::{Tab, Target},
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Shortcut {
    Help,
    Mute,
    Deafen,
    Pins,
    Inbox,
    /// Ctrl+Shift+E: the inbox's top unread room marked read.
    MarkTopInbox,
    Members,
    Emoji,
    Stickers,
    Upload,
    CopyLink,
    JoinServer,
    CurrentCall,
    Answer,
    StartCall,
    PreviousServer,
    NextServer,
}

/// The built-in keymap. Its old `help` and `groups` metadata stay parsed so
/// existing `default.json` layouts load, while the Default Shortcuts list
/// derives every shortcut's keys from `bindings`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keymap {
    pub bindings: Vec<Binding>,
    #[allow(dead_code, reason = "old layout metadata kept parsed")]
    pub help: (String, String),
    #[allow(dead_code, reason = "old layout metadata kept parsed")]
    pub groups: Vec<Group>,
}

#[allow(dead_code, reason = "old layout metadata kept parsed")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub heading: String,
    pub description: Option<String>,
    pub shortcuts: Vec<(String, String)>,
}

impl Shortcut {
    /// All built-in shortcuts, for assignment in keybinds.
    pub const ALL: [Shortcut; 17] = [
        Shortcut::Help,
        Shortcut::Mute,
        Shortcut::Deafen,
        Shortcut::Pins,
        Shortcut::Inbox,
        Shortcut::MarkTopInbox,
        Shortcut::Members,
        Shortcut::Emoji,
        Shortcut::Stickers,
        Shortcut::Upload,
        Shortcut::CopyLink,
        Shortcut::JoinServer,
        Shortcut::CurrentCall,
        Shortcut::Answer,
        Shortcut::StartCall,
        Shortcut::PreviousServer,
        Shortcut::NextServer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Shortcut::Help => "Show Keyboard Shortcuts",
            Shortcut::Mute => "Mute",
            Shortcut::Deafen => "Deafen",
            Shortcut::Pins => "Pins",
            Shortcut::Inbox => "Inbox",
            Shortcut::MarkTopInbox => "Mark Top Inbox Read",
            Shortcut::Members => "Members",
            Shortcut::Emoji => "Emoji",
            Shortcut::Stickers => "Stickers",
            Shortcut::Upload => "Upload",
            Shortcut::CopyLink => "Copy Link",
            Shortcut::JoinServer => "Join Server",
            Shortcut::CurrentCall => "Current Call",
            Shortcut::Answer => "Answer",
            Shortcut::StartCall => "Start Call",
            Shortcut::PreviousServer => "Previous Server",
            Shortcut::NextServer => "Next Server",
        }
    }
}

pub static DEFAULTS: LazyLock<Keymap> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/keybinds/default.json"))
        .expect("assets/keybinds/default.json contains a valid built-in keymap")
});

/// Rebindable overrides for the built-in (default) shortcuts, keyed by the
/// action they replace. Updated from the persisted layout at startup and on
/// every record.
static OVERRIDES: LazyLock<Mutex<HashMap<Shortcut, dislarp_core::keybinds::Shortcut>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn set_overrides(overrides: &HashMap<Shortcut, dislarp_core::keybinds::Shortcut>) {
    (*OVERRIDES.lock().unwrap_or_else(|e| e.into_inner())).clone_from(overrides);
}

/// One built-in shortcut's assigned keys, if any.
pub type ShortcutKeybind = (Shortcut, Option<dislarp_core::keybinds::Shortcut>);

/// A built-in shortcut's effective keys, as Settings shows them: a recorded
/// override, else the first legacy `shortcut_keybinds` row assigned to it,
/// else its built-in default from [`DEFAULTS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveKeys {
    pub label: String,
    /// Whether a recorded override or a legacy row holds these keys, so Reset
    /// has something to restore.
    pub customized: bool,
}

/// The first default binding for `shortcut` from the built-in keymap, as
/// Settings shows it, such as "Ctrl + Shift + M".
pub fn default_keys(shortcut: Shortcut) -> String {
    DEFAULTS
        .bindings
        .iter()
        .find(|binding| binding.action == shortcut)
        .map(Binding::label)
        .unwrap_or_default()
}

/// `shortcut`'s effective keys and whether they were customized. Precedence
/// matches [`pressed`]: overrides first, then legacy shortcut keybinds, then
/// the default keymap.
pub fn effective_keys(
    shortcut: Shortcut,
    overrides: &HashMap<Shortcut, dislarp_core::keybinds::Shortcut>,
    legacy: &[ShortcutKeybind],
) -> EffectiveKeys {
    if let Some(keys) = overrides.get(&shortcut) {
        return EffectiveKeys {
            label: keys.name(),
            customized: true,
        };
    }
    if let Some(keys) = legacy
        .iter()
        .filter(|(action, _)| *action == shortcut)
        .find_map(|(_, keys)| keys.as_ref())
    {
        return EffectiveKeys {
            label: keys.name(),
            customized: true,
        };
    }
    EffectiveKeys {
        label: default_keys(shortcut),
        customized: false,
    }
}

/// Built-in shortcut keybinds assigned in the keybinds page.
static SHORTCUT_KEYBINDS: LazyLock<Mutex<Vec<ShortcutKeybind>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

pub fn set_shortcut_keybinds(list: &[(Shortcut, Option<dislarp_core::keybinds::Shortcut>)]) {
    *SHORTCUT_KEYBINDS.lock().unwrap_or_else(|e| e.into_inner()) = list.to_vec();
}

fn override_matches(
    shortcut: &dislarp_core::keybinds::Shortcut,
    code: u32,
    modifiers: Modifiers,
) -> bool {
    let mut has_key = false;
    let mut ctrl = false;
    let mut shift = false;
    let mut alt = false;
    let mut logo = false;
    for key in shortcut.keys() {
        match dislarp_core::keybinds::modifier(key.scancode) {
            Some((_, _, "CTRL")) => ctrl = true,
            Some((_, _, "SHIFT")) => shift = true,
            Some((_, _, "ALT")) => alt = true,
            Some((_, _, "LOGO")) => logo = true,
            _ => {
                if key.scancode == code {
                    has_key = true;
                } else {
                    return false;
                }
            }
        }
    }
    has_key
        && ctrl == modifiers.control()
        && shift == modifiers.shift()
        && alt == modifiers.alt()
        && logo == modifiers.logo()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    #[serde(deserialize_with = "deserialize_modifiers")]
    modifiers: Modifiers,
    key: BoundKey,
    pub action: Shortcut,
}

impl Binding {
    /// The keys as Settings shows them, such as "Ctrl + Shift + M".
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if self.modifiers.control() {
            parts.push("Ctrl".to_owned());
        }
        if self.modifiers.shift() {
            parts.push("Shift".to_owned());
        }
        if self.modifiers.alt() {
            parts.push("Alt".to_owned());
        }
        if self.modifiers.logo() {
            parts.push("Super".to_owned());
        }
        parts.push(self.key.label());
        parts.join(" + ")
    }
}

fn deserialize_modifiers<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Modifiers, D::Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Chord {
        Ctrl,
        CtrlShift,
        CtrlAlt,
        CtrlAltShift,
    }
    let ctrl = Modifiers::CTRL;
    Ok(match Chord::deserialize(deserializer)? {
        Chord::Ctrl => ctrl,
        Chord::CtrlShift => ctrl | Modifiers::SHIFT,
        Chord::CtrlAlt => ctrl | Modifiers::ALT,
        Chord::CtrlAltShift => ctrl | Modifiers::ALT | Modifiers::SHIFT,
    })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum BoundKey {
    Character(char),
    Named(NamedKey),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum NamedKey {
    Enter,
    ArrowUp,
    ArrowDown,
}

impl BoundKey {
    fn label(&self) -> String {
        match *self {
            Self::Character(character) if character.is_ascii_alphabetic() => {
                character.to_ascii_uppercase().to_string()
            }
            Self::Character(character) => character.to_string(),
            Self::Named(NamedKey::Enter) => "Enter".to_owned(),
            Self::Named(NamedKey::ArrowUp) => "Up".to_owned(),
            Self::Named(NamedKey::ArrowDown) => "Down".to_owned(),
        }
    }

    fn matches(&self, key: &Key, latin: Option<char>) -> bool {
        match *self {
            Self::Character(character) if character.is_ascii_alphabetic() => {
                latin == Some(character.to_ascii_lowercase())
            }
            Self::Character(character) => {
                matches!(key, Key::Character(text) if text.chars().eq([character]))
            }
            Self::Named(named) => {
                let expected = match named {
                    NamedKey::Enter => key::Named::Enter,
                    NamedKey::ArrowUp => key::Named::ArrowUp,
                    NamedKey::ArrowDown => key::Named::ArrowDown,
                };
                key == &Key::Named(expected)
            }
        }
    }
}

/// A configured desktop binding has priority, so its toggle cannot run
/// twice when the same chord also has a built-in action.
pub fn custom_owns(app: &App, physical: key::Physical, modifiers: Modifiers) -> bool {
    if app.keybinds.watched.is_empty() {
        return false;
    }
    let Some(code) = crate::keybinds::known_scancode(physical) else {
        return false;
    };
    app.keybinds.watched.iter().any(|watched| {
        if let Some(status) = &app.keybinds.status {
            use dislarp_core::keybinds::Reach;
            match status.reach {
                Reach::Asking => return false,
                Reach::Desktop
                    if !status
                        .given
                        .get(&watched.id)
                        .is_some_and(|keys| !keys.is_empty()) =>
                {
                    return false;
                }
                _ => {}
            }
        }
        let mut has_key = false;
        watched
            .keys
            .keys()
            .iter()
            .all(|key| match dislarp_core::keybinds::modifier(key.scancode) {
                Some((_, _, "CTRL")) => modifiers.control(),
                Some((_, _, "SHIFT")) => modifiers.shift(),
                Some((_, _, "ALT")) => modifiers.alt(),
                Some((_, _, "LOGO")) => modifiers.logo(),
                _ => {
                    has_key |= key.scancode == code;
                    key.scancode == code
                }
            })
            && has_key
    })
}

/// A press the window heard, wherever the keys are, as a built-in; but a
/// field's own Ctrl+E (the composer's or an edit's, which opens the picker
/// for it) isn't taken twice, which would open the picker and shut it.
pub fn heard(
    key: &Key,
    physical: key::Physical,
    modifiers: Modifiers,
    status: iced::event::Status,
) -> Option<Message> {
    pressed(key, physical, modifiers)
        .filter(|shortcut| *shortcut != Shortcut::Emoji || status == iced::event::Status::Ignored)
        .map(|shortcut| Message::Shortcut(shortcut, physical, modifiers))
}

/// Exact modifiers keep AltGr, text editing and larger chords separate.
pub fn pressed(key: &Key, physical: key::Physical, modifiers: Modifiers) -> Option<Shortcut> {
    // Rebindable default (built-in) shortcuts: an override replaces the
    // default chord for its action.
    let code = crate::keybinds::scancode(physical);
    if let Some(code) = code {
        let overrides = OVERRIDES.lock().unwrap_or_else(|e| e.into_inner());
        for (action, shortcut) in overrides.iter() {
            if override_matches(shortcut, code, modifiers) {
                return Some(*action);
            }
        }
        let sk = SHORTCUT_KEYBINDS.lock().unwrap_or_else(|e| e.into_inner());
        for (action, shortcut) in sk.iter() {
            if let Some(shortcut) = shortcut
                && override_matches(shortcut, code, modifiers)
            {
                return Some(*action);
            }
        }
    }
    if !modifiers.control() || modifiers.logo() {
        return None;
    }
    let latin = key
        .to_latin(physical)
        .map(|letter| letter.to_ascii_lowercase());
    DEFAULTS
        .bindings
        .iter()
        .find(|binding| binding.modifiers == modifiers && binding.key.matches(key, latin))
        .map(|binding| binding.action)
}

pub fn update(app: &mut App, shortcut: Shortcut) -> Task<Message> {
    use Shortcut::*;
    if !crate::signin::workspace(app) || app.recording_keybind() {
        return Task::none();
    }
    // Voice controls work while a dialog is open, like the account buttons.
    match shortcut {
        Mute => return crate::account::update(app, crate::account::Event::Mute),
        Deafen => return crate::account::update(app, crate::account::Event::Deafen),
        Help => {
            return app.settings_event(crate::settings::Event::Open(
                crate::settings::Section::Keybinds,
            ));
        }
        _ => {}
    }
    if app.keys_held() {
        return Task::none();
    }
    match shortcut {
        Pins if app.header.can_pin => {
            crate::header_popovers::popover_event(app, crate::header_popovers::Event::Pins)
        }
        Inbox => crate::window_bar::update(app, crate::window_bar::Event::Inbox),
        MarkTopInbox => crate::window_bar::mark_top(app),
        Members if app.header.voice_chat.is_some() => {
            let show = !app.header.voice_chat.unwrap_or(false);
            crate::sidebar::update(app, crate::sidebar::Event::VoiceChat(show))
        }
        Members if app.header.members_available => {
            crate::members::update(app, crate::members::Event::Toggle)
        }
        Emoji | Stickers if crate::composer::composer_look(app.ctx()).enabled => {
            if shortcut == Stickers && !app.client.state().can_pick_gifs() {
                return Task::none();
            }
            crate::picker::open_picker(
                app,
                Target::Composer,
                if shortcut == Emoji {
                    Tab::Emoji
                } else {
                    Tab::Stickers
                },
            )
        }
        Upload if crate::composer::composer_look(app.ctx()).attach => crate::composer::update(
            app,
            crate::composer::Event::Uploads(crate::uploads::Event::Attach),
        ),
        CopyLink => {
            let Some(room) = app.client.state().selected.clone() else {
                return Task::none();
            };
            crate::place_menus::choose_place(
                app,
                room,
                dislarp_core::application::MenuChoice::CopyLink,
            )
        }
        JoinServer => crate::rail::update(app, crate::rail::Event::Join),
        CurrentCall => crate::call::update(app, crate::call::Event::OpenCall),
        Answer => {
            let room = crate::call::ringing(app.client.state())
                .next()
                .map(|room| room.id.clone());
            match room {
                Some(room) => crate::call::update(app, crate::call::Event::Answer(room, true)),
                None => Task::none(),
            }
        }
        StartCall if app.header.can_call && app.header.can_join => {
            crate::call::update(app, crate::call::Event::Start(false))
        }
        PreviousServer | NextServer => {
            let forward = shortcut == NextServer;
            // Borrow the existing server order; allocate only the chosen id.
            let state = app.client.state();
            let current = match &state.navigation {
                Navigation::Server(id) => state.servers.iter().position(|server| server.id == *id),
                _ => None,
            };
            let count = state.servers.len();
            let next = match (current, forward) {
                (Some(index), true) if index + 1 < count => Some(index + 1),
                (Some(index), false) => index.checked_sub(1),
                (None, true) if count > 0 => Some(0),
                (None, false) if count > 0 => Some(count - 1),
                _ => None,
            };
            match next {
                Some(index) => {
                    let id = state.servers[index].id.clone();
                    crate::rail::update(app, crate::rail::Event::Server(id))
                }
                None => crate::rail::update(app, crate::rail::Event::Home),
            }
        }
        _ => Task::none(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn shortcuts_require_exact_modifiers_and_follow_non_latin_layouts() {
        let m = Key::Character("m".into());
        let physical = key::Physical::Code(key::Code::KeyM);
        let chord = Modifiers::CTRL | Modifiers::SHIFT;
        assert_eq!(pressed(&m, physical, chord), Some(Shortcut::Mute));
        assert_eq!(pressed(&m, physical, Modifiers::CTRL), None);
        assert_eq!(pressed(&m, physical, chord | Modifiers::ALT), None);
        assert_eq!(
            pressed(&Key::Character("ь".into()), physical, chord),
            Some(Shortcut::Mute)
        );
        assert_eq!(pressed(&Key::Character("t".into()), physical, chord), None);
    }

    #[test]
    fn ctrl_shift_e_marks_the_inbox_top_read_and_ctrl_e_stays_emoji() {
        let e = Key::Character("e".into());
        let physical = key::Physical::Code(key::Code::KeyE);
        assert_eq!(
            pressed(&e, physical, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Shortcut::MarkTopInbox)
        );
        assert_eq!(
            pressed(&e, physical, Modifiers::CTRL),
            Some(Shortcut::Emoji)
        );
    }

    #[test]
    fn ctrl_slash_takes_shift_where_the_layout_needs_it() {
        let slash = Key::Character("/".into());
        let physical = key::Physical::Code(key::Code::Digit7);
        assert_eq!(
            pressed(&slash, physical, Modifiers::CTRL),
            Some(Shortcut::Help)
        );
        assert_eq!(
            pressed(&slash, physical, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Shortcut::Help)
        );
    }

    #[test]
    fn every_built_in_shortcut_has_its_default_keys_from_the_keymap() {
        for shortcut in Shortcut::ALL {
            assert!(
                !default_keys(shortcut).is_empty(),
                "{shortcut:?} has a built-in binding"
            );
        }
        assert_eq!(default_keys(Shortcut::Help), "Ctrl + /");
        assert_eq!(default_keys(Shortcut::Mute), "Ctrl + Shift + M");
        assert_eq!(default_keys(Shortcut::Answer), "Ctrl + Enter");
        assert_eq!(
            default_keys(Shortcut::CurrentCall),
            "Ctrl + Shift + Alt + V"
        );
    }

    #[test]
    fn effective_keys_prefer_overrides_then_the_first_legacy_keybind() {
        let keys = |name: &str, scancode: u32| {
            dislarp_core::keybinds::Shortcut::new(vec![dislarp_core::keybinds::Key {
                scancode,
                name: name.to_owned(),
                trigger: None,
            }])
            .expect("keys")
        };
        let legacy = vec![
            (Shortcut::Mute, Some(keys("F5", 63))),
            (Shortcut::Mute, Some(keys("F6", 64))),
            (Shortcut::Deafen, None),
            (Shortcut::Deafen, Some(keys("F8", 66))),
        ];

        assert_eq!(
            effective_keys(Shortcut::Inbox, &HashMap::new(), &legacy),
            EffectiveKeys {
                label: "Ctrl + I".to_owned(),
                customized: false
            }
        );
        assert_eq!(
            effective_keys(Shortcut::Mute, &HashMap::new(), &legacy),
            EffectiveKeys {
                label: "F5".to_owned(),
                customized: true
            }
        );
        assert_eq!(
            effective_keys(Shortcut::Deafen, &HashMap::new(), &legacy),
            EffectiveKeys {
                label: "F8".to_owned(),
                customized: true
            }
        );

        let mut overrides = HashMap::new();
        overrides.insert(Shortcut::Mute, keys("F7", 65));
        assert_eq!(
            effective_keys(Shortcut::Mute, &overrides, &legacy),
            EffectiveKeys {
                label: "F7".to_owned(),
                customized: true
            }
        );
    }

    #[test]
    fn a_fields_own_ctrl_e_is_not_taken_twice() {
        use iced::event::Status;
        let e = Key::Character("e".into());
        let physical = key::Physical::Code(key::Code::KeyE);
        let shortcut = |key: &Key, status| match heard(key, physical, Modifiers::CTRL, status) {
            Some(Message::Shortcut(shortcut, ..)) => Some(shortcut),
            _ => None,
        };
        assert_eq!(shortcut(&e, Status::Captured), None);
        assert_eq!(shortcut(&e, Status::Ignored), Some(Shortcut::Emoji));
        let p = Key::Character("p".into());
        assert_eq!(shortcut(&p, Status::Captured), Some(Shortcut::Pins));
    }
}
