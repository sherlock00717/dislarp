//! Translator plugin: opt-in, consent-gated translation through a
//! user-supplied HTTPS endpoint and API key.
//!
//! Nothing is translated by default. A person can translate a text
//! explicitly (the Plugins page's Translate button, a message's Translate
//! row, or a `$xx` search prefix), or opt in per channel with Auto. Auto
//! skips code blocks and URLs and enforces the per-minute caps. [`translate`]
//! checks the settings and the length limit before any request is made.
//! No key or endpoint is built in.
//!
//! What is kept on this device: the endpoint, API key and language and limit
//! settings in `layout.json`, and an in-memory cache of at most [`CACHE_CAP`]
//! translated texts, cleared when Dislarp closes or when [`clear_cache`] is
//! called. Nothing is written to disk by this module.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Default request timeout, in seconds.
pub const DEFAULT_TIMEOUT_SECS: u64 = 15;
/// Smallest allowed request timeout, in seconds.
pub const MIN_TIMEOUT_SECS: u64 = 1;
/// Largest allowed request timeout, in seconds.
pub const MAX_TIMEOUT_SECS: u64 = 60;
/// Default largest text sent in one request, in characters.
pub const DEFAULT_MAX_CHARS: usize = 2000;
/// Smallest allowed text limit, in characters.
pub const MIN_MAX_CHARS: usize = 1;
/// Largest allowed text limit, in characters.
pub const MAX_MAX_CHARS: usize = 5000;
/// How many translated texts the in-memory cache keeps.
pub const CACHE_CAP: usize = 50;
/// Largest response body the plugin reads, in bytes.
pub const MAX_RESPONSE_BYTES: usize = 64 * 1024;
/// Longest language code accepted after a `$` prefix, as in `$pt-BR`.
pub const MAX_PREFIX_LEN: usize = 8;
/// Hard cap on automatic translations sent per minute.
pub const MAX_AUTO_MESSAGES_PER_MINUTE: usize = 10;
/// Hard cap on characters sent for automatic translation per minute.
pub const MAX_AUTO_CHARS_PER_MINUTE: usize = 5000;

/// Languages chosen for one channel, used instead of the general source and
/// target for messages and searches in that channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelLanguage {
    pub source: String,
    pub target: String,
    /// Per-channel automatic translation: off unless opted in.
    #[serde(default)]
    pub auto: bool,
}

/// The plugin's settings: the person's own endpoint, key, languages and
/// limits. There are no built-in values for the endpoint or the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// HTTPS address of a LibreTranslate-compatible `/translate` endpoint.
    pub endpoint: String,
    /// The person's own API key for that endpoint.
    pub api_key: String,
    /// Source language code, or "auto" to let the service detect it.
    pub source_language: String,
    /// Target language code.
    pub target_language: String,
    /// Request timeout in seconds, between [`MIN_TIMEOUT_SECS`] and
    /// [`MAX_TIMEOUT_SECS`].
    pub timeout_secs: u64,
    /// Largest text sent in one request, in characters, between
    /// [`MIN_MAX_CHARS`] and [`MAX_MAX_CHARS`].
    pub max_chars: usize,
    /// Per-channel source and target languages, keyed by channel id.
    #[serde(default)]
    pub channel_languages: BTreeMap<String, ChannelLanguage>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            api_key: String::new(),
            source_language: "auto".to_string(),
            target_language: "en".to_string(),
            timeout_secs: DEFAULT_TIMEOUT_SECS,
            max_chars: DEFAULT_MAX_CHARS,
            channel_languages: BTreeMap::new(),
        }
    }
}

/// Whether the Translator plugin is enabled right now.
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Set whether the Translator plugin is enabled.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// Whether the Translator plugin is enabled.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Tests that change the shared enabled flag or use the fake provider take
/// this lock so the tests beside them see their own values.
#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

struct Held {
    settings: Settings,
    cache: VecDeque<(String, String)>,
    auto_window: VecDeque<(Instant, usize)>,
}

impl Held {
    fn new() -> Self {
        Self {
            settings: Settings::default(),
            cache: VecDeque::new(),
            auto_window: VecDeque::new(),
        }
    }
}

