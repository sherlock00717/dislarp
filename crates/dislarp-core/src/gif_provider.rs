//! GIF Provider Switcher plugin: a faithful port of Vencord's
//! GifProviderSwitcher (Tenor and Giphy before Discord's native Klipy).
//!
//! The original ships its own public Tenor and Giphy keys and never asks the
//! user for one. Those keys and endpoints are built in here too: Tenor
//! (`3Z0688EVWYKH`, from GBoard iOS) is the default provider, Giphy
//! (`Gc7131jiJuvI7IdN0HZ1D7nh0ow5BU6g`, from giphy.com) is the other, and
//! Discord (Discord's native Klipy picker) is used whenever the plugin is off
//! or that provider is chosen. No API-key prompt or required field exists;
//! optional per-provider overrides fall back to these built-in keys.
//!
//! What is kept on this device: the provider choice, timeout and optional
//! per-provider key overrides in `layout.json` (the legacy `api_key` field is
//! round-tripped for saved files). GIF results stay in memory until the picker
//! closes.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Default request timeout, in seconds.
pub const DEFAULT_TIMEOUT_SECS: u64 = 15;
/// Smallest allowed request timeout, in seconds.
pub const MIN_TIMEOUT_SECS: u64 = 1;
/// Largest allowed request timeout, in seconds.
pub const MAX_TIMEOUT_SECS: u64 = 60;
/// Longest search words sent to a provider, in characters.
pub const MAX_QUERY_CHARS: usize = 100;
/// Most GIFs a full search asks for (original: 100).
pub const SEARCH_LIMIT: u32 = 100;
/// Most trending GIFs requested (original: 50).
pub const TRENDING_LIMIT: u32 = 50;
/// Most GIFs an integration/command search asks for (original: 20).
pub const INTEGRATION_LIMIT: u32 = 20;
/// Largest page a provider accepts (original: 50).
pub const PAGE_SIZE: u32 = 50;
/// Most GIFs a single provider page asks for.
pub const RESULT_LIMIT: u32 = PAGE_SIZE;
/// Largest response body the plugin reads, in bytes. Upstream has no cap;
/// 2 MiB is a guard that must stay above a full Giphy page (50 items, about
/// 550 KiB) and its categories payload (about 349 KB), which the cap used to
/// truncate.
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
/// Tenor's public key, taken from Vencord (GBoard app on iOS).
pub const TENOR_API_KEY: &str = "3Z0688EVWYKH";
/// Giphy's public key, taken from Vencord (the giphy.com website).
pub const GIPHY_API_KEY: &str = "Gc7131jiJuvI7IdN0HZ1D7nh0ow5BU6g";
/// Tenor's API base.
pub const TENOR_API_BASE: &str = "https://api.tenor.com/v1";
/// Giphy's API base.
pub const GIPHY_API_BASE: &str = "https://api.giphy.com/v1";

/// Which service the GIF picker asks for searches and trending GIFs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// Discord's own GIF proxy (Klipy in Discord), used while the plugin is off.
    /// Vencord names this provider `"klipy"`, which is accepted as an alias.
    #[serde(rename = "discord", alias = "klipy")]
    Discord,
    /// Tenor's API with Vencord's built-in public key; the original default.
    #[default]
    Tenor,
    /// Giphy's API with Vencord's built-in public key.
    Giphy,
}

impl Provider {
    /// The providers in Vencord's setting order: Tenor (default), Giphy, Klipy.
    pub const ALL: [Self; 3] = [Self::Tenor, Self::Giphy, Self::Discord];

    /// The name shown in the settings page and in error messages.
    pub fn label(self) -> &'static str {
        match self {
            Self::Discord => "Discord",
            Self::Tenor => "Tenor",
            Self::Giphy => "Giphy",
        }
    }

    /// The short id used by the settings page's buttons.
    pub fn id(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Tenor => "tenor",
            Self::Giphy => "giphy",
        }
    }

    /// The provider for a settings button's id, or `None` for an unknown one.
    /// `klipy` is accepted as the original's name for Discord's native picker.
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "discord" | "klipy" => Some(Self::Discord),
            "tenor" => Some(Self::Tenor),
            "giphy" => Some(Self::Giphy),
            _ => None,
        }
    }
}

/// The plugin's settings: the provider choice, timeout and optional
/// per-provider key overrides. Empty overrides use the built-in public keys;
/// `api_key` is kept only so old saved layout files deserialize, and no key
/// is ever required from the user.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The provider the picker asks; Tenor by default (the original default).
    #[serde(default)]
    pub provider: Provider,
    /// Legacy saved key field, round-tripped for compatibility; unused.
    #[serde(default, alias = "apiKey")]
    pub api_key: String,
    /// Optional Tenor API key override; empty uses [`TENOR_API_KEY`].
    #[serde(default, alias = "tenorApiKey")]
    pub tenor_api_key: String,
    /// Optional Giphy API key override; empty uses [`GIPHY_API_KEY`].
    #[serde(default, alias = "giphyApiKey")]
    pub giphy_api_key: String,
    /// Request timeout in seconds, clamped internally.
    #[serde(default = "default_timeout", alias = "timeoutSecs")]
    pub timeout_secs: u64,
}

impl Settings {
    /// The Tenor key sent in requests: the saved override trimmed, or the
    /// built-in public key when empty.
    pub fn tenor_key(&self) -> &str {
        let key = self.tenor_api_key.trim();
        if key.is_empty() { TENOR_API_KEY } else { key }
    }

    /// The Giphy key sent in requests: the saved override trimmed, or the
    /// built-in public key when empty.
    pub fn giphy_key(&self) -> &str {
        let key = self.giphy_api_key.trim();
        if key.is_empty() { GIPHY_API_KEY } else { key }
    }
}

fn default_timeout() -> u64 {
    DEFAULT_TIMEOUT_SECS
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: Provider::Tenor,
            api_key: String::new(),
            tenor_api_key: String::new(),
            giphy_api_key: String::new(),
            timeout_secs: DEFAULT_TIMEOUT_SECS,
        }
    }
}

/// Whether the GIF Provider Switcher plugin is enabled right now.
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Set whether the GIF Provider Switcher plugin is enabled. Turning the
/// plugin on or off changes which provider serves the picker (Discord when
/// off), so cached categories and results are marked stale.
pub fn set_enabled(on: bool) {
    if ENABLED.swap(on, Ordering::Relaxed) != on {
        mark_provider_changed();
    }
}

/// Whether the GIF Provider Switcher plugin is enabled.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Tests that change the shared settings or enabled flag take this lock so
/// the tests beside them see their own values.
#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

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

/// Whether the plugin's settings changed the selected provider since the
/// picker last checked. The picker clears its cached categories/results when
/// this is set, since both belong to the old provider.
#[cfg(not(test))]
static PROVIDER_CHANGED: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static PROVIDER_CHANGED: AtomicBool = const { AtomicBool::new(false) };
}

fn mark_provider_changed() {
    #[cfg(not(test))]
    PROVIDER_CHANGED.store(true, Ordering::Relaxed);
    #[cfg(test)]
    PROVIDER_CHANGED.with(|flag| flag.store(true, Ordering::Relaxed));
}

/// Whether the provider changed since this was last called; clears the mark.
/// Settings changes and the in-picker switch both set it, so the picker can
/// invalidate cached categories and search results afterward.
pub fn take_provider_changed() -> bool {
    #[cfg(not(test))]
    return PROVIDER_CHANGED.swap(false, Ordering::Relaxed);
    #[cfg(test)]
    return PROVIDER_CHANGED.with(|flag| flag.swap(false, Ordering::Relaxed));
}

/// Sets the plugin's settings. Changing the provider marks the picker's
/// provider-specific caches as stale.
pub fn set(settings: Settings) {
    let changed = held(|held| {
        let changed = held.provider != settings.provider;
        *held = settings;
        changed
    });
    if changed {
        mark_provider_changed();
    }
}

/// The plugin's settings.
pub fn settings() -> Settings {
    held(|held| held.clone())
}

/// The active custom provider's settings, if the plugin is enabled and a
/// provider other than Discord is chosen. The picker uses Discord when this
/// is `None`.
pub fn active() -> Option<Settings> {
    if !enabled() {
        return None;
    }
    let settings = settings();
    (settings.provider != Provider::Discord).then_some(settings)
}

/// The request timeout the settings ask for, clamped to the allowed range.
pub fn request_timeout(settings: &Settings) -> Duration {
    Duration::from_secs(
        settings
            .timeout_secs
            .clamp(MIN_TIMEOUT_SECS, MAX_TIMEOUT_SECS),
    )
}

