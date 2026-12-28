//! Translator plugin: faithful BetterDiscord Translator v2.8.6 semantics.
//!
//! The default engine is Google's keyless `translate_a/single` endpoint, so
//! translation works out of the box with no API key or endpoint setup.
//! Microsoft, DeepL, DeepSeek, OpenAI-compatible, Yandex, Papago and Baidu
//! require credentials entered by the user in settings; no credentials are
//! embedded in the source. iTranslate uses the user's key or fetches its own
//! published key at runtime when no user key is set.
//! `Settings::endpoint` is required for LibreTranslate and is the optional
//! HTTPS override for OpenAI-compatible. The original's `$fr`/`$de`/`$es`/`$jp`
//! outgoing prefixes, `!` exception prefixes, quote/spoiler original-message
//! handling, language list and in-memory cache are implemented here.
//!
//! Nine of the original's engines are implemented: Google, Microsoft,
//! DeepL (free and paid), DeepSeek, OpenAI-compatible, iTranslate, Yandex,
//! Papago and Baidu, plus LibreTranslate as an advanced generic endpoint.
//!
//! Dislarp's explicit Translate action, `$xx` search prefix and per-channel
//! incoming Auto remain compatible additions. [`translate`] checks settings
//! and length before any request is made.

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
/// Google's keyless translate endpoint (as used by BetterDiscord Translator).
pub const GOOGLE_ENDPOINT: &str = "https://translate.googleapis.com/translate_a/single";
/// Microsoft's translate endpoint.
pub const MICROSOFT_ENDPOINT: &str = "https://api.cognitive.microsofttranslator.com/translate";
/// DeepL's free endpoint.
pub const DEEPL_ENDPOINT: &str = "https://api-free.deepl.com/v2/translate";
/// DeepL's paid (Pro) endpoint, chosen by `Settings::deepl_paid`.
pub const DEEPL_PAID_ENDPOINT: &str = "https://api.deepl.com/v2/translate";
/// DeepSeek's chat-completions endpoint and model (the original's literals).
pub const DEEPSEEK_ENDPOINT: &str = "https://api.deepseek.com/v1/chat/completions";
pub const DEEPSEEK_MODEL: &str = "deepseek-v4-flash";
/// OpenAI-compatible chat-completions endpoint and model.
pub const OPENAI_COMPATIBLE_ENDPOINT: &str = "https://api.openai.com/v1/chat/completions";
pub const OPENAI_COMPATIBLE_MODEL: &str = "gpt-3.5-turbo";
/// iTranslate's JSON endpoint and the page that publishes its public key.
pub const ITRANSLATE_ENDPOINT: &str = "https://web-api.itranslateapp.com/v3/texts/translate";
pub const ITRANSLATE_KEY_SCRIPT: &str = "https://www.itranslate.com/js/webapp/main.js";
/// Yandex's endpoint.
pub const YANDEX_ENDPOINT: &str = "https://translate.yandex.net/api/v1.5/tr/translate";
/// Papago's endpoints.
pub const PAPAGO_ENDPOINT: &str = "https://openapi.naver.com/v1/papago/n2mt";
pub const PAPAGO_DETECT_ENDPOINT: &str = "https://openapi.naver.com/v1/papago/detectLangs";
/// Baidu's endpoint.
pub const BAIDU_ENDPOINT: &str = "https://fanyi-api.baidu.com/api/trans/vip/translate";
/// Microsoft's default subscription region.
pub const MICROSOFT_DEFAULT_REGION: &str = "global";
/// The separator the window uses between a message's body, reply quote and
/// embed parts. It is translated part-by-part so a provider that cannot
/// preserve a custom separator does not collapse the whole message.
const TRANSLATION_SEGMENT: &str = "\n__DISLARP_TRANSLATION_SEGMENT__\n";

/// The default output language sentinel: Discord's own language.
pub const DISCORD_LANGUAGE: &str = "$discord";

/// A language code and its English name, matching the original's Google list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
}

/// The 109 Google language codes from BetterDiscord Translator v2.8.6.
pub static LANGUAGES: &[Language] = &[
    Language {
        code: "af",
        name: "Afrikaans",
    },
    Language {
        code: "am",
        name: "Amharic",
    },
    Language {
        code: "ar",
        name: "Arabic",
    },
    Language {
        code: "az",
        name: "Azerbaijani",
    },
    Language {
        code: "be",
        name: "Belarusian",
    },
    Language {
        code: "bg",
        name: "Bulgarian",
    },
    Language {
        code: "bn",
        name: "Bengali",
    },
    Language {
        code: "bs",
        name: "Bosnian",
    },
    Language {
        code: "ca",
        name: "Catalan",
    },
    Language {
        code: "ceb",
        name: "Cebuano",
    },
    Language {
        code: "co",
        name: "Corsican",
    },
    Language {
        code: "cs",
        name: "Czech",
    },
    Language {
        code: "cy",
        name: "Welsh",
    },
    Language {
        code: "da",
        name: "Danish",
    },
    Language {
        code: "de",
        name: "German",
    },
    Language {
        code: "el",
        name: "Greek",
    },
    Language {
        code: "en",
        name: "English",
    },
    Language {
        code: "eo",
        name: "Esperanto",
    },
    Language {
        code: "es",
        name: "Spanish",
    },
    Language {
        code: "et",
        name: "Estonian",
    },
    Language {
        code: "eu",
        name: "Basque",
    },
    Language {
        code: "fa",
        name: "Persian",
    },
    Language {
        code: "fi",
        name: "Finnish",
    },
    Language {
        code: "fr",
        name: "French",
    },
    Language {
        code: "fy",
        name: "Frisian",
    },
    Language {
        code: "ga",
        name: "Irish",
    },
    Language {
        code: "gd",
        name: "Scots Gaelic",
    },
    Language {
        code: "gl",
        name: "Galician",
    },
    Language {
        code: "gu",
        name: "Gujarati",
    },
    Language {
        code: "ha",
        name: "Hausa",
    },
    Language {
        code: "haw",
        name: "Hawaiian",
    },
    Language {
        code: "hi",
        name: "Hindi",
    },
    Language {
        code: "hmn",
        name: "Hmong",
    },
    Language {
        code: "hr",
        name: "Croatian",
    },
    Language {
        code: "ht",
        name: "Haitian Creole",
    },
    Language {
        code: "hu",
        name: "Hungarian",
    },
    Language {
        code: "hy",
        name: "Armenian",
    },
    Language {
        code: "id",
        name: "Indonesian",
    },
    Language {
        code: "ig",
        name: "Igbo",
    },
    Language {
        code: "is",
        name: "Icelandic",
    },
    Language {
        code: "it",
        name: "Italian",
    },
    Language {
        code: "iw",
        name: "Hebrew",
    },
    Language {
        code: "ja",
        name: "Japanese",
    },
    Language {
        code: "jw",
        name: "Javanese",
    },
    Language {
        code: "ka",
        name: "Georgian",
    },
    Language {
        code: "kk",
        name: "Kazakh",
    },
    Language {
        code: "km",
        name: "Khmer",
    },
    Language {
        code: "kn",
        name: "Kannada",
    },
    Language {
        code: "ko",
        name: "Korean",
    },
    Language {
        code: "ku",
        name: "Kurdish",
    },
    Language {
        code: "ky",
        name: "Kyrgyz",
    },
    Language {
        code: "la",
        name: "Latin",
    },
    Language {
        code: "lb",
        name: "Luxembourgish",
    },
    Language {
        code: "lo",
        name: "Lao",
    },
    Language {
        code: "lt",
        name: "Lithuanian",
    },
    Language {
        code: "lv",
        name: "Latvian",
    },
    Language {
        code: "mg",
        name: "Malagasy",
    },
    Language {
        code: "mi",
        name: "Maori",
    },
    Language {
        code: "mk",
        name: "Macedonian",
    },
    Language {
        code: "ml",
        name: "Malayalam",
    },
    Language {
        code: "mn",
        name: "Mongolian",
    },
    Language {
        code: "mr",
        name: "Marathi",
    },
    Language {
        code: "ms",
        name: "Malay",
    },
    Language {
        code: "mt",
        name: "Maltese",
    },
    Language {
        code: "my",
        name: "Myanmar (Burmese)",
    },
    Language {
        code: "ne",
        name: "Nepali",
    },
    Language {
        code: "nl",
        name: "Dutch",
    },
    Language {
        code: "no",
        name: "Norwegian",
    },
    Language {
        code: "ny",
        name: "Nyanja (Chichewa)",
    },
    Language {
        code: "or",
        name: "Odia (Oriya)",
    },
    Language {
        code: "pa",
        name: "Punjabi",
    },
    Language {
        code: "pl",
        name: "Polish",
    },
    Language {
        code: "ps",
        name: "Pashto",
    },
    Language {
        code: "pt",
        name: "Portuguese",
    },
    Language {
        code: "ro",
        name: "Romanian",
    },
    Language {
        code: "ru",
        name: "Russian",
    },
    Language {
        code: "rw",
        name: "Kinyarwanda",
    },
    Language {
        code: "sd",
        name: "Sindhi",
    },
    Language {
        code: "si",
        name: "Sinhala",
    },
    Language {
        code: "sk",
        name: "Slovak",
    },
    Language {
        code: "sl",
        name: "Slovenian",
    },
    Language {
        code: "sm",
        name: "Samoan",
    },
    Language {
        code: "sn",
        name: "Shona",
    },
    Language {
        code: "so",
        name: "Somali",
    },
    Language {
        code: "sq",
        name: "Albanian",
    },
    Language {
        code: "sr",
        name: "Serbian",
    },
    Language {
        code: "st",
        name: "Sesotho",
    },
    Language {
        code: "su",
        name: "Sundanese",
    },
    Language {
        code: "sv",
        name: "Swedish",
    },
    Language {
        code: "sw",
        name: "Swahili",
    },
    Language {
        code: "ta",
        name: "Tamil",
    },
    Language {
        code: "te",
        name: "Telugu",
    },
    Language {
        code: "tg",
        name: "Tajik",
    },
    Language {
        code: "th",
        name: "Thai",
    },
    Language {
        code: "tk",
        name: "Turkmen",
    },
    Language {
        code: "tl",
        name: "Tagalog (Filipino)",
    },
    Language {
        code: "tr",
        name: "Turkish",
    },
    Language {
        code: "tt",
        name: "Tatar",
    },
    Language {
        code: "ug",
        name: "Uyghur",
    },
    Language {
        code: "uk",
        name: "Ukrainian",
    },
    Language {
        code: "ur",
        name: "Urdu",
    },
    Language {
        code: "uz",
        name: "Uzbek",
    },
    Language {
        code: "vi",
        name: "Vietnamese",
    },
    Language {
        code: "xh",
        name: "Xhosa",
    },
    Language {
        code: "yi",
        name: "Yiddish",
    },
    Language {
        code: "yo",
        name: "Yoruba",
    },
    Language {
        code: "zh-CN",
        name: "Chinese (Simplified)",
    },
    Language {
        code: "zh-TW",
        name: "Chinese (Traditional)",
    },
    Language {
        code: "zu",
        name: "Zulu",
    },
];

/// The translation engines offered in settings. Google is the default and
/// needs no key; the rest are optional advanced choices. The order matches
/// the original's menu (Google, Microsoft, DeepL, DeepSeek, OAI compatible,
/// iTranslate, Yandex, Papago, Baidu), with LibreTranslate last as
/// Dislarp's generic endpoint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    /// Google's keyless `translate_a/single` endpoint (original default).
    #[default]
    #[serde(rename = "googleapi", alias = "google")]
    Google,
    /// Microsoft Translator; needs a user API key.
    #[serde(rename = "microsoft")]
    Microsoft,
    /// DeepL free API, or the paid endpoint with `Settings::deepl_paid`.
    #[serde(rename = "deepl")]
    DeepL,
    /// DeepSeek chat completions; needs a user key (the original's placeholder
    /// is not a usable credential).
    #[serde(rename = "deepseek")]
    DeepSeek,
    /// Any OpenAI chat-completions-compatible endpoint (default OpenAI, or a
    /// user endpoint/model). Needs a user key.
    #[serde(rename = "oaicompat", alias = "openai", alias = "openai-compatible")]
    OpenAICompatible,
    /// iTranslate; uses the user's key or the key published by iTranslate.
    #[serde(rename = "itranslate")]
    ITranslate,
    /// Yandex Translate; needs a user API key.
    #[serde(rename = "yandex")]
    Yandex,
    /// Naver Papago; needs user API credentials (`id secret`).
    #[serde(rename = "papago")]
    Papago,
    /// Baidu Translate; needs user API credentials (`appid secret`).
    #[serde(rename = "baidu")]
    Baidu,
    /// A LibreTranslate-compatible endpoint with an optional key.
    #[serde(rename = "libretranslate", alias = "custom")]
    LibreTranslate,
}

impl Engine {
    /// Every engine, in settings order.
    pub const ALL: [Self; 10] = [
        Self::Google,
        Self::Microsoft,
        Self::DeepL,
        Self::DeepSeek,
        Self::OpenAICompatible,
        Self::ITranslate,
        Self::Yandex,
        Self::Papago,
        Self::Baidu,
        Self::LibreTranslate,
    ];

