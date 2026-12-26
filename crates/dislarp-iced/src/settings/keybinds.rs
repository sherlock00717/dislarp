//! Keybinds: compact custom rows with an action, inline recorder, delete
//! and enable controls, and one Default Shortcuts list of every built-in
//! shortcut with its effective keys, Record/Stop and Reset. Push to talk's
//! key is recorded on Voice's page. What a keybind is, how it's kept and how
//! its keys are recorded is the core's (`dislarp_core::keybinds`); the root
//! watches them (`crate::keybinds`).

use dislarp_core::keybinds::{Action, Binding, Key, Recorder, Shortcut};
use iced::{
    Alignment, Border, Element, Length,
    keyboard::{self, Key as Pressed, Location, key},
    widget::{column, container, row, text},
};

use super::{Drop, Event as SettingsEvent, Page, Settings};
use crate::{
    app::Message,
    controls::{Kind, action},
    ctx::{Cx, Pref as Shown, Request},
    form,
    pictures::Icon,
    theme::Theme,
};

/// Which keybind records: push to talk's (Voice's), or a row's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Talk,
    Row(usize),
    /// A built-in (default) shortcut being rebound, by its action.
    Default(crate::shortcuts::Shortcut),
    /// A row in the shortcut keybinds list.
    ShortcutRow(usize),
}

/// A keybind being recorded, and the keys pressed so far.
pub struct Recording {
    target: Target,
    recorder: Recorder,
}

/// What reaches a recording.
#[derive(Clone, Debug)]
pub enum Heard {
    /// A key went down or up; `escape` if it's Escape.
    Key {
        key: Key,
        pressed: bool,
        escape: bool,
    },
    /// The window lost the focus, so the keys' release won't come.
    Unfocused,
}

#[derive(Clone, Debug)]
pub enum Event {
    Enabled(usize, bool),
    Add,
    Remove(usize),
    /// A row's action chosen, by its place in [`Action::OFFERED`].
    Action(usize, usize),
    /// Reset a built-in shortcut override to its default.
    ResetDefault(crate::shortcuts::Shortcut),
    /// Add a shortcut keybind row.
    ShortcutAdd,
    /// Remove a shortcut keybind row.
    ShortcutRemove(usize),
    /// A shortcut keybind row's action chosen.
    ShortcutAction(usize, usize),
}

fn keybind_message(event: Event) -> Message {
    crate::app::settings(SettingsEvent::Keybind(event))
}

impl Settings {
    /// While `target` records, the keys pressed so far.
    pub(super) fn recorded(&self, target: Target) -> Option<String> {
        self.record
            .as_ref()
            .filter(|recording| recording.target == target)
            .map(|recording| recording.recorder.shown())
    }

    /// Whether a keybind is being recorded, while keybinds rest.
    pub fn recording(&self) -> bool {
        self.record.is_some()
    }

    pub(super) fn record(&mut self, target: Target, on: bool) {
        self.record = on.then(|| Recording {
            target,
            recorder: Recorder::default(),
        });
    }