/// Why the settings cannot be used to ask a provider, or `Ok(())`. There is
/// never a missing API-key error: built-in public keys are always available.
pub fn validate(_settings: &Settings) -> Result<(), String> {
    Ok(())
}

/// Why `query` cannot be sent, or `Ok(())`. An empty query asks for trending
/// GIFs and is allowed.
pub fn check_query(query: &str) -> Result<(), String> {
    let count = query.chars().count();
    if count > MAX_QUERY_CHARS {
        return Err(format!(
            "GIF search is too long: {count} characters (max {MAX_QUERY_CHARS})."
        ));
    }
    Ok(())
}

/// Percent-encodes a query value for a URL, keeping only unreserved ASCII.
fn encode(segment: &str) -> String {
    use std::fmt::Write;
    let mut encoded = String::with_capacity(segment.len() * 3);
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(not(test))]
static LOCALE: Mutex<Option<String>> = Mutex::new(None);
#[cfg(test)]
thread_local! {
    static LOCALE: Mutex<Option<String>> = const { Mutex::new(None) };
}

fn held_locale<T>(with: impl FnOnce(&mut Option<String>) -> T) -> T {
    let run = |cell: &Mutex<Option<String>>| {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(&mut guard)
    };
    #[cfg(not(test))]
    return run(&LOCALE);
    #[cfg(test)]
    return LOCALE.with(run);
}

/// Sets the locale sent to providers, as Discord's LocaleStore does (for
/// example `en-US`). Defaults to `en-US`.
pub fn set_locale(locale: &str) {
    held_locale(|held| *held = Some(locale.to_string()));
}

/// The locale sent to providers.
pub fn locale() -> String {
    held_locale(|held| held.clone()).unwrap_or_else(|| "en-US".to_string())
}

#[cfg(not(test))]
static FORMAT: Mutex<Option<String>> = Mutex::new(None);
#[cfg(test)]
thread_local! {
    static FORMAT: Mutex<Option<String>> = const { Mutex::new(None) };
}

fn held_format<T>(with: impl FnOnce(&mut Option<String>) -> T) -> T {
    let run = |cell: &Mutex<Option<String>>| {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(&mut guard)
    };
    #[cfg(not(test))]
    return run(&FORMAT);
    #[cfg(test)]
    return FORMAT.with(run);
}

/// Sets the picker format Discord selected (`tinywebp` on Linux, otherwise
/// `tinywebm`/`webm`). Defaults to `tinywebm`.
pub fn set_format(format: &str) {
    held_format(|held| *held = Some(format.to_string()));
}

/// The format the picker selected, `tinywebm` until one is set.
pub fn format() -> String {
    held_format(|held| held.clone()).unwrap_or_else(|| "tinywebm".to_string())
}

/// Copies Discord's own GIF media format and locale into the provider
/// requests, so a Tenor/Giphy search matches what Discord's Klipy picker asks
/// for (`dislarp_discord::gifs::MEDIA_FORMAT`, `tinywebp` on Linux). Call it
/// before asking a provider; the `discord` build calls it per search.
#[cfg(feature = "discord")]
pub fn sync_discord_preferences() {
    set_format(dislarp_discord::gifs::MEDIA_FORMAT);
    set_locale(dislarp_discord::gifs::LOCALE);
}

/// Tenor's locale (`en_US`), replacing only the first hyphen as Vencord does.
fn tenor_locale() -> String {
    locale().replacen('-', "_", 1).to_lowercase()
}

/// Giphy's two-letter lang, with zh-CN / zh-TW handled as the original does.
fn giphy_lang() -> String {
    let locale = locale().to_lowercase();
    if locale.starts_with("zh") {
        if locale.contains("tw") || locale.contains("hant") {
            "zh-TW".to_string()
        } else {
            "zh-CN".to_string()
        }
    } else {
        locale.split('-').next().unwrap_or("en").to_string()
    }
}

/// The Tenor API URL for a path with the built-in key and locale.
pub fn tenor_url(path: &str, params: &[(String, String)]) -> String {
    tenor_url_with_key(path, params, TENOR_API_KEY)
}

/// The Tenor API URL for a path with `key` and the current locale.
fn tenor_url_with_key(path: &str, params: &[(String, String)], key: &str) -> String {
    let mut url = format!(
        "{}{}?key={}&locale={}",
        TENOR_API_BASE,
        path,
        encode(key),
        encode(&tenor_locale())
    );
    for (name, value) in params {
        url.push('&');
        url.push_str(&encode(name));
        url.push('=');
        url.push_str(&encode(value));
    }
    url
}

/// The Giphy API URL for a path with the built-in key and lang.
pub fn giphy_url(path: &str, params: &[(String, String)]) -> String {
    giphy_url_with_key(path, params, GIPHY_API_KEY)
}

/// The Giphy API URL for a path with `key` and the current lang.
fn giphy_url_with_key(path: &str, params: &[(String, String)], key: &str) -> String {
    let mut url = format!(
        "{}{}?api_key={}&lang={}",
        GIPHY_API_BASE,
        path,
        encode(key),
        encode(&giphy_lang())
    );
    for (name, value) in params {
        url.push('&');
        url.push_str(&encode(name));
        url.push('=');
        url.push_str(&encode(value));
    }
    url
}

/// One page's URL for the chosen provider and query. `cursor` is Tenor's
/// `pos` or Giphy's `offset`.
pub fn page_url(
    settings: &Settings,
    query: Option<&str>,
    limit: u32,
    cursor: Option<&str>,
) -> Result<String, String> {
    validate(settings)?;
    if settings.provider == Provider::Discord {
        return Err("The GIF Provider Switcher is set to Discord.".to_string());
    }
    let query = query.map(str::trim).filter(|query| !query.is_empty());
    if let Some(query) = query {
        check_query(query)?;
    }
    let limit = limit.clamp(1, PAGE_SIZE).to_string();
    Ok(match settings.provider {
        Provider::Tenor => {
            let path = if query.is_some() {
                "/search"
            } else {
                "/trending"
            };
            let mut params: Vec<(String, String)> = Vec::new();
            if let Some(query) = query {
                params.push(("q".to_string(), query.to_string()));
            }
            params.push(("limit".to_string(), limit));
            if let Some(cursor) = cursor.filter(|cursor| !cursor.is_empty()) {
                params.push(("pos".to_string(), cursor.to_string()));
            }
            tenor_url_with_key(path, &params, settings.tenor_key())
        }
        Provider::Giphy => {
            let path = if query.is_some() {
                "/gifs/search"
            } else {
                "/gifs/trending"
            };
            let mut params: Vec<(String, String)> = Vec::new();
            if let Some(query) = query {
                params.push(("q".to_string(), query.to_string()));
            }
            params.push(("limit".to_string(), limit));
            params.push(("offset".to_string(), cursor.unwrap_or("0").to_string()));
            giphy_url_with_key(path, &params, settings.giphy_key())
        }
        Provider::Discord => unreachable!("Discord was refused above"),
    })
}

/// The search or trending URL for one page (50 results maximum per page, as
/// the original pages Tenor and Giphy).
pub fn request_url(settings: &Settings, query: Option<&str>) -> Result<String, String> {
    page_url(settings, query, PAGE_SIZE, None)
}

/// The suggestions URL for `query` (Tenor `/search_suggestions`, Giphy
/// `/gifs/search/tags`).
pub fn suggestions_url(settings: &Settings, query: &str) -> Result<String, String> {
    validate(settings)?;
    if settings.provider == Provider::Discord {
        return Err("The GIF Provider Switcher is set to Discord.".to_string());
    }
    let query = query.trim();
    check_query(query)?;
    let params = vec![
        ("q".to_string(), query.to_string()),
        ("limit".to_string(), "5".to_string()),
    ];
    Ok(match settings.provider {
        Provider::Tenor => tenor_url_with_key("/search_suggestions", &params, settings.tenor_key()),
        Provider::Giphy => giphy_url_with_key("/gifs/search/tags", &params, settings.giphy_key()),
        Provider::Discord => unreachable!(),
    })
}

/// The trending categories URL (Tenor `/categories?type=featured`, Giphy
/// `/gifs/categories`).
pub fn categories_url(settings: &Settings) -> Result<String, String> {
    validate(settings)?;
    if settings.provider == Provider::Discord {
        return Err("The GIF Provider Switcher is set to Discord.".to_string());
    }
    Ok(match settings.provider {
        Provider::Tenor => tenor_url_with_key(
            "/categories",
            &[("type".to_string(), "featured".to_string())],
            settings.tenor_key(),
        ),
        Provider::Giphy => giphy_url_with_key("/gifs/categories", &[], settings.giphy_key()),
        Provider::Discord => unreachable!(),
    })
}

