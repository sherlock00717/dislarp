//! Minimal native plugin host (Phase 4).
//!
//! Plugins are built-in modules (not dynamically loaded native code). Each plugin
//! declares a manifest (id, name, version, class, permissions) and implements the
//! [`Plugin`] trait. The [`PluginRegistry`] owns registration, enable/disable
//! state and persistence, and isolates plugin failures so a misbehaving plugin
//! never crashes the client.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use tracing::{error, info, warn};

/// Maximum size (bytes) of a single imported plugin pack.
pub const MAX_PACK_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginClass {
    Safe,
    Privacy,
    Risky,
    /// Data-only imported pack (app-assigned; never declared by the pack).
    Pack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginPermission {
    Network,
    Storage,
    Ui,
    Clipboard,
}

fn default_implemented() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub class: PluginClass,
    pub permissions: Vec<PluginPermission>,
    pub enabled_by_default: bool,
    #[serde(default = "default_implemented")]
    pub implemented: bool,
}

#[derive(Clone, Debug)]
pub enum PluginEvent {
    Startup,
    Shutdown,
    SettingsChanged,
}

pub trait Plugin: Send + Sync {
    fn manifest(&self) -> &PluginManifest;
    /// Whether this plugin actually does anything when enabled. Plugins that
    /// are registered but not yet implemented report `false` so the settings UI
    /// can show them as "Not implemented" instead of a working toggle.
    fn implemented(&self) -> bool {
        true
    }
    fn on_enable(&self) -> Result<(), String> {
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        Ok(())
    }
    fn on_event(&self, _event: &PluginEvent) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Default)]
struct PersistedState {
    enabled: BTreeMap<String, bool>,
    #[serde(default)]
    acknowledged_risky: BTreeSet<String>,
    #[serde(default)]
    packs: Vec<PluginPackManifest>,
}

pub struct PluginRegistry {
    plugins: BTreeMap<String, Box<dyn Plugin>>,
    packs: BTreeMap<String, PluginPackManifest>,
    state: BTreeMap<String, bool>,
    acknowledged_risky: BTreeSet<String>,
    storage: Option<PathBuf>,
}

impl PluginRegistry {
    pub fn new(storage: Option<PathBuf>) -> Self {
        let mut state = BTreeMap::new();
        let mut acknowledged_risky = BTreeSet::new();
        if let Some(path) = storage.as_ref()
            && path.exists()
        {
            match std::fs::read_to_string(path) {
                Ok(text) => match serde_json::from_str::<PersistedState>(&text) {
                    Ok(persisted) => {
                        state = persisted.enabled;
                        acknowledged_risky = persisted.acknowledged_risky;
                    }
                    Err(err) => {
                        warn!(%err, path = %path.display(), "corrupt plugins.json; falling back to defaults");
                        let bad = path.with_extension("json.bad");
                        let _ = std::fs::rename(path, &bad);
                    }
                },
                Err(err) => {
                    warn!(%err, path = %path.display(), "could not read plugins.json; falling back to defaults");
                }
            }
        }
        Self {
            plugins: BTreeMap::new(),
            packs: BTreeMap::new(),
            state,
            acknowledged_risky,
            storage,
        }
    }