    /// A key while recording: each key pressed joins the keybind, which is
    /// recorded once they're all up again; Escape, pressed first, stops
    /// without changing it; the focus going records what was pressed.
    pub(super) fn heard(&mut self, heard: Heard, cx: &mut Cx<'_>) {
        let Some(recording) = &mut self.record else {
            return;
        };
        let done = match heard {
            Heard::Key {
                escape: true,
                pressed: true,
                ..
            } if recording.recorder.is_empty() => None,
            Heard::Key { key, pressed, .. } => match recording.recorder.key(key, pressed) {
                Some(done) => Some(done),
                None => return,
            },
            Heard::Unfocused => recording.recorder.finish(),
        };
        let target = recording.target;
        self.record = None;
        let Some(keys) = done else {
            return;
        };
        let recorded_keys = keys.clone();
        match target {
            Target::Talk => {
                // Overlap: unbind any custom keybind already using these keys.
                let mut unbound = Vec::new();
                for binding in &mut cx.layout.keybinds {
                    if binding.keys.as_ref() == Some(&keys) {
                        binding.keys = None;
                        unbound.push(binding.action.label().to_owned());
                    }
                }
                if !unbound.is_empty() {
                    self.keybind_warning = Some(format!(
                        "That key was already used by {} and has been unbound.",
                        unbound.join(", ")
                    ));
                    cx.keep("keybinds", &cx.layout.keybinds);
                } else {
                    self.keybind_warning = None;
                }
                tracing::info!(keys = keys.name(), "push-to-talk keybind recorded");
                cx.keep("push_to_talk_key", &keys);
                cx.layout.voice.push_to_talk_key = Some(keys);
            }
            Target::Row(row) => {
                // Overlap: unbind push-to-talk and other custom keybinds using these keys.
                let mut unbound = Vec::new();
                if cx.layout.voice.push_to_talk_key.as_ref() == Some(&keys) {
                    cx.layout.voice.push_to_talk_key = None;
                    unbound.push("Push to Talk".to_owned());
                    cx.keep("push_to_talk_key", &cx.layout.voice.push_to_talk_key);
                }
                for (index, binding) in cx.layout.keybinds.iter_mut().enumerate() {
                    if index == row {
                        continue;
                    }
                    if binding.keys.as_ref() == Some(&keys) {
                        binding.keys = None;
                        unbound.push(binding.action.label().to_owned());
                    }
                }
                if !unbound.is_empty() {
                    self.keybind_warning = Some(format!(
                        "That key was already used by {} and has been unbound.",
                        unbound.join(", ")
                    ));
                    cx.keep("keybinds", &cx.layout.keybinds);
                } else {
                    self.keybind_warning = None;
                }
                let Some(binding) = cx.layout.keybinds.get_mut(row) else {
                    return;
                };
                tracing::info!(keys = keys.name(), action = ?binding.action, "keybind recorded");
                binding.keys = Some(keys);
                cx.keep("keybinds", &cx.layout.keybinds);
            }
            Target::Default(action) => {
                // Overlap: unbind push-to-talk, custom keybinds, other
                // overrides and legacy shortcut rows using these keys.
                let mut unbound = Vec::new();
                if cx.layout.voice.push_to_talk_key.as_ref() == Some(&keys) {
                    cx.layout.voice.push_to_talk_key = None;
                    unbound.push("Push to Talk".to_owned());
                    cx.keep("push_to_talk_key", &cx.layout.voice.push_to_talk_key);
                }
                for binding in &mut cx.layout.keybinds {
                    if binding.keys.as_ref() == Some(&keys) {
                        binding.keys = None;
                        unbound.push(binding.action.label().to_owned());
                    }
                }
                if !unbound.is_empty() {
                    cx.keep("keybinds", &cx.layout.keybinds);
                }
                let mut to_remove = Vec::new();
                for (other, other_keys) in &cx.layout.prefs.default_shortcut_overrides {
                    if *other != action && *other_keys == keys {
                        to_remove.push(*other);
                    }
                }
                for other in &to_remove {
                    cx.layout.prefs.default_shortcut_overrides.remove(other);
                    unbound.push(other.label().to_owned());
                }
                // Fold this action's legacy rows into the new override, and
                // clear other legacy rows that used the same keys.
                let legacy_before = cx.layout.prefs.shortcut_keybinds.len();
                cx.layout
                    .prefs
                    .shortcut_keybinds
                    .retain(|(other, _)| *other != action);
                let mut legacy_changed = cx.layout.prefs.shortcut_keybinds.len() != legacy_before;
                for (other, slot) in &mut cx.layout.prefs.shortcut_keybinds {
                    if slot.as_ref() == Some(&keys) {
                        *slot = None;
                        unbound.push(other.label().to_owned());
                        legacy_changed = true;
                    }
                }
                if legacy_changed {
                    cx.keep("shortcut_keybinds", &cx.layout.prefs.shortcut_keybinds);
                    crate::shortcuts::set_shortcut_keybinds(&cx.layout.prefs.shortcut_keybinds);
                }
                cx.layout
                    .prefs
                    .default_shortcut_overrides
                    .insert(action, keys.clone());
                cx.keep(
                    "default_shortcut_overrides",
                    &cx.layout.prefs.default_shortcut_overrides,
                );
                crate::shortcuts::set_overrides(&cx.layout.prefs.default_shortcut_overrides);
                if !unbound.is_empty() {
                    self.keybind_warning = Some(format!(
                        "That key was already used by {} and has been unbound.",
                        unbound.join(", ")
                    ));
                } else {
                    self.keybind_warning = None;
                }
                tracing::info!(keys = keys.name(), action = ?action, "default shortcut rebound");
                cx.request(Request::Changed(Shown::Keybinds));
                return;
            }
            Target::ShortcutRow(_) => {}
        }
        // built-in default shortcut override
        if let Target::ShortcutRow(row) = target {
            let keys = recorded_keys;
            // overlap: unbind push-to-talk, custom keybinds, overrides, and other shortcut rows
            let mut unbound = Vec::new();
            if cx.layout.voice.push_to_talk_key.as_ref() == Some(&keys) {
                cx.layout.voice.push_to_talk_key = None;
                unbound.push("Push to Talk".to_owned());
                cx.keep("push_to_talk_key", &cx.layout.voice.push_to_talk_key);
            }
            for binding in &mut cx.layout.keybinds {
                if binding.keys.as_ref() == Some(&keys) {
                    binding.keys = None;
                    unbound.push(binding.action.label().to_owned());
                }
            }
            if !unbound.is_empty() {
                cx.keep("keybinds", &cx.layout.keybinds);
            }
            // remove overrides using these keys
            let mut to_remove = Vec::new();
            for (a, k) in &cx.layout.prefs.default_shortcut_overrides {
                if k == &keys {
                    to_remove.push(*a);
                }
            }
            for a in &to_remove {
                cx.layout.prefs.default_shortcut_overrides.remove(a);
            }
            if !to_remove.is_empty() {
                cx.keep(
                    "default_shortcut_overrides",
                    &cx.layout.prefs.default_shortcut_overrides,
                );
                crate::shortcuts::set_overrides(&cx.layout.prefs.default_shortcut_overrides);
            }
            // other shortcut rows
            for (index, (_, existing)) in cx.layout.prefs.shortcut_keybinds.iter_mut().enumerate() {
                if index == row {
                    continue;
                }
                if existing.as_ref() == Some(&keys) {
                    *existing = None;
                }
            }
            if let Some((_, slot)) = cx.layout.prefs.shortcut_keybinds.get_mut(row) {
                *slot = Some(keys);
            }
            cx.keep("shortcut_keybinds", &cx.layout.prefs.shortcut_keybinds);
            crate::shortcuts::set_shortcut_keybinds(&cx.layout.prefs.shortcut_keybinds);
            if !unbound.is_empty() {
                self.keybind_warning = Some(format!(
                    "That key was already used by {} and has been unbound.",
                    unbound.join(", ")
                ));
            } else {
                self.keybind_warning = None;
            }
            cx.request(Request::Changed(Shown::Keybinds));
            return;
        }
        cx.request(Request::Changed(Shown::Keybinds));
    }