/// The Tenor register-share URL for a picked GIF, or `None` for Giphy, which
/// has no such endpoint (the original makes it a no-op).
pub fn register_share_url(
    settings: &Settings,
    id: &str,
    query: &str,
) -> Result<Option<String>, String> {
    validate(settings)?;
    if settings.provider == Provider::Discord {
        return Err("The GIF Provider Switcher is set to Discord.".to_string());
    }
    Ok(match settings.provider {
        Provider::Tenor => Some(tenor_url_with_key(
            "/registershare",
            &[
                ("id".to_string(), id.to_string()),
                ("q".to_string(), query.to_string()),
            ],
            settings.tenor_key(),
        )),
        Provider::Giphy => None,
        Provider::Discord => unreachable!(),
    })
}

/// An address the provider gave without its scheme, `//media...`, with it.
/// Only HTTPS addresses are kept.
fn https_url(url: &str) -> Option<String> {
    let url = match url.strip_prefix("//") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_owned(),
    };
    url.starts_with("https://").then_some(url)
}

fn dimension(value: &Value) -> u32 {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse::<u64>().ok()))
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0)
}

fn item_id(item: &Value) -> Option<String> {
    match &item["id"] {
        Value::String(id) if !id.is_empty() => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    }
}

/// Tenor's results as the picker's GIFs, following Vencord's `toDiscordGif`:
/// `itemurl` -> page, `media[0].gif.url` -> gif_src, `media[0].tinywebm`
/// (or `webp` for `tinywebp`) -> src, its `dims` -> width/height, and `preview`.
/// Entries without a page or media are dropped.
pub fn parse_tenor(value: &Value) -> Vec<crate::chat::Gif> {
    let format = if format() == "tinywebp" {
        "webp"
    } else {
        "tinywebm"
    };
    value["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let url = item["itemurl"]
                .as_str()
                .or_else(|| item["url"].as_str())
                .and_then(https_url)?;
            let media = item["media"].as_array()?.first()?;
            let gif_src = media
                .get("gif")
                .and_then(|gif| gif["url"].as_str())
                .and_then(https_url)?;
            let pick = media
                .get(format)
                .filter(|pick| pick["url"].as_str().is_some())
                .or_else(|| {
                    ["tinygif", "gif"].iter().find_map(|fallback| {
                        media
                            .get(*fallback)
                            .filter(|pick| pick["url"].as_str().is_some())
                    })
                })?;
            let src = https_url(pick["url"].as_str()?)?;
            let dims = pick["dims"].as_array();
            let width = dims
                .and_then(|dims| dims.first())
                .map(dimension)
                .unwrap_or(0);
            let height = dims
                .and_then(|dims| dims.get(1))
                .map(dimension)
                .unwrap_or(0);
            let preview = pick
                .get("preview")
                .and_then(Value::as_str)
                .and_then(https_url)
                .unwrap_or_default();
            Some(crate::chat::Gif {
                id: item_id(item),
                url,
                src,
                gif_src,
                width,
                height,
                preview,
            })
        })
        .collect()
}

/// Giphy's results as the picker's GIFs, following Vencord's `toDiscordGif`:
/// `original.url` -> gif_src, `fixed_height.mp4` (or `webp` for `tinywebp`)
/// -> src, `fixed_height` width/height, and `fixed_height_still` or `original`
/// -> preview. Entries missing either are dropped.
pub fn parse_giphy(value: &Value) -> Vec<crate::chat::Gif> {
    let format = if format() == "tinywebp" {
        "webp"
    } else {
        "mp4"
    };
    value["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let url = item["url"].as_str().and_then(https_url)?;
            let images = item.get("images")?;
            let gif_src = images
                .get("original")
                .and_then(|original| original.get("url"))
                .and_then(Value::as_str)
                .and_then(https_url)?;
            let fixed = images.get("fixed_height")?;
            let src = fixed
                .get(format)
                .and_then(Value::as_str)
                .and_then(https_url)?;
            let preview = images
                .get("fixed_height_still")
                .and_then(|still| still.get("url"))
                .and_then(Value::as_str)
                .and_then(https_url)
                .or_else(|| Some(gif_src.clone()))
                .unwrap_or_default();
            Some(crate::chat::Gif {
                id: item_id(item),
                url,
                src,
                gif_src,
                width: fixed.get("width").map(dimension).unwrap_or(0),
                height: fixed.get("height").map(dimension).unwrap_or(0),
                preview,
            })
        })
        .collect()
}

/// Tenor's search suggestions (`results` strings).
pub fn parse_tenor_suggestions(value: &Value) -> Vec<String> {
    value["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|term| term.as_str().map(str::to_owned))
        .collect()
}

/// Giphy's search suggestions (`data[].name`).
pub fn parse_giphy_suggestions(value: &Value) -> Vec<String> {
    value["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tag| tag["name"].as_str().map(str::to_owned))
        .collect()
}

/// Trending categories and the first category's image as the preview.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Categories {
    pub categories: Vec<crate::chat::GifCategory>,
    pub preview: Option<crate::chat::Gif>,
}

/// Tenor's featured categories (`tags[].searchterm` / `image`).
pub fn parse_tenor_categories(value: &Value) -> Categories {
    let categories: Vec<crate::chat::GifCategory> = value["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tag| {
            let name = tag["searchterm"].as_str()?.to_owned();
            let src = https_url(tag["image"].as_str()?)?;
            Some(crate::chat::GifCategory { name, src })
        })
        .collect();
    let preview = categories.first().map(|category| crate::chat::Gif {
        id: None,
        url: String::new(),
        src: category.src.clone(),
        gif_src: category.src.clone(),
        width: 0,
        height: 0,
        preview: category.src.clone(),
    });
    Categories {
        categories,
        preview,
    }
}

/// Giphy's categories (`data[].name` / `gif.images.fixed_height.url`).
pub fn parse_giphy_categories(value: &Value) -> Categories {
    let categories: Vec<crate::chat::GifCategory> = value["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|category| {
            let name = category["name"].as_str()?.to_owned();
            let src = category["gif"]["images"]["fixed_height"]["url"]
                .as_str()
                .and_then(https_url)?;
            Some(crate::chat::GifCategory { name, src })
        })
        .collect();
    let preview = categories.first().map(|category| crate::chat::Gif {
        id: None,
        url: String::new(),
        src: category.src.clone(),
        gif_src: category.src.clone(),
        width: 0,
        height: 0,
        preview: category.src.clone(),
    });
    Categories {
        categories,
        preview,
    }
}

/// Parses a suggestions answer for `provider`.
pub fn parse_suggestions(
    provider: Provider,
    status: u16,
    body: &str,
) -> Result<Vec<String>, String> {
    let name = provider.label();
    if !(200..300).contains(&status) {
        let detail = serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|value| error_detail(&value));
        return Err(match detail {
            Some(detail) => format!("{name} answered {status}: {detail}"),
            None => format!("{name} answered {status}"),
        });
    }
    let value: Value =
        serde_json::from_str(body).map_err(|_| format!("{name} sent an unexpected response."))?;
    match provider {
        Provider::Tenor => Ok(parse_tenor_suggestions(&value)),
        Provider::Giphy => Ok(parse_giphy_suggestions(&value)),
        Provider::Discord => Err("The GIF Provider Switcher is set to Discord.".to_string()),
    }
}

/// Parses a categories answer for `provider`.
pub fn parse_categories(provider: Provider, status: u16, body: &str) -> Result<Categories, String> {
    let name = provider.label();
    if !(200..300).contains(&status) {
        let detail = serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|value| error_detail(&value));
        return Err(match detail {
            Some(detail) => format!("{name} answered {status}: {detail}"),
            None => format!("{name} answered {status}"),
        });
    }
    let value: Value =
        serde_json::from_str(body).map_err(|_| format!("{name} sent an unexpected response."))?;
    match provider {
        Provider::Tenor => Ok(parse_tenor_categories(&value)),
        Provider::Giphy => Ok(parse_giphy_categories(&value)),
        Provider::Discord => Err("The GIF Provider Switcher is set to Discord.".to_string()),
    }
}

fn error_detail(value: &Value) -> Option<String> {
    value
        .get("error")
        .and_then(|error| {
            error
                .get("message")
                .and_then(Value::as_str)
                .or_else(|| error.as_str())
        })
        .or_else(|| value.get("message").and_then(Value::as_str))
        .map(str::to_owned)
        .filter(|detail| !detail.trim().is_empty())
}