#[cfg(not(test))]
static HELD: Mutex<Option<Held>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    // Each test keeps its own, out of the way of the tests beside it.
    static HELD: Mutex<Option<Held>> = const { Mutex::new(None) };
}

fn held<T>(with: impl FnOnce(&mut Held) -> T) -> T {
    let run = |cell: &Mutex<Option<Held>>| {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(guard.get_or_insert_with(Held::new))
    };
    #[cfg(not(test))]
    return run(&HELD);
    #[cfg(test)]
    return HELD.with(run);
}

/// Sets the plugin's settings.
pub fn set(settings: Settings) {
    held(|held| held.settings = settings);
}

/// The plugin's settings.
pub fn settings() -> Settings {
    held(|held| held.settings.clone())
}

/// The request timeout the settings ask for, clamped to the allowed range.
pub fn request_timeout(settings: &Settings) -> Duration {
    Duration::from_secs(
        settings
            .timeout_secs
            .clamp(MIN_TIMEOUT_SECS, MAX_TIMEOUT_SECS),
    )
}

/// Reads a language prefix such as `$fr` in `$fr Bonjour`: returns the
/// target language code and the text after the prefix, without leading
/// spaces. The code is 2 to [`MAX_PREFIX_LEN`] ASCII letters or hyphens
/// (`pt-BR`), followed by whitespace and non-empty text.
pub fn parse_prefix(text: &str) -> Option<(String, &str)> {
    let rest = text.strip_prefix('$')?;
    let split = rest.find(char::is_whitespace)?;
    let (code, after) = rest.split_at(split);
    if !(2..=MAX_PREFIX_LEN).contains(&code.len()) {
        return None;
    }
    if !code.chars().all(|c| c.is_ascii_alphabetic() || c == '-') {
        return None;
    }
    let body = after.trim_start();
    if body.is_empty() {
        return None;
    }
    Some((code.to_ascii_lowercase(), body))
}

/// The settings to use for `channel_id`: the channel's own source and target
/// when set, else the general settings.
pub fn settings_for_channel(settings: &Settings, channel_id: &str) -> Settings {
    let mut out = settings.clone();
    if let Some(channel) = settings.channel_languages.get(channel_id) {
        if !channel.source.trim().is_empty() {
            out.source_language = channel.source.trim().to_string();
        }
        if !channel.target.trim().is_empty() {
            out.target_language = channel.target.trim().to_string();
        }
    }
    out
}