    pub(super) fn keybind_event(&mut self, event: Event, cx: &mut Cx<'_>) {
        self.keybind_warning = None;
        let keybinds = &mut cx.layout.keybinds;
        match event {
            Event::Enabled(row, enabled) => {
                let Some(binding) = keybinds.get_mut(row) else {
                    return;
                };
                binding.enabled = enabled;
                self.record = None;
            }
            Event::Add => {
                let id = keybinds.iter().map(|binding| binding.id).max().unwrap_or(0) + 1;
                keybinds.push(Binding {
                    id,
                    action: Action::Unassigned,
                    enabled: true,
                    keys: None,
                });
            }
            Event::Remove(row) => {
                if row >= keybinds.len() {
                    return;
                }
                keybinds.remove(row);
                self.record = None;
                self.open = None;
            }
            Event::ShortcutAdd => {
                cx.layout
                    .prefs
                    .shortcut_keybinds
                    .push((crate::shortcuts::Shortcut::Help, None));
                cx.keep("shortcut_keybinds", &cx.layout.prefs.shortcut_keybinds);
                crate::shortcuts::set_shortcut_keybinds(&cx.layout.prefs.shortcut_keybinds);
            }
            Event::ShortcutRemove(row) => {
                if row < cx.layout.prefs.shortcut_keybinds.len() {
                    cx.layout.prefs.shortcut_keybinds.remove(row);
                    cx.keep("shortcut_keybinds", &cx.layout.prefs.shortcut_keybinds);
                    crate::shortcuts::set_shortcut_keybinds(&cx.layout.prefs.shortcut_keybinds);
                }
            }
            Event::ShortcutAction(row, index) => {
                if let Some((action, _)) = cx.layout.prefs.shortcut_keybinds.get_mut(row)
                    && let Some(new_action) = crate::shortcuts::Shortcut::ALL.get(index).copied()
                {
                    *action = new_action;
                    cx.keep("shortcut_keybinds", &cx.layout.prefs.shortcut_keybinds);
                    crate::shortcuts::set_shortcut_keybinds(&cx.layout.prefs.shortcut_keybinds);
                }
            }
            Event::ResetDefault(action) => {
                cx.layout.prefs.default_shortcut_overrides.remove(&action);
                cx.keep(
                    "default_shortcut_overrides",
                    &cx.layout.prefs.default_shortcut_overrides,
                );
                crate::shortcuts::set_overrides(&cx.layout.prefs.default_shortcut_overrides);
                // Also clear legacy rows for this action, so Reset returns to
                // the built-in default even for layouts from before overrides.
                if cx
                    .layout
                    .prefs
                    .shortcut_keybinds
                    .iter()
                    .any(|(other, _)| *other == action)
                {
                    cx.layout
                        .prefs
                        .shortcut_keybinds
                        .retain(|(other, _)| *other != action);
                    cx.keep("shortcut_keybinds", &cx.layout.prefs.shortcut_keybinds);
                    crate::shortcuts::set_shortcut_keybinds(&cx.layout.prefs.shortcut_keybinds);
                }
                self.keybind_warning = None;
            }
            Event::Action(row, index) => {
                self.open = None;
                let (Some(binding), Some(&action)) =
                    (keybinds.get_mut(row), Action::OFFERED.get(index))
                else {
                    return;
                };
                if binding.action == action {
                    return;
                }
                binding.action = action;
            }
        }
        cx.keep("keybinds", &cx.layout.keybinds);
        cx.request(Request::Changed(Shown::Keybinds));
    }
}