    /// The name shown in settings, matching the original's labels.
    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Microsoft => "Microsoft",
            Self::DeepL => "DeepL",
            Self::DeepSeek => "DeepSeek",
            Self::OpenAICompatible => "OAI Compatible",
            Self::ITranslate => "iTranslate",
            Self::Yandex => "Yandex",
            Self::Papago => "Papago",
            Self::Baidu => "Baidu",
            Self::LibreTranslate => "LibreTranslate",
        }
    }

    /// The short id used by settings buttons and stored values.
    pub fn id(self) -> &'static str {
        match self {
            Self::Google => "googleapi",
            Self::Microsoft => "microsoft",
            Self::DeepL => "deepl",
            Self::DeepSeek => "deepseek",
            Self::OpenAICompatible => "oaicompat",
            Self::ITranslate => "itranslate",
            Self::Yandex => "yandex",
            Self::Papago => "papago",
            Self::Baidu => "baidu",
            Self::LibreTranslate => "libretranslate",
        }
    }

    /// The engine for a settings id, or `None` for an unknown one.
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "googleapi" | "google" => Some(Self::Google),
            "microsoft" => Some(Self::Microsoft),
            "deepl" => Some(Self::DeepL),
            "deepseek" => Some(Self::DeepSeek),
            "oaicompat" | "openai" | "openai-compatible" => Some(Self::OpenAICompatible),
            "itranslate" => Some(Self::ITranslate),
            "yandex" => Some(Self::Yandex),
            "papago" => Some(Self::Papago),
            "baidu" => Some(Self::Baidu),
            "libretranslate" | "custom" => Some(Self::LibreTranslate),
            _ => None,
        }
    }

    /// Whether settings should offer an endpoint field for this engine.
    /// LibreTranslate has no built-in endpoint and requires one;
    /// OpenAI-compatible has OpenAI's built-in default but takes an HTTPS
    /// override in [`Settings::endpoint`].
    pub fn needs_endpoint(self) -> bool {
        matches!(self, Self::LibreTranslate | Self::OpenAICompatible)
    }

    /// Whether an endpoint is required rather than an optional override.
    pub fn requires_endpoint(self) -> bool {
        matches!(self, Self::LibreTranslate)
    }

    /// Whether a user API key is required. These engines have no embedded
    /// fallback credentials, so an empty key is a validation error. Google
    /// needs no key, LibreTranslate's key is optional, and iTranslate fetches
    /// its own published key when the user leaves the field empty.
    pub fn needs_key(self) -> bool {
        matches!(
            self,
            Self::Microsoft
                | Self::DeepL
                | Self::DeepSeek
                | Self::OpenAICompatible
                | Self::Yandex
                | Self::Papago
                | Self::Baidu
        )
    }

    /// The label for this engine's endpoint field in settings. Only shown
    /// when [`Engine::needs_endpoint`] is true.
    pub fn endpoint_label(self) -> &'static str {
        match self {
            Self::LibreTranslate => "Endpoint URL (https://...; required for LibreTranslate)",
            Self::OpenAICompatible => {
                "Endpoint URL (https://...; optional override; empty uses OpenAI's endpoint)"
            }
            _ => "Endpoint URL (https://...; optional override)",
        }
    }

    /// The label for this engine's API key field in settings.
    pub fn key_label(self) -> &'static str {
        match self {
            Self::Google => "API key (not needed)",
            Self::Papago => "API credentials (required: id secret)",
            Self::Baidu => "API credentials (required: appid secret)",
            _ if self.needs_key() => "API key (required)",
            _ => "API key (optional)",
        }
    }

    /// One line about this engine's key requirements, for the settings card.
    pub fn key_note(self) -> &'static str {
        match self {
            Self::Google => "Google needs no key.",
            Self::Microsoft => "Microsoft requires your own API key.",
            Self::DeepL => "DeepL requires your own API key.",
            Self::DeepSeek => "DeepSeek requires your own API key.",
            Self::OpenAICompatible => "OpenAI-compatible requires your own API key.",
            Self::ITranslate => "Uses your API key, or fetches iTranslate's published key.",
            Self::Yandex => "Yandex requires your own API key.",
            Self::Papago => "Papago requires your own API credentials (id secret).",
            Self::Baidu => "Baidu requires your own API credentials (appid secret).",
            Self::LibreTranslate => "API key is optional; depends on the server.",
        }
    }

    /// The validation error when a required key is missing, or `None` when
    /// this engine can work without a user key.
    pub fn missing_key_error(self) -> Option<&'static str> {
        match self {
            Self::Microsoft => Some("Set a Microsoft API key first."),
            Self::DeepL => Some("Set a DeepL API key first."),
            Self::DeepSeek => Some("Set a DeepSeek API key first."),
            Self::OpenAICompatible => Some("Set an OpenAI-compatible API key first."),
            Self::Yandex => Some("Set a Yandex API key first."),
            Self::Papago => Some("Set Papago API credentials first (id secret)."),
            Self::Baidu => Some("Set Baidu API credentials first (appid secret)."),
            _ => None,
        }
    }

    /// Microsoft's supported languages (original `translationEngines.microsoft`).
    const MICROSOFT_LANGUAGES: &[&str] = &[
        "af", "am", "ar", "az", "ba", "bg", "bn", "bs", "ca", "cs", "cy", "da", "de", "el", "en",
        "es", "et", "eu", "fa", "fi", "fil", "fr", "fr-CA", "ga", "gl", "gu", "ha", "he", "hi",
        "hr", "ht", "hu", "hy", "id", "ig", "is", "it", "ja", "ka", "kk", "km", "kn", "ko", "ku",
        "ky", "lo", "lt", "lv", "mg", "mi", "mk", "ml", "mr", "ms", "mt", "my", "ne", "nl", "or",
        "pa", "pl", "ps", "pt", "pt-PT", "ro", "ru", "rw", "sd", "si", "sk", "sl", "sm", "sn",
        "so", "sq", "st", "sv", "sw", "ta", "te", "th", "tk", "tr", "tt", "ug", "uk", "ur", "uz",
        "vi", "xh", "yo", "zh-CN", "zh-TW", "zu",
    ];

    /// DeepL's supported languages (original `translationEngines.deepl`).
    const DEEPL_LANGUAGES: &[&str] = &[
        "bg", "cs", "da", "de", "en", "el", "es", "et", "fi", "fr", "hu", "id", "it", "ja", "ko",
        "lt", "lv", "nl", "no", "pl", "pt", "ro", "ru", "sk", "sl", "sv", "tr", "uk", "zh",
    ];

    /// iTranslate's supported languages: its own list plus every Google code
    /// the original unions in (`translationEngines.itranslate`).
    const ITRANSLATE_LANGUAGES: &[&str] = &[
        "af", "ar", "az", "be", "bg", "bn", "bs", "ca", "ceb", "cs", "cy", "da", "de", "el", "en",
        "eo", "es", "et", "eu", "fa", "fi", "fil", "fr", "ga", "gl", "gu", "ha", "he", "hi", "hmn",
        "hr", "ht", "hu", "hy", "id", "ig", "is", "it", "ja", "jw", "ka", "kk", "km", "kn", "ko",
        "la", "lo", "lt", "lv", "mg", "mi", "mk", "ml", "mn", "mr", "ms", "mt", "my", "ne", "nl",
        "no", "ny", "pa", "pl", "pt-BR", "pt-PT", "ro", "ru", "si", "sk", "sl", "so", "sq", "sr",
        "st", "su", "sv", "sw", "ta", "te", "tg", "th", "tr", "uk", "ur", "uz", "vi", "we", "yi",
        "yo", "zh-CN", "zh-TW", "zu",
    ];

    /// Yandex's supported languages (original `translationEngines.yandex`).
    const YANDEX_LANGUAGES: &[&str] = &[
        "af", "am", "ar", "az", "ba", "be", "bg", "bn", "bs", "ca", "ceb", "cs", "cy", "da", "de",
        "el", "en", "eo", "es", "et", "eu", "fa", "fi", "fr", "ga", "gd", "gl", "gu", "he", "hi",
        "hr", "ht", "hu", "hy", "id", "is", "it", "ja", "jv", "ka", "kk", "km", "kn", "ko", "ky",
        "la", "lb", "lo", "lt", "lv", "mg", "mhr", "mi", "mk", "ml", "mn", "mr", "ms", "mt", "my",
        "ne", "nl", "no", "pa", "pap", "pl", "pt", "ro", "ru", "si", "sk", "sl", "sq", "sr", "su",
        "sv", "sw", "ta", "te", "tg", "th", "tl", "tr", "tt", "udm", "uk", "ur", "uz", "vi", "xh",
        "yi", "zh",
    ];

    /// Papago's supported languages (original `translationEngines.papago`).
    const PAPAGO_LANGUAGES: &[&str] = &[
        "en", "es", "fr", "id", "ja", "ko", "th", "vi", "zh-CN", "zh-TW",
    ];

    /// Baidu's supported languages (original `translationEngines.baidu`).
    const BAIDU_LANGUAGES: &[&str] = &[
        "ar", "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "hu", "it", "ja", "ko",
        "nl", "pl", "pt", "ro", "ru", "sl", "sv", "th", "vi", "zh", "zh-CN", "zh-TW",
    ];

    /// The language codes this engine accepts as source or target. Auto and
    /// the four local encodings are accepted by every engine (see
    /// [`Engine::supports_language`]).
    pub fn language_codes(self) -> Box<dyn Iterator<Item = &'static str> + 'static> {
        match self {
            Self::Google | Self::DeepSeek | Self::OpenAICompatible | Self::LibreTranslate => {
                Box::new(LANGUAGES.iter().map(|language| language.code))
            }
            Self::Microsoft => Box::new(Self::MICROSOFT_LANGUAGES.iter().copied()),
            Self::DeepL => Box::new(Self::DEEPL_LANGUAGES.iter().copied()),
            Self::ITranslate => Box::new(Self::ITRANSLATE_LANGUAGES.iter().copied()),
            Self::Yandex => Box::new(Self::YANDEX_LANGUAGES.iter().copied()),
            Self::Papago => Box::new(Self::PAPAGO_LANGUAGES.iter().copied()),
            Self::Baidu => Box::new(Self::BAIDU_LANGUAGES.iter().copied()),
        }
    }

    /// Whether this engine can translate between `code` and itself. `auto`
    /// and the local encodings (`binary`, `braille`, `morse`, `hex`) are
    /// accepted by every engine, matching the original's `validTranslator`
    /// special-case/auto rules. Codes are normalized (for example `jp` ->
    /// `ja`) before the check.
    pub fn supports_language(self, code: &str) -> bool {
        let code = code.trim();
        if code.eq_ignore_ascii_case("auto") || parse_special(code).is_some() {
            return true;
        }
        let Some(normalized) = normalize_language(code) else {
            return false;
        };
        let mut candidates: Vec<&str> = vec![normalized];
        // Historical aliases and alternate BCP-47 forms used by different
        // engines (`iw`/`he`, `jw`/`jv`, `fil`/`tl`) are the same language.
        if normalized.eq_ignore_ascii_case("iw") {
            candidates.push("he");
        }
        if normalized.eq_ignore_ascii_case("he") {
            candidates.push("iw");
        }
        if normalized.eq_ignore_ascii_case("jw") {
            candidates.push("jv");
        }
        if normalized.eq_ignore_ascii_case("jv") {
            candidates.push("jw");
        }
        if !code.eq_ignore_ascii_case(normalized) {
            candidates.push(code);
        }
        candidates.into_iter().any(|candidate| {
            self.language_codes()
                .any(|supported| supported.eq_ignore_ascii_case(candidate))
        })
    }
}

/// One configurable outgoing translation prefix, e.g. `$fr` -> `fr`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prefix {
    /// The prefix matched at the start of a sent message, e.g. `$fr`.
    pub prefix: String,
    /// The target language code the prefix selects, e.g. `fr` or `ja`.
    pub language: String,
}

fn default_prefixes() -> Vec<Prefix> {
    vec![
        Prefix {
            prefix: "$fr".to_string(),
            language: "fr".to_string(),
        },
        Prefix {
            prefix: "$de".to_string(),
            language: "de".to_string(),
        },
        Prefix {
            prefix: "$es".to_string(),
            language: "es".to_string(),
        },
        Prefix {
            prefix: "$jp".to_string(),
            language: "ja".to_string(),
        },
    ]
}

fn default_exceptions() -> Vec<String> {
    vec!["!".to_string()]
}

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

/// The plugin's settings: keyless Google by default, with optional advanced
/// engine, endpoint, region, model and key overrides. `endpoint` and
/// `api_key` are kept so existing saved layout files deserialize without
/// breaking.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Optional HTTPS endpoint. It is the OpenAI-compatible override (empty
    /// means the OpenAI default) and the LibreTranslate address.
    pub endpoint: String,
    /// Optional API key. Google needs none; Microsoft, DeepL, DeepSeek,
    /// OpenAI-compatible and Yandex require one. For Papago and Baidu it
    /// holds two space-separated credentials (`id secret` / `appid secret`).
    pub api_key: String,
    /// Microsoft's subscription region (`global` means the default).
    pub region: String,
    /// True to use DeepL's paid endpoint (`api.deepl.com`) instead of free.
    pub deepl_paid: bool,
    /// Model id for OpenAI-compatible engines; empty means the default.
    pub openai_model: String,
    /// The primary translation engine; Google by default.
    pub engine: Engine,
    /// An optional backup engine tried if the primary fails.
    pub backup_engine: Option<Engine>,
    /// Source language code, or "auto" to let the service detect it.
    pub source_language: String,
    /// Target language code, or "$discord" for Discord's own language.
    pub target_language: String,
    /// Request timeout in seconds, between [`MIN_TIMEOUT_SECS`] and
    /// [`MAX_TIMEOUT_SECS`].
    pub timeout_secs: u64,
    /// Largest text sent in one request, in characters, between
    /// [`MIN_MAX_CHARS`] and [`MAX_MAX_CHARS`].
    pub max_chars: usize,
    /// Per-channel source and target languages, keyed by channel id.
    pub channel_languages: BTreeMap<String, ChannelLanguage>,
    /// Per-server (guild) source and target languages, keyed by guild id.
    /// They apply to a server's channels that have no channel entry of their
    /// own, matching upstream Translator's `guildLanguages` fallback.
    #[serde(default)]
    pub guild_languages: BTreeMap<String, ChannelLanguage>,
    /// Configurable outgoing `$xx` prefixes (default `$fr/$de/$es/$jp`).
    pub prefixes: Vec<Prefix>,
    /// Message-start exceptions (default `!`) skipped by outgoing translation.
    pub exceptions: Vec<String>,
    /// Append the original message as a quote or spoiler when translating.
    pub send_original: bool,
    /// Show the original message alongside a translation.
    pub show_original: bool,
    /// Use `||spoiler||` instead of a quote for the original message.
    pub use_spoiler_in_original: bool,
    /// Per-chat translation toggle, or one global toggle when false.
    pub use_per_chat: bool,
    /// Show the message context-menu Translate row.
    pub add_translate_button: bool,
    /// Show the quick translate button on messages.
    pub add_quick_translate_button: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            api_key: String::new(),
            region: MICROSOFT_DEFAULT_REGION.to_string(),
            deepl_paid: false,
            openai_model: String::new(),
            engine: Engine::Google,
            backup_engine: None,
            source_language: "auto".to_string(),
            target_language: DISCORD_LANGUAGE.to_string(),
            timeout_secs: DEFAULT_TIMEOUT_SECS,
            max_chars: DEFAULT_MAX_CHARS,
            channel_languages: BTreeMap::new(),
            guild_languages: BTreeMap::new(),
            prefixes: default_prefixes(),
            exceptions: default_exceptions(),
            send_original: false,
            show_original: false,
            use_spoiler_in_original: false,
            use_per_chat: true,
            add_translate_button: true,
            add_quick_translate_button: true,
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
    discord_locale: String,
}

