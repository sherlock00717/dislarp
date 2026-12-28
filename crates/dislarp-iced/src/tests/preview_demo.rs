//! The expanded preview in the window: the Friends screen reachable from
//! Direct Messages, sample friends, and selecting channels and servers from
//! the new demo data.

use dislarp_core::{
    application::{DmScreen, Navigation},
    chat::Presence,
};

use super::{interact, preview, shows};
use crate::app::Message;

const NEW_SERVERS: [(&str, &str); 4] = [
    ("design", "Design loft"),
    ("books", "Book club"),
    ("music", "Music room"),
    ("dev", "Dev corner"),
];

fn server<'a>(app: &'a crate::app::App, id: &str) -> &'a dislarp_core::chat::ChatServer {
    app.client
        .state()
        .servers
        .iter()
        .map(std::sync::Arc::as_ref)
        .find(|server| server.id == id)
        .unwrap_or_else(|| panic!("the preview has the {id} server"))
}

fn room<'a>(app: &'a crate::app::App, id: &str) -> &'a dislarp_core::chat::ChatRoom {
    app.client
        .state()
        .rooms
        .iter()
        .map(std::sync::Arc::as_ref)
        .find(|room| room.id == id)
        .unwrap_or_else(|| panic!("the preview has the {id} room"))
}

#[test]
fn the_preview_opens_with_friends_reachable_and_sample_friends() {
    let (mut app, _folder) = preview();
    assert!(
        app.client.state().servers.len() >= 6,
        "the expanded preview has at least six servers"
    );
    assert!(
        app.client.state().friends.len() >= 16,
        "the expanded preview has at least sixteen friends"
    );
    assert!(
        !app.client.state().friend_requests.is_empty(),
        "the expanded preview has friend requests"
    );
    // Direct Messages opens the Friends screen by default.
    let _ = app.update(Message::Rail(crate::rail::Event::Home));
    let _ = app.sync();
    assert_eq!(app.client.state().navigation, Navigation::DirectMessages);
    assert_eq!(
        crate::friends::dm_screen(&app),
        Some(DmScreen::Friends),
        "the preview's DM home shows Friends"
    );
    assert!(shows(&app, "Friends"));
    assert!(shows(&app, "Add Friend"));
    assert!(
        app.sidebar
            .rows
            .iter()
            .any(|row| matches!(row, crate::sidebar::SideRow::Screens { .. })),
        "the preview's DM sidebar shows the Friends and Requests rows"
    );
    assert!(shows(&app, "Requests"));
    let state = app.client.state();
    let around = state
        .friends
        .iter()
        .filter(|friend| matches!(friend.presence, Some(presence) if presence != Presence::Offline))
        .count();
    assert!(around > 0, "some sample friends are around");
    assert!(
        shows(&app, &format!("Online \u{2014} {around}")),
        "the list counts the friends around"
    );
    assert!(
        state
            .friends
            .iter()
            .filter(
                |friend| matches!(friend.presence, Some(presence) if presence != Presence::Offline)
            )
            .take(8)
            .any(|friend| shows(&app, &friend.name)),
        "the Friends screen lists sample friends"
    );
    // The Requests screen is reachable from the preview's sidebar and back.
    interact(&mut app, |ui| {
        ui.click("Requests").expect("the Requests row");
    });
    let _ = app.sync();
    assert_eq!(crate::friends::dm_screen(&app), Some(DmScreen::Requests));
    let _ = app.update(Message::Side(crate::sidebar::Event::Friends));
    let _ = app.sync();
    assert_eq!(crate::friends::dm_screen(&app), Some(DmScreen::Friends));
}

#[test]
fn selecting_a_new_channel_shows_its_timeline_messages() {
    let (mut app, _folder) = preview();
    let _ = app.update(Message::Rail(crate::rail::Event::Server("design".into())));
    let _ = app.sync();
    assert_eq!(
        app.client.state().navigation,
        Navigation::Server("design".into())
    );
    assert!(shows(&app, "Design loft"), "the new server shows its name");
    let design = server(&app, "design");
    assert!(
        design
            .channels
            .iter()
            .any(|channel| channel == "design-general"),
        "the new server lists design-general: {:?}",
        design.channels
    );
    // Pick a new text channel other than the one already open, so clicking
    // its row changes the conversation.
    let selected = app.client.state().selected.clone();
    let channel = design
        .channels
        .iter()
        .find(|id| {
            Some(*id) != selected.as_ref()
                && app
                    .client
                    .state()
                    .rooms
                    .iter()
                    .any(|room| &room.id == *id && !room.voice)
        })
        .cloned()
        .expect("another text channel on Design loft");
    let row = app
        .sidebar
        .rows
        .iter()
        .find_map(|row| match row {
            crate::sidebar::SideRow::Room(room) if room.id == channel => Some(room.name.clone()),
            _ => None,
        })
        .expect("the new channel's sidebar row");
    interact(&mut app, |ui| {
        ui.click(row.as_str()).expect("the new channel row");
    });
    let _ = app.sync();
    assert_eq!(
        app.client.state().selected.as_deref(),
        Some(channel.as_str())
    );
    assert_eq!(app.header.name, room(&app, &channel).name);
    let messages = app.client.state().messages.clone();
    assert!(
        !messages.is_empty(),
        "selecting {channel} shows its sample timeline"
    );
    assert!(
        messages
            .iter()
            .rev()
            .take(6)
            .any(|message| shows(&app, message.body.trim())),
        "the timeline shows one of {channel}'s messages: {:?}",
        messages
            .iter()
            .rev()
            .take(6)
            .map(|message| message.body.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn switching_to_the_new_servers_works() {
    let (mut app, _folder) = preview();
    for (id, name) in NEW_SERVERS {
        let _ = app.update(Message::Rail(crate::rail::Event::Server(id.into())));
        let _ = app.sync();
        assert_eq!(
            app.client.state().navigation,
            Navigation::Server(id.into()),
            "switching to {name}"
        );
        assert!(shows(&app, name), "{name} shows when its server opens");
        let server = server(&app, id);
        let selected = app
            .client
            .state()
            .selected
            .clone()
            .unwrap_or_else(|| panic!("{name} opens one of its channels"));
        assert!(
            server.channels.contains(&selected),
            "{selected} belongs to {name}"
        );
        assert!(
            app.sidebar.rows.iter().any(|row| matches!(
                row,
                crate::sidebar::SideRow::Room(room) if room.id == selected
            )),
            "{name}'s open channel is listed in the sidebar"
        );
        assert!(
            app.sidebar.rows.iter().any(|row| matches!(
                row,
                crate::sidebar::SideRow::Room(room) if server.channels.contains(&room.id) && room.id != selected
            )),
            "{name} lists more than one channel"
        );
    }
    // The original servers remain reachable.
    let _ = app.update(Message::Rail(crate::rail::Event::Server("coop".into())));
    let _ = app.sync();
    assert_eq!(
        app.client.state().navigation,
        Navigation::Server("coop".into())
    );
    assert!(shows(&app, "Co-op crew"));
}