impl<'a> Page<'a> {
    pub(super) fn keybinds_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let note = self.cx.keybinds.page_note().unwrap_or_else(|| {
            "Keybinds mute, deafen or talk from any app. Add one, choose what it does, and record its keys.".to_owned()
        });
        let mut custom: Vec<Element<'a, Message>> = vec![
            form::beside(
                form::title(theme, "Custom Keybinds"),
                action(
                    theme,
                    "Add a Keybind",
                    Kind::Plain,
                    Some(keybind_message(Event::Add)),
                )
                .small(),
            ),
            form::note(theme, note),
        ];
        if self.cx.layout.keybinds.is_empty() {
            custom.push(form::note(
                theme,
                "You haven't added any custom keybinds yet.",
            ));
        }
        if let Some(warning) = &self.s.keybind_warning {
            custom.push(form::note(theme, warning));
        }
        for (row, binding) in self.cx.layout.keybinds.iter().enumerate() {
            custom.push(self.keybind_row(row, binding));
        }
        let mut defaults: Vec<Element<'a, Message>> = vec![
            form::title(theme, "Default Shortcuts"),
            form::note(
                theme,
                "Shortcuts for this window. Record new keys, or Reset to the built-in default.",
            ),
        ];
        let mut rows = column![].spacing(0);
        for (index, action) in crate::shortcuts::Shortcut::ALL.into_iter().enumerate() {
            if index > 0 {
                rows = rows.push(crate::controls::bar(theme.line, Length::Fill, 1));
            }
            rows = rows.push(self.default_keybind_row(action));
        }
        let (ground, line) = (theme.raised, theme.line);
        let card: Element<'a, Message> = container(rows)
            .width(Length::Fill)
            .clip(true)
            .style(move |_| container::Style {
                background: Some(ground.into()),
                border: Border {
                    color: line,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            })
            .into();
        defaults.push(card);
        form::page([form::group(custom), form::group(defaults)])
    }

    fn default_keybind_row(self, shortcut: crate::shortcuts::Shortcut) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let settings = self.s;
        let target = Target::Default(shortcut);
        let recorded = settings.recorded(target);
        let recording = recorded.is_some();
        let effective = crate::shortcuts::effective_keys(
            shortcut,
            &self.cx.layout.prefs.default_shortcut_overrides,
            &self.cx.layout.prefs.shortcut_keybinds,
        );
        let readout = match &recorded {
            Some(keys) if keys.is_empty() => form::readout(theme, "", "Press a key...", true),
            Some(keys) => form::readout(theme, keys.clone(), "Press a key...", true),
            None => form::readout(theme, effective.label.clone(), "No shortcut", false),
        };
        let keys: Element<'a, Message> = readout.width(Length::Fixed(190.0)).into();
        let record = action(
            theme,
            if recording { "Stop" } else { "Record" },
            if recording { Kind::Danger } else { Kind::Plain },
            Some(crate::app::settings(SettingsEvent::Record(
                target, !recording,
            ))),
        )
        .small();
        let reset = action(
            theme,
            "Reset",
            Kind::Plain,
            (effective.customized && !recording)
                .then(|| keybind_message(Event::ResetDefault(shortcut))),
        )
        .small();
        container(
            row![
                text(shortcut.label())
                    .size(15)
                    .color(theme.text)
                    .width(Length::FillPortion(1)),
                keys,
                record,
                reset,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 12])
        .width(Length::Fill)
        .into()
    }

    /// Compact action and recorder fields, delete and enable controls.
    fn keybind_row(self, row: usize, binding: &'a Binding) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let settings = self.s;
        let names = Action::OFFERED
            .iter()
            .map(|action| action.label().to_owned())
            .collect();
        let chosen = Action::OFFERED
            .iter()
            .position(|&action| action == binding.action);
        let actions = form::dropdown(
            names,
            chosen,
            settings.open == Some(Drop::Keybind(row)),
            crate::app::settings(SettingsEvent::Drop(Drop::Keybind(row))),
            move |index| keybind_message(Event::Action(row, index)),
        )
        .height(38.0)
        .width(Length::FillPortion(1))
        .view(self.cx.look);
        let target = Target::Row(row);
        let recorded = settings.recorded(target);
        let recording = recorded.is_some();
        let keys = binding
            .keys
            .as_ref()
            .map(Shortcut::name)
            .unwrap_or_default();
        let readout = match recorded {
            Some(keys) if keys.is_empty() => form::readout(theme, "", "Press a key...", true),
            Some(keys) => form::readout(theme, keys, "Press a key...", true),
            None => form::readout(theme, keys, "No Keybind Set", false),
        };
        let keys: Element<'a, Message> = readout.width(Length::FillPortion(1)).into();
        let record = action(
            theme,
            if recording { "Stop" } else { "Record" },
            if recording { Kind::Danger } else { Kind::Plain },
            Some(crate::app::settings(SettingsEvent::Record(
                target, !recording,
            ))),
        )
        .small();
        let remove = self
            .cx
            .look
            .icon_button(
                Icon::Trash,
                "Remove Keybind",
                keybind_message(Event::Remove(row)),
            )
            .size(32.0, 16);
        let toggle = form::toggle(
            theme,
            binding.enabled,
            Some(keybind_message(Event::Enabled(row, !binding.enabled))),
        );
        // Discord's row: the action, its keys, delete and the switch, with
        // what the action does under them.
        let mut body = column![
            row![actions, keys, record, remove, toggle]
                .spacing(8)
                .align_y(Alignment::Center),
            form::note(theme, binding.action.description()),
        ]
        .spacing(8);
        if let Some(given) = self.cx.keybinds.given_note(&binding.shortcut_id()) {
            body = body.push(form::note(theme, given));
        }
        body.into()
    }
}

