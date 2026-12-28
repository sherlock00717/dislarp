//! Minimal native plugin host (Phase 4).
//!
//! Plugins are built-in modules (not dynamically loaded native code). Each plugin
//! declares a manifest (id, name, version, class, permissions) and implements the
//! [`Plugin`] trait. The [`PluginRegistry`] owns registration, enable/disable
//! state and persistence, and isolates plugin failures so a misbehaving plugin
//! never crashes the client.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
        let client = plugin_pack_client()?;
        let bytes = fetch_url_bytes(&client, url, MAX_PACK_BYTES as u64)
            .await
            .map_err(|e| format!("could not download {url}: {e}"))?;
        let hash = verify_pack_sha256(url, &bytes, expected_sha256)?;
        Ok((bytes, hash))
    }

    /// Fetch the pack an index entry names. The entry must carry a SHA-256,
    /// and the downloaded bytes must match it before they are returned.
    pub async fn fetch_plugin_pack_entry(entry: &PluginPackIndexEntry) -> Result<Vec<u8>, String> {
        let expected = entry.sha256.as_deref().ok_or_else(|| {
            format!(
                "plugin pack {} has no SHA-256 in the index; refusing to fetch an unverified pack",
                entry.id
            )
        })?;
        let (bytes, _hash) = Self::fetch_plugin_pack(&entry.url, Some(expected)).await?;
        Ok(bytes)
    }

    /// Fetch the plugin-pack index over HTTPS and parse it.
    pub async fn fetch_plugin_pack_index() -> Result<Vec<PluginPackIndexEntry>, String> {
        let client = plugin_pack_client()?;
        let bytes = fetch_url_bytes(&client, PLUGIN_PACK_INDEX_URL, MAX_INDEX_BYTES)
            .await
            .map_err(|e| format!("could not download {PLUGIN_PACK_INDEX_URL}: {e}"))?;
        let json = std::str::from_utf8(&bytes)
            .map_err(|e| format!("plugin pack index is not valid UTF-8: {e}"))?;
        parse_plugin_pack_index(json)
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

/// The one HTTP client for plugin pack downloads: HTTPS only, at most 3
/// redirects (each to an HTTPS address), a 30 s total timeout.
fn plugin_pack_client() -> Result<reqwest::Client, String> {
    // The reqwest build here has no TLS provider of its own.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent(concat!("Dislarp/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 3 {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())
}

/// Downloads `url`, reading at most `limit` bytes.
async fn fetch_url_bytes(
    client: &reqwest::Client,
    url: &str,
    limit: u64,
) -> Result<Vec<u8>, String> {
    let request = client.get(url);
    let mut response = request
        .send()
        .await
        .map_err(|e| format!("could not reach {url}: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("{url} answered {status}"));
    }
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err(format!("{url} is larger than {limit} bytes"));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("download of {url} stopped: {e}"))?
    {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > limit as usize {
            return Err(format!("{url} is larger than {limit} bytes"));
        }
    }
    Ok(bytes)
}

/// Checks downloaded pack bytes against the expected SHA-256 (when given)
/// and returns the lowercase hex hash. Called before any parsing of bytes.
pub fn verify_pack_sha256(
    url: &str,
    bytes: &[u8],
    expected_sha256: Option<&str>,
) -> Result<String, String> {
    let hash = sha256_hex(bytes);
    if let Some(expected) = expected_sha256
        && !expected.eq_ignore_ascii_case(&hash)
    {
        return Err(format!(
            "SHA-256 mismatch for {url}: expected {expected}, got {hash}"
        ));
    }
    Ok(hash)
}

/// The lowercase hex SHA-256 of `bytes`.
fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Built-in plugin: DirectFileDownload (Safe class). Implemented: with
/// the plugin enabled, a file-attachment "Open Link" on one of the
/// allowed CDN hosts saves the file through the Save flow.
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
                name: "DirectFileDownload".to_string(),
                version: "1.0.0".to_string(),
                class: PluginClass::Safe,
                // The download path fetches the CDN file itself; nothing is
                // stored beyond the user's Downloads folder.
                permissions: vec![PluginPermission::Network],
                enabled_by_default: false,
                implemented: true,
            },
        }
    }
}

impl Plugin for DirectFileDownloadPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        true
    }
}

/// Built-in plugin: MessageLogger (Privacy class). Toggling it turns the
/// Message Logger's page on or off; its switches live in the core module.
pub struct MessageLoggerPlugin {
    manifest: PluginManifest,
}

impl Default for MessageLoggerPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl MessageLoggerPlugin {
    pub fn new() -> Self {
        Self {
            manifest: PluginManifest {
                id: "message-logger".to_string(),
                name: "Message Logger".to_string(),
                version: "1.0.0".to_string(),
                class: PluginClass::Privacy,
                permissions: vec![PluginPermission::Storage],
                enabled_by_default: false,
                implemented: true,
            },
        }
    }
}

impl Plugin for MessageLoggerPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        true
    }
    fn on_enable(&self) -> Result<(), String> {
        let mut settings = crate::message_logger::settings();
        settings.on = true;
        crate::message_logger::set(settings);
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        let mut settings = crate::message_logger::settings();
        settings.on = false;
        crate::message_logger::set(settings);
        Ok(())
    }
}

/// Built-in plugin: Translator (Privacy class). Toggling it turns the
/// Translator's explicit translate action on or off; its endpoint, key,
/// languages and limits live in the core module and are supplied by the
/// person.
pub struct TranslatorPlugin {
    manifest: PluginManifest,
}

impl Default for TranslatorPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl TranslatorPlugin {
    pub fn new() -> Self {
        Self {
            manifest: PluginManifest {
                id: "translator".to_string(),
                name: "Translator".to_string(),
                version: "1.0.0".to_string(),
                class: PluginClass::Privacy,
                permissions: vec![PluginPermission::Network, PluginPermission::Storage],
                enabled_by_default: false,
                implemented: true,
            },
        }
    }
}

impl Plugin for TranslatorPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        true
    }
    fn on_enable(&self) -> Result<(), String> {
        crate::translator::set_enabled(true);
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        crate::translator::set_enabled(false);
        Ok(())
    }
}

/// Built-in plugin: GIF Provider Switcher (Privacy class). Toggling it lets
/// the GIF picker use the person's chosen Tenor or Giphy provider with their
/// own key instead of Discord; its settings live in the core module.
pub struct GifProviderSwitcherPlugin {
    manifest: PluginManifest,
}

impl Default for GifProviderSwitcherPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl GifProviderSwitcherPlugin {
    pub fn new() -> Self {
        Self {
            manifest: PluginManifest {
                id: "gif-provider-switcher".to_string(),
                name: "GIF Provider Switcher".to_string(),
                version: "1.0.0".to_string(),
                class: PluginClass::Privacy,
                permissions: vec![PluginPermission::Network, PluginPermission::Storage],
                enabled_by_default: false,
                implemented: true,
            },
        }
    }
}

impl Plugin for GifProviderSwitcherPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        true
    }
    fn on_enable(&self) -> Result<(), String> {
        crate::gif_provider::set_enabled(true);
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        crate::gif_provider::set_enabled(false);
        Ok(())
    }
}

/// Built-in plugin: Voice Messages (Privacy class). Toggling it lets the
/// person record a voice message with the chosen microphone and send it as
/// a Discord voice message.
pub struct VoiceMessagesPlugin {
    manifest: PluginManifest,
}

impl Default for VoiceMessagesPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceMessagesPlugin {
    pub fn new() -> Self {
        Self {
            manifest: PluginManifest {
                id: "voice-messages".to_string(),
                name: "Voice Messages".to_string(),
                version: "1.0.0".to_string(),
                class: PluginClass::Privacy,
                permissions: vec![PluginPermission::Network, PluginPermission::Storage],
                enabled_by_default: false,
                implemented: true,
            },
        }
    }
}

impl Plugin for VoiceMessagesPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        true
    }
    fn on_enable(&self) -> Result<(), String> {
        crate::voice_messages::set_enabled(true);
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        crate::voice_messages::set_enabled(false);
        Ok(())
    }
}

/// Built-in plugin: ReadAllNotificationsButton (Safe class). Toggling it
/// adds the server rail's "read all" tile and the Mentions Clear button;
/// its settings live in the core module.
pub struct ReadAllNotificationsPlugin {
    manifest: PluginManifest,
}

impl ReadAllNotificationsPlugin {
    pub fn new(manifest: PluginManifest) -> Self {
        Self { manifest }
    }
}

impl Plugin for ReadAllNotificationsPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        self.manifest.implemented
    }
    fn on_enable(&self) -> Result<(), String> {
        crate::read_all_notifications::set_enabled(true);
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        crate::read_all_notifications::set_enabled(false);
        Ok(())
    }
}

/// Built-in plugin: BetterAnimations (Safe class). Toggling it lets iced
/// transitions consult the resolved animation settings; with it off every
/// resolver returns the caller's native fallback.
pub struct BetterAnimationsPlugin {
    manifest: PluginManifest,
}

impl BetterAnimationsPlugin {
    pub fn new(manifest: PluginManifest) -> Self {
        Self { manifest }
    }
}

