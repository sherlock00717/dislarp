//! GIF Provider Switcher plugin: opt-in, consent-gated choice of the GIF
//! provider the picker asks for searches and trending GIFs.
//!
//! Discord is the default provider: with the plugin off, or set to Discord,
//! nothing here runs and the picker asks Discord as before. With Tenor or
//! Giphy chosen, the picker sends the search words and the person's own API
//! key to that provider over HTTPS instead of Discord. No key is built in.
//!
//! What is kept on this device: the provider choice, API key and timeout in
//! `layout.json`. GIF results are handed to the picker, which keeps them in
//! memory only until it closes. Nothing is written to disk by this module.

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
/// Most GIFs a provider request asks for.
pub const RESULT_LIMIT: u32 = 20;
/// Largest response body the plugin reads, in bytes.
pub const MAX_RESPONSE_BYTES: usize = 256 * 1024;

/// Which service the GIF picker asks for searches and trending GIFs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// Discord's own GIF proxy, the default.
    #[default]
    Discord,
    /// Tenor's API, with the person's own key.
    Tenor,
    /// Giphy's API, with the person's own key.
    Giphy,
}

impl Provider {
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
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "discord" => Some(Self::Discord),
            "tenor" => Some(Self::Tenor),
            "giphy" => Some(Self::Giphy),
            _ => None,
        }
    }
}

/// The plugin's settings: the person's own provider choice, key and timeout.
/// There are no built-in API keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The provider the picker asks; Discord by default.
    pub provider: Provider,
    /// The person's own API key for that provider.
    pub api_key: String,
    /// Request timeout in seconds, between [`MIN_TIMEOUT_SECS`] and
    /// [`MAX_TIMEOUT_SECS`].
    pub timeout_secs: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: Provider::Discord,
            api_key: String::new(),
            timeout_secs: DEFAULT_TIMEOUT_SECS,
        }
    }
}

/// Whether the GIF Provider Switcher plugin is enabled right now.
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Set whether the GIF Provider Switcher plugin is enabled.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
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