/// A keybind's recorder's button: Record keybind, Edit keybind, or Stop
/// recording while it records.
pub(super) fn record_button<'a>(
    theme: &Theme,
    target: Target,
    recording: bool,
    empty: bool,
) -> Element<'a, Message> {
    action(
        theme,
        if recording {
            "Stop recording"
        } else if empty {
            "Record keybind"
        } else {
            "Edit keybind"
        },
        if recording { Kind::Danger } else { Kind::Plain },
        Some(crate::app::settings(SettingsEvent::Record(
            target, !recording,
        ))),
    )
    .into()
}

/// A key as a keybind keeps it, from a key pressed or let go: its scan
/// code (evdev's on Linux, set 1's on Windows, as winit gives it), its
/// name as Settings shows it, and on Linux its keysym, which the desktop
/// portal takes; none for a key with no scan code.
pub fn recorded(key: &Pressed, physical: key::Physical, location: Location) -> Option<Key> {
    Some(Key {
        scancode: crate::keybinds::scancode(physical)?,
        name: key_name(key, physical, location),
        trigger: trigger(key, location),
    })
}

/// What a keyboard event says to a recording, if anything.
fn heard(
    key: &Pressed,
    physical: key::Physical,
    location: Location,
    pressed: bool,
) -> Option<Message> {
    let escape = *key == Pressed::Named(key::Named::Escape);
    let key = recorded(key, physical, location)?;
    Some(crate::app::settings(SettingsEvent::Heard(Heard::Key {
        key,
        pressed,
        escape,
    })))
}

