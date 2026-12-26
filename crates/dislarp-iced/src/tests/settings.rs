//! Settings: Appearance offers theme shortcuts, Themes manages installed and
//! custom themes, preferences are kept across a restart, a device is chosen
//! in Voice & video, and push to talk's key is recorded and kept.

use dislarp_core::voice;
use iced::{
    Point,
    keyboard::{Key, Location, key},
    mouse,
    widget::Id,
};

use super::{change, interact, local, preview, shows, start, start_unguarded};
use crate::{
    app::{
        App, Message,
        layers::{Layer, Popup},
    },
    settings::{
        Event, Section, THEME_COLOUR_CODE, ThemeEvent, appearance_event, voice::Event as VoiceEvent,
    },
};

/// Settings on a section, in a window tall enough to show its whole page.
fn open(app: &mut App, section: Section) {
    app.shell.frame.height = 2400.0;
    crate::window_bar::fit_window(app);
    let _ = app.update(crate::app::settings(Event::Open(section)));
}

fn open_plugin_settings(app: &mut App, name: &str) {
    let _ = app.update(crate::app::settings(Event::Plugins(
        crate::settings::plugins::Event::ClosePlugin,
    )));
    interact(app, |ui| {
        ui.click(name).expect("the plugin's card");
    });
}

fn toggle_plugin(app: &mut App, name: &str) {
    open_plugin_settings(app, name);
    interact(app, |ui| {
        ui.click("Enabled").expect("the plugin's enable switch");
    });
}

fn stored(folder: &tempfile::TempDir) -> serde_json::Value {
    serde_json::from_slice(&{
        crate::layout::flush(folder.path());
        std::fs::read(folder.path().join("layout.json")).expect("the layout")
    })
    .expect("JSON")
}

#[test]
fn custom_sounds_show_call_tones_and_keep_files_when_turned_off() {
    use dislarp_core::themes::media::SoundSlot;

    use crate::custom_sounds::Choice;

    let (mut app, folder) = preview();
    open(&mut app, Section::Sounds);
    assert!(!app.layout.voice.adjust_each_sound);
    assert!(!shows(&app, "Incoming call"));
    interact(&mut app, |ui| {
        ui.click("Custom sound set").expect("the switch");
    });
    assert!(shows(&app, "Incoming call"));
    assert!(shows(&app, "Outgoing call"));
    assert!(!shows(&app, "Uploaded file"));

    interact(&mut app, |ui| {
        let row = super::last(ui, "Outgoing call");
        let source = ui
            .find(
                |candidate: iced_test::selector::Candidate<'_>| match candidate {
                    iced_test::selector::Candidate::Text {
                        content: "Default",
                        visible_bounds: Some(bounds),
                        ..
                    } if (bounds.center_y() - row.y).abs() < 8.0 => Some(bounds.center()),
                    _ => None,
                },
            )
            .expect("the outgoing call's source");
        ui.point_at(source);
        let _ = ui.simulate(iced_test::simulator::click());
    });
    // A file or the default, no other set's sounds: the only Glow is the
    // sound set's, above the rows.
    assert!(shows(&app, "Custom"));
    interact(&mut app, |ui| {
        assert!(super::last(ui, "Glow").y < super::last(ui, "Incoming call").y);
    });
    interact(&mut app, |ui| {
        ui.click("Custom").expect("the file picker option");
    });
    assert!(!shows(&app, "Custom"));
    assert_eq!(
        app.layout.voice.sound_choice(SoundSlot::Ringback),
        Choice::Default,
    );
    crate::custom_sounds::save(folder.path(), SoundSlot::Ring, &[100, -100]).unwrap();
    interact(&mut app, |ui| {
        ui.click("Custom sound set")
            .expect("turn the custom set off");
    });
    assert!(app.layout.voice.custom_sounds.is_empty());
    let mut reopened = start(&folder, true);
    open(&mut reopened, Section::Sounds);
    assert!(!reopened.layout.voice.uses_custom_sounds());
    assert!(reopened.layout.voice.custom_sounds.is_empty());
    interact(&mut reopened, |ui| {
        ui.click("Custom sound set")
            .expect("turn the custom set back on");
    });
    assert!(shows(&reopened, "Uploaded file"));
    assert_eq!(
        reopened.layout.voice.sound_choice(SoundSlot::Ring),
        Choice::File
    );
    assert_eq!(
        reopened.layout.voice.sound_choice(SoundSlot::Ringback),
        Choice::Default,
    );
    reopened.shell.frame.width = 800.0;
    crate::window_bar::fit_window(&mut reopened);
    assert!(shows(&reopened, "Outgoing call"));
    assert!(shows(&reopened, "Uploaded file"));
}

/// The text glow switch stops a theme's soft edge, and is kept.
#[test]
fn the_text_glow_switch_stops_the_soft_edge_and_is_kept() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Appearance);
    assert!(shows(&app, "Draw text glow"), "the switch");
    interact(&mut app, |ui| {
        ui.click("Draw text glow").expect("the switch");
    });
    assert_eq!(app.layout.prefs.text_glow, Some(false), "off at once");
    assert_eq!(stored(&folder)["text_glow"], false, "and kept");
}

/// Settings open moving, once: their motion starts as they open, stays
/// through what's done in them, and turns to closing as they close, the
/// Settings closed kept, taking nothing, until they've been drawn going.
#[test]
fn settings_open_and_close_as_a_popup() {
    let (mut app, _folder) = preview();
    assert!(app.popups_moving().is_empty());
    open(&mut app, Section::Account);
    let opening = app.popups_moving();
    assert_eq!(opening.len(), 1, "Settings' motion");
    assert!(!opening[0].1, "opening");
    open(&mut app, Section::Appearance);
    assert_eq!(
        app.popups_moving(),
        opening,
        "the same motion, not a new one"
    );
    let _ = app.update(crate::app::settings(Event::Close));
    assert!(app.win.settings.get().is_none(), "closed");
    assert!(app.win.settings.leaving().is_some(), "drawn going");
    assert_eq!(app.popups_moving(), [(opening[0].0, true)], "closing");
    // Escape is the window's again while they go.
    assert!(app.layers().all(|layer| layer != Layer::Settings));
    let _ = app.update(Message::PopupGone(Popup::Layer(Layer::Settings)));
    assert!(app.win.settings.leaving().is_none(), "gone");
    assert!(app.popups_moving().is_empty());
}

/// Settings opened again as they close are the new ones, opening: the
/// ones going go at once.
#[test]
fn settings_opened_again_as_they_close_open_anew() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Account);
    let _ = app.update(crate::app::settings(Event::Close));
    open(&mut app, Section::Appearance);
    assert!(app.win.settings.leaving().is_none());
    let moving = app.popups_moving();
    assert_eq!(moving.len(), 1);
    assert!(!moving[0].1, "opening");
}

#[test]
fn a_theme_chosen_with_reduced_motion_shows_at_once_and_is_kept() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Account);
    assert!(shows(&app, "My account"));
    interact(&mut app, |ui| {
        ui.click("Appearance").expect("the section");
    });
    assert!(shows(&app, "Dislarp"), "the first theme family");
    let _ = app.update(crate::settings::appearance_event(
        crate::settings::ThemeEvent::ReduceMotion(true),
    ));
    interact(&mut app, |ui| {
        ui.click("Sakura").expect("its tile");
    });
    assert_eq!(app.theme.id, "sakura", "at once");
    assert_eq!(stored(&folder)["theme"], "sakura");
    assert!(shows(&app, "Current: Sakura"));
    // Escape closes Settings and lets go of what it held.
    let _ = app.update(Message::Key(
        Key::Named(key::Named::Escape),
        Default::default(),
    ));
    assert!(!app.win.settings.is_open());
    assert_eq!(
        start(&folder, true).theme.id,
        "sakura",
        "the next start too"
    );
}

#[test]
fn appearance_filters_the_tiles_and_opens_the_import_menu() {
    let (mut app, _folder) = preview();
    assert_eq!(
        app.theme.id, "catppuccin-macchiato",
        "Catppuccin Macchiato is the default"
    );
    open(&mut app, Section::Appearance);
    assert!(shows(&app, "Catppuccin"));
    assert!(shows(&app, "Macchiato"));
    assert!(shows(&app, "Current: Catppuccin Macchiato"));
    assert!(!shows(&app, "Yap"), "the retired Yap theme isn't offered");
    interact(&mut app, |ui| {
        ui.click("Frappé").expect("a dark theme");
    });
    interact(&mut app, |ui| {
        ui.click("Light").expect("the light filter");
    });
    assert!(shows(&app, "Catppuccin"));
    assert!(shows(&app, "Latte"));
    assert!(!shows(&app, "Macchiato"));
    assert!(!shows(&app, "Frappé"));
    assert!(!shows(&app, "Yap"), "Yap stays out of the filtered tiles");
    assert!(
        shows(&app, "Current: Catppuccin Frappé"),
        "selection survives the filter"
    );

    interact(&mut app, |ui| {
        ui.click("Dark").expect("the dark filter");
    });
    assert!(shows(&app, "Macchiato"));
    assert!(shows(&app, "Frappé"));
    assert!(!shows(&app, "Latte"));
    assert!(!shows(&app, "Yap"));
    assert!(!shows(&app, "Custom themes"));

    interact(&mut app, |ui| {
        ui.click("Import").expect("the import menu");
    });
    assert!(shows(&app, "From file"));
    assert!(shows(&app, "From clipboard"));
    let _ = app.update(Message::Key(
        Key::Named(key::Named::Escape),
        Default::default(),
    ));
    assert!(app.win.settings.is_open());
    assert!(!shows(&app, "From clipboard"));
}

fn ctrl_shift_t(app: &mut App) {
    let _ = app.update(Message::Key(
        Key::Character("t".into()),
        iced::keyboard::Modifiers::CTRL | iced::keyboard::Modifiers::SHIFT,
    ));
}

/// A small package installed in `folder`, as `installed:dev.example.small`.
fn install_small_package(folder: &tempfile::TempDir) {
    let fetched = dislarp_core::themes::install::Fetched::new(
        "https://github.com/ada/small".into(),
        String::new(),
        "main".into(),
        "0123456789abcdef0123456789abcdef01234567".into(),
        dislarp_core::themes::check::Files {
            manifest: r##"{ "theme_api": 1, "id": "dev.example.small", "name": "Small",
                "version": "1.0.0", "variants": { "dark": { "base": "yap" } } }"##
                .into(),
            ..Default::default()
        },
    )
    .expect("a package");
    dislarp_core::themes::install::Themes::open(folder.path())
        .install(&fetched)
        .expect("installed");
}

#[test]
fn ctrl_shift_t_turns_a_package_off_even_over_settings() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    install_small_package(&folder);
    let mut app = start(&folder, true);
    assert!(app.choose_theme("installed:dev.example.small"));
    assert!(app.theme.packaged());
    open(&mut app, Section::Themes);
    ctrl_shift_t(&mut app);
    assert_eq!(app.theme.id, "catppuccin-macchiato");
    assert!(!app.theme.packaged());
    let kept = stored(&folder);
    assert!(kept["theme"].is_null());
    assert_eq!(kept["previous_theme"], "installed:dev.example.small");
}

/// Only a package is turned off: a palette theme stays, and isn't kept
/// as anything else.
#[test]
fn ctrl_shift_t_leaves_a_palette_theme_as_it_is() {
    let (mut app, folder) = preview();
    assert!(app.choose_theme("sakura"));
    ctrl_shift_t(&mut app);
    assert_eq!(app.theme.id, "sakura");
    let kept = stored(&folder);
    assert_eq!(kept["theme"], "sakura");
}

/// A package on trial ends as Revert ends it, back to the palette theme
/// chosen, which stays kept.
#[test]
fn ctrl_shift_t_ends_a_trial_and_keeps_the_palette_theme() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    install_small_package(&folder);
    let mut app = start(&folder, true);
    assert!(app.choose_theme("sakura"));
    app.themes
        .try_installed("installed:dev.example.small")
        .expect("on trial");
    app.layout
        .theme_sounds
        .insert("trial".into(), crate::themes::SoundPrefs::default());
    app.show_wanted_theme();
    assert!(app.theme.packaged());
    ctrl_shift_t(&mut app);
    assert_eq!(app.theme.id, "sakura");
    assert!(app.themes.trial().is_none());
    assert!(!app.layout.theme_sounds.contains_key("trial"));
    assert_eq!(stored(&folder)["theme"], "sakura");
}

/// `--theme-dev`'s theme stops, and the palette theme chosen shows again.
#[test]
fn ctrl_shift_t_stops_the_dev_theme_and_keeps_the_palette_theme() {
    let (mut app, folder) = preview();
    assert!(app.choose_theme("sakura"));
    let dev = tempfile::tempdir_in(local()).expect("dev folder");
    std::fs::write(
        dev.path().join(dislarp_core::themes::MANIFEST),
        r##"{ "theme_api": 1, "id": "dev.example.dev", "name": "Dev",
            "version": "1.0.0", "variants": { "dark": { "base": "yap" } } }"##,
    )
    .unwrap();
    app.themes
        .develop(dev.path(), &app.layout)
        .expect("developed");
    app.show_wanted_theme();
    assert!(app.theme.packaged());
    ctrl_shift_t(&mut app);
    assert_eq!(app.theme.id, "sakura");
    assert!(!app.theme.packaged());
    assert!(app.themes.dev_folder().is_none(), "no longer watched");
    assert_eq!(stored(&folder)["theme"], "sakura");
}

/// The creator's preview is a package too: the key lets go of it, and
/// the palette theme chosen shows again.
#[test]
fn ctrl_shift_t_lets_go_of_the_creators_preview() {
    use crate::settings::theme_creator::Event as CreatorEvent;
    use crate::settings::{ThemeEvent, appearance_event as theme};

    let (mut app, folder) = preview();
    assert!(app.choose_theme("sakura"));
    open(&mut app, Section::Themes);
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Open)));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::AccentPreset(
        0xff6b6b,
    ))));
    assert_eq!(app.theme.id, crate::themes::CREATOR_PREVIEW_ID);
    assert!(app.theme.packaged());
    ctrl_shift_t(&mut app);
    assert_eq!(app.theme.id, "sakura");
    assert!(!app.theme.packaged());
    assert!(app.themes.find(crate::themes::CREATOR_PREVIEW_ID).is_none());
    assert!(shows(&app, "Save theme"), "the creator stays open");
    assert_eq!(stored(&folder)["theme"], "sakura");
}

#[test]
fn themes_is_its_own_settings_section_while_appearance_keeps_shortcuts() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Appearance);
    assert!(shows(&app, "Sakura"), "Appearance's shortcuts");
    assert!(!shows(&app, "Marketplace"));
    assert!(!shows(&app, "PERFORMANCE"));
    interact(&mut app, |ui| {
        ui.click("Themes").expect("the Themes section");
    });
    assert!(shows(&app, "Marketplace"), "the page's tabs");
    assert!(shows(&app, "PERFORMANCE"));
    assert!(shows(&app, "No themes yet"), "what to do with none");
}

/// Showing connections on profile cards is off until it's turned on in
/// Appearance's PROFILES, and stays on after a restart.
#[test]
fn showing_connections_on_cards_is_kept() {
    let (mut app, folder) = preview();
    assert!(!app.layout.prefs.card_connections, "off by default");
    open(&mut app, Section::Appearance);
    click_appearance_profile_switch(&mut app, "Show connections on profile cards");
    assert!(app.layout.prefs.card_connections);
    assert_eq!(stored(&folder)["card_connections"], true);
    let again = start(&folder, true);
    assert!(again.layout.prefs.card_connections);
}

fn click_appearance_profile_switch(app: &mut App, label: &str) {
    use iced::mouse::{Event, ScrollDelta};

    interact(app, |ui| {
        ui.point_at(iced::Point::new(500.0, 400.0));
        ui.simulate([iced::Event::Mouse(Event::WheelScrolled {
            delta: ScrollDelta::Pixels { x: 0.0, y: -1200.0 },
        })]);
        ui.click(label).expect("the switch below the theme grid");
    });
}

