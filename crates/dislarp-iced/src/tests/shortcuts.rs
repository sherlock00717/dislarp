use super::{preview, shows, start};
use crate::{
    app::Message,
    settings::{self, Section},
    shortcuts::{self, Shortcut},
};

#[test]
fn built_in_shortcuts_show_the_list_and_respect_dialogs_and_recording() {
    let (mut app, _folder) = preview();
    let _ = shortcuts::update(&mut app, Shortcut::Inbox);
    assert!(app.inbox.is_some());
    let _ = shortcuts::update(&mut app, Shortcut::Inbox);
    assert!(app.inbox.is_none());
    let _ = shortcuts::update(&mut app, Shortcut::Help);
    assert_eq!(app.win.settings_section, Section::Keybinds);
    assert!(app.win.settings.get().is_some());
    let _ = shortcuts::update(&mut app, Shortcut::Inbox);
    assert!(app.inbox.is_none(), "settings keep chat shortcuts out");
    let deafened = app.layout.deafen_on_join;
    let _ = shortcuts::update(&mut app, Shortcut::Deafen);
    assert_eq!(
        app.layout.deafen_on_join, !deafened,
        "voice works in settings"
    );
    let _ = app.update(crate::app::settings(settings::Event::Record(
        settings::keybinds::Target::Talk,
        true,
    )));
    let _ = shortcuts::update(&mut app, Shortcut::Deafen);
    assert_eq!(
        app.layout.deafen_on_join, !deafened,
        "recording suppresses built-ins"
    );
}

#[test]
fn built_in_shortcuts_do_nothing_before_signin() {
    let folder = tempfile::tempdir_in(super::local()).expect("test folder");
    let mut app = start(&folder, false);
    let _ = shortcuts::update(&mut app, Shortcut::Help);
    assert!(app.win.settings.get().is_none());
}

#[test]
fn configured_keybinds_take_priority_over_built_ins() {
    use dislarp_core::keybinds::{Action, Shortcut as Keys, Watched};
    use iced::keyboard::{
        Key, Location, Modifiers,
        key::{Code, Named, Physical},
    };
    let (mut app, _folder) = preview();
    let record = |key, code, location| {
        settings::keybinds::recorded(&key, Physical::Code(code), location).expect("recorded key")
    };
    let keys = Keys::new(vec![
        record(
            Key::Named(Named::Control),
            Code::ControlLeft,
            Location::Left,
        ),
        record(Key::Named(Named::Shift), Code::ShiftLeft, Location::Left),
        record(Key::Character("m".into()), Code::KeyM, Location::Standard),
    ])
    .expect("chord");
    app.keybinds.watched = vec![Watched {
        id: "test".into(),
        action: Action::ToggleMute,
        keys,
    }];
    let physical = Physical::Code(Code::KeyM);
    let chord = Modifiers::CTRL | Modifiers::SHIFT;
    assert!(shortcuts::custom_owns(&app, physical, chord));
    assert!(!shortcuts::custom_owns(&app, physical, Modifiers::CTRL));
    assert!(!shortcuts::custom_owns(
        &app,
        Physical::Code(Code::KeyD),
        chord
    ));
    app.keybinds.status = Some(dislarp_core::keybinds::Status {
        reach: dislarp_core::keybinds::Reach::Desktop,
        given: Default::default(),
    });
    assert!(
        !shortcuts::custom_owns(&app, physical, chord),
        "an unapproved portal shortcut cannot suppress a built-in"
    );
}

#[test]
fn a_built_in_chord_does_not_also_act_on_the_focused_message() {
    use iced::keyboard::{
        Key, Modifiers,
        key::{Code, Named, Physical},
    };
    let (mut app, _folder) = preview();
    app.keyed = Some(
        app.timeline
            .messages
            .iter()
            .find(|message| message.own && message.can_edit)
            .expect("own message")
            .item
            .clone(),
    );
    let keyed = app.keyed.clone();
    let _ = app.update(Message::Pressed(
        Key::Character("e".into()),
        Modifiers::CTRL,
        Physical::Code(Code::KeyE),
        None,
    ));
    assert!(
        app.client.state().edit().is_none(),
        "Ctrl+E must not also edit"
    );
    let _ = app.update(Message::Pressed(
        Key::Named(Named::Enter),
        Modifiers::CTRL,
        Physical::Code(Code::Enter),
        None,
    ));
    assert!(
        app.win.menu.is_none(),
        "Ctrl+Enter must not open the message menu"
    );
    let _ = app.update(Message::Pressed(
        Key::Named(Named::ArrowUp),
        Modifiers::CTRL | Modifiers::ALT,
        Physical::Code(Code::ArrowUp),
        None,
    ));
    assert_eq!(
        app.keyed, keyed,
        "server navigation must not step through messages"
    );
    let _ = app.update(Message::Shortcut(
        Shortcut::Emoji,
        Physical::Code(Code::KeyE),
        Modifiers::CTRL,
    ));
    assert_eq!(
        app.win.picker.get().map(|picker| picker.tab),
        Some(crate::picker::Tab::Emoji)
    );
}