/// While a keybind is recorded, every key goes to it, whatever has the
/// keys, and on Windows Mouse 4 and 5; and the focus going.
pub fn record_keys() -> iced::Subscription<Message> {
    iced::event::listen_with(|event, _, _| match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            location,
            repeat: false,
            ..
        }) => heard(&key, physical_key, location, true),
        iced::Event::Keyboard(keyboard::Event::KeyReleased {
            key,
            physical_key,
            location,
            ..
        }) => heard(&key, physical_key, location, false),
        #[cfg(windows)]
        iced::Event::Mouse(
            iced::mouse::Event::ButtonPressed(button) | iced::mouse::Event::ButtonReleased(button),
        ) => mouse(
            button,
            matches!(
                event,
                iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_))
            ),
        ),
        iced::Event::Window(iced::window::Event::Unfocused) => {
            Some(crate::app::settings(SettingsEvent::Heard(Heard::Unfocused)))
        }
        _ => None,
    })
}

/// Mouse 4 (Back) or 5 (Forward) on Windows, which keybinds may hold too.
#[cfg(windows)]
fn mouse(button: iced::mouse::Button, pressed: bool) -> Option<Message> {
    let (scancode, name) = match button {
        iced::mouse::Button::Back => (dislarp_core::keybinds::MOUSE_4, "Mouse 4"),
        iced::mouse::Button::Forward => (dislarp_core::keybinds::MOUSE_5, "Mouse 5"),
        _ => return None,
    };
    let key = Key {
        scancode,
        name: name.to_owned(),
        trigger: None,
    };
    Some(crate::app::settings(SettingsEvent::Heard(Heard::Key {
        key,
        pressed,
        escape: false,
    })))
}