#[test]
fn an_installed_theme_applies_and_turns_off_from_themes() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let source = folder.path().join("plum-source");
    std::fs::create_dir_all(source.join("sounds")).unwrap();
    std::fs::write(
        source.join("sounds/tick.wav"),
        include_bytes!("../../../../assets/themes/template/sounds/tick.wav"),
    )
    .unwrap();
    std::fs::write(
        source.join(dislarp_core::themes::MANIFEST),
        r##"{
            "theme_api": 1,
            "id": "dev.example.plum",
            "name": "Plum package",
            "version": "1.0.0",
            "authors": ["Ada", "Lin"],
            "description": "A quiet plum theme.",
            "options": [{
                "id": "roomy", "label": "Roomy messages", "kind": "toggle",
                "default": false, "on": { "spacing.message_gap": 12 }
            }],
            "future_sparkle": true,
            "art": {
                "particles": [{ "preset": "sparkles", "on": "theme.applied" }]
            },
            "sounds": {
                "message": "sounds/tick.wav",
                "hover": "sounds/tick.wav"
            },
            "variants": {
                "dark": {
                    "base": "yap",
                    "colours": { "chat": "#2a1a3a" },
                    "layout": {
                        "composer": "top",
                        "messages": "bubbles",
                        "chat_max_width": 720,
                        "chat_avatars": false,
                        "bubbles": { "radius": 18, "padding": [14, 7] },
                        "rail_tiles": {
                            "shape": "ticket", "width": 56, "height": 40,
                            "radius": 6, "gap": 7, "pad": 3,
                            "label": "inside", "label_size": 9,
                            "label_colour": "#f4eaff", "label_ground": "#341e4f",
                            "label_case": "upper", "pill": "unread",
                            "hover": "lift", "hover_amount": 2,
                            "selected": { "offset": [2, 1] },
                            "badge": { "ground": "#ff7eb6", "ink": "#341e4f", "radius": 5 }
                        },
                        "channel_rows": {
                            "height": 41, "gap": 5, "size": 14, "case": "upper", "inset": 10,
                            "reserve": 12,
                            "separator": { "colour": "#5a476e", "width": 1, "inset": [4, 6] },
                            "ink": { "selected": "#ffffff" },
                            "icon": { "size": 18, "gap": 6 },
                            "selected": { "underline": { "colour": "#ff7eb6", "width": 2, "offset": 3 } },
                            "meta": { "voice": "voice · {n}", "size": 10,
                                "badge": { "ground": "#ff7eb6", "ink": "#341e4f", "radius": 5 } }
                        },
                        "member_rows": {
                            "height": 52, "gap": 4, "size": 15, "case": "lower", "reserve": 15,
                            "separator": { "colour": "#5a476e", "width": 1, "inset": [5, 7] },
                            "avatar": { "size": 36, "gap": 9 },
                            "margin": [6, 7], "inset": [10, 11], "activity": "hidden",
                            "status": "text", "sub": "none",
                            "meta": { "online": "here", "playing": "playing {activity}", "size": 10 },
                            "badge": { "text": "P{online}", "ground": "#ff7eb6", "ink": "#341e4f" }
                        }
                    }
                },
                "light": { "base": "sakura" }
            }
        }"##,
    )
    .unwrap();
    let fetched = dislarp_core::themes::install::Fetched::local(&source).unwrap();
    dislarp_core::themes::install::Themes::open(folder.path())
        .install(&fetched)
        .unwrap();

    let mut app = start(&folder, true);
    open(&mut app, Section::Themes);
    assert!(shows(&app, "Plum package"));
    assert!(shows(&app, "by Ada, Lin · v1.0.0"));
    assert!(shows(&app, "Dark and light"), "its tag");
    // The package's ignored-field note is retained and shown verbatim.
    let ignored = "\"future_sparkle\" isn't something this Dislarp reads; ignored";
    assert!(
        app.themes.installed[0]
            .notes
            .iter()
            .any(|note| note == ignored)
    );
    // What this Dislarp leaves out shows with the rest of the cost.
    interact(&mut app, |ui| {
        ui.click("Details").expect("Details");
    });
    assert!(shows(&app, "Left out by this Dislarp"));
    assert!(shows(&app, ignored));
    interact(&mut app, |ui| {
        ui.click("Apply").expect("Apply");
    });
    assert_eq!(app.theme.id, "installed:dev.example.plum");
    assert_eq!(app.theme.chat, crate::style::hex(0x2a1a3a));
    let particle_events = std::sync::Arc::clone(
        app.themes
            .particles("installed:dev.example.plum")
            .expect("theme applied particles")
            .1,
    );
    particle_events.lock().unwrap().clear();
    app.timeline.heights = vec![1234.0];
    let _ = app.update(crate::settings::appearance_event(
        crate::settings::ThemeEvent::ThemeOption(
            "installed:dev.example.plum".into(),
            "roomy".into(),
            serde_json::Value::Bool(true),
        ),
    ));
    assert_eq!(app.theme.spacing().message_gap, Some(12.0));
    assert_ne!(
        app.timeline.heights,
        vec![1234.0],
        "a metric-only option remeasures cached timeline rows"
    );
    assert!(
        particle_events.lock().unwrap().is_empty(),
        "an option resolution is not a deliberate theme apply"
    );
    let package_layout = app
        .themes
        .package_layout(&app.theme.id)
        .expect("resolved package layout");
    assert_eq!(
        package_layout.composer,
        Some(dislarp_core::themes::layout::ComposerSide::Top)
    );
    assert_eq!(
        package_layout.messages,
        Some(dislarp_core::themes::layout::MessageStyle::Bubbles)
    );
    assert_eq!(package_layout.chat_max_width, Some(720.0));
    assert_eq!(package_layout.chat_avatars, Some(false));
    assert_eq!(package_layout.bubbles.radius, Some(18.0));
    assert_eq!(package_layout.bubbles.padding, Some((14.0, 7.0)));
    let rail = package_layout.rail_tiles.as_ref().expect("rail tiles");
    assert_eq!(rail.width, 56.0);
    assert_eq!(rail.height, 40.0);
    assert_eq!(rail.label_size, 9.0);
    assert_eq!(rail.selected.offset, (2.0, 1.0));
    assert_eq!(rail.badge.radius, Some(5.0));
    assert_eq!(crate::rail::themed_width(Some(package_layout)), 74.0);
    let channels = package_layout.channel_rows.as_ref().expect("channel rows");
    assert_eq!(channels.height, Some(41.0));
    assert_eq!(channels.gap, Some(5.0));
    assert_eq!(channels.reserve, 12.0);
    assert_eq!(channels.icon.size, Some(18.0));
    assert_eq!(channels.icon.gap, Some(6.0));
    assert_eq!(channels.selected.underline.expect("underline").offset, 3.0);
    assert_eq!(channels.meta.voice, "voice · {n}");
    let members = package_layout.member_rows.as_ref().expect("member rows");
    assert_eq!(members.height, Some(52.0));
    assert_eq!(members.gap, Some(4.0));
    assert_eq!(members.reserve, 15.0);
    assert_eq!(members.avatar.size, Some(36.0));
    assert_eq!(members.meta.online.as_deref(), Some("here"));
    assert_eq!(
        members.badge.as_ref().expect("member badge").text,
        "P{online}"
    );
    assert!(!members.activity);
    assert_eq!(stored(&folder)["theme"], "installed:dev.example.plum");
    assert!(shows(&app, "Plum package"), "the applied theme's group");
    assert!(shows(&app, "Notification sounds"));
    let interface = "Interface sounds — clicks, hovers, menus, send";
    assert!(shows(&app, interface));
    // The volume shows once the sounds it sets are on.
    assert!(!shows(&app, "Interface sound volume"));
    interact(&mut app, |ui| {
        ui.click("Notification sounds")
            .expect("notification sounds");
        ui.click(interface).expect("interface sounds");
        ui.click("Transitions between channels")
            .expect("theme transitions");
    });
    assert!(shows(&app, "Interface sound volume"));
    let id = "installed:dev.example.plum";
    let _ = app.update(crate::settings::appearance_event(
        crate::settings::ThemeEvent::ThemeInterfaceVolume(id.into(), 73),
    ));
    assert!(
        app.theme.has_hover_cue(),
        "the theme shown takes the cue armed"
    );
    assert!(!app.layout.theme_sounds[id].on);
    assert!(app.layout.theme_sounds[id].interface);
    assert_eq!(app.layout.theme_sounds[id].volume, 73);
    assert!(app.layout.theme_transitions);
    let kept = stored(&folder);
    assert_eq!(kept["theme_sounds"][id]["on"], false);
    assert_eq!(kept["theme_sounds"][id]["interface"], true);
    assert_eq!(kept["theme_sounds"][id]["volume"], 73);
    assert_eq!(kept["theme_transitions"], true);

    // Returning every sound choice to its theme default removes this
    // package's map entry instead of keeping redundant settings.
    for event in [
        crate::settings::ThemeEvent::ThemeNotificationSounds(id.into(), true),
        crate::settings::ThemeEvent::ThemeInterfaceSounds(id.into(), false),
        crate::settings::ThemeEvent::ThemeInterfaceVolume(id.into(), 50),
    ] {
        let _ = app.update(crate::settings::appearance_event(event));
    }
    assert!(!app.layout.theme_sounds.contains_key(id));
    assert!(!app.theme.has_hover_cue());
    assert!(
        stored(&folder)["theme_sounds"]
            .as_object()
            .unwrap()
            .is_empty()
    );

    interact(&mut app, |ui| {
        ui.click("Turn off theme").expect("Turn off theme");
    });
    assert_eq!(app.theme.id, "catppuccin-macchiato");
    assert!(stored(&folder)["theme"].is_null());
    assert_eq!(
        start(&folder, true).theme.id,
        "catppuccin-macchiato",
        "the default returns after a restart too"
    );

    assert!(
        shows(&app, "Back to Plum package"),
        "Turn off names the theme Back will restore"
    );
    interact(&mut app, |ui| {
        ui.click("Back to Plum package").expect("Back to theme");
    });
    assert_eq!(app.theme.id, "installed:dev.example.plum");
    let layout = stored(&folder);
    assert_eq!(layout["theme"], "installed:dev.example.plum");
    assert!(layout["previous_theme"].is_null());
}

#[test]
fn a_refused_installed_theme_stays_visible_with_the_precise_reason() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let source = folder.path().join("changed-source");
    std::fs::create_dir(&source).unwrap();
    std::fs::write(
        source.join(dislarp_core::themes::MANIFEST),
        r##"{
            "theme_api": 1,
            "id": "dev.example.changed",
            "name": "Changed",
            "version": "1.0.0",
            "variants": { "dark": { "base": "yap" } }
        }"##,
    )
    .unwrap();
    let fetched = dislarp_core::themes::install::Fetched::local(&source).unwrap();
    let themes = dislarp_core::themes::install::Themes::open(folder.path());
    themes.install(&fetched).unwrap();
    let installed = themes.installed();
    let stored_manifest = installed[0].folder.join(dislarp_core::themes::MANIFEST);
    std::fs::write(stored_manifest, "{}").unwrap();

    let mut app = start(&folder, true);
    open(&mut app, Section::Themes);
    assert!(app.themes.installed.is_empty());
    assert_eq!(app.themes.refused.len(), 1);
    assert!(shows(&app, "THEMES THAT COULDN'T BE OPENED"));
    assert!(shows(&app, "dev.example.changed"));
    assert!(shows(&app, "its theme.json changed since it was installed"));
}

#[test]
fn a_custom_theme_is_made_edited_and_deleted_in_themes() {
    use crate::settings::appearance_event as theme;
    let (mut app, folder) = preview();
    open(&mut app, Section::Appearance);
    interact(&mut app, |ui| {
        ui.click("New theme").expect("New theme");
    });
    assert_eq!(
        app.win.settings.get().map(|settings| settings.section()),
        Some(Section::Themes),
        "Appearance's shortcut opens the Themes creator"
    );
    assert!(shows(&app, "START FROM") && shows(&app, "EVERY COLOUR"));
    // A colour typed shows at once; one that isn't a colour says so.
    let chat = dislarp_core::theme::Theme::NAMES
        .iter()
        .position(|name| *name == "chat")
        .expect("chat");
    let _ = app.update(theme(crate::settings::ThemeEvent::Colour(
        chat,
        "#102030".into(),
    )));
    assert_eq!(app.theme.chat, crate::style::hex(0x102030));
    let _ = app.update(theme(crate::settings::ThemeEvent::Colour(
        chat,
        "#1020".into(),
    )));
    assert!(shows(&app, "Not a colour"));
    assert_eq!(
        app.theme.chat,
        crate::style::hex(0x102030),
        "the last good one"
    );
    let _ = app.update(theme(crate::settings::ThemeEvent::Colour(
        chat,
        "#203040".into(),
    )));
    let _ = app.update(theme(crate::settings::ThemeEvent::Name("Harbour".into())));
    interact(&mut app, |ui| {
        ui.click("Save theme").expect("Save theme");
    });
    assert_eq!(app.theme.id, "custom:1", "chosen once saved");
    let layout = stored(&folder);
    assert_eq!(layout["theme"], "custom:1");
    assert_eq!(layout["custom_themes"][0]["name"], "Harbour");
    assert_eq!(layout["custom_themes"][0]["colours"]["chat"], "#203040");
    assert!(shows(&app, "Harbour"), "among the tiles");
    // Edited, then cancelled: the theme from before comes back.
    let _ = app.update(theme(crate::settings::ThemeEvent::Edit("custom:1".into())));
    assert!(shows(&app, "EVERY COLOUR") && shows(&app, "Save"));
    let _ = app.update(theme(crate::settings::ThemeEvent::Colour(
        chat,
        "#ffffff".into(),
    )));
    assert_eq!(app.theme.chat, crate::style::hex(0xffffff));
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("Cancel");
    });
    assert_eq!(app.theme.chat, crate::style::hex(0x203040));
    // Deleted, asked once more: the chosen theme goes, and Macchiato shows.
    let _ = app.update(theme(crate::settings::ThemeEvent::Edit("custom:1".into())));
    interact(&mut app, |ui| {
        ui.click("Delete theme").expect("Delete theme");
    });
    assert!(shows(&app, "Delete it for good"));
    interact(&mut app, |ui| {
        ui.click("Delete it for good").expect("Delete it for good");
    });
    assert_eq!(app.theme.id, "catppuccin-macchiato");
    assert_eq!(stored(&folder)["custom_themes"], serde_json::json!([]));
}

#[test]
fn a_new_themes_pill_and_header_follow_its_text_and_chat_until_set() {
    use crate::settings::{ThemeEvent, appearance_event as theme};
    use dislarp_core::theme::{Parts, Theme};
    let (mut app, folder) = preview();
    open(&mut app, Section::Appearance);
    interact(&mut app, |ui| {
        ui.click("New theme").expect("New theme");
    });
    let at = |name: &str| Theme::NAMES.iter().position(|known| *known == name);
    let (chat, text) = (at("chat").expect("chat"), at("text").expect("text"));
    let part = |token: &str| Parts::TOKENS.iter().position(|known| *known == token);
    let header = Theme::NAMES.len() + part("header").expect("header");
    assert!(
        shows(&app, "pill") && shows(&app, "header"),
        "rows of their own"
    );
    // Not set, they follow: the pill is the new text, and the header has
    // no ground of its own over the new chat.
    let _ = app.update(theme(ThemeEvent::Colour(chat, "#102030".into())));
    let _ = app.update(theme(ThemeEvent::Colour(text, "#f0e0d0".into())));
    assert_eq!(app.theme.pill(), crate::style::hex(0xf0e0d0));
    assert_eq!(app.theme.header_ground(), None);
    // Set, the header keeps its own through another chat; the pill still
    // follows the text.
    let _ = app.update(theme(ThemeEvent::Colour(header, "#0a141d".into())));
    let _ = app.update(theme(ThemeEvent::Colour(chat, "#000000".into())));
    let _ = app.update(theme(ThemeEvent::Colour(text, "#d7e7f2".into())));
    assert_eq!(
        app.theme.header_ground(),
        Some(crate::style::hex(0x0a141d).into())
    );
    assert_eq!(app.theme.pill(), crate::style::hex(0xd7e7f2));
    interact(&mut app, |ui| {
        ui.click("Save theme").expect("Save theme");
    });
    let colours = &stored(&folder)["custom_themes"][0]["colours"];
    assert_eq!(colours["header"], "#0a141d");
    assert!(colours.get("pill").is_none(), "the pill still follows");
    assert_eq!(
        app.theme.header_ground(),
        Some(crate::style::hex(0x0a141d).into()),
        "as saved"
    );
}

#[test]
fn the_guided_creator_previews_undoes_exports_and_keeps_its_recipe() {
    use crate::settings::theme_creator::{Event as CreatorEvent, PictureArrival, Step};
    use crate::settings::{ThemeEvent, appearance_event as theme};
    use dislarp_core::themes::creator::{Density, Messages};

    let (mut app, folder) = preview();
    open(&mut app, Section::Themes);
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Open)));
    assert!(shows(&app, "Save theme"));
    assert!(shows(&app, "START FROM A THEME"));
    let generation = app
        .win
        .settings
        .get()
        .and_then(|settings| settings.creator.as_ref())
        .map(|creator| creator.generation())
        .expect("creator generation");

    let opened_accent = app.theme.accent;
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::AccentPreset(
        0xff6b6b,
    ))));
    assert_ne!(
        app.theme.accent, opened_accent,
        "the window previews colours"
    );
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Undo)));
    assert_eq!(app.theme.accent, opened_accent, "Undo restores the preview");
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::AccentPreset(
        0xff6b6b,
    ))));

    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Step(Step::Shape))));
    assert!(shows(&app, "MESSAGES") && shows(&app, "CORNERS"));
    for event in [
        CreatorEvent::Messages(Messages::Cards),
        CreatorEvent::Corners(80),
        CreatorEvent::Density(Density::Roomy),
        CreatorEvent::Outline(2),
        CreatorEvent::Glass(true),
    ] {
        let _ = app.update(theme(ThemeEvent::Creator(event)));
    }

    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Step(Step::Fonts))));
    assert!(shows(&app, "FONT") && shows(&app, "Headings"));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Body(
        "tech".into(),
    ))));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Headings(Some(
        "slab".into(),
    )))));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::FontReady(
        generation,
        true,
        Ok(
            include_bytes!("../../../../assets/fonts/display-names/DisplayName-Medieval.otf")
                .to_vec(),
        ),
    ))));
    let imported_font = app
        .win
        .settings
        .get()
        .and_then(|settings| settings.creator.as_ref())
        .and_then(|creator| creator.spec.fonts.first())
        .map(|font| font.file.clone())
        .expect("the imported font");

    let picture = PictureArrival::prepare(include_bytes!(
        "../../../../assets/themes/template/preview.png"
    ))
    .expect("the example picture");
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::PictureReady(
        generation,
        Ok(picture),
    ))));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Blur(62))));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Dim(47))));
    assert_eq!(app.theme.id, crate::themes::CREATOR_PREVIEW_ID);
    let stock = crate::themes::theme("stock", &dislarp_core::theme::YAP);
    assert_ne!(
        app.theme.surface_radius("button", 6.0),
        stock.surface_radius("button", 6.0),
        "shape tokens preview before Save"
    );
    assert_ne!(
        app.theme.header_font(crate::fonts::BOLD).family,
        crate::fonts::BOLD.family,
        "the imported heading font previews before Save"
    );
    assert!(
        app.themes
            .glass(
                crate::themes::CREATOR_PREVIEW_ID,
                dislarp_core::themes::package::art::ArtSurface::Sidebar,
            )
            .is_some(),
        "picture glass previews before Save"
    );

    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Step(
        Step::Advanced,
    ))));
    assert!(shows(&app, "EVERY COLOUR"));
    let chat = dislarp_core::theme::Theme::NAMES
        .iter()
        .position(|name| *name == "chat")
        .expect("chat");
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::AdvancedColour(
        chat,
        "#102030".into(),
    ))));
    assert_eq!(app.theme.chat, crate::style::hex(0x102030));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Name(
        "Guided Plum".into(),
    ))));

    let exported = tempfile::tempdir_in(local()).expect("export folder");
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::ExportTo(
        generation,
        Some(exported.path().to_owned()),
    ))));
    let exported = exported.path().join("guided-plum");
    assert!(exported.join("theme.json").is_file());
    assert!(exported.join("LICENSE").is_file());
    assert!(exported.join("fonts/DisplayName-Mainframe.ttf").is_file());
    assert!(exported.join(&imported_font).is_file());
    assert!(exported.join("art/picture.jpg").is_file());

    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Save)));
    assert_eq!(app.theme.id, "custom:1", "the saved theme is chosen");
    assert_ne!(
        app.theme.surface_radius("button", 6.0),
        stock.surface_radius("button", 6.0),
        "the saved creator shape applies without a restart"
    );
    assert!(
        app.themes
            .glass(
                "custom:1",
                dislarp_core::themes::package::art::ArtSurface::Sidebar,
            )
            .is_some(),
        "the saved creator glass applies without a restart"
    );
    let layout = stored(&folder);
    let custom = &layout["custom_themes"][0];
    assert_eq!(custom["name"], "Guided Plum");
    assert_eq!(custom["folder"], "themes/creator/1");
    assert_eq!(custom["creator"]["messages"], "cards");
    assert_eq!(custom["creator"]["corners"], 80);
    assert_eq!(custom["creator"]["density"], "roomy");
    assert_eq!(custom["creator"]["outline"], 2);
    assert_eq!(custom["creator"]["glass"], true);
    assert_eq!(custom["creator"]["body"], "tech");
    assert_eq!(custom["creator"]["headings"], imported_font);
    assert_eq!(custom["creator"]["background"], "picture");
    assert_eq!(custom["creator"]["blur"], 62);
    assert_eq!(custom["creator"]["dim"], 47);
    assert_eq!(custom["colours"]["chat"], "#102030");
    assert!(folder.path().join("themes/creator/1/theme.json").is_file());
    assert!(folder.path().join("themes/creator/1/LICENSE").is_file());

    let mut restarted = start(&folder, true);
    assert_eq!(restarted.theme.id, "custom:1");
    assert_ne!(
        restarted.theme.surface_radius("button", 6.0),
        stock.surface_radius("button", 6.0),
        "the creator shape resolves after restart"
    );
    assert!(
        restarted
            .themes
            .glass(
                "custom:1",
                dislarp_core::themes::package::art::ArtSurface::Sidebar,
            )
            .is_some(),
        "the creator picture/glass assets resolve after restart"
    );
    assert_eq!(
        restarted.themes.custom[0].creator.as_ref().unwrap().corners,
        80
    );
    assert_eq!(
        restarted.themes.custom[0].folder.as_deref(),
        Some("themes/creator/1")
    );

    open(&mut restarted, Section::Themes);
    let _ = restarted.update(theme(ThemeEvent::Edit("custom:1".into())));
    assert!(
        restarted
            .win
            .settings
            .get()
            .is_some_and(|settings| settings.creator.is_some() && settings.editor.is_none()),
        "a creator theme reopens in the guided creator"
    );
    let _ = restarted.update(theme(ThemeEvent::Creator(CreatorEvent::Corners(20))));
    let _ = restarted.update(theme(ThemeEvent::Creator(CreatorEvent::Name(
        "Guided Plum edited".into(),
    ))));
    let _ = restarted.update(theme(ThemeEvent::Creator(CreatorEvent::Save)));
    assert_eq!(
        restarted.themes.custom.len(),
        1,
        "Edit updates, not duplicates"
    );
    assert_eq!(restarted.themes.custom[0].id, "custom:1");
    assert_eq!(restarted.themes.custom[0].name, "Guided Plum edited");
    assert_eq!(
        restarted.themes.custom[0].creator.as_ref().unwrap().corners,
        20
    );
    assert!(
        folder
            .path()
            .join("themes/creator/1/art/picture.jpg")
            .is_file()
    );

    let _ = restarted.update(theme(ThemeEvent::Edit("custom:1".into())));
    let _ = restarted.update(theme(ThemeEvent::Creator(CreatorEvent::Delete)));
    let _ = restarted.update(theme(ThemeEvent::Creator(CreatorEvent::Delete)));
    assert!(restarted.themes.custom.is_empty());
    assert_eq!(restarted.theme.id, "catppuccin-macchiato");
    assert!(stored(&folder)["previous_theme"].is_null());
    assert!(
        !folder.path().join("themes/creator/1").exists(),
        "Delete removes only the creator-owned package folder"
    );
}

