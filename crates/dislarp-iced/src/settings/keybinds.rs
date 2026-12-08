//! Keybinds: compact custom rows with an action, inline recorder, delete
//! and enable controls, and the built-in shortcuts in grouped cards.
//! What records a keybind's keys, push to talk's on
//! Voice's page among them. What a keybind is, how it's kept and how its
//! keys are recorded is the core's (`dislarp_core::keybinds`); the root
//! watches them (`crate::keybinds`).

use dislarp_core::keybinds::{Action, Binding, Key, Recorder, Shortcut};
use iced::{
    Alignment, Border, Element, Length, Padding,
    keyboard::{self, Key as Pressed, Location, key},
    widget::{Space, button, column, container, row, text},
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
            Target::Default(_) => {}
            Target::ShortcutRow(_) => {}
        }
        // built-in default shortcut override
        if let Target::Default(action) = target {
            // overlap: unbind push-to-talk, custom keybinds, and other overrides
            let mut unbound = Vec::new();
            let keys = recorded_keys.clone();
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
            // remove any other override using these keys
            let mut to_remove = Vec::new();
            for (a, k) in &cx.layout.prefs.default_shortcut_overrides {
                if *a != action && *k == keys {
                    to_remove.push(*a);
                }
            }
            for a in &to_remove {
                cx.layout.prefs.default_shortcut_overrides.remove(a);
                unbound.push(format!("{:?}", a));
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
        if let Target::ShortcutRow(row) = target {
            let keys = recorded_keys.clone();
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
                if let Some((action, _)) = cx.layout.prefs.shortcut_keybinds.get_mut(row) {
                    if let Some(new_action) = crate::shortcuts::Shortcut::ALL.get(index).copied() {
                        *action = new_action;
                        cx.keep("shortcut_keybinds", &cx.layout.prefs.shortcut_keybinds);
                        crate::shortcuts::set_shortcut_keybinds(&cx.layout.prefs.shortcut_keybinds);
                    }
                }
            }
            Event::ResetDefault(action) => {
                cx.layout.prefs.default_shortcut_overrides.remove(&action);
                cx.keep(
                    "default_shortcut_overrides",
                    &cx.layout.prefs.default_shortcut_overrides,
                );
                crate::shortcuts::set_overrides(&cx.layout.prefs.default_shortcut_overrides);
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
        // Discord's page: Custom Keybinds with Add a Keybind beside its
        // title, then Default Keybinds, the list's own shortcut first.
        let note = self.cx.keybinds.page_note().unwrap_or_else(|| {
            "Keybinds mute, deafen or talk from any app. Add one, choose what it does, and record its keys.".to_owned()
        });
        let mut custom = column![
            form::beside(
                form::title(theme, "Custom Keybinds"),
                action(
                    theme,
                    "Add a Keybind",
                    Kind::Plain,
                    Some(keybind_message(Event::Add)),
                ),
            ),
            form::note(theme, note),
        ]
        .spacing(16);
        if self.cx.layout.keybinds.is_empty() {
            custom = custom.push(form::note(
                theme,
                "You haven't added any custom keybinds yet.",
            ));
        }
        if let Some(warning) = &self.s.keybind_warning {
            custom = custom.push(form::note(theme, warning));
        }
        for (row, binding) in self.cx.layout.keybinds.iter().enumerate() {
            custom = custom.push(self.keybind_row(row, binding));
        }
        let defaults = &*crate::shortcuts::DEFAULTS;
        let help = &defaults.help;
        let heading = column![
            form::title(theme, "Default Keybinds"),
            shortcut_card(theme, [(help.0.as_str(), help.1.as_str())]),
        ]
        .spacing(24);
        let mut parts = column![custom, heading].spacing(40);
        for group in &defaults.groups {
            let shortcuts = group
                .shortcuts
                .iter()
                .map(|(label, keys)| (label.as_str(), keys.as_str()));
            let description = group.description.as_deref();
            let mut group = column![
                text(group.heading.as_str())
                    .size(18)
                    .font(crate::fonts::SEMIBOLD)
                    .color(theme.text)
            ]
            .spacing(8);
            if let Some(description) = description {
                group = group.push(text(description).size(13).color(theme.secondary));
            }
            group = group
                .push(Space::new().height(8))
                .push(shortcut_card(theme, shortcuts));
            parts = parts.push(group);
        }
        // Rebindable built-in (default) shortcuts.
        let mut seen: Vec<crate::shortcuts::Shortcut> = Vec::new();
        for binding in &defaults.bindings {
            if !seen.contains(&binding.action) {
                seen.push(binding.action);
            }
        }
        if !seen.is_empty() {
            let mut section =
                column![form::title(theme, "Rebindable Default Shortcuts")].spacing(8);
            section = section.push(form::note(
                theme,
                "Override a built-in shortcut's keys. Reset restores the default.",
            ));
            for action in seen {
                section = section.push(self.default_keybind_row(action));
            }
            parts = parts.push(section);
        }
        // Shortcut (built-in) keybinds.
        let mut shortcut_section = column![form::title(theme, "Shortcut Keybinds")].spacing(8);
        shortcut_section = shortcut_section.push(form::note(
            theme,
            "Assign built-in actions (Help, Mute, …) to keys, including combos like Win + R.",
        ));
        for (row, (action, keys)) in self.cx.layout.prefs.shortcut_keybinds.iter().enumerate() {
            shortcut_section =
                shortcut_section.push(self.shortcut_keybind_row(row, *action, keys.clone()));
        }
        let add = button(
            container(
                text("Add a shortcut keybind")
                    .size(13)
                    .font(crate::fonts::MEDIUM),
            )
            .height(Length::Fill)
            .align_y(Alignment::Center),
        )
        .height(28)
        .padding([0, 12])
        .on_press(crate::app::settings(SettingsEvent::Keybind(
            Event::ShortcutAdd,
        )))
        .style(move |_, status| button::Style {
            background: Some(
                if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    theme.button_default_hover
                } else {
                    theme.button_default
                }
                .into(),
            ),
            text_color: theme.text,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        shortcut_section = shortcut_section.push(add);
        parts = parts.push(shortcut_section);
        parts.width(Length::Fill).into()
    }

    fn default_keybind_row(self, action: crate::shortcuts::Shortcut) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let settings = self.s;
        let target = Target::Default(action);
        let recorded = settings.recorded(target);
        let recording = recorded.is_some();
        let override_keys = self
            .cx
            .layout
            .prefs
            .default_shortcut_overrides
            .get(&action)
            .cloned();
        let shown = match recorded {
            Some(keys) if keys.is_empty() => "Press a key...".to_owned(),
            Some(keys) => keys,
            None => override_keys
                .as_ref()
                .map(dislarp_core::keybinds::Shortcut::name)
                .unwrap_or_else(|| "Default".to_owned()),
        };
        let record = button(
            container(
                text(if recording { "Stop" } else { "Record" })
                    .size(13)
                    .font(crate::fonts::MEDIUM),
            )
            .height(Length::Fill)
            .align_y(Alignment::Center),
        )
        .height(28)
        .padding([0, 12])
        .on_press(crate::app::settings(SettingsEvent::Record(
            target, !recording,
        )))
        .style(move |_, status| button::Style {
            background: Some(
                if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    theme.button_default_hover
                } else {
                    theme.button_default
                }
                .into(),
            ),
            text_color: theme.text,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        let mut row = row![
            text(action.label())
                .size(15)
                .color(theme.text)
                .width(Length::FillPortion(1)),
            container(text(shown).size(14).color(theme.text)).width(Length::FillPortion(1)),
            record,
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if override_keys.is_some() {
            let reset = button(
                container(text("Reset").size(13).font(crate::fonts::MEDIUM))
                    .height(Length::Fill)
                    .align_y(Alignment::Center),
            )
            .height(28)
            .padding([0, 12])
            .on_press(crate::app::settings(SettingsEvent::Keybind(
                Event::ResetDefault(action),
            )))
            .style(move |_, status| button::Style {
                background: Some(
                    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        theme.button_default_hover
                    } else {
                        theme.button_default
                    }
                    .into(),
                ),
                text_color: theme.text,
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
            row = row.push(reset);
        }
        row.into()
    }

    fn shortcut_keybind_row(
        self,
        row: usize,
        action: crate::shortcuts::Shortcut,
        keys: Option<dislarp_core::keybinds::Shortcut>,
    ) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let settings = self.s;
        let target = Target::ShortcutRow(row);
        let recorded = settings.recorded(target);
        let recording = recorded.is_some();
        let shown = match recorded {
            Some(k) if k.is_empty() => "Press a key...".to_owned(),
            Some(k) => k,
            None => keys
                .as_ref()
                .map(dislarp_core::keybinds::Shortcut::name)
                .unwrap_or_else(|| "No Keybind Set".to_owned()),
        };
        // action dropdown
        let names: Vec<String> = crate::shortcuts::Shortcut::ALL
            .iter()
            .map(|a| a.label().to_owned())
            .collect();
        let chosen = crate::shortcuts::Shortcut::ALL
            .iter()
            .position(|&a| a == action);
        let action_picker = form::dropdown(
            names,
            chosen,
            settings.open == Some(Drop::Keybind(row)),
            crate::app::settings(SettingsEvent::Drop(Drop::Keybind(row))),
            move |index| keybind_message(Event::ShortcutAction(row, index)),
        )
        .height(38.0)
        .width(Length::Fixed(180.0))
        .view(self.cx.look);
        let record = button(
            container(
                text(if recording { "Stop" } else { "Record" })
                    .size(13)
                    .font(crate::fonts::MEDIUM),
            )
            .height(Length::Fill)
            .align_y(Alignment::Center),
        )
        .height(28)
        .padding([0, 12])
        .on_press(crate::app::settings(SettingsEvent::Record(
            target, !recording,
        )))
        .style(move |_, status| button::Style {
            background: Some(
                if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    theme.button_default_hover
                } else {
                    theme.button_default
                }
                .into(),
            ),
            text_color: theme.text,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        let remove = button(
            container(text("Remove").size(13).font(crate::fonts::MEDIUM))
                .height(Length::Fill)
                .align_y(Alignment::Center),
        )
        .height(28)
        .padding([0, 12])
        .on_press(crate::app::settings(SettingsEvent::Keybind(
            Event::ShortcutRemove(row),
        )))
        .style(move |_, status| button::Style {
            background: Some(
                if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    theme.button_default_hover
                } else {
                    theme.button_default
                }
                .into(),
            ),
            text_color: theme.text,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        row![
            action_picker,
            container(text(shown).size(14).color(theme.text)).width(Length::Fill),
            record,
            remove,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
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
        let shown = match recorded {
            Some(keys) if keys.is_empty() => "Press a key...".to_owned(),
            Some(keys) => keys,
            None if keys.is_empty() => "No Keybind Set".to_owned(),
            None => keys,
        };
        let (ground, edge, ink) = (
            theme.field,
            if recording {
                theme.accent
            } else {
                crate::theme::mix(theme.field, theme.muted, 0.35)
            },
            if binding.keys.is_none() && !recording {
                theme.muted
            } else {
                theme.text
            },
        );
        let (rest, hover, button_ink) = if recording {
            (theme.danger, theme.danger_hover, theme.on_danger)
        } else {
            (theme.button_default, theme.button_default_hover, theme.text)
        };
        let record = button(
            container(
                text(if recording { "Stop" } else { "Record" })
                    .size(13)
                    .font(crate::fonts::MEDIUM),
            )
            .height(Length::Fill)
            .align_y(Alignment::Center),
        )
        .height(28)
        .padding([0, 12])
        .on_press(crate::app::settings(SettingsEvent::Record(
            target, !recording,
        )))
        .style(move |_, status| button::Style {
            background: Some(
                if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    hover
                } else {
                    rest
                }
                .into(),
            ),
            text_color: button_ink,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        let keys = container(
            row![
                container(
                    text(shown)
                        .size(14)
                        .color(ink)
                        .wrapping(text::Wrapping::None)
                )
                .width(Length::Fill)
                .clip(true),
                record,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(Padding {
            top: 4.0,
            right: 4.0,
            bottom: 4.0,
            left: 12.0,
        })
        .height(38)
        .align_y(Alignment::Center)
        .width(Length::FillPortion(1))
        .style(move |_| container::Style {
            background: Some(ground.into()),
            border: Border {
                color: edge,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        });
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
            row![actions, keys, remove, toggle]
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

fn shortcut_card<'a>(
    theme: &Theme,
    shortcuts: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Element<'a, Message> {
    let mut rows = column![];
    for (index, (label, keys)) in shortcuts.into_iter().enumerate() {
        if index > 0 {
            rows = rows.push(crate::controls::bar(theme.line, Length::Fill, 1));
        }
        let mut chords = column![keycaps(theme, keys.split(" / ").next().unwrap_or(keys))]
            .spacing(5)
            .align_x(Alignment::End);
        if let Some((first, second)) = keys.split_once(" / ") {
            // "Ctrl + Alt + Up / Down" shows the modifiers on both lines.
            let alternative = first.rsplit_once(" + ").map_or_else(
                || second.to_owned(),
                |(prefix, _)| format!("{prefix} + {second}"),
            );
            chords = chords.push(keycaps(theme, &alternative));
        }
        rows = rows.push(
            container(
                row![
                    text(label)
                        .size(15)
                        .color(theme.secondary)
                        .width(Length::Fill),
                    chords,
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            )
            .padding([16, 16])
            .width(Length::Fill),
        );
    }
    let (ground, line) = (theme.raised, theme.line);
    container(rows)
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
        .into()
}

fn keycaps<'a>(theme: &Theme, chord: &str) -> Element<'a, Message> {
    let (ground, line, ink) = (theme.panel, theme.line, theme.secondary);
    row(chord.split(" + ").map(|key| {
        let label = match key {
            "Up" => "↑".to_owned(),
            "Down" => "↓".to_owned(),
            "Left" => "←".to_owned(),
            "Right" => "→".to_owned(),
            _ => key.to_uppercase(),
        };
        container(text(label).size(11).font(crate::fonts::SEMIBOLD).color(ink))
            .padding([3, 6])
            .style(move |_| container::Style {
                background: Some(ground.into()),
                border: Border {
                    color: line,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            })
            .into()
    }))
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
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