/// Reads a provider's answer: GIFs on success, or a clear message that
/// includes the provider's own error when it gave one.
pub fn parse_response(
    provider: Provider,
    status: u16,
    body: &str,
) -> Result<Vec<crate::chat::Gif>, String> {
    let name = provider.label();
    if !(200..300).contains(&status) {
        let detail = serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|value| error_detail(&value));
        return Err(match detail {
            Some(detail) => format!("{name} answered {status}: {detail}"),
            None => format!("{name} answered {status}"),
        });
    }
    let value: Value =
        serde_json::from_str(body).map_err(|_| format!("{name} sent an unexpected response."))?;
    match provider {
        Provider::Discord => Err("The GIF Provider Switcher is set to Discord.".to_string()),
        Provider::Tenor => {
            if value.get("results").and_then(Value::as_array).is_none()
                && value.get("next").is_none()
            {
                return Err(format!("{name} sent an unexpected response."));
            }
            Ok(parse_tenor(&value))
        }
        Provider::Giphy => {
            if value.get("data").and_then(Value::as_array).is_none() {
                return Err(format!("{name} sent an unexpected response."));
            }
            Ok(parse_giphy(&value))
        }
    }
}

/// The one HTTPS client for provider requests: HTTPS only, at most 3
/// redirects, and the configured timeout.
fn http_client(settings: &Settings) -> Result<reqwest::Client, String> {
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
        .timeout(request_timeout(settings))
        .build()
        .map_err(|error| error.to_string())
}

/// Refuses a response body larger than [`MAX_RESPONSE_BYTES`], or `Ok(())`.
/// The check is separate from the request so it can be tested without a
/// network.
pub fn check_response_size(provider: Provider, len: usize) -> Result<(), String> {
    if len > MAX_RESPONSE_BYTES {
        return Err(format!(
            "{} response is too large (max {MAX_RESPONSE_BYTES} bytes).",
            provider.label()
        ));
    }
    Ok(())
}

/// Requests and reads one provider endpoint as JSON.
async fn fetch_json(
    client: &reqwest::Client,
    provider: Provider,
    url: &str,
) -> Result<Value, String> {
    let name = provider.label();
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("could not reach {name}: {error}"))?;
    let status = response.status().as_u16();
    check_response_size(
        provider,
        usize::try_from(response.content_length().unwrap_or(0)).unwrap_or(0),
    )?;
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(format!(
            "{name} response is too large (max {MAX_RESPONSE_BYTES} bytes)."
        ));
    }
    let mut bytes = Vec::new();
    let mut response = response;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("{name} response stopped: {error}"))?
    {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(format!(
                "{name} response is too large (max {MAX_RESPONSE_BYTES} bytes)."
            ));
        }
    }
    let body =
        std::str::from_utf8(&bytes).map_err(|_| format!("{name} sent an unexpected response."))?;
    if !(200..300).contains(&status) {
        let detail = serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|value| error_detail(&value));
        return Err(match detail {
            Some(detail) => format!("{name} answered {status}: {detail}"),
            None => format!("{name} answered {status}"),
        });
    }
    serde_json::from_str(body).map_err(|_| format!("{name} sent an unexpected response."))
}

struct Fetched {
    items: Vec<Value>,
}

async fn fetch_pages(
    settings: &Settings,
    query: Option<&str>,
    limit: u32,
) -> Result<Fetched, String> {
    let provider = settings.provider;
    if provider == Provider::Discord {
        return Err("The GIF Provider Switcher is set to Discord.".to_string());
    }
    let client = http_client(settings)?;
    let mut items: Vec<Value> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    match provider {
        Provider::Tenor => {
            let page_size = limit.min(PAGE_SIZE);
            let mut pos: Option<String> = None;
            while (items.len() as u32) < limit {
                let remaining = limit - items.len() as u32;
                let page_limit = remaining.min(page_size);
                let url = page_url(settings, query, page_limit, pos.as_deref())?;
                let value = fetch_json(&client, provider, &url).await?;
                let page = value["results"].as_array().cloned().unwrap_or_default();
                if page.is_empty() {
                    break;
                }
                let before = items.len();
                for item in page {
                    let id = item_id(&item).unwrap_or_else(|| {
                        item["itemurl"]
                            .as_str()
                            .or_else(|| item["url"].as_str())
                            .unwrap_or_default()
                            .to_string()
                    });
                    if !seen.insert(id) {
                        continue;
                    }
                    items.push(item);
                    if (items.len() as u32) >= limit {
                        break;
                    }
                }
                if items.len() == before {
                    break;
                }
                let next = value["next"].as_str().map(str::to_owned);
                match next {
                    Some(next) if !next.is_empty() && pos.as_deref() != Some(next.as_str()) => {
                        pos = Some(next);
                    }
                    _ => break,
                }
            }
        }
        Provider::Giphy => {
            let pages = limit.div_ceil(PAGE_SIZE);
            for page in 0..pages {
                let offset = page * PAGE_SIZE;
                let page_limit = PAGE_SIZE.min(limit - offset);
                let url = page_url(settings, query, page_limit, Some(&offset.to_string()))?;
                let value = fetch_json(&client, provider, &url).await?;
                for item in value["data"].as_array().into_iter().flatten() {
                    let id = item_id(item).unwrap_or_default();
                    if !seen.insert(id) {
                        continue;
                    }
                    items.push(item.clone());
                    if (items.len() as u32) >= limit {
                        break;
                    }
                }
                if (items.len() as u32) >= limit {
                    break;
                }
            }
        }
        Provider::Discord => unreachable!(),
    }
    Ok(Fetched { items })
}

/// Fetches GIFs for `query`, or trending GIFs when `query` is empty or
/// `None`, from the chosen provider. Full searches ask for 100 results and
/// trending for 50, paging in 50-result pages as the original does.
pub async fn search(
    settings: &Settings,
    query: Option<&str>,
) -> Result<Vec<crate::chat::Gif>, String> {
    if !enabled() {
        return Err("Enable the GIF Provider Switcher plugin first.".to_string());
    }
    let query = query.map(str::trim).filter(|query| !query.is_empty());
    if let Some(query) = query {
        check_query(query)?;
    }
    let limit = if query.is_some() {
        SEARCH_LIMIT
    } else {
        TRENDING_LIMIT
    };
    search_limit(settings, query, limit).await
}

/// Fetches up to `limit` GIFs (used for 20-result integration searches too).
pub async fn search_limit(
    settings: &Settings,
    query: Option<&str>,
    limit: u32,
) -> Result<Vec<crate::chat::Gif>, String> {
    if !enabled() {
        return Err("Enable the GIF Provider Switcher plugin first.".to_string());
    }
    let query = query.map(str::trim).filter(|query| !query.is_empty());
    if let Some(query) = query {
        check_query(query)?;
    }
    let fetched = fetch_pages(settings, query, limit).await?;
    let value = match settings.provider {
        Provider::Tenor => serde_json::json!({ "results": fetched.items }),
        Provider::Giphy => serde_json::json!({ "data": fetched.items }),
        Provider::Discord => return Err("The GIF Provider Switcher is set to Discord.".to_string()),
    };
    match settings.provider {
        Provider::Tenor => Ok(parse_tenor(&value)),
        Provider::Giphy => Ok(parse_giphy(&value)),
        Provider::Discord => Err("The GIF Provider Switcher is set to Discord.".to_string()),
    }
}

/// Fetches search suggestions for `query` (five, as Discord's picker shows).
pub async fn suggestions(settings: &Settings, query: &str) -> Result<Vec<String>, String> {
    if !enabled() {
        return Err("Enable the GIF Provider Switcher plugin first.".to_string());
    }
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let url = suggestions_url(settings, query)?;
    let client = http_client(settings)?;
    let name = settings.provider.label();
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("could not reach {name}: {error}"))?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|error| format!("{name} response stopped: {error}"))?;
    parse_suggestions(settings.provider, status, &body)
}

/// Fetches trending categories and their preview GIF.
pub async fn categories(settings: &Settings) -> Result<Categories, String> {
    if !enabled() {
        return Err("Enable the GIF Provider Switcher plugin first.".to_string());
    }
    let url = categories_url(settings)?;
    let client = http_client(settings)?;
    let value = fetch_json(&client, settings.provider, &url).await?;
    let body = value.to_string();
    parse_categories(settings.provider, 200, &body)
}