impl Held {
    fn new() -> Self {
        Self {
            settings: Settings::default(),
            cache: VecDeque::new(),
            auto_window: VecDeque::new(),
            discord_locale: "en".to_string(),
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

/// Sets Discord's locale, used to resolve the `$discord` output language.
///
/// The Discord snapshot's account locale (`user.locale` from READY) is fed
/// here as it arrives, so `$discord` selects the account's own language.
/// The setter and resolution logic handle region-tagged codes such as
/// `fr-FR` or `de-DE`, and English is the fallback until a locale arrives.
pub fn set_discord_locale(locale: &str) {
    held(|held| held.discord_locale = locale.to_string());
}

/// Discord's locale as used for `$discord` (defaults to `en`). The Discord
/// account's `user.locale` from READY is threaded here by the application;
/// until it arrives, `$discord` resolves to English.
pub fn discord_locale() -> String {
    held(|held| held.discord_locale.clone())
}

/// The request timeout the settings ask for, clamped to the allowed range.
pub fn request_timeout(settings: &Settings) -> Duration {
    Duration::from_secs(
        settings
            .timeout_secs
            .clamp(MIN_TIMEOUT_SECS, MAX_TIMEOUT_SECS),
    )
}

/// Finds a supported language code, case-insensitively, with the original
/// aliases (`jp` -> `ja`, `zh` -> `zh-CN`, `fil` -> `tl`).
pub fn normalize_language(code: &str) -> Option<&'static str> {
    let code = code.trim();
    let lower = code.to_ascii_lowercase();
    let alias = match lower.as_str() {
        "jp" => "ja",
        "zh" => "zh-CN",
        "zh-hans" | "zh_cn" => "zh-CN",
        "zh-hant" | "zh_tw" => "zh-TW",
        "he" => "iw",
        "fil" => "tl",
        "pt-br" | "pt-bt" => "pt",
        "pt-pt" => "pt",
        _ => lower.as_str(),
    };
    LANGUAGES
        .iter()
        .find(|language| language.code.eq_ignore_ascii_case(alias))
        .or_else(|| {
            // Discord locales carry a region (`en-US`, `fr-FR`, `de-DE`);
            // translate them to the base Google code when one exists.
            if alias.contains('-') || alias.contains('_') {
                let base = alias.split(['-', '_']).next().unwrap_or(alias);
                LANGUAGES
                    .iter()
                    .find(|language| language.code.eq_ignore_ascii_case(base))
            } else {
                None
            }
        })
        .map(|language| language.code)
}

/// The display name for a language code, or `None` if unsupported.
pub fn language_name(code: &str) -> Option<&'static str> {
    let code = normalize_language(code)?;
    LANGUAGES
        .iter()
        .find(|language| language.code == code)
        .map(|language| language.name)
}

/// Whether `code` is a supported source language (`auto` or a Google code).
pub fn is_supported_source(code: &str) -> bool {
    let trimmed = code.trim();
    trimmed.eq_ignore_ascii_case("auto")
        || parse_special(trimmed).is_some()
        || normalize_language(trimmed).is_some()
}

/// Whether `code` is a supported target language (`$discord`, `auto` coerced
/// to English, or a Google code).
pub fn is_supported_target(code: &str) -> bool {
    let trimmed = code.trim();
    trimmed.eq_ignore_ascii_case(DISCORD_LANGUAGE)
        || trimmed.eq_ignore_ascii_case("auto")
        || parse_special(trimmed).is_some()
        || normalize_language(trimmed).is_some()
}

/// Resolves a target language choice to a concrete Google code: `$discord`
/// becomes Discord's locale (English fallback), `auto` becomes `en`, and
/// unknown codes fall back to `en`.
pub fn resolve_target(code: &str) -> String {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return "en".to_string();
    }
    if parse_special(trimmed).is_some() {
        return trimmed.to_ascii_lowercase();
    }
    if trimmed.eq_ignore_ascii_case(DISCORD_LANGUAGE) {
        return resolve_target(&discord_locale());
    }
    if trimmed.eq_ignore_ascii_case("auto") {
        return "en".to_string();
    }
    normalize_language(trimmed).unwrap_or("en").to_string()
}

/// Resolves a source language choice: `auto` stays `auto`; unknown codes
/// fall back to `auto`.
pub fn resolve_source(code: &str) -> String {
    let trimmed = code.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        return "auto".to_string();
    }
    if parse_special(trimmed).is_some() {
        return trimmed.to_ascii_lowercase();
    }
    normalize_language(trimmed).unwrap_or("auto").to_string()
}

/// The language override for `channel_id`: a channel's own entry first, then
/// a server-level entry for the channel's guild. A room id such as
/// `discord:10:11` supplies both its channel and guild ids; older builds also
/// stored server entries in `channel_languages` under the guild id, which is
/// still honored.
pub fn channel_language<'a>(
    settings: &'a Settings,
    channel_id: &str,
) -> Option<&'a ChannelLanguage> {
    if let Some(entry) = settings.channel_languages.get(channel_id) {
        return Some(entry);
    }
    let (channel, guild) = match crate::discord::parse_room(channel_id) {
        Some((guild, channel)) => (Some(channel), Some(guild)),
        None => (None, None),
    };
    if let Some(channel) = channel
        && let Some(entry) = settings.channel_languages.get(channel)
    {
        return Some(entry);
    }
    if let Some(guild) = guild {
        if let Some(entry) = settings.guild_languages.get(guild) {
            return Some(entry);
        }
        // Compatibility with overrides saved before guild_languages existed.
        if let Some(entry) = settings.channel_languages.get(guild) {
            return Some(entry);
        }
    }
    settings.guild_languages.get(channel_id)
}

/// The settings to use for `channel_id`: the channel's own source and target
/// when set, else its server's override, else the general settings.
pub fn settings_for_channel(settings: &Settings, channel_id: &str) -> Settings {
    let mut out = settings.clone();
    if let Some(channel) = channel_language(settings, channel_id) {
        if !channel.source.trim().is_empty() {
            out.source_language = channel.source.trim().to_string();
        }
        if !channel.target.trim().is_empty() {
            out.target_language = channel.target.trim().to_string();
        }
    }
    out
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

pub fn parse_prefix_list(text: &str) -> Vec<Prefix> {
    text.split(',')
        .filter_map(|entry| {
            let entry = entry.trim();
            if entry.is_empty() {
                return None;
            }
            let (prefix, language) = entry.split_once('=')?;
            let prefix = prefix.trim();
            let language = language.trim();
            if prefix.is_empty() || language.is_empty() {
                return None;
            }
            Some(Prefix {
                prefix: prefix.to_string(),
                language: language.to_string(),
            })
        })
        .collect()
}

/// Formats prefixes for the settings field (`$fr=fr, $de=de`).
pub fn format_prefix_list(prefixes: &[Prefix]) -> String {
    prefixes
        .iter()
        .map(|entry| format!("{}={}", entry.prefix, entry.language))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Matches the configured outgoing prefixes (`$fr/$de/$es/$jp` by default)
/// at the start of a trimmed message, returning the target language and the
/// remaining text.
pub fn send_prefix(settings: &Settings, text: &str) -> Option<(String, String)> {
    let trimmed = text.trim();
    for entry in &settings.prefixes {
        let prefix = entry.prefix.trim();
        if prefix.is_empty() || !trimmed.starts_with(prefix) {
            continue;
        }
        let clean = trimmed[prefix.len()..].trim();
        if clean.is_empty() {
            continue;
        }
        return Some((entry.language.trim().to_string(), clean.to_string()));
    }
    None
}

/// Whether `text` starts with one of the configured exceptions (`!` by
/// default), in which case outgoing translation is skipped.
pub fn is_exception(settings: &Settings, text: &str) -> bool {
    let trimmed = text.trim_start();
    settings
        .exceptions
        .iter()
        .any(|exception| !exception.is_empty() && trimmed.starts_with(exception.as_str()))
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
    let channel = channel_language(settings, channel_id)?;
    if !channel.auto || channel.target.trim().is_empty() {
        return None;
    }
    Some(resolve_target(&channel.target))
}

/// Whether outgoing translation is switched on for `channel_id`.
pub fn outgoing_enabled(settings: &Settings, channel_id: &str) -> bool {
    enabled() && channel_language(settings, channel_id).is_some_and(|channel| channel.auto)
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

/// Masks words in outgoing text that begin with one of the configured
/// exceptions, so the provider cannot translate them; `restore` puts them
/// back. The original does this per word for sent messages (not just for the
/// whole message), e.g. "hello !world" translates as "hello <masked>".
fn mask_outgoing_exceptions(text: &str, exceptions: &[String]) -> (String, Vec<String>) {
    let mut masked = String::new();
    let mut stored: Vec<String> = Vec::new();
    for word in text.split(' ') {
        let is_exception = exceptions.iter().any(|exception| {
            !exception.is_empty()
                && word.len() > exception.len()
                && word.starts_with(exception.as_str())
        });
        if is_exception {
            let index = stored.len();
            stored.push(word.to_string());
            masked.push_str("{{");
            masked.push_str(&index.to_string());
            masked.push_str("}}");
        } else {
            masked.push_str(word);
        }
        masked.push(' ');
    }
    (masked.trim_end().to_string(), stored)
}

/// Replaces the placeholders produced by [`mask_outgoing_exceptions`] with the
/// original words.
fn restore_outgoing_exceptions(text: &str, stored: &[String]) -> String {
    let mut translated = text.to_string();
    for (index, word) in stored.iter().enumerate() {
        translated = translated.replace(&format!("{{{{{index}}}}}"), word);
    }
    translated
}

/// Translates outgoing `text` while keeping exception-prefixed words intact,
/// then appends the original when `send_original` is on.
async fn translate_outgoing_text(
    text: &str,
    directed: &Settings,
    settings: &Settings,
) -> Result<String, String> {
    let (masked, stored) = mask_outgoing_exceptions(text, &settings.exceptions);
    let translated = translate(&masked, directed).await?;
    Ok(restore_outgoing_exceptions(&translated, &stored))
}

/// How the original appends the original message when translating outgoing
/// text: a Markdown quote, or `||spoilers||` when that option is on.
pub fn compose_outgoing(translated: &str, original: &str, settings: &Settings) -> String {
    if !settings.send_original || translated.trim().is_empty() {
        return translated.to_string();
    }
    if settings.use_spoiler_in_original {
        format!("{translated}\n\n||{original}||")
    } else {
        let quoted = original.split('\n').collect::<Vec<_>>().join("*\n> *");
        format!("{translated}\n\n> *{quoted}*").replace("> **\n", "> \n")
    }
}

/// Translate one outgoing message: configured `$xx` prefixes work even when
/// channel translation is off; `!` exceptions are left alone; otherwise the
/// whole message is translated when `auto_enabled` (the channel is on).
/// Returns `None` when the message should be sent unchanged.
pub async fn translate_outgoing(
    text: &str,
    settings: &Settings,
    channel_id: &str,
    auto_enabled: bool,
) -> Result<Option<String>, String> {
    if is_exception(settings, text) {
        return Ok(None);
    }
    if let Some((target, clean)) = send_prefix(settings, text) {
        let mut directed = settings_for_channel(settings, channel_id);
        directed.target_language = target;
        if is_exception(&directed, &clean) {
            return Ok(Some(clean));
        }
        let translated = translate_outgoing_text(&clean, &directed, settings).await?;
        return Ok(Some(compose_outgoing(&translated, &clean, settings)));
    }
    if auto_enabled {
        let directed = settings_for_channel(settings, channel_id);
        let translated = translate_outgoing_text(text, &directed, settings).await?;
        return Ok(Some(compose_outgoing(&translated, text, settings)));
    }
    Ok(None)
}

/// Why the settings cannot be used to translate, or `Ok(())`. Default Google
/// settings are valid with no endpoint or key.
pub fn validate(settings: &Settings) -> Result<(), String> {
    if settings.engine == Engine::LibreTranslate {
        let endpoint = settings.endpoint.trim();
        if endpoint.is_empty() {
            return Err("Set a translation endpoint first.".to_string());
        }
        if !endpoint.starts_with("https://") {
            return Err("The translation endpoint must start with https://.".to_string());
        }
    }
    if settings.engine == Engine::OpenAICompatible {
        let endpoint = settings.endpoint.trim();
        if !endpoint.is_empty() && !endpoint.starts_with("https://") {
            return Err("The translation endpoint must start with https://.".to_string());
        }
    }
    if let Some(error) = settings.engine.missing_key_error()
        && settings.api_key.trim().is_empty()
    {
        return Err(error.to_string());
    }
    if matches!(settings.engine, Engine::Papago | Engine::Baidu)
        && settings.api_key.split_whitespace().count() < 2
    {
        return Err("Set two space-separated API credentials first (id secret).".to_string());
    }
    if !is_supported_source(&settings.source_language) {
        return Err("Set a source language first (or auto).".to_string());
    }
    if !is_supported_target(&settings.target_language) {
        return Err("Set a supported target language first.".to_string());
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

/// The keyless Google URL for `text`, matching the original's `gtx` call.
pub fn google_url(settings: &Settings, text: &str) -> String {
    let source = resolve_source(&settings.source_language);
    let target = resolve_target(&settings.target_language);
    format!(
        "{GOOGLE_ENDPOINT}?client=gtx&dt=t&dj=1&source=input&sl={}&tl={}&q={}",
        encode(&source),
        encode(&target),
        encode(text)
    )
}

/// The JSON body a LibreTranslate-compatible endpoint takes. The API key is
/// only included when set (never required for public instances).
pub fn request_body(settings: &Settings, text: &str) -> serde_json::Value {
    let mut body = serde_json::json!({
        "q": text,
        "source": resolve_source(&settings.source_language),
        "target": resolve_target(&settings.target_language),
        "format": "text",
    });
    let key = settings.api_key.trim();
    if !key.is_empty() {
        body["api_key"] = serde_json::Value::String(key.to_string());
    }
    body
}

/// Microsoft's language codes differ for Chinese, as in the original's parser.
fn microsoft_language(code: &str) -> String {
    match code {
        "zh-CN" | "zh-cn" => "zh-Hans".to_string(),
        "zh-TW" | "zh-tw" => "zh-Hant".to_string(),
        _ => code.to_string(),
    }
}

/// Microsoft's translate URL for `settings`, with the original's query.
pub fn microsoft_url(settings: &Settings) -> String {
    let source = resolve_source(&settings.source_language);
    let target = microsoft_language(&resolve_target(&settings.target_language));
    let mut url = format!(
        "{MICROSOFT_ENDPOINT}?api-version=3.0&to={}",
        encode(&target)
    );
    if source != "auto" {
        url.push_str("&from=");
        url.push_str(&encode(&microsoft_language(&source)));
    }
    url
}

/// DeepL's endpoint: paid when `deepl_paid` is on, free otherwise.
pub fn deepl_url(settings: &Settings) -> String {
    if settings.deepl_paid {
        DEEPL_PAID_ENDPOINT.to_string()
    } else {
        DEEPL_ENDPOINT.to_string()
    }
}

/// OpenAI-compatible endpoint: `settings.endpoint` when set, else OpenAI's.
pub fn openai_url(settings: &Settings) -> String {
    let endpoint = settings.endpoint.trim();
    if endpoint.is_empty() {
        OPENAI_COMPATIBLE_ENDPOINT.to_string()
    } else {
        endpoint.to_string()
    }
}

/// The URL a request goes to for the selected engine.
pub fn endpoint_url(settings: &Settings, text: &str) -> Result<String, String> {
    validate(settings)?;
    Ok(match settings.engine {
        Engine::Google => google_url(settings, text),
        Engine::Microsoft => microsoft_url(settings),
        Engine::DeepL => deepl_url(settings),
        Engine::DeepSeek => DEEPSEEK_ENDPOINT.to_string(),
        Engine::OpenAICompatible => openai_url(settings),
        Engine::ITranslate => ITRANSLATE_ENDPOINT.to_string(),
        Engine::Yandex => YANDEX_ENDPOINT.to_string(),
        Engine::Papago => PAPAGO_ENDPOINT.to_string(),
        Engine::Baidu => BAIDU_ENDPOINT.to_string(),
        Engine::LibreTranslate => settings.endpoint.trim().to_string(),
    })
}

/// Reads Google's `translate_a/single` answer: the joined
/// `sentences[].trans` on success, or a clear error.
pub fn parse_google_response(status: u16, body: &str) -> Result<String, String> {
    if status == 429 {
        return Err(
            "Google translation hourly limit reached; try again later or set a backup engine."
                .to_string(),
        );
    }
    if !(200..300).contains(&status) {
        return Err(format!("Google translation answered {status}"));
    }
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| "Google translation sent an unexpected response.".to_string())?;
    let sentences = value
        .get("sentences")
        .and_then(|sentences| sentences.as_array())
        .ok_or_else(|| "Google translation sent an unexpected response.".to_string())?;
    let translated: String = sentences
        .iter()
        .filter_map(|sentence| sentence.get("trans").and_then(|trans| trans.as_str()))
        .filter(|trans| !trans.is_empty())
        .collect::<String>()
        .replace("?client=gtx", "");
    if translated.is_empty() && !sentences.is_empty() {
        return Err("Google translation sent an unexpected response.".to_string());
    }
    Ok(translated)
}

/// The detected source language in Google's answer (`body.src`), if present.
pub fn google_detected_source(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    value
        .get("src")
        .and_then(|src| src.as_str())
        .map(str::to_owned)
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

/// Parses Microsoft's answer: `[{"translations":[{"text":"..."}]}]`.
fn parse_microsoft_response(status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("Microsoft translation answered {status}"));
    }
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| "Microsoft translation sent an unexpected response.".to_string())?;
    let translations = value
        .get(0)
        .and_then(|first| first.get("translations"))
        .and_then(|translations| translations.as_array())
        .ok_or_else(|| "Microsoft translation sent an unexpected response.".to_string())?;
    let translated: String = translations
        .iter()
        .filter_map(|translation| translation.get("text").and_then(|text| text.as_str()))
        .filter(|text| !text.is_empty())
        .collect();
    if translated.is_empty() {
        return Err("Microsoft translation sent an unexpected response.".to_string());
    }
    Ok(translated)
}

/// Parses DeepL's answer: `{"translations":[{"text":"..."}]}`.
fn parse_deepl_response(status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("DeepL translation answered {status}"));
    }
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| "DeepL translation sent an unexpected response.".to_string())?;
    let translations = value
        .get("translations")
        .and_then(|translations| translations.as_array())
        .ok_or_else(|| "DeepL translation sent an unexpected response.".to_string())?;
    let translated: String = translations
        .iter()
        .filter_map(|translation| translation.get("text").and_then(|text| text.as_str()))
        .filter(|text| !text.is_empty())
        .collect();
    if translated.is_empty() {
        return Err("DeepL translation sent an unexpected response.".to_string());
    }
    Ok(translated)
}