#[test]
fn creator_assets_follow_undo_start_over_and_async_generations() {
    use crate::settings::theme_creator::{Event as CreatorEvent, PictureArrival, Step, Suggested};
    use crate::settings::{ThemeEvent, appearance_event as theme};

    let (mut app, folder) = preview();
    open(&mut app, Section::Themes);
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Open)));
    let generation = app
        .win
        .settings
        .get()
        .and_then(|settings| settings.creator.as_ref())
        .map(|creator| creator.generation())
        .unwrap();
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Cancel)));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Open)));
    let current = app
        .win
        .settings
        .get()
        .and_then(|settings| settings.creator.as_ref())
        .map(|creator| creator.generation())
        .unwrap();
    assert_ne!(generation, current);
    let suggested = Suggested::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/themes/template/preview.png"),
    )
    .expect("suggested picture thumbnail");
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Suggestions(
        current,
        vec![suggested],
    ))));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Step(Step::Start))));
    assert!(shows(&app, "OR FROM A PICTURE"));

    let old_picture = PictureArrival::prepare(include_bytes!(
        "../../../../assets/themes/template/preview.png"
    ))
    .unwrap();
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::PictureReady(
        generation,
        Ok(old_picture),
    ))));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::FontReady(
        generation,
        false,
        Ok(
            include_bytes!("../../../../assets/fonts/display-names/DisplayName-Medieval.otf")
                .to_vec(),
        ),
    ))));
    let creator = app.win.settings.get().unwrap().creator.as_ref().unwrap();
    assert!(creator.spec.picture.is_none() && creator.spec.fonts.is_empty());
    assert!(
        !folder
            .path()
            .join("themes/creator/draft/art/picture.jpg")
            .exists()
    );

    let picture = PictureArrival::prepare(include_bytes!(
        "../../../../assets/themes/template/preview.png"
    ))
    .unwrap();
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::PictureReady(
        current,
        Ok(picture),
    ))));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::FontReady(
        current,
        false,
        Ok(
            include_bytes!("../../../../assets/fonts/display-names/DisplayName-Medieval.otf")
                .to_vec(),
        ),
    ))));
    let font = app
        .win
        .settings
        .get()
        .unwrap()
        .creator
        .as_ref()
        .unwrap()
        .spec
        .fonts[0]
        .file
        .clone();
    assert!(
        folder
            .path()
            .join("themes/creator/draft/art/picture.jpg")
            .is_file()
    );
    assert!(
        folder
            .path()
            .join("themes/creator/draft")
            .join(&font)
            .is_file()
    );

    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Start(0))));
    assert!(
        !folder
            .path()
            .join("themes/creator/draft/art/picture.jpg")
            .exists()
    );
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Undo)));
    let restored = app.win.settings.get().unwrap().creator.as_ref().unwrap();
    assert!(restored.spec.picture.is_some());
    assert_eq!(restored.spec.body, font);
    assert!(
        folder
            .path()
            .join("themes/creator/draft/art/picture.jpg")
            .is_file()
    );
    assert!(
        folder
            .path()
            .join("themes/creator/draft")
            .join(&font)
            .is_file()
    );

    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::StartOver)));
    let reset = app.win.settings.get().unwrap().creator.as_ref().unwrap();
    assert!(reset.spec.picture.is_none() && reset.spec.fonts.is_empty());
    assert!(
        !folder
            .path()
            .join("themes/creator/draft/art/picture.jpg")
            .exists()
    );
    assert!(
        !folder
            .path()
            .join("themes/creator/draft")
            .join(font)
            .exists()
    );
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Corners(90))));
    let preview = app.theme.clone();
    assert_eq!(preview.id, crate::themes::CREATOR_PREVIEW_ID);
    let stock = crate::themes::theme("stock", &dislarp_core::theme::YAP);
    assert_ne!(preview.surface_radius("button", 6.0), stock.radius(6.0));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Cancel)));
    assert!(
        app.themes.find(crate::themes::CREATOR_PREVIEW_ID).is_none(),
        "cancel removes the draft package"
    );
    assert_eq!(
        app.theme.surface_radius("button", 6.0),
        stock.radius(6.0),
        "the window lets go of the preview's metrics"
    );
    assert!(!app.theme.packaged());
}

#[test]
fn creator_delete_refuses_a_folder_outside_its_owned_tree() {
    use crate::settings::theme_creator::Event as CreatorEvent;
    use crate::settings::{ThemeEvent, appearance_event as theme};
    use dislarp_core::theme::Custom;

    let folder = tempfile::tempdir_in(local()).unwrap();
    std::fs::create_dir_all(folder.path().join("themes/creator")).unwrap();
    let external = tempfile::tempdir_in(local()).unwrap();
    std::fs::write(external.path().join("keep"), b"mine").unwrap();
    let custom = Custom {
        id: "custom:1".into(),
        name: "Outside".into(),
        base: "yap",
        theme: dislarp_core::theme::YAP,
        parts: Default::default(),
        creator: Some(dislarp_core::themes::creator::Spec::default()),
        folder: Some(external.path().display().to_string()),
    };
    crate::layout::store(folder.path(), "custom_themes", [&custom]);
    crate::layout::store(folder.path(), "theme", "custom:1");
    crate::layout::flush(folder.path());

    let mut app = start(&folder, true);
    open(&mut app, Section::Themes);
    let _ = app.update(theme(ThemeEvent::Edit("custom:1".into())));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Delete)));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Delete)));
    assert_eq!(
        app.themes.custom.len(),
        1,
        "refused deletion keeps the theme"
    );
    assert!(
        external.path().join("keep").is_file(),
        "external data is untouched"
    );
    assert!(
        app.win
            .settings
            .get()
            .and_then(|settings| settings.creator.as_ref())
            .and_then(|creator| creator.note.as_ref())
            .is_some_and(|(note, bad)| *bad && note.contains("not owned by the theme creator"))
    );
}

#[test]
fn creator_save_migrates_an_external_folder_without_touching_it() {
    use crate::settings::theme_creator::Event as CreatorEvent;
    use crate::settings::{ThemeEvent, appearance_event as theme};
    use dislarp_core::theme::Custom;

    let folder = tempfile::tempdir_in(local()).unwrap();
    let external = tempfile::tempdir_in(local()).unwrap();
    std::fs::write(external.path().join("keep"), b"mine").unwrap();
    let custom = Custom {
        id: "custom:1".into(),
        name: "Outside".into(),
        base: "yap",
        theme: dislarp_core::theme::YAP,
        parts: Default::default(),
        creator: Some(dislarp_core::themes::creator::Spec::default()),
        folder: Some(external.path().display().to_string()),
    };
    crate::layout::store(folder.path(), "custom_themes", [&custom]);
    crate::layout::store(folder.path(), "theme", "custom:1");
    crate::layout::flush(folder.path());

    let mut app = start(&folder, true);
    open(&mut app, Section::Themes);
    let _ = app.update(theme(ThemeEvent::Edit("custom:1".into())));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Name(
        "Migrated".into(),
    ))));
    let _ = app.update(theme(ThemeEvent::Creator(CreatorEvent::Save)));
    assert!(
        external.path().join("keep").is_file(),
        "external data is untouched"
    );
    assert_eq!(app.themes.custom.len(), 1);
    assert_eq!(
        app.themes.custom[0].folder.as_deref(),
        Some("themes/creator/1")
    );
    assert!(folder.path().join("themes/creator/1/theme.json").is_file());
}

#[test]
fn a_custom_theme_is_exported_from_the_editor_and_imported_by_another_install() {
    use crate::settings::{ThemeEvent, appearance_event as theme};
    use dislarp_core::theme::Theme;
    let files = tempfile::tempdir_in(super::local()).expect("test folder");
    let (mut app, _folder) = preview();
    open(&mut app, Section::Appearance);
    let file = |app: &App| app.win.settings.get().expect("Settings").theme_file();
    let note = |app: &App| app.win.settings.get().expect("Settings").theme_note.clone();

    // Nothing to export outside the editor, or while a field holds no colour.
    assert!(file(&app).is_none());
    let _ = app.update(theme(ThemeEvent::Choose("tokyo-night".into())));
    app.finish_headless_theme_capture();
    interact(&mut app, |ui| {
        ui.click("New theme").expect("New theme");
    });
    let _ = app.update(theme(ThemeEvent::Name("Night / Shift".into())));
    let chat = Theme::NAMES
        .iter()
        .position(|name| *name == "chat")
        .expect("chat");
    let _ = app.update(theme(ThemeEvent::Colour(chat, "#102030".into())));
    let _ = app.update(theme(ThemeEvent::Dark(false)));
    let made = app
        .win
        .settings
        .get()
        .and_then(|settings| settings.editor.as_ref())
        .map(|editor| editor.theme)
        .expect("the editor");
    let _ = app.update(theme(ThemeEvent::Colour(chat, "#10".into())));
    assert!(file(&app).is_none());
    let _ = app.update(theme(ThemeEvent::Colour(chat, "#102030".into())));

    // The unsaved edit exports as it stands, and Copy says it copied it.
    let _ = app.update(theme(ThemeEvent::Copy));
    assert!(shows(&app, "Copied the theme to the clipboard."));
    let (file_name, text) = file(&app).expect("a theme to export");
    assert_eq!(file_name, "Night - Shift.dislarp-theme.json");
    let path = files.path().join(&file_name);
    std::fs::write(&path, &text).expect("the file");
    let _ = app.update(theme(ThemeEvent::Exported(file_name.clone(), Ok(()))));
    assert!(shows(&app, "Exported to Night - Shift.dislarp-theme.json."));
    assert_eq!(note(&app).map(|(_, wrong)| wrong), Some(false));
    let _ = app.update(theme(ThemeEvent::Exported(
        file_name,
        Err("disk full".into()),
    )));
    assert!(shows(&app, "Couldn't save the theme file: disk full"));
    assert_eq!(note(&app).map(|(_, wrong)| wrong), Some(true));
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("Cancel");
    });
    assert_eq!(note(&app), None, "gone with the editor");

    // Another install loads it as a theme of its own, chosen, and keeps it.
    let (mut other, other_folder) = preview();
    open(&mut other, Section::Appearance);
    let _ = other.update(theme(ThemeEvent::Imported(path.clone())));
    other.finish_headless_theme_capture();
    assert_eq!(other.theme.id, "custom:1");
    assert_eq!(other.theme.chat, crate::style::hex(0x102030));
    assert!(!other.theme.dark);
    assert_eq!(other.themes.custom.len(), 1);
    assert_eq!(other.themes.custom[0].name, "Night / Shift");
    assert_eq!(other.themes.custom[0].base, "tokyo-night");
    assert_eq!(other.themes.custom[0].theme, made);
    assert!(shows(&other, "Night / Shift"), "among the tiles");
    assert!(shows(&other, "Imported Night / Shift."));
    assert_eq!(note(&other).map(|(_, wrong)| wrong), Some(false));
    let layout = stored(&other_folder);
    assert_eq!(layout["theme"], "custom:1");
    assert_eq!(layout["custom_themes"][0]["base"], "tokyo-night");
    assert_eq!(layout["custom_themes"][0]["colours"]["chat"], "#102030");

    // Importing it again adds another with its own id.
    let _ = other.update(theme(ThemeEvent::Imported(path.clone())));
    other.finish_headless_theme_capture();
    assert_eq!(other.theme.id, "custom:2");
    assert_eq!(other.themes.custom.len(), 2);

    // Pasting the same text, as Copy put it on the clipboard, adds one too;
    // a clipboard without text or with other text changes nothing but the
    // note.
    let pasted = std::fs::read_to_string(&path).expect("the file");
    let _ = other.update(theme(ThemeEvent::Pasted(Some(pasted))));
    other.finish_headless_theme_capture();
    assert_eq!(other.theme.id, "custom:3");
    assert_eq!(other.themes.custom[2].theme, made);
    let _ = other.update(theme(ThemeEvent::Pasted(None)));
    assert!(shows(&other, "The clipboard holds no text."));
    let _ = other.update(theme(ThemeEvent::Pasted(Some("hello".into()))));
    assert!(shows(&other, "That is not a Dislarp theme."));
    assert_eq!(other.themes.custom.len(), 3);

    // A file that isn't a theme, or can't be read, changes nothing but the
    // note.
    let junk = files.path().join("junk.json");
    std::fs::write(&junk, "{}").expect("the file");
    let _ = other.update(theme(ThemeEvent::Imported(junk)));
    assert!(shows(&other, "That is not a Dislarp theme."));
    assert_eq!(note(&other).map(|(_, wrong)| wrong), Some(true));
    let missing = files.path().join("missing.json");
    let _ = other.update(theme(ThemeEvent::Imported(missing)));
    assert!(note(&other).is_some_and(|(note, wrong)| wrong && note.starts_with("Couldn't read")));
    assert_eq!(other.theme.id, "custom:3");
    assert_eq!(other.themes.custom.len(), 3);

    // The editor owns the window's colours while it is open.
    interact(&mut other, |ui| {
        ui.click("New theme").expect("New theme");
    });
    let _ = other.update(theme(ThemeEvent::Imported(path)));
    assert!(shows(
        &other,
        "Save or cancel the theme being edited first."
    ));
    let _ = other.update(theme(ThemeEvent::Pasted(Some(text))));
    assert_eq!(other.themes.custom.len(), 3);
    interact(&mut other, |ui| {
        ui.click("Cancel").expect("Cancel");
    });
    assert_eq!(note(&other), None);
}

#[test]
fn the_theme_editors_colour_picker_opens_picks_and_dismisses() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Appearance);
    interact(&mut app, |ui| {
        ui.click("New theme").expect("New theme");
    });
    let chat = dislarp_core::theme::Theme::NAMES
        .iter()
        .position(|name| *name == "chat")
        .expect("chat");
    let picker = |app: &App| {
        app.win
            .settings
            .get()
            .and_then(|settings| settings.editor.as_ref())
            .and_then(|editor| editor.picker)
    };
    let swatch_at = |ui: &mut iced_test::Simulator<'_, Message>, name: &str| {
        let label = ui
            .find(name)
            .expect(name)
            .visible_bounds()
            .expect("in view");
        Point::new(label.x - 10.0 - 14.0, label.center_y())
    };
    let click_at = |ui: &mut iced_test::Simulator<'_, Message>, point: Point| {
        ui.point_at(point);
        ui.simulate([
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);
    };

    // Clicking a colour's swatch opens its ColourPad card under it.
    assert_eq!(picker(&app), None);
    interact(&mut app, |ui| {
        let swatch = swatch_at(ui, "chat");
        click_at(ui, swatch);
    });
    assert_eq!(picker(&app), Some(chat));

    // Clicking on the ColourPad's hue strip and square updates the hex
    // field and live preview immediately.
    let before = app.theme.chat;
    interact(&mut app, |ui| {
        let code = ui
            .find(Id::new(THEME_COLOUR_CODE))
            .expect("the picker's code field")
            .bounds();
        // One third across the hue strip (10 px tall, 14 px above the code field).
        click_at(ui, Point::new(code.x + code.width / 3.0, code.y - 19.0));
        // Upper-right of the saturation/brightness square (150 px tall, 34 px above code).
        click_at(ui, Point::new(code.x + code.width - 2.0, code.y - 180.0));
    });
    assert_ne!(app.theme.chat, before, "live preview updated from pad");
    let pad_hex = app
        .win
        .settings
        .get()
        .and_then(|settings| settings.editor.as_ref())
        .expect("editor")
        .fields[chat]
        .1
        .clone();
    assert!(shows(&app, &pad_hex), "hex field updated from pad");

    // Exact HSV picks update hex + preview, and hue stays while on black/grey.
    let _ = app.update(appearance_event(ThemeEvent::Hsv([240.0, 1.0, 0.5])));
    assert_eq!(app.theme.chat, crate::style::hex(0x000080));
    assert!(shows(&app, "#000080"));
    let _ = app.update(appearance_event(ThemeEvent::Hsv([120.0, 0.0, 0.0])));
    assert_eq!(app.theme.chat, crate::style::hex(0x000000));
    let hsv_hue = app
        .win
        .settings
        .get()
        .and_then(|settings| settings.editor.as_ref())
        .expect("editor")
        .hsv[0];
    assert_eq!(hsv_hue, 120.0, "hue kept while on black");
    let _ = app.update(appearance_event(ThemeEvent::Hsv([120.0, 1.0, 1.0])));
    assert_eq!(app.theme.chat, crate::style::hex(0x00ff00));

    // Typing a hex code into the picker's field updates the preview and pad.
    interact(&mut app, |ui| {
        ui.click(Id::new(THEME_COLOUR_CODE))
            .expect("the picker's code field");
        ui.tap_key(Key::Named(key::Named::End));
        for _ in 0..7 {
            ui.tap_key(Key::Named(key::Named::Backspace));
        }
        ui.typewrite("#123456");
    });
    assert_eq!(app.theme.chat, crate::style::hex(0x123456));
    assert!(shows(&app, "#123456"));

    // Clicking outside the popover dismisses the picker without closing Settings.
    interact(&mut app, |ui| {
        click_at(ui, Point::new(10.0, 10.0));
    });
    assert_eq!(picker(&app), None);
    assert!(app.win.settings.is_open());
    assert_eq!(app.theme.chat, crate::style::hex(0x123456));

    // Reopening and pressing Escape closes the picker first, then Settings.
    interact(&mut app, |ui| {
        let swatch = swatch_at(ui, "chat");
        click_at(ui, swatch);
    });
    assert_eq!(picker(&app), Some(chat));
    let _ = app.update(Message::Key(
        Key::Named(key::Named::Escape),
        Default::default(),
    ));
    assert_eq!(picker(&app), None);
    assert!(app.win.settings.is_open(), "Settings stays open");
    let _ = app.update(Message::Key(
        Key::Named(key::Named::Escape),
        Default::default(),
    ));
    assert!(!app.win.settings.is_open());
}

#[test]
fn the_theme_colour_picker_preserves_alpha_on_translucent_tokens() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Appearance);
    interact(&mut app, |ui| {
        ui.click("New theme").expect("New theme");
    });
    let accent_soft = dislarp_core::theme::Theme::NAMES
        .iter()
        .position(|name| *name == "accent_soft")
        .expect("accent_soft");
    let _ = app.update(appearance_event(ThemeEvent::Picker(Some(accent_soft))));
    let _ = app.update(appearance_event(ThemeEvent::Hsv([120.0, 1.0, 1.0])));
    let hex = &app
        .win
        .settings
        .get()
        .and_then(|settings| settings.editor.as_ref())
        .expect("editor")
        .fields[accent_soft]
        .1;
    assert_eq!(hex, "#00ff0026", "alpha kept on translucent token");
    assert_eq!(
        app.theme.accent_soft,
        iced::Color::from_rgba8(0, 255, 0, f32::from(0x26u8) / 255.0)
    );
    // Shorthand #rgb and #rrggbbaa work too, and picking preserves the typed alpha.
    let _ = app.update(appearance_event(ThemeEvent::Colour(
        accent_soft,
        "#345".into(),
    )));
    assert_eq!(app.theme.accent_soft, crate::style::hex(0x334455));
    let _ = app.update(appearance_event(ThemeEvent::Colour(
        accent_soft,
        "#11223380".into(),
    )));
    let _ = app.update(appearance_event(ThemeEvent::Hsv([0.0, 1.0, 1.0])));
    let hex = &app
        .win
        .settings
        .get()
        .and_then(|settings| settings.editor.as_ref())
        .expect("editor")
        .fields[accent_soft]
        .1;
    assert_eq!(hex, "#ff000080");
    // Switching the Start From template closes any open picker.
    let _ = app.update(appearance_event(ThemeEvent::Start(0)));
    assert_eq!(
        app.win
            .settings
            .get()
            .and_then(|settings| settings.editor.as_ref())
            .and_then(|editor| editor.picker),
        None
    );
}

