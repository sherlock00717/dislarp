//! Server folder and DM pin/category organization (Phase 5).
//!
//! State is persisted in local storage only. Discord's existing folders can be
//! imported read-only later; this module owns the local model.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct ServerFolder {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub server_ids: Vec<String>,
    pub open_mode: FolderOpenMode,
    /// Optional RGB colour chosen locally, as 0xRRGGBB.
    #[serde(default)]
    pub color: Option<u32>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum FolderOpenMode {
    OneAtATime,
    DedicatedSidebar,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct DmPin {
    pub channel_id: String,
    pub category: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct DmCategory {
    pub id: String,
    pub name: String,
    pub channel_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
pub enum SortMode {
    #[default]
    Recent,
    Name,
    Unread,
    Manual,
}

#[derive(Serialize, Deserialize, Default)]
pub struct OrganizationState {
    pub folders: BTreeMap<String, ServerFolder>,
    pub dm_pins: BTreeMap<String, DmPin>,
    pub dm_categories: BTreeMap<String, DmCategory>,
    pub folder_order: Vec<String>,
    /// Pinned DMs in the order they were pinned. `dm_pins` is a map, so it
    /// alone cannot keep that order; a state saved before this field existed
    /// falls back to the map's order.
    #[serde(default)]
    pub dm_pin_order: Vec<String>,
    #[serde(default)]
    pub dm_sort: SortMode,
    #[serde(default)]
    pub server_sort: SortMode,
    /// Manual order of servers, as moved in Settings > Folders & DMs. Empty
    /// until a move is made; ids not listed follow in their given order.
    #[serde(default)]
    pub server_order: Vec<String>,
    /// Manual order of DMs for the Manual sort mode, like `server_order`.
    #[serde(default)]
    pub dm_order: Vec<String>,
    #[serde(default)]
    pub folder_sort: SortMode,
    /// Local channel pins in pin order, as room ids.
    #[serde(default)]
    pub channel_pins: Vec<String>,
}

impl Hash for OrganizationState {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for (id, folder) in &self.folders {
            id.hash(state);
            folder.hash(state);
        }
        for (id, pin) in &self.dm_pins {
            id.hash(state);
            pin.hash(state);
        }
        for (id, category) in &self.dm_categories {
            id.hash(state);
            category.hash(state);
        }
        self.folder_order.hash(state);
        self.dm_pin_order.hash(state);
        self.dm_sort.hash(state);
        self.server_sort.hash(state);
        self.server_order.hash(state);
        self.dm_order.hash(state);
        self.folder_sort.hash(state);
        self.channel_pins.hash(state);
    }
}

impl OrganizationState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Folder ids in display order: `folder_order` without duplicates or
    /// stale ids, then any folder it left out.
    pub fn ordered_folder_ids(&self) -> Vec<String> {
        let mut order = Vec::with_capacity(self.folders.len());
        for id in self.folder_order.iter().chain(self.folders.keys()) {
            if self.folders.contains_key(id) && !order.contains(id) {
                order.push(id.clone());
            }
        }
        order
    }

    /// Repair order lists and memberships loaded from disk or left by an
    /// older version: no duplicate or unknown folder ids, every folder in
    /// `folder_order`, and no duplicate server ids inside a folder.
    pub fn normalize(&mut self) {
        self.folder_order = self.ordered_folder_ids();
        for folder in self.folders.values_mut() {
            dedupe(&mut folder.server_ids);
        }
        dedupe(&mut self.dm_pin_order);
        self.dm_pin_order.retain(|id| self.dm_pins.contains_key(id));
        dedupe(&mut self.server_order);
        dedupe(&mut self.dm_order);
        dedupe(&mut self.channel_pins);
    }

    /// Reorder each folder's server list to follow the global manual server
    /// order, leaving servers not listed yet in their folder order after the
    /// listed ones. Empty manual order leaves folders untouched.
    fn sync_folders_to_server_order(&mut self) {
        if self.server_order.is_empty() {
            return;
        }
        let order = self.server_order.clone();
        for folder in self.folders.values_mut() {
            let mut ranked: Vec<(usize, String)> = folder
                .server_ids
                .drain(..)
                .enumerate()
                .map(|(index, id)| {
                    let rank = order
                        .iter()
                        .position(|known| known == &id)
                        .unwrap_or(order.len() + index);
                    (rank, id)
                })
                .collect();
            ranked.sort_by_key(|(rank, _)| *rank);
            folder.server_ids = ranked.into_iter().map(|(_, id)| id).collect();
            dedupe(&mut folder.server_ids);
        }
    }

    /// Put `server_id` next to `before_id` (before it) or `after_id` (after
    /// it) in the global manual server order, when that order is in use.
    fn place_in_server_order(
        &mut self,
        server_id: &str,
        before_id: Option<&str>,
        after_id: Option<&str>,
    ) {
        if self.server_order.is_empty() {
            return;
        }
        self.server_order.retain(|id| id != server_id);
        if let Some(other) = after_id.filter(|id| self.server_order.iter().any(|x| x == id)) {
            let pos = self
                .server_order
                .iter()
                .position(|id| id == other)
                .expect("checked");
            self.server_order.insert(pos + 1, server_id.to_owned());
        } else if let Some(other) = before_id.filter(|id| self.server_order.iter().any(|x| x == id))
        {
            let pos = self
                .server_order
                .iter()
                .position(|id| id == other)
                .expect("checked");
            self.server_order.insert(pos, server_id.to_owned());
        } else {
            self.server_order.push(server_id.to_owned());
        }
    }

    pub fn load(path: &Path) -> Self {
        let mut state: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        state.normalize();
        state
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    // --- server folders ---
    pub fn create_folder(&mut self, id: String, name: String) {
        let folder = ServerFolder {
            id: id.clone(),
            name,
            icon: None,
            server_ids: vec![],
            open_mode: FolderOpenMode::OneAtATime,
            color: None,
        };
        self.folders.insert(id.clone(), folder);
        if !self.folder_order.contains(&id) {
            self.folder_order.push(id);
        }
    }

    pub fn delete_folder(&mut self, id: &str) {
        self.folders.remove(id);
        self.folder_order.retain(|x| x != id);
    }

    pub fn add_server_to_folder(
        &mut self,
        folder_id: &str,
        server_id: String,
    ) -> Result<(), String> {
        if !self.folders.contains_key(folder_id) {
            return Err("unknown folder".into());
        }
        let already = self.folders[folder_id]
            .server_ids
            .iter()
            .any(|s| s == &server_id);
        for (id, folder) in self.folders.iter_mut() {
            if id == folder_id {
                dedupe(&mut folder.server_ids);
            } else {
                folder.server_ids.retain(|s| s != &server_id);
            }
        }
        if !already {
            self.folders
                .get_mut(folder_id)
                .expect("checked folder")
                .server_ids
                .push(server_id);
        }
        Ok(())
    }

    pub fn remove_server_from_folder(
        &mut self,
        folder_id: &str,
        server_id: &str,
    ) -> Result<(), String> {
        let f = self.folders.get_mut(folder_id).ok_or("unknown folder")?;
        f.server_ids.retain(|x| x != server_id);
        Ok(())
    }

    pub fn set_folder_open_mode(
        &mut self,
        folder_id: &str,
        mode: FolderOpenMode,
    ) -> Result<(), String> {
        let f = self.folders.get_mut(folder_id).ok_or("unknown folder")?;
        f.open_mode = mode;
        Ok(())
    }

    pub fn set_folder_icon(&mut self, folder_id: &str, icon: Option<String>) -> Result<(), String> {
        let f = self.folders.get_mut(folder_id).ok_or("unknown folder")?;
        f.icon = icon;
        Ok(())
    }

    /// Rename a folder. An empty name or a name over 64 characters is refused.
    pub fn rename_folder(&mut self, folder_id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Folder name cannot be empty".into());
        }
        if name.chars().count() > 64 {
            return Err("Folder name is too long (64 characters at most)".into());
        }
        let f = self.folders.get_mut(folder_id).ok_or("unknown folder")?;
        name.clone_into(&mut f.name);
        Ok(())
    }

    pub fn set_folder_color(&mut self, folder_id: &str, color: Option<u32>) -> Result<(), String> {
        let f = self.folders.get_mut(folder_id).ok_or("unknown folder")?;
        f.color = color;
        Ok(())
    }

    /// The first folder holding `server_id`, in display order.
    pub fn folder_of_server(&self, server_id: &str) -> Option<String> {
        self.ordered_folder_ids().into_iter().find(|id| {
            self.folders
                .get(id)
                .is_some_and(|f| f.server_ids.iter().any(|s| s == server_id))
        })
    }

    /// Put `server_id` in `folder_id` at the place of `before` (before it
    /// when `before` is true, else after it), or at the end without one.
    /// The server leaves every other local folder first.
    pub fn move_server_to_folder(
        &mut self,
        folder_id: &str,
        server_id: &str,
        relative_to: Option<(&str, bool)>,
    ) -> Result<(), String> {
        if !self.folders.contains_key(folder_id) {
            return Err("unknown folder".into());
        }
        // Dropping a server onto itself leaves it where it is.
        if relative_to.is_some_and(|(other, _)| other == server_id)
            && self.folders[folder_id]
                .server_ids
                .iter()
                .any(|s| s == server_id)
        {
            return Ok(());
        }
        for f in self.folders.values_mut() {
            f.server_ids.retain(|s| s != server_id);
            dedupe(&mut f.server_ids);
        }
        let (prev, next) = {
            let f = self.folders.get_mut(folder_id).expect("checked folder");
            let target = match relative_to {
                Some((other, _))
                    if other != server_id && f.server_ids.iter().any(|s| s == other) =>
                {
                    Some(other.to_owned())
                }
                _ => None,
            };
            let index = target
                .and_then(|other| {
                    f.server_ids.iter().position(|s| s == &other).map(|pos| {
                        if relative_to.is_some_and(|(_, before)| before) {
                            pos
                        } else {
                            pos + 1
                        }
                    })
                })
                .unwrap_or(f.server_ids.len());
            f.server_ids.insert(index, server_id.to_owned());
            (
                index.checked_sub(1).map(|at| f.server_ids[at].clone()),
                f.server_ids.get(index + 1).cloned(),
            )
        };
        let (before_id, after_id) = match relative_to {
            Some((other, true)) => (Some(other), None),
            Some((other, false)) => (None, Some(other)),
            None => (next.as_deref(), prev.as_deref()),
        };
        self.place_in_server_order(server_id, before_id, after_id);
        Ok(())
    }

    /// Remove a server from every local folder. Returns the folder it left.
    pub fn remove_server_from_local_folders(&mut self, server_id: &str) -> Option<String> {
        let mut left = None;
        for id in self.ordered_folder_ids() {
            if left.is_none()
                && self
                    .folders
                    .get(&id)
                    .is_some_and(|f| f.server_ids.iter().any(|s| s == server_id))
            {
                left = Some(id);
            }
        }
        for f in self.folders.values_mut() {
            f.server_ids.retain(|s| s != server_id);
        }
        left
    }

    /// Move a folder before or after another folder in display order.
    pub fn move_folder_relative(
        &mut self,
        folder_id: &str,
        relative_to: &str,
        before: bool,
    ) -> Result<(), String> {
        if !self.folders.contains_key(folder_id) || !self.folders.contains_key(relative_to) {
            return Err("unknown folder".into());
        }
        if folder_id == relative_to {
            return Ok(());
        }
        let mut order = self.ordered_folder_ids();
        order.retain(|id| id != folder_id);
        let pos = order
            .iter()
            .position(|id| id == relative_to)
            .ok_or("unknown folder")?;
        order.insert(if before { pos } else { pos + 1 }, folder_id.to_owned());
        self.folder_order = order;
        Ok(())
    }

    /// Put a server before or after another server in the manual server order.
    pub fn move_server_relative(
        &mut self,
        all: &[String],
        server_id: &str,
        relative_to: &str,
        before: bool,
    ) {
        if server_id == relative_to {
            return;
        }
        let mut order = self.manual_server_ids(all);
        order.retain(|id| id != server_id);
        let Some(pos) = order.iter().position(|id| id == relative_to) else {
            return;
        };
        order.insert(if before { pos } else { pos + 1 }, server_id.to_owned());
        self.server_order = order;
        self.sync_folders_to_server_order();
    }

    /// Move a server up or down inside the folder that holds it.
    pub fn move_server_in_folder(&mut self, server_id: &str, delta: isize) -> Result<(), String> {
        let folder = self
            .folder_of_server(server_id)
            .ok_or("server is not in a folder")?;
        let (prev, next) = {
            let f = self.folders.get_mut(&folder).expect("found folder");
            dedupe(&mut f.server_ids);
            let Some(pos) = f.server_ids.iter().position(|s| s == server_id) else {
                return Ok(());
            };
            let last = f.server_ids.len().saturating_sub(1) as isize;
            let next = (pos as isize + delta).clamp(0, last) as usize;
            if next != pos {
                let id = f.server_ids.remove(pos);
                f.server_ids.insert(next, id);
            }
            (
                next.checked_sub(1).map(|at| f.server_ids[at].clone()),
                f.server_ids.get(next + 1).cloned(),
            )
        };
        self.place_in_server_order(server_id, next.as_deref(), prev.as_deref());
        Ok(())
    }

    /// Move a folder to a new position in `folder_order`.
    pub fn move_folder(&mut self, id: &str, new_index: usize) -> Result<(), String> {
        if !self.folders.contains_key(id) {
            return Err("unknown folder".to_string());
        }
        let mut order = self.ordered_folder_ids();
        let Some(pos) = order.iter().position(|x| x == id) else {
            return Err("unknown folder".to_string());
        };
        let moved = order.remove(pos);
        let index = new_index.min(order.len());
        order.insert(index, moved);
        self.folder_order = order;
        Ok(())
    }

    /// Sort folders alphabetically by name, keeping `folder_order` in sync.
    pub fn sort_folders_by_name(&mut self) {
        let mut ids = self.ordered_folder_ids();
        ids.sort_by(|a, b| {
            self.folders[a]
                .name
                .to_lowercase()
                .cmp(&self.folders[b].name.to_lowercase())
                .then_with(|| a.cmp(b))
        });
        self.folder_order = ids;
    }

    /// Sort servers alphabetically by name, as `(id, name)` pairs, into the
    /// manual server order and keep folder memberships in step.
    pub fn sort_servers_by_name(&mut self, servers: &[(String, String)]) {
        let mut ids: Vec<(String, String)> = Vec::new();
        for (id, name) in servers {
            if !ids.iter().any(|(known, _)| known == id) {
                ids.push((id.clone(), name.clone()));
            }
        }
        ids.sort_by(|a, b| {
            a.1.to_lowercase()
                .cmp(&b.1.to_lowercase())
                .then_with(|| a.0.cmp(&b.0))
        });
        self.server_order = ids.into_iter().map(|(id, _)| id).collect();
        self.sync_folders_to_server_order();
    }

    /// Sort DMs alphabetically by name, as `(id, name)` pairs, into the
    /// manual DM order.
    pub fn sort_dms_by_name(&mut self, dms: &[(String, String)]) {
        let mut ids: Vec<(String, String)> = Vec::new();
        for (id, name) in dms {
            if !ids.iter().any(|(known, _)| known == id) {
                ids.push((id.clone(), name.clone()));
            }
        }
        ids.sort_by(|a, b| {
            a.1.to_lowercase()
                .cmp(&b.1.to_lowercase())
                .then_with(|| a.0.cmp(&b.0))
        });
        self.dm_order = ids.into_iter().map(|(id, _)| id).collect();
    }

    /// Folders that contain the given server, in display order.
    pub fn folders_containing_server(&self, server_id: &str) -> Vec<String> {
        self.ordered_folder_ids()
            .into_iter()
            .filter(|id| {
                self.folders
                    .get(id)
                    .is_some_and(|f| f.server_ids.iter().any(|s| s == server_id))
            })
            .collect()
    }

    /// DM category ids sorted alphabetically by name.
    pub fn sorted_dm_category_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.dm_categories.keys().cloned().collect();
        ids.sort_by(|a, b| {
            self.dm_categories[a]
                .name
                .to_lowercase()
                .cmp(&self.dm_categories[b].name.to_lowercase())
        });
        ids
    }

    /// Pinned DM ids in the order they were pinned. Pins from a state saved
    /// before the order was recorded follow, in the map's order.
    pub fn dm_pin_order(&self) -> Vec<String> {
        let mut order: Vec<String> = Vec::new();
        for id in &self.dm_pin_order {
            if self.dm_pins.contains_key(id) && !order.contains(id) {
                order.push(id.clone());
            }
        }
        for id in self.dm_pins.keys() {
            if !order.contains(id) {
                order.push(id.clone());
            }
        }
        order
    }

    /// DM channel ids sorted: pinned first (in pin order), then the rest.
    pub fn sorted_dm_channel_ids(&self, all: &[String]) -> Vec<String> {
        let pinned = self.dm_pin_order();
        let mut rest: Vec<String> = all
            .iter()
            .filter(|c| !self.dm_pins.contains_key(*c))
            .cloned()
            .collect();
        rest.sort();
        rest.dedup();
        let mut sorted = pinned;
        sorted.extend(rest);
        sorted
    }

    /// `all` in the order `order` records: listed ids first in that order,
    /// then every other id in `all`'s order, without duplicates.
    fn in_order(order: &[String], all: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for id in order {
            if all.contains(id) && !out.contains(id) {
                out.push(id.clone());
            }
        }
        for id in all {
            if !out.contains(id) {
                out.push(id.clone());
            }
        }
        out
    }

    /// Server ids in manual order, including any server not moved yet.
    pub fn manual_server_ids(&self, all: &[String]) -> Vec<String> {
        Self::in_order(&self.server_order, all)
    }

    /// Move server `id` by `delta` places (-1 is up, 1 is down) in the
    /// manual order. The move stops at the ends.
    pub fn move_server(&mut self, all: &[String], id: &str, delta: isize) {
        let mut order = self.manual_server_ids(all);
        let Some(pos) = order.iter().position(|x| x == id) else {
            return;
        };
        let last = order.len().saturating_sub(1) as isize;
        let next = (pos as isize + delta).clamp(0, last) as usize;
        if next == pos {
            return;
        }
        let moved = order.remove(pos);
        order.insert(next, moved);
        self.server_order = order;
        self.sync_folders_to_server_order();
    }

    /// DM ids in manual order, including any DM not moved yet.
    pub fn manual_dm_ids(&self, all: &[String]) -> Vec<String> {
        Self::in_order(&self.dm_order, all)
    }

    /// Move DM `id` by `delta` places (-1 is up, 1 is down) in the manual
    /// order. The move stops at the ends.
    pub fn move_dm(&mut self, all: &[String], id: &str, delta: isize) {
        let mut order = self.manual_dm_ids(all);
        let Some(pos) = order.iter().position(|x| x == id) else {
            return;
        };
        let last = order.len().saturating_sub(1) as isize;
        let next = (pos as isize + delta).clamp(0, last) as usize;
        if next == pos {
            return;
        }
        let moved = order.remove(pos);
        order.insert(next, moved);
        self.dm_order = order;
    }

    /// Demo data: one folder with two servers, two pinned DMs and one DM
    /// category, so the consumers can be exercised.
    pub fn seed_demo(&mut self) {
        self.create_folder("demo".into(), "Demo Folder".into());
        let _ = self.add_server_to_folder("demo", "demo-srv-1".into());
        let _ = self.add_server_to_folder("demo", "demo-srv-2".into());
        self.pin_dm("demo-chan-1".into(), None);
        self.pin_dm("demo-chan-2".into(), None);
        self.create_dm_category("demo-cat".into(), "Demo".into());
        let _ = self.add_channel_to_category("demo-cat", "demo-chan-1".into());
    }

    /// Drop server ids that are no longer known (e.g. the account left the
    /// server) from every folder, so no ghost entries remain.
    pub fn prune_unknown_servers(&mut self, known: &[String]) {
        for f in self.folders.values_mut() {
            f.server_ids.retain(|s| known.contains(s));
            dedupe(&mut f.server_ids);
        }
        self.server_order.retain(|id| known.contains(id));
        dedupe(&mut self.server_order);
    }

    /// Drop pinned DMs and category channel ids that are no longer known,
    /// so no ghost entries remain.
    pub fn prune_unknown_dm_channels(&mut self, known: &[String]) {
        self.dm_pins.retain(|id, _| known.contains(id));
        self.dm_pin_order.retain(|id| known.contains(id));
        dedupe(&mut self.dm_pin_order);
        self.dm_order.retain(|id| known.contains(id));
        dedupe(&mut self.dm_order);
        for cat in self.dm_categories.values_mut() {
            cat.channel_ids.retain(|id| known.contains(id));
            dedupe(&mut cat.channel_ids);
        }
    }

    // --- Local channel pins ---
    pub fn pin_channel(&mut self, room_id: String) {
        if !self.channel_pins.contains(&room_id) {
            self.channel_pins.push(room_id);
        }
    }

    pub fn unpin_channel(&mut self, room_id: &str) {
        self.channel_pins.retain(|id| id != room_id);
    }

    pub fn is_channel_pinned(&self, room_id: &str) -> bool {
        self.channel_pins.iter().any(|id| id == room_id)
    }

    /// Move a pinned channel by `delta` places; stops at the ends.
    pub fn move_channel_pin(&mut self, room_id: &str, delta: isize) {
        let Some(pos) = self.channel_pins.iter().position(|id| id == room_id) else {
            return;
        };
        let last = self.channel_pins.len().saturating_sub(1) as isize;
        let next = (pos as isize + delta).clamp(0, last) as usize;
        if next != pos {
            let id = self.channel_pins.remove(pos);
            self.channel_pins.insert(next, id);
        }
    }

    /// Drop local channel pins whose room no longer exists.
    pub fn prune_unknown_channels(&mut self, known: &[String]) {
        self.channel_pins.retain(|id| known.contains(id));
    }

    // --- DM pins ---
    /// Move a pinned DM by `delta` places; stops at the ends.
    pub fn move_dm_pin(&mut self, channel_id: &str, delta: isize) {
        let mut order = self.dm_pin_order();
        let Some(pos) = order.iter().position(|id| id == channel_id) else {
            return;
        };
        let last = order.len().saturating_sub(1) as isize;
        let next = (pos as isize + delta).clamp(0, last) as usize;
        if next != pos {
            let id = order.remove(pos);
            order.insert(next, id);
        }
        self.dm_pin_order = order;
    }

    pub fn pin_dm(&mut self, channel_id: String, category: Option<String>) {
        let fresh = !self.dm_pins.contains_key(&channel_id);
        self.dm_pins.insert(
            channel_id.clone(),
            DmPin {
                channel_id: channel_id.clone(),
                category,
            },
        );
        if fresh {
            self.dm_pin_order.push(channel_id);
        }
    }

    pub fn unpin_dm(&mut self, channel_id: &str) {
        self.dm_pins.remove(channel_id);
        self.dm_pin_order.retain(|id| id != channel_id);
    }

    pub fn is_pinned(&self, channel_id: &str) -> bool {
        self.dm_pins.contains_key(channel_id)
    }

    // --- DM categories ---
    pub fn create_dm_category(&mut self, id: String, name: String) {
        let cat = DmCategory {
            id: id.clone(),
            name,
            channel_ids: vec![],
        };
        self.dm_categories.insert(id, cat);
    }

    pub fn delete_dm_category(&mut self, id: &str) {
        self.dm_categories.remove(id);
        for pin in self.dm_pins.values_mut() {
            if pin.category.as_deref() == Some(id) {
                pin.category = None;
            }
        }
    }

    pub fn add_channel_to_category(
        &mut self,
        category_id: &str,
        channel_id: String,
    ) -> Result<(), String> {
        let c = self
            .dm_categories
            .get_mut(category_id)
            .ok_or("unknown category")?;
        if !c.channel_ids.contains(&channel_id) {
            c.channel_ids.push(channel_id);
        }
        Ok(())
    }
}

