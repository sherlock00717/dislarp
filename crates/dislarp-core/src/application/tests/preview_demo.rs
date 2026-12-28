//! The expanded preview: its demo servers and channels, direct messages,
//! friends and requests, every conversation's samples, and the DM home's
//! Friends screen.

use std::collections::HashSet;

use crate::chat::Presence;

use super::*;

fn preview() -> Application {
    let mut app = Application::default();
    app.dispatch(Action::Preview);
    assert!(app.state.preview, "the preview started");
    app
}

fn server<'a>(app: &'a Application, id: &str) -> &'a ChatServer {
    app.state
        .servers
        .iter()
        .map(Arc::as_ref)
        .find(|server| server.id == id)
        .unwrap_or_else(|| panic!("the preview has the {id} server"))
}

fn room<'a>(app: &'a Application, id: &str) -> &'a ChatRoom {
    app.state
        .rooms
        .iter()
        .map(Arc::as_ref)
        .find(|room| room.id == id)
        .unwrap_or_else(|| panic!("the preview has the {id} room"))
}

#[test]
fn preview_has_the_expanded_servers_and_channels() {
    let app = preview();
    assert!(
        app.state.servers.len() >= 6,
        "expected at least 6 preview servers, found {}",
        app.state.servers.len()
    );
    let expected = [
        ("friends", "Friends"),
        ("coop", "Co-op crew"),
        ("design", "Design loft"),
        ("books", "Book club"),
        ("music", "Music room"),
        ("dev", "Dev corner"),
    ];
    for (id, name) in expected {
        assert_eq!(server(&app, id).name, name, "the {id} server's name");
    }
    let total: usize = app
        .state
        .servers
        .iter()
        .map(|server| server.channels.len())
        .sum();
    assert!(
        total >= 36,
        "expected at least 36 preview channels, found {total}"
    );
    // The new servers' channels are present, including each new server's
    // main channel, and every listed channel has a room.
    for (server_id, channel) in [
        ("design", "design-general"),
        ("books", "book-general"),
        ("music", "music-chat"),
        ("dev", "dev-general"),
    ] {
        let server = server(&app, server_id);
        assert!(
            server.channels.iter().any(|listed| listed == channel),
            "{server_id} lists {channel}: {:?}",
            server.channels
        );
        assert!(
            app.state.rooms.iter().any(|room| room.id == channel),
            "{channel} has a room"
        );
    }
    let mut seen_channels = HashSet::new();
    let mut seen_rooms = HashSet::new();
    for (id, _) in expected {
        let server = server(&app, id);
        assert!(
            !server.channels.is_empty(),
            "the {id} server lists channels"
        );
        for channel in &server.channels {
            assert!(
                seen_channels.insert(channel.clone()),
                "channel {channel} is listed by one server only"
            );
            assert!(
                app.state.rooms.iter().any(|room| &room.id == channel),
                "the {id} server's channel {channel} has a room"
            );
        }
    }
    for room in &app.state.rooms {
        assert!(
            seen_rooms.insert(room.id.clone()),
            "room {} is listed once",
            room.id
        );
    }
}

#[test]
fn preview_has_expanded_direct_messages() {
    let app = preview();
    let direct: Vec<&ChatRoom> = app
        .state
        .rooms
        .iter()
        .map(Arc::as_ref)
        .filter(|room| room.direct)
        .collect();
    assert!(
        direct.len() >= 14,
        "expected at least 14 preview DMs, found {}",
        direct.len()
    );
    // The original conversations remain.
    assert_eq!(room(&app, "sam").name, "Sam");
    assert_eq!(room(&app, "riley").name, "Riley");
    assert_eq!(room(&app, "party").name, "Friday crew");
    for id in ["sam", "riley", "party"] {
        assert!(room(&app, id).direct, "{id} is a direct conversation");
    }
    // New one-to-one conversations and group DMs were added.
    let new_one_to_one = direct
        .iter()
        .filter(|room| room.id != "sam" && room.id != "riley" && room.members <= 2)
        .count();
    assert!(
        new_one_to_one >= 1,
        "expected at least one new one-to-one DM"
    );
    let new_groups = direct
        .iter()
        .filter(|room| room.id != "party" && room.members > 2)
        .count();
    assert!(new_groups >= 1, "expected at least one new group DM");
}

#[test]
fn preview_has_many_friends_with_mixed_presences_and_requests() {
    let app = preview();
    assert!(
        app.state.friends.len() >= 16,
        "expected at least 16 preview friends, found {}",
        app.state.friends.len()
    );
    let ids: HashSet<_> = app
        .state
        .friends
        .iter()
        .map(|friend| friend.id.as_str())
        .collect();
    assert_eq!(
        ids.len(),
        app.state.friends.len(),
        "each friend is listed once"
    );
    let presences: HashSet<_> = app
        .state
        .friends
        .iter()
        .map(|friend| friend.presence)
        .collect();
    assert!(
        presences.len() >= 2,
        "friends have mixed presences: {presences:?}"
    );
    assert!(
        app.state
            .friends
            .iter()
            .any(|friend| matches!(friend.presence, Some(Presence::Online | Presence::Mobile))),
        "some friends are around"
    );
    assert!(
        app.state.friends.iter().any(|friend| matches!(
            friend.presence,
            Some(Presence::Offline | Presence::Idle | Presence::DoNotDisturb)
        )),
        "some friends are away or offline"
    );
    assert!(
        !app.state.friend_requests.is_empty(),
        "the preview lists friend requests"
    );
    for request in &app.state.friend_requests {
        assert!(!request.name.is_empty(), "a request names someone");
    }
}

