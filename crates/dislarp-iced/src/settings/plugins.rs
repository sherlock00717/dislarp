//! Settings > Plugins: the built-in plugins and any imported packs, with
//! toggles. Plugins are data-only in v1: enabling records state and runs
//! the plugin's hooks where implemented; no downloaded code is ever run.
//!
//! Imported packs are untrusted data: they go through a preview + confirm
//! step before install, and are limited to theme/keybind content (Ui
//! permission) only.

use dislarp_core::plugins::{
    PluginClass, PluginRegistry, register_builtins, MAX_PACK_BYTES,
    sanitize_field,
};
use iced::{
    Element, Task,
    widget::{button, column, row, text, text_input},
};

use super::{Event as SettingsEvent, Page, Settings};
use crate::{
    app::Message,
    ctx::Cx,
    form::{self, switch},
};

#[derive(Clone, Debug)]
pub enum Event {
    Toggle(String, bool),
    ImportFile,
    FileChosen(Option<String>),
    ImportPath(String),
    LoadPath,
    ImportPaste(String),
    PreviewConfirm,
    PreviewCancel,
    RemovePack(String),
}

impl Settings {
    pub(in crate::settings) fn plugins_event(
        &mut self,
        event: Event,
        cx: &mut Cx<'_>,
    ) -> Task<Message> {
        let root = cx.client.root();
        let reg = self.plugins.get_or_insert_with(|| {
            let mut r = PluginRegistry::new(Some(root.join("plugins.json")));
            register_builtins(&mut r);
            r.restore_packs();
            r
        });
        match event {
            Event::Toggle(id, on) => {
                if on {
                    if reg.list().iter().any(|m| m.id == id && m.class == PluginClass::Risky) {
                        tracing::warn!(plugin = %id, "risky plugin blocked until Slice 9");
                        self.plugin_import_error =
                            Some(format!("'{}' is a Risky plugin and is disabled until Slice 9.", id));
                    } else if let Err(e) = reg.enable(&id) {
                        tracing::warn!(%e, plugin = %id, "plugin enable failed");
                        self.plugin_import_error = Some(e);
                    }
                } else if let Err(e) = reg.disable(&id) {
                    tracing::warn!(%e, plugin = %id, "plugin disable failed");
                }
            }
            Event::ImportFile => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose a plugin pack")
                            .pick_file()
                            .await
                            .map(|f| f.path().to_string_lossy().into_owned())
                    },
                    |path| {
                        crate::app::settings(SettingsEvent::Plugins(Event::FileChosen(path)))
                    },
                );
            }
            Event::FileChosen(path) => {
                if let Some(p) = path {
                    self.plugin_path = p;
                    self.try_preview_path();
                }
            }
            Event::ImportPath(p) => {
                self.plugin_path = p;
            }
            Event::LoadPath => {
                self.try_preview_path();
            }
            Event::ImportPaste(s) => {
                self.plugin_paste = s;
                self.try_preview_paste();
            }
            Event::PreviewConfirm => {
                if let Some(pack) = self.plugin_preview.take() {
                    if let Err(e) = reg.register_pack(pack) {
                        self.plugin_import_error = Some(e);
                    } else {
                        self.plugin_import_error = None;
                        self.plugin_paste.clear();
                    }
                }
            }
            Event::PreviewCancel => {
                self.plugin_preview = None;
                self.plugin_import_error = None;
            }
            Event::RemovePack(id) => {
                if let Err(e) = reg.unregister_pack(&id) {
                    self.plugin_import_error = Some(e);
                } else {
                    self.plugin_import_error = None;
                }
            }
        }
        cx.touch();
        Task::none()
    }

    fn try_preview_path(&mut self) {
        let path = self.plugin_path.clone();
        if path.trim().is_empty() {
            return;
        }
        match std::fs::read_to_string(&path) {
            Ok(json) => self.set_preview_from_json(&json),
            Err(e) => {
                self.plugin_preview = None;
                self.plugin_import_error = Some(format!("could not read file: {e}"));
            }
        }
    }

    fn try_preview_paste(&mut self) {
        let json = self.plugin_paste.clone();
        if json.trim().is_empty() {
            return;
        }
        self.set_preview_from_json(&json);
    }

    fn set_preview_from_json(&mut self, json: &str) {
        if json.len() > MAX_PACK_BYTES {
            self.plugin_preview = None;
            self.plugin_import_error = Some(format!(
                "plugin pack too large: {} bytes (max {})",
                json.len(),
                MAX_PACK_BYTES
            ));
            return;
        }
        match dislarp_core::plugins::parse_plugin_pack_str(json) {
            Ok(pack) => {
                self.plugin_preview = Some(pack);
                self.plugin_import_error = None;
            }
            Err(e) => {
                self.plugin_preview = None;
                self.plugin_import_error = Some(e);
            }
        }
    }
}

impl<'a> Page<'a> {
    pub(in crate::settings) fn plugins_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let mut parts: Vec<Element<'a, Message>> = vec![form::title(theme, "Plugins")];
        parts.push(
            text("Built-in plugins and imported data-only packs. Toggles are saved locally. Risky plugins are disabled until Slice 9.")
                .size(13)
                .color(theme.muted)
                .into(),
        );