/// Removes fenced code blocks, inline code and URLs before automatic
/// translation. Returns what is left, or empty when only code or URLs were
/// there.
pub fn auto_text(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("```") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 3..];
        match after.find("```") {
            Some(end) => rest = &after[end + 3..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    let mut no_code = String::new();
    let mut in_code = false;
    for ch in out.chars() {
        if ch == '`' {
            in_code = !in_code;
            continue;
        }
        if !in_code {
            no_code.push(ch);
        }
    }
    let words: Vec<&str> = no_code
        .split_whitespace()
        .filter(|word| {
            let low = word.to_ascii_lowercase();
            !(low.starts_with("http://") || low.starts_with("https://") || low.starts_with("www."))
        })
        .collect();
    words.join(" ")
}

/// The automatic target for `channel_id`, if the plugin is enabled and the
/// channel opted in with a target language.
pub fn auto_target(settings: &Settings, channel_id: &str) -> Option<String> {
    if !enabled() {
        return None;
    }
    let channel = settings.channel_languages.get(channel_id)?;
    if !channel.auto || channel.target.trim().is_empty() {
        return None;
    }
    Some(channel.target.trim().to_string())
}

/// Checks the automatic translation caps and records a send at `now`.
/// `Ok(None)` means nothing is sent (channel off, or only code/URLs).
fn auto_take(
    settings: &Settings,
    channel_id: &str,
    text: &str,
    now: Instant,
) -> Result<Option<(String, Settings)>, String> {
    if auto_target(settings, channel_id).is_none() {
        return Ok(None);
    }
    let directed = settings_for_channel(settings, channel_id);
    validate(&directed)?;
    let clean = auto_text(text);
    if clean.is_empty() {
        return Ok(None);
    }
    check_length(&directed, &clean)?;
    let chars = clean.chars().count();
    held(|held| {
        held.auto_window
            .retain(|(at, _)| now.saturating_duration_since(*at) < Duration::from_secs(60));
        let messages = held.auto_window.len();
        let total: usize = held.auto_window.iter().map(|(_, n)| *n).sum();
        if messages >= MAX_AUTO_MESSAGES_PER_MINUTE {
            return Err(format!(
                "Automatic translation limit reached: at most {MAX_AUTO_MESSAGES_PER_MINUTE} messages per minute."
            ));
        }
        if total + chars > MAX_AUTO_CHARS_PER_MINUTE {
            return Err(format!(
                "Automatic translation limit reached: at most {MAX_AUTO_CHARS_PER_MINUTE} characters per minute."
            ));
        }
        held.auto_window.push_back((now, chars));
        Ok(Some((clean, directed)))
    })
}

/// Automatic per-channel translation: sends nothing when the channel is off,
/// the plugin is off, or only code/URLs are present. Enforces the per-minute
/// caps, skips code and URLs, uses the cache and reports provider errors.
pub async fn auto_translate(
    text: &str,
    settings: &Settings,
    channel_id: &str,
) -> Result<Option<String>, String> {
    let Some((clean, directed)) = auto_take(settings, channel_id, text, Instant::now())? else {
        return Ok(None);
    };
    if let Some(hit) = cached(&directed, &clean) {
        return Ok(Some(hit));
    }
    translate(&clean, &directed).await.map(Some)
}

/// The settings and text for one translation: applies the channel's
/// languages, then a leading `$xx` target prefix, which strips the prefix.
pub fn directed(settings: &Settings, channel_id: &str, text: &str) -> (Settings, String) {
    let mut out = settings_for_channel(settings, channel_id);
    if let Some((target, body)) = parse_prefix(text) {
        out.target_language = target;
        return (out, body.to_string());
    }
    (out, text.to_string())
}

/// Why the settings cannot be used to translate, or `Ok(())`.
pub fn validate(settings: &Settings) -> Result<(), String> {
    let endpoint = settings.endpoint.trim();
    if endpoint.is_empty() {
        return Err("Set a translation endpoint first.".to_string());
    }
    if !endpoint.starts_with("https://") {
        return Err("The translation endpoint must start with https://.".to_string());
    }
    if settings.api_key.trim().is_empty() {
        return Err("Set your translation API key first.".to_string());
    }
    if settings.source_language.trim().is_empty() {
        return Err("Set a source language first (or auto).".to_string());
    }
    if settings.target_language.trim().is_empty() {
        return Err("Set a target language first.".to_string());
    }
    if !(MIN_TIMEOUT_SECS..=MAX_TIMEOUT_SECS).contains(&settings.timeout_secs) {
        return Err(format!(
            "Timeout must be between {MIN_TIMEOUT_SECS} and {MAX_TIMEOUT_SECS} seconds."
        ));
    }
    if !(MIN_MAX_CHARS..=MAX_MAX_CHARS).contains(&settings.max_chars) {
        return Err(format!(
            "Maximum text length must be between {MIN_MAX_CHARS} and {MAX_MAX_CHARS} characters."
        ));
    }
    Ok(())
}

/// Why `text` cannot be sent, or `Ok(())`. A negative case never reaches
/// the network in [`translate`].
pub fn check_length(settings: &Settings, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("Type a message to translate.".to_string());
    }
    let count = text.chars().count();
    if count > settings.max_chars {
        return Err(format!(
            "Text is too long to translate: {count} characters (max {}).",
            settings.max_chars
        ));
    }
    Ok(())
}

/// Both checks [`translate`] makes before any request.
pub fn prepare(settings: &Settings, text: &str) -> Result<(), String> {
    validate(settings)?;
    check_length(settings, text)
}

/// The JSON body a LibreTranslate-compatible endpoint takes.
pub fn request_body(settings: &Settings, text: &str) -> serde_json::Value {
    serde_json::json!({
        "q": text,
        "source": settings.source_language.trim(),
        "target": settings.target_language.trim(),
        "format": "text",
        "api_key": settings.api_key.trim(),
    })
}