/// Remove repeated ids from a list, keeping the first occurrence's place.
fn dedupe(ids: &mut Vec<String>) {
    let mut unique = Vec::with_capacity(ids.len());
    for id in ids.drain(..) {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }
    *ids = unique;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tmp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("dislarp-org-{}-{name}.json", std::process::id()))
    }

    #[test]
    fn folder_crud_persists() {
        let path = tmp_path("folder-crud");
        let _ = std::fs::remove_file(&path);
        {
            let mut s = OrganizationState::new();
            s.create_folder("f1".into(), "Work".into());
            s.add_server_to_folder("f1", "srv1".into()).unwrap();
            s.set_folder_open_mode("f1", FolderOpenMode::DedicatedSidebar)
                .unwrap();
            s.save(&path).unwrap();
        }
        let s = OrganizationState::load(&path);
        assert!(s.folders.contains_key("f1"));
        assert_eq!(s.folders["f1"].server_ids, vec!["srv1".to_string()]);
        assert_eq!(s.folders["f1"].open_mode, FolderOpenMode::DedicatedSidebar);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn delete_folder_removes() {
        let mut s = OrganizationState::new();
        s.create_folder("f1".into(), "Work".into());
        s.delete_folder("f1");
        assert!(!s.folders.contains_key("f1"));
        assert!(!s.folder_order.contains(&"f1".to_string()));
    }

    #[test]
    fn dm_pin_and_category() {
        let mut s = OrganizationState::new();
        s.pin_dm("ch1".into(), Some("cat1".into()));
        assert!(s.is_pinned("ch1"));
        s.create_dm_category("cat1".into(), "Friends".into());
        s.add_channel_to_category("cat1", "ch1".into()).unwrap();
        assert!(
            s.dm_categories["cat1"]
                .channel_ids
                .contains(&"ch1".to_string())
        );
        s.delete_dm_category("cat1");
        assert!(!s.dm_categories.contains_key("cat1"));
        // pin category cleared
        assert!(s.dm_pins["ch1"].category.is_none());
    }

    #[test]
    fn unpin_dm() {
        let mut s = OrganizationState::new();
        s.pin_dm("ch1".into(), None);
        s.unpin_dm("ch1");
        assert!(!s.is_pinned("ch1"));
    }

    #[test]
    fn move_and_sort_folders() {
        let mut s = OrganizationState::new();
        s.create_folder("b".into(), "Beta".into());
        s.create_folder("a".into(), "Alpha".into());
        s.sort_folders_by_name();
        assert_eq!(s.folder_order, vec!["a".to_string(), "b".to_string()]);
        s.move_folder("a", 1).unwrap();
        assert_eq!(s.folder_order, vec!["b".to_string(), "a".to_string()]);
    }

    #[test]
    fn folders_containing_server() {
        let mut s = OrganizationState::new();
        s.create_folder("f1".into(), "Work".into());
        s.add_server_to_folder("f1", "srv1".into()).unwrap();
        assert_eq!(s.folders_containing_server("srv1"), vec!["f1".to_string()]);
        assert!(s.folders_containing_server("nope").is_empty());
    }

    #[test]
    fn sorted_dm_category_ids() {
        let mut s = OrganizationState::new();
        s.create_dm_category("z".into(), "Zeta".into());
        s.create_dm_category("a".into(), "Alpha".into());
        assert_eq!(
            s.sorted_dm_category_ids(),
            vec!["a".to_string(), "z".to_string()]
        );
    }

    #[test]
    fn seed_demo_populates() {
        let mut s = OrganizationState::new();
        s.seed_demo();
        assert_eq!(s.folder_order, vec!["demo".to_string()]);
        let f = &s.folders["demo"];
        assert_eq!(f.name, "Demo Folder");
        assert_eq!(
            f.server_ids,
            vec!["demo-srv-1".to_string(), "demo-srv-2".to_string()]
        );
        assert_eq!(
            s.dm_pins.keys().cloned().collect::<Vec<_>>(),
            vec!["demo-chan-1".to_string(), "demo-chan-2".to_string()]
        );
        assert_eq!(s.dm_categories["demo-cat"].name, "Demo");
        assert_eq!(
            s.dm_categories["demo-cat"].channel_ids,
            vec!["demo-chan-1".to_string()]
        );
    }

    #[test]
    fn prune_unknown_servers_removes_ghosts() {
        let mut s = OrganizationState::new();
        s.create_folder("f1".into(), "Work".into());
        s.add_server_to_folder("f1", "srv1".into()).unwrap();
        s.add_server_to_folder("f1", "srv2".into()).unwrap();
        s.prune_unknown_servers(&["srv1".to_string()]);
        assert_eq!(s.folders["f1"].server_ids, vec!["srv1".to_string()]);
    }

    #[test]
    fn prune_unknown_dm_channels_removes_ghosts() {
        let mut s = OrganizationState::new();
        s.pin_dm("chan1".into(), None);
        s.pin_dm("chan2".into(), None);
        s.create_dm_category("c1".into(), "Cat".into());
        s.add_channel_to_category("c1", "chan2".into()).unwrap();
        s.prune_unknown_dm_channels(&["chan1".to_string()]);
        assert!(!s.dm_pins.contains_key("chan2"));
        assert!(s.dm_pins.contains_key("chan1"));
        assert!(s.dm_categories["c1"].channel_ids.is_empty());
    }

    #[test]
    fn pin_dm_persists() {
        let path = tmp_path("pin-dm");
        let _ = std::fs::remove_file(&path);
        {
            let mut s = OrganizationState::new();
            s.pin_dm("chan1".into(), None);
            s.save(&path).unwrap();
        }
        let s = OrganizationState::load(&path);
        assert!(s.is_pinned("chan1"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn pins_keep_the_order_they_were_pinned_in() {
        let mut s = OrganizationState::new();
        s.pin_dm("ch-b".into(), None);
        s.pin_dm("ch-a".into(), None);
        s.pin_dm("ch-c".into(), None);
        assert_eq!(
            s.dm_pin_order(),
            vec!["ch-b".to_string(), "ch-a".to_string(), "ch-c".to_string()]
        );
        let all: Vec<String> = ["ch-c", "ch-b", "ch-a", "ch-d"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assert_eq!(
            s.sorted_dm_channel_ids(&all),
            vec![
                "ch-b".to_string(),
                "ch-a".to_string(),
                "ch-c".to_string(),
                "ch-d".to_string()
            ]
        );
        // Unpinning removes it from the order; pinning it again adds it last.
        s.unpin_dm("ch-a");
        s.pin_dm("ch-a".into(), None);
        assert_eq!(
            s.dm_pin_order(),
            vec!["ch-b".to_string(), "ch-c".to_string(), "ch-a".to_string()]
        );
    }

    #[test]
    fn pin_order_persists() {
        let path = tmp_path("pin-order");
        let _ = std::fs::remove_file(&path);
        {
            let mut s = OrganizationState::new();
            s.pin_dm("ch-z".into(), None);
            s.pin_dm("ch-a".into(), None);
            s.save(&path).unwrap();
        }
        let s = OrganizationState::load(&path);
        assert_eq!(
            s.dm_pin_order(),
            vec!["ch-z".to_string(), "ch-a".to_string()]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn pins_from_before_the_order_was_recorded_still_come_first() {
        let mut s = OrganizationState::new();
        s.pin_dm("ch-b".into(), None);
        // A state file written by a version without `dm_pin_order`.
        s.dm_pin_order.clear();
        assert_eq!(s.dm_pin_order(), vec!["ch-b".to_string()]);
    }

    #[test]
    fn sort_mode_default_and_set() {
        let s = OrganizationState::new();
        assert_eq!(s.dm_sort, SortMode::Recent);
        assert_eq!(s.server_sort, SortMode::Recent);
        let mut s = OrganizationState::new();
        s.dm_sort = SortMode::Name;
        s.server_sort = SortMode::Unread;
        assert_eq!(s.dm_sort, SortMode::Name);
        assert_eq!(s.server_sort, SortMode::Unread);
    }

    #[test]
    fn manual_server_order_moves_and_keeps_other_ids() {
        let all: Vec<String> = ["a", "b", "c"].into_iter().map(str::to_string).collect();
        let mut s = OrganizationState::new();
        assert_eq!(s.manual_server_ids(&all), all);
        s.move_server(&all, "c", -1);
        assert_eq!(
            s.manual_server_ids(&all),
            vec!["a".to_string(), "c".to_string(), "b".to_string()]
        );
        s.move_server(&all, "a", 1);
        assert_eq!(
            s.manual_server_ids(&all),
            vec!["c".to_string(), "a".to_string(), "b".to_string()]
        );
        // Past the end it stays in place; unknown ids are ignored.
        s.move_server(&all, "b", 5);
        s.move_server(&all, "missing", -1);
        assert_eq!(
            s.manual_server_ids(&all),
            vec!["c".to_string(), "a".to_string(), "b".to_string()]
        );
        // A server not in the saved order comes after the recorded ones.
        let more: Vec<String> = ["d", "a", "c"].into_iter().map(str::to_string).collect();
        assert_eq!(
            s.manual_server_ids(&more),
            vec!["c".to_string(), "a".to_string(), "d".to_string()]
        );
    }

    #[test]
    fn manual_dm_order_moves_and_persists() {
        let path = tmp_path("dm-order");
        let _ = std::fs::remove_file(&path);
        let all: Vec<String> = ["ch1", "ch2", "ch3"]
            .into_iter()
            .map(str::to_string)
            .collect();
        {
            let mut s = OrganizationState::new();
            s.move_dm(&all, "ch2", -1);
            assert_eq!(
                s.manual_dm_ids(&all),
                vec!["ch2".to_string(), "ch1".to_string(), "ch3".to_string()]
            );
            s.save(&path).unwrap();
        }
        let s = OrganizationState::load(&path);
        assert_eq!(
            s.manual_dm_ids(&all),
            vec!["ch2".to_string(), "ch1".to_string(), "ch3".to_string()]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_missing_file_defaults() {
        let s = OrganizationState::load(std::path::Path::new("/tmp/nope-org.json"));
        assert!(s.folders.is_empty());
        assert!(s.dm_pins.is_empty());
    }

    #[test]
    fn local_folder_rename_color_and_validation() {
        let mut s = OrganizationState::new();
        s.create_folder("f1".into(), "Work".into());
        assert!(s.rename_folder("f1", "  Studio  ").is_ok());
        assert_eq!(s.folders["f1"].name, "Studio");
        assert!(s.rename_folder("f1", "   ").is_err());
        assert!(s.rename_folder("f1", &"x".repeat(65)).is_err());
        assert_eq!(s.folders["f1"].name, "Studio");
        assert!(s.rename_folder("missing", "x").is_err());
        assert!(s.set_folder_color("f1", Some(0xed4245)).is_ok());
        assert_eq!(s.folders["f1"].color, Some(0xed4245));
        assert!(s.set_folder_color("missing", None).is_err());
    }

    #[test]
    fn move_servers_in_out_and_within_folders_persists() {
        let path = tmp_path("local-moves");
        let _ = std::fs::remove_file(&path);
        {
            let mut s = OrganizationState::new();
            s.create_folder("a".into(), "Alpha".into());
            s.create_folder("b".into(), "Beta".into());
            s.move_server_to_folder("a", "s1", None).unwrap();
            s.move_server_to_folder("a", "s3", None).unwrap();
            s.move_server_to_folder("a", "s2", Some(("s3", true)))
                .unwrap();
            assert_eq!(s.folders["a"].server_ids, vec!["s1", "s2", "s3"]);
            s.move_server_in_folder("s3", -1).unwrap();
            assert_eq!(s.folders["a"].server_ids, vec!["s1", "s3", "s2"]);
            // Moving to another folder removes the old membership.
            s.move_server_to_folder("b", "s3", None).unwrap();
            assert_eq!(s.folders["a"].server_ids, vec!["s1", "s2"]);
            assert_eq!(s.folders["b"].server_ids, vec!["s3"]);
            assert_eq!(s.folder_of_server("s3").as_deref(), Some("b"));
            // Unknown targets fail cleanly and leave memberships unchanged.
            assert!(s.move_server_to_folder("missing", "s1", None).is_err());
            assert_eq!(
                s.remove_server_from_local_folders("s3").as_deref(),
                Some("b")
            );
            assert!(s.folders["b"].server_ids.is_empty());
            s.save(&path).unwrap();
        }
        let s = OrganizationState::load(&path);
        assert_eq!(s.folders["a"].server_ids, vec!["s1", "s2"]);
        assert_eq!(s.folder_of_server("s2").as_deref(), Some("a"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn reorder_folders_and_servers_relative() {
        let mut s = OrganizationState::new();
        for id in ["a", "b", "c"] {
            s.create_folder(id.into(), id.to_uppercase());
        }
        s.move_folder_relative("c", "a", true).unwrap();
        assert_eq!(s.folder_order, vec!["c", "a", "b"]);
        s.move_folder_relative("c", "b", false).unwrap();
        assert_eq!(s.folder_order, vec!["a", "b", "c"]);
        assert!(s.move_folder_relative("c", "missing", true).is_err());
        assert!(s.move_folder_relative("c", "c", true).is_ok());
        let all: Vec<String> = ["s1", "s2", "s3"].into_iter().map(str::to_string).collect();
        s.move_server_relative(&all, "s3", "s1", true);
        assert_eq!(s.manual_server_ids(&all), vec!["s3", "s1", "s2"]);
        s.move_server_relative(&all, "s3", "missing", true);
        assert_eq!(s.manual_server_ids(&all), vec!["s3", "s1", "s2"]);
    }

    #[test]
    fn local_channel_and_dm_pin_order_and_pruning() {
        let path = tmp_path("pins");
        let _ = std::fs::remove_file(&path);
        {
            let mut s = OrganizationState::new();
            s.pin_channel("r1".into());
            s.pin_channel("r2".into());
            s.pin_channel("r1".into());
            assert_eq!(s.channel_pins, vec!["r1", "r2"]);
            s.move_channel_pin("r2", -1);
            assert_eq!(s.channel_pins, vec!["r2", "r1"]);
            s.move_channel_pin("r1", 5);
            assert_eq!(s.channel_pins, vec!["r2", "r1"]);
            assert!(s.is_channel_pinned("r1"));
            s.pin_dm("d1".into(), None);
            s.pin_dm("d2".into(), None);
            s.move_dm_pin("d2", -1);
            assert_eq!(s.dm_pin_order(), vec!["d2", "d1"]);
            s.unpin_channel("r1");
            s.unpin_dm("d1");
            assert!(!s.is_channel_pinned("r1"));
            assert_eq!(s.dm_pin_order(), vec!["d2"]);
            s.pin_channel("r1".into());
            s.pin_channel("r9".into());
            s.pin_dm("d9".into(), None);
            s.prune_unknown_channels(&["r1".into(), "d2".into()]);
            assert_eq!(s.channel_pins, vec!["r1"]);
            s.prune_unknown_dm_channels(&["r1".into(), "d2".into()]);
            assert_eq!(s.dm_pin_order(), vec!["d2"]);
            s.save(&path).unwrap();
        }
        let s = OrganizationState::load(&path);
        assert_eq!(s.channel_pins, vec!["r1"]);
        assert_eq!(s.dm_pin_order(), vec!["d2"]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn normalize_repairs_duplicate_and_missing_ids() {
        let mut s = OrganizationState::new();
        s.create_folder("a".into(), "Alpha".into());
        s.create_folder("b".into(), "Beta".into());
        s.folders.get_mut("a").unwrap().server_ids = vec!["s1".into(), "s1".into()];
        s.folder_order = vec!["stale".into(), "b".into(), "b".into()];
        s.server_order = vec!["s1".into(), "s1".into(), "s2".into()];
        s.dm_order = vec!["d1".into(), "d1".into()];
        s.dm_pin_order = vec!["p1".into(), "p1".into(), "gone".into()];
        s.pin_dm("p1".into(), None);
        s.normalize();
        assert_eq!(s.folder_order, vec!["b", "a"]);
        assert_eq!(s.folders["a"].server_ids, vec!["s1"]);
        assert_eq!(s.server_order, vec!["s1", "s2"]);
        assert_eq!(s.dm_order, vec!["d1"]);
        assert_eq!(s.dm_pin_order, vec!["p1"]);
        // Every folder is reachable even if folder_order left it out.
        assert_eq!(s.folder_of_server("s1").as_deref(), Some("a"));
        assert_eq!(s.ordered_folder_ids(), vec!["b", "a"]);
    }

    #[test]
    fn folder_move_errors_do_not_destroy_the_order() {
        let mut s = OrganizationState::new();
        for id in ["a", "b", "c"] {
            s.create_folder(id.into(), id.to_uppercase());
        }
        s.folder_order = vec!["a".into(), "b".into()];
        // "c" is missing from folder_order; moving relative to it must work.
        s.move_folder_relative("a", "c", false).unwrap();
        assert_eq!(s.folder_order, vec!["b", "c", "a"]);
        assert!(s.move_folder_relative("a", "missing", true).is_err());
        assert_eq!(s.folder_order, vec!["b", "c", "a"]);
        s.folder_order = vec!["a".into(), "a".into(), "stale".into()];
        s.move_folder("b", 0).unwrap();
        assert_eq!(s.folder_order, vec!["b", "a", "c"]);
    }

    #[test]
    fn folder_membership_is_unique_and_relative_moves_are_exact() {
        let mut s = OrganizationState::new();
        s.create_folder("a".into(), "Alpha".into());
        s.create_folder("b".into(), "Beta".into());
        s.add_server_to_folder("a", "s1".into()).unwrap();
        s.add_server_to_folder("a", "s2".into()).unwrap();
        // Adding to another folder moves it rather than duplicating it.
        s.add_server_to_folder("b", "s1".into()).unwrap();
        assert_eq!(s.folders["a"].server_ids, vec!["s2"]);
        assert_eq!(s.folders["b"].server_ids, vec!["s1"]);
        s.add_server_to_folder("b", "s1".into()).unwrap();
        assert_eq!(s.folders["b"].server_ids, vec!["s1"]);
        s.move_server_to_folder("b", "s3", None).unwrap();
        s.move_server_to_folder("b", "s4", None).unwrap();
        s.move_server_to_folder("b", "s5", Some(("s3", true)))
            .unwrap();
        s.move_server_to_folder("b", "s6", Some(("s4", false)))
            .unwrap();
        assert_eq!(
            s.folders["b"].server_ids,
            vec!["s1", "s5", "s3", "s4", "s6"]
        );
        // Dropping a server on itself leaves its place alone.
        s.move_server_to_folder("b", "s3", Some(("s3", true)))
            .unwrap();
        assert_eq!(
            s.folders["b"].server_ids,
            vec!["s1", "s5", "s3", "s4", "s6"]
        );
        // A relative target in another folder is ignored (append).
        s.move_server_to_folder("a", "s7", Some(("s3", true)))
            .unwrap();
        assert_eq!(s.folders["a"].server_ids, vec!["s2", "s7"]);
        // Missing folder members during removal do not panic.
        s.folder_order = vec!["stale".into(), "b".into()];
        assert_eq!(
            s.remove_server_from_local_folders("s3").as_deref(),
            Some("b")
        );
    }

    #[test]
    fn server_sorting_by_name_syncs_folder_members_and_persists() {
        let path = tmp_path("server-name-sort");
        let _ = std::fs::remove_file(&path);
        let servers: Vec<(String, String)> = [("s3", "Charlie"), ("s1", "alpha"), ("s2", "Bravo")]
            .into_iter()
            .map(|(id, name)| (id.to_owned(), name.to_owned()))
            .collect();
        {
            let mut s = OrganizationState::new();
            s.create_folder("f".into(), "Work".into());
            s.move_server_to_folder("f", "s3", None).unwrap();
            s.move_server_to_folder("f", "s1", None).unwrap();
            s.move_server_to_folder("f", "s2", None).unwrap();
            s.sort_servers_by_name(&servers);
            assert_eq!(
                s.server_order,
                vec!["s1".to_string(), "s2".to_string(), "s3".to_string()]
            );
            assert_eq!(s.folders["f"].server_ids, vec!["s1", "s2", "s3"]);
            s.server_sort = SortMode::Name;
            s.save(&path).unwrap();
        }
        let s = OrganizationState::load(&path);
        assert_eq!(s.server_sort, SortMode::Name);
        assert_eq!(
            s.manual_server_ids(&["s1".into(), "s2".into(), "s3".into()]),
            vec!["s1", "s2", "s3"]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn dm_sorting_by_name_persists_and_moves_stay_manual() {
        let path = tmp_path("dm-name-sort");
        let _ = std::fs::remove_file(&path);
        let dms: Vec<(String, String)> = [("d3", "Zed"), ("d1", "alice"), ("d2", "Bob")]
            .into_iter()
            .map(|(id, name)| (id.to_owned(), name.to_owned()))
            .collect();
        {
            let mut s = OrganizationState::new();
            s.sort_dms_by_name(&dms);
            assert_eq!(s.dm_order, vec!["d1", "d2", "d3"]);
            let all: Vec<String> = vec!["d3".into(), "d1".into(), "d2".into()];
            s.move_dm(&all, "d3", -1);
            assert_eq!(s.manual_dm_ids(&all), vec!["d1", "d3", "d2"]);
            s.dm_sort = SortMode::Manual;
            s.save(&path).unwrap();
        }
        let s = OrganizationState::load(&path);
        assert_eq!(s.dm_sort, SortMode::Manual);
        assert_eq!(s.dm_order, vec!["d1", "d3", "d2"]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn manual_server_moves_in_folder_and_pruning_are_edge_safe() {
        let mut s = OrganizationState::new();
        s.create_folder("f".into(), "Work".into());
        for id in ["s1", "s2", "s3"] {
            s.add_server_to_folder("f", id.into()).unwrap();
        }
        // Clamped at both ends.
        s.move_server_in_folder("s1", -1).unwrap();
        assert_eq!(s.folders["f"].server_ids, vec!["s1", "s2", "s3"]);
        s.move_server_in_folder("s3", 9).unwrap();
        assert_eq!(s.folders["f"].server_ids, vec!["s1", "s2", "s3"]);
        s.move_server_in_folder("s3", -1).unwrap();
        assert_eq!(s.folders["f"].server_ids, vec!["s1", "s3", "s2"]);
        assert!(s.move_server_in_folder("missing", -1).is_err());
        // A non-empty global order keeps nested positions in step.
        let all: Vec<String> = ["s1", "s2", "s3"].into_iter().map(str::to_string).collect();
        s.move_server(&all, "s3", -2);
        assert_eq!(s.folders["f"].server_ids, vec!["s3", "s1", "s2"]);
        s.prune_unknown_servers(&["s1".into(), "s2".into()]);
        assert_eq!(s.folders["f"].server_ids, vec!["s1", "s2"]);
        assert_eq!(s.server_order, vec!["s1", "s2"]);
    }
}