#[test]
fn preferences_are_kept_across_a_restart() {
    let (mut app, folder) = preview();
    // The newest message sent at a time of its own, as Discord's are.
    change(&mut app, |state| {
        let mut messages = (*state.messages).clone();
        let last = messages.last_mut().expect("a message");
        let mut message = (**last).clone();
        message.timestamp = 1_790_000_000;
        *last = std::sync::Arc::new(message);
        state.messages = std::sync::Arc::new(messages);
    });
    open(&mut app, Section::Messages);
    interact(&mut app, |ui| {
        ui.click("12-hour").expect("the clock");
    });
    interact(&mut app, |ui| {
        ui.click("Show seconds").expect("the switch");
    });
    interact(&mut app, |ui| {
        ui.click("Collapse long messages").expect("the switch");
    });
    open(&mut app, Section::Accessibility);
    let _ = app.update(crate::settings::pref_message(
        crate::settings::Pref::TextPx(18),
    ));
    let _ = app.update(crate::settings::pref_message(
        crate::settings::Pref::KeepTextPx,
    ));
    assert!(app.layout.prefs.twelve_hour_clock && app.layout.prefs.clock_seconds);
    // The timeline's times follow at once: 9:41:05 PM, say.
    let time = &app.timeline.looks.last().expect("a message").time;
    assert!(
        time.matches(':').count() == 2 && (time.ends_with("AM") || time.ends_with("PM")),
        "{time}"
    );
    open(&mut app, Section::Notifications);
    // Only Windows offers it, as Discord's client does.
    if cfg!(windows) {
        interact(&mut app, |ui| {
            ui.click("Flash the taskbar").expect("the switch");
        });
    } else {
        assert!(!shows(&app, "Flash the taskbar"));
        let _ = app.update(crate::settings::pref_message(
            crate::settings::Pref::FlashTaskbar(false),
        ));
    }
    open(&mut app, Section::Advanced);
    interact(&mut app, |ui| {
        ui.click("Developer Mode").expect("the switch");
    });
    let again = start(&folder, true);
    let prefs = &again.layout.prefs;
    assert!(prefs.twelve_hour_clock && prefs.clock_seconds);
    assert!(again.layout.collapse_long && again.layout.developer_mode);
    assert_eq!(prefs.text_px(), 18);
    assert_eq!(prefs.flash_taskbar, Some(false));
    // `layout.json` keeps them under the keys older versions wrote.
    let layout = stored(&folder);
    assert_eq!(layout["twelve_hour_clock"], true);
    assert_eq!(layout["flash_taskbar"], false);
}

/// Appearance's Show activity cards says what the member list's eye left:
/// one click after the eye hid them shows them again.
#[test]
fn show_activity_cards_follows_the_member_lists_eye() {
    let (mut app, folder) = preview();
    let _ = app.update(Message::Members(crate::members::Event::HideActivity));
    assert!(app.client.state().activity_cards_hidden, "the eye hid them");
    open(&mut app, Section::Appearance);
    click_appearance_profile_switch(&mut app, "Show activity cards");
    assert!(!app.client.state().activity_cards_hidden, "shown again");
    assert_eq!(stored(&folder)["activity_cards_hidden"], false);
}

#[test]
fn a_device_chosen_in_voice_settings_is_the_one_used() {
    let (mut app, _folder) = preview();
    change(&mut app, |state| {
        let device = |id: &str, name: &str| voice::Device {
            id: id.into(),
            name: name.into(),
        };
        state.voice.microphones = vec![device("mic-a", "Desk"), device("mic-b", "Headset")];
        state.voice.microphone = Some("mic-a".into());
    });
    open(&mut app, Section::Voice);
    assert!(shows(&app, "Desk"), "the one chosen");
    assert!(!shows(&app, "Headset"), "the rest only in the list");
    interact(&mut app, |ui| {
        ui.click("Desk").expect("the dropdown");
    });
    interact(&mut app, |ui| {
        ui.click("Headset").expect("its option");
    });
    assert_eq!(
        app.client.state().voice.microphone.as_deref(),
        Some("mic-b")
    );
    assert!(
        app.win.settings.get().is_some_and(|s| s.open.is_none()),
        "closed"
    );
}

#[test]
fn the_soundboard_volume_moves_with_its_drag() {
    let (mut app, _folder) = preview();
    change(&mut app, |state| state.discord_linked = true);
    open(&mut app, Section::Voice);
    assert!(shows(&app, "Soundboard volume"));
    assert!(!shows(&app, "37%"));
    let voice = |event| crate::app::settings(Event::Voice(event));
    let _ = app.update(voice(VoiceEvent::SoundboardVolume(37, false)));
    assert!(shows(&app, "37%"), "the slider follows the drag");
    // Let go, what the drag left is sent, not what the slider was built
    // with, and the slider shows the core's volume again.
    let _ = app.update(voice(VoiceEvent::SoundboardVolume(80, true)));
    assert!(
        app.win
            .settings
            .get()
            .is_some_and(|settings| settings.voice.soundboard.is_none())
    );
    assert!(!shows(&app, "37%"));
}

#[test]
fn a_recorded_push_to_talk_key_is_named_and_kept() {
    use crate::settings::keybinds::recorded;
    use iced::keyboard::key::{Code, Physical};
    let v = recorded(
        &Key::Character("v".into()),
        Physical::Code(Code::KeyV),
        Location::Standard,
    )
    .expect("a key");
    assert_eq!(v.name, "V");
    if cfg!(target_os = "linux") {
        assert_eq!(v.scancode, 47, "evdev's, as winit gives it");
        assert_eq!(v.trigger.as_deref(), Some("v"));
    }
    let ctrl = recorded(
        &Key::Named(key::Named::Control),
        Physical::Code(Code::ControlRight),
        Location::Right,
    )
    .expect("a key");
    assert_eq!(ctrl.name, "Right Ctrl");
    if cfg!(target_os = "linux") {
        assert_eq!(ctrl.trigger.as_deref(), Some("Control_R"));
    }

    let (mut app, folder) = preview();
    open(&mut app, Section::Voice);
    interact(&mut app, |ui| {
        ui.click("Push to talk").expect("the input mode");
    });
    interact(&mut app, |ui| {
        ui.click("Record keybind").expect("the button");
    });
    assert!(app.recording_keybind());
    assert!(shows(&app, "Press a key..."));
    // The keys pressed together are the keybind once they're all up, and
    // show as they're pressed.
    let heard = |key: &dislarp_core::keybinds::Key, pressed| {
        crate::app::settings(Event::Heard(crate::settings::keybinds::Heard::Key {
            key: key.clone(),
            pressed,
            escape: false,
        }))
    };
    let _ = app.update(heard(&ctrl, true));
    let _ = app.update(heard(&v, true));
    assert!(shows(&app, "Right Ctrl + V") || shows(&app, "Ctrl + V"));
    let _ = app.update(heard(&v, false));
    assert!(app.recording_keybind(), "a key is still down");
    let _ = app.update(heard(&ctrl, false));
    assert!(!app.recording_keybind());
    assert!(shows(&app, "Edit keybind"));
    let layout = stored(&folder);
    assert_eq!(layout["input_mode"], "push_to_talk");
    assert_eq!(layout["push_to_talk_key"]["name"], "V");
    assert_eq!(layout["push_to_talk_key"]["with"][0]["name"], "Right Ctrl");
    // Escape, pressed first, stops without changing it.
    interact(&mut app, |ui| {
        ui.click("Edit keybind").expect("the button");
    });
    let escape = dislarp_core::keybinds::Key {
        scancode: 1,
        name: "Escape".into(),
        trigger: None,
    };
    let _ = app.update(crate::app::settings(Event::Heard(
        crate::settings::keybinds::Heard::Key {
            key: escape,
            pressed: true,
            escape: true,
        },
    )));
    assert!(!app.recording_keybind());
    assert_eq!(stored(&folder)["push_to_talk_key"]["name"], "V");
    // Where the key works, as its watcher tells from its own thread,
    // shows without anything else happening; a word from a watcher gone
    // since doesn't.
    let told = app.keybinds.count;
    let status = |reach| {
        crate::keybinds::Told::Status(dislarp_core::keybinds::Status {
            reach,
            given: Default::default(),
        })
    };
    let everywhere = "Hold the key in any app to talk.";
    let _ = app.update(Message::Keybinds(
        told,
        status(dislarp_core::keybinds::Reach::Everywhere),
    ));
    assert!(shows(&app, everywhere));
    let focused = dislarp_core::keybinds::Reach::Focused("Your desktop has no global keys");
    let _ = app.update(Message::Keybinds(told - 1, status(focused.clone())));
    assert!(shows(&app, everywhere));
    // Kept while Settings are closed, for when they open.
    let _ = app.close_settings();
    let _ = app.update(Message::Keybinds(told, status(focused)));
    open(&mut app, Section::Voice);
    assert!(shows(
        &app,
        "Your desktop has no global keys, so push to talk works only while Dislarp's window is in front."
    ));
    let again = start(&folder, true);
    assert_eq!(
        again
            .layout
            .voice
            .push_to_talk_key
            .as_ref()
            .map(dislarp_core::keybinds::Shortcut::name),
        Some("Ctrl + V".to_owned())
    );
}

#[test]
fn keybinds_are_added_chosen_recorded_and_removed() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Keybinds);
    assert!(shows(&app, "Add a Keybind"));
    interact(&mut app, |ui| {
        ui.click("Add a Keybind").expect("the button");
    });
    assert!(shows(&app, "No Keybind Set"));
    assert!(shows(
        &app,
        "This action doesn't do anything! Please choose one from the drop down."
    ));
    let keybind = |event| crate::app::settings(Event::Keybind(event));
    use crate::settings::keybinds::{Event as KeybindEvent, Heard, Target};
    let _ = app.update(keybind(KeybindEvent::Action(0, 4)));
    assert!(shows(&app, "Toggle Deafen"));
    let _ = app.update(crate::app::settings(Event::Record(Target::Row(0), true)));
    assert!(app.recording_keybind());
    let d = dislarp_core::keybinds::Key {
        scancode: 32,
        name: "D".into(),
        trigger: Some("d".into()),
    };
    for pressed in [true, false] {
        let _ = app.update(crate::app::settings(Event::Heard(Heard::Key {
            key: d.clone(),
            pressed,
            escape: false,
        })));
    }
    assert!(!app.recording_keybind());
    let layout = stored(&folder);
    assert_eq!(layout["keybinds"][0]["action"], "toggle_deafen");
    assert_eq!(layout["keybinds"][0]["keys"]["name"], "D");
    assert_eq!(layout["keybinds"][0]["id"], 1);
    // The watcher watches it: a toggle from it deafens.
    assert!(
        app.keybinds
            .watched
            .iter()
            .any(|watched| watched.id == "keybind-1")
    );
    let _ = app.update(keybind(KeybindEvent::Enabled(0, false)));
    assert!(app.keybinds.watched.is_empty());
    assert_eq!(stored(&folder)["keybinds"][0]["enabled"], false);
    assert!(
        app.layout.keybinds[0].keys.is_some(),
        "disabling preserves the keys"
    );
    let _ = app.update(keybind(KeybindEvent::Enabled(0, true)));
    assert_eq!(app.keybinds.watched.len(), 1);
    // As the account card's button: out of a call, the next one starts
    // deafened.
    let deafened =
        |app: &crate::app::App| (app.client.state().voice.deafened, app.layout.deafen_on_join);
    let before = deafened(&app);
    let _ = app.update(Message::Keybinds(
        app.keybinds.count,
        crate::keybinds::Told::Toggled(dislarp_core::keybinds::Action::ToggleDeafen),
    ));
    assert_ne!(deafened(&app), before);
    let _ = app.update(keybind(KeybindEvent::Remove(0)));
    assert!(!shows(&app, "Toggle Deafen"));
    assert_eq!(stored(&folder)["keybinds"], serde_json::json!([]));
    assert!(app.keybinds.watched.is_empty());
}

#[test]
fn closing_settings_lets_go_of_an_edited_theme() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Themes);
    let _ = app.update(crate::settings::appearance_event(
        crate::settings::ThemeEvent::New,
    ));
    let _ = app.update(crate::settings::appearance_event(
        crate::settings::ThemeEvent::Dark(false),
    ));
    assert!(!app.theme.dark, "shown while edited");
    let _ = app.update(crate::app::settings(Event::Close));
    assert!(!app.win.settings.is_open());
    assert_eq!(
        app.theme.id, "catppuccin-macchiato",
        "the theme from before"
    );
}

#[test]
fn a_new_setting_is_tagged_until_its_page_is_left() {
    use crate::settings::{Event as Settings, Section};
    // A layout from before the tags: everything tagged since is new.
    let folder = tempfile::tempdir_in(super::local()).expect("test folder");
    std::fs::write(folder.path().join("layout.json"), b"{}").expect("layout");
    let mut app = start(&folder, true);
    // Use the same full-page fixture as the other Settings view checks. With
    // Themes restored to the Slint build, the deliberately short
    // preview viewport otherwise clips About's row before this checks its tag.
    open(&mut app, Section::Account);
    assert!(shows(&app, "NEW"), "About's row says so");
    let _ = app.update(crate::app::settings(Settings::Open(Section::About)));
    assert!(shows(&app, "Check for updates") && shows(&app, "NEW"));
    // Leaving About sees them, and the layout keeps it.
    let _ = app.update(crate::app::settings(Settings::Open(Section::Account)));
    assert!(!shows(&app, "NEW"));
    let layout: serde_json::Value = serde_json::from_slice(&{
        crate::layout::flush(folder.path());
        std::fs::read(folder.path().join("layout.json")).expect("the layout")
    })
    .expect("JSON");
    let seen: Vec<&str> = layout["seen_new"]
        .as_array()
        .expect("seen")
        .iter()
        .filter_map(|key| key.as_str())
        .collect();
    assert_eq!(seen, ["check-updates", "update-nightlies"]);
    // A fresh install has met them all.
    let (mut fresh, _folder) = preview();
    let _ = fresh.update(crate::app::settings(Settings::Open(Section::About)));
    assert!(!shows(&fresh, "NEW"));
}

#[test]
fn install_updates_automatically_is_kept_from_about() {
    use crate::settings::Section;
    let folder = tempfile::tempdir_in(super::local()).expect("test folder");
    std::fs::write(
        folder.path().join("layout.json"),
        br#"{"check_for_updates": true}"#,
    )
    .expect("layout");
    let mut app = start(&folder, true);
    open(&mut app, Section::About);
    assert!(!app.layout.prefs.install_updates_automatically);
    assert!(shows(&app, "Install updates automatically"));
    assert!(shows(
        &app,
        "Downloads and installs new versions when Dislarp starts. Your login and settings stay."
    ));
    interact(&mut app, |ui| {
        ui.click("Install updates automatically")
            .expect("the switch");
    });
    assert!(app.layout.prefs.install_updates_automatically);
    assert_eq!(stored(&folder)["install_updates_automatically"], true);
}

/// Every key the core tags has its tag in Settings' pages.
#[test]
fn every_tagged_setting_has_its_tag() {
    let pages = [
        include_str!("../settings/pages/mod.rs"),
        include_str!("../settings/pages/about.rs"),
        include_str!("../settings/pages/account.rs"),
        include_str!("../settings/pages/advanced.rs"),
        include_str!("../settings/pages/discord.rs"),
        include_str!("../settings/pages/games.rs"),
        include_str!("../settings/pages/messages.rs"),
        include_str!("../settings/pages/notifications.rs"),
        include_str!("../settings/pages/sounds.rs"),
    ]
    .concat();
    for tag in &dislarp_core::new_tags::NEW {
        assert!(
            pages.contains(&format!("self.fresh(\"{}\")", tag.key)),
            "{}",
            tag.key
        );
    }
}

#[test]
fn a_theme_switch_lays_the_timelines_text_out_in_the_new_inks() {
    use dislarp_core::chat::{ChatMessage, Notice, NoticeKind};
    let (mut app, _folder) = preview();
    super::change(&mut app, |state| {
        state.messages = std::sync::Arc::new(vec![std::sync::Arc::new(ChatMessage {
            item: "n0".into(),
            author: "Ann".into(),
            time: "12:01".into(),
            notice: Some(Notice {
                kind: NoticeKind::Pinned(Some("m1".into())),
                text: String::new(),
            }),
            ..Default::default()
        })]);
    });
    let ink = |app: &crate::app::App| {
        app.timeline.looks[0].body.parts[0]
            .runs
            .iter()
            .find(|run| run.text.contains("Ann"))
            .and_then(|run| run.color)
    };
    assert_eq!(ink(&app), Some(crate::theme::rgb(app.theme.text)));
    assert!(app.choose_theme("catppuccin-latte"), "a light theme");
    let _ = app.sync();
    assert_eq!(
        ink(&app),
        Some(crate::theme::rgb(app.theme.text)),
        "the author's name in the light theme's ink"
    );
}

#[test]
fn the_theme_command_switches_the_colours_and_keeps_the_choice() {
    let (mut app, folder) = preview();
    assert_eq!(
        app.theme.id, "catppuccin-macchiato",
        "the default is Catppuccin Macchiato"
    );
    let _ = app.update(Message::Control("theme sakura".into()));
    assert_eq!(app.theme.id, "sakura");
    assert!(!app.theme.dark);
    assert_eq!(app.theme().palette().background, app.theme.chat);
    let layout: serde_json::Value = serde_json::from_slice(&{
        crate::layout::flush(folder.path());
        std::fs::read(folder.path().join("layout.json")).expect("the layout")
    })
    .expect("JSON");
    assert_eq!(layout["theme"], "sakura");
    // A theme Dislarp doesn't have changes nothing.
    let _ = app.update(Message::Control("theme gone".into()));
    assert_eq!(app.theme.id, "sakura");
    // The next start shows the one chosen.
    assert_eq!(start(&folder, true).theme.id, "sakura");
}

/// Accessibility shows Discord's sections, the text size at the one older
/// versions chose, and the animations Messages had; the text size follows
/// the slider's marks, and the rows take it.
#[test]
fn accessibility_keeps_the_text_size_and_the_animations() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    std::fs::write(
        folder.path().join("layout.json"),
        br#"{"text_size":2,"animate":"never"}"#,
    )
    .expect("an older layout");
    let mut app = start(&folder, true);
    let _ = app.sync();
    open(&mut app, Section::Accessibility);
    for words in [
        "TEXT READABILITY",
        "Text size in chat",
        "18px",
        "REDUCED MOTION",
        "Enable Reduced Motion",
        "Sync with computer setting",
        "PLAY GIFS, EMOJI AND STICKERS",
    ] {
        assert!(shows(&app, words), "{words}");
    }
    open(&mut app, Section::Messages);
    assert!(!shows(&app, "PLAY GIFS, EMOJI AND STICKERS"), "moved");
    open(&mut app, Section::Accessibility);
    interact(&mut app, |ui| {
        ui.click("Always").expect("the animations");
    });
    assert_eq!(app.layout.prefs.animate, crate::layout::Animate::Always);
    // A size between two marks goes to the nearest, and is kept as the
    // slider's let go.
    let _ = app.update(crate::settings::pref_message(
        crate::settings::Pref::TextPx(21),
    ));
    assert_eq!(app.layout.prefs.text_px(), 20);
    assert!(
        stored(&folder).get("chat_text_size").is_none(),
        "not while dragged"
    );
    let _ = app.update(crate::settings::pref_message(
        crate::settings::Pref::KeepTextPx,
    ));
    assert_eq!(stored(&folder)["chat_text_size"], 20);
    assert_eq!(crate::message::text_size(app.ctx()), 20.0);
}

#[test]
fn accessibility_keeps_scroll_speed() {
    let (mut app, folder) = preview();
    assert_eq!(app.layout.prefs.scroll_speed(), 100);
    open(&mut app, Section::Accessibility);
    interact(&mut app, |ui| {
        ui.click("300%").expect("the scroll speed preset");
    });
    assert_eq!(app.layout.prefs.scroll_speed(), 300);
    assert_eq!(stored(&folder)["scroll_speed"], 300);
    assert_eq!(start(&folder, true).layout.prefs.scroll_speed(), 300);
}