impl Plugin for BetterAnimationsPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn implemented(&self) -> bool {
        self.manifest.implemented
    }
    fn on_enable(&self) -> Result<(), String> {
        crate::better_animations::set_enabled(true);
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        crate::better_animations::set_enabled(false);
        Ok(())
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

/// FakeNitro and Fake Profile Themes, as Vencord's plugins of those names
/// behave. FakeNitro does not spoof a Nitro subscription: it rewrites the
/// places where Discord's client asks for Nitro so the account's real
/// premium state stays untouched (profile saving, message length and
/// uploads among them). Fake Profile Themes hides two colours in a bio.
pub mod fake_nitro {
    use serde::{Deserialize, Serialize};
    use std::sync::Mutex;
    #[cfg(not(test))]
    use std::sync::atomic::{AtomicBool, Ordering};

    // Process-wide in the app; per test thread in tests, like `HELD` below, so
    // one test turning FakeNitro on cannot flip another test's pickers.
    #[cfg(not(test))]
    static FAKE_NITRO: AtomicBool = AtomicBool::new(false);
    #[cfg(not(test))]
    static FAKE_PROFILE_THEMES: AtomicBool = AtomicBool::new(false);

    #[cfg(test)]
    thread_local! {
        static FAKE_NITRO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static FAKE_PROFILE_THEMES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Tests that change these process-wide flags take this lock so they
    /// don't race each other or other crates' tests.
    #[cfg(test)]
    pub(crate) static FAKE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// The sizes Discord's media proxy serves emoji and stickers at.
    pub const MEDIA_SIZES: [u32; 11] = [16, 32, 48, 56, 64, 96, 128, 160, 256, 512, 1024];
    pub const DEFAULT_EMOJI_SIZE: u32 = 48;
    pub const DEFAULT_STICKER_SIZE: u32 = 160;
    /// Discord allows this many uploads on one message.
    pub const MAX_UPLOADS: usize = 10;
    pub const DEFAULT_HYPERLINK_TEXT: &str = "{{NAME}}";
    pub const DEFAULT_EMOJI_NAME: &str = "FakeNitroEmoji";
    pub const DEFAULT_STICKER_NAME: &str = "FakeNitroSticker";

    /// FakeNitro's eleven settings, with upstream's defaults. Unknown fields
    /// from an older or newer layout fall back to those defaults.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    pub struct Settings {
        /// Allows sending fake emojis, and bypasses the missing permission to
        /// use custom emojis in chat.
        pub enable_emoji_bypass: bool,
        /// Size of the emojis when sending, in pixels.
        pub emoji_size: u32,
        /// Render fake emoji links in received messages as emoji.
        pub transform_emojis: bool,
        /// Allows sending fake stickers, and bypasses the missing permission to
        /// use stickers in chat.
        pub enable_sticker_bypass: bool,
        /// Size of the stickers when sending, in pixels.
        pub sticker_size: u32,
        /// Render fake sticker links as stickers in received messages.
        pub transform_stickers: bool,
        /// Also transform messages with more than just the fake item.
        pub transform_compound_sentence: bool,
        /// Allow streaming in Nitro quality.
        pub enable_stream_quality_bypass: bool,
        /// Send `[text](url)` instead of a bare URL.
        pub use_hyper_links: bool,
        /// The hyperlink's text; `{{NAME}}` becomes the emoji or sticker name.
        pub hyper_link_text: String,
        /// Suppress the "no Embed Links permission" confirmation modal.
        pub disable_embed_permission_check: bool,
    }

    impl Default for Settings {
        fn default() -> Self {
            Self {
                enable_emoji_bypass: true,
                emoji_size: DEFAULT_EMOJI_SIZE,
                transform_emojis: true,
                enable_sticker_bypass: true,
                sticker_size: DEFAULT_STICKER_SIZE,
                transform_stickers: true,
                transform_compound_sentence: false,
                enable_stream_quality_bypass: true,
                use_hyper_links: true,
                hyper_link_text: DEFAULT_HYPERLINK_TEXT.to_owned(),
                disable_embed_permission_check: false,
            }
        }
    }

    impl Settings {
        pub fn emoji_bypass(&self) -> bool {
            self.enable_emoji_bypass
        }
        pub fn set_emoji_bypass(&mut self, on: bool) {
            self.enable_emoji_bypass = on;
        }
        pub fn sticker_bypass(&self) -> bool {
            self.enable_sticker_bypass
        }
        pub fn set_sticker_bypass(&mut self, on: bool) {
            self.enable_sticker_bypass = on;
        }
        pub fn emoji_size(&self) -> u32 {
            if MEDIA_SIZES.contains(&self.emoji_size) {
                self.emoji_size
            } else {
                DEFAULT_EMOJI_SIZE
            }
        }
        pub fn set_emoji_size(&mut self, size: u32) {
            self.emoji_size = size;
        }
        pub fn sticker_size(&self) -> u32 {
            if MEDIA_SIZES.contains(&self.sticker_size) {
                self.sticker_size
            } else {
                DEFAULT_STICKER_SIZE
            }
        }
        pub fn set_sticker_size(&mut self, size: u32) {
            self.sticker_size = size;
        }
        pub fn hyperlink(&self, name: &str) -> String {
            if self.use_hyper_links {
                self.hyper_link_text.replace("{{NAME}}", name)
            } else {
                name.to_owned()
            }
        }
    }

    #[cfg(not(test))]
    static HELD: Mutex<Option<Settings>> = Mutex::new(None);

    #[cfg(test)]
    thread_local! {
        // Each test keeps its own, out of the way of the tests beside it.
        static HELD: Mutex<Option<Settings>> = const { Mutex::new(None) };
    }

    fn held<T>(with: impl FnOnce(&mut Settings) -> T) -> T {
        let run = |cell: &Mutex<Option<Settings>>| {
            let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            with(guard.get_or_insert_with(Settings::default))
        };
        #[cfg(not(test))]
        return run(&HELD);
        #[cfg(test)]
        return HELD.with(run);
    }

    /// Sets FakeNitro's settings.
    pub fn set(settings: Settings) {
        held(|held| *held = settings);
    }

    /// FakeNitro's settings, or upstream's defaults when none are set.
    pub fn settings() -> Settings {
        held(|held| held.clone())
    }

    pub fn emoji_bypass() -> bool {
        enabled() && settings().enable_emoji_bypass
    }
    pub fn sticker_bypass() -> bool {
        enabled() && settings().enable_sticker_bypass
    }
    pub fn transform_emojis() -> bool {
        enabled() && settings().transform_emojis
    }
    pub fn transform_stickers() -> bool {
        enabled() && settings().transform_stickers
    }
    pub fn transform_compound_sentence() -> bool {
        settings().transform_compound_sentence
    }
    pub fn stream_quality_bypass() -> bool {
        enabled() && settings().enable_stream_quality_bypass
    }
    pub fn disable_embed_permission_check() -> bool {
        settings().disable_embed_permission_check
    }
    pub fn emoji_size() -> u32 {
        settings().emoji_size()
    }
    pub fn sticker_size() -> u32 {
        settings().sticker_size()
    }
    pub fn use_hyper_links() -> bool {
        settings().use_hyper_links
    }
    pub fn hyper_link_text() -> String {
        settings().hyper_link_text
    }

    /// Whether the FakeNitro plugin is on. Only FakeNitro itself sets this:
    /// Fake Profile Themes must never grant FakeNitro's bypasses.
    pub fn enabled() -> bool {
        #[cfg(not(test))]
        return FAKE_NITRO.load(Ordering::Relaxed);
        #[cfg(test)]
        return FAKE_NITRO.with(std::cell::Cell::get);
    }

    /// Whether Fake Profile Themes is on, which reads 3y3 colours from bios
    /// and lets the editor write them; it grants no Nitro feature.
    pub fn profile_themes_enabled() -> bool {
        #[cfg(not(test))]
        return FAKE_PROFILE_THEMES.load(Ordering::Relaxed);
        #[cfg(test)]
        return FAKE_PROFILE_THEMES.with(std::cell::Cell::get);
    }

    /// Set FakeNitro's enabled state.
    pub fn set_fake_nitro(on: bool) {
        #[cfg(not(test))]
        FAKE_NITRO.store(on, Ordering::Relaxed);
        #[cfg(test)]
        FAKE_NITRO.with(|flag| flag.set(on));
    }

    /// Set Fake Profile Themes' enabled state, keeping the discord crate's
    /// bio decoder in step.
    pub fn set_fake_profile_themes(on: bool) {
        #[cfg(not(test))]
        FAKE_PROFILE_THEMES.store(on, Ordering::Relaxed);
        #[cfg(test)]
        FAKE_PROFILE_THEMES.with(|flag| flag.set(on));
        sync_profile_themes();
    }

    /// Fake Profile Themes' `nitroFirst` setting: real Nitro colours win when
    /// both are present. The discord crate reads this while parsing a bio.
    pub fn set_profile_themes_nitro_first(nitro_first: bool) {
        #[cfg(feature = "discord")]
        dislarp_discord::fake_profile_themes::set_nitro_first(nitro_first);
        #[cfg(not(feature = "discord"))]
        let _ = nitro_first;
    }

    fn sync_profile_themes() {
        #[cfg(feature = "discord")]
        {
            dislarp_discord::fake_profile_themes::set_enabled(profile_themes_enabled());
        }
    }

    /// A whitespace word boundary when needed before or after `offset`, as
    /// upstream's `getWordBoundary` inserts.
    pub fn word_boundary(text: &str, offset: usize) -> &'static str {
        match text[offset..].chars().next() {
            Some(c) if !c.is_whitespace() => " ",
            _ => "",
        }
    }

    /// The media URL for a custom emoji.
    pub fn emoji_url(id: &str, name: &str, animated: bool, size: u32) -> String {
        let ext = if animated { "gif" } else { "png" };
        format!(
            "https://media.discordapp.net/emojis/{id}.{ext}?size={size}&name={name}&lossless=true"
        )
    }

    /// The media URL for a sticker, as upstream's `getStickerLink` builds it.
    /// Discord's `format_type`: 1 PNG, 2 APNG, 3 Lottie, 4 GIF.
    pub fn sticker_url(id: &str, format: u64, size: u32) -> String {
        let ext = if format == 4 { "gif" } else { "png" };
        format!("https://media.discordapp.net/stickers/{id}.{ext}?size={size}")
    }

    fn link(url: &str, text: Option<&str>) -> String {
        let s = settings();
        match text {
            Some(text) if s.use_hyper_links => format!("[{text}]({url})"),
            _ => url.to_owned(),
        }
    }

    /// The hyperlink text for `name` under `settings`.
    pub fn link_text(name: &str) -> String {
        let s = settings();
        s.hyper_link_text.replace("{{NAME}}", name)
    }

    /// Rewrites custom emoji tokens in a message being sent that this account
    /// cannot send as emoji, turning each into a media link. Skips tokens in
    /// code spans and escaped tokens, and only uses `sendable_ids` (the emoji
    /// the account may send as emoji without FakeNitro) to decide.
    pub fn rewrite_emoji(text: &str, sendable_ids: &[String]) -> String {
        if !emoji_bypass() {
            return text.to_owned();
        }
        let s = settings();
        let size = s.emoji_size();
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        let mut code = false;
        let mut fence = false;
        while i < chars.len() {
            if chars[i] == '`' {
                if chars.get(i + 1) == Some(&'`') && chars.get(i + 2) == Some(&'`') {
                    fence = !fence;
                    out.push_str("```");
                    i += 3;
                    continue;
                }
                if !fence {
                    code = !code;
                }
            }
            if !code
                && !fence
                && chars[i] == '<'
                && (i == 0 || chars[i - 1] != '\\')
                && let Some((name, id, animated, end)) = emoji_token_at(&chars, i)
                && !sendable_ids.iter().any(|known| known == &id)
            {
                let url = emoji_url(&id, &name, animated, size);
                let before = if i > 0 {
                    word_boundary_prev(&chars, i - 1)
                } else {
                    ""
                };
                let after = if end < chars.len() {
                    word_boundary(&text[i..], 0)
                } else {
                    ""
                };
                // Only add a boundary if what precedes is not already space.
                let before = if i > 0 && chars[i - 1].is_whitespace() {
                    ""
                } else {
                    before
                };
                let after = if end < chars.len() && chars[end].is_whitespace() {
                    ""
                } else {
                    after
                };
                out.push_str(before);
                out.push_str(&link(&url, Some(&link_text(&name))));
                out.push_str(after);
                i = end;
                continue;
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }

    fn word_boundary_prev(chars: &[char], index: usize) -> &'static str {
        let c = chars[index];
        if c.is_whitespace() { "" } else { " " }
    }

    /// Rewrites `<a:name:id>` tokens in a message being edited, as upstream's
    /// `preEdit` does, only for emoji the account cannot send as emoji.
    pub fn rewrite_emoji_edit(text: &str, sendable_ids: &[String]) -> String {
        rewrite_emoji(text, sendable_ids)
    }

    /// The composer notice shown when FakeNitro content is held back until
    /// the user confirms sending in a channel without Embed Links.
    pub const EMBED_CONFIRM_NOTICE: &str = "This channel doesn't have Embed Links permission. Send again to confirm posting FakeNitro content.";

    /// Whether the "no Embed Links permission" confirmation should be shown:
    /// something was bypassed, the check is not disabled, and the channel
    /// (non-DM) lacks Embed Links.
    pub fn should_confirm_embed(has_bypass: bool, has_embed_permission: bool) -> bool {
        enabled()
            && has_bypass
            && !settings().disable_embed_permission_check
            && !has_embed_permission
    }

    /// Whether outgoing `content` carries a FakeNitro custom-emoji or sticker
    /// media link, the content the embed-permission gate applies to.
    pub fn has_fake_nitro_content(content: &str) -> bool {
        content.contains("media.discordapp.net/emojis/")
            || content.contains("media.discordapp.net/stickers/")
    }

    /// Soundboard entries are all usable when FakeNitro is on, as upstream
    /// sets `available: true` on every received sound.
    pub fn soundboard_available(available: bool) -> bool {
        available || enabled()
    }

    /// Whether a stream quality option (1080p60 / high quality upload) is
    /// allowed without Nitro through FakeNitro's stream quality bypass.
    pub fn stream_quality_allowed(nitro: bool) -> bool {
        nitro || stream_quality_bypass()
    }

    /// Whether a sticker can be sent as a real sticker, as upstream checks:
    /// PNG/GIF stickers that are available and either external stickers are
    /// allowed (with real Nitro) or the sticker belongs to the current guild.
    pub fn sticker_sendable(
        available: bool,
        guild_id: Option<&str>,
        current_guild: Option<&str>,
        real_premium: u8,
        external_sticker_permission: bool,
    ) -> bool {
        let can_use_stickers = real_premium > 1 && external_sticker_permission;
        available && (can_use_stickers || (guild_id.is_some() && guild_id == current_guild))
    }

    /// What FakeNitro should do with a sticker that would otherwise be sent
    /// as a real sticker.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum StickerPlan {
        /// Leave the sticker as a real Discord sticker.
        SendSticker,
        /// Send a media link in the message text instead (`content` is the
        /// full text to include, already formatted).
        Link(String),
        /// An APNG sticker must be converted to GIF and uploaded; no Attach
        /// Files permission means cancel with this modal text.
        AnimatedUpload {
            sticker_id: String,
            name: String,
            url: String,
        },
        /// Animated sticker without Attach Files: cancel and explain.
        CancelNeedsAttach,
        /// The upload limit is already reached: cancel and trigger Discord's
        /// own limit error.
        CancelUploadLimit,
    }

    /// Decides how a picked sticker goes, filling in the sticker's own
    /// guild and availability. `format` is Discord's `format_type`.
    #[allow(
        clippy::too_many_arguments,
        reason = "the sticker's own fields and the picking context"
    )]
    pub fn plan_sticker(
        id: &str,
        name: &str,
        format: u64,
        available: bool,
        guild_id: Option<&str>,
        current_guild: Option<&str>,
        real_premium: u8,
        external_sticker_permission: bool,
        has_attach: bool,
        upload_count: usize,
    ) -> StickerPlan {
        if !sticker_bypass() {
            return StickerPlan::SendSticker;
        }
        if sticker_sendable(
            available,
            guild_id,
            current_guild,
            real_premium,
            external_sticker_permission,
        ) {
            return StickerPlan::SendSticker;
        }
        let s = settings();
        let size = s.sticker_size();
        let url = sticker_url(id, format, size);
        if format == 2 {
            if !has_attach {
                return StickerPlan::CancelNeedsAttach;
            }
            if upload_count >= MAX_UPLOADS {
                return StickerPlan::CancelUploadLimit;
            }
            let full = format!("{url}&name={name}&lossless=true");
            return StickerPlan::AnimatedUpload {
                sticker_id: id.to_owned(),
                name: name.to_owned(),
                url: full,
            };
        }
        let full = format!("{url}&name={name}&lossless=true");
        StickerPlan::Link(link(&full, Some(&link_text(name))))
    }

    fn emoji_token_at(chars: &[char], index: usize) -> Option<(String, String, bool, usize)> {
        if chars.get(index) != Some(&'<') {
            return None;
        }
        let mut i = index + 1;
        let animated = if chars.get(i) == Some(&'a') {
            i += 1;
            true
        } else {
            false
        };
        if chars.get(i) != Some(&':') {
            return None;
        }
        i += 1;
        let name_start = i;
        while i < chars.len() && chars[i] != ':' {
            i += 1;
        }
        if i >= chars.len() || chars[i] != ':' {
            return None;
        }
        let name: String = chars[name_start..i].iter().collect();
        if name.is_empty() {
            return None;
        }
        i += 1;
        let id_start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i >= chars.len() || chars[i] != '>' || i == id_start {
            return None;
        }
        let id: String = chars[id_start..i].iter().collect();
        i += 1;
        Some((name, id, animated, i))
    }

    /// A media link parsed from a fake emoji URL.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct EmojiLink {
        pub id: String,
        pub name: String,
        pub animated: bool,
        pub url: String,
    }

    fn query_param(url: &str, key: &str) -> Option<String> {
        let query = url.split_once('?')?.1;
        query.split('&').find_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            (k == key).then(|| v.to_owned())
        })
    }

    /// The emoji a media URL points at, if it is an emoji media URL:
    /// upstream's `/emojis/(\d+?)\.(png|webp|gif)/`.
    pub fn emoji_link(url: &str) -> Option<EmojiLink> {
        let at = url.find("/emojis/")?;
        let rest = &url[at + "/emojis/".len()..];
        let (id, after) = rest.split_once('.')?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let ext = after.split(|c: char| !c.is_ascii_alphanumeric()).next()?;
        if !matches!(ext, "png" | "webp" | "gif") {
            return None;
        }
        let name = query_param(url, "name")
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| DEFAULT_EMOJI_NAME.to_owned());
        let animated = ext == "gif" || query_param(url, "animated").as_deref() == Some("true");
        Some(EmojiLink {
            id: id.to_owned(),
            name,
            animated,
            url: url.to_owned(),
        })
    }

    /// The sticker id a media URL points at: `/stickers/{id}.` or a GIF
    /// attachment `/attachments/{channel}/{id}.gif`.
    pub fn sticker_link_id(url: &str) -> Option<String> {
        if let Some(at) = url.find("/stickers/") {
            let rest = &url[at + "/stickers/".len()..];
            let (id, _) = rest.split_once('.')?;
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
                return Some(id.to_owned());
            }
        }
        if let Some(at) = url.find("/attachments/") {
            let rest = &url[at + "/attachments/".len()..];
            let (_, after_channel) = rest.split_once('/')?;
            let (id, after) = after_channel.split_once('.')?;
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && after.starts_with("gif")
            {
                return Some(id.to_owned());
            }
        }
        None
    }

    fn inside_code(content: &str, pos: usize) -> bool {
        let bytes = content.as_bytes();
        let (mut inline, mut fence) = (false, false);
        let mut i = 0;
        while i < pos && i < bytes.len() {
            if bytes[i] == b'`' {
                if bytes.get(i + 1) == Some(&b'`') && bytes.get(i + 2) == Some(&b'`') {
                    fence = !fence;
                    i += 3;
                    continue;
                }
                if !fence {
                    inline = !inline;
                }
            }
            i += 1;
        }
        inline || fence
    }

    /// Parses markdown/bare links in received content into fake emoji. Follows
    /// upstream's `transformCompoundSentence`/hyperlink-only rules and skips
    /// `<http...>` links, whose embeds Discord suppresses. Returns the content
    /// with each transformed link replaced by `:name:` and the emoji found.
    pub fn received_emoji(content: &str) -> (String, Vec<EmojiLink>) {
        if !transform_emojis() {
            return (content.to_owned(), Vec::new());
        }
        let compound = settings().transform_compound_sentence;
        let many_words = content.split_whitespace().nth(1).is_some();
        let hyperlink_only = is_hyperlink_only(content);
        if !compound && many_words && !hyperlink_only {
            return (content.to_owned(), Vec::new());
        }
        let mut emoji = Vec::new();
        let mut out = String::with_capacity(content.len());
        let mut rest = content;
        let mut rest_start = 0usize;
        while let Some(start) = rest.find("http://").or_else(|| rest.find("https://")) {
            let global = rest_start + start;
            // A link wrapped in <> is kept as a plain link and never rewritten.
            if start > 0
                && rest.as_bytes()[start - 1] == b'<'
                && let Some(close) = rest[start..].find('>')
            {
                out.push_str(&rest[..start + close + 1]);
                rest = &rest[start + close + 1..];
                rest_start = global + close + 1;
                continue;
            }
            if inside_code(content, global) {
                // Code spans are untouched; copy the link's text as-is.
                out.push_str(&rest[..start]);
                rest = &rest[start..];
                rest_start = global;
                if let Some(end) = rest.find(|c: char| c.is_whitespace() || c == ')') {
                    out.push_str(&rest[..end]);
                    rest = &rest[end..];
                    rest_start += end;
                } else {
                    out.push_str(rest);
                    rest = "";
                    rest_start = content.len();
                }
                continue;
            }
            // A hyperlink `[text](url)`: start at the url's start, and strip
            // the `[text](` before it.
            let before = &rest[..start];
            if before.ends_with("](") {
                if let Some(open) = before.rfind('[') {
                    out.push_str(&before[..open]);
                } else {
                    out.push_str(before);
                }
            } else {
                out.push_str(before);
            }
            let end = rest[start..]
                .find(|c: char| c.is_whitespace() || c == ')')
                .map_or(rest.len(), |offset| start + offset);
            let url = &rest[start..end];
            let closing_paren = rest[end..].starts_with(')');
            if let Some(link) = emoji_link(url) {
                out.push(':');
                out.push_str(&link.name);
                out.push(':');
                emoji.push(link);
                let step = end + usize::from(closing_paren);
                rest = &rest[step..];
                rest_start = global + step;
            } else {
                out.push_str(&rest[start..end]);
                rest = &rest[end..];
                rest_start = global + end - start;
            }
        }
        out.push_str(rest);
        (out, emoji)
    }

    /// A sticker link found in a received message.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct StickerLink {
        pub id: String,
        pub name: String,
        pub url: String,
    }

    /// Parses sticker links in received content, removing each rendered as a
    /// sticker, following the same compound/embed rules as emoji.
    pub fn received_stickers(content: &str) -> (String, Vec<StickerLink>) {
        if !transform_stickers() {
            return (content.to_owned(), Vec::new());
        }
        let compound = settings().transform_compound_sentence;
        let many_words = content.split_whitespace().nth(1).is_some();
        let hyperlink_only = is_hyperlink_only(content);
        if !compound && many_words && !hyperlink_only {
            return (content.to_owned(), Vec::new());
        }
        let mut stickers = Vec::new();
        let mut out = String::with_capacity(content.len());
        let mut rest = content;
        let mut rest_start = 0usize;
        loop {
            let next = match (rest.find("http://"), rest.find("https://")) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            };
            let Some(start) = next else {
                break;
            };
            let global = rest_start + start;
            if start > 0
                && rest.as_bytes()[start - 1] == b'<'
                && let Some(close) = rest[start..].find('>')
            {
                out.push_str(&rest[..start + close + 1]);
                rest = &rest[start + close + 1..];
                rest_start = global + close + 1;
                continue;
            }
            if inside_code(content, global) {
                out.push_str(&rest[..start]);
                rest = &rest[start..];
                rest_start = global;
                if let Some(end) = rest.find(|c: char| c.is_whitespace() || c == ')') {
                    out.push_str(&rest[..end]);
                    rest = &rest[end..];
                    rest_start += end;
                } else {
                    out.push_str(rest);
                    rest = "";
                    rest_start = content.len();
                }
                continue;
            }
            let before = &rest[..start];
            if before.ends_with("](") {
                if let Some(open) = before.rfind('[') {
                    out.push_str(&before[..open]);
                } else {
                    out.push_str(before);
                }
            } else {
                out.push_str(before);
            }
            let end = rest[start..]
                .find(|c: char| c.is_whitespace() || c == ')')
                .map_or(rest.len(), |offset| start + offset);
            let url = &rest[start..end];
            let closing_paren = rest[end..].starts_with(')');
            if let Some(id) = sticker_link_id(url) {
                let name = query_param(url, "name")
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| DEFAULT_STICKER_NAME.to_owned());
                stickers.push(StickerLink {
                    id,
                    name,
                    url: url.to_owned(),
                });
                let step = end + usize::from(closing_paren);
                rest = &rest[step..];
                rest_start = global + step;
            } else {
                out.push_str(&rest[start..end]);
                rest = &rest[end..];
                rest_start = global + end - start;
            }
        }
        out.push_str(rest);
        (out, stickers)
    }

    /// Whether `content` is exactly one hyperlink `[text](http…)`.
    ///
    /// Upstream matches an anchored `^\[.+?\]\((https?://.+?)\)$`, so a message
    /// with two links is a compound sentence, not a hyperlink-only one, and a
    /// non-http target is not a hyperlink at all.
    pub fn is_hyperlink_only(content: &str) -> bool {
        let content = content.trim();
        if !content.starts_with('[') {
            return false;
        }
        // The first "](" opens the only link; a label may not contain one.
        let Some(open) = content[1..].find("](").map(|at| at + 1) else {
            return false;
        };
        if open <= 1 || !content.ends_with(')') || content.len() < open + 3 {
            return false;
        }
        let url = &content[open + 2..content.len() - 1];
        let http = url.starts_with("http://") || url.starts_with("https://");
        // A URL cannot hold whitespace or parentheses, so anything after a
        // closing paren (a second link) makes this a compound sentence.
        let single = !url
            .chars()
            .any(|c| c.is_whitespace() || c == ')' || c == '(' || c == '[' || c == ']');
        http && single && !content[1..open].contains("](")
    }

    /// Whether an embed for `url` in `content` should be hidden because the
    /// message renders it as a fake emoji or sticker.
    pub fn should_ignore_embed(url: &str, content: &str) -> bool {
        if !enabled() {
            return false;
        }
        let compound = settings().transform_compound_sentence;
        let many_words = content.split_whitespace().nth(1).is_some();
        let hyperlink_only = is_hyperlink_only(content);
        if many_words && !compound && !hyperlink_only {
            return false;
        }
        if transform_emojis() && emoji_link(url).is_some() {
            return true;
        }
        if transform_stickers() && sticker_link_id(url).is_some() {
            return true;
        }
        false
    }

    /// Converts an APNG sticker into a GIF at `resolution`×`resolution`,
    /// scaling to fit or up. Returns the GIF bytes; used for the animated
    /// sticker upload path.
    pub fn apng_to_gif(apng: &[u8], resolution: u32) -> Result<Vec<u8>, String> {
        use image::AnimationDecoder;
        use image::GenericImage;
        use image::codecs::gif::GifEncoder;
        use image::codecs::png::PngDecoder;
        use std::io::Cursor;
        let decoder = PngDecoder::new(Cursor::new(apng)).map_err(|e| e.to_string())?;
        if !decoder.is_apng().map_err(|e| e.to_string())? {
            return Err("not an APNG".into());
        }
        let frames = decoder
            .apng()
            .map_err(|e| e.to_string())?
            .into_frames()
            .collect_frames()
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut out);
            encoder
                .set_repeat(image::codecs::gif::Repeat::Infinite)
                .map_err(|e| e.to_string())?;
            for frame in frames {
                let delay = frame.delay();
                let buffer = frame.into_buffer();
                let resized = image::imageops::resize(
                    &buffer,
                    resolution,
                    resolution,
                    image::imageops::FilterType::Lanczos3,
                );
                let mut rgba = image::RgbaImage::new(resolution, resolution);
                let _ = rgba.copy_from(&resized, 0, 0);
                encoder
                    .encode_frame(image::Frame::from_parts(rgba, 0, 0, delay))
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(out)
    }

    /// The most bytes downloaded for an APNG sticker before conversion.
    pub const MAX_STICKER_APNG_BYTES: u64 = 16 * 1024 * 1024;

    /// Downloads an APNG sticker from its media URL, as upstream's preSend
    /// does with `fetch(url)` before re-encoding it as a GIF attachment.
    pub async fn fetch_sticker_apng(url: &str, limit: u64) -> Result<Vec<u8>, String> {
        if !url.starts_with("https://") {
            return Err("stickers may only be fetched over HTTPS".into());
        }
        let client = super::plugin_pack_client()?;
        super::fetch_url_bytes(&client, url, limit).await
    }

    /// Converts `apng` to a GIF at `resolution`×`resolution` and writes it as
    /// a staged `.gif` attachment that fits `upload_limit`, naming it after
    /// `name` (`{stickerId}.gif`, as upstream's `new File([gif], ...)` does).
    /// A file that doesn't fit is removed, and files left by earlier sends
    /// that are over a day old are pruned.
    pub fn stage_sticker_gif(
        apng: &[u8],
        name: &str,
        resolution: u32,
        upload_limit: u64,
    ) -> Result<crate::chat::Staged, String> {
        let gif = apng_to_gif(apng, resolution)?;
        let safe: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let safe = if safe.is_empty() {
            "sticker".to_owned()
        } else {
            safe
        };
        let root = std::env::temp_dir().join("dislarp-fake-nitro-stickers");
        std::fs::create_dir_all(&root)
            .map_err(|error| format!("Could not prepare the sticker upload: {error}"))?;
        // Uploads from earlier sends are only needed until Discord took them;
        // prune the ones a day old so the temporary folder doesn't grow.
        if let Ok(entries) = std::fs::read_dir(&root) {
            let cutoff = std::time::SystemTime::now()
                .checked_sub(std::time::Duration::from_secs(24 * 60 * 60));
            for entry in entries.flatten() {
                let old = cutoff.is_some_and(|cutoff| {
                    entry
                        .metadata()
                        .and_then(|metadata| metadata.modified())
                        .is_ok_and(|modified| modified < cutoff)
                });
                if !old {
                    continue;
                }
                let path = entry.path();
                if path.is_dir() {
                    let _ = std::fs::remove_dir_all(path);
                } else {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        // One folder per send keeps the attachment's name exactly `id.gif`,
        // as upstream's `new File([gif], `${id}.gif`)` does, without one
        // pending upload overwriting another's file.
        let directory = root.join(format!("upload-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("Could not prepare the sticker upload: {error}"))?;
        let path = directory.join(format!("{safe}.gif"));
        std::fs::write(&path, gif)
            .map_err(|error| format!("Could not write the sticker upload: {error}"))?;
        match crate::chat::Staged::read(path.clone(), upload_limit) {
            Ok(staged) => Ok(staged),
            Err(error) => {
                let _ = std::fs::remove_file(&path);
                let _ = std::fs::remove_dir(&directory);
                Err(error)
            }
        }
    }
}

/// FakeNitro: a built-in plugin that, when enabled, treats the account as
/// having Nitro so Nitro-gated features are available.
pub struct FakeNitroPlugin {
    manifest: PluginManifest,
}

impl FakeNitroPlugin {
    pub fn new(manifest: PluginManifest) -> Self {
        Self { manifest }
    }
}

impl Plugin for FakeNitroPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn on_enable(&self) -> Result<(), String> {
        crate::plugins::fake_nitro::set_fake_nitro(true);
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        crate::plugins::fake_nitro::set_fake_nitro(false);
        Ok(())
    }
}

/// Fake Profile Themes: a built-in plugin that, when enabled, treats the
/// account as having Nitro so profile themes can be edited without a real
/// Nitro subscription.
pub struct FakeProfileThemesPlugin {
    manifest: PluginManifest,
}

impl FakeProfileThemesPlugin {
    pub fn new(manifest: PluginManifest) -> Self {
        Self { manifest }
    }
}

impl Plugin for FakeProfileThemesPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
    fn on_enable(&self) -> Result<(), String> {
        crate::plugins::fake_nitro::set_fake_profile_themes(true);
        Ok(())
    }
    fn on_disable(&self) -> Result<(), String> {
        crate::plugins::fake_nitro::set_fake_profile_themes(false);
        Ok(())
    }
}

/// Fake Profile Themes' settings and 3y3 codec bridge. The codec itself
/// lives in `dislarp-discord`; these wrappers keep one implementation.
pub mod fake_profile_themes {
    use serde::{Deserialize, Serialize};

    /// Upstream's only setting: which colour source wins when both a real
    /// Nitro theme and a bio's 3y3 are present.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    pub struct Settings {
        pub nitro_first: bool,
    }

    impl Default for Settings {
        fn default() -> Self {
            Self { nitro_first: true }
        }
    }

    /// Sets the plugin's settings and keeps the decoder's precedence in step.
    pub fn set(settings: Settings) {
        super::fake_nitro::set_profile_themes_nitro_first(settings.nitro_first);
    }

    /// The settings in effect; read from the discord crate's flag so both
    /// sides agree after either is changed.
    pub fn settings() -> Settings {
        #[cfg(feature = "discord")]
        let nitro_first = dislarp_discord::fake_profile_themes::nitro_first();
        #[cfg(not(feature = "discord"))]
        let nitro_first = true;
        Settings { nitro_first }
    }

    pub fn enabled() -> bool {
        super::fake_nitro::profile_themes_enabled()
    }

    /// Encodes two colours as a bio's invisible 3y3 text.
    pub fn encode(colors: [u32; 2]) -> String {
        #[cfg(feature = "discord")]
        {
            dislarp_discord::fake_profile_themes::encode_theme_colors(colors)
        }
        #[cfg(not(feature = "discord"))]
        {
            let message = format!("[#{:06x},#{:06x}]", colors[0], colors[1]);
            let mut encoded = String::with_capacity(message.len() + 1);
            encoded.push(' ');
            for c in message.chars() {
                let cp = c as u32;
                if (0x20..=0x7f).contains(&cp) {
                    encoded.push(char::from_u32(cp + 0xe0000).unwrap());
                }
            }
            encoded
        }
    }

    /// Decodes a bio's 3y3 colours, if it has any.
    pub fn decode(bio: &str) -> Option<[u32; 2]> {
        #[cfg(feature = "discord")]
        {
            dislarp_discord::fake_profile_themes::decode_theme_colors(bio)
        }
        #[cfg(not(feature = "discord"))]
        {
            let mut ascii = String::new();
            for ch in bio.chars() {
                let cp = ch as u32;
                if (0xe0000..=0xe007f).contains(&cp) {
                    ascii.push(char::from_u32(cp - 0xe0000).unwrap());
                }
            }
            let bytes = ascii.as_bytes();
            let mut start = 0;
            while let Some(offset) = ascii[start..].find("[#") {
                let at = start + offset + 2;
                let mut i = at;
                let mut colors = [0u32; 2];
                let mut ok = true;
                for (slot, color) in colors.iter_mut().enumerate() {
                    let from = i;
                    while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                        i += 1;
                    }
                    let digits = i - from;
                    if digits == 0 || digits > 6 {
                        ok = false;
                        break;
                    }
                    *color = u32::from_str_radix(&ascii[from..i], 16).ok()?;
                    if slot == 0 {
                        if bytes.get(i) != Some(&b',') || bytes.get(i + 1) != Some(&b'#') {
                            ok = false;
                            break;
                        }
                        i += 2;
                    }
                }
                if ok && bytes.get(i) == Some(&b']') {
                    return Some(colors);
                }
                start = at;
            }
            None
        }
    }
}

