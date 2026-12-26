//! Preview sample people in the window: profiles opened from a message
//! author, from the member list, from a friend row without a DM, and from a
//! DM's panel, with their sample presence, activity and friend state.

use dislarp_core::{
    application::{DmScreen, Navigation},
    chat::Presence,
};

use super::{interact, last, preview, shows};
use crate::app::Message;

#[test]
fn clicking_a_preview_message_author_opens_their_sample_profile_card() {
    let (mut app, _folder) = preview();
    let item = app.client.state().messages[0].item.clone();
    let _ = app.update(Message::Timeline(crate::timeline::Event::OpenAuthor(
        item.as_str().into(),
    )));
    let _ = app.sync();
    let view = app.client.state().profile.as_ref().expect("Sam's profile");
    assert_eq!(view.profile.id, "@sam:preview.local");
    assert_eq!(view.profile.name, "Sam");
    assert_eq!(view.profile.presence, Some(Presence::Online));
    assert_eq!(
        view.profile.activity.as_deref(),
        Some("Playing co-op games")
    );
    assert_eq!(
        view.profile.roles.first().map(|role| role.name.as_str()),
        Some("Moderator")
    );
    assert!(!view.loading, "no backend profile fetch");
    assert!(
        app.profiles.card.is_some(),
        "the card shows over the timeline"
    );
    assert!(shows(&app, "Sam"), "the card names Sam");
    let shown = app.profiles.shown.as_ref().expect("shown");
    assert_eq!(shown.look.offer, crate::profile::look::Offer::Friends);
    assert_eq!(shown.look.thought.words, "Playing co-op games");
    assert!(shown.look.message_hint.contains("Sam"));
    assert!(!has_backend_profile_or_friend_command(&app));
}

#[test]
fn clicking_a_preview_friend_without_a_dm_shows_a_profile_card() {
    let (mut app, _folder) = preview();
    let _ = app.update(Message::Rail(crate::rail::Event::Home));
    let _ = app.sync();
    assert_eq!(
        crate::friends::dm_screen(&app),
        Some(DmScreen::Friends),
        "the preview's DM home shows Friends"
    );
    // Narrow the list so the row is on screen.
    let _ = app.update(Message::Friends(crate::friends::Event::Filter(
        "Quinn".into(),
    )));
    let _ = app.sync();
    assert!(shows(&app, "Quinn"));
    interact(&mut app, |ui| {
        let at = last(ui, "Quinn");
        ui.point_at(at);
        ui.simulate(iced_test::simulator::click());
    });
    let _ = app.sync();
    let view = app
        .client
        .state()
        .profile
        .as_ref()
        .expect("Quinn's profile");
    assert_eq!(view.profile.id, "@quinn:preview.local");
    assert_eq!(view.profile.name, "Quinn");
    assert_eq!(view.profile.presence, Some(Presence::Online));
    assert_eq!(
        view.profile.activity.as_deref(),
        Some("Reviewing pull requests")
    );
    assert!(!view.loading, "no backend profile fetch");
    assert!(app.profiles.card.is_some(), "the profile card shows");
    let shown = app.profiles.shown.as_ref().expect("shown");
    assert_eq!(shown.look.offer, crate::profile::look::Offer::Friends);
    assert!(shows(&app, "Quinn"));
    assert_eq!(app.client.state().selected, None, "no DM was started");
    assert!(!has_backend_profile_or_friend_command(&app));
}

#[test]
fn a_preview_dm_panel_and_full_profile_show_presence_activity_and_friendship() {
    let (mut app, _folder) = preview();
    app.client
        .dispatch(dislarp_core::application::Action::Navigate(
            Navigation::DirectMessages,
        ));
    let _ = app.update(Message::Side(crate::sidebar::Event::Select("riley".into())));
    let _ = app.sync();
    assert!(app.header.profile_available, "a one-to-one DM offers it");
    assert!(crate::profile::panel_shown(&app), "shown until hidden");
    let panel = app.profiles.panel.as_ref().expect("the docked panel");
    assert_eq!(panel.look.profile().id, "@riley:preview.local");
    assert_eq!(panel.look.profile().name, "Riley");
    assert_eq!(panel.look.presence, Some(Presence::Idle));
    assert_eq!(panel.look.thought.words, "Listening to vinyl");
    assert_eq!(panel.look.offer, crate::profile::look::Offer::Friends);

    // The DM's menu opens the same person's full profile.
    app.client
        .dispatch(dislarp_core::application::Action::ShowDmProfile(
            "riley".into(),
        ));
    let _ = app.sync();
    let view = app
        .client
        .state()
        .profile
        .as_ref()
        .expect("Riley's full profile");
    assert!(view.large);
    assert_eq!(view.profile.id, "@riley:preview.local");
    assert_eq!(view.profile.presence, Some(Presence::Idle));
    assert_eq!(view.profile.activity.as_deref(), Some("Listening to vinyl"));
    let shown = app.profiles.shown.as_ref().expect("shown");
    assert_eq!(shown.look.offer, crate::profile::look::Offer::Friends);
    assert!(
        !shown.look.friends_since.is_empty(),
        "a sample friend says when they became friends"
    );
    assert!(!has_backend_profile_or_friend_command(&app));
}

#[test]
fn a_preview_friend_request_profile_offers_accept_and_accepts_locally() {
    let (mut app, _folder) = preview();
    app.client
        .dispatch(dislarp_core::application::Action::ShowProfile {
            user: "@ivy:preview.local".into(),
            large: false,
        });
    let _ = app.sync();
    let shown = app.profiles.shown.as_ref().expect("Ivy's profile");
    assert_eq!(shown.look.profile().name, "Ivy");
    assert_eq!(shown.look.offer, crate::profile::look::Offer::Accept);
    assert!(shown.look.message_hint.is_empty(), "no DM exists yet");
    assert!(!has_backend_profile_or_friend_command(&app));

    let _ = app.update(Message::Profile(crate::profile::Event::Befriend(
        "@ivy:preview.local".into(),
    )));
    let state = app.client.state();
    assert!(
        state
            .friend_requests
            .iter()
            .all(|request| request.name != "Ivy")
    );
    assert!(
        state
            .friends
            .iter()
            .any(|friend| friend.id == "@ivy:preview.local"),
        "accepting keeps the new friend in the preview's own list"
    );
    assert!(!has_backend_profile_or_friend_command(&app));
}

/// Whether any Discord profile or friend request command went out.
fn has_backend_profile_or_friend_command(app: &crate::app::App) -> bool {
    use dislarp_core::chat::{Command, DiscordCommand};
    app.client.sent.iter().any(|command| {
        matches!(
            command,
            Command::Discord(DiscordCommand::Profile { .. } | DiscordCommand::Friend { .. })
        )
    })
}