/// Settings > Appearance > Animations has speed Off/Reduced/Normal/Lively
/// and a Reduce Motion switch. Speed maps to theme performance and stills
/// GIFs when Off; choices persist; the OS can default Reduce Motion on.
#[test]
fn appearance_animations_speed_and_reduce_motion_persist_and_follow_os() {
    use crate::layout::AnimationSpeed;
    use dislarp_core::themes::Performance;
    let (mut app, folder) = preview();
    app.layout.prefs.animate = crate::layout::Animate::Always;
    open(&mut app, Section::Appearance);
    assert!(shows(&app, "ANIMATIONS"));
    interact(&mut app, |ui| {
        ui.click("Lively").expect("the Lively speed");
    });
    assert_eq!(app.layout.animation_speed, AnimationSpeed::Lively);
    assert_eq!(app.layout.theme_performance, Performance::Full);
    assert_eq!(stored(&folder)["animation_speed"], "lively");
    interact(&mut app, |ui| {
        ui.click("Reduced").expect("the Reduced speed");
    });
    assert_eq!(app.layout.animation_speed, AnimationSpeed::Reduced);
    assert_eq!(app.layout.theme_performance, Performance::Light);
    assert!(!app.layout.reduced_motion());
    interact(&mut app, |ui| {
        ui.click("Off").expect("the Off speed");
    });
    assert!(app.layout.reduced_motion(), "Off stills animations");
    assert_eq!(app.layout.animate(), crate::layout::Animate::Never);
    // Turning Reduce Motion back on/off leaves Off.
    interact(&mut app, |ui| {
        ui.click("Enable Reduced Motion")
            .expect("the Reduce Motion switch");
    });
    assert_eq!(app.layout.animation_speed, AnimationSpeed::Normal);
    assert!(!app.layout.reduced_motion());
    assert_eq!(stored(&folder)["animation_speed"], "normal");
    let reopened = start(&folder, true);
    assert_eq!(reopened.layout.animation_speed, AnimationSpeed::Normal);
    assert_eq!(reopened.layout.theme_performance, Performance::Balanced);
    // A fresh layout follows an OS that reports reduced motion, until the
    // person chooses for themselves.
    let fresh = tempfile::tempdir_in(local()).expect("fresh folder");
    let mut os = start(&fresh, true);
    assert!(!os.layout.reduced_motion());
    let _ = os.update(Message::Shell(crate::shell::Event::SystemMotion(Some(
        true,
    ))));
    assert!(os.layout.reduced_motion(), "OS reduced motion defaults on");
    assert_eq!(stored(&fresh)["reduce_motion"], true);
    let _ = os.update(Message::Shell(crate::shell::Event::SystemMotion(Some(
        false,
    ))));
    assert!(os.layout.reduced_motion(), "the person's default stays on");
    open(&mut os, Section::Appearance);
    interact(&mut os, |ui| {
        ui.click("Enable Reduced Motion")
            .expect("the Reduce Motion switch");
    });
    assert!(!os.layout.reduced_motion());
    let _ = os.update(Message::Shell(crate::shell::Event::SystemMotion(Some(
        true,
    ))));
    assert!(!os.layout.reduced_motion(), "an explicit choice is kept");
}

/// Enable Reduced Motion stills GIFs, emoji and stickers as Discord's
/// client does, until they're chosen again; off, they play as chosen.
/// Synced to the desktop, the desktop's wish decides, and unsyncing keeps
/// what it said.
#[test]
fn reduced_motion_stills_animations_and_can_follow_the_desktop() {
    use crate::layout::Animate;
    let (mut app, folder) = preview();
    app.layout.prefs.animate = Animate::Always;
    open(&mut app, Section::Accessibility);
    assert!(!app.layout.reduced_motion(), "off, as today");
    assert!(!app.layout.sync_reduced_motion, "not synced, as today");
    interact(&mut app, |ui| {
        ui.click("Enable Reduced Motion").expect("the switch");
    });
    assert!(app.layout.reduced_motion());
    assert_eq!(app.layout.animate(), Animate::Never, "stilled");
    assert!(shows(
        &app,
        "This setting has been automatically disabled because of your Reduced Motion setting."
    ));
    assert_eq!(stored(&folder)["reduce_motion"], true);
    // Chosen again, they play with reduced motion on.
    interact(&mut app, |ui| {
        ui.click("Always").expect("the animations");
    });
    assert_eq!(app.layout.animate(), Animate::Always);
    interact(&mut app, |ui| {
        ui.click("Enable Reduced Motion").expect("the switch");
    });
    interact(&mut app, |ui| {
        ui.click("Enable Reduced Motion").expect("the switch");
    });
    assert_eq!(app.layout.animate(), Animate::Never, "stilled again");
    interact(&mut app, |ui| {
        ui.click("Enable Reduced Motion").expect("the switch");
    });
    assert_eq!(app.layout.animate(), Animate::Always, "as chosen");

    // Synced, the desktop's wish counts.
    interact(&mut app, |ui| {
        ui.click("Sync with computer setting").expect("the switch");
    });
    assert!(app.layout.sync_reduced_motion);
    let _ = app.update(Message::Shell(crate::shell::Event::SystemMotion(Some(
        true,
    ))));
    assert!(app.layout.reduced_motion());
    assert_eq!(app.layout.animate(), Animate::Never);
    // Unsynced, the choice is what the desktop last said.
    interact(&mut app, |ui| {
        ui.click("Sync with computer setting").expect("the switch");
    });
    assert!(!app.layout.sync_reduced_motion);
    assert!(app.layout.reduced_motion() && app.layout.reduce_motion);
    // Choosing it stops following the desktop.
    interact(&mut app, |ui| {
        ui.click("Sync with computer setting").expect("the switch");
    });
    interact(&mut app, |ui| {
        ui.click("Enable Reduced Motion").expect("the switch");
    });
    assert!(!app.layout.sync_reduced_motion && !app.layout.reduced_motion());
    let layout = stored(&folder);
    assert_eq!(layout["sync_reduced_motion"], false);
    assert_eq!(layout["reduce_motion"], false);
    assert_eq!(layout["animate_stilled"], false);
}

#[test]
fn theme_performance_reduced_motion_and_readable_text_are_kept_in_the_layout() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Themes);
    let _ = app.update(crate::settings::appearance_event(
        crate::settings::ThemeEvent::Performance(2),
    ));
    let _ = app.update(crate::settings::appearance_event(
        crate::settings::ThemeEvent::ReduceMotion(true),
    ));
    let _ = app.update(crate::settings::appearance_event(
        crate::settings::ThemeEvent::ReadableText(true),
    ));
    assert_eq!(
        app.layout.theme_performance,
        dislarp_core::themes::Performance::Light
    );
    assert!(app.layout.reduce_motion);
    assert!(app.layout.readable_text);
    crate::layout::flush(folder.path());
    let layout: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.path().join("layout.json")).unwrap()).unwrap();
    assert_eq!(layout["theme_performance"], "light");
    assert_eq!(layout["reduce_motion"], true);
    assert_eq!(layout["readable_text"], true);
}

#[test]
fn a_custom_theme_in_the_layout_shows_from_the_start() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    std::fs::write(
        folder.path().join("layout.json"),
        r##"{"theme": "custom:1", "custom_themes": [{"id": "custom:1", "name": "Plum",
            "base": "yap", "colours": {"chat": "#2a1a3a", "accent": "#c04080"}}]}"##,
    )
    .expect("the layout");
    let app = start(&folder, true);
    assert_eq!(app.theme.id, "custom:1");
    assert_eq!(app.theme.chat, crate::style::hex(0x2a1a3a));
    assert_eq!(app.theme.accent, crate::style::hex(0xc04080));
    assert_eq!(app.theme.selection.a, 0.35, "worked out from its accent");
}

#[test]
fn a_layout_key_of_the_wrong_kind_loses_only_itself() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    std::fs::write(
        folder.path().join("layout.json"),
        r#"{"theme": "sakura", "collapse_long": "yes", "members_hidden": true}"#,
    )
    .expect("the layout");
    let app = start(&folder, true);
    assert_eq!(app.theme.id, "sakura");
    assert!(app.layout.members_hidden);
    assert!(!app.layout.collapse_long);
}

#[test]
fn edit_profile_from_settings_closes_them_under_the_editor() {
    let (mut app, _folder) = preview();
    change(&mut app, |state| state.discord_user = Some("42".into()));
    open(&mut app, Section::Account);
    let _ = app.update(crate::app::settings(Event::EditProfile));
    assert!(
        app.client.state().profile_editor.is_some(),
        "the editor opens"
    );
    assert!(app.win.settings.get().is_none(), "Settings close under it");
}

/// Appearance's Font lists no file until one is chosen. A file that is no
/// font is left out, with the reason under the buttons, and isn't kept for
/// the next start. (A real font isn't loaded here: the font database is the
/// process's, and the other tests measure their text in DM Sans.)
#[test]
fn a_file_that_is_no_font_is_left_out_of_appearances_font() {
    use crate::settings::{FontEvent, font_message};
    let (mut app, folder) = preview();
    open(&mut app, Section::Appearance);
    assert!(shows(&app, "FONT") && shows(&app, "Choose font files"));
    assert!(!shows(&app, "Reset to default"), "nothing to reset yet");
    let words = folder.path().join("notes.ttf");
    std::fs::write(&words, b"only words, no font tables in here").expect("a file");
    let _ = app.update(font_message(FontEvent::Chosen(vec![
        words.to_str().expect("a path").to_owned(),
    ])));
    assert!(
        shows(
            &app,
            "notes.ttf: Not a font file. Dislarp reads TTF, OTF, TTC and WOFF."
        ),
        "the note names the file and says why"
    );
    assert!(!shows(&app, "Reset to default"), "nothing is loaded");
    assert_eq!(stored(&folder)["ui_font_files"], serde_json::json!([]));
    assert!(app.layout.prefs.ui_font_files.is_empty());
    // Going back to DM Sans with nothing loaded is no change either.
    let _ = app.update(font_message(FontEvent::Reset));
    assert!(!shows(
        &app,
        "notes.ttf: Not a font file. Dislarp reads TTF, OTF, TTC and WOFF."
    ));
}

/// A call going on in Lounge, joined as the preview joins, unmuted
/// unless `muted`: after the join, which turns the microphone on.
fn in_a_call(app: &mut App, muted: bool) {
    for command in [
        voice::Command::Join("lounge".into()),
        voice::Command::Mute(muted),
    ] {
        app.client
            .dispatch(dislarp_core::application::Action::Voice(command));
        let _ = app.sync();
    }
    let voice = &app.client.state().voice;
    assert_eq!(
        (voice.active(), voice.muted, voice.deafened),
        (true, muted, false)
    );
}

fn testing(app: &App) -> bool {
    app.win
        .settings
        .get()
        .is_some_and(|settings| settings.voice.testing && settings.voice.gate.is_some())
}

#[test]
fn the_mic_test_deafens_a_call_while_it_plays_back_as_discords_does() {
    let (mut app, _folder) = preview();
    in_a_call(&mut app, false);
    open(&mut app, Section::Voice);
    assert!(shows(
        &app,
        "You'll be muted and deafened in your call while you test."
    ));
    interact(&mut app, |ui| {
        ui.click("Let's check").expect("the mic test's button");
    });
    assert!(testing(&app), "the meter plays the microphone back");
    let call = |app: &App| {
        let voice = &app.client.state().voice;
        (voice.muted, voice.deafened)
    };
    assert_eq!(call(&app), (true, true), "deafened, and so muted");
    assert!(shows(&app, "Stop testing"));
    interact(&mut app, |ui| {
        ui.click("Stop testing").expect("the button");
    });
    assert!(!testing(&app));
    assert_eq!(call(&app), (false, false), "as it was");
    // Undeafened while it plays, the test ends, as Discord's does.
    let _ = app.update(crate::app::settings(Event::Voice(VoiceEvent::MicTest)));
    assert!(testing(&app));
    app.client
        .dispatch(dislarp_core::application::Action::Voice(
            voice::Command::Deafen(false),
        ));
    let _ = app.sync();
    assert!(!testing(&app));
    assert!(!app.client.state().voice.deafened);
}

#[test]
fn leaving_voice_or_settings_ends_the_mic_test_and_the_call_hears_again() {
    let (mut app, _folder) = preview();
    in_a_call(&mut app, true);
    open(&mut app, Section::Voice);
    let mic_test = crate::app::settings(Event::Voice(VoiceEvent::MicTest));
    let _ = app.update(mic_test.clone());
    assert!(app.client.state().voice.deafened);
    let _ = app.update(crate::app::settings(Event::Open(Section::Advanced)));
    let voice = &app.client.state().voice;
    assert_eq!(
        (voice.muted, voice.deafened),
        (true, false),
        "muted as before"
    );
    open(&mut app, Section::Voice);
    assert!(!testing(&app), "it doesn't start again");
    let _ = app.update(mic_test);
    assert!(app.client.state().voice.deafened);
    let _ = app.update(crate::app::settings(Event::Close));
    assert!(!app.client.state().voice.deafened, "closing ends it too");
}

#[test]
fn the_mic_test_without_a_call_deafens_nothing() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Voice);
    assert!(!shows(
        &app,
        "You'll be muted and deafened in your call while you test."
    ));
    let call = |app: &App| {
        let voice = &app.client.state().voice;
        (voice.muted, voice.deafened)
    };
    let before = call(&app);
    let _ = app.update(crate::app::settings(Event::Voice(VoiceEvent::MicTest)));
    assert!(testing(&app));
    assert_eq!(call(&app), before);
}

#[test]
fn the_detected_games_menu_lists_each_game_and_choosing_one_never_shows_it() {
    use crate::menus::MenuAct;
    use dislarp_core::dislarp_discord::game_detection::custom_games::set_detected;
    let (mut app, _folder) = preview();
    // Nothing found: one row, which can't be chosen.
    set_detected(Vec::new());
    let _ = crate::settings::open_detected_games_menu(&mut app, iced::Point::ORIGIN);
    let menu = app.win.menu.take().expect("a menu opened");
    assert_eq!(menu.rows.len(), 1);
    assert!(menu.rows[0].disabled, "there is nothing to choose");
    // Two found: a row for each, by the name that shows after Playing.
    set_detected(vec!["Roblox".into(), "Zelda".into()]);
    let _ = crate::settings::open_detected_games_menu(&mut app, iced::Point::ORIGIN);
    let menu = app.win.menu.take().expect("a menu opened");
    let rows: Vec<_> = menu
        .rows
        .iter()
        .map(|row| (row.label.to_string(), row.key.clone()))
        .collect();
    assert_eq!(
        rows,
        [
            ("Roblox".to_owned(), "Roblox".to_owned()),
            ("Zelda".to_owned(), "Zelda".to_owned())
        ]
    );
    assert!(
        menu.rows
            .iter()
            .all(|row| row.act == MenuAct::BlockGame && !row.disabled)
    );
    set_detected(Vec::new());
    // Choosing one lists it as never shown, once.
    crate::settings::block_game(&mut app, "Roblox");
    crate::settings::block_game(&mut app, "roblox");
    assert_eq!(app.layout.prefs.blocked_games.len(), 1);
    assert_eq!(app.layout.prefs.blocked_games[0].name, "Roblox");
    assert!(app.layout.prefs.blocked_games[0].on, "chosen, it is hidden");
    dislarp_core::discord::set_blocked_games(&[]);
}

#[test]
fn themes_page_shows_empty_state_actions_and_gallery_toggle_with_cost() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Themes);
    assert!(shows(&app, "Browse the Marketplace"));
    assert!(shows(&app, "Add from URL"));
    assert!(shows(&app, "Create"));

    let _ = app.update(crate::app::settings(Event::Marketplace(
        crate::settings::theme_marketplace::Event::ToggleGallery(true),
    )));
    assert!(
        app.win
            .settings
            .get()
            .is_some_and(|s| s.marketplace.gallery),
        "gallery view state toggles cleanly"
    );
    let _ = app.update(crate::app::settings(Event::Marketplace(
        crate::settings::theme_marketplace::Event::ToggleCostDetails("review".into()),
    )));
    assert!(
        app.win
            .settings
            .get()
            .is_some_and(|s| s.marketplace.cost_details.contains("review")),
        "cost details disclosure state toggles cleanly"
    );
}

/// A theme's review shows the whole window in the stock look, not only its
/// card: the applied theme's art and overlays can't draw over it. Closing
/// the review shows the theme again.
#[test]
fn a_theme_review_shows_the_whole_window_in_the_stock_look() {
    use crate::settings::theme_marketplace::{Event as Market, Review};
    let (mut app, _folder) = preview();
    assert!(app.choose_theme("nord"));
    open(&mut app, Section::Themes);
    let fetched = dislarp_core::themes::install::Fetched::new(
        "https://github.com/ada/plum".into(),
        String::new(),
        "main".into(),
        "0123456789abcdef0123456789abcdef01234567".into(),
        dislarp_core::themes::check::Files {
            manifest: r##"{ "theme_api": 1, "id": "com.example.plum", "name": "Plum",
                "version": "1.0.0", "variants": { "dark": { "base": "yap" } } }"##
                .into(),
            ..Default::default()
        },
    )
    .expect("a package");
    app.win
        .settings
        .get_mut()
        .expect("Settings")
        .marketplace
        .review = Some(Review::new(fetched, Vec::new()));
    let _ = app.update(Message::Nothing);
    assert_eq!(app.theme.id, crate::themes::stock_theme().id);
    let _ = app.update(crate::app::settings(Event::Marketplace(
        Market::CancelReview,
    )));
    assert_eq!(app.theme.id, "nord");
}

/// Under the desktop's title bar, Appearance turns Discord's bar off and
/// on again, and the content takes its room.
#[test]
fn discords_bar_under_the_desktops_can_be_turned_off() {
    let (mut app, folder) = preview();
    app.shell.own_title_bar = false;
    app.shell.bar_under_frame = true;
    open(&mut app, Section::Appearance);
    let frame = app.shell.frame;
    assert_eq!(app.window.height, frame.height - crate::window_bar::HEIGHT);
    interact(&mut app, |ui| {
        ui.click("Show Discord's bar under it").expect("the switch");
    });
    assert!(!app.shell.bar_under_frame);
    assert_eq!(
        app.window.height, frame.height,
        "the content takes its room"
    );
    assert_eq!(stored(&folder)["discord_bar"], false);
    interact(&mut app, |ui| {
        ui.click("Show Discord's bar under it").expect("the switch");
    });
    assert!(app.shell.bar_under_frame);
    assert_eq!(app.window.height, frame.height - crate::window_bar::HEIGHT);
}

/// In Dislarp's own title bar, Appearance turns Discord's parts off: a
/// slim bar keeps the window's buttons, and the channel's header takes the
/// Inbox and Help, whose inbox opens under it.
#[test]
fn discords_bar_in_dislarps_own_can_be_turned_off() {
    let (mut app, folder) = preview();
    app.shell.own_title_bar = true;
    open(&mut app, Section::Appearance);
    crate::window_bar::fit_window(&mut app);
    let frame = app.shell.frame;
    assert_eq!(app.window.height, frame.height - crate::window_bar::HEIGHT);
    assert!(!shows(&app, "Show Discord's bar under it"));
    interact(&mut app, |ui| {
        ui.click("Show Discord's bar in it").expect("the switch");
    });
    assert_eq!(stored(&folder)["discord_bar"], false);
    assert_eq!(
        app.window.height,
        frame.height - crate::window_bar::SLIM,
        "the slim bar keeps the window's buttons"
    );
    assert!(!crate::window_bar::discord_parts(&app));
    let _ = app.update(crate::app::settings(crate::settings::Event::Close));
    assert_eq!(crate::window_bar::header_tools(&app), Some(false));
    let _ = app.update(Message::Bar(crate::window_bar::Event::Inbox));
    assert!(
        crate::window_bar::inbox_shown(&app),
        "opened from the header"
    );
    assert_eq!(crate::window_bar::header_tools(&app), Some(true));
}

/// Local folders and pins are saved in the layout on this device only; they
/// never change Discord's server folders, and the page says so.
#[test]
fn local_folder_and_pin_actions_stay_local_and_never_change_discord_folders() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Organization);
    app.shell.frame.height = 4000.0;
    crate::window_bar::fit_window(&mut app);
    assert!(shows(
        &app,
        "Local-only: saved on this device and never sent to Discord."
    ));
    assert!(shows(
        &app,
        "Local folders appear on the server rail as local:<id> and are dragged there without changing Discord's folders. Empty names and names over 64 characters are refused."
    ));
    let discord_before: Vec<_> = app
        .client
        .state()
        .servers
        .iter()
        .map(|server| (server.id.clone(), server.folder.clone()))
        .collect();
    interact(&mut app, |ui| {
        ui.click("Add folder").expect("the add-folder button");
    });
    assert_eq!(app.layout.organization.folders.len(), 1);
    assert_eq!(app.layout.organization.folder_order.len(), 1);
    interact(&mut app, |ui| {
        let at = super::last(ui, "Add");
        ui.point_at(at);
        let _ = ui.simulate(iced_test::simulator::click());
    });
    let folder_id = app.layout.organization.folder_order[0].clone();
    let local = &app.layout.organization.folders[&folder_id];
    assert_eq!(
        local.server_ids.len(),
        1,
        "a preview server is in the local folder"
    );
    interact(&mut app, |ui| {
        let at = super::last(ui, "Pin");
        ui.point_at(at);
        let _ = ui.simulate(iced_test::simulator::click());
    });
    assert_eq!(
        app.layout.organization.dm_pins.len(),
        1,
        "a DM is pinned locally"
    );
    let discord_after: Vec<_> = app
        .client
        .state()
        .servers
        .iter()
        .map(|server| (server.id.clone(), server.folder.clone()))
        .collect();
    assert_eq!(
        discord_before, discord_after,
        "Discord's server folders are untouched"
    );
    let saved = stored(&folder);
    assert_eq!(
        saved["organization"]["folders"]
            .as_object()
            .map(|f| f.len()),
        Some(1),
        "the local folder is in layout.json"
    );
    assert_eq!(
        saved["organization"]["dm_pins"]
            .as_object()
            .map(|p| p.len()),
        Some(1),
        "the local pin is in layout.json"
    );
    assert!(saved.get("guild_folders").is_none());
    let mut reopened = start(&folder, true);
    open(&mut reopened, Section::Organization);
    assert!(
        reopened
            .layout
            .organization
            .folders
            .contains_key(&folder_id),
        "the local folder comes back after a restart"
    );
    assert_eq!(
        reopened.layout.organization.dm_pins.len(),
        1,
        "the local pin comes back after a restart"
    );
}

