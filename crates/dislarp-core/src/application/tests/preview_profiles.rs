//! Preview sample people: profiles open from message authors, member rows,
//! DMs and friends with names, roles, sample presences, activities and
//! friend state, without a backend.

use super::*;

fn preview() -> Application {
    let mut app = Application::default();
    app.dispatch(Action::Preview);
    assert!(app.state.preview, "the preview started");
    app
}

fn no_backend(effects: &[Effect]) -> bool {
    !effects
        .iter()
        .any(|effect| matches!(effect, Effect::Backend(_)))
}

#[test]
fn preview_sample_profiles_resolve_display_names_and_roles() {
    let mut app = preview();
    // #general is open; Sam's sample message author is \"Sam\", not an id.
    let effects = app.dispatch(Action::ShowProfile {
        user: "Sam".into(),
        large: false,
    });
    assert!(no_backend(&effects), "the preview asks no backend");
    let view = app.state.profile.as_ref().expect("Sam's profile");
    assert!(!view.loading && !view.large);
    assert_eq!(view.profile.id, "@sam:preview.local");
    assert_eq!(view.profile.name, "Sam");
    assert_eq!(view.profile.handle, "@sam:preview.local");
    assert_eq!(
        view.profile.roles.first().map(|role| role.name.as_str()),
        Some("Moderator")
    );
    assert_eq!(view.profile.presence, Some(chat::Presence::Online));
    assert_eq!(
        view.profile.activity.as_deref(),
        Some("Playing co-op games")
    );

    // In a room where Sam is only a member, their role is that room's.
    app.dispatch(Action::Open("announcements".into()));
    let effects = app.dispatch(Action::ShowProfile {
        user: "Sam".into(),
        large: false,
    });
    assert!(no_backend(&effects));
    let view = app
        .state
        .profile
        .as_ref()
        .expect("Sam's profile in Co-op crew");
    assert_eq!(view.profile.id, "@sam:preview.local");
    assert!(
        view.profile.roles.is_empty(),
        "Sam is a member in Co-op crew"
    );
    assert_eq!(
        view.profile.activity.as_deref(),
        Some("Playing co-op games")
    );

    // Riley is an admin in Co-op crew and opens by their member id too.
    let effects = app.dispatch(Action::ShowProfile {
        user: "@riley:preview.local".into(),
        large: false,
    });
    assert!(no_backend(&effects));
    let view = app.state.profile.as_ref().expect("Riley's profile");
    assert_eq!(view.profile.id, "@riley:preview.local");
    assert_eq!(view.profile.name, "Riley");
    assert_eq!(
        view.profile.roles.first().map(|role| role.name.as_str()),
        Some("Admin")
    );
    assert_eq!(view.profile.activity.as_deref(), Some("Listening to vinyl"));
}

#[test]
fn preview_friends_without_dms_open_profiles_from_their_friend_data() {
    let mut app = preview();
    app.dispatch(Action::Navigate(Navigation::DirectMessages));
    assert_eq!(app.state.dm_screen, Some(DmScreen::Friends));
    assert_eq!(app.state.selected, None);

    let effects = app.dispatch(Action::ShowProfile {
        user: "@quinn:preview.local".into(),
        large: false,
    });
    assert!(no_backend(&effects));
    let view = app.state.profile.as_ref().expect("Quinn's profile");
    assert_eq!(view.profile.id, "@quinn:preview.local");
    assert_eq!(view.profile.name, "Quinn");
    assert_eq!(view.profile.presence, Some(chat::Presence::Online));
    assert_eq!(
        view.profile.activity.as_deref(),
        Some("Reviewing pull requests")
    );

    // Zoe is only in the friends list.
    let effects = app.dispatch(Action::ShowFriendProfile {
        user: "@zoe:preview.local".into(),
        large: true,
    });
    assert!(no_backend(&effects));
    let view = app.state.profile.as_ref().expect("Zoe's profile");
    assert_eq!(view.profile.name, "Zoe");
    assert_eq!(view.profile.presence, Some(chat::Presence::Offline));
    assert!(view.profile.activity.is_none());

    // A friend who moderates a demo server shows that role.
    let effects = app.dispatch(Action::ShowFriendProfile {
        user: "@priya:preview.local".into(),
        large: false,
    });
    assert!(no_backend(&effects));
    let view = app.state.profile.as_ref().expect("Priya's profile");
    assert_eq!(
        view.profile.roles.first().map(|role| role.name.as_str()),
        Some("Moderator")
    );
    assert_eq!(view.profile.activity.as_deref(), Some("At book club"));
}

#[test]
fn preview_dm_profiles_merge_the_friend_and_room() {
    let mut app = preview();
    let effects = app.dispatch(Action::ShowDmProfile("sam".into()));
    assert!(no_backend(&effects));
    let view = app.state.profile.as_ref().expect("Sam's DM profile");
    assert!(view.large);
    assert_eq!(view.profile.id, "@sam:preview.local");
    assert_eq!(view.profile.name, "Sam");
    assert_eq!(view.profile.handle, "@sam:preview.local");
    assert_eq!(view.profile.presence, Some(chat::Presence::Online));
    assert_eq!(
        view.profile.activity.as_deref(),
        Some("Playing co-op games")
    );
    assert!(view.profile.roles.is_empty(), "a DM has no server role");
}

#[test]
fn preview_sample_people_menus_offer_a_profile_and_never_a_backend_command() {
    let mut app = preview();
    app.dispatch(Action::Navigate(Navigation::DirectMessages));
    let choices = app.person_choices("@quinn:preview.local");
    assert!(
        choices.contains(&MenuChoice::Profile),
        "Quinn's menu lists Profile: {choices:?}"
    );
    assert!(!choices.contains(&MenuChoice::CopyId));

    // In a server channel, a sample friend with a DM can also be messaged.
    app.dispatch(Action::Open("general".into()));
    let choices = app.person_choices("@sam:preview.local");
    assert_eq!(choices, [MenuChoice::Profile, MenuChoice::Message]);

    // Opening the menu's Profile action never reaches a backend.
    let effects = app.dispatch(Action::ShowProfile {
        user: "@quinn:preview.local".into(),
        large: true,
    });
    assert!(no_backend(&effects));
    assert_eq!(
        app.state.profile.as_ref().expect("Quinn open").profile.name,
        "Quinn"
    );
}