/// Sets the plugin's settings.
pub fn set(settings: Settings) {
    held(|held| *held = settings);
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

/// Why the settings cannot be used to ask a provider, or `Ok(())`.
pub fn validate(settings: &Settings) -> Result<(), String> {
    if !(MIN_TIMEOUT_SECS..=MAX_TIMEOUT_SECS).contains(&settings.timeout_secs) {
        return Err(format!(
            "Timeout must be between {MIN_TIMEOUT_SECS} and {MAX_TIMEOUT_SECS} seconds."
        ));
    }
    match settings.provider {
        Provider::Discord => Ok(()),
        Provider::Tenor => {
            if settings.api_key.trim().is_empty() {
                return Err("Set your Tenor API key first.".to_string());
            }
            Ok(())
        }
        Provider::Giphy => {
            if settings.api_key.trim().is_empty() {
                return Err("Set your Giphy API key first.".to_string());
            }
            Ok(())
        }
    }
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

/// The HTTPS address to request from the chosen provider for `query`, or
/// `None` for trending GIFs. Checks the settings and the query length first.
/// The returned address holds the API key, so it must not be logged or shown.
pub fn request_url(settings: &Settings, query: Option<&str>) -> Result<String, String> {
    validate(settings)?;
    if settings.provider == Provider::Discord {
        return Err("The GIF Provider Switcher is set to Discord.".to_string());
    }
    let query = query.map(str::trim).filter(|query| !query.is_empty());
    if let Some(query) = query {
        check_query(query)?;
    }
    let key = encode(settings.api_key.trim());
    let limit = RESULT_LIMIT;
    Ok(match settings.provider {
        Provider::Tenor => match query {
            Some(query) => format!(
                "https://api.tenor.com/v1/search?q={}&key={key}&limit={limit}&media_filter=minimal",
                encode(query)
            ),
            None => format!(
                "https://api.tenor.com/v1/trending?key={key}&limit={limit}&media_filter=minimal"
            ),
        },
        Provider::Giphy => match query {
            Some(query) => format!(
                "https://api.giphy.com/v1/gifs/search?api_key={key}&q={}&limit={limit}",
                encode(query)
            ),
            None => format!("https://api.giphy.com/v1/gifs/trending?api_key={key}&limit={limit}"),
        },
        Provider::Discord => unreachable!("Discord was refused above"),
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

/// Tenor's results as the picker's GIFs. Entries without a page or a picture
/// are left out.
pub fn parse_tenor(value: &Value) -> Vec<crate::chat::Gif> {
    value["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let url = https_url(item["url"].as_str()?)?;
            let media = item["media"].as_array()?.iter().find_map(|media| {
                let pick = ["tinywebp", "tinygif", "gif"].iter().find_map(|format| {
                    media
                        .get(*format)
                        .filter(|pick| pick["url"].as_str().is_some())
                })?;
                let src = https_url(pick["url"].as_str()?)?;
                let gif_src = media
                    .get("gif")
                    .and_then(|gif| gif["url"].as_str())
                    .and_then(https_url)
                    .unwrap_or_else(|| src.clone());
                let dims = pick["dims"].as_array();
                let width = dims
                    .and_then(|dims| dims.first())
                    .map(dimension)
                    .unwrap_or(0);
                let height = dims
                    .and_then(|dims| dims.get(1))
                    .map(dimension)
                    .unwrap_or(0);
                Some((src, gif_src, width, height))
            })?;
            let (src, gif_src, width, height) = media;
            Some(crate::chat::Gif {
                id: match &item["id"] {
                    Value::String(id) => Some(id.clone()),
                    Value::Number(id) => Some(id.to_string()),
                    _ => None,
                },
                url,
                src,
                gif_src,
                width,
                height,
            })
        })
        .collect()
}

/// Giphy's results as the picker's GIFs. Entries without a page or a picture
/// are left out.
pub fn parse_giphy(value: &Value) -> Vec<crate::chat::Gif> {
    value["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let url = https_url(item["url"].as_str()?)?;
            let images = item.get("images")?;
            let (src, gif_src, width, height) =
                ["fixed_width", "fixed_width_small", "downsized", "original"]
                    .iter()
                    .find_map(|format| {
                        let image = images.get(*format)?;
                        let src = image
                            .get("webp")
                            .and_then(Value::as_str)
                            .and_then(https_url)
                            .or_else(|| {
                                image.get("url").and_then(Value::as_str).and_then(https_url)
                            })?;
                        let gif_src = images
                            .get("original")
                            .and_then(|original| original.get("url"))
                            .and_then(Value::as_str)
                            .and_then(https_url)
                            .unwrap_or_else(|| src.clone());
                        let width = image.get("width").map(dimension).unwrap_or(0);
                        let height = image.get("height").map(dimension).unwrap_or(0);
                        Some((src, gif_src, width, height))
                    })?;
            Some(crate::chat::Gif {
                id: match &item["id"] {
                    Value::String(id) => Some(id.clone()),
                    Value::Number(id) => Some(id.to_string()),
                    _ => None,
                },
                url,
                src,
                gif_src,
                width,
                height,
            })
        })
        .collect()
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
            if value.get("results").and_then(Value::as_array).is_none() {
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

/// Fetches GIFs for `query`, or trending GIFs when `query` is empty or
/// `None`, from the chosen provider. Refuses before any request when the
/// plugin is off or the settings and query are not valid.
pub async fn search(
    settings: &Settings,
    query: Option<&str>,
) -> Result<Vec<crate::chat::Gif>, String> {
    if !enabled() {
        return Err("Enable the GIF Provider Switcher plugin first.".to_string());
    }
    let url = request_url(settings, query)?;
    let name = settings.provider.label();
    let client = http_client(settings)?;
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("could not reach {name}: {error}"))?;
    let status = response.status().as_u16();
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
    parse_response(settings.provider, status, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_tenor() -> Settings {
        Settings {
            provider: Provider::Tenor,
            api_key: "user supplied key".to_string(),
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
    fn default_settings_are_discord_and_plugin_is_off() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let settings = Settings::default();
        assert_eq!(settings.provider, Provider::Discord);
        assert!(settings.api_key.is_empty());
        assert_eq!(settings.timeout_secs, DEFAULT_TIMEOUT_SECS);
        assert!(!enabled());
        assert!(active().is_none());
    }

    #[test]
    fn provider_ids_round_trip_and_unknown_is_none() {
        for provider in [Provider::Discord, Provider::Tenor, Provider::Giphy] {
            assert_eq!(Provider::from_id(provider.id()), Some(provider));
            assert!(!provider.label().is_empty());
        }
        assert_eq!(Provider::from_id("other"), None);
        assert_eq!(Provider::from_id(""), None);
    }

    #[test]
    fn missing_keys_and_bad_timeouts_are_clear_errors() {
        let mut settings = Settings::default();
        // Discord needs no key.
        assert!(validate(&settings).is_ok());
        settings.provider = Provider::Tenor;
        assert_eq!(
            validate(&settings).unwrap_err(),
            "Set your Tenor API key first."
        );
        settings.api_key = "   ".into();
        assert_eq!(
            validate(&settings).unwrap_err(),
            "Set your Tenor API key first."
        );
        settings.provider = Provider::Giphy;
        assert_eq!(
            validate(&settings).unwrap_err(),
            "Set your Giphy API key first."
        );
        settings.api_key = "user-supplied-key".into();
        assert!(validate(&settings).is_ok());
        settings.timeout_secs = 0;
        assert!(validate(&settings).unwrap_err().contains("Timeout"));
        settings.timeout_secs = MAX_TIMEOUT_SECS + 1;
        assert!(validate(&settings).unwrap_err().contains("Timeout"));
        settings.timeout_secs = 5;
        assert_eq!(request_timeout(&settings), Duration::from_secs(5));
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
    fn request_urls_are_https_and_carry_the_key_and_encoded_query() {
        let mut settings = valid_tenor();
        let search = request_url(&settings, Some("cat dog")).unwrap();
        assert!(search.starts_with("https://api.tenor.com/v1/search?"));
        assert!(search.contains("q=cat%20dog"));
        assert!(search.contains("key=user%20supplied%20key"));
        assert!(search.contains("limit=20"));
        let trending = request_url(&settings, None).unwrap();
        assert!(trending.starts_with("https://api.tenor.com/v1/trending?"));
        assert!(trending.contains("key=user%20supplied%20key"));
        // Blank search words also ask for trending GIFs.
        assert_eq!(request_url(&settings, Some("   ")).unwrap(), trending);

        settings.provider = Provider::Giphy;
        let search = request_url(&settings, Some("cat & dog")).unwrap();
        assert!(search.starts_with("https://api.giphy.com/v1/gifs/search?"));
        assert!(search.contains("api_key=user%20supplied%20key"));
        assert!(search.contains("q=cat%20%26%20dog"));
        let trending = request_url(&settings, None).unwrap();
        assert!(trending.starts_with("https://api.giphy.com/v1/gifs/trending?"));
        assert!(trending.contains("api_key=user%20supplied%20key"));
    }

    #[test]
    fn request_url_refuses_discord_bad_settings_and_long_queries() {
        let mut settings = Settings::default();
        assert!(request_url(&settings, None).is_err());
        settings = valid_tenor();
        settings.api_key.clear();
        assert!(
            request_url(&settings, None)
                .unwrap_err()
                .contains("API key")
        );
        settings = valid_tenor();
        settings.timeout_secs = MAX_TIMEOUT_SECS + 1;
        assert!(
            request_url(&settings, None)
                .unwrap_err()
                .contains("Timeout")
        );
        settings = valid_tenor();
        let long = "a".repeat(MAX_QUERY_CHARS + 1);
        assert!(
            request_url(&settings, Some(&long))
                .unwrap_err()
                .contains("too long")
        );
    }

    #[test]
    fn parses_tenor_results_and_skips_bad_entries() {
        let gifs = parse_tenor(&json!({
            "results": [
                {
                    "id": "one",
                    "url": "https://tenor.com/view/one",
                    "media": [{
                        "tinywebp": {"url": "//media.tenor.com/one.webp", "dims": [120, 80]},
                        "gif": {"url": "https://media.tenor.com/one.gif"}
                    }]
                },
                {
                    "id": 2,
                    "url": "https://tenor.com/view/two",
                    "media": [{
                        "tinygif": {"url": "https://media.tenor.com/two.gif", "dims": [10, 20]}
                    }]
                },
                // No picture: left out.
                {"id": "three", "url": "https://tenor.com/view/three", "media": []},
                // Not HTTPS: left out.
                {
                    "id": "four",
                    "url": "http://tenor.com/view/four",
                    "media": [{"gif": {"url": "http://media.tenor.com/four.gif"}}]
                }
            ]
        }));
        assert_eq!(gifs.len(), 2);
        assert_eq!(gifs[0].id.as_deref(), Some("one"));
        assert_eq!(gifs[0].url, "https://tenor.com/view/one");
        assert_eq!(gifs[0].src, "https://media.tenor.com/one.webp");
        assert_eq!(gifs[0].gif_src, "https://media.tenor.com/one.gif");
        assert_eq!((gifs[0].width, gifs[0].height), (120, 80));
        assert_eq!(gifs[1].id.as_deref(), Some("2"));
        assert_eq!(gifs[1].src, "https://media.tenor.com/two.gif");
        assert_eq!(gifs[1].gif_src, "https://media.tenor.com/two.gif");
        assert_eq!((gifs[1].width, gifs[1].height), (10, 20));
    }

    #[test]
    fn parses_giphy_results_and_skips_bad_entries() {
        let gifs = parse_giphy(&json!({
            "data": [
                {
                    "id": "abc",
                    "url": "https://giphy.com/gifs/abc",
                    "images": {
                        "fixed_width": {
                            "url": "https://media.giphy.com/media/abc/200w.gif",
                            "webp": "https://media.giphy.com/media/abc/200w.webp",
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
                        "fixed_width_small": {
                            "url": "//media.giphy.com/media/def/100w.gif",
                            "width": 100,
                            "height": 100
                        }
                    }
                },
                // No images: left out.
                {"id": "none", "url": "https://giphy.com/gifs/none"},
                // Not HTTPS: left out.
                {
                    "id": "bad",
                    "url": "http://giphy.com/gifs/bad",
                    "images": {"fixed_width": {"url": "https://media.giphy.com/bad.webp"}}
                }
            ]
        }));
        assert_eq!(gifs.len(), 2);
        assert_eq!(gifs[0].id.as_deref(), Some("abc"));
        assert_eq!(gifs[0].src, "https://media.giphy.com/media/abc/200w.webp");
        assert_eq!(
            gifs[0].gif_src,
            "https://media.giphy.com/media/abc/giphy.gif"
        );
        assert_eq!((gifs[0].width, gifs[0].height), (200, 150));
        assert_eq!(gifs[1].id.as_deref(), Some("def"));
        assert_eq!(gifs[1].src, "https://media.giphy.com/media/def/100w.gif");
        assert_eq!(
            gifs[1].gif_src,
            "https://media.giphy.com/media/def/100w.gif"
        );
        assert_eq!((gifs[1].width, gifs[1].height), (100, 100));
    }

    #[test]
    fn reads_responses_and_reports_provider_errors() {
        let ok = parse_response(
            Provider::Tenor,
            200,
            r#"{"results":[{"id":"a","url":"https://tenor.com/view/a","media":[{"gif":{"url":"https://media.tenor.com/a.gif"}}]}]}"#,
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
    fn search_refuses_before_network_when_off_or_unconfigured() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let settings = Settings {
            provider: Provider::Tenor,
            api_key: "user-supplied-key".into(),
            ..Settings::default()
        };
        set_enabled(false);
        let error = block_on(search(&settings, None)).unwrap_err();
        assert!(error.contains("Enable the GIF Provider Switcher plugin first."));

        set_enabled(true);
        let no_key = Settings {
            api_key: String::new(),
            ..settings
        };
        let error = block_on(search(&no_key, None)).unwrap_err();
        assert_eq!(error, "Set your Tenor API key first.");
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
        assert!(active().is_none());
        let tenor = valid_tenor();
        set(tenor.clone());
        assert_eq!(active(), Some(tenor));
        set_enabled(false);
        assert!(active().is_none());
        set(Settings::default());
    }
}