#[test]
fn keybinds_page_lists_every_default_shortcut_once() {
    let (mut app, _folder) = preview();
    app.shell.frame.height = 2400.0;
    crate::window_bar::fit_window(&mut app);
    let _ = app.update(crate::app::settings(settings::Event::Open(
        Section::Keybinds,
    )));
    assert!(shows(&app, "Default Shortcuts"));
    assert!(shows(&app, "Show Keyboard Shortcuts"));
    assert!(shows(&app, "Ctrl + /"));
    assert!(shows(&app, "Ctrl + Shift + M"));
    assert!(shows(&app, "Record"));
    assert!(shows(&app, "Reset"));
    assert!(!shows(&app, "Default Keybinds"));
    assert!(!shows(&app, "Rebindable Default Shortcuts"));
    assert!(!shows(&app, "Shortcut Keybinds"));
    assert!(!shows(&app, "Add a shortcut keybind"));
}

#[test]
fn keybinds_page_shows_override_then_first_legacy_keybind() {
    use dislarp_core::keybinds::{Key as CoreKey, Shortcut as CoreShortcut};
    let key = |name: &str, scancode: u32| {
        CoreShortcut::new(vec![CoreKey {
            scancode,
            name: name.to_owned(),
            trigger: None,
        }])
        .expect("keys")
    };
    let (mut app, _folder) = preview();
    app.layout.prefs.shortcut_keybinds = vec![
        (Shortcut::Mute, Some(key("F5", 63))),
        (Shortcut::Mute, Some(key("F6", 64))),
        (Shortcut::Deafen, Some(key("F8", 66))),
    ];
    app.layout
        .prefs
        .default_shortcut_overrides
        .insert(Shortcut::Mute, key("F7", 65));
    app.shell.frame.height = 2400.0;
    crate::window_bar::fit_window(&mut app);
    let _ = app.update(crate::app::settings(settings::Event::Open(
        Section::Keybinds,
    )));
    assert!(shows(&app, "F7"), "the override wins for Mute");
    assert!(shows(&app, "F8"), "a legacy row still shows for Deafen");
    assert!(!shows(&app, "F5"), "the overridden legacy row is not shown");
    assert!(!shows(&app, "F6"), "later legacy rows are not listed again");
    assert!(!shows(&app, "Ctrl + Shift + M"));
    assert!(!shows(&app, "Ctrl + Shift + D"));
}

#[test]
fn recording_and_resetting_a_default_shortcut_updates_override_and_legacy() {
    use crate::settings::keybinds::{Event as KeybindEvent, Heard, Target, recorded};
    use dislarp_core::keybinds::{Key as CoreKey, Shortcut as CoreShortcut};
    use iced::keyboard::{
        Key, Location, Modifiers,
        key::{Code, Physical},
    };
    let key = |name: &str, scancode: u32| {
        CoreShortcut::new(vec![CoreKey {
            scancode,
            name: name.to_owned(),
            trigger: None,
        }])
        .expect("keys")
    };
    let (mut app, _folder) = preview();
    app.layout.prefs.shortcut_keybinds = vec![(Shortcut::Mute, Some(key("F5", 63)))];
    app.shell.frame.height = 2400.0;
    crate::window_bar::fit_window(&mut app);
    let _ = app.update(crate::app::settings(settings::Event::Open(
        Section::Keybinds,
    )));

    let _ = app.update(crate::app::settings(settings::Event::Record(
        Target::Default(Shortcut::Mute),
        true,
    )));
    assert!(app.recording_keybind());
    let physical = Physical::Code(Code::KeyD);
    let d = recorded(&Key::Character("d".into()), physical, Location::Standard).expect("D key");
    for pressed in [true, false] {
        let _ = app.update(crate::app::settings(settings::Event::Heard(Heard::Key {
            key: d.clone(),
            pressed,
            escape: false,
        })));
    }
    assert!(!app.recording_keybind());
    assert_eq!(
        app.layout
            .prefs
            .default_shortcut_overrides
            .get(&Shortcut::Mute)
            .map(CoreShortcut::name),
        Some("D".to_owned())
    );
    assert!(
        app.layout.prefs.shortcut_keybinds.is_empty(),
        "the legacy row is folded into the override"
    );
    assert_eq!(
        shortcuts::pressed(&Key::Character("d".into()), physical, Modifiers::default()),
        Some(Shortcut::Mute),
        "the recorded override works"
    );
    assert!(shows(&app, "D"));

    let _ = app.update(crate::app::settings(settings::Event::Keybind(
        KeybindEvent::ResetDefault(Shortcut::Mute),
    )));
    assert!(
        !app.layout
            .prefs
            .default_shortcut_overrides
            .contains_key(&Shortcut::Mute)
    );
    assert!(app.layout.prefs.shortcut_keybinds.is_empty());
    assert!(shows(&app, "Ctrl + Shift + M"));
    assert!(!shows(&app, "F5"));
}

#[test]
fn recording_does_not_type_into_or_navigate_messages() {
    use iced::keyboard::{
        Key, Modifiers,
        key::{Code, Physical},
    };
    let (mut app, _folder) = preview();
    let _ = shortcuts::update(&mut app, Shortcut::Help);
    let _ = app.update(crate::app::settings(settings::Event::Record(
        settings::keybinds::Target::Talk,
        true,
    )));
    let draft = app.composer.draft.text();
    let _ = app.update(Message::Pressed(
        Key::Character("x".into()),
        Modifiers::default(),
        Physical::Code(Code::KeyX),
        dislarp_iced_kit::field::Typed::of(&Key::Character("x".into()), Modifiers::default()),
    ));
    assert_eq!(app.composer.draft.text(), draft);
    assert!(app.recording_keybind());
}