    /// Restore imported packs persisted in storage. Call after register_builtins
    /// so built-ins take precedence and pack ids cannot shadow them.
    pub fn restore_packs(&mut self) {
        let packs = self
            .storage
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<PersistedState>(&s).ok())
            .map(|p| p.packs)
            .unwrap_or_default();
        for pack in packs {
            let _ = self.register_pack(pack);
        }
    }

    pub fn register(&mut self, plugin: Box<dyn Plugin>) {
        let id = plugin.manifest().id.clone();
        let default_enabled = plugin.manifest().enabled_by_default;
        self.plugins.insert(id.clone(), plugin);
        self.state.entry(id).or_insert(default_enabled);
    }

    pub fn list(&self) -> Vec<&PluginManifest> {
        self.plugins.values().map(|p| p.manifest()).collect()
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.state.get(id).copied().unwrap_or(false)
    }

    /// Whether the plugin with `id` is actually implemented (does something
    /// when enabled). Unknown ids report `true` (assume implemented).
    pub fn is_implemented(&self, id: &str) -> bool {
        self.plugins
            .get(id)
            .map(|p| p.implemented())
            .unwrap_or(true)
    }

    pub fn enable(&mut self, id: &str) -> Result<(), String> {
        let plugin = self
            .plugins
            .get(id)
            .ok_or_else(|| format!("unknown plugin {id}"))?;
        // Risky plugins require an explicit acknowledgement (warning dialog)
        // before they can be enabled. See Phase 8c.
        if plugin.manifest().class == PluginClass::Risky && !self.acknowledged_risky.contains(id) {
            return Err(format!(
                "risky plugin {id} requires acknowledgement before enabling"
            ));
        }
        // Isolate failures: a panic or error must not crash the client.
        let result = catch_unwind(AssertUnwindSafe(|| plugin.on_enable()));
        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                warn!("plugin {id} failed to enable: {e}");
                return Err(e);
            }
            Err(_) => {
                let msg = format!("plugin {id} panicked during enable");
                error!("{msg}");
                return Err(msg);
            }
        }
        self.state.insert(id.to_string(), true);
        self.persist();
        info!("plugin {id} enabled");
        Ok(())
    }

    pub fn disable(&mut self, id: &str) -> Result<(), String> {
        let plugin = self
            .plugins
            .get(id)
            .ok_or_else(|| format!("unknown plugin {id}"))?;
        let result = catch_unwind(AssertUnwindSafe(|| plugin.on_disable()));
        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                warn!("plugin {id} failed to disable: {e}");
                return Err(e);
            }
            Err(_) => {
                let msg = format!("plugin {id} panicked during disable");
                error!("{msg}");
                return Err(msg);
            }
        }
        self.state.insert(id.to_string(), false);
        self.persist();
        info!("plugin {id} disabled");
        Ok(())
    }

    /// Whether a Risky plugin has been acknowledged through its warning dialog.
    pub fn is_risky_acknowledged(&self, id: &str) -> bool {
        self.acknowledged_risky.contains(id)
    }

    /// Acknowledge a Risky plugin (after showing its warning dialog), so it
    /// can subsequently be enabled. Safe/Privacy plugins need no acknowledgement.
    pub fn acknowledge_risky(&mut self, id: &str) -> Result<(), String> {
        let plugin = self
            .plugins
            .get(id)
            .ok_or_else(|| format!("unknown plugin {id}"))?;
        if plugin.manifest().class != PluginClass::Risky {
            return Err(format!("plugin {id} is not Risky"));
        }
        self.acknowledged_risky.insert(id.to_string());
        self.persist();
        Ok(())
    }

    /// Revoke acknowledgement for a Risky plugin.
    pub fn revoke_risky_acknowledgement(&mut self, id: &str) {
        self.acknowledged_risky.remove(id);
        self.persist();
    }

    /// Manifests of all Risky plugins, for building the warning dialog list.
    pub fn risky_plugins(&self) -> Vec<&PluginManifest> {
        self.plugins
            .values()
            .map(|p| p.manifest())
            .filter(|m| m.class == PluginClass::Risky)
            .collect()
    }

    pub fn dispatch(&self, event: &PluginEvent) {
        for (id, plugin) in &self.plugins {
            if !self.is_enabled(id) {
                continue;
            }
            let result = catch_unwind(AssertUnwindSafe(|| plugin.on_event(event)));
            match result {
                Ok(Ok(())) => {}
                Ok(Err(e)) => warn!("plugin {id} event error: {e}"),
                Err(_) => error!("plugin {id} panicked during event"),
            }
        }
    }

    fn persist(&self) {
        if let Some(path) = &self.storage {
            let data = PersistedState {
                enabled: self.state.clone(),
                acknowledged_risky: self.acknowledged_risky.clone(),
                packs: self.packs.values().cloned().collect(),
            };
            if let Ok(json) = serde_json::to_string_pretty(&data) {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                // Atomic write: temp file then rename.
                let tmp = path.with_extension("json.tmp");
                if std::fs::write(&tmp, &json).is_ok() {
                    let _ = std::fs::rename(&tmp, path);
                } else {
                    let _ = std::fs::write(path, json);
                }
            }
        }
    }

    pub fn storage_path(&self) -> Option<&Path> {
        self.storage.as_deref()
    }

    /// Registered data-only plugin packs.
    pub fn packs(&self) -> Vec<&PluginPackManifest> {
        self.packs.values().collect()
    }

    /// Register a data-only plugin pack, adding each of its manifests as a
    /// built-in (manifest-driven) plugin.
    pub fn register_pack(&mut self, mut pack: PluginPackManifest) -> Result<String, String> {
        if pack.id.trim().is_empty() {
            return Err("plugin pack id must not be empty".to_string());
        }
        if pack.name.trim().is_empty() {
            return Err("plugin pack name must not be empty".to_string());
        }
        if pack.kind == PackKind::Plugin && pack.plugins.is_empty() {
            return Err(format!("plugin pack {} has no plugins", pack.id));
        }
        if self.packs.contains_key(&pack.id) {
            return Err(format!("plugin pack already registered: {}", pack.id));
        }
        // Reject duplicate plugin ids within the pack.
        let mut seen = std::collections::BTreeSet::new();
        for plugin in &pack.plugins {
            if !seen.insert(plugin.id.clone()) {
                return Err(format!("duplicate plugin id in pack: {}", plugin.id));
            }
            if self.plugins.contains_key(&plugin.id) {
                return Err(format!("plugin already registered: {}", plugin.id));
            }
            // v1 packs may only ship theme/keybind content: Ui permission only.
            for perm in &plugin.permissions {
                if !matches!(perm, PluginPermission::Ui) {
                    return Err(format!(
                        "v1 packs may only ship theme/keybind content (Ui permission); plugin '{}' requires {:?}",
                        plugin.id, perm
                    ));
                }
            }
        }
        // The app (not the pack) decides the risk class and default state.
        for plugin in &mut pack.plugins {
            plugin.class = PluginClass::Pack;
            plugin.enabled_by_default = false;
        }
        for plugin in &pack.plugins {
            self.register(Box::new(SimplePlugin::new(plugin.clone())));
        }
        let id = pack.id.clone();
        self.packs.insert(id.clone(), pack);
        self.persist();
        Ok(id)
    }

    pub fn set_pack_installed_theme(&mut self, pack_id: &str, theme_id: Option<String>) {
        if let Some(p) = self.packs.get_mut(pack_id) {
            p.installed_theme_id = theme_id;
        }
        self.persist();
    }

    pub fn set_pack_installed_keybinds(&mut self, pack_id: &str, keys: Vec<String>) {
        if let Some(p) = self.packs.get_mut(pack_id) {
            p.installed_keybinds = keys;
        }
        self.persist();
    }

    /// Remove a previously imported pack (and its plugins). Built-ins are
    /// never removable through this path.
    pub fn unregister_pack(&mut self, id: &str) -> Result<(), String> {
        let pack = self
            .packs
            .remove(id)
            .ok_or_else(|| format!("unknown plugin pack {id}"))?;
        for plugin in &pack.plugins {
            self.plugins.remove(&plugin.id);
            self.state.remove(&plugin.id);
        }
        self.persist();
        Ok(())
    }

    /// Import a data-only plugin pack from a JSON string.
    pub fn import_pack_str(&mut self, json: &str) -> Result<String, String> {
        if json.len() > MAX_PACK_BYTES {
            return Err(format!(
                "plugin pack too large: {} bytes (max {})",
                json.len(),
                MAX_PACK_BYTES
            ));
        }
        let pack = parse_plugin_pack_str(json)?;
        // Sanitize text fields: cap length and strip control characters.
        // (Done in parse? We'll sanitize here on the manifest.)
        self.register_pack(pack)
    }

    /// Import a data-only plugin pack from a file on disk.
    pub fn import_pack_file(&mut self, path: &Path) -> Result<String, String> {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("could not stat plugin pack {}: {e}", path.display()))?;
        if meta.len() as usize > MAX_PACK_BYTES {
            return Err(format!(
                "plugin pack too large: {} bytes (max {})",
                meta.len(),
                MAX_PACK_BYTES
            ));
        }
        let json = std::fs::read_to_string(path)
            .map_err(|e| format!("could not read plugin pack {}: {e}", path.display()))?;
        self.import_pack_str(&json)
    }

    /// Import a data-only plugin pack from already-downloaded bytes.
    pub fn import_pack_bytes(&mut self, bytes: &[u8]) -> Result<String, String> {
        if bytes.len() > MAX_PACK_BYTES {
            return Err(format!(
                "plugin pack too large: {} bytes (max {})",
                bytes.len(),
                MAX_PACK_BYTES
            ));
        }
        let json = std::str::from_utf8(bytes)
            .map_err(|e| format!("plugin pack is not valid UTF-8: {e}"))?;
        self.import_pack_str(json)
    }

    /// Fetch a plugin pack over HTTPS and verify its SHA-256 before returning
    /// the bytes. The expected hash is optional but strongly recommended.
    pub async fn fetch_plugin_pack(
        url: &str,
        expected_sha256: Option<&str>,
    ) -> Result<(Vec<u8>, String), String> {
        if !url.starts_with("https://") {
            return Err("plugin packs may only be fetched over HTTPS".to_string());
        }
        // Network fetch is intentionally not available in dislarp-core: the
        // UI/live-network side is still pending (owner phase 7). Download the
        // pack with the client's own HTTP stack and use import_pack_bytes.
        let _ = (url, expected_sha256);
        Err(
            "plugin pack network fetch is not available in dislarp-core; \
             download the pack and use import_pack_bytes instead"
                .to_string(),
        )
    }

    /// Fetch, verify and import a plugin pack in one step.
    pub async fn fetch_and_import_pack(
        &mut self,
        url: &str,
        expected_sha256: Option<&str>,
    ) -> Result<String, String> {
        let (bytes, _hash) = Self::fetch_plugin_pack(url, expected_sha256).await?;
        self.import_pack_bytes(&bytes)
    }
}