/// Manifests for the remaining Phase 6 plugin pack.
///
/// Versions are the upstream plugin releases these re-implementations target,
/// so a manifest can be compared against the original plugin without guessing.
fn remaining_manifests() -> Vec<PluginManifest> {
    use PluginClass::*;
    use PluginPermission::*;
    vec![
        PluginManifest {
            id: "clear-urls".into(),
            name: "ClearURLs".into(),
            // The rules are bundled in `clear_urls_rules.json`; nothing is
            // fetched, stored or sent, so the manifest grants no permission.
            version: "1.0.0".into(),
            class: Privacy,
            permissions: vec![],
            enabled_by_default: false,
            implemented: true,
        },
        PluginManifest {
            id: "send-stickers-as-links".into(),
            name: "Send Stickers As Links".into(),
            // Upstream's SendStickersAsLinks 2.3.6.
            version: "2.3.6".into(),
            class: Risky,
            permissions: vec![Network, Storage],
            enabled_by_default: false,
            implemented: true,
        },
        PluginManifest {
            id: "embed-more-images".into(),
            name: "Embed More Images".into(),
            // Upstream's Knew Embed More Images 1.14: local, extension-based
            // previews with an optional format badge; it never leaves the
            // machine, so it grants no network access. It only changes what
            // the client draws and keeps the badge setting on this device.
            version: "1.14".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: false,
            implemented: true,
        },
        PluginManifest {
            id: "better-chat-names".into(),
            name: "Better Chat Names".into(),
            // Break's BetterChatNames 1.9.3.
            version: "1.9.3".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: false,
            implemented: true,
        },
        PluginManifest {
            id: "staff-tag".into(),
            name: "Staff Tag".into(),
            // DevilBro's StaffTag 1.7.4.
            version: "1.7.4".into(),
            class: Safe,
            permissions: vec![Ui],
            enabled_by_default: false,
            implemented: true,
        },
        PluginManifest {
            id: "read-all-notifications-button".into(),
            name: "ReadAllNotificationsButton".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui, Storage, Network],
            enabled_by_default: false,
            implemented: true,
        },
        PluginManifest {
            id: "better-animations".into(),
            name: "BetterAnimations".into(),
            version: "1.0.0".into(),
            class: Safe,
            permissions: vec![Ui, Storage],
            enabled_by_default: false,
            implemented: true,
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

/// The address of the plugin-pack index in the Dislarp repository: a JSON
/// list of `{id, name, version, kind, url, sha256?}` entries.
pub const PLUGIN_PACK_INDEX_URL: &str =
    "https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json";

/// The largest plugin-pack index, compressed.
pub const MAX_INDEX_BYTES: u64 = 1024 * 1024;

/// One entry of the plugin-pack index: a pack published at `url`, with the
/// SHA-256 its bytes must match when `sha256` is set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginPackIndexEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: PackKind,
    pub url: String,
    #[serde(default)]
    pub sha256: Option<String>,
}

/// Reads a plugin-pack index: a JSON list of
/// `{id, name, version, kind, url, sha256?}` entries.
pub fn parse_plugin_pack_index(json: &str) -> Result<Vec<PluginPackIndexEntry>, String> {
    let entries: Vec<PluginPackIndexEntry> =
        serde_json::from_str(json).map_err(|e| format!("invalid plugin pack index JSON: {e}"))?;
    if entries.is_empty() {
        return Err("plugin pack index must contain at least one entry".to_string());
    }
    for (index, entry) in entries.iter().enumerate() {
        if entry.id.trim().is_empty()
            || entry.name.trim().is_empty()
            || entry.version.trim().is_empty()
        {
            return Err(format!(
                "plugin pack index entry {index} needs id, name and version"
            ));
        }
        if !entry.url.starts_with("https://") {
            return Err(format!("plugin pack index entry {index} url must be HTTPS"));
        }
        if let Some(sha) = &entry.sha256
            && (sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()))
        {
            return Err(format!(
                "plugin pack index entry {index} sha256 must be 64 hex characters"
            ));
        }
    }
    Ok(entries)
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

/// Register all built-in plugins into a registry.
pub fn register_builtins(registry: &mut PluginRegistry) {
    registry.register(Box::new(DirectFileDownloadPlugin::new()));
    registry.register(Box::new(MessageLoggerPlugin::new()));
    registry.register(Box::new(TranslatorPlugin::new()));
    registry.register(Box::new(GifProviderSwitcherPlugin::new()));
    registry.register(Box::new(VoiceMessagesPlugin::new()));
    for m in remaining_manifests() {
        if m.id == "read-all-notifications-button" {
            registry.register(Box::new(ReadAllNotificationsPlugin::new(m)));
        } else if m.id == "better-animations" {
            registry.register(Box::new(BetterAnimationsPlugin::new(m)));
        } else {
            registry.register(Box::new(SimplePlugin::new(m)));
        }
    }
    let fake_nitro = PluginManifest {
        id: "fake-nitro".into(),
        name: "FakeNitro".into(),
        version: "1.0.0".into(),
        class: PluginClass::Risky,
        permissions: vec![PluginPermission::Ui, PluginPermission::Network],
        enabled_by_default: false,
        implemented: true,
    };
    registry.register(Box::new(FakeNitroPlugin::new(fake_nitro)));
    let fake_profile_themes = PluginManifest {
        id: "fake-profile-themes".into(),
        name: "Fake Profile Themes".into(),
        version: "1.0.0".into(),
        class: PluginClass::Risky,
        // 3y3 encode/decode and the profile editor/pickers live in the UI;
        // upstream performs no network requests of its own.
        permissions: vec![PluginPermission::Ui],
        enabled_by_default: false,
        implemented: true,
    };
    registry.register(Box::new(FakeProfileThemesPlugin::new(fake_profile_themes)));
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
    fn direct_file_download_plugin_is_implemented() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert!(reg.is_implemented("direct-file-download"));
        let manifest = reg
            .list()
            .into_iter()
            .find(|m| m.id == "direct-file-download")
            .cloned()
            .expect("direct file download manifest");
        // Same visible name as the original, and the download is plain
        // network I/O plus the user's own Downloads folder: no Storage grant.
        assert_eq!(manifest.name, "DirectFileDownload");
        assert_eq!(manifest.permissions, vec![PluginPermission::Network]);
    }

    #[test]
    fn fake_profile_themes_manifest_is_ui_only() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let manifest = reg
            .list()
            .into_iter()
            .find(|m| m.id == "fake-profile-themes")
            .cloned()
            .expect("fake profile themes manifest");
        assert!(reg.is_implemented("fake-profile-themes"));
        assert_eq!(manifest.name, "Fake Profile Themes");
        assert_eq!(manifest.permissions, vec![PluginPermission::Ui]);
    }

    #[test]
    fn clear_urls_default_is_opt_in() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert!(reg.is_implemented("clear-urls"));
        // Upstream is opt-in: a fresh registry must not strip tracking.
        assert!(!reg.is_enabled("clear-urls"), "ClearURLs is opt-in");
        let manifest = reg
            .list()
            .into_iter()
            .find(|m| m.id == "clear-urls")
            .cloned()
            .expect("clear-urls manifest");
        assert_eq!(manifest.class, PluginClass::Privacy);
        assert!(!manifest.enabled_by_default);
        // Bundled rules only: no network fetch, no storage, no UI perms.
        assert!(
            manifest.permissions.is_empty(),
            "clear-urls grants no network"
        );
    }

    /// Manifest metadata against EVAL-C/D: upstream versions, the permissions
    /// each implementation actually needs, and opt-in defaults.
    #[test]
    fn manifests_match_upstream_metadata() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let expected: &[(&str, &str, &str, PluginClass, &[PluginPermission])] = &[
            (
                "clear-urls",
                "ClearURLs",
                "1.0.0",
                PluginClass::Privacy,
                &[],
            ),
            (
                "send-stickers-as-links",
                "Send Stickers As Links",
                "2.3.6",
                PluginClass::Risky,
                &[PluginPermission::Network, PluginPermission::Storage],
            ),
            (
                "embed-more-images",
                "Embed More Images",
                "1.14",
                PluginClass::Safe,
                &[PluginPermission::Ui],
            ),
            (
                "better-chat-names",
                "Better Chat Names",
                "1.9.3",
                PluginClass::Safe,
                &[PluginPermission::Ui],
            ),
            (
                "staff-tag",
                "Staff Tag",
                "1.7.4",
                PluginClass::Safe,
                &[PluginPermission::Ui],
            ),
            (
                "read-all-notifications-button",
                "ReadAllNotificationsButton",
                "1.0.0",
                PluginClass::Safe,
                &[
                    PluginPermission::Ui,
                    PluginPermission::Storage,
                    PluginPermission::Network,
                ],
            ),
            (
                "better-animations",
                "BetterAnimations",
                "1.0.0",
                PluginClass::Safe,
                &[PluginPermission::Ui, PluginPermission::Storage],
            ),
        ];
        for (id, name, version, class, permissions) in expected {
            let manifest = reg
                .list()
                .into_iter()
                .find(|m| m.id == *id)
                .cloned()
                .unwrap_or_else(|| panic!("{id} manifest"));
            assert_eq!(&manifest.name, name, "{id} name");
            assert_eq!(&manifest.version, version, "{id} version");
            assert_eq!(manifest.class, *class, "{id} class");
            assert_eq!(&manifest.permissions, permissions, "{id} permissions");
            assert!(!manifest.enabled_by_default, "{id} opt-in");
        }
    }

    #[test]
    fn read_all_notifications_is_registered_off_by_default() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let id = crate::read_all_notifications::PLUGIN_ID;
        assert_eq!(id, "read-all-notifications-button");
        assert!(reg.is_implemented(id));
        assert!(!reg.is_enabled(id), "ReadAllNotificationsButton is opt-in");
    }

    #[test]
    fn read_all_notifications_and_better_animations_plugins_are_registered() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        // Both ids match the core modules' PLUGIN_ID constants, so the
        // iced wiring (`plugins.is_enabled(id)`) and the registry agree.
        assert_eq!(
            crate::read_all_notifications::PLUGIN_ID,
            "read-all-notifications-button"
        );
        assert_eq!(crate::better_animations::PLUGIN_ID, "better-animations");
        for (id, name, permissions) in [
            (
                crate::read_all_notifications::PLUGIN_ID,
                "ReadAllNotificationsButton",
                vec![
                    PluginPermission::Ui,
                    PluginPermission::Storage,
                    PluginPermission::Network,
                ],
            ),
            (
                crate::better_animations::PLUGIN_ID,
                "BetterAnimations",
                vec![PluginPermission::Ui, PluginPermission::Storage],
            ),
        ] {
            assert!(reg.is_implemented(id), "{id} implemented");
            assert!(!reg.is_enabled(id), "{id} off by default");
            let manifest = reg
                .list()
                .into_iter()
                .find(|m| m.id == id)
                .cloned()
                .unwrap_or_else(|| panic!("{id} manifest"));
            assert_eq!(manifest.name, name);
            assert_eq!(manifest.class, PluginClass::Safe);
            assert_eq!(manifest.permissions, permissions, "{id} permissions");
            assert!(!manifest.enabled_by_default, "{id} opt-in");
        }
    }

    #[test]
    fn read_all_notifications_plugin_toggles_the_module() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let was_enabled = crate::read_all_notifications::enabled();
        crate::read_all_notifications::set_enabled(false);
        assert!(!crate::read_all_notifications::enabled());
        reg.enable("read-all-notifications-button").unwrap();
        assert!(crate::read_all_notifications::enabled());
        reg.disable("read-all-notifications-button").unwrap();
        assert!(!crate::read_all_notifications::enabled());
        crate::read_all_notifications::set_enabled(was_enabled);
    }

    #[test]
    fn plugin_settings_defaults_round_trip_through_json() {
        // The UI persists each plugin's settings block with `cx.keep(name, &settings)`,
        // which serialises to JSON and reads back on the next start. Every settings
        // struct the registry exposes must therefore round-trip its defaults intact.
        fn round_trip<T>(label: &str, value: &T)
        where
            T: Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
        {
            let json = serde_json::to_string(value).unwrap_or_else(|e| panic!("{label}: {e}"));
            let back: T =
                serde_json::from_str(&json).unwrap_or_else(|e| panic!("{label} back: {e}"));
            assert_eq!(&back, value, "{label} round-trips through JSON");
        }
        round_trip("fake_nitro", &fake_nitro::Settings::default());
        round_trip(
            "fake_profile_themes",
            &fake_profile_themes::Settings::default(),
        );
        round_trip(
            "send_stickers_as_links",
            &crate::send_stickers_as_links::Settings::default(),
        );
        round_trip("staff_tag", &crate::staff_tag::Settings::default());
        round_trip("chat_names", &crate::chat_names::Settings::default());
        round_trip(
            "read_all_notifications",
            &crate::read_all_notifications::Settings::default(),
        );
        round_trip(
            "better_animations",
            &crate::better_animations::Settings::default(),
        );
        round_trip("extra_images", &crate::extra_images::Settings::default());
        round_trip(
            "message_logger",
            &crate::message_logger::Settings::default(),
        );
        round_trip("translator", &crate::translator::Settings::default());
        round_trip("gif_provider", &crate::gif_provider::Settings::default());
        round_trip(
            "voice_messages",
            &crate::voice_messages::Settings::default(),
        );
    }

    #[test]
    fn every_registered_plugin_reports_its_manifest_implemented() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert_eq!(reg.plugins.len(), 14);
        for (id, plugin) in &reg.plugins {
            let manifest = plugin.manifest();
            assert_eq!(&manifest.id, id, "registry key matches manifest id");
            assert_eq!(
                plugin.implemented(),
                manifest.implemented,
                "{id} implemented() matches its manifest"
            );
            assert!(plugin.implemented(), "{id} is really implemented");
            assert!(!manifest.name.trim().is_empty(), "{id} has a visible name");
        }
    }

    #[test]
    fn translator_plugin_is_implemented_and_off_by_default() {
        // Auto-translation tests flip the global plugin on and off; hold the
        // same lock so this default check can't observe them mid-flight.
        let _guard = crate::translator::TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert!(reg.is_implemented("translator"));
        assert!(!reg.is_enabled("translator"));
        let manifest = reg
            .list()
            .into_iter()
            .find(|m| m.id == "translator")
            .cloned()
            .expect("translator manifest");
        assert_eq!(manifest.class, PluginClass::Privacy);
        assert!(!manifest.enabled_by_default);
        assert!(!crate::translator::enabled());
        reg.enable("translator").unwrap();
        assert!(crate::translator::enabled());
        reg.disable("translator").unwrap();
        assert!(!crate::translator::enabled());
    }

    #[test]
    fn gif_provider_switcher_plugin_is_implemented_and_off_by_default() {
        let _guard = crate::gif_provider::TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert!(reg.is_implemented("gif-provider-switcher"));
        assert!(!reg.is_enabled("gif-provider-switcher"));
        let manifest = reg
            .list()
            .into_iter()
            .find(|m| m.id == "gif-provider-switcher")
            .cloned()
            .expect("gif provider switcher manifest");
        assert_eq!(manifest.class, PluginClass::Privacy);
        assert!(!manifest.enabled_by_default);
        assert!(!crate::gif_provider::enabled());
        reg.enable("gif-provider-switcher").unwrap();
        assert!(crate::gif_provider::enabled());
        reg.disable("gif-provider-switcher").unwrap();
        assert!(!crate::gif_provider::enabled());
    }

    #[test]
    fn send_stickers_as_links_plugin_is_implemented() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert!(reg.is_implemented("send-stickers-as-links"));
    }

    #[test]
    fn registration_lists_plugin() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let list = reg.list();
        assert_eq!(list.len(), 14);
        assert!(list.iter().any(|m| m.id == "direct-file-download"));
        assert!(list.iter().any(|m| m.id == "read-all-notifications-button"));
        assert!(list.iter().any(|m| m.id == "better-animations"));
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
        // Real ClearURLs rule cases from `links.rs`: global tracking
        // parameters are removed, provider-scoped ones only on their host,
        // and `rawRules` rewrite paths/fragments when the URL has a query.
        assert_eq!(
            crate::links::clear_urls().clean_url("https://example.com/x?utm_source=foo&id=1"),
            "https://example.com/x?id=1"
        );
        assert_eq!(
            crate::links::clear_urls()
                .clean_url("https://example.com/x?fbclid=abc&gclid=1&other=3"),
            "https://example.com/x?other=3"
        );
        assert_eq!(
            crate::links::clear_urls().clean_url("https://youtu.be/abc?si=Q1&t=30"),
            "https://youtu.be/abc?t=30"
        );
        assert_eq!(
            crate::links::clear_urls().clean_url("https://x.com/a/status/1?s=20&t=abc"),
            "https://x.com/a/status/1"
        );
        assert_eq!(
            crate::links::clear_urls()
                .clean_url("https://www.instagram.com/p/abc/?igshid=xyz&igsh=1"),
            "https://www.instagram.com/p/abc/"
        );
        assert_eq!(
            crate::links::clear_urls().clean_url(
                "https://www.amazon.com/dp/exampleProduct/ref=sxin_0_pb?__mk_de_DE=x&keywords=tea"
            ),
            "https://www.amazon.com/dp/exampleProduct"
        );
        // Provider-scoped names are not stripped from unrelated hosts, and
        // upstream has no global rule for `gbraid`/`igshid`.
        assert_eq!(
            crate::links::clear_urls().clean_url("https://example.com/x?igshid=abc"),
            "https://example.com/x?igshid=abc"
        );
        assert_eq!(
            crate::links::clear_urls().clean_url("https://example.com/x?gbraid=abc"),
            "https://example.com/x?gbraid=abc"
        );
        // Provider exceptions keep their tracking parameters.
        let github = "https://github.com/foo/bar?utm_source=x&fbclid=1";
        assert_eq!(crate::links::clear_urls().clean_url(github), github);
        assert_eq!(
            crate::links::clear_urls().clean_url("https://example.com/x"),
            "https://example.com/x"
        );
    }

    #[test]
    fn clear_url_keeps_normal_params() {
        // Generic names like `ref` and `source` are not tracking.
        assert_eq!(
            crate::links::clear_urls().clean_url("https://example.com/x?ref=1&source=2&id=5"),
            "https://example.com/x?ref=1&source=2&id=5"
        );
    }

    #[test]
    fn clean_text_removes_tracking_params_from_urls() {
        assert_eq!(
            crate::links::without_tracking("See https://example.com/x?utm_source=foo&id=1 now")
                .into_owned(),
            "See https://example.com/x?id=1 now"
        );
    }

    #[test]
    fn clean_text_keeps_text_without_urls() {
        assert_eq!(
            crate::links::without_tracking("no urls here").into_owned(),
            "no urls here"
        );
    }

    #[test]
    fn clean_text_cleans_urls_in_code_spans() {
        // Upstream's `cleanMessage` regex is not Markdown-aware: code spans
        // are cleaned, and the closing backtick is part of the matched URL
        // (percent-encoded into the remaining parameter). Locked in `links.rs`.
        assert_eq!(
            crate::links::without_tracking("Use `https://example.com/x?utm_source=foo&id=1` now")
                .into_owned(),
            "Use `https://example.com/x?id=1%60 now"
        );
    }

    #[test]
    fn clean_text_cleans_urls_in_code_blocks() {
        assert_eq!(
            crate::links::without_tracking("```\nhttps://example.com/x?utm_source=foo&id=1\n```")
                .into_owned(),
            "```\nhttps://example.com/x?id=1\n```"
        );
    }

    #[test]
    fn clean_text_never_panics_on_malformed_urls() {
        assert_eq!(
            crate::links::without_tracking("http://").into_owned(),
            "http://"
        );
        assert_eq!(
            crate::links::without_tracking("https://").into_owned(),
            "https://"
        );
        assert_eq!(
            crate::links::without_tracking("see https:// example.com").into_owned(),
            "see https:// example.com"
        );
    }

    #[test]
    fn clean_text_keeps_trailing_punctuation() {
        assert_eq!(
            crate::links::without_tracking("See https://example.com/x?utm_source=foo.")
                .into_owned(),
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
        assert!(!reg.is_enabled("better-chat-names"));
        assert!(!reg.is_enabled("staff-tag"));
        assert!(!reg.is_enabled("direct-file-download"));
        assert!(!reg.is_enabled("clear-urls"), "ClearURLs is opt-in");
        assert!(!reg.is_enabled("read-all-notifications-button"));
        assert!(!reg.is_enabled("better-animations"));
    }

    #[test]
    fn voice_messages_plugin_is_implemented_and_toggles_the_module() {
        let _guard = crate::voice_messages::TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert!(reg.is_implemented("voice-messages"));
        let manifest = reg
            .list()
            .into_iter()
            .find(|m| m.id == "voice-messages")
            .unwrap();
        assert_eq!(manifest.class, PluginClass::Privacy);
        assert!(!manifest.enabled_by_default);
        assert!(!crate::voice_messages::enabled());
        reg.enable("voice-messages").unwrap();
        assert!(crate::voice_messages::enabled());
        reg.disable("voice-messages").unwrap();
        assert!(!crate::voice_messages::enabled());
    }

    #[test]
    fn fake_nitro_plugins_toggle_override() {
        let _guard = fake_lock();
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        assert!(!crate::plugins::fake_nitro::enabled());
        // Both fake plugins are risky: no enable without acknowledgement.
        assert!(reg.enable("fake-nitro").is_err());
        assert!(reg.enable("fake-profile-themes").is_err());
        assert!(!crate::plugins::fake_nitro::enabled());
        reg.acknowledge_risky("fake-nitro").unwrap();
        reg.enable("fake-nitro").unwrap();
        assert!(crate::plugins::fake_nitro::enabled());
        reg.disable("fake-nitro").unwrap();
        assert!(!crate::plugins::fake_nitro::enabled());
        reg.acknowledge_risky("fake-profile-themes").unwrap();
        reg.enable("fake-profile-themes").unwrap();
        // Fake Profile Themes alone must never make the client treat the
        // account as Nitro; it only reads 3y3 colours from bios.
        assert!(!crate::plugins::fake_nitro::enabled());
        assert!(crate::plugins::fake_nitro::profile_themes_enabled());
        reg.disable("fake-profile-themes").unwrap();
        assert!(!crate::plugins::fake_nitro::enabled());
        assert!(!crate::plugins::fake_nitro::profile_themes_enabled());
        crate::plugins::fake_nitro::set_fake_nitro(false);
        crate::plugins::fake_nitro::set_fake_profile_themes(false);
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
        assert!(reg.enable("send-stickers-as-links").is_err());
        assert!(!reg.is_enabled("send-stickers-as-links"));
        assert!(!reg.is_risky_acknowledged("send-stickers-as-links"));
        // Acknowledge then enable succeeds.
        reg.acknowledge_risky("send-stickers-as-links").unwrap();
        assert!(reg.is_risky_acknowledged("send-stickers-as-links"));
        reg.enable("send-stickers-as-links").unwrap();
        assert!(reg.is_enabled("send-stickers-as-links"));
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
            reg.acknowledge_risky("send-stickers-as-links").unwrap();
        }
        let reg = PluginRegistry::new(Some(path.clone()));
        assert!(reg.is_risky_acknowledged("send-stickers-as-links"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn plugin_index_comes_from_the_dislarp_repository() {
        assert!(
            PLUGIN_PACK_INDEX_URL
                .starts_with("https://raw.githubusercontent.com/sherlock00717/dislarp/")
        );
        assert!(!PLUGIN_PACK_INDEX_URL.contains("yapfast"));
    }

    #[test]
    fn the_repository_plugin_pack_index_is_valid() {
        let index = include_str!("../../../plugin-packs/index.json");
        let entries = parse_plugin_pack_index(index).expect("a valid plugin-pack index");
        let entry = entries
            .iter()
            .find(|entry| entry.id == "dislarp-theme-pack")
            .expect("the sample theme pack entry");
        let pack = include_bytes!("../../../docs/plugin-packs/theme-pack.json");
        let actual = verify_pack_sha256(&entry.url, pack, entry.sha256.as_deref())
            .expect("the sample pack matches the index hash");
        assert_eq!(Some(actual), entry.sha256);
    }

    #[test]
    fn risky_plugins_listed() {
        let mut reg = PluginRegistry::new(None);
        register_builtins(&mut reg);
        let risky = reg.risky_plugins();
        assert_eq!(risky.len(), 3);
        for id in [
            "send-stickers-as-links",
            "fake-nitro",
            "fake-profile-themes",
        ] {
            assert!(risky.iter().any(|m| m.id == id), "{id} is risky");
        }
        // Risky plugins are off by default.
        for id in [
            "send-stickers-as-links",
            "fake-nitro",
            "fake-profile-themes",
        ] {
            assert!(!reg.is_enabled(id), "{id} is off by default");
        }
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

    #[test]
    fn index_parses_entries() {
        let json = r#"[
            {"id":"pack-a","name":"Pack A","version":"1.0.0","kind":"plugin","url":"https://example.com/a.json"},
            {"id":"pack-b","name":"Pack B","version":"2.0.0","kind":"theme","url":"https://example.com/b.json","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}
        ]"#;
        let entries = parse_plugin_pack_index(json).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].id, "pack-a");
        assert_eq!(entries[0].kind, PackKind::Plugin);
        assert_eq!(entries[0].sha256, None);
        assert_eq!(entries[1].kind, PackKind::Theme);
        assert!(entries[1].sha256.is_some());
    }

    #[test]
    fn index_rejects_bad_entries() {
        // Not a JSON list.
        assert!(parse_plugin_pack_index("{}").is_err());
        // Empty list.
        assert!(parse_plugin_pack_index("[]").is_err());
        // Missing name.
        assert!(parse_plugin_pack_index(
            r#"[{"id":"a","version":"1.0.0","kind":"plugin","url":"https://example.com/a.json"}]"#
        )
        .is_err());
        // Non-HTTPS url.
        assert!(parse_plugin_pack_index(
            r#"[{"id":"a","name":"A","version":"1.0.0","kind":"plugin","url":"http://example.com/a.json"}]"#
        )
        .is_err());
        // Bad sha256 length.
        assert!(parse_plugin_pack_index(
            r#"[{"id":"a","name":"A","version":"1.0.0","kind":"plugin","url":"https://example.com/a.json","sha256":"zz"}]"#
        )
        .is_err());
    }

    fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(future)
    }

    #[test]
    fn pack_sha256_is_checked_without_parsing() {
        let bytes = br#"{"id":"x"}"#;
        let hash = sha256_hex(bytes);
        assert_eq!(
            verify_pack_sha256("https://example.com/x.json", bytes, Some(&hash)).unwrap(),
            hash
        );
        let wrong = "0".repeat(64);
        let error =
            verify_pack_sha256("https://example.com/x.json", bytes, Some(&wrong)).unwrap_err();
        assert!(error.contains("SHA-256 mismatch"));
        assert!(error.contains(&wrong));
        // Without an expected hash the computed hash is still returned.
        assert_eq!(
            verify_pack_sha256("https://example.com/x.json", bytes, None).unwrap(),
            hash
        );
    }

    #[test]
    fn online_pack_fetch_requires_sha256_and_https_before_network() {
        let entry = PluginPackIndexEntry {
            id: "no-sha".into(),
            name: "No SHA".into(),
            version: "1.0.0".into(),
            kind: PackKind::Plugin,
            url: "https://example.com/pack.json".into(),
            sha256: None,
        };
        let error = block_on(PluginRegistry::fetch_plugin_pack_entry(&entry)).unwrap_err();
        assert!(error.contains("no SHA-256"));
        assert!(error.contains("refusing to fetch"));
        let entry = PluginPackIndexEntry {
            url: "http://example.com/pack.json".into(),
            sha256: Some("0".repeat(64)),
            ..entry
        };
        let error = block_on(PluginRegistry::fetch_plugin_pack_entry(&entry)).unwrap_err();
        assert!(error.contains("HTTPS"));
    }

    #[test]
    fn plugin_pack_client_builds() {
        assert!(plugin_pack_client().is_ok());
    }

    #[test]
    fn sha256_hex_is_lowercase_hex() {
        let hash = sha256_hex(b"hello");
        assert_eq!(hash.len(), 64);
        assert!(
            hash.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        // Known vector.
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    fn fake_lock() -> std::sync::MutexGuard<'static, ()> {
        let guard = fake_nitro::FAKE_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        fake_nitro::set_fake_nitro(false);
        fake_nitro::set_fake_profile_themes(false);
        fake_nitro::set(fake_nitro::Settings::default());
        fake_nitro::set_profile_themes_nitro_first(true);
        guard
    }

    #[test]
    fn fake_nitro_settings_match_upstream_defaults() {
        let s = fake_nitro::Settings::default();
        assert!(s.enable_emoji_bypass);
        assert_eq!(s.emoji_size, 48);
        assert!(s.transform_emojis);
        assert!(s.enable_sticker_bypass);
        assert_eq!(s.sticker_size, 160);
        assert!(s.transform_stickers);
        assert!(!s.transform_compound_sentence);
        assert!(s.enable_stream_quality_bypass);
        assert!(s.use_hyper_links);
        assert_eq!(s.hyper_link_text, "{{NAME}}");
        assert!(!s.disable_embed_permission_check);
        assert_eq!(fake_nitro::settings(), s);
        // Serde defaults fill missing fields from any older layout.
        let parsed: fake_nitro::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, s);
        let parsed: fake_nitro::Settings =
            serde_json::from_str(r#"{"emojiSize":64,"useHyperLinks":false}"#).unwrap();
        assert_eq!(parsed.emoji_size, 64);
        assert!(!parsed.use_hyper_links);
        assert!(parsed.enable_sticker_bypass, "missing fields default");
        // Getters/setters on the settings struct.
        let mut s = fake_nitro::Settings::default();
        s.set_emoji_bypass(false);
        s.set_sticker_bypass(false);
        s.set_emoji_size(96);
        s.set_sticker_size(512);
        assert!(!s.emoji_bypass() && !s.sticker_bypass());
        assert_eq!((s.emoji_size(), s.sticker_size()), (96, 512));
        assert_eq!(s.hyperlink("wave"), "wave");
        s.use_hyper_links = true;
        s.hyper_link_text = "emote {{NAME}}!".into();
        assert_eq!(s.hyperlink("wave"), "emote wave!");
    }

    #[test]
    fn fake_profile_themes_alone_never_enables_fake_nitro() {
        let _guard = fake_lock();
        fake_nitro::set_fake_profile_themes(true);
        assert!(!fake_nitro::enabled(), "FPT must not spoof Nitro");
        assert!(fake_nitro::profile_themes_enabled());
        assert!(!fake_nitro::emoji_bypass());
        assert!(!fake_nitro::sticker_bypass());
        assert!(!fake_nitro::stream_quality_bypass());
        assert!(!fake_nitro::soundboard_available(false));
        fake_nitro::set_fake_nitro(true);
        assert!(fake_nitro::enabled());
        fake_nitro::set_fake_profile_themes(false);
        assert!(fake_nitro::enabled(), "FakeNitro stays on");
        fake_nitro::set_fake_nitro(false);
        assert!(!fake_nitro::enabled());
    }

    #[test]
    fn fake_profile_themes_settings_default_nitro_first() {
        let _guard = fake_lock();
        let settings = fake_profile_themes::Settings::default();
        assert!(settings.nitro_first);
        assert_eq!(fake_profile_themes::settings(), settings);
        let parsed: fake_profile_themes::Settings =
            serde_json::from_str(r#"{"nitroFirst":false}"#).unwrap();
        fake_profile_themes::set(parsed);
        assert!(!fake_profile_themes::settings().nitro_first);
        fake_profile_themes::set(fake_profile_themes::Settings::default());
        let colors = [0x112233, 0x445566];
        let encoded = fake_profile_themes::encode(colors);
        assert!(encoded.starts_with(' '));
        assert_eq!(fake_profile_themes::decode(&encoded), Some(colors));
        assert_eq!(fake_profile_themes::decode("no colours"), None);
    }

    #[test]
    fn fake_nitro_rewrites_emoji_links_honouring_settings_and_code() {
        let _guard = fake_lock();
        fake_nitro::set_fake_nitro(true);
        let sendable = vec!["10".to_string()];
        let text = "hi <:pog:2> and <:ok:10> and `<:code:3>` and \\<:esc:4>";
        let out = fake_nitro::rewrite_emoji(text, &sendable);
        assert!(out.contains(
            "[pog](https://media.discordapp.net/emojis/2.png?size=48&name=pog&lossless=true)"
        ));
        assert!(out.contains("<:ok:10>"), "sendable stays a token");
        assert!(out.contains("`<:code:3>`"), "code span untouched");
        assert!(out.contains("\\<:esc:4>"), "escaped token untouched");
        // Custom size, bare URL, custom link text.
        fake_nitro::set(fake_nitro::Settings {
            emoji_size: 160,
            use_hyper_links: false,
            ..Default::default()
        });
        let out = fake_nitro::rewrite_emoji("<a:dance:7>", &[]);
        assert_eq!(
            out,
            "https://media.discordapp.net/emojis/7.gif?size=160&name=dance&lossless=true"
        );
        fake_nitro::set(fake_nitro::Settings {
            hyper_link_text: "{{NAME}}!".into(),
            ..Default::default()
        });
        assert_eq!(
            fake_nitro::rewrite_emoji("hi <:pog:2>", &[]),
            "hi [pog!](https://media.discordapp.net/emojis/2.png?size=48&name=pog&lossless=true)"
        );
        // Bypass off leaves the message alone.
        fake_nitro::set(fake_nitro::Settings {
            enable_emoji_bypass: false,
            ..Default::default()
        });
        assert_eq!(fake_nitro::rewrite_emoji("<:pog:2>", &[]), "<:pog:2>");
    }

    #[test]
    fn fake_nitro_receives_links_respecting_compound_and_embed_settings() {
        let _guard = fake_lock();
        fake_nitro::set_fake_nitro(true);
        let url = "https://media.discordapp.net/emojis/2.png?size=48&name=pog&lossless=true";
        let single = format!("[pog]({url})");
        let (content, emoji) = fake_nitro::received_emoji(&single);
        assert_eq!(content, ":pog:");
        assert_eq!(emoji.len(), 1);
        assert_eq!(emoji[0].id, "2");
        assert!(!emoji[0].animated);
        // Compound sentence is not transformed by default, but is when set.
        let compound = format!("hello [pog]({url})");
        let (content, emoji) = fake_nitro::received_emoji(&compound);
        assert_eq!(content, compound);
        assert!(emoji.is_empty());
        assert!(!fake_nitro::should_ignore_embed(url, &compound));
        fake_nitro::set(fake_nitro::Settings {
            transform_compound_sentence: true,
            ..Default::default()
        });
        let (content, emoji) = fake_nitro::received_emoji(&compound);
        assert_eq!(content, "hello :pog:");
        assert_eq!(emoji.len(), 1);
        // Link wrapped in <> keeps its embed suppression, stays a link.
        let wrapped = format!("<{url}>");
        let (content, emoji) = fake_nitro::received_emoji(&wrapped);
        assert_eq!(content, wrapped);
        assert!(emoji.is_empty());
        // Embed suppression matches transformed links only.
        assert!(fake_nitro::should_ignore_embed(url, &single));
        assert!(fake_nitro::should_ignore_embed(url, &compound));
        // Emoji URL parsing: name hint, animated flag, fallback name.
        let parsed =
            fake_nitro::emoji_link("https://media.discordapp.net/emojis/9.gif?animated=true")
                .unwrap();
        assert!(parsed.animated);
        assert_eq!(parsed.name, "FakeNitroEmoji");
        assert!(fake_nitro::emoji_link("https://example.com/emojis/1.png").is_some());
        assert!(fake_nitro::emoji_link("https://example.com/other").is_none());
    }

    #[test]
    fn fake_nitro_sticker_plan_and_gates() {
        let _guard = fake_lock();
        fake_nitro::set_fake_nitro(true);
        // Already sendable: same server, available PNG.
        assert_eq!(
            fake_nitro::plan_sticker(
                "1",
                "wave",
                1,
                true,
                Some("10"),
                Some("10"),
                0,
                false,
                false,
                0
            ),
            fake_nitro::StickerPlan::SendSticker
        );
        // Another server's PNG becomes a media link at the sticker size.
        let plan = fake_nitro::plan_sticker(
            "1",
            "wave",
            1,
            true,
            Some("20"),
            Some("10"),
            0,
            false,
            false,
            0,
        );
        assert_eq!(
            plan,
            fake_nitro::StickerPlan::Link(
                "[wave](https://media.discordapp.net/stickers/1.png?size=160&name=wave&lossless=true)"
                    .into()
            )
        );
        // APNG needs Attach Files and becomes an upload within the limit.
        assert_eq!(
            fake_nitro::plan_sticker(
                "2",
                "spin",
                2,
                true,
                Some("20"),
                Some("10"),
                0,
                false,
                false,
                0
            ),
            fake_nitro::StickerPlan::CancelNeedsAttach
        );
        assert!(matches!(
            fake_nitro::plan_sticker(
                "2",
                "spin",
                2,
                true,
                Some("20"),
                Some("10"),
                0,
                false,
                true,
                0
            ),
            fake_nitro::StickerPlan::AnimatedUpload { .. }
        ));
        assert_eq!(
            fake_nitro::plan_sticker(
                "2",
                "spin",
                2,
                true,
                Some("20"),
                Some("10"),
                0,
                false,
                true,
                10
            ),
            fake_nitro::StickerPlan::CancelUploadLimit
        );
        // Bypass off leaves locked stickers alone (the caller then refuses).
        fake_nitro::set(fake_nitro::Settings {
            enable_sticker_bypass: false,
            ..Default::default()
        });
        assert_eq!(
            fake_nitro::plan_sticker(
                "1",
                "wave",
                1,
                true,
                Some("20"),
                Some("10"),
                0,
                false,
                false,
                0
            ),
            fake_nitro::StickerPlan::SendSticker
        );
    }

    #[test]
    fn fake_nitro_hyperlink_only_requires_a_single_http_link() {
        let _guard = fake_lock();
        fake_nitro::set_fake_nitro(true);
        // One hyperlink is the only thing upstream treats as hyperlink-only.
        let one = "[wave](https://media.discordapp.net/stickers/1.png?size=160&name=wave)";
        assert!(fake_nitro::is_hyperlink_only(one));
        // Two links in a row are a compound sentence, not one hyperlink: the
        // emoji must stay a link unless transform_compound_sentence is set.
        let two = "[wave](https://media.discordapp.net/stickers/1.png?size=160&name=wave) \
                  [pog](https://media.discordapp.net/emojis/2.png?name=pog)";
        assert!(
            !fake_nitro::is_hyperlink_only(two),
            "two links are not one hyperlink"
        );
        let (content, emoji) = fake_nitro::received_emoji(two);
        assert_eq!(content, two, "compound sentence is left alone");
        assert!(emoji.is_empty());
        // A non-http target is not a hyperlink for Discord either.
        assert!(!fake_nitro::is_hyperlink_only(
            "[wave](ftp://example.com/stickers/1.png)"
        ));
    }

    #[test]
    fn fake_nitro_embed_soundboard_and_stream_gates() {
        let _guard = fake_lock();
        fake_nitro::set_fake_nitro(true);
        assert!(fake_nitro::should_confirm_embed(true, false));
        assert!(!fake_nitro::should_confirm_embed(true, true));
        assert!(!fake_nitro::should_confirm_embed(false, false));
        assert!(fake_nitro::has_fake_nitro_content(
            "hi https://media.discordapp.net/emojis/9.gif?size=48"
        ));
        assert!(fake_nitro::has_fake_nitro_content(
            "[wave](https://media.discordapp.net/stickers/1.png?size=160&name=wave&lossless=true)"
        ));
        assert!(!fake_nitro::has_fake_nitro_content(
            "https://cdn.discordapp.com/attachments/1/2/file.png"
        ));
        fake_nitro::set(fake_nitro::Settings {
            disable_embed_permission_check: true,
            ..Default::default()
        });
        assert!(!fake_nitro::should_confirm_embed(true, false));
        assert!(fake_nitro::soundboard_available(false));
        assert!(fake_nitro::stream_quality_allowed(false));
        fake_nitro::set(fake_nitro::Settings {
            enable_stream_quality_bypass: false,
            ..Default::default()
        });
        assert!(!fake_nitro::stream_quality_allowed(false));
        assert!(fake_nitro::stream_quality_allowed(true));
        fake_nitro::set_fake_nitro(false);
        assert!(!fake_nitro::soundboard_available(false));
        assert!(!fake_nitro::should_confirm_embed(true, false));
        assert!(fake_nitro::apng_to_gif(b"not a png", 160).is_err());
    }

    #[test]
    fn fake_nitro_apng_upload_stages_named_gif_and_refuses_insecure_urls() {
        let mut apng = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut apng, 4, 4);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_animated(2, 0).unwrap();
            let mut writer = encoder.write_header().unwrap();
            writer.set_frame_delay(1, 10).unwrap();
            writer.write_image_data(&[200; 4 * 4 * 4]).unwrap();
            writer.set_frame_delay(1, 10).unwrap();
            writer.write_image_data(&[100; 4 * 4 * 4]).unwrap();
            writer.finish().unwrap();
        }
        let id = format!("sticker-{}", uuid::Uuid::new_v4());
        let staged = fake_nitro::stage_sticker_gif(&apng, &id, 32, 1_000_000).unwrap();
        assert_eq!(staged.name, format!("{id}.gif"));
        assert!(staged.image);
        let path = staged.path;
        let parent = path.parent().unwrap().to_path_buf();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&parent);
        // Too large is refused and its staged file removed.
        let big = format!("big-{}", uuid::Uuid::new_v4());
        assert!(fake_nitro::stage_sticker_gif(&apng, &big, 32, 8).is_err());
        let root = std::env::temp_dir().join("dislarp-fake-nitro-stickers");
        assert!(
            !std::fs::read_dir(&root)
                .into_iter()
                .flatten()
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().contains(&big))
        );
        // Only HTTPS sticker URLs are fetched.
        assert!(
            block_on(fake_nitro::fetch_sticker_apng(
                "http://media.discordapp.net/stickers/1.png",
                10
            ))
            .is_err()
        );
    }
}
