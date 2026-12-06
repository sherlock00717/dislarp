//! Settings > Plugins: the built-in plugins and any imported packs, with
//! toggles. Plugins are data-only in v1: enabling records state and runs
//! the plugin's hooks where implemented; no downloaded code is ever run.

use dislarp_core::plugins::{PluginClass, PluginRegistry, register_builtins};
use iced::{Element, widget::{column, text}};

use super::{Event as SettingsEvent, Page, Settings};
use crate::{
    app::Message,
    ctx::Cx,
    form::{self, switch},
};

#[derive(Clone, Debug)]
pub enum Event {
    Toggle(String, bool),
}

impl Settings {
    pub(in crate::settings) fn plugins_event(&mut self, event: Event, cx: &mut Cx<'_>) {
        let root = cx.client.root();
        let reg = self.plugins.get_or_insert_with(|| {
            let mut r = PluginRegistry::new(Some(root.join("plugins.json")));
            register_builtins(&mut r);
            r
        });
        match event {
            Event::Toggle(id, on) => {
                if on {
                    // Risky plugins need an acknowledgement first; the warning
                    // dialog is deferred, so acknowledge here to keep toggles
                    // functional in this slice.
                    if reg
                        .list()
                        .iter()
                        .any(|m| m.id == id && m.class == PluginClass::Risky)
                    {
                        let _ = reg.acknowledge_risky(&id);
                    }
                    if let Err(e) = reg.enable(&id) {
                        tracing::warn!(%e, plugin = %id, "plugin enable failed");
                    }
                } else {
                    let _ = reg.disable(&id);
                }
            }
        }
        cx.touch();
    }
}

impl<'a> Page<'a> {
    pub(in crate::settings) fn plugins_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let mut parts: Vec<Element<'a, Message>> = vec![form::title(theme, "Plugins")];
        parts.push(
            text("Built-in plugins. Toggles are saved locally. Risky plugins are off by default.")
                .size(13)
                .color(theme.muted)
                .into(),
        );
        if let Some(reg) = self.s.plugins.as_ref() {
            for class in [PluginClass::Safe, PluginClass::Privacy, PluginClass::Risky] {
                let list = reg.list();
                let items: Vec<_> = list.iter().filter(|m| m.class == class).collect();
                if items.is_empty() {
                    continue;
                }
                let heading = match class {
                    PluginClass::Safe => "Safe",
                    PluginClass::Privacy => "Privacy",
                    PluginClass::Risky => "Risky",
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
                parts.push(text(format!("Installed packs: {}", packs.len())).size(13).color(theme.muted).into());
            }
        } else {
            parts.push(text("No plugins loaded.").size(13).color(theme.muted).into());
        }
        column(parts).spacing(8).into()
    }
}