#[test]
fn preview_gives_every_text_channel_and_dm_sample_messages() {
    let mut app = preview();
    let server_channels: HashSet<String> = app
        .state
        .servers
        .iter()
        .flat_map(|server| server.channels.iter().cloned())
        .collect();
    let conversational: Vec<String> = app
        .state
        .rooms
        .iter()
        .map(Arc::as_ref)
        .filter(|room| !room.voice)
        .filter(|room| room.direct || server_channels.contains(&room.id))
        .map(|room| room.id.clone())
        .collect();
    assert!(
        conversational.len() >= 36,
        "expected every text channel and DM to have samples: {} conversations",
        conversational.len()
    );
    for id in conversational {
        app.dispatch(Action::Open(id.clone()));
        assert_eq!(
            app.state.selected.as_deref(),
            Some(id.as_str()),
            "opening {id} selects it"
        );
        assert!(
            !app.state.messages.is_empty(),
            "{id} opens with sample messages"
        );
        assert!(
            app.state
                .messages
                .iter()
                .all(|message| !message.author.is_empty() && !message.body.is_empty()),
            "{id}'s sample messages name an author and have a body"
        );
    }
}

#[test]
fn preview_direct_messages_navigation_opens_the_friends_screen() {
    let mut app = preview();
    app.dispatch(Action::Navigate(Navigation::DirectMessages));
    assert_eq!(app.state.navigation, Navigation::DirectMessages);
    assert_eq!(
        app.state.dm_screen,
        Some(DmScreen::Friends),
        "the preview's DM home opens on Friends"
    );
    app.dispatch(Action::OpenDmScreen(DmScreen::Requests));
    assert_eq!(app.state.dm_screen, Some(DmScreen::Requests));
    app.dispatch(Action::OpenDmScreen(DmScreen::Friends));
    assert_eq!(app.state.dm_screen, Some(DmScreen::Friends));
    assert_eq!(app.state.selected, None);
    // Choosing a conversation leaves the screen for that conversation.
    app.dispatch(Action::Open("sam".into()));
    assert_eq!(app.state.selected.as_deref(), Some("sam"));
    assert_eq!(app.state.dm_screen, None);
    assert!(!app.state.messages.is_empty());
}

#[test]
fn preview_preserves_the_existing_general_sam_and_coop_behavior() {
    let mut app = preview();
    assert_eq!(app.state.navigation, Navigation::Server("friends".into()));
    assert_eq!(app.state.selected.as_deref(), Some("general"));
    let authors: HashSet<_> = app
        .state
        .messages
        .iter()
        .map(|message| message.author.as_str())
        .collect();
    assert!(authors.contains("Sam"), "general has Sam's sample message");
    assert!(
        authors.contains("Riley"),
        "general has Riley's sample message"
    );
    assert!(
        server(&app, "friends")
            .channels
            .iter()
            .any(|channel| channel == "general")
    );
    // Sam's DM keeps its sample conversation.
    app.dispatch(Action::Open("sam".into()));
    assert_eq!(app.state.navigation, Navigation::DirectMessages);
    assert_eq!(app.state.selected.as_deref(), Some("sam"));
    assert!(
        app.state
            .messages
            .iter()
            .any(|message| message.author == "Sam"),
        "Sam's DM has Sam's message"
    );
    // Riley's DM too.
    app.dispatch(Action::Open("riley".into()));
    assert_eq!(app.state.selected.as_deref(), Some("riley"));
    assert!(
        app.state
            .messages
            .iter()
            .any(|message| message.author == "Riley"),
        "Riley's DM has Riley's message"
    );
    // Co-op crew keeps its own channels and samples.
    let coop = server(&app, "coop");
    for channel in ["announcements", "looking-for-group", "party-voice"] {
        assert!(
            coop.channels.iter().any(|listed| listed == channel),
            "Co-op crew lists {channel}"
        );
    }
    app.dispatch(Action::Navigate(Navigation::Server("coop".into())));
    assert_eq!(app.state.navigation, Navigation::Server("coop".into()));
    app.dispatch(Action::SelectRoom("looking-for-group".into()));
    assert_eq!(app.state.selected.as_deref(), Some("looking-for-group"));
    assert!(
        !app.state.messages.is_empty(),
        "Co-op crew's looking-for-group has its samples"
    );
}