/// Reads a translation service's answer: the `translatedText` on success,
/// or a clear message that includes the service's own error when it gave one.
pub fn parse_response(status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        let detail = serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|value| {
                value
                    .get("error")
                    .and_then(|error| error.as_str())
                    .map(str::to_owned)
            })
            .filter(|error| !error.trim().is_empty());
        return Err(match detail {
            Some(detail) => format!("translation service answered {status}: {detail}"),
            None => format!("translation service answered {status}"),
        });
    }
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| "translation service sent an unexpected response.".to_string())?;
    let translated = value
        .get("translatedText")
        .and_then(|text| text.as_str())
        .ok_or_else(|| "translation service sent an unexpected response.".to_string())?;
    Ok(translated.to_string())
}

fn cache_key(settings: &Settings, text: &str) -> String {
    format!(
        "{}\n{}\n{}\n{}",
        settings.endpoint.trim(),
        settings.source_language.trim(),
        settings.target_language.trim(),
        text
    )
}

/// A cached translation of `text` under these settings, if the cache holds
/// one.
pub fn cached(settings: &Settings, text: &str) -> Option<String> {
    let key = cache_key(settings, text);
    held(|held| {
        held.cache
            .iter()
            .find(|(cached_key, _)| *cached_key == key)
            .map(|(_, translated)| translated.clone())
    })
}

fn remember(settings: &Settings, text: &str, translated: &str) {
    let key = cache_key(settings, text);
    held(|held| {
        held.cache.retain(|(cached_key, _)| *cached_key != key);
        held.cache.push_back((key, translated.to_string()));
        while held.cache.len() > CACHE_CAP {
            held.cache.pop_front();
        }
    });
}

/// How many translated texts the in-memory cache holds.
pub fn cache_len() -> usize {
    held(|held| held.cache.len())
}

/// The cache's last translation, if any, for the page's current entry.
pub fn last_translation() -> Option<String> {
    held(|held| held.cache.back().map(|(_, translated)| translated.clone()))
}

/// Forgets every cached translation.
pub fn clear_cache() {
    held(|held| held.cache.clear());
}

/// The one HTTPS client for translation requests: HTTPS only, at most 3
/// redirects (each to an HTTPS address), and the configured timeout.
fn http_client(settings: &Settings) -> Result<reqwest::Client, String> {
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
        .timeout(request_timeout(settings))
        .build()
        .map_err(|error| error.to_string())
}

/// Translates `text` through the person's endpoint. Only called from an
/// explicit user action. Checks the settings and the length limit first, so
/// bad or missing settings and too-long text fail without a request.
pub async fn translate(text: &str, settings: &Settings) -> Result<String, String> {
    prepare(settings, text)?;
    if let Some(hit) = cached(settings, text) {
        return Ok(hit);
    }
    let body = serde_json::to_string(&request_body(settings, text))
        .map_err(|error| format!("could not build the translation request: {error}"))?;
    #[cfg(test)]
    if let Some(answer) = fake_exchange(settings.endpoint.trim(), &body) {
        let (status, body) = answer?;
        let translated = parse_response(status, &body)?;
        remember(settings, text, &translated);
        return Ok(translated);
    }
    let client = http_client(settings)?;
    let response = client
        .post(settings.endpoint.trim())
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| format!("could not reach the translation service: {error}"))?;
    let status = response.status().as_u16();
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(format!(
            "translation response is too large (max {MAX_RESPONSE_BYTES} bytes)."
        ));
    }
    let mut bytes = Vec::new();
    let mut response = response;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("translation response stopped: {error}"))?
    {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(format!(
                "translation response is too large (max {MAX_RESPONSE_BYTES} bytes)."
            ));
        }
    }
    let body = std::str::from_utf8(&bytes)
        .map_err(|_| "translation service sent an unexpected response.".to_string())?;
    let translated = parse_response(status, body)?;
    remember(settings, text, &translated);
    Ok(translated)
}

/// Test-only fake provider: an HTTPS endpoint answers with the closure's
/// status and body, so tests cover the request, cache and error paths
/// without a network call.
#[cfg(test)]
type FakeProvider = Box<dyn Fn(&str, &str) -> Result<(u16, String), String>>;

#[cfg(test)]
thread_local! {
    static FAKE_PROVIDER: std::cell::RefCell<Option<FakeProvider>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn fake_exchange(endpoint: &str, body: &str) -> Option<Result<(u16, String), String>> {
    let fake = FAKE_PROVIDER.with(|slot| slot.borrow_mut().take());
    let answer = fake.as_ref().map(|fake| fake(endpoint, body));
    FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = fake);
    answer
}