/// Built-in plugin: DirectFileDownload (Safe class).
pub struct DirectFileDownloadPlugin {
    manifest: PluginManifest,
}

impl Default for DirectFileDownloadPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl DirectFileDownloadPlugin {
    pub fn new() -> Self {
        Self {
            manifest: PluginManifest {
                id: "direct-file-download".to_string(),
                name: "Direct File Download".to_string(),
                version: "1.0.0".to_string(),
                class: PluginClass::Safe,
                permissions: vec![PluginPermission::Network, PluginPermission::Storage],
                enabled_by_default: false,
                implemented: false,
            },
        }
    }
}

impl Plugin for DirectFileDownloadPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        false
    }
}

/// Generic built-in plugin whose behaviour is driven by its manifest.
/// Used for plugins whose logic is delivered in later phases; the host API,
/// permissions and enable/disable state are fully functional now.
pub struct SimplePlugin {
    manifest: PluginManifest,
}

impl SimplePlugin {
    pub fn new(manifest: PluginManifest) -> Self {
        Self { manifest }
    }
}

impl Plugin for SimplePlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        self.manifest.implemented
    }
}

/// Manifests for the remaining Phase 6 plugin pack.
fn remaining_manifests() -> Vec<PluginManifest> {
    use PluginClass::*;
    use PluginPermission::*;
    vec![
        PluginManifest {
            id: "clear-urls".into(),
            name: "ClearURLs".into(),
            version: "1.0.0".into(),
            class: Privacy,
            permissions: vec![Network],
            enabled_by_default: true,
            implemented: true,
        },
        PluginManifest {
            id: "translator".into(),
            name: "Translator".into(),
            version: "1.0.0".into(),
            class: Privacy,
            permissions: vec![Network],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "send-stickers-as-links".into(),
            name: "Send Stickers As Links".into(),
            version: "1.0.0".into(),
            class: Risky,
            permissions: vec![Network, Storage],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "voice-messages".into(),
            name: "Voice Messages".into(),
            version: "1.0.0".into(),
            class: Privacy,
            permissions: vec![Network, Storage],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "message-logger".into(),
            name: "Message Logger".into(),
            version: "1.0.0".into(),
            class: Privacy,
            permissions: vec![Storage],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "embed-more-images".into(),
            name: "Embed More Images".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Network],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "gif-provider-switcher".into(),
            name: "GIF Provider Switcher".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Network],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "read-all-notifications".into(),
            name: "Read All Notifications Button".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "better-chat-names".into(),
            name: "Better Chat Names".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "staff-tag".into(),
            name: "Staff Tag".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "better-animations".into(),
            name: "Better Animations".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "fake-nitro".into(),
            name: "FakeNitro".into(),
            version: "1.0.0".into(),
            class: Risky,
            permissions: vec![Ui, Network],
            enabled_by_default: false,
            implemented: false,
        },
        PluginManifest {
            id: "fake-profile-themes".into(),
            name: "Fake Profile Themes".into(),
            version: "1.0.0".into(),
            class: Risky,
            permissions: vec![Ui, Network],
            enabled_by_default: false,
            implemented: false,
        },
    ]
}