/// Parses a chat-completions answer (DeepSeek and OpenAI-compatible).
fn parse_chat_response(service: &str, status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("{service} translation answered {status}"));
    }
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| format!("{service} translation sent an unexpected response."))?;
    let content = value
        .get("choices")
        .and_then(|choices| choices.get(0))
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(|content| content.as_str())
        .ok_or_else(|| format!("{service} translation sent an unexpected response."))?;
    Ok(content.replace("[NEWLINE]", "\n"))
}

/// Parses iTranslate's `{"target":{"text":"..."}}` answer.
fn parse_itranslate_response(status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("iTranslate translation answered {status}"));
    }
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| "iTranslate translation sent an unexpected response.".to_string())?;
    value
        .get("target")
        .and_then(|target| target.get("text"))
        .and_then(|text| text.as_str())
        .map(str::to_owned)
        .ok_or_else(|| "iTranslate translation sent an unexpected response.".to_string())
}

/// Parses Yandex's XML answer, reading the `<text>` element.
fn parse_yandex_response(status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("Yandex translation answered {status}"));
    }
    let start = body
        .find("<text>")
        .map(|at| at + "<text>".len())
        .ok_or_else(|| "Yandex translation sent an unexpected response.".to_string())?;
    let end = body[start..]
        .find("</text>")
        .map(|at| start + at)
        .ok_or_else(|| "Yandex translation sent an unexpected response.".to_string())?;
    Ok(body[start..end]
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&"))
}

/// Parses Papago's `message.result.translatedText` answer.
fn parse_papago_response(status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("Papago translation answered {status}"));
    }
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| "Papago translation sent an unexpected response.".to_string())?;
    let message = value
        .get("message")
        .ok_or_else(|| "Papago translation sent an unexpected response.".to_string())?;
    message
        .get("body")
        .or_else(|| message.get("result"))
        .and_then(|result| result.get("translatedText"))
        .and_then(|text| text.as_str())
        .map(str::to_owned)
        .ok_or_else(|| "Papago translation sent an unexpected response.".to_string())
}

/// Parses Baidu's `trans_result[].dst` answer, reporting its error codes.
fn parse_baidu_response(status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        return Err(format!("Baidu translation answered {status}"));
    }
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| "Baidu translation sent an unexpected response.".to_string())?;
    let code = match value.get("error_code") {
        Some(serde_json::Value::String(code)) => code.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    };
    if !code.is_empty() && code != "0" {
        let detail = value
            .get("error_msg")
            .and_then(|message| message.as_str())
            .unwrap_or("unknown error");
        return Err(format!("Baidu translation failed ({code}): {detail}"));
    }
    let results = value
        .get("trans_result")
        .and_then(|results| results.as_array())
        .ok_or_else(|| "Baidu translation sent an unexpected response.".to_string())?;
    // The original only returns a translation when the response's
    // source and target codes differ (an identical pair is a no-op).
    let from = value
        .get("from")
        .and_then(|from| from.as_str())
        .unwrap_or_default();
    let to = value
        .get("to")
        .and_then(|to| to.as_str())
        .unwrap_or_default();
    if from == to {
        return Ok(String::new());
    }
    Ok(results
        .iter()
        .filter_map(|entry| entry.get("dst").and_then(|dst| dst.as_str()))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Parses an engine's answer with the appropriate parser.
pub fn parse_engine_response(engine: Engine, status: u16, body: &str) -> Result<String, String> {
    match engine {
        Engine::Google => parse_google_response(status, body),
        Engine::Microsoft => parse_microsoft_response(status, body),
        Engine::DeepL => parse_deepl_response(status, body),
        Engine::DeepSeek => parse_chat_response("DeepSeek", status, body),
        Engine::OpenAICompatible => parse_chat_response("OpenAI-compatible", status, body),
        Engine::ITranslate => parse_itranslate_response(status, body),
        Engine::Yandex => parse_yandex_response(status, body),
        Engine::Papago => parse_papago_response(status, body),
        Engine::Baidu => parse_baidu_response(status, body),
        Engine::LibreTranslate => parse_response(status, body),
    }
}

fn cache_key(settings: &Settings, text: &str) -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        settings.engine.id(),
        settings.endpoint.trim(),
        resolve_source(&settings.source_language),
        resolve_target(&settings.target_language),
        settings.api_key.trim(),
        settings.region.trim(),
        settings.deepl_paid,
        settings.openai_model.trim(),
        discord_locale(),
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

/// The request shape for an engine: GET for Google, POST for the others.
enum Request {
    Get {
        url: String,
    },
    Post {
        url: String,
        content_type: &'static str,
        body: String,
        headers: Vec<(&'static str, String)>,
    },
}

/// The shared prompt body DeepSeek and OpenAI-compatible engines send.
fn chat_completion_body(model: &str, settings: &Settings, text: &str) -> serde_json::Value {
    let source = resolve_source(&settings.source_language);
    let source_label = if source == "auto" {
        String::new()
    } else {
        let language = language_name(&source)
            .map(str::to_owned)
            .unwrap_or_else(|| source.clone());
        format!("{language} ")
    };
    let target = {
        let code = resolve_target(&settings.target_language);
        language_name(&code).map(str::to_owned).unwrap_or(code)
    };
    let flattened = text.replace('\n', " [NEWLINE] ");
    let collapsed = flattened.split_whitespace().collect::<Vec<_>>().join(" ");
    let prompt = format!(
        "\n\t\t\t\tYou are a professional localization expert. Translate the following {source_label}content to {target} following these rules:\n\t\t\t\t1. Return ONLY the translation without any explanations\n\t\t\t\t2. Use natural, fluent language\n\t\t\t\t3. Maintain consistent terminology for technical/game terms  \n\t\t\t\t4. Preserve the original tone and style\n\t\t\t\t5. Use concise sentence structures\n\t\t\t\t6. Handle numbers/units/proper nouns correctly\n\t\t\t\t7. Use community-approved expressions for game content\n\t\t\t\t8. Convert [NEWLINE] markers to actual line breaks (don't show them literally)\n\t\t\t\t\n\t\t\t\tText to translate:\n\t\t\t\t{collapsed}\n\t\t\t\t"
    );
    serde_json::json!({
        "model": model,
        "messages": [
            {"role": "system", "content": "You are a senior bilingual localization specialist"},
            {"role": "user", "content": prompt}
        ],
        "temperature": 0.2,
        "top_p": 0.8
    })
}

fn papago_credentials(settings: &Settings) -> (String, String) {
    let mut parts = settings.api_key.trim().split_whitespace();
    (
        parts.next().unwrap_or_default().to_string(),
        parts.next().unwrap_or_default().to_string(),
    )
}

fn baidu_credentials(settings: &Settings) -> (String, String) {
    let mut parts = settings.api_key.trim().split_whitespace();
    let appid = parts.next().unwrap_or_default().to_string();
    // The original's MD5 uses an optional third token when the key has one;
    // with only appid/secret the secret signs the request.
    let signing_secret = parts.next().unwrap_or_default().to_string();
    (appid, signing_secret)
}

fn baidu_language(code: &str) -> String {
    let mapped = match code {
        "ar" => "ara",
        "bg" => "bul",
        "da" => "dan",
        "es" => "spa",
        "et" => "est",
        "fi" => "fin",
        "fr" => "fra",
        "ja" => "jp",
        "ko" => "kor",
        "ro" => "rom",
        "sl" => "slo",
        "sv" => "swe",
        "vi" => "vie",
        "zh" => "wyw",
        "zh-CN" => "zh",
        "zh-TW" => "cht",
        _ => return code.to_string(),
    };
    mapped.to_string()
}

/// MD5 as Baidu's translate API signs requests (lowercase hex).
fn md5_hex(input: &str) -> String {
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let mut message = input.as_bytes().to_vec();
    let bit_len = (message.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_le_bytes());
    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;
    for chunk in message.as_chunks::<64>().0 {
        let mut words = [0u32; 16];
        for (index, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            words[index] = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let next = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(words[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = next;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    use std::fmt::Write;
    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            let _ = write!(out, "{byte:02x}");
        }
    }
    out
}

fn baidu_salt() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{}", nanos % 1_000_000_000_000_000_000)
}

fn build_request(settings: &Settings, text: &str) -> Result<Request, String> {
    let url = endpoint_url(settings, text)?;
    Ok(match settings.engine {
        Engine::Google => Request::Get { url },
        Engine::Microsoft => {
            let region = settings.region.trim();
            let region = if region.is_empty() {
                MICROSOFT_DEFAULT_REGION
            } else {
                region
            };
            Request::Post {
                url,
                content_type: "application/json",
                body: serde_json::json!([{ "Text": text }]).to_string(),
                headers: vec![
                    (
                        "Ocp-Apim-Subscription-Key",
                        settings.api_key.trim().to_string(),
                    ),
                    ("Ocp-Apim-Subscription-Region", region.to_string()),
                ],
            }
        }
        Engine::DeepL => {
            let target = resolve_target(&settings.target_language);
            let source = resolve_source(&settings.source_language);
            let mut body = serde_json::json!({
                "text": [text],
                "target_lang": target,
            });
            if source != "auto" {
                body["source_lang"] = serde_json::Value::String(source);
            }
            Request::Post {
                url,
                content_type: "application/json",
                body: body.to_string(),
                headers: vec![(
                    "Authorization",
                    format!("DeepL-Auth-Key {}", settings.api_key.trim()),
                )],
            }
        }
        Engine::DeepSeek => Request::Post {
            url,
            content_type: "application/json",
            body: chat_completion_body(DEEPSEEK_MODEL, settings, text).to_string(),
            headers: vec![(
                "Authorization",
                format!("Bearer {}", settings.api_key.trim()),
            )],
        },
        Engine::OpenAICompatible => {
            let model = settings.openai_model.trim();
            let model = if model.is_empty() {
                OPENAI_COMPATIBLE_MODEL
            } else {
                model
            };
            Request::Post {
                url,
                content_type: "application/json",
                body: chat_completion_body(model, settings, text).to_string(),
                headers: vec![(
                    "Authorization",
                    format!("Bearer {}", settings.api_key.trim()),
                )],
            }
        }
        Engine::ITranslate => {
            let source = resolve_source(&settings.source_language);
            let target = resolve_target(&settings.target_language);
            let key = settings.api_key.trim();
            Request::Post {
                url,
                content_type: "application/json",
                body: serde_json::json!({
                    "source": {"dialect": source, "text": text},
                    "target": {"dialect": target},
                })
                .to_string(),
                headers: if key.is_empty() {
                    Vec::new()
                } else {
                    vec![("API-KEY", key.to_string())]
                },
            }
        }
        Engine::Yandex => {
            let source = resolve_source(&settings.source_language);
            let target = resolve_target(&settings.target_language);
            let lang = if source == "auto" {
                target
            } else {
                format!("{source}-{target}")
            };
            Request::Post {
                url,
                content_type: "application/x-www-form-urlencoded",
                body: format!(
                    "key={}&text={}&lang={}&options=1",
                    encode(settings.api_key.trim()),
                    encode(text),
                    encode(&lang)
                ),
                headers: Vec::new(),
            }
        }
        Engine::Papago => {
            let (id, secret) = papago_credentials(settings);
            let source = resolve_source(&settings.source_language);
            let source = if source == "auto" {
                "en".to_string()
            } else {
                source
            };
            let target = resolve_target(&settings.target_language);
            Request::Post {
                url,
                content_type: "application/x-www-form-urlencoded",
                body: format!(
                    "source={}&target={}&text={}",
                    encode(&source),
                    encode(&target),
                    encode(text)
                ),
                headers: vec![("X-Naver-Client-Id", id), ("X-Naver-Client-Secret", secret)],
            }
        }
        Engine::Baidu => {
            let (appid, signing_secret) = baidu_credentials(settings);
            let source = resolve_source(&settings.source_language);
            let target = resolve_target(&settings.target_language);
            let salt = baidu_salt();
            let sign = md5_hex(&format!("{appid}{text}{salt}{signing_secret}"));
            Request::Post {
                url,
                content_type: "application/x-www-form-urlencoded",
                body: format!(
                    "from={}&to={}&q={}&appid={}&salt={}&sign={}",
                    encode(&baidu_language(&source)),
                    encode(&baidu_language(&target)),
                    encode(text),
                    encode(&appid),
                    encode(&salt),
                    encode(&sign)
                ),
                headers: Vec::new(),
            }
        }
        Engine::LibreTranslate => Request::Post {
            url,
            content_type: "application/json",
            body: serde_json::to_string(&request_body(settings, text))
                .map_err(|error| format!("could not build the translation request: {error}"))?,
            headers: Vec::new(),
        },
    })
}

async fn send_request(settings: &Settings, request: Request) -> Result<(u16, String), String> {
    #[cfg(test)]
    {
        let (url, body) = match &request {
            Request::Get { url } => (url.clone(), String::new()),
            Request::Post { url, body, .. } => (url.clone(), body.clone()),
        };
        if let Some(answer) = fake_exchange(&url, &body) {
            return answer;
        }
    }
    let client = http_client(settings)?;
    let response = match request {
        Request::Get { url } => client
            .get(&url)
            .send()
            .await
            .map_err(|error| format!("could not reach the translation service: {error}"))?,
        Request::Post {
            url,
            content_type,
            body,
            headers,
        } => {
            let mut builder = client
                .post(&url)
                .header(reqwest::header::CONTENT_TYPE, content_type);
            for (name, value) in headers {
                builder = builder.header(name, value);
            }
            builder
                .body(body)
                .send()
                .await
                .map_err(|error| format!("could not reach the translation service: {error}"))?
        }
    };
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
    Ok((status, body.to_string()))
}

async fn fetch_itranslate_key(settings: &Settings) -> Result<String, String> {
    let request = Request::Get {
        url: ITRANSLATE_KEY_SCRIPT.to_string(),
    };
    let (status, body) = send_request(settings, request).await?;
    if !(200..300).contains(&status) {
        return Err(format!("iTranslate key page answered {status}"));
    }
    let marker = "API_KEY";
    let at = body
        .find(marker)
        .ok_or_else(|| "iTranslate did not publish a key.".to_string())?;
    let after = &body[at + marker.len()..];
    let start = after
        .find('"')
        .map(|at| at + 1)
        .ok_or_else(|| "iTranslate did not publish a key.".to_string())?;
    let rest = &after[start..];
    let end = rest
        .find('"')
        .ok_or_else(|| "iTranslate did not publish a key.".to_string())?;
    Ok(rest[..end].to_string())
}

async fn detect_papago_source(settings: &Settings, text: &str) -> String {
    let (id, secret) = papago_credentials(settings);
    let request = Request::Post {
        url: PAPAGO_DETECT_ENDPOINT.to_string(),
        content_type: "application/x-www-form-urlencoded",
        body: format!("query={}", encode(text)),
        headers: vec![("X-Naver-Client-Id", id), ("X-Naver-Client-Secret", secret)],
    };
    match send_request(settings, request).await {
        Ok((status, body)) if (200..300).contains(&status) => {
            serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|value| {
                    value
                        .get("langCode")
                        .and_then(|code| code.as_str())
                        .map(str::to_owned)
                })
                .filter(|code| !code.is_empty())
                .unwrap_or_else(|| "en".to_string())
        }
        _ => "en".to_string(),
    }
}

async fn translate_engine(settings: &Settings, text: &str) -> Result<String, String> {
    let mut prepared: Option<Settings> = None;
    if settings.engine == Engine::ITranslate && settings.api_key.trim().is_empty() {
        let key = fetch_itranslate_key(settings).await?;
        let mut copy = settings.clone();
        copy.api_key = key;
        prepared = Some(copy);
    }
    if settings.engine == Engine::Papago && resolve_source(&settings.source_language) == "auto" {
        let base = prepared.as_ref().unwrap_or(settings);
        let source = detect_papago_source(base, text).await;
        let mut copy = base.clone();
        copy.source_language = source;
        prepared = Some(copy);
    }
    let settings = prepared.as_ref().unwrap_or(settings);
    let request = build_request(settings, text)?;
    let (status, body) = send_request(settings, request).await?;
    parse_engine_response(settings.engine, status, &body)
}

/// The four local encodings the original can convert to and from without an
/// engine: binary, 6-dot braille, International Morse and hex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialEncoding {
    Binary,
    Braille,
    Morse,
    Hex,
}

/// Parses one of the special encoding names (`binary`, `braille`, `morse`,
/// `hex`), case-insensitively.
pub fn parse_special(code: &str) -> Option<SpecialEncoding> {
    match code.trim().to_ascii_lowercase().as_str() {
        "binary" => Some(SpecialEncoding::Binary),
        "braille" => Some(SpecialEncoding::Braille),
        "morse" => Some(SpecialEncoding::Morse),
        "hex" => Some(SpecialEncoding::Hex),
        _ => None,
    }
}

/// The forward Braille table: character to its 6-dot cell. The original's
/// `brailleConverter` is a single bidirectional map; the reverse lookup is
/// built from these pairs, so every entry decodes back to its character.
const BRAILLE: &[(&str, &str)] = &[
    ("0", "⠴"),
    ("1", "⠂"),
    ("2", "⠆"),
    ("3", "⠒"),
    ("4", "⠲"),
    ("5", "⠢"),
    ("6", "⠖"),
    ("7", "⠶"),
    ("8", "⠦"),
    ("9", "⠔"),
    ("!", "⠮"),
    ("\"", "⠐"),
    ("#", "⠼"),
    ("$", "⠫"),
    ("%", "⠩"),
    ("&", "⠯"),
    ("'", "⠄"),
    ("(", "⠷"),
    (")", "⠾"),
    ("*", "⠡"),
    ("+", "⠬"),
    (",", "⠠"),
    ("-", "⠤"),
    (".", "⠨"),
    ("/", "⠌"),
    (":", "⠱"),
    (";", "⠰"),
    ("<", "⠣"),
    ("=", "⠿"),
    (">", "⠜"),
    ("?", "⠹"),
    ("@", "⠈"),
    ("a", "⠁"),
    ("b", "⠃"),
    ("c", "⠉"),
    ("d", "⠙"),
    ("e", "⠑"),
    ("f", "⠋"),
    ("g", "⠛"),
    ("h", "⠓"),
    ("i", "⠊"),
    ("j", "⠚"),
    ("k", "⠅"),
    ("l", "⠇"),
    ("m", "⠍"),
    ("n", "⠝"),
    ("o", "⠕"),
    ("p", "⠏"),
    ("q", "⠟"),
    ("r", "⠗"),
    ("s", "⠎"),
    ("t", "⠞"),
    ("u", "⠥"),
    ("v", "⠧"),
    ("w", "⠺"),
    ("x", "⠭"),
    ("y", "⠽"),
    ("z", "⠵"),
    ("[", "⠪"),
    ("\\", "⠳"),
    ("]", "⠻"),
    ("^", "⠘"),
    ("_", "⠸"),
];

/// The forward International Morse table: character to its code, using the
/// original's `−` (minus) for dashes and `·` (middle dot) for dots.
const MORSE: &[(&str, &str)] = &[
    ("0", "−−−−−"),
    ("1", "·−−−−"),
    ("2", "··−−−"),
    ("3", "···−−"),
    ("4", "····−"),
    ("5", "·····"),
    ("6", "−····"),
    ("7", "−−···"),
    ("8", "−−−··"),
    ("9", "−−−−·"),
    ("!", "−·−·−−"),
    ("\"", "·−··−·"),
    ("$", "···−··−"),
    ("&", "·−···"),
    ("'", "·−−−−·"),
    ("(", "−·−−·"),
    (")", "−·−−·−"),
    ("+", "·−·−·"),
    (",", "−−··−−"),
    ("-", "−····−"),
    (".", "·−·−·−"),
    ("/", "−··−·"),
    (":", "−−−···"),
    (";", "−·−·−·"),
    ("=", "−···−"),
    ("?", "··−−··"),
    ("@", "·−−·−·"),
    ("a", "·−"),
    ("b", "−···"),
    ("c", "−·−·"),
    ("d", "−··"),
    ("e", "·"),
    ("f", "··−·"),
    ("g", "−−·"),
    ("h", "····"),
    ("i", "··"),
    ("j", "·−−−"),
    ("k", "−·−"),
    ("l", "·−··"),
    ("m", "−−"),
    ("n", "−·"),
    ("o", "−−−"),
    ("p", "·−−·"),
    ("q", "−−·−"),
    ("r", "·−·"),
    ("s", "···"),
    ("t", "−"),
    ("u", "··−"),
    ("v", "···−"),
    ("w", "·−−"),
    ("x", "−··−"),
    ("y", "−·−−"),
    ("z", "−−··"),
    ("_", "··−−·−"),
];

fn braille_encode(text: &str) -> String {
    let mut out = String::new();
    for character in text.to_lowercase().chars() {
        match BRAILLE
            .iter()
            .find(|(from, _)| from.starts_with(character))
            .map(|(_, to)| *to)
        {
            Some(cell) => out.push_str(cell),
            None => out.push(character),
        }
    }
    out
}

fn braille_decode(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        match BRAILLE
            .iter()
            .find(|(_, to)| to.starts_with(character))
            .map(|(from, _)| *from)
        {
            Some(character) => out.push_str(character),
            None => out.push(character),
        }
    }
    out
}