/// A key's name as Settings shows it, as the root crate's push to talk
/// names it: "V", "Right Ctrl", "Numpad 1".
fn key_name(key: &Pressed, physical: key::Physical, location: Location) -> String {
    let side = match location {
        Location::Left => "Left ",
        Location::Right => "Right ",
        Location::Numpad => "Numpad ",
        Location::Standard => "",
    };
    match key {
        Pressed::Character(text) => format!("{side}{}", text.to_uppercase()),
        Pressed::Named(named) => {
            let named = match named {
                key::Named::Control => "Ctrl".to_owned(),
                key::Named::Super | key::Named::Meta => "Super".to_owned(),
                key::Named::ArrowUp => "Up".to_owned(),
                key::Named::ArrowDown => "Down".to_owned(),
                key::Named::ArrowLeft => "Left".to_owned(),
                key::Named::ArrowRight => "Right".to_owned(),
                key::Named::Space => "Space".to_owned(),
                named => format!("{named:?}"),
            };
            format!("{side}{named}")
        }
        Pressed::Unidentified => match physical {
            key::Physical::Code(code) => format!("{code:?}"),
            key::Physical::Unidentified(_) => "Unknown key".to_owned(),
        },
    }
}

/// The key's keysym name, as the XDG shortcuts specification writes a
/// trigger; on Linux, where only the portal needs it.
fn trigger(key: &Pressed, location: Location) -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let right = location == Location::Right;
    let side =
        |left: &str, right_name: &str| Some(if right { right_name } else { left }.to_owned());
    match key {
        Pressed::Character(text) => {
            let mut chars = text.chars();
            let (Some(char), None) = (chars.next(), chars.next()) else {
                return None;
            };
            let name = xkeysym::Keysym::from_char(char).name()?;
            Some(name.strip_prefix("XK_").unwrap_or(name).to_owned())
        }
        Pressed::Named(named) => match named {
            key::Named::Control => side("Control_L", "Control_R"),
            key::Named::Shift => side("Shift_L", "Shift_R"),
            key::Named::Alt => side("Alt_L", "Alt_R"),
            key::Named::Super | key::Named::Meta => side("Super_L", "Super_R"),
            key::Named::AltGraph => Some("ISO_Level3_Shift".to_owned()),
            key::Named::CapsLock => Some("Caps_Lock".to_owned()),
            key::Named::ScrollLock => Some("Scroll_Lock".to_owned()),
            key::Named::NumLock => Some("Num_Lock".to_owned()),
            key::Named::PageUp => Some("Prior".to_owned()),
            key::Named::PageDown => Some("Next".to_owned()),
            key::Named::Space => Some("space".to_owned()),
            key::Named::Enter => Some("Return".to_owned()),
            key::Named::Backspace => Some("BackSpace".to_owned()),
            key::Named::ArrowUp => Some("Up".to_owned()),
            key::Named::ArrowDown => Some("Down".to_owned()),
            key::Named::ArrowLeft => Some("Left".to_owned()),
            key::Named::ArrowRight => Some("Right".to_owned()),
            key::Named::Tab
            | key::Named::Insert
            | key::Named::Delete
            | key::Named::Home
            | key::Named::End
            | key::Named::Pause => Some(format!("{named:?}")),
            key::Named::ContextMenu => Some("Menu".to_owned()),
            named => {
                let name = format!("{named:?}");
                (name.starts_with('F') && name[1..].parse::<u8>().is_ok()).then_some(name)
            }
        },
        Pressed::Unidentified => None,
    }
}