/// Local folders appear on the rail as local:<id>, follow the folder sort,
/// open to show their servers, and leave servers outside twice never.
#[test]
fn local_folders_show_on_rail_follow_sort_and_menus_offer_local_actions() {
    use crate::menus::LocalAct;
    use crate::settings::organization::Event as Org;
    use dislarp_core::organization::SortMode;
    let (mut app, folder) = preview();
    let server = app
        .client
        .state()
        .servers
        .first()
        .expect("preview server")
        .clone();
    let server_id = server.id.clone();
    open(&mut app, Section::Organization);
    let event = |e| crate::app::settings(Event::Organization(e));
    let _ = app.update(event(Org::CreateFolder));
    let _ = app.update(event(Org::CreateFolder));
    let _ = app.update(event(Org::RenameFolder("folder-1".into(), "Zeta".into())));
    let _ = app.update(event(Org::RenameFolder("folder-2".into(), "Alpha".into())));
    let _ = app.update(event(Org::AddServerToFolder(
        "folder-1".into(),
        server_id.clone(),
    )));
    let _ = app.update(event(Org::SetFolderColor(
        "folder-1".into(),
        Some(0xed4245),
    )));
    let _ = app.update(event(Org::SetFolderSort(SortMode::Name)));
    let open_folders = std::collections::BTreeSet::from(["local:folder-1".to_owned()]);
    let items = crate::rail::rail(app.client.state(), &open_folders, &app.layout.organization);
    let folders: Vec<_> = items
        .iter()
        .filter(|item| item.id.starts_with("local:"))
        .collect();
    assert_eq!(folders.len(), 2);
    assert_eq!(
        folders.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
        ["local:folder-2", "local:folder-1"],
        "Name sort puts Alpha before Zeta"
    );
    let zeta = folders.iter().find(|f| f.id == "local:folder-1").unwrap();
    assert!(
        matches!(zeta.kind, crate::rail::Kind::Folder { tint: 0xed4245, .. }),
        "the local colour tints the folder"
    );
    assert!(
        items
            .iter()
            .any(|item| item.id == server_id
                && matches!(item.kind, crate::rail::Kind::Nested { .. })),
        "the open folder shows its server nested"
    );
    assert_eq!(
        items.iter().filter(|item| item.id == server_id).count(),
        1,
        "the server is shown once, not also at the top"
    );
    // Manual order keeps folder_order.
    let _ = app.update(event(Org::SetFolderSort(SortMode::Manual)));
    let items = crate::rail::rail(app.client.state(), &open_folders, &app.layout.organization);
    let manual: Vec<_> = items
        .iter()
        .filter(|item| item.id.starts_with("local:"))
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(manual, ["local:folder-1", "local:folder-2"]);

    // The local folder menu offers all local folder actions.
    let _ = crate::place_menus::open_place_menu(
        &mut app,
        "local:folder-1",
        Point::new(10.0, 10.0),
        false,
    );
    let labels: Vec<_> = app
        .win
        .menu
        .as_ref()
        .expect("local folder menu")
        .rows
        .iter()
        .map(|row| row.label.to_string())
        .collect();
    assert!(labels.iter().any(|l| l == "Create folder"));
    assert!(labels.iter().any(|l| l == "Rename folder…"));
    assert!(labels.iter().any(|l| l == "Folder color"));
    assert!(labels.iter().any(|l| l == "Delete folder"));
    let _ = crate::place_menus::choose_local(
        &mut app,
        LocalAct::ColorFolder(Some(0x57f287)),
        "local:folder-1",
        "",
    );
    assert_eq!(
        app.layout.organization.folders["folder-1"].color,
        Some(0x57f287)
    );

    // A server's menu offers local folder creation and adding/removing.
    let _ =
        crate::place_menus::open_place_menu(&mut app, &server_id, Point::new(10.0, 10.0), false);
    let rows = &app.win.menu.as_ref().expect("server menu").rows;
    assert!(rows.iter().any(|r| r.label == "Create local folder"));
    assert!(rows.iter().any(|r| r.label == "Add to local folder"));
    assert!(rows.iter().any(|r| r.label == "Remove from local folder"));

    // Local channel pins show at the top under the pinned heading.
    let room = server
        .channels
        .iter()
        .find_map(|id| app.client.state().rooms.iter().find(|r| &r.id == id))
        .cloned()
        .expect("a preview channel");
    let _ = crate::place_menus::choose_local(&mut app, LocalAct::PinChannel, &room.id, "");
    assert!(app.layout.organization.is_channel_pinned(&room.id));
    let room2 = server
        .channels
        .iter()
        .filter(|id| **id != room.id)
        .find_map(|id| app.client.state().rooms.iter().find(|r| &r.id == id))
        .cloned();
    if let Some(room2) = &room2 {
        let _ = crate::place_menus::choose_local(&mut app, LocalAct::PinChannel, &room2.id, "");
    }
    let rows = crate::sidebar::sidebar_in(
        app.client.state(),
        &dislarp_core::application::Navigation::Server(server_id.clone()),
        &[],
        &Default::default(),
        "",
        true,
        &app.layout.organization,
    );
    assert!(
        rows.iter()
            .any(|r| matches!(r, crate::sidebar::SideRow::Pinned))
    );
    let _ = crate::place_menus::open_place_menu(&mut app, &room.id, Point::new(10.0, 10.0), false);
    let labels: Vec<_> = app
        .win
        .menu
        .as_ref()
        .expect("channel menu")
        .rows
        .iter()
        .map(|row| row.label.to_string())
        .collect();
    assert!(labels.iter().any(|l| l == "Unpin channel locally"));
    if room2.is_some() {
        assert!(labels.iter().any(|l| l == "Move pinned channel down"));
    }
    let _ = crate::place_menus::choose_local(&mut app, LocalAct::UnpinChannel, &room.id, "");
    assert!(!app.layout.organization.is_channel_pinned(&room.id));
    let _ = crate::place_menus::choose_local(&mut app, LocalAct::PinChannel, &room.id, "");
    if room2.is_some() {
        let _ =
            crate::place_menus::choose_local(&mut app, LocalAct::MoveChannelPinUp, &room.id, "");
        assert_eq!(app.layout.organization.channel_pins[0], room.id);
    }

    // A DM's menu pins and unpins it locally.
    let dm = app
        .client
        .state()
        .rooms
        .iter()
        .find(|room| room.direct && !room.request)
        .cloned()
        .expect("a preview DM");
    let _ = crate::place_menus::choose_local(&mut app, LocalAct::PinDm, &dm.id, "");
    assert!(app.layout.organization.is_pinned(&dm.id));
    let _ = crate::place_menus::open_place_menu(&mut app, &dm.id, Point::new(10.0, 10.0), false);
    let labels: Vec<_> = app
        .win
        .menu
        .as_ref()
        .expect("DM menu")
        .rows
        .iter()
        .map(|row| row.label.to_string())
        .collect();
    assert!(labels.iter().any(|l| l == "Unpin DM"));

    // Everything came back after a restart.
    let saved = stored(&folder);
    assert_eq!(saved["organization"]["folder_sort"], "Manual");
    assert!(
        saved["organization"]["channel_pins"]
            .as_array()
            .is_some_and(|pins| pins.iter().any(|pin| pin == room.id.as_str())),
        "the channel pin is saved in layout.json"
    );
    let mut reopened = start(&folder, true);
    let org = &reopened.layout.organization;
    assert_eq!(org.folders["folder-1"].color, Some(0x57f287));
    assert_eq!(org.folder_sort, SortMode::Manual);
    assert!(org.is_channel_pinned(&room.id));
    assert!(org.is_pinned(&dm.id));
    open(&mut reopened, Section::Organization);
    let _ = reopened.update(event(Org::SetFolderSort(SortMode::Unread)));
    assert_eq!(reopened.layout.organization.folder_sort, SortMode::Unread);
}

#[test]
fn better_chat_names_formats_the_open_channel_and_its_sidebar_name() {
    let _guard = super::APP_START_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start_unguarded(&folder, true);
    app.plugins.enable("better-chat-names").unwrap();
    crate::plugins::display_plugins_from_registry(&app.plugins);
    app.client
        .dispatch(dislarp_core::application::Action::Navigate(
            dislarp_core::application::Navigation::Server("coop".into()),
        ));
    app.client
        .dispatch(dislarp_core::application::Action::SelectRoom(
            "looking-for-group".into(),
        ));
    let _ = app.sync();
    // Upstream's default overrides render "for" lowercase here.
    let shown = shows(&app, "Looking for Group");
    let raw = shows(&app, "looking-for-group");
    dislarp_core::chat_names::set_enabled(false);
    assert!(shown && !raw, "the channel's formatted name shows");
}

/// Enabling a risky plugin asks first: the warning dialog states the Discord
/// policy risk and the account consequences; Cancel leaves it off; Enable
/// anyway turns it on, remembers the choice, and it comes back after a
/// restart.
#[test]
fn risky_plugin_enable_asks_with_a_warning_dialog() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Plugins);
    toggle_plugin(&mut app, "FakeNitro");
    assert!(!app.plugins.is_enabled("fake-nitro"));
    assert!(shows(&app, "Enable FakeNitro?"));
    assert!(shows(
        &app,
        "This plugin is risky. It may break Discord's Terms of Service. Discord can suspend, disable or ban your account. Use it only if you accept that risk."
    ));
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("the dialog's Cancel");
    });
    assert!(!app.plugins.is_enabled("fake-nitro"));
    assert!(!shows(&app, "Enable FakeNitro?"));
    assert!(!app.plugins.is_risky_acknowledged("fake-nitro"));
    interact(&mut app, |ui| {
        ui.click("Enabled").expect("the FakeNitro enable switch");
    });
    interact(&mut app, |ui| {
        ui.click("Enable anyway")
            .expect("the dialog's Enable anyway");
    });
    assert!(app.plugins.is_enabled("fake-nitro"));
    assert!(app.plugins.is_risky_acknowledged("fake-nitro"));
    assert!(!shows(&app, "Enable FakeNitro?"));
    let mut reopened = start(&folder, true);
    assert!(reopened.plugins.is_enabled("fake-nitro"));
    assert!(
        reopened.plugins.is_risky_acknowledged("fake-nitro"),
        "the acknowledgement is back after a restart"
    );
    // Leave the shared override off for the tests beside this one.
    reopened.plugins.disable("fake-nitro").unwrap();
    dislarp_core::plugins::fake_nitro::set_fake_nitro(false);
    dislarp_core::plugins::fake_nitro::set_fake_profile_themes(false);
    dislarp_core::send_stickers_as_links::set_enabled(false);
}

/// Enabling a privacy plugin (Message Logger) asks for consent and discloses
/// what it keeps; its switches and ignore lists are saved and restored; the
/// clear button empties the log.
#[test]
fn privacy_plugin_enable_asks_for_consent_and_clear_empties_the_log() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Plugins);
    // The Message Logger block is tall; give the test room for its controls.
    app.shell.frame.height = 12000.0;
    crate::window_bar::fit_window(&mut app);
    toggle_plugin(&mut app, "Message Logger");
    assert!(!app.plugins.is_enabled("message-logger"));
    assert!(shows(&app, "Enable Message Logger?"));
    assert!(shows(
        &app,
        "Message Logger keeps deleted messages and earlier edits in memory on this device only. Nothing is sent to Discord or anywhere else. It holds at most 2000 messages until Dislarp closes or you clear the log."
    ));
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("the dialog's Cancel");
    });
    assert!(!app.plugins.is_enabled("message-logger"));
    assert!(!shows(&app, "Enable Message Logger?"));
    interact(&mut app, |ui| {
        ui.click("Enabled")
            .expect("the Message Logger enable switch");
    });
    interact(&mut app, |ui| {
        ui.click("Enable").expect("the dialog's Enable");
    });
    assert!(app.plugins.is_enabled("message-logger"));
    // A fresh enable uses upstream's defaults: Ignore bots is on.
    assert_eq!(
        stored(&folder)["message_logger"]["ignoreBots"],
        true,
        "fresh enable ignores bots by default"
    );
    interact(&mut app, |ui| {
        ui.click("Ignore bots").expect("the Ignore bots switch");
    });
    assert_eq!(stored(&folder)["message_logger"]["ignoreBots"], false);
    // The remaining switches expose every upstream Message Logger setting.
    interact(&mut app, |ui| {
        ui.click("Mark attachments removed by edits")
            .expect("the attachment switch");
    });
    assert_eq!(
        stored(&folder)["message_logger"]["logDeletedAttachments"],
        false
    );
    interact(&mut app, |ui| {
        ui.click("Show earlier wordings inline")
            .expect("the inline edits switch");
    });
    assert_eq!(stored(&folder)["message_logger"]["inlineEdits"], false);
    interact(&mut app, |ui| {
        ui.click("Use a red overlay for deleted messages")
            .expect("the delete-style switch");
    });
    assert_eq!(
        stored(&folder)["message_logger"]["deleteStyle"],
        "overlay",
        "deleted messages use the overlay style"
    );
    // A per-channel clear asks first and does nothing until Confirm.
    interact(&mut app, |ui| {
        ui.click("Clear channel").expect("the clear channel button");
    });
    assert!(shows(
        &app,
        "Type a channel ID first. Right-click a channel → Copy ID."
    ));
    interact(&mut app, |ui| {
        ui.click("Channel ID to clear")
            .expect("the channel clear field");
        ui.typewrite("123");
    });
    interact(&mut app, |ui| {
        ui.click("Clear channel")
            .expect("the clear channel button, again");
    });
    assert!(shows(&app, "This deletes the log entries for channel 123."));
    interact(&mut app, |ui| {
        ui.click("Confirm")
            .expect("the channel clear dialog's Confirm");
    });
    assert!(shows(&app, "Cleared the log for channel 123."));
    interact(&mut app, |ui| {
        ui.click("Ignored people (IDs)")
            .expect("the ignored people field");
        ui.typewrite("12, 34");
    });
    let saved = stored(&folder);
    assert_eq!(
        saved["message_logger"]["ignoreUsers"],
        "12,34",
        "the ignored people list is saved"
    );
    interact(&mut app, |ui| {
        ui.click("Clear kept messages").expect("the clear button");
    });
    assert!(shows(
        &app,
        "Clearing the Message Logger deletes the messages it keeps. This cannot be undone."
    ));
    interact(&mut app, |ui| {
        ui.click("Confirm").expect("the clear dialog's Confirm");
    });
    assert!(shows(&app, "Cleared the Message Logger's kept messages."));
    // Other tests share the process-global logger settings; write the
    // intended final state to disk so the restart check is not affected by
    // a concurrent test resetting the in-memory settings.
    let mut expected = dislarp_core::message_logger::settings();
    expected.on = true;
    expected.delete_style = dislarp_core::message_logger::DeleteStyle::Overlay;
    expected.inline_edits = false;
    expected.log_deleted_attachments = false;
    expected.ignore_people = vec!["12".to_string(), "34".to_string()];
    dislarp_core::message_logger::set(expected.clone());
    crate::layout::store(folder.path(), "message_logger", &expected);
    crate::layout::flush(folder.path());
    let mut reopened = start(&folder, true);
    assert!(reopened.plugins.is_enabled("message-logger"));
    let saved = stored(&folder)["message_logger"].clone();
    assert_eq!(
        saved["ignoreUsers"], "12,34",
        "the ignored people list is restored"
    );
    assert_eq!(
        saved["deleteStyle"], "overlay",
        "the delete style is restored"
    );
    assert_eq!(saved["inlineEdits"], false);
    assert_eq!(saved["logDeletedAttachments"], false);
    // Leave the shared Logger state off for the tests beside this one.
    reopened.plugins.disable("message-logger").unwrap();
    dislarp_core::message_logger::set(dislarp_core::message_logger::Settings::OFF);
    dislarp_core::message_logger::clear();
}

/// The Send Stickers As Links switches are saved and restored after a
/// restart, and the plugin follows its risky acknowledgement.
#[test]
fn send_stickers_switches_survive_a_restart() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Plugins);
    toggle_plugin(&mut app, "Send Stickers As Links");
    interact(&mut app, |ui| {
        ui.click("Enable anyway")
            .expect("the dialog's Enable anyway");
    });
    assert!(app.plugins.is_enabled("send-stickers-as-links"));
    interact(&mut app, |ui| {
        ui.click("Send links directly")
            .expect("the Send links directly switch");
    });
    assert_eq!(
        stored(&folder)["send_stickers_as_links"]["send_directly"],
        true
    );
    let mut reopened = start(&folder, true);
    assert!(reopened.plugins.is_enabled("send-stickers-as-links"));
    assert!(
        reopened
            .layout
            .send_stickers_as_links
            .as_ref()
            .is_some_and(|settings| settings.send_directly),
        "the switch is restored"
    );
    // Leave the shared state off for the tests beside this one.
    reopened.plugins.disable("send-stickers-as-links").unwrap();
    dislarp_core::send_stickers_as_links::set(Default::default());
    dislarp_core::send_stickers_as_links::set_enabled(false);
}