fn morse_encode(text: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for word in text.split(' ') {
        let mut encoded = String::new();
        for character in word.to_lowercase().chars() {
            match MORSE
                .iter()
                .find(|(from, _)| from.starts_with(character))
                .map(|(_, to)| *to)
            {
                Some(code) => {
                    if !encoded.is_empty() {
                        encoded.push(' ');
                    }
                    encoded.push_str(code);
                }
                None => encoded.push(character),
            }
        }
        words.push(encoded);
    }
    words.join(" / ")
}

fn morse_decode(text: &str) -> String {
    let mut out = String::new();
    for word in text.split(['/', '\n']) {
        for character in word.trim().split(' ') {
            if character.is_empty() {
                continue;
            }
            match MORSE
                .iter()
                .find(|(_, to)| *to == character)
                .map(|(from, _)| *from)
            {
                Some(found) => out.push_str(found),
                None => out.push_str(character),
            }
        }
        out.push(' ');
    }
    out.trim().to_string()
}

fn binary_encode(text: &str) -> String {
    text.chars()
        .map(|character| format!("{:08b}", character as u32))
        .collect::<Vec<_>>()
        .join(" ")
}

fn binary_decode(text: &str) -> String {
    let mut bits = String::new();
    for character in text.chars() {
        match character {
            '\n' => bits.push_str("00001010"),
            '\r' => bits.push_str("00001101"),
            '\t' => bits.push_str("00001001"),
            other if other.is_whitespace() => {}
            other => bits.push(other),
        }
    }
    if !bits.bytes().all(|byte| byte == b'0' || byte == b'1') {
        return String::new();
    }
    let mut out = String::new();
    for chunk in bits.as_bytes().chunks(8) {
        if chunk.len() == 8 {
            out.push(char::from(
                u32::from_str_radix(std::str::from_utf8(chunk).unwrap_or("0"), 2).unwrap_or(0)
                    as u8,
            ));
        }
    }
    out
}

