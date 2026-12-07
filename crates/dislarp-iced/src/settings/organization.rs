//! Settings > Folders & DMs: local-only server folders and DM pins/categories.

use dislarp_core::organization::OrganizationState;
use iced::{Element, widget::{column, row, text, text_input, button, Space}};
use iced::Length;

use super::{Event as SettingsEvent, Page, Settings};
use crate::{app::Message, ctx::Cx, form};

#[derive(Clone, Debug)]
pub enum Event {
    CreateFolder(String),
    DeleteFolder(String),
    RenameFolder(String, String),
    AddServerToFolder(String, String),
    RemoveServerFromFolder(String, String),
    SortFolders,
    MoveFolder(String, usize),
    UnpinDm(String),
    CreateDmCategory(String, String),
    DeleteDmCategory(String),
}

impl Settings {
    pub(in crate::settings) fn organization_event(&mut self, event: Event, cx: &mut Cx<'_>) {
        match event {
            Event::CreateFolder(name) if !name.trim().is_empty() => {
                let id = format!("folder-{}", cx.layout.organization.folders.len() + 1);
                cx.layout.organization.create_folder(id, name.trim().to_owned());
                cx.keep("organization", &cx.layout.organization);
            }
            Event::DeleteFolder(id) => {
                cx.layout.organization.delete_folder(&id);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::RenameFolder(id, name) if !name.trim().is_empty() => {
                if let Some(f) = cx.layout.organization.folders.get_mut(&id) {
                    f.name = name.trim().to_owned();
                }
                cx.keep("organization", &cx.layout.organization);
            }
            Event::AddServerToFolder(folder_id, server_id) if !server_id.trim().is_empty() => {
                let _ = cx.layout.organization.add_server_to_folder(&folder_id, server_id.trim().to_owned());
                cx.keep("organization", &cx.layout.organization);
            }
            Event::RemoveServerFromFolder(folder_id, server_id) => {
                let _ = cx.layout.organization.remove_server_from_folder(&folder_id, &server_id);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SortFolders => {
                cx.layout.organization.sort_folders_by_name();
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveFolder(id, index) => {
                let _ = cx.layout.organization.move_folder(&id, index);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::UnpinDm(channel_id) => {
                cx.layout.organization.unpin_dm(&channel_id);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::CreateDmCategory(id, name) if !name.trim().is_empty() => {
                let cat_id = if id.trim().is_empty() {
                    format!("cat-{}", cx.layout.organization.dm_categories.len() + 1)
                } else {
                    id.trim().to_owned()
                };
                cx.layout.organization.create_dm_category(cat_id, name.trim().to_owned());
                cx.keep("organization", &cx.layout.organization);
            }
            Event::DeleteDmCategory(id) => {
                cx.layout.organization.delete_dm_category(&id);
                cx.keep("organization", &cx.layout.organization);
            }
            _ => {}
        }
    }
}

impl<'a> Page<'a> {
    pub(in crate::settings) fn organization_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let org: &OrganizationState = &self.cx.layout.organization;
        let mut parts: Vec<Element<'a, Message>> = vec![form::title(theme, "Folders & DMs")];
        parts.push(
            text("Local-only server folders and DM pins/categories. Stored in layout.json.")
                .size(13)
                .color(theme.muted)
                .into(),
        );

        // Server folders
        parts.push(text("Server Folders").size(15).color(theme.text).into());
        // create
        // Use a simple button that creates "New Folder" (rename via future edit).
        let add_btn = button(text("Add folder").size(13))
            .on_press(crate::app::settings(SettingsEvent::Organization(Event::CreateFolder(
                "New Folder".to_owned(),
            ))));
        parts.push(add_btn.into());
        parts.push(
            button(text("Sort folders by name").size(13))
                .on_press(crate::app::settings(SettingsEvent::Organization(Event::SortFolders)))
                .into(),
        );

        for (idx, fid) in org.folder_order.iter().enumerate() {
            if let Some(f) = org.folders.get(fid) {
                let name = f.name.clone();
                let id = fid.clone();
                let mut col = column![];
                col = col.push(text(format!("{} ({})", name, id)).size(14).color(theme.text));
                // servers in folder
                for sid in &f.server_ids {
                    let sidc = sid.clone();
                    let idc = id.clone();
                    let row_el: Element<'a, Message> = row![
                        text(sid.clone()).size(12).color(theme.muted),
                        button(text("remove").size(11)).on_press(crate::app::settings(
                            SettingsEvent::Organization(Event::RemoveServerFromFolder(idc.clone(), sidc))
                        )),
                    ]
                    .spacing(6)
                    .into();
                    col = col.push(row_el);
                }
                // add server id input via button with prompt? Use text input not stateful; skip. Provide remove only.
                let up = if idx > 0 {
                    Some(button(text("↑").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::MoveFolder(id.clone(), idx.saturating_sub(1))),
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
                    SettingsEvent::Organization(Event::DeleteFolder(id.clone())),
                ));
                let mut actions = row![].spacing(4);
                if let Some(u) = up {
                    actions = actions.push(u);
                }
                if let Some(d) = down {
                    actions = actions.push(d);
                }
                actions = actions.push(del);
                col = col.push(actions);
                parts.push(col.into());
            }
        }

        // DM pins
        parts.push(text("Pinned DMs").size(15).color(theme.text).into());
        for (ch, _) in &org.dm_pins {
            let ch = ch.clone();
            parts.push(
                row![
                    text(ch.clone()).size(13).color(theme.text),
                    button(text("Unpin").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::UnpinDm(ch))
                    )),
                ]
                .spacing(6)
                .into(),
            );
        }

        // DM categories
        parts.push(text("DM Categories").size(15).color(theme.text).into());
        let add_cat = button(text("Add DM category").size(13)).on_press(crate::app::settings(
            SettingsEvent::Organization(Event::CreateDmCategory(String::new(), "New Category".to_owned())),
        ));
        parts.push(add_cat.into());
        for (id, cat) in &org.dm_categories {
            let id = id.clone();
            parts.push(
                row![
                    text(format!("{} ({})", cat.name, id)).size(13).color(theme.text),
                    button(text("Delete").size(12)).on_press(crate::app::settings(
                        SettingsEvent::Organization(Event::DeleteDmCategory(id))
                    )),
                ]
                .spacing(6)
                .into(),
            );
        }

        column(parts).spacing(12).width(Length::Fill).into()
    }
}
