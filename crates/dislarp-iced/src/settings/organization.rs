//! Settings > Folders & DMs: local-only server folders and DM pins/categories.

use dislarp_core::application::Action;
use dislarp_core::organization::{OrganizationState, SortMode};
use iced::{
    Element, Length,
    widget::{button, column, row, text, text_input},
};

use super::{Event as SettingsEvent, Page, Settings};
use crate::{app::Message, ctx::Cx, form, reorder::Reorder};

#[derive(Clone, Debug)]
pub enum Event {
    CreateFolder,
    SeedDemo,
    PinDm(String),
    SetDmSort(SortMode),
    SetServerSort(SortMode),
    SetFolderSort(SortMode),
    RenameFolder(String, String),
    SetFolderColor(String, Option<u32>),
    DeleteFolder(String),
    PinChannel(String),
    UnpinChannel(String),
    MoveChannelPin(String, isize),
    MoveDmPin(String, isize),
    AddServerToFolder(String, String),
    RemoveServerFromFolder(String, String),
    SortFolders,
    MoveFolder(String, usize),
    MoveServer(String, isize),
    MoveDm(String, isize),
    UnpinDm(String),
    CreateDmCategory,
    DeleteDmCategory(String),
}

impl Settings {
    pub(in crate::settings) fn organization_event(&self, event: Event, cx: &mut Cx<'_>) {
        match event {
            Event::CreateFolder => {
                cx.layout.organization.create_folder(
                    format!("folder-{}", cx.layout.organization.folders.len() + 1),
                    "New Folder".to_owned(),
                );
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SeedDemo => {
                cx.layout.organization.seed_demo();
                cx.keep("organization", &cx.layout.organization);
            }
            Event::PinDm(channel_id) => {
                cx.layout.organization.pin_dm(channel_id, None);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SetDmSort(mode) => {
                cx.layout.organization.dm_sort = mode;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SetServerSort(mode) => {
                cx.layout.organization.server_sort = mode;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SetFolderSort(mode) => {
                cx.layout.organization.folder_sort = mode;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::RenameFolder(id, name) => {
                drop(cx.layout.organization.rename_folder(&id, &name));
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SetFolderColor(id, color) => {
                drop(cx.layout.organization.set_folder_color(&id, color));
                cx.keep("organization", &cx.layout.organization);
            }
            Event::DeleteFolder(id) => {
                cx.layout.organization.delete_folder(&id);
                cx.layout.open_folders.remove(&format!("local:{id}"));
                cx.keep("open_folders", &cx.layout.open_folders);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::PinChannel(id) => {
                cx.layout.organization.pin_channel(id);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::UnpinChannel(id) => {
                cx.layout.organization.unpin_channel(&id);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveChannelPin(id, delta) => {
                cx.layout.organization.move_channel_pin(&id, delta);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveDmPin(id, delta) => {
                cx.layout.organization.move_dm_pin(&id, delta);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::AddServerToFolder(folder_id, server_id) => {
                let server_id = server_id.trim();
                if !server_id.is_empty() {
                    drop(
                        cx.layout
                            .organization
                            .add_server_to_folder(&folder_id, server_id.to_owned()),
                    );
                    cx.keep("organization", &cx.layout.organization);
                }
            }
            Event::RemoveServerFromFolder(folder_id, server_id) => {
                // The folder model's own validation is ignored, as before.
                drop(
                    cx.layout
                        .organization
                        .remove_server_from_folder(&folder_id, &server_id),
                );
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SortFolders => {
                cx.layout.organization.sort_folders_by_name();
                cx.layout.organization.folder_sort = SortMode::Name;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveFolder(id, index) => {
                // The folder model's own validation is ignored, as before.
                drop(cx.layout.organization.move_folder(&id, index));
                cx.layout.organization.folder_sort = SortMode::Manual;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveServer(server_id, delta) => {
                let all: Vec<String> = cx
                    .client
                    .state()
                    .servers
                    .iter()
                    .map(|server| server.id.clone())
                    .collect();
                cx.layout.organization.move_server(&all, &server_id, delta);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveDm(channel_id, delta) => {
                let all: Vec<String> = cx
                    .client
                    .state()
                    .rooms
                    .iter()
                    .filter(|room| room.direct)
                    .map(|room| room.id.clone())
                    .collect();
                cx.layout.organization.move_dm(&all, &channel_id, delta);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::UnpinDm(channel_id) => {
                cx.layout.organization.unpin_dm(&channel_id);
                // The layout's own pins came before local organization pins.
                // Drop the DM there too, so it is not still pinned in the core.
                cx.layout.pinned.retain(|id| id != &channel_id);
                cx.keep("organization", &cx.layout.organization);
                cx.keep("pinned", &cx.layout.pinned);
            }
            Event::CreateDmCategory => {
                cx.layout.organization.create_dm_category(
                    format!("cat-{}", cx.layout.organization.dm_categories.len() + 1),
                    "New Category".to_owned(),
                );
                cx.keep("organization", &cx.layout.organization);
            }
            Event::DeleteDmCategory(id) => {
                cx.layout.organization.delete_dm_category(&id);
                cx.keep("organization", &cx.layout.organization);
            }
        }
        // The core's pinned DMs follow the organization's: the union of
        // the layout's own pins and the organization's, dispatched when
        // it changes so the pin icons and the DM list's order agree.
        let mut pinned = cx.layout.pinned.clone();
        for id in cx.layout.organization.dm_pins.keys() {
            if !pinned.contains(id) {
                pinned.push(id.clone());
            }
        }
        if pinned != cx.client.state().pinned {
            cx.dispatch(Action::SetPinned(pinned));
        }
        // The rail and sidebar are made from the organization too, so a
        // sort, pin or folder change shows after this event.
        cx.touch();
    }
}

impl<'a> Page<'a> {
    pub(in crate::settings) fn organization_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let org: &OrganizationState = &self.cx.layout.organization;
        let state = self.cx.state;
        let all_server_ids: Vec<String> = state.servers.iter().map(|s| s.id.clone()).collect();
        let mut parts: Vec<Element<'a, Message>> = vec![form::title(theme, "Folders & DMs")];
        parts.push(
            text("Local-only: saved on this device and never sent to Discord.")
                .size(13)
                .color(theme.muted)
                .into(),
        );
        parts.push(
            text("Local folders appear on the server rail as local:<id> and are dragged there without changing Discord's folders. Empty names and names over 64 characters are refused.")
                .size(12)
                .color(theme.muted)
                .into(),
        );

        // Sorting
        parts.push(text("Sorting").size(15).color(theme.text).into());
        parts.push(text("DM sort").size(12).color(theme.muted).into());
        for mode in [
            SortMode::Recent,
            SortMode::Name,
            SortMode::Unread,
            SortMode::Manual,
        ] {
            let label = format!("{:?}", mode);
            let btn = button(text(label).size(11)).on_press(crate::app::settings(
                SettingsEvent::Organization(Event::SetDmSort(mode)),
            ));
            parts.push(btn.into());
        }
        parts.push(text("Server sort").size(12).color(theme.muted).into());
        for mode in [
            SortMode::Recent,
            SortMode::Name,
            SortMode::Unread,
            SortMode::Manual,
        ] {
            let label = format!("{:?}", mode);
            let btn = button(text(label).size(11)).on_press(crate::app::settings(
                SettingsEvent::Organization(Event::SetServerSort(mode)),
            ));
            parts.push(btn.into());
        }
        parts.push(text("Folder sort").size(12).color(theme.muted).into());
        for mode in [
            SortMode::Recent,
            SortMode::Name,
            SortMode::Unread,
            SortMode::Manual,
        ] {
            let label = format!("{:?}", mode);
            let btn = button(text(label).size(11)).on_press(crate::app::settings(
                SettingsEvent::Organization(Event::SetFolderSort(mode)),
            ));
            parts.push(btn.into());
        }

        // Manual server order: up/down buttons change the order used by the
        // Manual sort mode.
        parts.push(text("Server order").size(15).color(theme.text).into());
        parts.push(
            text("Use the arrows to set the manual order of servers and DMs. Choose Manual sort above to use it.")
                .size(12)
                .color(theme.muted)
                .into(),
        );
        let server_ids = org.manual_server_ids(&all_server_ids);
        for (idx, sid) in server_ids.iter().enumerate() {
            let name = state
                .servers
                .iter()
                .find(|server| &server.id == sid)
                .map(|server| server.name.clone())
                .unwrap_or_default();
            let sid = sid.clone();
            let mut controls = row![].spacing(4);
            if idx > 0 {
                controls =
                    controls.push(button(text("↑").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::MoveServer(sid.clone(), -1)),
                    )));
            }
            if idx + 1 < server_ids.len() {
                controls =
                    controls.push(button(text("↓").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::MoveServer(sid.clone(), 1)),
                    )));
            }
            parts.push(
                row![
                    text(format!("{} ({})", name, sid))
                        .size(13)
                        .color(theme.text),
                    controls
                ]
                .spacing(6)
                .into(),
            );
        }

        // Server folders
        parts.push(text("Server Folders").size(15).color(theme.text).into());
        let add = button(text("Add folder").size(13)).on_press(crate::app::settings(
            SettingsEvent::Organization(Event::CreateFolder),
        ));
        parts.push(add.into());
        let sort = button(text("Sort by name").size(13)).on_press(crate::app::settings(
            SettingsEvent::Organization(Event::SortFolders),
        ));
        parts.push(sort.into());
        let demo = button(text("Load demo data").size(13)).on_press(crate::app::settings(
            SettingsEvent::Organization(Event::SeedDemo),
        ));
        parts.push(demo.into());

        let mut folder_ids = org.folder_order.clone();
        let mut folder_rows: Vec<Element<'a, Message>> = Vec::new();
        for (idx, fid) in folder_ids.iter().enumerate() {
            if let Some(f) = org.folders.get(fid) {
                let id = fid.clone();
                let mut block: Vec<Element<'a, Message>> = Vec::new();
                block.push(text(f.name.clone()).size(14).color(theme.text).into());
                // A rename field: editing it renames the folder live.
                let rid = id.clone();
                let rename_input = text_input("Rename", &f.name).on_input(move |text| {
                    crate::app::settings(crate::settings::Event::Organization(Event::RenameFolder(
                        rid.clone(),
                        text,
                    )))
                });
                block.push(row![rename_input].spacing(4).into());
                // servers list with remove
                for sid in &f.server_ids {
                    let sid = sid.clone();
                    let id2 = id.clone();
                    let del = button(text("remove").size(11)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::RemoveServerFromFolder(
                            id2,
                            sid.clone(),
                        )),
                    ));
                    block.push(
                        row![text(sid).size(12).color(theme.muted), del]
                            .spacing(6)
                            .into(),
                    );
                }
                // servers not yet in the folder, each with an Add button
                for sid in &all_server_ids {
                    if !f.server_ids.contains(sid) {
                        let sid = sid.clone();
                        let fid = id.clone();
                        let add = button(text("Add").size(11)).on_press(crate::app::settings(
                            SettingsEvent::Organization(Event::AddServerToFolder(fid, sid.clone())),
                        ));
                        block.push(
                            row![text(sid).size(12).color(theme.muted), add]
                                .spacing(6)
                                .into(),
                        );
                    }
                }
                // Folder colour choices, stored locally with the folder.
                let mut colors = row![text("Color:").size(11).color(theme.muted)].spacing(4);
                for (name, hex) in [
                    ("Default", None),
                    ("Red", Some(0xed4245)),
                    ("Green", Some(0x57f287)),
                    ("Blue", Some(0x3498db)),
                    ("Yellow", Some(0xfee75c)),
                ] {
                    let fid = id.clone();
                    colors =
                        colors.push(button(text(name).size(11)).on_press(crate::app::settings(
                            SettingsEvent::Organization(Event::SetFolderColor(fid, hex)),
                        )));
                }
                block.push(colors.into());
                // move up/down
                let up = if idx > 0 {
                    Some(button(text("↑").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::MoveFolder(
                            id.clone(),
                            idx.saturating_sub(1),
                        )),
                    )))
                } else {
                    None
                };
                let down = if idx + 1 < folder_ids.len() {
                    Some(button(text("↓").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::MoveFolder(id.clone(), idx + 1)),
                    )))
                } else {
                    None
                };
                let del = button(text("Delete").size(12)).on_press(crate::app::settings(
                    SettingsEvent::Organization(Event::DeleteFolder(id)),
                ));
                let mut actions = row![].spacing(4);
                if let Some(u) = up {
                    actions = actions.push(u);
                }
                if let Some(d) = down {
                    actions = actions.push(d);
                }
                actions = actions.push(del);
                block.push(actions.into());
                // The drag handle sits in the strip the Reorder widget
                // takes at the start of each row.
                folder_rows.push(
                    row![
                        text("≡").size(14).color(theme.muted),
                        column(block).spacing(4)
                    ]
                    .spacing(6)
                    .into(),
                );
            }
        }
        if folder_rows.len() > 1 {
            parts.push(
                text("Drag the handle left of a folder to reorder it.")
                    .size(12)
                    .color(theme.muted)
                    .into(),
            );
            let order_ids = std::mem::take(&mut folder_ids);
            let movable = vec![true; folder_rows.len()];
            parts.push(
                Reorder::new(folder_rows, movable, 20.0, move |from, to| {
                    let id = order_ids.get(from).cloned().unwrap_or_default();
                    crate::app::settings(SettingsEvent::Organization(Event::MoveFolder(id, to)))
                })
                .into(),
            );
        } else {
            parts.extend(folder_rows);
        }

        // Local channel pins: pin, unpin and reorder.
        parts.push(
            text("Pinned channels (local)")
                .size(15)
                .color(theme.text)
                .into(),
        );
        parts.push(
            text("Pinned channels and threads show at the top of their server's channel list.")
                .size(12)
                .color(theme.muted)
                .into(),
        );
        let pinned_channels = org.channel_pins.clone();
        for (idx, rid) in pinned_channels.iter().enumerate() {
            let Some(room) = state.rooms.iter().find(|room| &room.id == rid) else {
                continue;
            };
            let rid = rid.clone();
            let mut controls = row![].spacing(4);
            if idx > 0 {
                controls =
                    controls.push(button(text("↑").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::MoveChannelPin(rid.clone(), -1)),
                    )));
            }
            if idx + 1 < pinned_channels.len() {
                controls =
                    controls.push(button(text("↓").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::MoveChannelPin(rid.clone(), 1)),
                    )));
            }
            controls = controls.push(button(text("Unpin").size(12)).on_press(
                crate::app::settings(SettingsEvent::Organization(Event::UnpinChannel(
                    rid.clone(),
                ))),
            ));
            parts.push(
                row![
                    text(format!("{} ({})", room.name, rid))
                        .size(13)
                        .color(theme.text),
                    controls
                ]
                .spacing(6)
                .into(),
            );
        }
        let unpinned: Vec<_> = state
            .rooms
            .iter()
            .filter(|room| !room.request && !org.is_channel_pinned(&room.id))
            .take(30)
            .collect();
        for room in unpinned {
            let rid = room.id.clone();
            let pin = button(text("Pin").size(11)).on_press(crate::app::settings(
                SettingsEvent::Organization(Event::PinChannel(rid)),
            ));
            parts.push(
                row![text(room.name.clone()).size(12).color(theme.muted), pin]
                    .spacing(6)
                    .into(),
            );
        }

        // DM pins: list real DMs in manual order, with up/down and Pin/Unpin
        parts.push(text("Pinned DMs").size(15).color(theme.text).into());
        let direct_ids: Vec<String> = state
            .rooms
            .iter()
            .filter(|room| room.direct)
            .map(|room| room.id.clone())
            .collect();
        let dm_ids = org.manual_dm_ids(&direct_ids);
        for (idx, ch) in dm_ids.iter().enumerate() {
            let Some(room) = state.rooms.iter().find(|room| &room.id == ch) else {
                continue;
            };
            let name = room.name.clone();
            let ch = ch.clone();
            let mut controls = row![].spacing(4);
            if idx > 0 {
                controls =
                    controls.push(button(text("↑").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::MoveDm(ch.clone(), -1)),
                    )));
            }
            if idx + 1 < dm_ids.len() {
                controls = controls.push(button(text("↓").size(12)).on_press(
                    crate::app::settings(SettingsEvent::Organization(Event::MoveDm(ch.clone(), 1))),
                ));
            }
            let btn = if org.is_pinned(&ch) {
                let pin_order = org.dm_pin_order();
                let at = pin_order.iter().position(|id| id == &ch).unwrap_or(0);
                if at > 0 {
                    controls = controls.push(button(text("↑pin").size(11)).on_press(
                        crate::app::settings(SettingsEvent::Organization(Event::MoveDmPin(
                            ch.clone(),
                            -1,
                        ))),
                    ));
                }
                if at + 1 < pin_order.len() {
                    controls = controls.push(button(text("↓pin").size(11)).on_press(
                        crate::app::settings(SettingsEvent::Organization(Event::MoveDmPin(
                            ch.clone(),
                            1,
                        ))),
                    ));
                }
                button(text("Unpin").size(12)).on_press(crate::app::settings(
                    SettingsEvent::Organization(Event::UnpinDm(ch.clone())),
                ))
            } else {
                button(text("Pin").size(12)).on_press(crate::app::settings(
                    SettingsEvent::Organization(Event::PinDm(ch.clone())),
                ))
            };
            controls = controls.push(btn);
            parts.push(
                row![
                    text(format!("{} ({})", name, ch))
                        .size(13)
                        .color(theme.text),
                    controls
                ]
                .spacing(6)
                .into(),
            );
        }

        // DM categories
        parts.push(text("DM Categories").size(15).color(theme.text).into());
        let addcat = button(text("Add DM category").size(13)).on_press(crate::app::settings(
            SettingsEvent::Organization(Event::CreateDmCategory),
        ));
        parts.push(addcat.into());
        for (id, cat) in &org.dm_categories {
            let id = id.clone();
            let del = button(text("Delete").size(12)).on_press(crate::app::settings(
                SettingsEvent::Organization(Event::DeleteDmCategory(id.clone())),
            ));
            parts.push(
                row![
                    text(format!("{} ({})", cat.name, id))
                        .size(13)
                        .color(theme.text),
                    del
                ]
                .spacing(6)
                .into(),
            );
        }

        column(parts).spacing(12).width(Length::Fill).into()
    }
}