/// Translates one message or search for `channel_id`: per-channel languages
/// and a leading `$xx` target prefix are applied first. Only called from an
/// explicit user action.
pub async fn translate_for(
    text: &str,
    settings: &Settings,
    channel_id: &str,
) -> Result<String, String> {
    let (settings, body) = directed(settings, channel_id, text);
    translate(&body, &settings).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> Settings {
        Settings {
            endpoint: "https://translate.example.org/translate".to_string(),
            api_key: "user-supplied-key".to_string(),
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
    fn default_settings_are_empty_and_plugin_is_off() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let settings = Settings::default();
        assert!(settings.endpoint.is_empty());
        assert!(settings.api_key.is_empty());
        assert_eq!(settings.source_language, "auto");
        assert_eq!(settings.target_language, "en");
        assert_eq!(settings.timeout_secs, DEFAULT_TIMEOUT_SECS);
        assert_eq!(settings.max_chars, DEFAULT_MAX_CHARS);
        assert!(!enabled());
    }

    #[test]
    fn missing_endpoint_or_key_is_a_clear_error() {
        let mut settings = Settings::default();
        assert_eq!(
            validate(&settings).unwrap_err(),
            "Set a translation endpoint first."
        );
        settings.endpoint = "http://translate.example.org/translate".into();
        assert!(validate(&settings).unwrap_err().contains("https://"));
        settings.endpoint = "https://translate.example.org/translate".into();
        assert_eq!(
            validate(&settings).unwrap_err(),
            "Set your translation API key first."
        );
        // A key that is only spaces still counts as empty.
        settings.api_key = "   ".into();
        assert_eq!(
            validate(&settings).unwrap_err(),
            "Set your translation API key first."
        );
        settings.api_key = "user-supplied-key".into();
        assert!(validate(&settings).is_ok());
    }

    #[test]
    fn missing_languages_are_clear_errors() {
        let mut settings = valid();
        settings.source_language = String::new();
        assert!(validate(&settings).unwrap_err().contains("source language"));
        settings = valid();
        settings.target_language = " ".into();
        assert!(validate(&settings).unwrap_err().contains("target language"));
    }

    #[test]
    fn timeout_and_length_limits_are_enforced() {
        let mut settings = valid();
        settings.timeout_secs = 0;
        assert!(validate(&settings).unwrap_err().contains("Timeout"));
        settings.timeout_secs = MAX_TIMEOUT_SECS + 1;
        assert!(validate(&settings).unwrap_err().contains("Timeout"));
        settings.timeout_secs = 5;
        assert_eq!(request_timeout(&settings), Duration::from_secs(5));
        settings.max_chars = 0;
        assert!(validate(&settings).unwrap_err().contains("text length"));
        settings.max_chars = MAX_MAX_CHARS + 1;
        assert!(validate(&settings).unwrap_err().contains("text length"));
        settings.max_chars = 5;
        assert!(validate(&settings).is_ok());
        assert_eq!(check_length(&settings, "12345"), Ok(()));
        assert_eq!(
            check_length(&settings, "123456").unwrap_err(),
            "Text is too long to translate: 6 characters (max 5)."
        );
        // Characters, not bytes: five multi-byte characters fit.
        assert_eq!(check_length(&settings, "héllo"), Ok(()));
    }

    #[test]
    fn empty_text_is_a_clear_error() {
        let settings = valid();
        assert_eq!(
            check_length(&settings, "   ").unwrap_err(),
            "Type a message to translate."
        );
    }

    #[test]
    fn request_body_carries_the_text_settings_and_key() {
        let settings = valid();
        let body = request_body(&settings, "Hello");
        assert_eq!(body["q"], "Hello");
        assert_eq!(body["source"], "auto");
        assert_eq!(body["target"], "en");
        assert_eq!(body["format"], "text");
        assert_eq!(body["api_key"], "user-supplied-key");
    }

    #[test]
    fn parse_response_reads_translation_and_service_errors() {
        assert_eq!(
            parse_response(200, r#"{"translatedText":"Hola"}"#).unwrap(),
            "Hola"
        );
        assert_eq!(
            parse_response(403, r#"{"error":"Invalid API key"}"#).unwrap_err(),
            "translation service answered 403: Invalid API key"
        );
        assert_eq!(
            parse_response(500, "not json").unwrap_err(),
            "translation service answered 500"
        );
        assert_eq!(
            parse_response(200, r#"{"other":1}"#).unwrap_err(),
            "translation service sent an unexpected response."
        );
        assert_eq!(
            parse_response(200, "not json").unwrap_err(),
            "translation service sent an unexpected response."
        );
    }

    #[test]
    fn cache_is_bounded_and_clearable() {
        clear_cache();
        let settings = valid();
        for index in 0..CACHE_CAP + 5 {
            remember(
                &settings,
                &format!("message {index}"),
                &format!("msg {index}"),
            );
        }
        assert_eq!(cache_len(), CACHE_CAP);
        // The oldest entries went first; the newest is kept.
        assert!(cached(&settings, "message 0").is_none());
        assert_eq!(
            cached(&settings, &format!("message {}", CACHE_CAP + 4)).as_deref(),
            Some(format!("msg {}", CACHE_CAP + 4).as_str())
        );
        assert_eq!(last_translation(), Some(format!("msg {}", CACHE_CAP + 4)));
        clear_cache();
        assert_eq!(cache_len(), 0);
        assert!(last_translation().is_none());
    }

    #[test]
    fn language_prefixes_are_read_and_removed() {
        assert_eq!(
            parse_prefix("$fr Bonjour le monde"),
            Some(("fr".to_string(), "Bonjour le monde"))
        );
        assert_eq!(
            parse_prefix("$pt-BR  ola"),
            Some(("pt-br".to_string(), "ola"))
        );
        assert!(parse_prefix("$f bonjour").is_none(), "too short");
        assert!(parse_prefix("$toolongcode bonjour").is_none());
        assert!(parse_prefix("$fr").is_none(), "no text after");
        assert!(parse_prefix("$fr   ").is_none());
        assert!(parse_prefix("$1x bonjour").is_none());
        assert!(parse_prefix("no prefix here").is_none());
    }

    #[test]
    fn automatic_translation_is_off_by_default_and_skips_code_and_urls() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(false);
        clear_cache();
        let mut settings = valid();
        settings.channel_languages.insert(
            "chan-off".into(),
            ChannelLanguage {
                source: "auto".into(),
                target: "de".into(),
                auto: false,
            },
        );
        assert_eq!(auto_target(&settings, "chan-off"), None);
        assert_eq!(auto_text("Hello ```let x = 1;``` world"), "Hello world");
        assert_eq!(
            auto_text("see https://example.com/a and www.example.org ok"),
            "see and ok"
        );
        assert_eq!(auto_text("```only code```"), "");
        assert_eq!(auto_text("`inline` text"), "text");
        set_enabled(true);
        settings.channel_languages.insert(
            "chan-on".into(),
            ChannelLanguage {
                source: "auto".into(),
                target: "fr".into(),
                auto: true,
            },
        );
        assert_eq!(auto_target(&settings, "chan-on").as_deref(), Some("fr"));
        // Off channel never sends anything, and neither does code/URLs only.
        assert_eq!(
            auto_take(&settings, "chan-off", "Hello", Instant::now()).unwrap(),
            None
        );
        assert_eq!(
            auto_take(&settings, "chan-on", "```x```", Instant::now()).unwrap(),
            None
        );
        // Rate caps: 10 messages per minute, then a visible error; a minute
        // later it is allowed again.
        let t0 = Instant::now();
        for i in 0..MAX_AUTO_MESSAGES_PER_MINUTE {
            assert!(
                auto_take(&settings, "chan-on", &format!("message {i}"), t0)
                    .unwrap()
                    .is_some()
            );
        }
        let err = auto_take(&settings, "chan-on", "one more", t0).unwrap_err();
        assert!(err.contains("at most 10 messages per minute"), "{err}");
        assert!(
            auto_take(&settings, "chan-on", "later", t0 + Duration::from_secs(61))
                .unwrap()
                .is_some()
        );
        // Character cap: a single largest allowed text is below it, but a
        // second one past 5000 characters is refused.
        let mut big = valid();
        big.max_chars = MAX_MAX_CHARS;
        big.channel_languages.insert(
            "big".into(),
            ChannelLanguage {
                source: "auto".into(),
                target: "fr".into(),
                auto: true,
            },
        );
        let t1 = Instant::now() + Duration::from_secs(200);
        assert!(
            auto_take(&big, "big", &"a".repeat(5000), t1)
                .unwrap()
                .is_some()
        );
        let err = auto_take(&big, "big", "b", t1).unwrap_err();
        assert!(err.contains("5000 characters per minute"), "{err}");
        set_enabled(false);
    }

    #[test]
    fn per_channel_languages_and_prefix_choose_the_target() {
        let mut settings = valid();
        settings.channel_languages.insert(
            "chan-1".into(),
            ChannelLanguage {
                source: "auto".into(),
                target: "de".into(),
                auto: false,
            },
        );
        let (for_channel, text) = directed(&settings, "chan-1", "Hello");
        assert_eq!(for_channel.target_language, "de");
        assert_eq!(text, "Hello");
        // Another channel keeps the general target.
        let (other, _) = directed(&settings, "chan-2", "Hello");
        assert_eq!(other.target_language, "en");
        // A prefix wins over the channel's target and strips the prefix.
        let (prefixed, text) = directed(&settings, "chan-1", "$fr Hello");
        assert_eq!(prefixed.target_language, "fr");
        assert_eq!(text, "Hello");
        // The cache key includes the channel's languages, so a translation
        // is not reused for another target.
        assert_ne!(
            cache_key(&for_channel, "Hello"),
            cache_key(&settings, "Hello")
        );
    }

    #[test]
    fn translate_fails_before_any_request_on_bad_settings_or_long_text() {
        let settings = Settings::default();
        let error = block_on(translate("Hello", &settings)).unwrap_err();
        assert_eq!(error, "Set a translation endpoint first.");
        let mut settings = valid();
        settings.api_key.clear();
        let error = block_on(translate("Hello", &settings)).unwrap_err();
        assert_eq!(error, "Set your translation API key first.");
        let mut settings = valid();
        settings.max_chars = 3;
        let error = block_on(translate("Hello", &settings)).unwrap_err();
        assert!(error.contains("too long to translate"));
    }

    #[test]
    fn automatic_translation_uses_a_fake_https_provider_caches_and_shows_errors() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(true);
        clear_cache();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let seen = calls.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |endpoint, body| {
                assert_eq!(endpoint, "https://translate.example.org/translate");
                let body: serde_json::Value = serde_json::from_str(body).expect("JSON body");
                assert_eq!(body["q"], "Hello world");
                assert_eq!(body["source"], "auto");
                assert_eq!(body["target"], "fr");
                assert_eq!(body["api_key"], "user-supplied-key");
                seen.set(seen.get() + 1);
                Ok((200, r#"{"translatedText":"Bonjour le monde"}"#.to_string()))
            }));
        });
        let mut settings = valid();
        settings.channel_languages.insert(
            "chan".into(),
            ChannelLanguage {
                source: "auto".into(),
                target: "fr".into(),
                auto: true,
            },
        );
        // Code and URLs are stripped before the request, and the answer is
        // shown as the automatic translation.
        let result = block_on(auto_translate(
            "Hello world ```code``` https://example.org",
            &settings,
            "chan",
        ))
        .expect("automatic translation");
        assert_eq!(result.as_deref(), Some("Bonjour le monde"));
        assert_eq!(calls.get(), 1);
        // The same text comes from the cache: no second provider call.
        let again =
            block_on(auto_translate("Hello world", &settings, "chan")).expect("cached translation");
        assert_eq!(again.as_deref(), Some("Bonjour le monde"));
        assert_eq!(calls.get(), 1);
        // A provider error reaches the caller and is not cached.
        clear_cache();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(|_, _| {
                Ok((403, r#"{"error":"Invalid API key"}"#.to_string()))
            }));
        });
        let error =
            block_on(auto_translate("Hello world", &settings, "chan")).expect_err("provider error");
        assert_eq!(error, "translation service answered 403: Invalid API key");
        assert_eq!(cache_len(), 0);
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        set_enabled(false);
        clear_cache();
    }
}
