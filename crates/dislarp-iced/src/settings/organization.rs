//! Settings > Folders & DMs: local-only server folders and DM pins/categories.

use dislarp_core::application::Action;
use dislarp_core::organization::{OrganizationState, SortMode};
use iced::{
    Element, Length,
    widget::{button, column, row, text, text_input},
};

use super::{Event as SettingsEvent, Page, Settings};
use crate::{app::Message, ctx::Cx, form};

#[derive(Clone, Debug)]
pub enum Event {
    CreateFolder,
    SeedDemo,
    PinDm(String),
    SetDmSort(SortMode),
    SetServerSort(SortMode),
    RenameFolder(String, String),
    DeleteFolder(String),
    AddServerToFolder(String, String),
    RemoveServerFromFolder(String, String),
    SortFolders,
    MoveFolder(String, usize),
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
            Event::RenameFolder(id, name) if !name.trim().is_empty() => {
                if let Some(f) = cx.layout.organization.folders.get_mut(&id) {
                    name.trim().clone_into(&mut f.name);
                }
                cx.keep("organization", &cx.layout.organization);
            }
            Event::DeleteFolder(id) => {
                cx.layout.organization.delete_folder(&id);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::AddServerToFolder(folder_id, server_id) if !server_id.trim().is_empty() => {
                // The folder model's own validation is ignored, as before.
                drop(
                    cx.layout
                        .organization
                        .add_server_to_folder(&folder_id, server_id.trim().to_owned()),
                );
                cx.keep("organization", &cx.layout.organization);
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
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveFolder(id, index) => {
                // The folder model's own validation is ignored, as before.
                drop(cx.layout.organization.move_folder(&id, index));
                cx.keep("organization", &cx.layout.organization);
            }
            // Add-server input is still unwired: the page has no server-id source.
            Event::RenameFolder(_, _) | Event::AddServerToFolder(_, _) => {}
            Event::UnpinDm(channel_id) => {
                cx.layout.organization.unpin_dm(&channel_id);
                cx.keep("organization", &cx.layout.organization);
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
            text("The server rail's folders are Discord's own; dragging servers there changes Discord, not these local folders.")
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

        for (idx, fid) in org.folder_order.iter().enumerate() {
            if let Some(f) = org.folders.get(fid) {
                let id = fid.clone();
                parts.push(text(f.name.clone()).size(14).color(theme.text).into());
                // A rename field: editing it renames the folder live.
                let rid = id.clone();
                let rename_input = text_input("Rename", &f.name).on_input(move |text| {
                    crate::app::settings(crate::settings::Event::Organization(Event::RenameFolder(
                        rid.clone(),
                        text,
                    )))
                });
                parts.push(row![rename_input].spacing(4).into());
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
                    parts.push(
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
                        parts.push(
                            row![text(sid).size(12).color(theme.muted), add]
                                .spacing(6)
                                .into(),
                        );
                    }
                }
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
                let down = if idx + 1 < org.folder_order.len() {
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
                parts.push(actions.into());
            }
        }

        // DM pins: list real DMs with Pin/Unpin
        parts.push(text("Pinned DMs").size(15).color(theme.text).into());
        for room in state.rooms.iter().filter(|r| r.direct) {
            let ch = room.id.clone();
            let name = room.name.clone();
            let pinned = org.is_pinned(&ch);
            let btn = if pinned {
                button(text("Unpin").size(12)).on_press(crate::app::settings(
                    SettingsEvent::Organization(Event::UnpinDm(ch.clone())),
                ))
            } else {
                button(text("Pin").size(12)).on_press(crate::app::settings(
                    SettingsEvent::Organization(Event::PinDm(ch.clone())),
                ))
            };
            parts.push(
                row![
                    text(format!("{} ({})", name, ch))
                        .size(13)
                        .color(theme.text),
                    btn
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