        // Import section
        parts.push(text("Import a pack").size(14).color(theme.text).into());
        parts.push(
            row![
                button(text("Choose file…").size(12))
                    .on_press(crate::app::settings(SettingsEvent::Plugins(Event::ImportFile))),
                form::field(theme, "plugin-path", "File path", &self.s.plugin_path)
                    .on_input(|v| crate::app::settings(SettingsEvent::Plugins(Event::ImportPath(v))))
                    .width(iced::Length::Fill),
                button(text("Load").size(12))
                    .on_press(crate::app::settings(SettingsEvent::Plugins(Event::LoadPath))),
            ]
            .spacing(6)
            .into(),
        );
        parts.push(
            text("Or paste pack JSON:")
                .size(12)
                .color(theme.muted)
                .into(),
        );
        parts.push(
            text_input("Paste pack JSON here…", &self.s.plugin_paste)
                .on_input(|v| crate::app::settings(SettingsEvent::Plugins(Event::ImportPaste(v))))
                .padding(6)
                .into(),
        );

        if let Some(err) = &self.s.plugin_import_error {
            parts.push(text(err.clone()).size(12).color(theme.danger_text).into());
        }

        // Preview card
        if let Some(pack) = &self.s.plugin_preview {
            parts.push(text("Preview").size(14).color(theme.text).into());
            let name = sanitize_field(&pack.name, 128);
            let author = pack.author.clone().map(|a| sanitize_field(&a, 128));
            let desc = pack.description.clone().map(|d| sanitize_field(&d, 512));
            let ver = sanitize_field(&pack.version, 32);
            let sha = pack.sha256.clone().unwrap_or_else(|| "—".to_string());
            parts.push(text(format!("Name: {}", name)).size(13).color(theme.text).into());
            parts.push(text(format!("Author: {}", author.unwrap_or_else(|| "—".to_string()))).size(13).color(theme.text).into());
            parts.push(text(format!("Version: {}", ver)).size(13).color(theme.text).into());
            if let Some(d) = desc {
                parts.push(text(format!("Description: {}", d)).size(13).color(theme.text).into());
            }
            parts.push(text(format!("SHA-256: {}", sha)).size(12).color(theme.muted).into());
            parts.push(text("Plugins:").size(13).color(theme.text).into());
            for m in &pack.plugins {
                let perms: Vec<String> = m.permissions.iter().map(|p| format!("{:?}", p)).collect();
                parts.push(
                    text(format!(
                        "  - {} (v{}, Pack) permissions: {}",
                        sanitize_field(&m.name, 128),
                        sanitize_field(&m.version, 32),
                        if perms.is_empty() { "none".to_string() } else { perms.join(", ") }
                    ))
                    .size(12)
                    .color(theme.muted)
                    .into(),
                );
            }
            parts.push(
                row![
                    button(text("Install").size(12))
                        .on_press(crate::app::settings(SettingsEvent::Plugins(Event::PreviewConfirm))),
                    button(text("Cancel").size(12))
                        .on_press(crate::app::settings(SettingsEvent::Plugins(Event::PreviewCancel))),
                ]
                .spacing(6)
                .into(),
            );
        }

        if let Some(reg) = self.s.plugins.as_ref() {
            for class in [PluginClass::Safe, PluginClass::Privacy, PluginClass::Risky, PluginClass::Pack] {
                let list = reg.list();
                let items: Vec<_> = list.iter().filter(|m| m.class == class).collect();
                if items.is_empty() {
                    continue;
                }
                let heading = match class {
                    PluginClass::Safe => "Safe",
                    PluginClass::Privacy => "Privacy",
                    PluginClass::Risky => "Risky",
                    PluginClass::Pack => "Pack",
                };
                parts.push(text(heading).size(14).color(theme.text).into());
                for m in items {
                    let on = reg.is_enabled(&m.id);
                    let perms: Vec<String> = m.permissions.iter().map(|p| format!("{:?}", p)).collect();
                    let desc = format!(
                        "v{} · {} · permissions: {}",
                        m.version,
                        heading,
                        if perms.is_empty() {
                            "none".to_string()
                        } else {
                            perms.join(", ")
                        }
                    );
                    parts.push(
                        switch(
                            m.name.clone(),
                            on,
                            Some(crate::app::settings(SettingsEvent::Plugins(Event::Toggle(
                                m.id.clone(),
                                !on,
                            )))),
                        )
                        .description(desc)
                        .view(self.cx.look),
                    );
                }
            }
            let packs = reg.packs();
            if !packs.is_empty() {
                parts.push(text("Installed packs").size(14).color(theme.text).into());
                for p in packs {
                    parts.push(
                        row![
                            text(format!("{} v{} ({})", p.name, p.version, p.id)).size(13).color(theme.text),
                            button(text("Remove").size(12))
                                .on_press(crate::app::settings(SettingsEvent::Plugins(Event::RemovePack(p.id.clone())))),
                        ]
                        .spacing(6)
                        .into(),
                    );
                }
            }
        } else {
            parts.push(text("No plugins loaded.").size(13).color(theme.muted).into());
        }

        column(parts).spacing(8).into()
    }
}