fn hex_encode(text: &str) -> String {
    text.chars()
        .map(|character| format!("0x{:02X}", character as u32))
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

fn hex_decode(text: &str) -> String {
    let mut out = String::new();
    for part in text.split_whitespace() {
        let digits = part
            .strip_prefix("0x")
            .or_else(|| part.strip_prefix("0X"))
            .unwrap_or(part);
        if digits.len() == 2
            && digits
                .chars()
                .all(|character| character.is_ascii_hexdigit())
        {
            out.push(char::from(u8::from_str_radix(digits, 16).unwrap_or(0)));
        }
    }
    out
}

fn encode_special(text: &str, encoding: SpecialEncoding) -> String {
    match encoding {
        SpecialEncoding::Binary => binary_encode(text),
        SpecialEncoding::Braille => braille_encode(text),
        SpecialEncoding::Morse => morse_encode(text),
        SpecialEncoding::Hex => hex_encode(text),
    }
}

fn decode_special(text: &str, encoding: SpecialEncoding) -> String {
    match encoding {
        SpecialEncoding::Binary => binary_decode(text),
        SpecialEncoding::Braille => braille_decode(text),
        SpecialEncoding::Morse => morse_decode(text),
        SpecialEncoding::Hex => hex_decode(text),
    }
}

/// Why `settings.engine` cannot handle this pair of languages, or `Ok(())`
/// when it can. `auto` and the local encodings bypass the engine lists; a
/// missing/unknown language is rejected by the caller's language validation.
fn engine_language_error(settings: &Settings) -> Option<String> {
    if parse_special(&settings.source_language).is_some()
        || parse_special(&settings.target_language).is_some()
    {
        return None;
    }
    let source = resolve_source(&settings.source_language);
    let target = resolve_target(&settings.target_language);
    let engine = settings.engine;
    let source_ok = source.eq_ignore_ascii_case("auto") || engine.supports_language(&source);
    let target_ok = engine.supports_language(&target);
    if source_ok && target_ok {
        None
    } else {
        Some(format!(
            "Engine {} doesn't support {} -> {}.",
            engine.label(),
            if source.eq_ignore_ascii_case("auto") {
                "any source".to_string()
            } else {
                source
            },
            target
        ))
    }
}

/// Runs the engine (with the optional backup) and caches the result. A primary
/// that doesn't support the language pair, returns an empty translation, or
/// errors falls back to the backup engine when it can handle the pair; otherwise
/// the primary's error (or the language error) is returned.
async fn translate_engine_text(text: &str, settings: &Settings) -> Result<String, String> {
    let primary = settings.clone();
    let mut candidates: Vec<Settings> = vec![primary.clone()];
    if let Some(backup) = settings.backup_engine
        && backup != settings.engine
    {
        let mut fallback = settings.clone();
        fallback.engine = backup;
        candidates.push(fallback);
    }
    let mut primary_error: Option<String> = None;
    let mut primary_empty = false;

    for (index, candidate) in candidates.iter().enumerate() {
        let is_primary = index == 0;
        if let Some(error) = engine_language_error(candidate) {
            if is_primary {
                primary_error = Some(error);
            }
            continue;
        }
        if let Some(hit) = cached(candidate, text) {
            return Ok(hit);
        }
        match translate_engine(candidate, text).await {
            Ok(translated) if !translated.is_empty() => {
                remember(candidate, text, &translated);
                return Ok(translated);
            }
            Ok(_) => {
                if is_primary {
                    primary_empty = true;
                }
            }
            Err(error) => {
                if is_primary {
                    primary_error = Some(error);
                }
            }
        }
    }

    if let Some(error) = primary_error {
        Err(error)
    } else if primary_empty {
        Err("translation returned an empty result.".to_string())
    } else {
        Err("translation failed.".to_string())
    }
}

/// Translates `text` with the selected engine (Google by default, keyless).
/// Only called from an explicit user action. Checks the settings and the
/// length limit first, so bad settings and too-long text fail without a
/// request. A primary that can't handle the language pair, returns an empty
/// result, or errors falls back to the optional backup engine.
///
/// A special source language is decoded before the request and a special
/// target language is encoded after it, matching the original's local
/// converters.
pub async fn translate(text: &str, settings: &Settings) -> Result<String, String> {
    prepare(settings, text)?;
    // The window translates a message body, reply quote and embed parts as
    // one payload separated by a control marker. Providers do not preserve
    // arbitrary separators, so translate each part separately and re-join;
    // the marker is also how the window maps each result back to its part.
    if parse_special(&settings.source_language).is_none()
        && parse_special(&settings.target_language).is_none()
        && text.contains(TRANSLATION_SEGMENT)
    {
        let mut translated = Vec::new();
        for part in text.split(TRANSLATION_SEGMENT) {
            if part.is_empty() {
                translated.push(String::new());
            } else {
                translated.push(translate_one(part, settings).await?);
            }
        }
        return Ok(translated.join(TRANSLATION_SEGMENT));
    }
    translate_one(text, settings).await
}

async fn translate_one(text: &str, settings: &Settings) -> Result<String, String> {
    let source_special = parse_special(&settings.source_language);
    let target_special = parse_special(&settings.target_language);
    if let Some(encoding) = target_special {
        let decoded = match source_special {
            Some(encoding) => decode_special(text, encoding),
            None => text.to_string(),
        };
        return Ok(encode_special(&decoded, encoding));
    }
    let working = match source_special {
        Some(encoding) => decode_special(text, encoding),
        None => text.to_string(),
    };
    let directed = if working == text {
        settings.clone()
    } else {
        let mut directed = settings.clone();
        directed.source_language = "auto".to_string();
        directed
    };
    translate_engine_text(&working, &directed).await
}

/// Test-only fake provider: an HTTPS endpoint answers with the closure's
/// status and body, so tests cover the request, cache and error paths
/// without a network call. The arguments are the request URL and body
/// (empty for GET).
#[cfg(test)]
type FakeProvider = Box<dyn Fn(&str, &str) -> Result<(u16, String), String>>;

#[cfg(test)]
thread_local! {
    static FAKE_PROVIDER: std::cell::RefCell<Option<FakeProvider>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn fake_exchange(url: &str, body: &str) -> Option<Result<(u16, String), String>> {
    let fake = FAKE_PROVIDER.with(|slot| slot.borrow_mut().take());
    let answer = fake.as_ref().map(|fake| fake(url, body));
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
            engine: Engine::LibreTranslate,
            target_language: "en".to_string(),
            ..Settings::default()
        }
    }

    fn google_settings() -> Settings {
        Settings::default()
    }

    fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(future)
    }

    #[test]
    fn default_settings_are_keyless_google_and_plugin_is_off() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let settings = Settings::default();
        assert_eq!(settings.engine, Engine::Google);
        assert!(settings.endpoint.is_empty());
        assert!(settings.api_key.is_empty());
        assert_eq!(settings.source_language, "auto");
        assert_eq!(settings.target_language, DISCORD_LANGUAGE);
        assert_eq!(settings.timeout_secs, DEFAULT_TIMEOUT_SECS);
        assert_eq!(settings.max_chars, DEFAULT_MAX_CHARS);
        assert_eq!(
            settings.prefixes,
            vec![
                Prefix {
                    prefix: "$fr".into(),
                    language: "fr".into()
                },
                Prefix {
                    prefix: "$de".into(),
                    language: "de".into()
                },
                Prefix {
                    prefix: "$es".into(),
                    language: "es".into()
                },
                Prefix {
                    prefix: "$jp".into(),
                    language: "ja".into()
                },
            ]
        );
        assert_eq!(settings.exceptions, vec!["!".to_string()]);
        assert!(!settings.send_original);
        assert!(settings.use_per_chat);
        assert!(!enabled());
        // Zero setup: the default Google engine validates with no key/endpoint.
        assert_eq!(validate(&settings), Ok(()));
    }

    #[test]
    fn keyless_google_endpoint_and_parser_match_the_original() {
        let settings = google_settings();
        let url = google_url(&settings, "Hello world & more");
        assert!(url.starts_with("https://translate.googleapis.com/translate_a/single?"));
        assert!(url.contains("client=gtx"));
        assert!(url.contains("dt=t"));
        assert!(url.contains("dj=1"));
        assert!(url.contains("source=input"));
        assert!(url.contains("sl=auto"));
        assert!(url.contains("tl=en"));
        assert!(url.contains("q=Hello%20world%20%26%20more"));
        assert!(!url.contains("key="));
        assert_eq!(
            endpoint_url(&settings, "Hello").unwrap(),
            google_url(&settings, "Hello")
        );

        let body = r#"{"sentences":[{"trans":"Hola ","orig":"Hello "},{"trans":null},{"trans":"mundo"}],"src":"en","extra":1}"#;
        assert_eq!(parse_google_response(200, body).unwrap(), "Hola mundo");
        assert_eq!(google_detected_source(body).as_deref(), Some("en"));
        assert_eq!(
            parse_google_response(200, r#"{"sentences":[{"trans":"?client=gtxHola"}]}"#).unwrap(),
            "Hola"
        );
        assert!(
            parse_google_response(429, "too many")
                .unwrap_err()
                .contains("hourly limit")
        );
        assert!(
            parse_google_response(500, "down")
                .unwrap_err()
                .contains("500")
        );
        assert!(
            parse_google_response(200, r#"{"other":1}"#)
                .unwrap_err()
                .contains("unexpected")
        );
        assert!(
            parse_google_response(200, "not json")
                .unwrap_err()
                .contains("unexpected")
        );
        let translated = parse_engine_response(
            Engine::Google,
            200,
            r#"{"sentences":[{"trans":"Bonjour"}]}"#,
        )
        .unwrap();
        assert_eq!(translated, "Bonjour");
    }

    #[test]
    fn target_discord_resolves_to_locale_or_english_and_language_aliases_work() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_discord_locale("fr");
        assert_eq!(resolve_target("$discord"), "fr");
        assert_eq!(resolve_target("auto"), "en");
        assert_eq!(resolve_target("jp"), "ja");
        assert_eq!(resolve_target("pt-BR"), "pt");
        assert_eq!(resolve_target("zh-cn"), "zh-CN");
        set_discord_locale("en");
        assert_eq!(resolve_target("$discord"), "en");
        assert_eq!(normalize_language("iw"), Some("iw"));
        assert_eq!(normalize_language("he"), Some("iw"));
        assert_eq!(language_name("ja"), Some("Japanese"));
        assert_eq!(language_name("nope"), None);
        assert_eq!(LANGUAGES.len(), 109);
        assert!(is_supported_source("auto"));
        assert!(is_supported_source("fr"));
        assert!(!is_supported_source("nope"));
        assert!(is_supported_target("$discord"));
        assert!(!is_supported_target("nope"));
    }

    #[test]
    fn custom_engine_requires_https_endpoint_but_key_is_optional() {
        let mut settings = valid();
        assert_eq!(validate(&settings), Ok(()));
        settings.api_key.clear();
        assert_eq!(validate(&settings), Ok(()));
        let body = request_body(&settings, "Hello");
        assert_eq!(body["q"], "Hello");
        assert_eq!(body["source"], "auto");
        assert_eq!(body["target"], "en");
        assert_eq!(body["format"], "text");
        assert!(body.get("api_key").is_none());
        settings.api_key = "user-supplied-key".into();
        assert_eq!(
            request_body(&settings, "Hello")["api_key"],
            "user-supplied-key"
        );
        settings.endpoint.clear();
        assert_eq!(
            validate(&settings).unwrap_err(),
            "Set a translation endpoint first."
        );
        settings.endpoint = "http://translate.example.org/translate".into();
        assert!(validate(&settings).unwrap_err().contains("https://"));
        // Google ignores an old saved endpoint/key entirely.
        let old = Settings {
            endpoint: "http://old.example.org".into(),
            api_key: "old-key".into(),
            ..Settings::default()
        };
        assert_eq!(validate(&old), Ok(()));
        assert!(google_url(&old, "Hello").starts_with(GOOGLE_ENDPOINT));
    }

    #[test]
    fn legacy_saved_settings_deserialize_with_new_defaults() {
        let saved = serde_json::json!({
            "endpoint": "https://translate.example.org/translate",
            "api_key": "user-supplied-key",
            "source_language": "auto",
            "target_language": "fr",
            "timeout_secs": 15,
            "max_chars": 2000,
            "channel_languages": {}
        });
        let settings: Settings = serde_json::from_value(saved).unwrap();
        assert_eq!(settings.endpoint, "https://translate.example.org/translate");
        assert_eq!(settings.api_key, "user-supplied-key");
        assert_eq!(settings.engine, Engine::Google);
        assert_eq!(settings.target_language, "fr");
        assert_eq!(settings.prefixes.len(), 4);
        assert_eq!(settings.exceptions, vec!["!".to_string()]);
        assert!(settings.guild_languages.is_empty());
    }

    #[test]
    fn missing_languages_are_clear_errors() {
        let mut settings = valid();
        settings.source_language = "nope".into();
        assert!(validate(&settings).unwrap_err().contains("source language"));
        settings = valid();
        settings.target_language = "nope".into();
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
    fn configured_send_prefixes_and_exceptions_match_the_original() {
        let settings = Settings::default();
        assert_eq!(
            send_prefix(&settings, "$fr Bonjour"),
            Some(("fr".to_string(), "Bonjour".to_string()))
        );
        assert_eq!(
            send_prefix(&settings, "  $jp こんにちは "),
            Some(("ja".to_string(), "こんにちは".to_string()))
        );
        assert_eq!(send_prefix(&settings, "$it Ciao"), None);
        assert_eq!(send_prefix(&settings, "$fr   "), None);
        assert_eq!(send_prefix(&settings, "Bonjour"), None);
        assert!(is_exception(&settings, "!not translated"));
        assert!(is_exception(&settings, "  ! also not"));
        assert!(!is_exception(&settings, "hello!"));
        assert!(!is_exception(&settings, "hi"));
        // Configurable prefixes and exceptions persist as settings.
        let mut custom = settings;
        custom.prefixes.push(Prefix {
            prefix: "$it".into(),
            language: "it".into(),
        });
        custom.exceptions.push("~".into());
        assert_eq!(
            send_prefix(&custom, "$it Ciao"),
            Some(("it".to_string(), "Ciao".to_string()))
        );
        assert!(is_exception(&custom, "~skip"));
    }

    #[test]
    fn original_message_quote_or_spoiler_is_appended() {
        let mut settings = Settings::default();
        assert_eq!(compose_outgoing("Hello", "Bonjour", &settings), "Hello");
        settings.send_original = true;
        assert_eq!(
            compose_outgoing("Hello", "Bonjour", &settings),
            "Hello\n\n> *Bonjour*"
        );
        assert_eq!(
            compose_outgoing("Hello", "a\nb", &settings),
            "Hello\n\n> *a*\n> *b*"
        );
        settings.use_spoiler_in_original = true;
        assert_eq!(
            compose_outgoing("Hello", "Bonjour", &settings),
            "Hello\n\n||Bonjour||"
        );
    }

    #[test]
    fn outgoing_prefix_works_without_channel_toggle_and_exceptions_skip() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        let settings = Settings::default();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(|url, _body| {
                assert!(url.contains("sl=auto"));
                assert!(url.contains("tl=fr"));
                assert!(url.contains("q=Bonjour"));
                Ok((200, r#"{"sentences":[{"trans":"Hello"}]}"#.to_string()))
            }));
        });
        let result = block_on(translate_outgoing("$fr Bonjour", &settings, "chan", false))
            .expect("prefix translation");
        assert_eq!(result.as_deref(), Some("Hello"));
        // `!` exception does not translate and does not call the provider.
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        let skipped =
            block_on(translate_outgoing("!Hello", &settings, "chan", true)).expect("exception");
        assert_eq!(skipped, None);
        // Without a prefix or channel toggle, ordinary outgoing text is left alone.
        let plain = block_on(translate_outgoing("Hello", &settings, "chan", false)).expect("plain");
        assert_eq!(plain, None);
        clear_cache();
    }

    #[test]
    fn automatic_translation_is_off_by_default_and_skips_code_and_urls() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(false);
        clear_cache();
        let mut settings = google_settings();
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
        let mut big = google_settings();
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
        let mut settings = google_settings();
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
        assert_eq!(other.target_language, DISCORD_LANGUAGE);
        // A prefix wins over the channel's target and strips the prefix.
        let (prefixed, text) = directed(&settings, "chan-1", "$fr Hello");
        assert_eq!(prefixed.target_language, "fr");
        assert_eq!(text, "Hello");
        // `$jp` maps to the Japanese code `ja` when translated.
        let (japanese, _) = directed(&settings, "chan-1", "$jp こんにちは");
        assert_eq!(resolve_target(&japanese.target_language), "ja");
        // The cache key includes the channel's languages, so a translation
        // is not reused for another target.
        assert_ne!(
            cache_key(&for_channel, "Hello"),
            cache_key(&settings, "Hello")
        );
    }

    #[test]
    fn guild_languages_are_used_when_a_channel_has_no_override() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(true);
        let mut settings = google_settings();
        settings.guild_languages.insert(
            "10".into(),
            ChannelLanguage {
                source: "en".into(),
                target: "fr".into(),
                auto: true,
            },
        );
        settings.channel_languages.insert(
            "12".into(),
            ChannelLanguage {
                source: "auto".into(),
                target: "de".into(),
                auto: false,
            },
        );

        // A channel with no entry inherits its server's languages, including
        // when the room id is the full `discord:guild:channel` form.
        let guild_channel = settings_for_channel(&settings, "discord:10:11");
        assert_eq!(guild_channel.source_language, "en");
        assert_eq!(guild_channel.target_language, "fr");
        assert!(outgoing_enabled(&settings, "discord:10:11"));
        // A channel override wins over the server's.
        let overridden = settings_for_channel(&settings, "discord:10:12");
        assert_eq!(overridden.target_language, "de");
        assert!(!outgoing_enabled(&settings, "discord:10:12"));
        // Another server keeps the general languages.
        let other = settings_for_channel(&settings, "discord:20:11");
        assert_eq!(other.target_language, DISCORD_LANGUAGE);
        // A legacy server entry stored in channel_languages still works.
        settings.guild_languages.clear();
        settings.channel_languages.insert(
            "10".into(),
            ChannelLanguage {
                source: "auto".into(),
                target: "es".into(),
                auto: true,
            },
        );
        assert_eq!(
            settings_for_channel(&settings, "discord:10:11").target_language,
            "es"
        );
        // Incoming Auto resolves from the server override too.
        assert_eq!(
            auto_target(&settings, "discord:10:11").as_deref(),
            Some("es")
        );
        set_enabled(false);
    }

    #[test]
    fn translate_fails_before_any_request_on_bad_settings_or_long_text() {
        let mut settings = valid();
        settings.endpoint.clear();
        let error = block_on(translate("Hello", &settings)).unwrap_err();
        assert_eq!(error, "Set a translation endpoint first.");
        let mut settings = google_settings();
        settings.source_language = "nope".into();
        let error = block_on(translate("Hello", &settings)).unwrap_err();
        assert!(error.contains("source language"));
        let mut settings = google_settings();
        settings.max_chars = 3;
        let error = block_on(translate("Hello", &settings)).unwrap_err();
        assert!(error.contains("too long to translate"));
    }

    #[test]
    fn keyless_google_translate_uses_the_fake_provider_and_cache() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let seen = calls.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |url, body| {
                assert!(url.starts_with(GOOGLE_ENDPOINT));
                assert!(url.contains("sl=auto"));
                assert!(url.contains("tl=fr"));
                assert!(url.contains("q=Hello%20world"));
                assert!(body.is_empty(), "Google is a GET");
                seen.set(seen.get() + 1);
                Ok((
                    200,
                    r#"{"sentences":[{"trans":"Bonjour le monde"}],"src":"en"}"#.to_string(),
                ))
            }));
        });
        let settings = Settings {
            target_language: "fr".into(),
            ..Settings::default()
        };
        let translated = block_on(translate("Hello world", &settings)).unwrap();
        assert_eq!(translated, "Bonjour le monde");
        assert_eq!(calls.get(), 1);
        // Second call is cached (no provider call; fake was consumed anyway).
        let again = block_on(translate("Hello world", &settings)).unwrap();
        assert_eq!(again, "Bonjour le monde");
        assert_eq!(calls.get(), 1);
        clear_cache();
    }

    #[test]
    fn backup_engine_is_tried_when_primary_fails() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let seen = calls.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |url, _body| {
                seen.set(seen.get() + 1);
                if url.starts_with(GOOGLE_ENDPOINT) {
                    Ok((429, "limit".to_string()))
                } else {
                    assert!(url.starts_with(MICROSOFT_ENDPOINT));
                    Ok((200, r#"[{"translations":[{"text":"Hallo"}]}]"#.to_string()))
                }
            }));
        });
        let settings = Settings {
            target_language: "de".into(),
            api_key: "user-key".into(),
            backup_engine: Some(Engine::Microsoft),
            ..Settings::default()
        };
        let translated = block_on(translate("Hello", &settings)).unwrap();
        assert_eq!(translated, "Hallo");
        assert_eq!(calls.get(), 2);
        clear_cache();
    }

    #[test]
    fn automatic_translation_uses_a_fake_provider_caches_and_shows_errors() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(true);
        clear_cache();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let seen = calls.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |url, _body| {
                assert!(url.starts_with(GOOGLE_ENDPOINT));
                assert!(url.contains("tl=fr"));
                assert!(url.contains("q=Hello%20world"));
                seen.set(seen.get() + 1);
                Ok((
                    200,
                    r#"{"sentences":[{"trans":"Bonjour le monde"}]}"#.to_string(),
                ))
            }));
        });
        let mut settings = google_settings();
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
            *slot.borrow_mut() = Some(Box::new(|_, _| Ok((500, "down".to_string()))));
        });
        let error =
            block_on(auto_translate("Hello world", &settings, "chan")).expect_err("provider error");
        assert!(error.contains("500"));
        assert_eq!(cache_len(), 0);
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        set_enabled(false);
        clear_cache();
    }

    #[test]
    fn special_encodings_convert_both_ways_without_a_provider() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        // Binary round trip, including a multi-byte-free ASCII sentence.
        let binary = "01001000 01100101 01101100 01101100 01101111";
        assert_eq!(decode_special(binary, SpecialEncoding::Binary), "Hello");
        assert_eq!(encode_special("Hello", SpecialEncoding::Binary), binary);
        // Hex.
        assert_eq!(
            decode_special("0x48 0x65 0x6C 0x6C 0x6F", SpecialEncoding::Hex),
            "Hello"
        );
        assert_eq!(encode_special("Hi", SpecialEncoding::Hex), "0x48 0x69");
        // Morse: words are separated by " / " and letters by a space.
        let expected_morse = "···· ·· / − ···· · ·−· ·";
        assert_eq!(
            encode_special("hi there", SpecialEncoding::Morse),
            expected_morse
        );
        assert_eq!(
            decode_special(expected_morse, SpecialEncoding::Morse),
            "hi there"
        );
        // Braille round trip (lowercase, as the original lowercases first).
        let braille = encode_special("abc", SpecialEncoding::Braille);
        assert_eq!(braille, "⠁⠃⠉");
        assert_eq!(decode_special(&braille, SpecialEncoding::Braille), "abc");
        // Unknown characters pass through rather than vanishing.
        assert_eq!(encode_special("a!", SpecialEncoding::Braille), "⠁⠮");
        clear_cache();
    }

    #[test]
    fn special_target_encodes_without_calling_a_provider() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(|_, _| {
                panic!("a special target must not call the translation engine");
            }));
        });
        let settings = Settings {
            target_language: "hex".into(),
            ..Settings::default()
        };
        assert_eq!(block_on(translate("Hi", &settings)).unwrap(), "0x48 0x69");
        // A special source is decoded before the engine sees it.
        let settings = Settings {
            source_language: "binary".into(),
            target_language: "en".into(),
            ..Settings::default()
        };
        let encoded = encode_special("Hello", SpecialEncoding::Binary);
        let seen = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let counted = seen.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |url, _body| {
                assert!(url.contains("q=Hello"));
                counted.set(counted.get() + 1);
                Ok((
                    200,
                    r#"{"sentences":[{"trans":"Hola"}],"src":"en"}"#.to_string(),
                ))
            }));
        });
        let out = block_on(translate(&encoded, &settings)).unwrap();
        assert_eq!(out, "Hola");
        assert_eq!(seen.get(), 1);
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        clear_cache();
    }

    #[test]
    fn special_languages_are_accepted_and_resolved() {
        for code in ["binary", "braille", "morse", "hex", "BINARY"] {
            assert!(is_supported_source(code), "{code} should be a source");
            assert!(is_supported_target(code), "{code} should be a target");
            assert_eq!(resolve_target(code), code.to_ascii_lowercase());
            assert_eq!(resolve_source(code), code.to_ascii_lowercase());
        }
        assert!(!is_supported_target("nope"));
    }

    #[test]
    fn all_ten_engine_presets_ids_labels_and_requirements() {
        assert_eq!(Engine::ALL.len(), 10);
        let mut ids = Vec::new();
        let mut labels = Vec::new();
        for engine in Engine::ALL {
            assert_eq!(Engine::from_id(engine.id()), Some(engine));
            assert_eq!(serde_json::to_value(engine).unwrap(), engine.id());
            assert!(!engine.id().is_empty());
            assert!(!engine.label().is_empty());
            ids.push(engine.id());
            labels.push(engine.label());
        }
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 10, "every engine has a distinct id");
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 10, "every engine has a distinct label");
        for (engine, needs_endpoint, needs_key) in [
            (Engine::Google, false, false),
            (Engine::Microsoft, false, true),
            (Engine::DeepL, false, true),
            (Engine::DeepSeek, false, true),
            (Engine::OpenAICompatible, true, true),
            (Engine::ITranslate, false, false),
            (Engine::Yandex, false, true),
            (Engine::Papago, false, true),
            (Engine::Baidu, false, true),
            (Engine::LibreTranslate, true, false),
        ] {
            assert_eq!(engine.needs_endpoint(), needs_endpoint, "{engine:?}");
            assert_eq!(engine.needs_key(), needs_key, "{engine:?}");
        }
        // Only LibreTranslate requires an endpoint; OpenAI-compatible offers
        // the field as an optional override that validation accepts empty.
        assert!(Engine::LibreTranslate.requires_endpoint());
        assert!(!Engine::OpenAICompatible.requires_endpoint());
        assert!(
            Engine::OpenAICompatible
                .endpoint_label()
                .contains("optional")
        );
        assert!(Engine::LibreTranslate.endpoint_label().contains("required"));
        assert_eq!(Engine::DeepSeek.key_label(), "API key (required)");
        assert_eq!(Engine::OpenAICompatible.key_label(), "API key (required)");
        assert_eq!(Engine::Google.key_label(), "API key (not needed)");
        assert_eq!(
            Engine::Papago.key_label(),
            "API credentials (required: id secret)"
        );
        assert_eq!(
            Engine::Baidu.key_label(),
            "API credentials (required: appid secret)"
        );
        assert!(
            Engine::DeepSeek
                .key_note()
                .contains("requires your own API key")
        );
        assert!(
            Engine::OpenAICompatible
                .key_note()
                .contains("requires your own API key")
        );
        assert_eq!(Engine::Google.key_note(), "Google needs no key.");
        assert_eq!(Engine::OpenAICompatible.label(), "OAI Compatible");
        assert_eq!(Engine::DeepSeek.label(), "DeepSeek");
        assert_eq!(
            Engine::Microsoft.missing_key_error(),
            Some("Set a Microsoft API key first.")
        );
        assert_eq!(
            Engine::DeepL.missing_key_error(),
            Some("Set a DeepL API key first.")
        );
        assert_eq!(
            Engine::Yandex.missing_key_error(),
            Some("Set a Yandex API key first.")
        );
        assert_eq!(
            Engine::Papago.missing_key_error(),
            Some("Set Papago API credentials first (id secret).")
        );
        assert_eq!(
            Engine::Baidu.missing_key_error(),
            Some("Set Baidu API credentials first (appid secret).")
        );
        assert_eq!(
            Engine::DeepSeek.missing_key_error(),
            Some("Set a DeepSeek API key first.")
        );
        assert_eq!(
            Engine::OpenAICompatible.missing_key_error(),
            Some("Set an OpenAI-compatible API key first.")
        );
        assert_eq!(Engine::from_id("google"), Some(Engine::Google));
        assert_eq!(Engine::from_id("custom"), Some(Engine::LibreTranslate));
        assert_eq!(Engine::from_id("nope"), None);
    }

    #[test]
    fn all_ten_engine_url_builders_match_the_original_presets() {
        let keyed = Settings {
            source_language: "en".into(),
            target_language: "de".into(),
            api_key: "app-id app-secret".into(),
            ..Settings::default()
        };
        let google = Settings {
            target_language: "de".into(),
            ..Settings::default()
        };
        let url = endpoint_url(&google, "Hello").unwrap();
        assert_eq!(url, google_url(&google, "Hello"));
        assert!(url.starts_with(GOOGLE_ENDPOINT));
        assert!(url.contains("client=gtx"));
        assert!(url.contains("tl=de"));
        assert!(!url.contains("key="));

        let mut microsoft = keyed.clone();
        microsoft.engine = Engine::Microsoft;
        assert_eq!(
            endpoint_url(&microsoft, "Hello").unwrap(),
            format!("{MICROSOFT_ENDPOINT}?api-version=3.0&to=de&from=en")
        );
        microsoft.target_language = "zh-CN".into();
        assert!(
            endpoint_url(&microsoft, "Hello")
                .unwrap()
                .ends_with("to=zh-Hans&from=en")
        );
        microsoft.source_language = "auto".into();
        microsoft.target_language = "de".into();
        assert_eq!(
            endpoint_url(&microsoft, "Hello").unwrap(),
            format!("{MICROSOFT_ENDPOINT}?api-version=3.0&to=de")
        );
        assert_eq!(microsoft_url(&microsoft), microsoft_url(&microsoft));

        let mut deepl = keyed.clone();
        deepl.engine = Engine::DeepL;
        assert_eq!(endpoint_url(&deepl, "Hello").unwrap(), DEEPL_ENDPOINT);
        assert_eq!(deepl_url(&deepl), DEEPL_ENDPOINT);
        deepl.deepl_paid = true;
        assert_eq!(endpoint_url(&deepl, "Hello").unwrap(), DEEPL_PAID_ENDPOINT);
        assert_eq!(deepl_url(&deepl), DEEPL_PAID_ENDPOINT);

        let mut deepseek = keyed.clone();
        deepseek.engine = Engine::DeepSeek;
        assert_eq!(endpoint_url(&deepseek, "Hello").unwrap(), DEEPSEEK_ENDPOINT);

        let mut openai = keyed.clone();
        openai.engine = Engine::OpenAICompatible;
        assert_eq!(
            endpoint_url(&openai, "Hello").unwrap(),
            OPENAI_COMPATIBLE_ENDPOINT
        );
        openai.endpoint = "https://llm.example.org/v1/chat/completions".into();
        assert_eq!(
            endpoint_url(&openai, "Hello").unwrap(),
            "https://llm.example.org/v1/chat/completions"
        );
        assert_eq!(
            openai_url(&openai),
            "https://llm.example.org/v1/chat/completions"
        );

        for (engine, endpoint) in [
            (Engine::ITranslate, ITRANSLATE_ENDPOINT),
            (Engine::Yandex, YANDEX_ENDPOINT),
            (Engine::Papago, PAPAGO_ENDPOINT),
            (Engine::Baidu, BAIDU_ENDPOINT),
        ] {
            let mut settings = keyed.clone();
            settings.engine = engine;
            assert_eq!(endpoint_url(&settings, "Hello").unwrap(), endpoint);
        }

        let mut libre = keyed.clone();
        libre.engine = Engine::LibreTranslate;
        libre.endpoint = "https://translate.example.org/translate".into();
        assert_eq!(
            endpoint_url(&libre, "Hello").unwrap(),
            "https://translate.example.org/translate"
        );
        libre.endpoint.clear();
        assert!(endpoint_url(&libre, "Hello").is_err());
        libre.endpoint = "http://translate.example.org/translate".into();
        assert!(endpoint_url(&libre, "Hello").is_err());

        openai.endpoint = "http://llm.example.org/v1/chat/completions".into();
        assert!(endpoint_url(&openai, "Hello").is_err());
        openai.endpoint = String::new();
        openai.api_key.clear();
        assert_eq!(
            endpoint_url(&openai, "Hello").unwrap_err(),
            "Set an OpenAI-compatible API key first."
        );
        deepseek.api_key.clear();
        assert_eq!(
            validate(&deepseek).unwrap_err(),
            "Set a DeepSeek API key first."
        );
        for engine in [
            Engine::Microsoft,
            Engine::DeepL,
            Engine::Yandex,
            Engine::Papago,
            Engine::Baidu,
        ] {
            let mut settings = keyed.clone();
            settings.engine = engine;
            settings.api_key.clear();
            let error = validate(&settings).unwrap_err();
            assert_eq!(
                Some(error.as_str()),
                engine.missing_key_error(),
                "{engine:?}"
            );
            assert!(endpoint_url(&settings, "Hello").is_err(), "{engine:?}");
        }
        for engine in [Engine::Google, Engine::ITranslate] {
            let mut settings = keyed.clone();
            settings.engine = engine;
            settings.api_key.clear();
            assert!(validate(&settings).is_ok(), "{engine:?} needs no key");
            assert!(endpoint_url(&settings, "Hello").is_ok(), "{engine:?}");
        }
        // Papago and Baidu need two space-separated credentials.
        for engine in [Engine::Papago, Engine::Baidu] {
            let mut settings = keyed.clone();
            settings.engine = engine;
            settings.api_key = "only-id".into();
            assert_eq!(
                validate(&settings).unwrap_err(),
                "Set two space-separated API credentials first (id secret)."
            );
            settings.api_key = "id secret".into();
            assert!(validate(&settings).is_ok(), "{engine:?}");
        }
    }

    #[test]
    fn discord_locale_resolves_discord_target_and_drives_default_requests() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous = discord_locale();
        clear_cache();
        set_discord_locale("en-US");
        assert_eq!(resolve_target("$discord"), "en");
        set_discord_locale("fr");
        assert_eq!(resolve_target("$discord"), "fr");
        let settings = Settings::default();
        assert_eq!(settings.target_language, DISCORD_LANGUAGE);
        let french_url = google_url(&settings, "Hello");
        assert!(french_url.contains("tl=fr"), "{french_url}");
        assert!(endpoint_url(&settings, "Hello").unwrap().contains("tl=fr"));
        set_discord_locale("de");
        assert_eq!(resolve_target("$discord"), "de");
        assert!(google_url(&settings, "Hello").contains("tl=de"));
        // The locale is part of the cache key, so a locale change does not
        // hand back a translation into the previous language.
        set_discord_locale("fr");
        let french_key = cache_key(&settings, "Hello");
        set_discord_locale("de");
        assert_ne!(french_key, cache_key(&settings, "Hello"));

        set_discord_locale("ja");
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(|url, body| {
                assert!(url.starts_with(GOOGLE_ENDPOINT));
                assert!(url.contains("tl=ja"), "{url}");
                assert!(body.is_empty());
                Ok((200, r#"{"sentences":[{"trans":"こんにちは"}]}"#.to_string()))
            }));
        });
        let translated = block_on(translate("Hello", &settings)).unwrap();
        assert_eq!(translated, "こんにちは");
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        clear_cache();
        set_discord_locale(&previous);
    }

    #[test]
    fn backup_engine_uses_its_own_parser_and_keeps_the_primary_error() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let seen = calls.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |url, body| {
                seen.set(seen.get() + 1);
                if url.starts_with(GOOGLE_ENDPOINT) {
                    Ok((500, "down".to_string()))
                } else {
                    assert_eq!(url, DEEPL_ENDPOINT);
                    let request: serde_json::Value = serde_json::from_str(body).unwrap();
                    assert_eq!(request["text"], serde_json::json!(["Hello"]));
                    assert_eq!(request["target_lang"], "de");
                    Ok((200, r#"{"translations":[{"text":"Hallo"}]}"#.to_string()))
                }
            }));
        });
        let settings = Settings {
            target_language: "de".into(),
            api_key: "user-key".into(),
            backup_engine: Some(Engine::DeepL),
            ..Settings::default()
        };
        assert_eq!(block_on(translate("Hello", &settings)).unwrap(), "Hallo");
        assert_eq!(calls.get(), 2);
        clear_cache();

        // Both fail: the primary engine's own error is what the user sees.
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(|url, _body| {
                if url.starts_with(GOOGLE_ENDPOINT) {
                    Ok((500, "down".to_string()))
                } else {
                    Ok((503, "backup down".to_string()))
                }
            }));
        });
        let error = block_on(translate("Hello", &settings)).unwrap_err();
        assert!(error.contains("Google translation answered 500"), "{error}");
        clear_cache();

        // A backup equal to the primary is not retried.
        let same = Settings {
            engine: Engine::Google,
            backup_engine: Some(Engine::Google),
            target_language: "de".into(),
            ..Settings::default()
        };
        let attempts = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let counted = attempts.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |_url, _body| {
                counted.set(counted.get() + 1);
                Ok((500, "down".to_string()))
            }));
        });
        assert!(block_on(translate("Hello", &same)).is_err());
        assert_eq!(attempts.get(), 1);
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        clear_cache();
    }

    #[test]
    fn engine_language_membership_and_fallback_match_the_original() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        assert!(Engine::DeepL.supports_language("de"));
        assert!(!Engine::DeepL.supports_language("af"));
        assert!(Engine::Google.supports_language("iw"));
        assert!(!Engine::Papago.supports_language("de"));
        assert!(Engine::Papago.supports_language("auto"));
        assert!(Engine::DeepL.supports_language("hex"));
        assert!(Engine::Microsoft.supports_language("fil"));
        assert!(Engine::Google.supports_language("he"));
        assert!(Engine::Yandex.supports_language("jw"));

        // DeepL cannot translate into Afrikaans, so Microsoft (the backup) is
        // used without calling the unsupported primary, matching the
        // original's validTranslator check.
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let seen = calls.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |url, _body| {
                seen.set(seen.get() + 1);
                assert!(
                    url.starts_with(MICROSOFT_ENDPOINT),
                    "unsupported primary was called: {url}"
                );
                Ok((200, r#"[{"translations":[{"text":"Hallo"}]}]"#.to_string()))
            }));
        });
        let settings = Settings {
            engine: Engine::DeepL,
            backup_engine: Some(Engine::Microsoft),
            source_language: "en".into(),
            target_language: "af".into(),
            api_key: "user-key".into(),
            ..Settings::default()
        };
        assert_eq!(block_on(translate("Hello", &settings)).unwrap(), "Hallo");
        assert_eq!(calls.get(), 1);

        // With no backup that can handle the pair, the language error wins.
        let unavailable = Settings {
            engine: Engine::DeepL,
            backup_engine: Some(Engine::Papago),
            source_language: "en".into(),
            target_language: "af".into(),
            api_key: "user-key".into(),
            ..Settings::default()
        };
        let error = block_on(translate("Hello", &unavailable)).unwrap_err();
        assert!(error.contains("DeepL doesn't support"), "{error}");
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        clear_cache();
    }

    #[test]
    fn empty_primary_translation_falls_back_to_the_backup() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(|url, _body| {
                if url.starts_with(GOOGLE_ENDPOINT) {
                    Ok((200, r#"{"sentences":[]}"#.to_string()))
                } else {
                    assert_eq!(url, DEEPL_ENDPOINT);
                    Ok((200, r#"{"translations":[{"text":"Hallo"}]}"#.to_string()))
                }
            }));
        });
        let settings = Settings {
            engine: Engine::Google,
            backup_engine: Some(Engine::DeepL),
            target_language: "de".into(),
            api_key: "user-key".into(),
            ..Settings::default()
        };
        assert_eq!(block_on(translate("Hello", &settings)).unwrap(), "Hallo");
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        clear_cache();
    }

    #[test]
    fn outgoing_exception_words_are_masked_and_restored() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        set_enabled(true);
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(|url, _body| {
                assert!(url.starts_with(GOOGLE_ENDPOINT));
                Ok((
                    200,
                    r#"{"sentences":[{"trans":"hallo {{0}}"}]}"#.to_string(),
                ))
            }));
        });
        let settings = Settings {
            target_language: "de".into(),
            ..Settings::default()
        };
        let translated =
            block_on(translate_outgoing("hello !world", &settings, "chan", true)).unwrap();
        assert_eq!(translated.as_deref(), Some("hallo !world"));
        // A message that is only an exception is not sent at all.
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        assert_eq!(
            block_on(translate_outgoing("!world", &settings, "chan", true)).unwrap(),
            None
        );
        set_enabled(false);
        clear_cache();
    }

    #[test]
    fn multi_part_payload_translates_each_segment() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let seen = calls.clone();
        FAKE_PROVIDER.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |url, _body| {
                seen.set(seen.get() + 1);
                if url.contains("q=Hello") {
                    Ok((200, r#"{"sentences":[{"trans":"Bonjour"}]}"#.to_string()))
                } else if url.contains("q=world") {
                    Ok((200, r#"{"sentences":[{"trans":"monde"}]}"#.to_string()))
                } else {
                    panic!("unexpected request: {url}")
                }
            }));
        });
        let settings = Settings {
            source_language: "en".into(),
            target_language: "fr".into(),
            ..Settings::default()
        };
        let payload = format!("Hello{TRANSLATION_SEGMENT}world");
        assert_eq!(
            block_on(translate(&payload, &settings)).unwrap(),
            format!("Bonjour{TRANSLATION_SEGMENT}monde")
        );
        assert_eq!(calls.get(), 2);
        FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        clear_cache();
    }

    #[test]
    fn every_engine_translates_through_its_own_request_and_parser() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        for (engine, expected_endpoint, expected_text) in [
            (Engine::Google, GOOGLE_ENDPOINT, "Hallo"),
            (Engine::Microsoft, MICROSOFT_ENDPOINT, "Hallo"),
            (Engine::DeepL, DEEPL_ENDPOINT, "Hallo"),
            (Engine::DeepSeek, DEEPSEEK_ENDPOINT, "Hallo\nWelt"),
            (
                Engine::OpenAICompatible,
                OPENAI_COMPATIBLE_ENDPOINT,
                "Hallo\nWelt",
            ),
            (Engine::ITranslate, ITRANSLATE_ENDPOINT, "Hallo"),
            (Engine::Yandex, YANDEX_ENDPOINT, "Hallo"),
            (Engine::Papago, PAPAGO_ENDPOINT, "Hallo"),
            (Engine::Baidu, BAIDU_ENDPOINT, "Hallo"),
            (
                Engine::LibreTranslate,
                "https://translate.example.org/translate",
                "Hallo",
            ),
        ] {
            clear_cache();
            let target = if matches!(engine, Engine::Papago | Engine::Baidu) {
                "fr"
            } else {
                "de"
            };
            let mut settings = Settings {
                engine,
                source_language: "en".into(),
                target_language: target.into(),
                api_key: match engine {
                    Engine::Baidu => "app-id app-secret".into(),
                    Engine::Papago => "client-id client-secret".into(),
                    Engine::ITranslate => "it-key".into(),
                    _ => "user-key".into(),
                },
                ..Settings::default()
            };
            if engine == Engine::LibreTranslate {
                settings.endpoint = expected_endpoint.to_string();
            }
            if engine == Engine::OpenAICompatible {
                settings.openai_model = "custom-model".into();
            }
            FAKE_PROVIDER.with(|slot| {
                *slot.borrow_mut() = Some(Box::new(move |url, body| {
                    assert!(url.starts_with(expected_endpoint), "{engine:?} used {url}");
                    match engine {
                        Engine::Google => {
                            assert!(body.is_empty());
                            assert!(url.contains("sl=en"));
                            assert!(url.contains("tl=de"));
                            Ok((200, r#"{"sentences":[{"trans":"Hallo"}]}"#.to_string()))
                        }
                        Engine::Microsoft => {
                            let request: serde_json::Value = serde_json::from_str(body).unwrap();
                            assert_eq!(request[0]["Text"], "Hello");
                            assert!(url.contains("&from=en"));
                            Ok((200, r#"[{"translations":[{"text":"Hallo"}]}]"#.to_string()))
                        }
                        Engine::DeepL => {
                            let request: serde_json::Value = serde_json::from_str(body).unwrap();
                            assert_eq!(request["text"], serde_json::json!(["Hello"]));
                            assert_eq!(request["target_lang"], "de");
                            assert_eq!(request["source_lang"], "en");
                            Ok((200, r#"{"translations":[{"text":"Hallo"}]}"#.to_string()))
                        }
                        Engine::DeepSeek => {
                            let request: serde_json::Value = serde_json::from_str(body).unwrap();
                            assert_eq!(request["model"], DEEPSEEK_MODEL);
                            assert_eq!(request["messages"][1]["role"], "user");
                            let prompt = request["messages"][1]["content"].as_str().unwrap();
                            assert!(prompt.contains("Hello"));
                            assert!(prompt.contains("German"));
                            Ok((
                                200,
                                r#"{"choices":[{"message":{"content":"Hallo[NEWLINE]Welt"}}]}"#
                                    .to_string(),
                            ))
                        }
                        Engine::OpenAICompatible => {
                            let request: serde_json::Value = serde_json::from_str(body).unwrap();
                            assert_eq!(request["model"], "custom-model");
                            Ok((
                                200,
                                r#"{"choices":[{"message":{"content":"Hallo[NEWLINE]Welt"}}]}"#
                                    .to_string(),
                            ))
                        }
                        Engine::ITranslate => {
                            let request: serde_json::Value = serde_json::from_str(body).unwrap();
                            assert_eq!(request["source"]["dialect"], "en");
                            assert_eq!(request["source"]["text"], "Hello");
                            assert_eq!(request["target"]["dialect"], "de");
                            Ok((200, r#"{"target":{"text":"Hallo"}}"#.to_string()))
                        }
                        Engine::Yandex => {
                            assert!(body.contains("key=user-key"));
                            assert!(body.contains("text=Hello"));
                            assert!(body.contains("lang=en-de"));
                            assert!(body.contains("options=1"));
                            Ok((
                                200,
                                r#"<Translation><text>Hallo</text></Translation>"#.to_string(),
                            ))
                        }
                        Engine::Papago => {
                            assert!(body.contains("source=en"));
                            assert!(body.contains(&format!("target={target}")));
                            assert!(body.contains("text=Hello"));
                            Ok((
                                200,
                                r#"{"message":{"result":{"translatedText":"Hallo"}}}"#.to_string(),
                            ))
                        }
                        Engine::Baidu => {
                            assert!(body.contains("from=en"));
                            assert!(body.contains(&format!("to={target}")));
                            assert!(body.contains("q=Hello"));
                            assert!(body.contains("appid=app-id"));
                            assert!(body.contains("sign="));
                            Ok((
                                200,
                                r#"{"from":"en","to":"de","trans_result":[{"dst":"Hallo"}]}"#
                                    .to_string(),
                            ))
                        }
                        Engine::LibreTranslate => {
                            let request: serde_json::Value = serde_json::from_str(body).unwrap();
                            assert_eq!(request["q"], "Hello");
                            assert_eq!(request["source"], "en");
                            assert_eq!(request["target"], "de");
                            Ok((200, r#"{"translatedText":"Hallo"}"#.to_string()))
                        }
                    }
                }));
            });
            let translated = block_on(translate("Hello", &settings))
                .unwrap_or_else(|error| panic!("{engine:?} failed: {error}"));
            assert_eq!(translated, expected_text, "{engine:?}");
            FAKE_PROVIDER.with(|slot| *slot.borrow_mut() = None);
        }
        clear_cache();
    }

    #[test]
    fn engine_parsers_and_md5_handle_service_shapes_and_errors() {
        assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5_hex(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(
            parse_engine_response(
                Engine::DeepSeek,
                200,
                r#"{"choices":[{"message":{"content":"Hi [NEWLINE] there"}}]}"#
            )
            .unwrap(),
            "Hi \n there"
        );
        assert_eq!(
            parse_engine_response(Engine::ITranslate, 200, r#"{"target":{"text":"Hola"}}"#)
                .unwrap(),
            "Hola"
        );
        assert_eq!(
            parse_engine_response(
                Engine::Yandex,
                200,
                r#"<Translation><text>Hola &amp; adios</text></Translation>"#
            )
            .unwrap(),
            "Hola & adios"
        );
        assert_eq!(
            parse_engine_response(
                Engine::Papago,
                200,
                r#"{"message":{"result":{"translatedText":"Hola"}}}"#
            )
            .unwrap(),
            "Hola"
        );
        assert_eq!(
            parse_engine_response(
                Engine::Baidu,
                200,
                r#"{"from":"en","to":"de","trans_result":[{"dst":"Hola"},{"dst":"mundo"}]}"#
            )
            .unwrap(),
            "Hola\nmundo"
        );
        assert_eq!(
            parse_engine_response(
                Engine::Papago,
                200,
                r#"{"message":{"body":{"translatedText":"Body"},"result":{"translatedText":"Result"}}}"#
            )
            .unwrap(),
            "Body"
        );
        assert_eq!(
            parse_engine_response(
                Engine::DeepL,
                200,
                r#"{"translations":[{"text":"A"},{"text":"B"}]}"#
            )
            .unwrap(),
            "AB"
        );
        assert_eq!(
            parse_engine_response(
                Engine::Microsoft,
                200,
                r#"[{"translations":[{"text":"A"},{"text":"B"}]}]"#
            )
            .unwrap(),
            "AB"
        );
        assert!(
            parse_engine_response(
                Engine::Baidu,
                200,
                r#"{"error_code":"54004","error_msg":"balance"}"#
            )
            .unwrap_err()
            .contains("54004")
        );
        assert!(
            parse_engine_response(Engine::Yandex, 200, "not xml")
                .unwrap_err()
                .contains("unexpected")
        );
        assert!(
            parse_engine_response(Engine::DeepSeek, 401, "{}")
                .unwrap_err()
                .contains("401")
        );
    }

    #[test]
    fn translator_source_does_not_embed_provider_credentials() {
        let source = include_str!("translator.rs");
        let banned = [
            ["MICROSOFT", "_PUBLIC_KEY"].concat(),
            ["DEEPL", "_PUBLIC_KEY"].concat(),
            ["YANDEX", "_PUBLIC_KEY"].concat(),
            ["PAPAGO", "_PUBLIC_CREDENTIALS"].concat(),
            ["BAIDU", "_PUBLIC_CREDENTIALS"].concat(),
            ["trnsl", ".1.1."].concat(),
            [":", "fx"].concat(),
            ["sk", "-"].concat(),
            ["gh", "p_"].concat(),
            ["github", "_pat_"].concat(),
        ];
        for needle in banned {
            assert!(
                !source.contains(&needle),
                "translator.rs embeds credentials ({needle}); keep provider credentials in user settings"
            );
        }
    }
}
