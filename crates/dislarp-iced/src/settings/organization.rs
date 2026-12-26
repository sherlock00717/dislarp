//! Settings > Folders & DMs: local-only server folders and DM pins/categories.

use dislarp_core::application::Action;
use dislarp_core::organization::{OrganizationState, SortMode};
use iced::{
    Element,
    widget::{column, row, text, text_input},
};

use super::{Event as SettingsEvent, Page, Settings};
use crate::{
    app::Message,
    controls::{self, Kind, action},
    ctx::Cx,
    form,
    reorder::Reorder,
};

const MODES: [SortMode; 4] = [
    SortMode::Recent,
    SortMode::Name,
    SortMode::Unread,
    SortMode::Manual,
];
const MODE_LABELS: [&str; 4] = ["Recent", "Name", "Unread", "Manual"];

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
    SortServers,
    SortDms,
    SortAll,
    MoveFolder(String, usize),
    MoveServer(String, isize),
    MoveServerInFolder(String, String, isize),
    MoveDm(String, isize),
    UnpinDm(String),
    CreateDmCategory,
    DeleteDmCategory(String),
}

fn message(event: Event) -> Message {
    crate::app::settings(SettingsEvent::Organization(event))
}

fn all_server_ids(cx: &Cx<'_>) -> Vec<String> {
    cx.client
        .state()
        .servers
        .iter()
        .map(|server| server.id.clone())
        .collect()
}

fn server_pairs(cx: &Cx<'_>) -> Vec<(String, String)> {
    cx.client
        .state()
        .servers
        .iter()
        .map(|server| (server.id.clone(), server.name.clone()))
        .collect()
}

fn dm_pairs(cx: &Cx<'_>) -> Vec<(String, String)> {
    cx.client
        .state()
        .rooms
        .iter()
        .filter(|room| room.direct)
        .map(|room| (room.id.clone(), room.name.clone()))
        .collect()
}