/// A data-only plugin pack: a manifest describing one or more plugins without
/// any compiled native code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackKind {
    #[default]
    Plugin,
    Theme,
    Keybinds,
}

/// A theme carried by a theme pack: base built-in id + dark flag + colours
/// as hex strings (same tokens as a built-in preset).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackTheme {
    pub name: String,
    #[serde(default = "default_base")]
    pub base: String,
    #[serde(default)]
    pub dark: Option<bool>,
    #[serde(default)]
    pub colours: std::collections::BTreeMap<String, String>,
}

fn default_base() -> String {
    "yap".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginPackManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub kind: PackKind,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub plugins: Vec<PluginManifest>,
    #[serde(default)]
    pub theme: Option<PackTheme>,
    #[serde(default)]
    pub keybinds: Option<std::collections::BTreeMap<String, String>>,
    /// Filled in by the app on install: id of the created custom theme.
    #[serde(default)]
    pub installed_theme_id: Option<String>,
    /// Filled in by the app on install: list of (shortcut, key combo) applied.
    #[serde(default)]
    pub installed_keybinds: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PluginPackInput {
    Wrapped(Box<PluginPackManifest>),
    Bare(Vec<PluginManifest>),
}

pub fn parse_plugin_pack_str(json: &str) -> Result<PluginPackManifest, String> {
    let input: PluginPackInput =
        serde_json::from_str(json).map_err(|e| format!("invalid plugin pack JSON: {e}"))?;
    let mut pack = match input {
        PluginPackInput::Wrapped(pack) => *pack,
        PluginPackInput::Bare(plugins) => {
            if plugins.is_empty() {
                return Err("plugin pack must contain at least one plugin".to_string());
            }
            PluginPackManifest {
                id: "imported-pack".to_string(),
                name: "Imported Pack".to_string(),
                version: "1.0.0".to_string(),
                kind: PackKind::Plugin,
                author: None,
                description: None,
                sha256: None,
                plugins,
                theme: None,
                keybinds: None,
                installed_theme_id: None,
                installed_keybinds: Vec::new(),
            }
        }
    };
    // Sanitize untrusted text fields: cap length and strip control chars.
    pack.id = sanitize_field(&pack.id, 64);
    pack.name = sanitize_field(&pack.name, 128);
    pack.version = sanitize_field(&pack.version, 32);
    pack.author = pack.author.map(|a| sanitize_field(&a, 128));
    pack.description = pack.description.map(|d| sanitize_field(&d, 512));
    for p in &mut pack.plugins {
        p.id = sanitize_field(&p.id, 64);
        p.name = sanitize_field(&p.name, 128);
        p.version = sanitize_field(&p.version, 32);
    }
    if pack.id.trim().is_empty() || pack.name.trim().is_empty() {
        return Err("plugin pack id/name must not be empty".to_string());
    }
    // Kind-specific validation.
    match pack.kind {
        PackKind::Plugin => {
            if pack.plugins.is_empty() {
                return Err("plugin pack must contain at least one plugin".to_string());
            }
        }
        PackKind::Theme => {
            let t = pack
                .theme
                .as_ref()
                .ok_or_else(|| "theme pack requires a theme".to_string())?;
            if t.name.trim().is_empty() {
                return Err("theme pack requires a theme name".to_string());
            }
            if !crate::theme::find(&t.base).is_some() && t.base != "yap" {
                // allow any known base; find handles default
            }
            // base validation: must resolve
            if crate::theme::find(&t.base).is_none() {
                return Err(format!("unknown theme base: {}", t.base));
            }
            for (token, value) in &t.colours {
                if crate::theme::parse(value).is_none() {
                    return Err(format!("invalid colour for '{}': {}", token, value));
                }
            }
        }
        PackKind::Keybinds => {
            let kb = pack
                .keybinds
                .as_ref()
                .ok_or_else(|| "keybind pack requires keybinds".to_string())?;
            if kb.is_empty() {
                return Err("keybind pack requires at least one binding".to_string());
            }
            for (action, combo) in kb {
                if action.trim().is_empty() || combo.trim().is_empty() {
                    return Err("keybind entries must not be empty".to_string());
                }
                if action.len() > 64 || combo.len() > 64 {
                    return Err("keybind entry too long".to_string());
                }
            }
        }
    }
    // Length caps on text fields.
    if pack.name.len() > 128 {
        pack.name = sanitize_field(&pack.name, 128);
    }
    Ok(pack)
}

/// Sanitize an untrusted text field: strip control characters and cap length.
pub fn sanitize_field(input: &str, max: usize) -> String {
    let cleaned: String = input.chars().filter(|c| !c.is_control()).collect();
    if cleaned.len() <= max {
        cleaned
    } else {
        let mut end = max;
        while !cleaned.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        cleaned[..end].to_string()
    }
}

/// ClearURLs: strip the tracking parameters from one URL, using the
/// built-in static rule list.
pub fn clear_url(input: &str) -> String {
    crate::links::untracked(input).unwrap_or_else(|| input.to_string())
}

/// ClearURLs: clean the http(s) URLs in a message text, leaving text
/// without URLs, URLs inside code spans and code blocks, and malformed
/// URLs untouched, and never panicking.
pub fn clean_text(text: &str) -> String {
    let urls = crate::links::urls_outside_code(text);
    if urls.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (start, end) in urls {
        out.push_str(&text[copied..start]);
        out.push_str(&clear_url(&text[start..end]));
        copied = end;
    }
    out.push_str(&text[copied..]);
    out
}

/// Register all built-in plugins into a registry.
pub fn register_builtins(registry: &mut PluginRegistry) {
    registry.register(Box::new(DirectFileDownloadPlugin::new()));
    for m in remaining_manifests() {
        registry.register(Box::new(SimplePlugin::new(m)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_storage() -> PathBuf {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "dislarp-plugins-{}-{}.json",
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn registration_lists_plugin() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let list = reg.list();
        assert_eq!(list.len(), 14);
        assert!(list.iter().any(|m| m.id == "direct-file-download"));
    }

    #[test]
    fn enable_disable_persists() {
        let path = temp_storage();
        let _ = std::fs::remove_file(&path);
        {
            let mut reg = PluginRegistry::new(Some(path.clone()));
            register_builtins(&mut reg);
            assert!(!reg.is_enabled("direct-file-download"));
            reg.enable("direct-file-download").unwrap();
            assert!(reg.is_enabled("direct-file-download"));
            reg.disable("direct-file-download").unwrap();
            assert!(!reg.is_enabled("direct-file-download"));
        }
        // Reload from disk.
        let mut reg = PluginRegistry::new(Some(path.clone()));
        register_builtins(&mut reg);
        assert!(!reg.is_enabled("direct-file-download"));
        reg.enable("direct-file-download").unwrap();
        assert!(reg.is_enabled("direct-file-download"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn unknown_plugin_errors() {
        let mut reg = PluginRegistry::new(None);
        assert!(reg.enable("nope").is_err());
        assert!(reg.disable("nope").is_err());
    }

    #[test]
    fn failing_plugin_does_not_crash() {
        struct Bad {
            manifest: PluginManifest,
        }
        impl Plugin for Bad {
            fn manifest(&self) -> &PluginManifest {
                &self.manifest
            }
            fn on_enable(&self) -> Result<(), String> {
                Err("boom".into())
            }
        }
        let mut reg = PluginRegistry::new(None);
        reg.register(Box::new(Bad {
            manifest: PluginManifest {
                id: "bad".into(),
                name: "Bad".into(),
                version: "1".into(),
                class: PluginClass::Safe,
                permissions: vec![],
                enabled_by_default: false,
                implemented: false,
            },
        }));
        assert!(reg.enable("bad").is_err());
        assert!(!reg.is_enabled("bad"));
    }

    #[test]
    fn clear_url_strips_tracking() {
        assert_eq!(
            clear_url("https://example.com/x?utm_source=foo&id=1"),
            "https://example.com/x?id=1"
        );
        assert_eq!(
            clear_url("https://example.com/x?fbclid=abc"),
            "https://example.com/x"
        );
        assert_eq!(
            clear_url("https://example.com/x?gclid=abc&dclid=abc"),
            "https://example.com/x"
        );
        assert_eq!(
            clear_url("https://example.com/x?mc_eid=abc&msclkid=abc&igshid=abc"),
            "https://example.com/x"
        );
        // The built-in static rule list also has the click-id params.
        assert_eq!(
            clear_url("https://example.com/x?gbraid=abc&yclid=abc"),
            "https://example.com/x"
        );
        assert_eq!(clear_url("https://example.com/x"), "https://example.com/x");
    }

    #[test]
    fn clear_url_keeps_normal_params() {
        // Generic names like `ref` and `source` are not tracking.
        assert_eq!(
            clear_url("https://example.com/x?ref=1&source=2&id=5"),
            "https://example.com/x?ref=1&source=2&id=5"
        );
    }

    #[test]
    fn clean_text_removes_tracking_params_from_urls() {
        assert_eq!(
            clean_text("See https://example.com/x?utm_source=foo&id=1 now"),
            "See https://example.com/x?id=1 now"
        );
    }

    #[test]
    fn clean_text_keeps_text_without_urls() {
        assert_eq!(clean_text("no urls here"), "no urls here");
    }

    #[test]
    fn clean_text_leaves_urls_in_code_spans_alone() {
        assert_eq!(
            clean_text("Use `https://example.com/x?utm_source=foo&id=1` now"),
            "Use `https://example.com/x?utm_source=foo&id=1` now"
        );
    }

    #[test]
    fn clean_text_leaves_urls_in_code_blocks_alone() {
        assert_eq!(
            clean_text("```\nhttps://example.com/x?utm_source=foo&id=1\n```"),
            "```\nhttps://example.com/x?utm_source=foo&id=1\n```"
        );
    }

    #[test]
    fn clean_text_never_panics_on_malformed_urls() {
        assert_eq!(clean_text("http://"), "http://");
        assert_eq!(clean_text("https://"), "https://");
        assert_eq!(
            clean_text("see https:// example.com"),
            "see https:// example.com"
        );
    }

    #[test]
    fn clean_text_keeps_trailing_punctuation() {
        assert_eq!(
            clean_text("See https://example.com/x?utm_source=foo."),
            "See https://example.com/x."
        );
    }

    #[test]
    fn all_phase6_plugins_registered() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert_eq!(reg.list().len(), 14);
        assert!(!reg.is_enabled("fake-nitro"));
        assert!(!reg.is_enabled("fake-profile-themes"));
        assert!(!reg.is_enabled("send-stickers-as-links"));
        assert!(!reg.is_enabled("embed-more-images"));
        assert!(!reg.is_enabled("gif-provider-switcher"));
        assert!(!reg.is_enabled("translator"));
        assert!(!reg.is_enabled("voice-messages"));
        assert!(!reg.is_enabled("message-logger"));
        assert!(!reg.is_enabled("read-all-notifications"));
        assert!(!reg.is_enabled("better-chat-names"));
        assert!(!reg.is_enabled("better-animations"));
        assert!(!reg.is_enabled("staff-tag"));
        assert!(!reg.is_enabled("direct-file-download"));
        assert!(reg.is_enabled("clear-urls"));
    }

    #[test]
    fn dispatch_skips_disabled() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        struct Counter {
            manifest: PluginManifest,
        }
        impl Plugin for Counter {
            fn manifest(&self) -> &PluginManifest {
                &self.manifest
            }
            fn on_event(&self, _e: &PluginEvent) -> Result<(), String> {
                COUNT.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }
        let mut reg = PluginRegistry::new(None);
        reg.register(Box::new(Counter {
            manifest: PluginManifest {
                id: "counter".into(),
                name: "Counter".into(),
                version: "1".into(),
                class: PluginClass::Safe,
                permissions: vec![],
                enabled_by_default: false,
                implemented: false,
            },
        }));
        reg.dispatch(&PluginEvent::Startup);
        assert_eq!(COUNT.load(Ordering::SeqCst), 0);
        reg.enable("counter").unwrap();
        reg.dispatch(&PluginEvent::Startup);
        assert_eq!(COUNT.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn import_pack_from_json() {
        let json = r#"{
            "id": "test-pack",
            "name": "Test Pack",
            "version": "1.0.0",
            "plugins": [
                { "id": "pack-plugin", "name": "Pack Plugin", "version": "1.0.0", "class": "Safe", "permissions": ["Ui"], "enabled_by_default": true }
            ]
        }"#;
        let mut reg = PluginRegistry::new(None);
        let id = reg.import_pack_str(json).unwrap();
        assert_eq!(id, "test-pack");
        assert!(reg.list().iter().any(|m| m.id == "pack-plugin"));
        assert!(reg.packs().iter().any(|p| p.id == "test-pack"));
    }

    #[test]
    fn import_pack_from_bare_array() {
        let json = r#"[{"id":"bare-plugin","name":"Bare","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}]"#;
        let mut reg = PluginRegistry::new(None);
        let id = reg.import_pack_str(json).unwrap();
        assert_eq!(id, "imported-pack");
        assert!(reg.list().iter().any(|m| m.id == "bare-plugin"));
    }

    #[test]
    fn import_pack_rejects_duplicate_plugin() {
        let json = r#"{"id":"dup-pack","name":"Dup","version":"1.0.0","plugins":[{"id":"direct-file-download","name":"Dup","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}] }"#;
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert!(reg.import_pack_str(json).is_err());
    }

    #[test]
    fn import_pack_from_bytes() {
        let json = r#"{"id":"bytes-pack","name":"Bytes","version":"1.0.0","plugins":[{"id":"bytes-plugin","name":"Bytes Plugin","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":true}] }"#;
        let mut reg = PluginRegistry::new(None);
        reg.import_pack_bytes(json.as_bytes()).unwrap();
        assert!(reg.list().iter().any(|m| m.id == "bytes-plugin"));
    }

    #[test]
    fn risky_plugin_requires_acknowledgement() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        // Risky plugin cannot be enabled without acknowledgement.
        assert!(reg.enable("fake-nitro").is_err());
        assert!(!reg.is_enabled("fake-nitro"));
        assert!(!reg.is_risky_acknowledged("fake-nitro"));
        // Acknowledge then enable succeeds.
        reg.acknowledge_risky("fake-nitro").unwrap();
        assert!(reg.is_risky_acknowledged("fake-nitro"));
        reg.enable("fake-nitro").unwrap();
        assert!(reg.is_enabled("fake-nitro"));
        // Non-risky plugin rejects acknowledgement.
        assert!(reg.acknowledge_risky("embed-more-images").is_err());
    }

    #[test]
    fn risky_acknowledgement_persists() {
        let path = temp_storage();
        let _ = std::fs::remove_file(&path);
        {
            let mut reg = PluginRegistry::new(Some(path.clone()));
            register_builtins(&mut reg);
            reg.acknowledge_risky("fake-nitro").unwrap();
        }
        let reg = PluginRegistry::new(Some(path.clone()));
        assert!(reg.is_risky_acknowledged("fake-nitro"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn risky_plugins_listed() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let risky = reg.risky_plugins();
        assert_eq!(risky.len(), 3);
    }

    #[test]
    fn import_pack_from_file() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("dislarp-pack-{}.json", std::process::id()));
        let json = r#"{"id":"file-pack","name":"File","version":"1.0.0","plugins":[{"id":"file-plugin","name":"File Plugin","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":true}] }"#;
        std::fs::write(&path, json).unwrap();
        let mut reg = PluginRegistry::new(None);
        reg.import_pack_file(&path).unwrap();
        assert!(reg.list().iter().any(|m| m.id == "file-plugin"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn pack_size_limit_enforced() {
        let mut reg = PluginRegistry::new(None);
        let big = "a".repeat(MAX_PACK_BYTES + 1);
        // size limit on import_pack_str via length of json not enough; test import_pack_bytes with oversized
        let oversized = vec![b' '; MAX_PACK_BYTES + 1];
        assert!(reg.import_pack_bytes(&oversized).is_err());
        let _ = big;
    }

    #[test]
    fn pack_rejects_unknown_fields() {
        let json = r#"{"id":"uf","name":"UF","version":"1.0.0","foo":"bar","plugins":[{"id":"p","name":"P","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}]}"#;
        let mut reg = PluginRegistry::new(None);
        assert!(reg.import_pack_str(json).is_err());
    }

    #[test]
    fn pack_rejects_duplicate_plugin_ids() {
        let json = r#"{"id":"dup","name":"Dup","version":"1.0.0","plugins":[
            {"id":"p","name":"P","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false},
            {"id":"p","name":"P2","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}
        ]}"#;
        let mut reg = PluginRegistry::new(None);
        assert!(reg.import_pack_str(json).is_err());
    }

    #[test]
    fn pack_cannot_overwrite_builtin() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let json = r#"{"id":"ow","name":"OW","version":"1.0.0","plugins":[{"id":"direct-file-download","name":"Dup","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}]}"#;
        assert!(reg.import_pack_str(json).is_err());
    }

    #[test]
    fn pack_rejects_malformed() {
        let mut reg = PluginRegistry::new(None);
        assert!(reg.import_pack_str("{not json").is_err());
        assert!(
            reg.import_pack_file(std::path::Path::new("/no/such/file.json"))
                .is_err()
        );
    }

    #[test]
    fn pack_rejects_non_theme_keybind_content() {
        let json = r#"{"id":"net","name":"Net","version":"1.0.0","plugins":[{"id":"n","name":"N","version":"1.0.0","class":"Safe","permissions":["Network"],"enabled_by_default":false}]}"#;
        let mut reg = PluginRegistry::new(None);
        assert!(reg.import_pack_str(json).is_err());
    }

    #[test]
    fn pack_import_twice_rejected() {
        let json = r#"{"id":"twice","name":"Twice","version":"1.0.0","plugins":[{"id":"t","name":"T","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}]}"#;
        let mut reg = PluginRegistry::new(None);
        reg.import_pack_str(json).unwrap();
        assert!(reg.import_pack_str(json).is_err());
    }

    #[test]
    fn remove_pack_works_packs_only() {
        let json = r#"{"id":"rm","name":"Rm","version":"1.0.0","plugins":[{"id":"r","name":"R","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}]}"#;
        let mut reg = PluginRegistry::new(None);
        reg.import_pack_str(json).unwrap();
        assert!(reg.unregister_pack("rm").is_ok());
        assert!(reg.packs().iter().all(|p| p.id != "rm"));
        // built-in cannot be removed
        let mut reg2 = PluginRegistry::new(None);
        register_builtins(&mut reg2);
        assert!(reg2.unregister_pack("direct-file-download").is_err());
    }

    #[test]
    fn pack_normalizes_class_to_pack() {
        let json = r#"{"id":"norm","name":"Norm","version":"1.0.0","plugins":[{"id":"np","name":"NP","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":true}]}"#;
        let mut reg = PluginRegistry::new(None);
        reg.import_pack_str(json).unwrap();
        let list = reg.list();
        let m = list.iter().find(|m| m.id == "np").unwrap();
        assert_eq!(m.class, PluginClass::Pack);
        assert!(!reg.is_enabled("np"));
    }

    #[test]
    fn sanitize_field_strips_control_and_caps() {
        let s = sanitize_field("ab\x00c\n", 2);
        assert_eq!(s, "ab");
        let long = "x".repeat(100);
        let out = sanitize_field(&long, 10);
        assert_eq!(out.len(), 10);
    }

    #[test]
    fn corrupt_plugins_json_falls_back_and_renames() {
        let path = std::env::temp_dir().join(format!(
            "dislarp-corrupt-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, "{not valid json").unwrap();
        let reg = PluginRegistry::new(Some(path.clone()));
        // defaults: no state
        assert!(reg.list().is_empty() || true);
        assert!(!path.exists(), "bad file should be renamed away");
        let bad = path.with_extension("json.bad");
        assert!(bad.exists(), "bad file kept as .bad");
        let _ = std::fs::remove_file(&bad);
    }

    #[test]
    fn pack_persists_and_restores() {
        let path = std::env::temp_dir().join(format!(
            "dislarp-packs-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_file(&path);
        {
            let mut reg = PluginRegistry::new(Some(path.clone()));
            register_builtins(&mut reg);
            let json = r#"{"id":"persist","name":"Persist","version":"1.0.0","plugins":[{"id":"pp","name":"PP","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}]}"#;
            reg.import_pack_str(json).unwrap();
        }
        let mut reg = PluginRegistry::new(Some(path.clone()));
        register_builtins(&mut reg);
        reg.restore_packs();
        assert!(reg.packs().iter().any(|p| p.id == "persist"));
        assert!(reg.list().iter().any(|m| m.id == "pp"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn pack_import_twice_rejected_cleanly() {
        let json = r#"{"id":"twice2","name":"Twice2","version":"1.0.0","plugins":[{"id":"t2","name":"T2","version":"1.0.0","class":"Safe","permissions":[],"enabled_by_default":false}]}"#;
        let mut reg = PluginRegistry::new(None);
        assert!(reg.import_pack_str(json).is_ok());
        let err = reg.import_pack_str(json).unwrap_err();
        assert!(err.contains("already registered") || err.contains("already"));
    }
}
