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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginClass {
    Safe,
    Privacy,
    Risky,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginPermission {
    Network,
    Storage,
    Ui,
    Clipboard,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub class: PluginClass,
    pub permissions: Vec<PluginPermission>,
    pub enabled_by_default: bool,
}

#[derive(Clone, Debug)]
pub enum PluginEvent {
    Startup,
    Shutdown,
    SettingsChanged,
}

pub trait Plugin: Send + Sync {
    fn manifest(&self) -> &PluginManifest;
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
        let (state, acknowledged_risky) = storage
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<PersistedState>(&s).ok())
            .map(|p| (p.enabled, p.acknowledged_risky))
            .unwrap_or_default();
        Self {
            plugins: BTreeMap::new(),
            packs: BTreeMap::new(),
            state,
            acknowledged_risky,
            storage,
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
            };
            if let Ok(json) = serde_json::to_string_pretty(&data) {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(e) = std::fs::write(path, json) {
                    warn!("could not persist plugin state: {e}");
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
    pub fn register_pack(&mut self, pack: PluginPackManifest) -> Result<String, String> {
        if pack.id.trim().is_empty() {
            return Err("plugin pack id must not be empty".to_string());
        }
        if pack.plugins.is_empty() {
            return Err(format!("plugin pack {} has no plugins", pack.id));
        }
        if self.packs.contains_key(&pack.id) {
            return Err(format!("plugin pack already registered: {}", pack.id));
        }
        for plugin in &pack.plugins {
            if self.plugins.contains_key(&plugin.id) {
                return Err(format!("plugin already registered: {}", plugin.id));
            }
        }
        for plugin in &pack.plugins {
            self.register(Box::new(SimplePlugin::new(plugin.clone())));
        }
        let id = pack.id.clone();
        self.packs.insert(id.clone(), pack);
        Ok(id)
    }

    /// Import a data-only plugin pack from a JSON string.
    pub fn import_pack_str(&mut self, json: &str) -> Result<String, String> {
        let pack = parse_plugin_pack(json)?;
        self.register_pack(pack)
    }

    /// Import a data-only plugin pack from a file on disk.
    pub fn import_pack_file(&mut self, path: &Path) -> Result<String, String> {
        let json = std::fs::read_to_string(path)
            .map_err(|e| format!("could not read plugin pack {}: {e}", path.display()))?;
        self.import_pack_str(&json)
    }

    /// Import a data-only plugin pack from already-downloaded bytes.
    pub fn import_pack_bytes(&mut self, bytes: &[u8]) -> Result<String, String> {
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
                enabled_by_default: true,
            },
        }
    }
}

impl Plugin for DirectFileDownloadPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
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
            enabled_by_default: false,
        },
        PluginManifest {
            id: "translator".into(),
            name: "Translator".into(),
            version: "1.0.0".into(),
            class: Privacy,
            permissions: vec![Network],
            enabled_by_default: false,
        },
        PluginManifest {
            id: "send-stickers-as-links".into(),
            name: "Send Stickers As Links".into(),
            version: "1.0.0".into(),
            class: Risky,
            permissions: vec![Network, Storage],
            enabled_by_default: false,
        },
        PluginManifest {
            id: "voice-messages".into(),
            name: "Voice Messages".into(),
            version: "1.0.0".into(),
            class: Privacy,
            permissions: vec![Network, Storage],
            enabled_by_default: false,
        },
        PluginManifest {
            id: "message-logger".into(),
            name: "Message Logger".into(),
            version: "1.0.0".into(),
            class: Privacy,
            permissions: vec![Storage],
            enabled_by_default: false,
        },
        PluginManifest {
            id: "embed-more-images".into(),
            name: "Embed More Images".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Network],
            enabled_by_default: true,
        },
        PluginManifest {
            id: "gif-provider-switcher".into(),
            name: "GIF Provider Switcher".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Network],
            enabled_by_default: true,
        },
        PluginManifest {
            id: "read-all-notifications".into(),
            name: "Read All Notifications Button".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: true,
        },
        PluginManifest {
            id: "better-chat-names".into(),
            name: "Better Chat Names".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: true,
        },
        PluginManifest {
            id: "staff-tag".into(),
            name: "Staff Tag".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: true,
        },
        PluginManifest {
            id: "better-animations".into(),
            name: "Better Animations".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: true,
        },
        PluginManifest {
            id: "fake-nitro".into(),
            name: "FakeNitro".into(),
            version: "1.0.0".into(),
            class: Risky,
            permissions: vec![Ui, Network],
            enabled_by_default: false,
        },
        PluginManifest {
            id: "fake-profile-themes".into(),
            name: "Fake Profile Themes".into(),
            version: "1.0.0".into(),
            class: Risky,
            permissions: vec![Ui, Network],
            enabled_by_default: false,
        },
    ]
}

/// A data-only plugin pack: a manifest describing one or more plugins without
/// any compiled native code.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginPackManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    pub plugins: Vec<PluginManifest>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PluginPackInput {
    Wrapped(PluginPackManifest),
    Bare(Vec<PluginManifest>),
}

fn parse_plugin_pack(json: &str) -> Result<PluginPackManifest, String> {
    let input: PluginPackInput =
        serde_json::from_str(json).map_err(|e| format!("invalid plugin pack JSON: {e}"))?;
    match input {
        PluginPackInput::Wrapped(pack) => Ok(pack),
        PluginPackInput::Bare(plugins) => {
            if plugins.is_empty() {
                return Err("plugin pack must contain at least one plugin".to_string());
            }
            Ok(PluginPackManifest {
                id: "imported-pack".to_string(),
                name: "Imported Pack".to_string(),
                version: "1.0.0".to_string(),
                description: None,
                sha256: None,
                plugins,
            })
        }
    }
}

/// ClearURLs: strip tracking parameters from a URL.
pub fn clear_url(input: &str) -> String {
    // Minimal implementation: drop common tracking query params.
    let tracking = [
        "utm_source",
        "utm_medium",
        "utm_campaign",
        "utm_term",
        "utm_content",
        "fbclid",
        "gclid",
        "ref",
        "source",
    ];
    if let Some((base, query)) = input.split_once('?') {
        let kept: Vec<&str> = query
            .split('&')
            .filter(|p| {
                let key = p.split('=').next().unwrap_or("");
                !tracking.contains(&key)
            })
            .collect();
        if kept.is_empty() {
            base.to_string()
        } else {
            format!("{}?{}", base, kept.join("&"))
        }
    } else {
        input.to_string()
    }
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
        std::env::temp_dir().join(format!("dislarp-plugins-{}.json", std::process::id()))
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
        assert_eq!(clear_url("https://example.com/x"), "https://example.com/x");
    }

    #[test]
    fn all_phase6_plugins_registered() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert_eq!(reg.list().len(), 14);
        assert!(!reg.is_enabled("fake-nitro"));
        assert!(!reg.is_enabled("fake-profile-themes"));
        assert!(!reg.is_enabled("send-stickers-as-links"));
        assert!(reg.is_enabled("embed-more-images"));
        assert!(reg.is_enabled("gif-provider-switcher"));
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
}