/// Translator is opt-in and consent-gated; its endpoint and key are saved on
/// this device and restored after a restart; missing settings and bad limits
/// show visible errors and never send anything.
#[test]
fn translator_plugin_consent_saved_settings_and_visible_errors() {
    let _guard = crate::plugins::TRANSLATOR_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _start_guard = crate::tests::APP_START_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start_unguarded(&folder, true);
    open(&mut app, Section::Plugins);
    // The Plugins page is now taller than 2400 px; give this test room for
    // the Translator section and its controls.
    app.shell.frame.height = 5200.0;
    crate::window_bar::fit_window(&mut app);
    // Off by default; enabling asks for consent and discloses what is sent.
    toggle_plugin(&mut app, "Translator");
    assert!(!app.plugins.is_enabled("translator"));
    assert!(shows(&app, "Enable Translator?"));
    assert!(shows(
        &app,
        "Translator uses Google's free endpoint by default with no API key or setup required. Text is sent when you press Translate, use Translate in a message's menu, use an outgoing $fr/$de/$es/$jp prefix, turn on Auto/translate-on-send for a channel, or use a $xx search prefix. Incoming Auto is off by default, skips code blocks and URLs, and sends at most 10 messages and 5000 characters per minute. Translations are cached in memory (at most 50) on this device until Dislarp closes or you clear them. Google needs no key; DeepSeek and OpenAI-compatible need your own key, and LibreTranslate needs its endpoint. Settings are saved in layout.json."
    ));
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("the dialog's Cancel");
    });
    assert!(!app.plugins.is_enabled("translator"));
    assert!(!shows(&app, "Enable Translator?"));
    assert!(shows(
        &app,
        "Enable the Translator plugin to translate messages."
    ));
    interact(&mut app, |ui| {
        ui.click("Enabled").expect("the Translator enable switch");
    });
    interact(&mut app, |ui| {
        ui.click("Enable").expect("the dialog's Enable");
    });
    assert!(app.plugins.is_enabled("translator"));
    // The explicit box is empty until someone types; pressing Translate
    // must not send a request.
    interact(&mut app, |ui| {
        ui.click("Translate").expect("the Translate button");
    });
    assert!(shows(&app, "Type some text to translate."));
    // Engine and the core settings are tucked behind the plugin's own
    // advanced disclosure; opening it exposes the keyless Google default.
    interact(&mut app, |ui| {
        ui.click("Advanced settings")
            .expect("the Translator advanced button");
    });
    assert!(shows(&app, "Engine"));
    assert!(shows(&app, "Google"));
    assert!(!shows(&app, "API key (optional override; not required)"));
    assert!(!shows(&app, "API key (required for this engine)"));
    assert_eq!(
        dislarp_core::translator::settings().engine,
        dislarp_core::translator::Engine::Google
    );
    // Changing the target saves it in layout.json; no key is required.
    interact(&mut app, |ui| {
        ui.click("$discord").expect("the target field");
        ui.tap_key(Key::Named(key::Named::End));
        for _ in 0..8 {
            ui.tap_key(Key::Named(key::Named::Backspace));
        }
        ui.typewrite("fr");
    });
    let saved = stored(&folder);
    assert_eq!(saved["translator"]["target_language"], "fr");
    assert_eq!(saved["translator"]["engine"], "googleapi");
    // A timeout outside 1-60 is refused with a visible note and not saved.
    interact(&mut app, |ui| {
        let mut found = None;
        let _ = ui.find(|candidate: iced_test::selector::Candidate<'_>| {
            if let iced_test::selector::Candidate::TextInput {
                state,
                visible_bounds: Some(bounds),
                ..
            } = candidate
                && state.text() == "15"
            {
                found = Some(bounds.center());
            }
            None::<()>
        });
        let at = found.expect("the timeout field");
        ui.point_at(at);
        let _ = ui.simulate(iced_test::simulator::click());
        ui.typewrite("0");
    });
    assert!(shows(&app, "Timeout must be between 1 and 60 seconds."));
    assert_eq!(stored(&folder)["translator"]["timeout_secs"], 15);
    // Clearing the in-memory cache works and says so.
    interact(&mut app, |ui| {
        ui.click("Clear translation cache")
            .expect("the clear-cache button");
    });
    assert!(shows(
        &app,
        "Clearing the translation cache deletes translations held in memory. This cannot be undone."
    ));
    interact(&mut app, |ui| {
        ui.click("Confirm")
            .expect("the cache clear dialog's Confirm");
    });
    assert!(shows(&app, "Cleared the translation cache."));
    assert_eq!(dislarp_core::translator::cache_len(), 0);
    // The plugin and its settings come back after a restart.
    let mut reopened = start_unguarded(&folder, true);
    assert!(reopened.plugins.is_enabled("translator"));
    let restored = reopened
        .layout
        .translator
        .clone()
        .expect("the Translator settings restore");
    assert_eq!(restored.target_language, "fr");
    assert_eq!(restored.engine, dislarp_core::translator::Engine::Google);
    assert_eq!(restored.timeout_secs, 15);
    assert!(restored.api_key.is_empty());
    // Leave the shared state at defaults for the tests beside this one.
    reopened.plugins.disable("translator").unwrap();
    dislarp_core::translator::set(dislarp_core::translator::Settings::default());
    dislarp_core::translator::set_enabled(false);
    dislarp_core::translator::clear_cache();
}

#[test]
fn translator_removing_languages_confirms_first_and_server_entries_fall_back() {
    let _guard = crate::plugins::TRANSLATOR_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (mut app, _folder) = preview();
    open(&mut app, Section::Plugins);
    dislarp_core::translator::set(dislarp_core::translator::Settings {
        channel_languages: [(
            "c1".to_string(),
            dislarp_core::translator::ChannelLanguage {
                source: "auto".into(),
                target: "fr".into(),
                auto: false,
            },
        )]
        .into_iter()
        .collect(),
        guild_languages: [(
            "10".to_string(),
            dislarp_core::translator::ChannelLanguage {
                source: "auto".into(),
                target: "de".into(),
                auto: true,
            },
        )]
        .into_iter()
        .collect(),
        ..dislarp_core::translator::Settings::default()
    });
    let _ = app.update(crate::app::settings(Event::Plugins(
        crate::settings::plugins::Event::RemoveTranslatorChannel("c1".into()),
    )));
    assert_eq!(
        app.win.settings.get().expect("Settings").plugin_confirm,
        Some(crate::settings::PluginConfirm::RemoveTranslatorChannel(
            "c1".into()
        ))
    );
    assert!(
        dislarp_core::translator::settings()
            .channel_languages
            .contains_key("c1"),
        "nothing is deleted before Confirm"
    );
    let _ = app.update(crate::app::settings(Event::Plugins(
        crate::settings::plugins::Event::ConfirmPlugin(
            crate::settings::PluginConfirm::RemoveTranslatorChannel("c1".into()),
        ),
    )));
    assert!(
        !dislarp_core::translator::settings()
            .channel_languages
            .contains_key("c1")
    );
    // A server entry applies to its channels without their own entry.
    assert_eq!(
        dislarp_core::translator::settings_for_channel(
            &dislarp_core::translator::settings(),
            "discord:10:11"
        )
        .target_language,
        "de"
    );
    let _ = app.update(crate::app::settings(Event::Plugins(
        crate::settings::plugins::Event::RemoveTranslatorServer("10".into()),
    )));
    assert_eq!(
        app.win.settings.get().expect("Settings").plugin_confirm,
        Some(crate::settings::PluginConfirm::RemoveTranslatorServer(
            "10".into()
        ))
    );
    assert!(
        dislarp_core::translator::settings()
            .guild_languages
            .contains_key("10")
    );
    let _ = app.update(crate::app::settings(Event::Plugins(
        crate::settings::plugins::Event::ConfirmPlugin(
            crate::settings::PluginConfirm::RemoveTranslatorServer("10".into()),
        ),
    )));
    assert!(
        !dislarp_core::translator::settings()
            .guild_languages
            .contains_key("10")
    );
    dislarp_core::translator::set(dislarp_core::translator::Settings::default());
}

#[test]
fn staff_tag_management_labels_name_their_permissions() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 12000.0;
    crate::window_bar::fit_window(&mut app);
    toggle_plugin(&mut app, "Staff Tag");
    for label in [
        "Management (Roles)",
        "Management (Ban/Kick)",
        "Management (Messages)",
    ] {
        assert!(shows(&app, label), "the {label} switch should show");
    }
    for old in [
        "Management (room)",
        "Management (user)",
        "Management (member)",
    ] {
        assert!(!shows(&app, old), "the old {old} label is gone");
    }
    app.plugins.disable("staff-tag").unwrap();
}

#[test]
fn gif_provider_switcher_consent_saved_settings_and_visible_errors() {
    let _guard = crate::plugins::GIF_PROVIDER_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _start_guard = crate::tests::APP_START_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start_unguarded(&folder, true);
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 5200.0;
    crate::window_bar::fit_window(&mut app);
    // Off by default; enabling asks for consent and discloses what is sent.
    toggle_plugin(&mut app, "GIF Provider Switcher");
    assert!(!app.plugins.is_enabled("gif-provider-switcher"));
    assert!(shows(&app, "Enable GIF Provider Switcher?"));
    assert!(shows(
        &app,
        "GIF Provider Switcher lets the GIF picker use Tenor (default) or Giphy with the plugin's built-in public keys instead of Discord's native Klipy picker. No API key or setup is required. When you pick a provider, the picker sends search words to that provider over HTTPS, and Discord does not get those searches. Your provider choice is saved in layout.json on this device; GIF results stay in memory until the picker closes."
    ));
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("the dialog's Cancel");
    });
    assert!(!app.plugins.is_enabled("gif-provider-switcher"));
    assert!(!shows(&app, "Enable GIF Provider Switcher?"));
    assert!(shows(
        &app,
        "Enable the GIF Provider Switcher plugin to use another GIF provider."
    ));
    interact(&mut app, |ui| {
        ui.click("Enabled")
            .expect("the GIF Provider Switcher enable switch");
    });
    interact(&mut app, |ui| {
        ui.click("Enable").expect("the dialog's Enable");
    });
    assert!(app.plugins.is_enabled("gif-provider-switcher"));
    // Zero setup: Tenor (the original default) works with built-in keys and
    // there is no API-key field or missing-key error.
    assert!(shows(&app, "Current GIF provider: Tenor"));
    assert!(!shows(&app, "GIF provider API key (saved on this device)"));
    interact(&mut app, |ui| {
        ui.click("Use Giphy").expect("the Use Giphy button");
    });
    assert_eq!(stored(&folder)["gif_provider"]["provider"], "giphy");
    interact(&mut app, |ui| {
        ui.click("Use Tenor (default)")
            .expect("the Use Tenor default button");
    });
    assert!(!shows(&app, "Set your Tenor API key first."));
    assert_eq!(stored(&folder)["gif_provider"]["provider"], "tenor");
    interact(&mut app, |ui| {
        ui.click("Use Giphy").expect("the Use Giphy button");
    });
    assert_eq!(stored(&folder)["gif_provider"]["provider"], "giphy");
    assert!(shows(&app, "Current GIF provider: Giphy"));
    interact(&mut app, |ui| {
        ui.click("Use Klipy (Discord)")
            .expect("the Use Klipy button");
    });
    assert_eq!(stored(&folder)["gif_provider"]["provider"], "discord");
    assert!(shows(&app, "Current GIF provider: Klipy (Discord)"));
    // Clearing resets the saved choice and timeout to defaults (Tenor).
    interact(&mut app, |ui| {
        ui.click("Use Giphy").expect("the Use Giphy button");
    });
    interact(&mut app, |ui| {
        ui.click("Clear saved GIF provider")
            .expect("the clear button");
    });
    assert!(shows(
        &app,
        "This resets the GIF provider to Tenor and the timeout to 15 seconds."
    ));
    interact(&mut app, |ui| {
        ui.click("Confirm").expect("the GIF clear dialog's Confirm");
    });
    assert!(shows(
        &app,
        "Cleared the saved GIF provider settings; Tenor returns with its built-in key."
    ));
    let cleared = stored(&folder);
    assert_eq!(cleared["gif_provider"]["provider"], "tenor");
    assert_eq!(cleared["gif_provider"]["api_key"], "");
    assert_eq!(cleared["gif_provider"]["timeout_secs"], 15);
    // Set Giphy, then check the restart restores the provider with no key.
    interact(&mut app, |ui| {
        ui.click("Use Giphy").expect("the Use Giphy button");
    });
    assert!(shows(&app, "Current GIF provider: Giphy"));
    let mut reopened = start_unguarded(&folder, true);
    assert!(reopened.plugins.is_enabled("gif-provider-switcher"));
    let restored = reopened
        .layout
        .gif_provider
        .clone()
        .expect("the GIF Provider Switcher settings restore");
    assert_eq!(
        restored.provider,
        dislarp_core::gif_provider::Provider::Giphy
    );
    assert!(restored.api_key.is_empty());
    assert_eq!(restored.timeout_secs, 15);
    // Leave the shared state at defaults for the tests beside this one.
    reopened.plugins.disable("gif-provider-switcher").unwrap();
    dislarp_core::gif_provider::set(dislarp_core::gif_provider::Settings::default());
    dislarp_core::gif_provider::set_enabled(false);
}

#[test]
fn clear_urls_consent_enables_tracking_stripping_and_toggle_off() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 12000.0;
    crate::window_bar::fit_window(&mut app);
    // Off by default; enabling asks for consent and discloses what it does.
    toggle_plugin(&mut app, "ClearURLs");
    assert!(!app.plugins.is_enabled("clear-urls"));
    assert!(shows(&app, "Enable ClearURLs?"));
    assert!(shows(
        &app,
        "Clear URLs removes tracking parameters from links before you open them. It keeps no history and needs no account. Turning it on enables stripping in the running app immediately."
    ));
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("the dialog's Cancel");
    });
    assert!(!app.plugins.is_enabled("clear-urls"));
    assert!(!crate::plugins::strip_tracking_from_plugins(&app.plugins));
    // Confirm enables it and the running app strips immediately.
    interact(&mut app, |ui| {
        ui.click("Enabled").expect("the ClearURLs enable switch");
    });
    interact(&mut app, |ui| {
        ui.click("Enable").expect("the dialog's Enable");
    });
    assert!(app.plugins.is_enabled("clear-urls"));
    assert!(crate::plugins::strip_tracking_from_plugins(&app.plugins));
    // Toggling it off must dispatch StripTracking(false) instead of
    // early-returning behind the privacy guard.
    interact(&mut app, |ui| {
        ui.click("Enabled").expect("the ClearURLs enable switch");
    });
    assert!(!app.plugins.is_enabled("clear-urls"));
    assert!(!crate::plugins::strip_tracking_from_plugins(&app.plugins));
    let mut reopened = start_unguarded(&folder, true);
    reopened.plugins.disable("clear-urls").unwrap();
}

#[test]
fn all_builtin_plugins_are_visible_without_setup() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 12000.0;
    crate::window_bar::fit_window(&mut app);
    for label in [
        "Message Logger",
        "Translator",
        "GIF Provider Switcher",
        "Voice Messages",
        "DirectFileDownload",
        "ClearURLs",
        "Send Stickers As Links",
        "Embed More Images",
        "Better Chat Names",
        "Staff Tag",
        "FakeNitro",
        "Fake Profile Themes",
        "ReadAllNotificationsButton",
        "BetterAnimations",
    ] {
        assert!(
            shows(&app, label),
            "the {label} card should be visible on the Plugins page"
        );
    }
    // Advanced disclosures start closed, so no key/endpoint prompt is shown.
    assert!(!shows(&app, "API key (optional override; not required)"));
    assert!(!shows(&app, "GIF provider API key (saved on this device)"));
}

#[test]
fn plugin_cards_open_their_own_settings_windows() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 12000.0;
    crate::window_bar::fit_window(&mut app);
    let plugins = [
        "Message Logger",
        "Translator",
        "GIF Provider Switcher",
        "Voice Messages",
        "DirectFileDownload",
        "ClearURLs",
        "Send Stickers As Links",
        "Embed More Images",
        "Better Chat Names",
        "Staff Tag",
        "FakeNitro",
        "Fake Profile Themes",
        "ReadAllNotificationsButton",
        "BetterAnimations",
    ];
    assert_eq!(plugins.len(), 14, "every built-in plugin is covered");
    for name in plugins {
        let window = format!("{name} settings");
        interact(&mut app, |ui| {
            ui.click(name).expect("the plugin's card");
        });
        assert!(
            shows(&app, &window),
            "the {name} card opens its own settings window"
        );
        assert!(
            shows(&app, "Enabled"),
            "the {name} window has its own enable switch"
        );
        interact(&mut app, |ui| {
            ui.click("Back to plugins").expect("Back to plugins");
        });
        assert!(
            !shows(&app, &window),
            "Back closes the {name} settings window"
        );
        assert!(shows(&app, name), "the {name} card is back on the page");
    }
}

#[test]
fn finished_plugin_settings_persist_after_restart() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 12000.0;
    crate::window_bar::fit_window(&mut app);
    // Embed More Images: badge setting toggles and persists.
    toggle_plugin(&mut app, "Embed More Images");
    interact(&mut app, |ui| {
        ui.click("Show the extension badge")
            .expect("the extension badge switch");
    });
    assert!(
        !app.layout
            .embed_more_images
            .as_ref()
            .expect("embed settings")
            .enable_format_extension
    );
    assert!(!dislarp_core::extra_images::settings().enable_format_extension);
    // Better Chat Names: remove emojis toggles and persists.
    toggle_plugin(&mut app, "Better Chat Names");
    interact(&mut app, |ui| {
        ui.click("Remove emojis").expect("the remove-emojis switch");
    });
    assert!(dislarp_core::chat_names::settings().remove_emojis);
    assert!(
        app.layout
            .better_chat_names
            .as_ref()
            .expect("chat names settings")
            .remove_emojis
    );
    // Staff Tag: owner tag type toggles and persists.
    toggle_plugin(&mut app, "Staff Tag");
    interact(&mut app, |ui| {
        ui.click("Owner").expect("the owner tag-type switch");
    });
    assert!(
        !app.layout
            .staff_tag
            .as_ref()
            .expect("staff settings")
            .tag_types
            .owners
    );
    // Read All Notifications: confirm setting toggles and persists.
    toggle_plugin(&mut app, "ReadAllNotificationsButton");
    interact(&mut app, |ui| {
        ui.click("Ask before clearing reads")
            .expect("the confirm-clear switch");
    });
    interact(&mut app, |ui| {
        ui.click("Ask before clearing reads")
            .expect("the confirm-clear switch, again");
    });
    assert!(
        !app.layout
            .read_all_notifications
            .expect("read-all settings")
            .confirm_clear
    );
    let mut reopened = start(&folder, true);
    assert!(
        !reopened
            .layout
            .embed_more_images
            .expect("embed settings restore")
            .enable_format_extension
    );
    assert!(
        reopened
            .layout
            .better_chat_names
            .expect("chat names restore")
            .remove_emojis
    );
    assert!(
        !reopened
            .layout
            .staff_tag
            .expect("staff settings restore")
            .tag_types
            .owners
    );
    assert!(
        !reopened
            .layout
            .read_all_notifications
            .expect("read-all restore")
            .confirm_clear
    );
    // Leave shared plugin state off for the tests beside this one.
    for id in [
        "embed-more-images",
        "better-chat-names",
        "staff-tag",
        "read-all-notifications-button",
    ] {
        reopened.plugins.disable(id).unwrap();
    }
}

/// BetterAnimations' settings live in a process-wide cell; the tests that
/// change them take this lock so they each see their own values.
static BETTER_ANIMATIONS_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn better_animations_settings_persist_and_credits_are_human() {
    let _guard = BETTER_ANIMATIONS_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (mut app, folder) = preview();
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 12000.0;
    crate::window_bar::fit_window(&mut app);
    // The Embed More Images credit points at its real upstream author.
    assert!(shows(&app, "By Knew"));
    // Better Chat Names is credited to Break, not a generic Vencord line.
    assert!(shows(&app, "By Break"));
    // Better Animations exposes general settings and saves them with the
    // plugin state.
    toggle_plugin(&mut app, "BetterAnimations");
    interact(&mut app, |ui| {
        ui.click("Quick preview").expect("the quick preview switch");
    });
    assert!(
        !app.layout
            .better_animations
            .as_ref()
            .expect("animation settings")
            .general
            .quick_preview
    );
    assert_eq!(
        stored(&folder)["better_animations"]["general"]["quickPreview"],
        false
    );
    let mut reopened = start(&folder, true);
    assert!(
        !reopened
            .layout
            .better_animations
            .expect("animation settings restore")
            .general
            .quick_preview
    );
    // Leave shared plugin state off for the tests beside this one.
    reopened.plugins.disable("better-animations").unwrap();
    dislarp_core::better_animations::set(dislarp_core::better_animations::Settings::default());
}

/// Appearance's BetterAnimations general controls that Dislarp never reads
/// are labelled as upstream/Discord UI compatibility only, and changing
/// them still persists like the controls that do affect Dislarp's motion.
#[test]
fn appearance_labels_upstream_only_better_animations_controls_and_keeps_changes() {
    use crate::settings::{ThemeEvent, appearance_event as theme};
    use dislarp_core::better_animations::SuppressErrors;

    let _guard = BETTER_ANIMATIONS_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (mut app, folder) = preview();
    if !app.plugins.is_enabled("better-animations") {
        app.plugins.enable("better-animations").expect("enabled");
    }
    dislarp_core::better_animations::set(dislarp_core::better_animations::Settings::default());
    open(&mut app, Section::Appearance);

    let compat = "Upstream/Discord UI compatibility only: saved with the plugin settings, but it does not change Dislarp's motion.";
    assert!(shows(&app, "Quick preview on hover"));
    assert!(shows(&app, compat), "inert general switches say so");
    assert!(shows(
        &app,
        "Upstream/Discord UI compatibility only: saved with the plugin settings, but Dislarp has no BetterAnimations runtime errors to suppress."
    ));
    assert!(shows(
        &app,
        "Starting duration for animations without a preset duration (custom or unknown keys). The 15 preinstalled presets keep their own starting durations; override any surface's duration below."
    ));
    assert!(shows(
        &app,
        "Applies this surface's BetterAnimations pacing to Dislarp's own transitions while the plugin is enabled."
    ));

    interact(&mut app, |ui| {
        ui.click("Quick preview on hover").expect("quick preview");
        ui.click("Hide hint links").expect("hint links");
        ui.click("Prioritise animation smoothness")
            .expect("smoothness");
        ui.click("Preload layers").expect("preload layers");
    });
    let _ = app.update(theme(ThemeEvent::BetterAnimationsSuppress(2)));
    let _ = app.update(theme(ThemeEvent::BetterAnimationsDuration(0)));
    let _ = app.update(theme(ThemeEvent::BetterAnimationsCooldown(1500)));
    let settings = app.layout.better_animations.as_ref().expect("settings");
    assert!(!settings.general.quick_preview);
    assert!(settings.general.disable_hints);
    assert!(!settings.general.prioritize_animation_smoothness);
    assert!(!settings.general.preload_layers);
    assert_eq!(settings.general.suppress_errors, SuppressErrors::All);
    assert_eq!(settings.general.default_duration, 100);
    assert_eq!(settings.general.switch_cooldown_duration, 1500);

    let layout = stored(&folder);
    let kept = &layout["better_animations"]["general"];
    assert_eq!(kept["quickPreview"], false);
    assert_eq!(kept["disableHints"], true);
    assert_eq!(kept["prioritizeAnimationSmoothness"], false);
    assert_eq!(kept["preloadLayers"], false);
    assert_eq!(kept["suppressErrors"], "all");
    assert_eq!(kept["defaultDuration"], 100);
    assert_eq!(kept["switchCooldownDuration"], 1500);

    let mut reopened = start(&folder, true);
    let restored = reopened.layout.better_animations.expect("restored");
    assert!(!restored.general.quick_preview);
    assert!(restored.general.disable_hints);
    assert!(!restored.general.prioritize_animation_smoothness);
    assert!(!restored.general.preload_layers);
    assert_eq!(restored.general.suppress_errors, SuppressErrors::All);
    assert_eq!(restored.general.default_duration, 100);
    assert_eq!(restored.general.switch_cooldown_duration, 1500);
    let _ = reopened.plugins.disable("better-animations");
    dislarp_core::better_animations::set(dislarp_core::better_animations::Settings::default());
}