impl Settings {
    pub(in crate::settings) fn organization_event(&self, event: Event, cx: &mut Cx<'_>) {
        match event {
            Event::CreateFolder => {
                let mut n = cx.layout.organization.folders.len() + 1;
                while cx
                    .layout
                    .organization
                    .folders
                    .contains_key(&format!("folder-{n}"))
                {
                    n += 1;
                }
                cx.layout
                    .organization
                    .create_folder(format!("folder-{n}"), "New Folder".to_owned());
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
                cx.layout.organization.normalize();
                cx.layout.organization.dm_sort = mode;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SetServerSort(mode) => {
                cx.layout.organization.normalize();
                cx.layout.organization.server_sort = mode;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SetFolderSort(mode) => {
                cx.layout.organization.normalize();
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
                cx.layout.organization.normalize();
                cx.layout.organization.move_channel_pin(&id, delta);
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveDmPin(id, delta) => {
                cx.layout.organization.move_dm_pin(&id, delta);
                cx.layout.organization.dm_sort = SortMode::Manual;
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
            Event::SortServers => {
                let servers = server_pairs(cx);
                let org = &mut cx.layout.organization;
                org.sort_servers_by_name(&servers);
                org.server_sort = SortMode::Name;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SortDms => {
                let dms = dm_pairs(cx);
                let org = &mut cx.layout.organization;
                org.sort_dms_by_name(&dms);
                org.dm_sort = SortMode::Name;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::SortAll => {
                let servers = server_pairs(cx);
                let dms = dm_pairs(cx);
                let org = &mut cx.layout.organization;
                org.sort_folders_by_name();
                org.sort_servers_by_name(&servers);
                org.sort_dms_by_name(&dms);
                org.folder_sort = SortMode::Name;
                org.server_sort = SortMode::Name;
                org.dm_sort = SortMode::Name;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveFolder(id, index) => {
                drop(cx.layout.organization.move_folder(&id, index));
                cx.layout.organization.folder_sort = SortMode::Manual;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveServer(server_id, delta) => {
                let all = all_server_ids(cx);
                let org = &mut cx.layout.organization;
                org.move_server(&all, &server_id, delta);
                org.server_sort = SortMode::Manual;
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveServerInFolder(folder_id, server_id, delta) => {
                let org = &mut cx.layout.organization;
                if org
                    .folder_of_server(&server_id)
                    .is_some_and(|folder| folder == folder_id)
                    && org.move_server_in_folder(&server_id, delta).is_ok()
                {
                    org.server_sort = SortMode::Manual;
                }
                cx.keep("organization", &cx.layout.organization);
            }
            Event::MoveDm(channel_id, delta) => {
                let all: Vec<String> = dm_pairs(cx).into_iter().map(|(id, _)| id).collect();
                let org = &mut cx.layout.organization;
                org.move_dm(&all, &channel_id, delta);
                org.dm_sort = SortMode::Manual;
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
                let mut n = cx.layout.organization.dm_categories.len() + 1;
                while cx
                    .layout
                    .organization
                    .dm_categories
                    .contains_key(&format!("cat-{n}"))
                {
                    n += 1;
                }
                cx.layout
                    .organization
                    .create_dm_category(format!("cat-{n}"), "New Category".to_owned());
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
        for id in cx.layout.organization.dm_pin_order() {
            if !pinned.contains(&id) {
                pinned.push(id);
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
        let mut parts: Vec<Element<'a, Message>> = vec![
            form::title(theme, "Folders & DMs"),
            form::note(
                theme,
                "Local-only: saved on this device and never sent to Discord.",
            ),
            form::note(
                theme,
                "Local folders appear on the server rail as local:<id> and are dragged there without changing Discord's folders. Empty names and names over 64 characters are refused.",
            ),
        ];

        // Sorting: the three lists share the same four modes, all applied to
        // the rail and sidebar as soon as they change.
        let mode_index = |mode: SortMode| MODES.iter().position(|m| *m == mode).unwrap_or(0);
        let mut sorting: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "SORTING"),
            form::note(
                theme,
                "Pinned DMs stay at the top; the chosen mode sorts within each group.",
            ),
        ];
        sorting.push(form::beside(
            text("DM sort").size(13).color(theme.text),
            controls::choices(theme, &MODE_LABELS, mode_index(org.dm_sort), |index| {
                message(Event::SetDmSort(MODES[index]))
            }),
        ));
        sorting.push(form::beside(
            text("Server sort").size(13).color(theme.text),
            controls::choices(theme, &MODE_LABELS, mode_index(org.server_sort), |index| {
                message(Event::SetServerSort(MODES[index]))
            }),
        ));
        sorting.push(form::beside(
            text("Folder sort").size(13).color(theme.text),
            controls::choices(theme, &MODE_LABELS, mode_index(org.folder_sort), |index| {
                message(Event::SetFolderSort(MODES[index]))
            }),
        ));
        let sort_actions: Vec<Element<'a, Message>> = vec![
            action(
                theme,
                "Sort by name",
                Kind::Primary,
                Some(message(Event::SortAll)),
            )
            .small()
            .into(),
            action(
                theme,
                "Folders",
                Kind::Ghost,
                Some(message(Event::SortFolders)),
            )
            .small()
            .into(),
            action(
                theme,
                "Servers",
                Kind::Ghost,
                Some(message(Event::SortServers)),
            )
            .small()
            .into(),
            action(theme, "DMs", Kind::Ghost, Some(message(Event::SortDms)))
                .small()
                .into(),
        ];
        sorting.push(form::buttons(sort_actions));
        sorting.push(form::note(
            theme,
            "Sort by name orders folders, servers and DMs together; the smaller buttons sort one list.",
        ));
        parts.push(form::group(sorting));

        // Manual server order: up/down buttons change the order used by the
        // Manual sort mode and are saved in layout.json.
        let mut server_rows: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "Server order"),
            form::note(
                theme,
                "Moving a server row switches Server sort to Manual; arrows on the rail and in folders stay in step.",
            ),
        ];
        let server_ids = org.manual_server_ids(&all_server_ids);
        for (idx, sid) in server_ids.iter().enumerate() {
            let name = state
                .servers
                .iter()
                .find(|server| &server.id == sid)
                .map(|server| server.name.clone())
                .unwrap_or_else(|| sid.clone());
            let sid = sid.clone();
            let mut controls = row![].spacing(4);
            if idx > 0 {
                controls = controls.push(
                    action(
                        theme,
                        "↑",
                        Kind::Ghost,
                        Some(message(Event::MoveServer(sid.clone(), -1))),
                    )
                    .small(),
                );
            }
            if idx + 1 < server_ids.len() {
                controls = controls.push(
                    action(
                        theme,
                        "↓",
                        Kind::Ghost,
                        Some(message(Event::MoveServer(sid.clone(), 1))),
                    )
                    .small(),
                );
            }
            server_rows.push(form::beside(
                text(format!("{name} ({sid})")).size(13).color(theme.text),
                controls,
            ));
        }
        parts.push(form::group(server_rows));

        // Server folders, each with its own rename, colour, membership and
        // order controls.
        let folder_ids = org.ordered_folder_ids();
        let mut folder_parts: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "SERVER FOLDERS"),
            form::buttons(vec![
                action(
                    theme,
                    "Add folder",
                    Kind::Primary,
                    Some(message(Event::CreateFolder)),
                )
                .small()
                .into(),
                action(
                    theme,
                    "Load demo data",
                    Kind::Ghost,
                    Some(message(Event::SeedDemo)),
                )
                .small()
                .into(),
            ]),
        ];
        let mut folder_rows: Vec<Element<'a, Message>> = Vec::new();
        for (idx, fid) in folder_ids.iter().enumerate() {
            let Some(folder) = org.folders.get(fid) else {
                continue;
            };
            let id = fid.clone();
            let mut block: Vec<Element<'a, Message>> = Vec::new();
            let mut header_controls = row![].spacing(4);
            if idx > 0 {
                header_controls = header_controls.push(
                    action(
                        theme,
                        "↑",
                        Kind::Ghost,
                        Some(message(Event::MoveFolder(id.clone(), idx - 1))),
                    )
                    .small(),
                );
            }
            if idx + 1 < folder_ids.len() {
                header_controls = header_controls.push(
                    action(
                        theme,
                        "↓",
                        Kind::Ghost,
                        Some(message(Event::MoveFolder(id.clone(), idx + 1))),
                    )
                    .small(),
                );
            }
            header_controls = header_controls.push(
                action(
                    theme,
                    "Delete",
                    Kind::Danger,
                    Some(message(Event::DeleteFolder(id.clone()))),
                )
                .small(),
            );
            block.push(form::beside(
                text(folder.name.clone()).size(15).color(theme.text),
                header_controls,
            ));
            let rename_id = id.clone();
            let rename_input = text_input("Rename folder", &folder.name)
                .size(14)
                .padding([8, 10])
                .style(controls::field_style(theme, theme.sunken, true))
                .on_input(move |name| message(Event::RenameFolder(rename_id.clone(), name)));
            block.push(rename_input.into());
            // Servers in the folder, with reorder and remove controls.
            for (sidx, sid) in folder.server_ids.iter().enumerate() {
                let sname = state
                    .servers
                    .iter()
                    .find(|server| &server.id == sid)
                    .map(|server| server.name.clone())
                    .unwrap_or_else(|| sid.clone());
                let mut controls = row![].spacing(4);
                if sidx > 0 {
                    controls = controls.push(
                        action(
                            theme,
                            "↑",
                            Kind::Ghost,
                            Some(message(Event::MoveServerInFolder(
                                id.clone(),
                                sid.clone(),
                                -1,
                            ))),
                        )
                        .small(),
                    );
                }
                if sidx + 1 < folder.server_ids.len() {
                    controls = controls.push(
                        action(
                            theme,
                            "↓",
                            Kind::Ghost,
                            Some(message(Event::MoveServerInFolder(
                                id.clone(),
                                sid.clone(),
                                1,
                            ))),
                        )
                        .small(),
                    );
                }
                controls = controls.push(
                    action(
                        theme,
                        "Remove",
                        Kind::Ghost,
                        Some(message(Event::RemoveServerFromFolder(
                            id.clone(),
                            sid.clone(),
                        ))),
                    )
                    .small(),
                );
                block.push(form::beside(
                    text(format!("{sname} ({sid})")).size(13).color(theme.text),
                    controls,
                ));
            }
            // Servers not yet in the folder.
            for sid in &all_server_ids {
                if !folder.server_ids.contains(sid) {
                    let sname = state
                        .servers
                        .iter()
                        .find(|server| &server.id == sid)
                        .map(|server| server.name.clone())
                        .unwrap_or_else(|| sid.clone());
                    block.push(form::beside(
                        text(format!("{sname} ({sid})")).size(13).color(theme.muted),
                        action(
                            theme,
                            "Add",
                            Kind::Ghost,
                            Some(message(Event::AddServerToFolder(id.clone(), sid.clone()))),
                        )
                        .small(),
                    ));
                }
            }
            // Folder colour choices, stored locally with the folder.
            let mut color_controls: Vec<Element<'a, Message>> =
                vec![text("Color").size(12).color(theme.muted).into()];
            for (name, hex) in [
                ("Default", None),
                ("Red", Some(0xed4245)),
                ("Green", Some(0x57f287)),
                ("Blue", Some(0x3498db)),
                ("Yellow", Some(0xfee75c)),
            ] {
                color_controls.push(
                    action(
                        theme,
                        name,
                        if folder.color == hex {
                            Kind::Plain
                        } else {
                            Kind::Ghost
                        },
                        Some(message(Event::SetFolderColor(id.clone(), hex))),
                    )
                    .small()
                    .ring(folder.color == hex)
                    .into(),
                );
            }
            block.push(form::buttons(color_controls));
            // The drag handle sits in the strip the Reorder widget takes at
            // the start of each row.
            folder_rows.push(
                row![
                    text("≡").size(14).color(theme.muted),
                    form::card(theme, column(block).spacing(8))
                ]
                .spacing(8)
                .into(),
            );
        }
        if folder_rows.len() > 1 {
            folder_parts.push(form::note(
                theme,
                "Drag the handle left of a folder to reorder it.",
            ));
            let order_ids = folder_ids.clone();
            let movable = vec![true; folder_rows.len()];
            folder_parts.push(
                Reorder::new(folder_rows, movable, 20.0, move |from, to| {
                    let id = order_ids.get(from).cloned().unwrap_or_default();
                    message(Event::MoveFolder(id, to))
                })
                .into(),
            );
        } else {
            folder_parts.extend(folder_rows);
        }
        parts.push(form::group(folder_parts));

        // Local channel pins: pin, unpin and reorder.
        let mut channel_parts: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "PINNED CHANNELS"),
            form::note(
                theme,
                "Pinned channels and threads show at the top of their server's channel list.",
            ),
        ];
        let pinned_channels = org.channel_pins.clone();
        for (idx, rid) in pinned_channels.iter().enumerate() {
            let Some(room) = state.rooms.iter().find(|room| &room.id == rid) else {
                continue;
            };
            let rid = rid.clone();
            let mut controls = row![].spacing(4);
            if idx > 0 {
                controls = controls.push(
                    action(
                        theme,
                        "↑",
                        Kind::Ghost,
                        Some(message(Event::MoveChannelPin(rid.clone(), -1))),
                    )
                    .small(),
                );
            }
            if idx + 1 < pinned_channels.len() {
                controls = controls.push(
                    action(
                        theme,
                        "↓",
                        Kind::Ghost,
                        Some(message(Event::MoveChannelPin(rid.clone(), 1))),
                    )
                    .small(),
                );
            }
            controls = controls.push(
                action(
                    theme,
                    "Unpin",
                    Kind::Ghost,
                    Some(message(Event::UnpinChannel(rid.clone()))),
                )
                .small(),
            );
            channel_parts.push(form::beside(
                text(format!("{} ({})", room.name, rid))
                    .size(13)
                    .color(theme.text),
                controls,
            ));
        }
        let unpinned: Vec<_> = state
            .rooms
            .iter()
            .filter(|room| !room.request && !org.is_channel_pinned(&room.id))
            .take(30)
            .collect();
        for room in unpinned {
            let rid = room.id.clone();
            channel_parts.push(form::beside(
                text(room.name.clone()).size(13).color(theme.muted),
                action(
                    theme,
                    "Pin",
                    Kind::Ghost,
                    Some(message(Event::PinChannel(rid))),
                )
                .small(),
            ));
        }
        parts.push(form::group(channel_parts));

        // Pinned DMs and the manual order of all DMs.
        let mut dm_parts: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "Pinned DMs"),
            form::note(
                theme,
                "Pinned DMs stay at the top. The arrows set the manual DM order and switch DM sort to Manual.",
            ),
        ];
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
                controls = controls.push(
                    action(
                        theme,
                        "↑",
                        Kind::Ghost,
                        Some(message(Event::MoveDm(ch.clone(), -1))),
                    )
                    .small(),
                );
            }
            if idx + 1 < dm_ids.len() {
                controls = controls.push(
                    action(
                        theme,
                        "↓",
                        Kind::Ghost,
                        Some(message(Event::MoveDm(ch.clone(), 1))),
                    )
                    .small(),
                );
            }
            if org.is_pinned(&ch) {
                let pin_order = org.dm_pin_order();
                let at = pin_order.iter().position(|id| id == &ch).unwrap_or(0);
                if at > 0 {
                    controls = controls.push(
                        action(
                            theme,
                            "↑ pin",
                            Kind::Ghost,
                            Some(message(Event::MoveDmPin(ch.clone(), -1))),
                        )
                        .small(),
                    );
                }
                if at + 1 < pin_order.len() {
                    controls = controls.push(
                        action(
                            theme,
                            "↓ pin",
                            Kind::Ghost,
                            Some(message(Event::MoveDmPin(ch.clone(), 1))),
                        )
                        .small(),
                    );
                }
                controls = controls.push(
                    action(
                        theme,
                        "Unpin",
                        Kind::Ghost,
                        Some(message(Event::UnpinDm(ch.clone()))),
                    )
                    .small(),
                );
            } else {
                controls = controls.push(
                    action(
                        theme,
                        "Pin",
                        Kind::Ghost,
                        Some(message(Event::PinDm(ch.clone()))),
                    )
                    .small(),
                );
            }
            dm_parts.push(form::beside(
                text(format!("{name} ({ch})")).size(13).color(theme.text),
                controls,
            ));
        }
        parts.push(form::group(dm_parts));

        // DM categories.
        let mut category_parts: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "DM CATEGORIES"),
            form::buttons(vec![
                action(
                    theme,
                    "Add DM category",
                    Kind::Primary,
                    Some(message(Event::CreateDmCategory)),
                )
                .small()
                .into(),
            ]),
        ];
        for id in org.sorted_dm_category_ids() {
            let Some(cat) = org.dm_categories.get(&id) else {
                continue;
            };
            let id = id.clone();
            category_parts.push(form::beside(
                text(format!("{} ({})", cat.name, id))
                    .size(13)
                    .color(theme.text),
                action(
                    theme,
                    "Delete",
                    Kind::Danger,
                    Some(message(Event::DeleteDmCategory(id.clone()))),
                )
                .small(),
            ));
        }
        parts.push(form::group(category_parts));

        form::page(parts)
    }
}