/// Reports a picked GIF to Tenor (`/registershare`); a no-op for Giphy as in
/// the original plugin.
pub async fn register_share(settings: &Settings, id: &str, query: &str) -> Result<(), String> {
    let Some(url) = register_share_url(settings, id, query)? else {
        return Ok(());
    };
    let client = http_client(settings)?;
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("could not reach Tenor: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("Tenor answered {}", response.status().as_u16()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_tenor() -> Settings {
        Settings {
            provider: Provider::Tenor,
            ..Settings::default()
        }
    }

    fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(future)
    }

    #[test]
    fn default_settings_are_tenor_and_plugin_is_off() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let settings = Settings::default();
        assert_eq!(settings.provider, Provider::Tenor);
        assert!(settings.api_key.is_empty());
        assert!(settings.tenor_api_key.is_empty());
        assert!(settings.giphy_api_key.is_empty());
        assert_eq!(settings.timeout_secs, DEFAULT_TIMEOUT_SECS);
        assert!(!enabled());
        // Plugin off: the picker falls back to Discord's native provider.
        assert!(active().is_none());
    }

    #[test]
    fn provider_ids_round_trip_and_unknown_is_none() {
        for provider in [Provider::Discord, Provider::Tenor, Provider::Giphy] {
            assert_eq!(Provider::from_id(provider.id()), Some(provider));
            assert!(!provider.label().is_empty());
        }
        assert_eq!(Provider::from_id("klipy"), Some(Provider::Discord));
        assert_eq!(Provider::from_id("other"), None);
        assert_eq!(Provider::from_id(""), None);
        // Vencord's settings list order and default: Tenor, Giphy, Klipy.
        assert_eq!(
            Provider::ALL,
            [Provider::Tenor, Provider::Giphy, Provider::Discord]
        );
        assert_eq!(Provider::default(), Provider::Tenor);
        assert_eq!(
            serde_json::from_str::<Provider>(r#""klipy""#).unwrap(),
            Provider::Discord
        );
        assert_eq!(
            serde_json::from_str::<Provider>(r#""discord""#).unwrap(),
            Provider::Discord
        );
    }

    #[test]
    fn changing_provider_marks_picker_caches_stale_once() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // Start from the default provider and a clear mark.
        set(Settings::default());
        let _ = take_provider_changed();

        // A timeout-only change (same provider) is not a provider change.
        set(Settings {
            provider: Provider::Tenor,
            timeout_secs: 30,
            ..Settings::default()
        });
        assert!(!take_provider_changed());

        set(Settings {
            provider: Provider::Giphy,
            ..Settings::default()
        });
        assert!(take_provider_changed());
        assert!(!take_provider_changed(), "the stale mark is consumed once");

        // Giphy -> Discord is another change; saving the same provider again
        // does not re-mark.
        set(Settings {
            provider: Provider::Discord,
            ..Settings::default()
        });
        assert!(take_provider_changed());
        set(Settings {
            provider: Provider::Discord,
            timeout_secs: 20,
            ..Settings::default()
        });
        assert!(!take_provider_changed());

        // Leave the default for tests beside this one.
        set(Settings::default());
        let _ = take_provider_changed();

        // Toggling the plugin changes the effective provider (Discord while
        // off), so it marks the picker caches stale too; setting the same
        // state again does not.
        set_enabled(false);
        let _ = take_provider_changed();
        set_enabled(true);
        assert!(take_provider_changed());
        set_enabled(true);
        assert!(!take_provider_changed());
        set_enabled(false);
        assert!(take_provider_changed());
        let _ = take_provider_changed();
    }

    #[test]
    fn built_in_keys_mean_no_key_is_required() {
        let mut settings = Settings::default();
        assert!(validate(&settings).is_ok());
        settings.provider = Provider::Tenor;
        assert!(validate(&settings).is_ok());
        settings.api_key = "   ".into();
        assert!(validate(&settings).is_ok());
        settings.provider = Provider::Giphy;
        assert!(validate(&settings).is_ok());
        settings.api_key.clear();
        assert!(validate(&settings).is_ok());
        // Timeout is clamped internally instead of refusing the provider.
        settings.timeout_secs = 0;
        assert!(validate(&settings).is_ok());
        assert_eq!(
            request_timeout(&settings),
            Duration::from_secs(MIN_TIMEOUT_SECS)
        );
        settings.timeout_secs = 5;
        assert_eq!(request_timeout(&settings), Duration::from_secs(5));
        settings.timeout_secs = MAX_TIMEOUT_SECS + 10;
        assert_eq!(
            request_timeout(&settings),
            Duration::from_secs(MAX_TIMEOUT_SECS)
        );
    }

    #[test]
    fn per_provider_key_overrides_use_builtins_when_empty() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_locale("en-US");
        let mut settings = valid_tenor();
        assert_eq!(settings.tenor_key(), TENOR_API_KEY);
        assert_eq!(settings.giphy_key(), GIPHY_API_KEY);
        let mut with_api_key = settings.clone();
        with_api_key.api_key = "legacy key".into();
        assert_eq!(with_api_key.tenor_key(), TENOR_API_KEY);
        assert_eq!(with_api_key.giphy_key(), GIPHY_API_KEY);

        settings.tenor_api_key = " my tenor key ".into();
        settings.giphy_api_key = "giphy-key".into();
        let search = request_url(&settings, Some("cat")).unwrap();
        assert!(search.contains("key=my%20tenor%20key"), "{search}");
        assert!(!search.contains(TENOR_API_KEY), "{search}");
        let suggestions = suggestions_url(&settings, "cat").unwrap();
        assert!(
            suggestions.contains("key=my%20tenor%20key"),
            "{suggestions}"
        );
        let categories = categories_url(&settings).unwrap();
        assert!(categories.contains("key=my%20tenor%20key"), "{categories}");
        let share = register_share_url(&settings, "id", "cat")
            .unwrap()
            .expect("Tenor share URL");
        assert!(share.contains("key=my%20tenor%20key"), "{share}");

        settings.provider = Provider::Giphy;
        let search = request_url(&settings, Some("cat")).unwrap();
        assert!(search.contains("api_key=giphy-key"), "{search}");
        assert!(!search.contains(GIPHY_API_KEY), "{search}");
        let suggestions = suggestions_url(&settings, "cat").unwrap();
        assert!(suggestions.contains("api_key=giphy-key"), "{suggestions}");
        let categories = categories_url(&settings).unwrap();
        assert!(categories.contains("api_key=giphy-key"), "{categories}");

        // Whitespace-only overrides fall back to the built-in keys.
        settings.tenor_api_key = "   ".into();
        settings.giphy_api_key = "   ".into();
        settings.provider = Provider::Tenor;
        let tenor = request_url(&settings, None).unwrap();
        assert!(tenor.contains(&format!("key={TENOR_API_KEY}")), "{tenor}");
        settings.provider = Provider::Giphy;
        let giphy = request_url(&settings, None).unwrap();
        assert!(
            giphy.contains(&format!("api_key={GIPHY_API_KEY}")),
            "{giphy}"
        );
        // Overrides never make settings invalid.
        assert!(validate(&settings).is_ok());
    }

    #[test]
    fn saved_settings_without_per_provider_keys_deserialize_to_builtins() {
        let settings: Settings = serde_json::from_str(
            r#"{"provider":"giphy","api_key":"legacy-key","timeout_secs":20}"#,
        )
        .expect("legacy settings");
        assert_eq!(settings.provider, Provider::Giphy);
        assert_eq!(settings.api_key, "legacy-key");
        assert!(settings.tenor_api_key.is_empty());
        assert!(settings.giphy_api_key.is_empty());
        assert_eq!(settings.tenor_key(), TENOR_API_KEY);
        assert_eq!(settings.giphy_key(), GIPHY_API_KEY);
        assert_eq!(settings.timeout_secs, 20);

        let saved = serde_json::to_value(&settings).expect("serialize settings");
        assert_eq!(saved["tenor_api_key"], "");
        assert_eq!(saved["giphy_api_key"], "");

        // Vencord-style camelCase keys and its `klipy` provider value load
        // into the same settings.
        let vencord: Settings = serde_json::from_str(
            r#"{"provider":"klipy","apiKey":"legacy","tenorApiKey":"t","giphyApiKey":"g","timeoutSecs":25}"#,
        )
        .expect("camelCase settings");
        assert_eq!(vencord.provider, Provider::Discord);
        assert_eq!(vencord.api_key, "legacy");
        assert_eq!(vencord.tenor_key(), "t");
        assert_eq!(vencord.giphy_key(), "g");
        assert_eq!(vencord.timeout_secs, 25);
    }

    #[test]
    fn query_length_is_checked_and_empty_means_trending() {
        assert!(check_query("").is_ok());
        assert!(check_query(&"a".repeat(MAX_QUERY_CHARS)).is_ok());
        let error = check_query(&"a".repeat(MAX_QUERY_CHARS + 1)).unwrap_err();
        assert!(error.contains("too long"));
        assert!(error.contains(&MAX_QUERY_CHARS.to_string()));
    }

    #[test]
    fn request_urls_use_built_in_keys_locale_and_encoded_query() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_locale("en-US");
        let mut settings = valid_tenor();
        // A user key is never sent: the original's public key is used.
        settings.api_key = "user supplied key".into();
        let search = request_url(&settings, Some("cat dog")).unwrap();
        assert!(search.starts_with("https://api.tenor.com/v1/search?"));
        assert!(search.contains("q=cat%20dog"));
        assert!(search.contains(&format!("key={TENOR_API_KEY}")));
        assert!(search.contains("locale=en_us"));
        assert!(search.contains("limit=50"));
        assert!(!search.contains("user%20supplied"));
        let trending = request_url(&settings, None).unwrap();
        assert!(trending.starts_with("https://api.tenor.com/v1/trending?"));
        assert!(trending.contains(&format!("key={TENOR_API_KEY}")));
        // Blank search words also ask for trending GIFs.
        assert_eq!(request_url(&settings, Some("   ")).unwrap(), trending);
        // Cursor pagination adds pos.
        let page = page_url(&settings, Some("cat"), 50, Some("next-cursor")).unwrap();
        assert!(page.contains("pos=next-cursor"));

        settings.provider = Provider::Giphy;
        let search = request_url(&settings, Some("cat & dog")).unwrap();
        assert!(search.starts_with("https://api.giphy.com/v1/gifs/search?"));
        assert!(search.contains(&format!("api_key={GIPHY_API_KEY}")));
        assert!(search.contains("lang=en"));
        assert!(search.contains("q=cat%20%26%20dog"));
        assert!(search.contains("limit=50"));
        assert!(search.contains("offset=0"));
        let trending = request_url(&settings, None).unwrap();
        assert!(trending.starts_with("https://api.giphy.com/v1/gifs/trending?"));
        assert!(trending.contains(&format!("api_key={GIPHY_API_KEY}")));
        // Locale handling: Tenor underscores/lowercases, Giphy zh variants.
        set_locale("zh-TW");
        let giphy = request_url(&settings, None).unwrap();
        assert!(giphy.contains("lang=zh-TW"));
        settings.provider = Provider::Tenor;
        let tenor = request_url(&settings, None).unwrap();
        assert!(tenor.contains("locale=zh_tw"));
        set_locale("en-US");
    }

    #[test]
    fn suggestions_categories_and_registershare_urls_match_original() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_locale("en-US");
        let mut settings = valid_tenor();
        let suggestions = suggestions_url(&settings, "cat dog").unwrap();
        assert!(suggestions.starts_with("https://api.tenor.com/v1/search_suggestions?"));
        assert!(suggestions.contains("q=cat%20dog"));
        assert!(suggestions.contains("limit=5"));
        let categories = categories_url(&settings).unwrap();
        assert!(categories.starts_with("https://api.tenor.com/v1/categories?"));
        assert!(categories.contains("type=featured"));
        let share = register_share_url(&settings, "gif-1", "cat")
            .unwrap()
            .unwrap();
        assert!(share.starts_with("https://api.tenor.com/v1/registershare?"));
        assert!(share.contains("id=gif-1"));
        assert!(share.contains("q=cat"));

        settings.provider = Provider::Giphy;
        let suggestions = suggestions_url(&settings, "cat").unwrap();
        assert!(suggestions.starts_with("https://api.giphy.com/v1/gifs/search/tags?"));
        assert!(suggestions.contains("limit=5"));
        let categories = categories_url(&settings).unwrap();
        assert!(categories.starts_with("https://api.giphy.com/v1/gifs/categories?"));
        assert!(register_share_url(&settings, "id", "q").unwrap().is_none());
    }

    #[test]
    fn request_url_refuses_discord_bad_settings_and_long_queries() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut settings = Settings {
            provider: Provider::Discord,
            ..Settings::default()
        };
        assert!(request_url(&settings, None).is_err());
        settings = valid_tenor();
        settings.timeout_secs = MAX_TIMEOUT_SECS + 1;
        // Timeout no longer refuses the provider; it is clamped.
        assert!(request_url(&settings, None).is_ok());
        settings = valid_tenor();
        let long = "a".repeat(MAX_QUERY_CHARS + 1);
        assert!(
            request_url(&settings, Some(&long))
                .unwrap_err()
                .contains("too long")
        );
    }

    #[test]
    fn parses_tenor_results_like_the_original_and_skips_bad_entries() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_format("tinywebm");
        let gifs = parse_tenor(&json!({
            "results": [
                {
                    "id": "one",
                    "title": "One",
                    "itemurl": "https://tenor.com/view/one",
                    "media": [{
                        "gif": {"url": "https://media.tenor.com/one.gif"},
                        "tinywebm": {"url": "//media.tenor.com/one.webm", "dims": [120, 80]},
                        "tinywebp": {"url": "https://media.tenor.com/one.webp"}
                    }]
                },
                {
                    "id": 2,
                    "itemurl": "https://tenor.com/view/two",
                    "media": [{
                        "gif": {"url": "https://media.tenor.com/two.gif"},
                        "webp": {"url": "https://media.tenor.com/two.webp", "dims": [10, 20]}
                    }]
                },
                // No media: left out.
                {"id": "three", "itemurl": "https://tenor.com/view/three", "media": []},
                // Not HTTPS: left out.
                {
                    "id": "four",
                    "itemurl": "http://tenor.com/view/four",
                    "media": [{"gif": {"url": "http://media.tenor.com/four.gif"}}]
                }
            ]
        }));
        assert_eq!(gifs.len(), 2);
        assert_eq!(gifs[0].id.as_deref(), Some("one"));
        assert_eq!(gifs[0].url, "https://tenor.com/view/one");
        assert_eq!(gifs[0].src, "https://media.tenor.com/one.webm");
        assert_eq!(gifs[0].gif_src, "https://media.tenor.com/one.gif");
        assert_eq!((gifs[0].width, gifs[0].height), (120, 80));
        assert_eq!(gifs[1].id.as_deref(), Some("2"));
        assert_eq!(gifs[1].src, "https://media.tenor.com/two.gif");
        // With tinywebp, the webp pick is preferred when present.
        set_format("tinywebp");
        let gifs = parse_tenor(&json!({
            "results": [{
                "id": "one",
                "itemurl": "https://tenor.com/view/one",
                "media": [{
                    "gif": {"url": "https://media.tenor.com/one.gif"},
                    "tinywebm": {"url": "https://media.tenor.com/one.webm", "dims": [120, 80]},
                    "webp": {"url": "https://media.tenor.com/one.webp", "dims": [60, 40]}
                }]
            }]
        }));
        assert_eq!(gifs[0].src, "https://media.tenor.com/one.webp");
        assert_eq!((gifs[0].width, gifs[0].height), (60, 40));
        set_format("tinywebm");
    }

    #[test]
    fn parses_giphy_results_like_the_original_and_skips_bad_entries() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_format("tinywebm");
        let gifs = parse_giphy(&json!({
            "data": [
                {
                    "id": "abc",
                    "url": "https://giphy.com/gifs/abc",
                    "images": {
                        "fixed_height": {
                            "mp4": "https://media.giphy.com/media/abc/200.mp4",
                            "webp": "https://media.giphy.com/media/abc/200.webp",
                            "url": "https://media.giphy.com/media/abc/200.gif",
                            "width": "200",
                            "height": "150"
                        },
                        "original": {"url": "https://media.giphy.com/media/abc/giphy.gif"}
                    }
                },
                {
                    "id": "def",
                    "url": "https://giphy.com/gifs/def",
                    "images": {
                        "fixed_height": {
                            "url": "https://media.giphy.com/media/def/100.gif",
                            "width": 100,
                            "height": 100
                        },
                        "original": {"url": "https://media.giphy.com/media/def/giphy.gif"}
                    }
                },
                // No images: left out.
                {"id": "none", "url": "https://giphy.com/gifs/none"},
                // Missing original: left out.
                {
                    "id": "bad",
                    "url": "https://giphy.com/gifs/bad",
                    "images": {"fixed_height": {"mp4": "https://media.giphy.com/bad.mp4"}}
                }
            ]
        }));
        // Entry "abc" uses fixed_height.mp4; "def" has no mp4/webp (the
        // original returns null when the selected format is missing), so
        // only "abc" is kept.
        assert_eq!(gifs.len(), 1);
        assert_eq!(gifs[0].id.as_deref(), Some("abc"));
        assert_eq!(gifs[0].src, "https://media.giphy.com/media/abc/200.mp4");
        assert_eq!(
            gifs[0].gif_src,
            "https://media.giphy.com/media/abc/giphy.gif"
        );
        assert_eq!((gifs[0].width, gifs[0].height), (200, 150));
        // tinywebp picks fixed_height.webp.
        set_format("tinywebp");
        let gifs = parse_giphy(&json!({
            "data": [{
                "id": "abc",
                "url": "https://giphy.com/gifs/abc",
                "images": {
                    "fixed_height": {
                        "mp4": "https://media.giphy.com/media/abc/200.mp4",
                        "webp": "https://media.giphy.com/media/abc/200.webp",
                        "width": "200", "height": "150"
                    },
                    "original": {"url": "https://media.giphy.com/media/abc/giphy.gif"}
                }
            }]
        }));
        assert_eq!(gifs[0].src, "https://media.giphy.com/media/abc/200.webp");
        set_format("tinywebm");
    }

    #[test]
    fn tenor_results_carry_the_selected_formats_preview() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_format("tinywebm");
        // Captured Tenor media items carry a `preview` on each format; the
        // original reads it from the format it picked (`mediaItem.preview`).
        let response = json!({
            "results": [{
                "id": "preview-one",
                "itemurl": "https://tenor.com/view/preview-one",
                "media": [{
                    "gif": {"url": "https://media.tenor.com/p1/p1.gif", "dims": [220, 211]},
                    "tinywebm": {
                        "url": "https://media.tenor.com/p1/p1.webm",
                        "preview": "https://media.tenor.com/p1/p1-preview.webm",
                        "dims": [320, 306]
                    },
                    "webp": {
                        "url": "https://media.tenor.com/p1/p1.webp",
                        "preview": "//media.tenor.com/p1/p1-preview.webp",
                        "dims": [498, 476]
                    },
                    "tinygif": {
                        "url": "https://media.tenor.com/p1/p1-tiny.gif",
                        "preview": "http://media.tenor.com/p1/p1-preview.gif"
                    }
                }]
            }]
        });
        let gifs = parse_tenor(&response);
        assert_eq!(gifs.len(), 1);
        assert_eq!(
            gifs[0].preview,
            "https://media.tenor.com/p1/p1-preview.webm"
        );

        // Linux's tinywebp picks the webp media item's own preview and
        // restores a protocol-relative preview to HTTPS.
        set_format("tinywebp");
        let gifs = parse_tenor(&response);
        assert_eq!(gifs[0].src, "https://media.tenor.com/p1/p1.webp");
        assert_eq!(
            gifs[0].preview,
            "https://media.tenor.com/p1/p1-preview.webp"
        );

        // A missing, insecure or non-HTTPS preview leaves the field empty
        // rather than dropping the GIF; entries without the selected format
        // take their fallback's preview.
        set_format("tinywebm");
        let gifs = parse_tenor(&json!({
            "results": [
                {
                    "id": "no-preview",
                    "itemurl": "https://tenor.com/view/no-preview",
                    "media": [{
                        "gif": {"url": "https://media.tenor.com/p2/p2.gif"},
                        "tinywebm": {"url": "https://media.tenor.com/p2/p2.webm", "dims": [320, 306]}
                    }]
                },
                {
                    "id": "insecure-preview",
                    "itemurl": "https://tenor.com/view/insecure-preview",
                    "media": [{
                        "gif": {"url": "https://media.tenor.com/p3/p3.gif"},
                        "tinywebm": {
                            "url": "https://media.tenor.com/p3/p3.webm",
                            "preview": "http://media.tenor.com/p3/p3-preview.webm",
                            "dims": [320, 306]
                        }
                    }]
                },
                {
                    "id": "fallback-preview",
                    "itemurl": "https://tenor.com/view/fallback-preview",
                    "media": [{
                        "gif": {"url": "https://media.tenor.com/p4/p4.gif"},
                        "tinygif": {
                            "url": "https://media.tenor.com/p4/p4-tiny.gif",
                            "preview": "https://media.tenor.com/p4/p4-preview.gif"
                        }
                    }]
                }
            ]
        }));
        assert_eq!(gifs[0].preview, "");
        assert_eq!(gifs[1].preview, "");
        assert_eq!(gifs[2].src, "https://media.tenor.com/p4/p4-tiny.gif");
        assert_eq!(gifs[2].preview, "https://media.tenor.com/p4/p4-preview.gif");
        set_format("tinywebm");
    }

    #[test]
    fn giphy_results_carry_a_still_preview_or_fall_back_to_the_original() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_format("tinywebm");
        let response = json!({
            "data": [{
                "id": "still",
                "url": "https://giphy.com/gifs/still",
                "images": {
                    "original": {"url": "https://media.giphy.com/media/still/giphy.gif"},
                    "fixed_height": {
                        "mp4": "https://media.giphy.com/media/still/200.mp4",
                        "webp": "https://media.giphy.com/media/still/200.webp",
                        "width": "200",
                        "height": "150"
                    },
                    "fixed_height_still": {"url": "//media.giphy.com/media/still/200_s.gif"}
                }
            }, {
                // Captured Giphy pages come without fixed_height_still: the
                // original URL is the preview, as Vencord's fallback does.
                "id": "no-still",
                "url": "https://giphy.com/gifs/no-still",
                "images": {
                    "original": {"url": "https://media.giphy.com/media/no-still/giphy.gif"},
                    "fixed_height": {
                        "mp4": "https://media.giphy.com/media/no-still/200.mp4",
                        "width": "200",
                        "height": "150"
                    }
                }
            }, {
                "id": "bad-still",
                "url": "https://giphy.com/gifs/bad-still",
                "images": {
                    "original": {"url": "https://media.giphy.com/media/bad-still/giphy.gif"},
                    "fixed_height": {"mp4": "https://media.giphy.com/media/bad-still/200.mp4"},
                    "fixed_height_still": {"url": "http://media.giphy.com/media/bad-still/200_s.gif"}
                }
            }]
        });
        let gifs = parse_giphy(&response);
        assert_eq!(gifs.len(), 3);
        assert_eq!(
            gifs[0].preview,
            "https://media.giphy.com/media/still/200_s.gif"
        );
        assert_eq!(gifs[1].preview, gifs[1].gif_src);
        assert_eq!(
            gifs[1].preview,
            "https://media.giphy.com/media/no-still/giphy.gif"
        );
        // An insecure still falls back to the original URL too.
        assert_eq!(gifs[2].preview, gifs[2].gif_src);

        // tinywebp changes only the animated src; the still preview stays.
        set_format("tinywebp");
        let gifs = parse_giphy(&response);
        assert_eq!(gifs[0].src, "https://media.giphy.com/media/still/200.webp");
        assert_eq!(
            gifs[0].preview,
            "https://media.giphy.com/media/still/200_s.gif"
        );
        set_format("tinywebm");
    }

    #[test]
    fn category_previews_come_from_the_first_listed_category() {
        // A Tenor tag without an image is skipped, and the preview follows
        // the first kept category; the original's preview is just `src`.
        let tenor = parse_categories(
            Provider::Tenor,
            200,
            r#"{"tags":[
                {"searchterm":"broken"},
                {"searchterm":"cats","image":"https://media.tenor.com/cat.webp"},
                {"searchterm":"dogs","image":"https://media.tenor.com/dog.webp"}
            ]}"#,
        )
        .unwrap();
        assert_eq!(tenor.categories.len(), 2);
        assert_eq!(tenor.categories[0].name, "cats");
        assert_eq!(tenor.categories[1].name, "dogs");
        let preview = tenor.preview.as_ref().expect("preview GIF");
        assert_eq!(preview.src, "https://media.tenor.com/cat.webp");
        assert_eq!(preview.gif_src, preview.src);
        assert_eq!(preview.preview, preview.src);
        assert_eq!(preview.id, None);
        assert_eq!(preview.url, "");
        assert_eq!((preview.width, preview.height), (0, 0));

        let giphy = parse_categories(
            Provider::Giphy,
            200,
            r#"{"data":[
                {"name":"Actions","gif":{"images":{"fixed_height":{"url":"https://media.giphy.com/media/a/200.gif"}}}},
                {"name":"Reactions","gif":{"images":{"fixed_height":{"url":"https://media.giphy.com/media/b/200.gif"}}}}
            ]}"#,
        )
        .unwrap();
        assert_eq!(giphy.categories.len(), 2);
        assert_eq!(giphy.categories[0].name, "Actions");
        let preview = giphy.preview.as_ref().expect("preview GIF");
        assert_eq!(preview.src, "https://media.giphy.com/media/a/200.gif");
        assert_eq!(preview.gif_src, preview.src);
        assert_eq!(preview.preview, preview.src);
        assert_eq!(preview.url, "");

        // No usable category means no preview at all.
        assert_eq!(
            parse_categories(Provider::Tenor, 200, r#"{"tags":[]}"#).unwrap(),
            Categories::default()
        );
        assert_eq!(
            parse_categories(Provider::Giphy, 200, r#"{"data":[{"name":"empty"}]}"#).unwrap(),
            Categories::default()
        );
        assert!(parse_categories(Provider::Discord, 200, "{}").is_err());
    }

    #[cfg(feature = "discord")]
    #[test]
    fn sync_discord_preferences_wires_format_and_locale_into_urls_and_parsing() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_format("tinywebm");
        set_locale("fr-FR");
        sync_discord_preferences();
        assert_eq!(format(), dislarp_discord::gifs::MEDIA_FORMAT);
        assert_eq!(locale(), dislarp_discord::gifs::LOCALE);

        // The synced locale reaches both providers' URLs.
        let settings = valid_tenor();
        let tenor = request_url(&settings, None).unwrap();
        assert!(tenor.contains("locale=en_us"), "{tenor}");
        let giphy_settings = Settings {
            provider: Provider::Giphy,
            ..Settings::default()
        };
        let giphy = request_url(&giphy_settings, None).unwrap();
        assert!(giphy.contains("lang=en"), "{giphy}");

        // The synced format drives which media item a parsed result uses:
        // Discord's tinywebp maps to Tenor's webp and Giphy's webp.
        let tenor_gifs = parse_tenor(&json!({
            "results": [{
                "id": "one",
                "itemurl": "https://tenor.com/view/one",
                "media": [{
                    "gif": {"url": "https://media.tenor.com/one.gif"},
                    "tinywebm": {"url": "https://media.tenor.com/one.webm", "dims": [320, 306]},
                    "webp": {
                        "url": "https://media.tenor.com/one.webp",
                        "preview": "https://media.tenor.com/one-preview.webp",
                        "dims": [498, 476]
                    }
                }]
            }]
        }));
        assert_eq!(tenor_gifs[0].src, "https://media.tenor.com/one.webp");
        assert_eq!(
            tenor_gifs[0].preview,
            "https://media.tenor.com/one-preview.webp"
        );
        let giphy_gifs = parse_giphy(&json!({
            "data": [{
                "id": "one",
                "url": "https://giphy.com/gifs/one",
                "images": {
                    "original": {"url": "https://media.giphy.com/media/one/giphy.gif"},
                    "fixed_height": {
                        "mp4": "https://media.giphy.com/media/one/200.mp4",
                        "webp": "https://media.giphy.com/media/one/200.webp",
                        "width": "200",
                        "height": "150"
                    }
                }
            }]
        }));
        assert_eq!(
            giphy_gifs[0].src,
            "https://media.giphy.com/media/one/200.webp"
        );
        set_format("tinywebm");
        set_locale("en-US");
    }

    #[test]
    fn parses_suggestions_and_categories() {
        let tenor = parse_suggestions(Provider::Tenor, 200, r#"{"results":["cats","funny cats"]}"#)
            .unwrap();
        assert_eq!(tenor, ["cats", "funny cats"]);
        let giphy =
            parse_suggestions(Provider::Giphy, 200, r#"{"data":[{"name":"dogs"}]}"#).unwrap();
        assert_eq!(giphy, ["dogs"]);

        let tenor = parse_categories(
            Provider::Tenor,
            200,
            r#"{"tags":[{"searchterm":"cats","image":"https://media.tenor.com/cat.png"}]}"#,
        )
        .unwrap();
        assert_eq!(tenor.categories.len(), 1);
        assert_eq!(tenor.categories[0].name, "cats");
        assert_eq!(tenor.categories[0].src, "https://media.tenor.com/cat.png");
        assert_eq!(
            tenor.preview.as_ref().map(|gif| gif.src.as_str()),
            Some("https://media.tenor.com/cat.png")
        );

        let giphy = parse_categories(
            Provider::Giphy,
            200,
            r#"{"data":[{"name":"dogs","gif":{"images":{"fixed_height":{"url":"https://media.giphy.com/dog.gif"}}}}]}"#,
        )
        .unwrap();
        assert_eq!(giphy.categories[0].name, "dogs");
        assert_eq!(giphy.categories[0].src, "https://media.giphy.com/dog.gif");
    }

    #[test]
    fn reads_responses_and_reports_provider_errors() {
        let ok = parse_response(
            Provider::Tenor,
            200,
            r#"{"results":[{"id":"a","itemurl":"https://tenor.com/view/a","media":[{"gif":{"url":"https://media.tenor.com/a.gif"},"tinywebm":{"url":"https://media.tenor.com/a.webm","dims":[1,2]}}]}]}"#,
        )
        .unwrap();
        assert_eq!(ok.len(), 1);
        let empty = parse_response(Provider::Giphy, 200, r#"{"data":[]}"#).unwrap();
        assert!(empty.is_empty());

        let denied =
            parse_response(Provider::Giphy, 403, r#"{"message":"Invalid API key"}"#).unwrap_err();
        assert_eq!(denied, "Giphy answered 403: Invalid API key");
        let tenor_error =
            parse_response(Provider::Tenor, 400, r#"{"error":"bad query"}"#).unwrap_err();
        assert_eq!(tenor_error, "Tenor answered 400: bad query");
        let no_detail = parse_response(Provider::Tenor, 500, "not json").unwrap_err();
        assert_eq!(no_detail, "Tenor answered 500");

        assert_eq!(
            parse_response(Provider::Tenor, 200, "not json").unwrap_err(),
            "Tenor sent an unexpected response."
        );
        assert_eq!(
            parse_response(Provider::Giphy, 200, r#"{"unexpected":true}"#).unwrap_err(),
            "Giphy sent an unexpected response."
        );
        assert!(parse_response(Provider::Discord, 200, "{}").is_err());
    }

    #[test]
    fn search_refuses_before_network_when_plugin_is_off_or_query_too_long() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let settings = valid_tenor();
        set_enabled(false);
        let error = block_on(search(&settings, None)).unwrap_err();
        assert!(error.contains("Enable the GIF Provider Switcher plugin first."));

        set_enabled(true);
        let long = "a".repeat(MAX_QUERY_CHARS + 1);
        let error = block_on(search(&settings, Some(&long))).unwrap_err();
        assert!(error.contains("too long"));
        set_enabled(false);
    }

    #[test]
    fn active_is_only_when_enabled_and_not_discord() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(false);
        set(Settings::default());
        assert!(active().is_none());
        set_enabled(true);
        // Default is Tenor, so enabling the plugin activates it without setup.
        let tenor = valid_tenor();
        set(tenor.clone());
        assert_eq!(active(), Some(tenor));
        let discord = Settings {
            provider: Provider::Discord,
            ..Settings::default()
        };
        set(discord);
        assert!(active().is_none());
        set_enabled(false);
        assert!(active().is_none());
        set(Settings::default());
    }
}

#[test]
fn response_cap_accepts_real_giphy_pages_and_rejects_abuse() {
    // Measured fixtures: a full 50-item Giphy page is about 550 KiB and
    // /gifs/categories is 349,495 bytes; both must pass the guard.
    assert!(check_response_size(Provider::Giphy, 550 * 1024).is_ok());
    assert!(check_response_size(Provider::Giphy, 349_495).is_ok());
    assert!(check_response_size(Provider::Tenor, 2 * 1024 * 1024).is_ok());
    let error = check_response_size(Provider::Giphy, MAX_RESPONSE_BYTES + 1)
        .expect_err("oversized body must be rejected");
    assert!(error.contains("too large"));
    assert!(error.contains("Giphy"));
}

#[test]
fn paging_never_exceeds_the_cap_for_a_full_result_set() {
    // SEARCH_LIMIT 100 is two pages of PAGE_SIZE 50; each page must fit.
    const {
        assert!(PAGE_SIZE <= 50);
        assert!(RESULT_LIMIT <= 100);
        assert!(MAX_RESPONSE_BYTES > 550 * 1024);
    }
}