#[test]
fn voice_messages_consent_settings_and_visible_errors() {
    let _guard = crate::plugins::VOICE_MESSAGES_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _start_guard = crate::tests::APP_START_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    dislarp_core::voice_messages::clear_settings();
    dislarp_core::voice_messages::set_enabled(false);
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start_unguarded(&folder, true);
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 3400.0;
    crate::window_bar::fit_window(&mut app);
    open_plugin_settings(&mut app, "Voice Messages");
    assert!(shows(
        &app,
        "Enable the Voice Messages plugin to record and send voice messages."
    ));
    // Off by default; enabling asks for consent and discloses what leaves the device.
    interact(&mut app, |ui| {
        ui.click("Enabled")
            .expect("the Voice Messages enable switch");
    });
    assert!(!app.plugins.is_enabled("voice-messages"));
    assert!(!dislarp_core::voice_messages::enabled());
    assert!(shows(&app, "Enable Voice Messages?"));
    assert!(shows(
        &app,
        "Voice Messages lets you record from your microphone and send the recording to Discord as a voice message. The plugin is off by default. While you record, audio stays in memory on this device and is never saved to disk; pressing Send uploads the Ogg/Opus recording and its waveform to Discord only, and Cancel or closing the recording discards it. Noise suppression and echo cancellation are on by default; the maximum length and these microphone settings are saved in layout.json on this device, with 0 meaning no limit."
    ));
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("the dialog's Cancel");
    });
    assert!(!app.plugins.is_enabled("voice-messages"));
    assert!(!dislarp_core::voice_messages::enabled());
    assert!(!shows(&app, "Enable Voice Messages?"));
    // Confirm enables the plugin and its core hook.
    interact(&mut app, |ui| {
        ui.click("Enabled")
            .expect("the Voice Messages enable switch");
    });
    interact(&mut app, |ui| {
        ui.click("Enable").expect("the dialog's Enable");
    });
    assert!(app.plugins.is_enabled("voice-messages"));
    assert!(dislarp_core::voice_messages::enabled());
    // A maximum outside 5-600 is refused with a visible note and not saved.
    interact(&mut app, |ui| {
        let mut found = None;
        let _ = ui.find(|candidate: iced_test::selector::Candidate<'_>| {
            if let iced_test::selector::Candidate::TextInput {
                state,
                visible_bounds: Some(bounds),
                ..
            } = candidate
                && state.text() == "0"
            {
                found = Some(bounds.center());
            }
            None::<()>
        });
        let at = found.expect("the voice message maximum field");
        ui.point_at(at);
        let _ = ui.simulate(iced_test::simulator::click());
        ui.tap_key(Key::Named(key::Named::Backspace));
        ui.typewrite("4");
    });
    assert!(shows(
        &app,
        "Maximum voice message length must be 0 (no limit) or between 5 and 600 seconds."
    ));
    assert_ne!(
        stored(&folder)["voice_messages"]["maxDurationSecs"],
        4,
        "a length outside 0 or 5-600 is not saved"
    );
    // 0 is the explicit unlimited setting and is accepted.
    interact(&mut app, |ui| {
        let mut found = None;
        let _ = ui.find(|candidate: iced_test::selector::Candidate<'_>| {
            if let iced_test::selector::Candidate::TextInput {
                state,
                visible_bounds: Some(bounds),
                ..
            } = candidate
                && state.text().trim().parse::<u64>().is_ok()
                && !matches!(state.text().trim(), "15" | "5000")
            {
                found = Some(bounds.center());
            }
            None::<()>
        });
        let at = found.expect("the voice message maximum field");
        ui.point_at(at);
        let _ = ui.simulate(iced_test::simulator::click());
        for _ in 0..4 {
            ui.tap_key(Key::Named(key::Named::Backspace));
        }
        ui.typewrite("0");
    });
    assert_eq!(stored(&folder)["voice_messages"]["maxDurationSecs"], 0);
    assert!(!shows(
        &app,
        "Maximum voice message length must be 0 (no limit) or between 5 and 600 seconds."
    ));
    // Microphone switches persist as part of the voice settings.
    interact(&mut app, |ui| {
        ui.click("Noise suppression").expect("the noise switch");
    });
    assert_eq!(stored(&folder)["voice_messages"]["noiseSuppression"], false);
    // Echo cancellation is a switch in upstream's voice settings too.
    interact(&mut app, |ui| {
        ui.click("Echo cancellation")
            .expect("the echo cancellation switch");
    });
    assert_eq!(stored(&folder)["voice_messages"]["echoCancellation"], false);
    // Clearing saves the default maximum and says so.
    interact(&mut app, |ui| {
        ui.click("Clear saved voice message settings")
            .expect("the clear button");
    });
    assert!(shows(&app, "Cleared the saved voice message settings."));
    assert_eq!(stored(&folder)["voice_messages"]["maxDurationSecs"], 0);
    // A custom saved length restores on the next start, along with the toggle.
    dislarp_core::voice_messages::set(dislarp_core::voice_messages::Settings {
        max_duration_secs: 45,
        ..Default::default()
    })
    .unwrap();
    app.layout.voice_messages = Some(dislarp_core::voice_messages::Settings {
        max_duration_secs: 45,
        ..Default::default()
    });
    crate::layout::store(
        app.client.root(),
        "voice_messages",
        dislarp_core::voice_messages::Settings {
            max_duration_secs: 45,
            ..Default::default()
        },
    );
    crate::layout::flush(folder.path());
    let reopened = start_unguarded(&folder, true);
    assert!(reopened.plugins.is_enabled("voice-messages"));
    assert_eq!(
        reopened
            .layout
            .voice_messages
            .expect("the Voice Messages settings restore")
            .max_duration_secs,
        45
    );
    assert_eq!(
        dislarp_core::voice_messages::settings().max_duration_secs,
        45
    );
    assert!(dislarp_core::voice_messages::enabled());
    dislarp_core::voice_messages::clear_settings();
    dislarp_core::voice_messages::set_enabled(false);
}

#[test]
fn online_pack_fetch_verifies_sha_before_preview_and_needs_confirm() {
    use crate::settings::plugins::Event as PluginEvent;
    use dislarp_core::plugins::{PackKind, PluginPackIndexEntry};

    let (mut app, _folder) = preview();
    open(&mut app, Section::Plugins);
    app.shell.frame.height = 5200.0;
    crate::window_bar::fit_window(&mut app);
    assert!(shows(&app, "Online packs"));
    assert!(shows(&app, "Load online packs"));
    assert!(shows(
        &app,
        "Loads the pack index from the Dislarp repository over HTTPS. Nothing downloads until you press Fetch, the SHA-256 is verified before the pack is read, and each pack is shown for preview and explicit Install. Nothing updates by itself."
    ));
    // A failed index fetch shows its error, including 404 and offline.
    let _ = app.update(crate::app::settings(Event::Plugins(
        PluginEvent::IndexLoaded(Err(
            "could not download https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json: https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json answered 404 Not Found".into(),
        )),
    )));
    assert!(shows(
        &app,
        "could not download https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json: https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json answered 404 Not Found"
    ));
    let _ = app.update(crate::app::settings(Event::Plugins(
        PluginEvent::IndexLoaded(Err(
            "could not download https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json: could not reach https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json: error sending request".into(),
        )),
    )));
    assert!(shows(
        &app,
        "could not download https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json: could not reach https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json: error sending request"
    ));
    // Loaded index entries show, with their hash or the missing-hash note.
    let pack_json = br#"{"id":"online-pack","name":"Online Pack","version":"1.0.0","kind":"plugin","plugins":[{"id":"online-plugin","name":"Online Plugin","version":"1.0.0","class":"Safe","permissions":["Ui"],"enabled_by_default":false}]}"#;
    let hash = dislarp_core::plugins::verify_pack_sha256(
        "https://example.com/online.json",
        pack_json,
        None,
    )
    .unwrap();
    let entry = PluginPackIndexEntry {
        id: "online-pack".into(),
        name: "Online Pack".into(),
        version: "1.0.0".into(),
        kind: PackKind::Plugin,
        url: "https://example.com/online.json".into(),
        sha256: Some(hash.clone()),
    };
    let no_sha = PluginPackIndexEntry {
        id: "no-sha".into(),
        name: "No Hash Pack".into(),
        version: "1.0.0".into(),
        kind: PackKind::Plugin,
        url: "https://example.com/no.json".into(),
        sha256: None,
    };
    let _ = app.update(crate::app::settings(Event::Plugins(
        PluginEvent::IndexLoaded(Ok(vec![entry.clone(), no_sha.clone()])),
    )));
    assert!(shows(&app, "Online Pack v1.0.0 · Plugin · online-pack"));
    assert!(shows(&app, "No Hash Pack v1.0.0 · Plugin · no-sha"));
    assert!(shows(&app, &format!("SHA-256: {hash}")));
    assert!(shows(&app, "SHA-256: none (fetch refused)"));
    assert!(shows(&app, "Fetch"));
    // An entry without a hash is refused visibly, before any request.
    let _ = app.update(crate::app::settings(Event::Plugins(
        PluginEvent::FetchEntry(no_sha),
    )));
    assert!(shows(
        &app,
        "Pack No Hash Pack has no SHA-256 in the index; refusing to fetch an unverified pack."
    ));
    assert!(app.plugins.packs().is_empty());
    // A verified download is parsed and shown for preview and explicit
    // Install; nothing installs itself.
    let _ = app.update(crate::app::settings(Event::Plugins(
        PluginEvent::EntryFetched(entry.clone(), Ok(pack_json.to_vec())),
    )));
    assert!(shows(&app, "Preview"));
    assert!(shows(&app, "Name: Online Pack"));
    assert!(shows(
        &app,
        "  - Online Plugin (v1.0.0) — changes the interface"
    ));
    assert!(app.plugins.packs().is_empty());
    // Bytes that do not match the index hash are refused before parsing.
    let wrong_hash = dislarp_core::plugins::verify_pack_sha256(&entry.url, b"{}", None).unwrap();
    let _ = app.update(crate::app::settings(Event::Plugins(
        PluginEvent::EntryFetched(entry.clone(), Ok(b"{}".to_vec())),
    )));
    assert!(shows(
        &app,
        &format!(
            "SHA-256 mismatch for {}: expected {hash}, got {wrong_hash}",
            entry.url
        )
    ));
    assert!(
        app.win
            .settings
            .get()
            .expect("Settings")
            .plugin_preview
            .is_none()
    );
    assert!(app.plugins.packs().is_empty());
    // Explicit Install registers the pack and its manifest.
    let _ = app.update(crate::app::settings(Event::Plugins(
        PluginEvent::EntryFetched(entry, Ok(pack_json.to_vec())),
    )));
    interact(&mut app, |ui| {
        ui.click("Install").expect("the Preview Install button");
    });
    assert!(app.plugins.packs().iter().any(|p| p.id == "online-pack"));
    assert!(app.plugins.list().iter().any(|m| m.id == "online-plugin"));
}

/// The background video path in the window view does not crash on a file
/// that cannot decode, and it follows focus and minimize state. Decoding
/// failure leaves the theme/background image underneath as the fallback.
#[test]
fn background_video_view_handles_bad_file_and_pause_states() {
    let (mut app, _folder) = preview();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.mp4");
    // A valid video head that is not a decodable clip.
    std::fs::write(&path, b"\x00\x00\x00\x18ftypisom").unwrap();
    app.layout.prefs.background_video = Some(dislarp_core::background_video::BackgroundVideo::new(
        path.to_string_lossy(),
    ));
    for (focused, minimized) in [(true, false), (false, false), (true, true), (false, true)] {
        app.shell.focused = focused;
        app.shell.minimized = minimized;
        let _ = app.view();
    }
}

/// The theme marketplace shows a clear notice with Retry and Add from URL
/// when the catalog is a 404 or GitHub is offline.
#[test]
fn theme_marketplace_shows_404_and_offline_notices() {
    use crate::settings::theme_marketplace::{Event as Market, Tab};
    let (mut app, _folder) = preview();
    open(&mut app, Section::Themes);
    let _ = app.update(crate::app::settings(Event::Marketplace(Market::Tab(
        Tab::Marketplace,
    ))));
    let _ = app.update(crate::app::settings(Event::Marketplace(
        Market::CatalogLoaded(Err(
            "The marketplace couldn't be loaded. The theme catalog isn't published yet.".into(),
        )),
    )));
    assert!(shows(&app, "The marketplace can't be shown right now"));
    assert!(shows(
        &app,
        "The marketplace couldn't be loaded. The theme catalog isn't published yet."
    ));
    assert!(shows(&app, "Try again"));
    assert!(shows(&app, "Add from URL"));
    let _ = app.update(crate::app::settings(Event::Marketplace(
        Market::CatalogLoaded(Err(
            "The marketplace couldn't be loaded. GitHub couldn't be reached: offline.".into(),
        )),
    )));
    assert!(shows(
        &app,
        "The marketplace couldn't be loaded. GitHub couldn't be reached: offline."
    ));
}

/// Manual sort is offered now that local up/down reorder exists, with the
/// reorder sections shown on the Folders & DMs page.
#[test]
fn manual_sort_is_offered_with_reorder() {
    let (mut app, _folder) = preview();
    open(&mut app, Section::Organization);
    assert!(shows(&app, "DM sort"));
    assert!(shows(&app, "Server sort"));
    assert!(shows(&app, "Recent"));
    assert!(shows(&app, "Name"));
    assert!(shows(&app, "Unread"));
    assert!(shows(&app, "Manual"));
    assert!(shows(&app, "Server order"));
}

/// The manual order moves a server and a DM up and down and is kept in
/// layout.json.
/// Without consent the Translator never sends text: the box is hidden and a
/// stale Translate action is refused before any request is made.
#[test]
fn translator_does_not_translate_without_consent() {
    let _guard = crate::plugins::TRANSLATOR_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _start_guard = crate::tests::APP_START_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    dislarp_core::translator::clear_cache();
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start_unguarded(&folder, true);
    open(&mut app, Section::Plugins);
    dislarp_core::translator::set_enabled(false);
    assert!(!app.plugins.is_enabled("translator"));
    // Valid settings alone are not enough: consent still has to be given.
    dislarp_core::translator::set(dislarp_core::translator::Settings {
        endpoint: "https://translate.example.org/translate".into(),
        api_key: "user-supplied-key".into(),
        ..dislarp_core::translator::Settings::default()
    });
    assert!(!shows(&app, "Text to translate"));
    let _ = app.update(crate::app::settings(Event::Plugins(
        crate::settings::plugins::Event::TranslatorInput("Hello".into()),
    )));
    let _ = app.update(crate::app::settings(Event::Plugins(
        crate::settings::plugins::Event::TranslateSubmit,
    )));
    let settings = app.win.settings.get().expect("Settings");
    assert_eq!(
        settings.plugin_translate_error.as_deref(),
        Some("Enable the Translator plugin to translate messages.")
    );
    assert!(settings.plugin_translate_result.is_none());
    assert_eq!(dislarp_core::translator::cache_len(), 0);
    dislarp_core::translator::set(dislarp_core::translator::Settings::default());
    dislarp_core::translator::set_enabled(false);
    dislarp_core::translator::clear_cache();
}

#[test]
fn manual_reorder_moves_servers_and_dms() {
    let (mut app, folder) = preview();
    open(&mut app, Section::Organization);
    let servers: Vec<String> = app
        .client
        .state()
        .servers
        .iter()
        .map(|server| server.id.clone())
        .collect();
    assert!(servers.len() >= 2, "preview has at least two servers");
    let _ = app.update(crate::app::settings(Event::Organization(
        crate::settings::organization::Event::MoveServer(servers[1].clone(), -1),
    )));
    let mut expected = servers.clone();
    expected.swap(0, 1);
    assert_eq!(
        app.layout.organization.manual_server_ids(&servers),
        expected
    );
    let dms: Vec<String> = app
        .client
        .state()
        .rooms
        .iter()
        .filter(|room| room.direct)
        .map(|room| room.id.clone())
        .collect();
    assert!(dms.len() >= 2, "preview has at least two DMs");
    let _ = app.update(crate::app::settings(Event::Organization(
        crate::settings::organization::Event::MoveDm(dms[1].clone(), -1),
    )));
    let mut expected_dms = dms.clone();
    expected_dms.swap(0, 1);
    assert_eq!(app.layout.organization.manual_dm_ids(&dms), expected_dms);
    let saved = stored(&folder);
    assert_eq!(
        saved["organization"]["server_order"][0].as_str(),
        Some(expected[0].as_str()),
        "the server order is kept in layout.json"
    );
}

/// Organization changes rebuild the rail and sidebar, unpinning a DM in
/// Settings clears its core pin too, and manual folder moves keep the
/// Manual sort.
#[test]
fn organization_changes_refresh_lists_and_keep_pins_and_sorts_in_step() {
    use crate::settings::organization::Event as Org;
    use dislarp_core::organization::SortMode;
    let (mut app, _folder) = preview();
    open(&mut app, Section::Organization);
    let state = app.client.state();
    let before = crate::sync::lists_key(state, &app.theme.id, &app.layout.organization);
    app.layout.organization.folder_sort = SortMode::Name;
    assert_ne!(
        before,
        crate::sync::lists_key(state, &app.theme.id, &app.layout.organization),
        "a folder sort change changes the lists key"
    );
    app.layout.organization.folder_sort = SortMode::Recent;

    // A DM pinned by the layout must not stay pinned in the core after
    // Settings unpins it.
    let dm = state
        .rooms
        .iter()
        .find(|room| room.direct)
        .expect("a preview DM")
        .id
        .clone();
    app.layout.pinned.push(dm.clone());
    app.client
        .dispatch(dislarp_core::application::Action::SetPinned(vec![
            dm.clone(),
        ]));
    assert!(app.client.state().pinned.contains(&dm));
    let event = |e| crate::app::settings(Event::Organization(e));
    let _ = app.update(event(Org::UnpinDm(dm.clone())));
    assert!(
        !app.layout.pinned.contains(&dm),
        "the layout pin is cleared"
    );
    assert!(
        !app.client.state().pinned.contains(&dm),
        "the core pin is cleared after unpinning in Settings"
    );

    // Reordering folders chooses Manual; sorting them by name chooses Name.
    let _ = app.update(event(Org::CreateFolder));
    let _ = app.update(event(Org::CreateFolder));
    let _ = app.update(event(Org::SetFolderSort(SortMode::Name)));
    assert_eq!(app.layout.organization.folder_sort, SortMode::Name);
    let second = app.layout.organization.folder_order[1].clone();
    let _ = app.update(event(Org::MoveFolder(second, 0)));
    assert_eq!(
        app.layout.organization.folder_sort,
        SortMode::Manual,
        "a move shows the fixed order"
    );
    let _ = app.update(event(Org::SortFolders));
    assert_eq!(app.layout.organization.folder_sort, SortMode::Name);
}
