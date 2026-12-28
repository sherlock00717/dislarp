//! Independent, offline parity tests for the rebuilt plugin modules.
//!
//! The suite drives the modules' real public APIs with inputs copied from
//! `.hermes/cache/scratch/plugins/fixtures` (Google, Tenor, Giphy and the
//! ClearURLs case table) and the upstream semantics captured in
//! `spec/`. It never performs network I/O: provider responses are fed to the
//! parsers as JSON, and ClearURLs uses the bundled rules snapshot.

use crate::better_animations;
use crate::chat_names::Settings as ChatNamesSettings;
use crate::extra_images;
use crate::gif_provider;
use crate::links;
use crate::read_all_notifications;
use crate::staff_tag;
use crate::translator;

const CLEAR_URLS_CASES: &[(&str, &str, &str)] = &[
    (
        "amazon_readme",
        "https://www.amazon.com/dp/exampleProduct/ref=sxin_0_pb?__mk_de_DE=ÅMÅŽÕÑ&keywords=tea&pd_rd_i=exampleProduct&pd_rd_r=8d39e4cd-1e4f-43db-b6e7-72e969a84aa5&pd_rd_w=1pcKM&pd_rd_wg=hYrNl&pf_rd_p=50bbfd25-5ef7-41a2-68d6-74d854b30e30&pf_rd_r=0GMWD0YYKA7XFGX55ADP&qid=1517757263&rnid=2914120011",
        "https://www.amazon.com/dp/exampleProduct",
    ),
    (
        "amazon_tag",
        "https://www.amazon.com/dp/B08N5WRWNW?tag=affiliate-20&th=1&psc=1",
        "https://www.amazon.com/dp/B08N5WRWNW?tag=affiliate-20&psc=1",
    ),
    (
        "amazon_ref_path_no_query",
        "https://www.amazon.com/dp/B08N5WRWNW/ref=sr_1_1",
        "https://www.amazon.com/dp/B08N5WRWNW/ref=sr_1_1",
    ),
    (
        "github_utm_exception",
        "https://github.com/rust-lang/rust/issues/123?utm_source=newsletter&utm_medium=email&email_token=abc&tab=comments",
        "https://github.com/rust-lang/rust/issues/123?utm_source=newsletter&utm_medium=email&tab=comments",
    ),
    (
        "stripe_referrer_exception",
        "https://checkout.stripe.com/pay/cs_test_123?utm_source=docs&referrer=gh&locale=en",
        "https://checkout.stripe.com/pay/cs_test_123?utm_source=docs&referrer=gh&locale=en",
    ),
    (
        "stripe_no_referrer",
        "https://checkout.stripe.com/pay/cs_test_123?utm_source=docs&locale=en",
        "https://checkout.stripe.com/pay/cs_test_123?locale=en",
    ),
    (
        "google_accounts_exception",
        "https://accounts.google.com/signin/oauth/consent?utm_source=mail&client_id=123&scope=email",
        "https://accounts.google.com/signin/oauth/consent?utm_source=mail&client_id=123&scope=email",
    ),
    (
        "google_search",
        "https://www.google.com/search?q=rust&ved=2ahUKEwi&ei=abc&utm_source=test&oq=rust",
        "https://www.google.com/search?q=rust",
    ),
    (
        "generic_utm",
        "https://example.com/page?utm_source=news&utm_medium=email&utm_campaign=spring&fbclid=xyz&gclid=abc&id=42",
        "https://example.com/page?id=42",
    ),
    (
        "generic_mixed_keep",
        "https://example.com/shop?item=123&utm_source=x&ref=affiliate&mc_cid=9&_hsenc=abc",
        "https://example.com/shop?item=123&ref=affiliate",
    ),
    (
        "encoded_utm_name",
        "https://example.com/p?%75tm_source=x&id=1",
        "https://example.com/p?id=1",
    ),
    (
        "duplicate_utm",
        "https://example.com/p?utm_source=a&utm_source=b&x=1",
        "https://example.com/p?x=1",
    ),
    (
        "utm_regex_unanchored",
        "https://example.com/p?utm=1&utm_source=2&utma=3&id=4",
        "https://example.com/p?id=4",
    ),
    (
        "bigfish_raw",
        "https://www.bigfishgames.com/game.html?pc",
        "https://www.bigfishgames.com/game.html",
    ),
    (
        "pantip_raw_fragment",
        "https://pantip.com/topic/123?x=1#lead-abc",
        "https://pantip.com/topic/123?x=1",
    ),
    (
        "matrix_exception",
        "https://matrix.org/_matrix/client?utm_source=x&access_token=t",
        "https://matrix.org/_matrix/client?utm_source=x&access_token=t",
    ),
    (
        "youtube",
        "https://www.youtube.com/watch?v=abc123&si=xyz&utm_source=share&feature=shared&t=42",
        "https://www.youtube.com/watch?v=abc123&t=42",
    ),
];

const GOOGLE_HELLO_ES: &str = r#"{"sentences":[{"trans":"Hola Mundo","orig":"Hello world","backend":10}],"src":"en","confidence":0.76348495,"spell":{},"ld_result":{"srclangs":["en"],"srclangs_confidences":[0.76348495],"extended_srclangs":["en"]}}"#;

const GOOGLE_MULTILINE_ES: &str = r#"{"sentences":[{"trans":"Hola Mundo. ","backend":10},{"trans":"¡Esta es una segunda frase!\n","backend":3},{"trans":"Y una tercera línea.","backend":3}],"src":"en","ld_result":{"srclangs":["en"]}}"#;

const GOOGLE_UNICODE_FR: &str = r#"{"sentences":[{"trans":"Café ☕ — 100% \u0026 \"citations\" / slash ?","backend":10}],"src":"en"}"#;

const TENOR_SEARCH: &str = r#"{"next":"2","results":[
 {"id":"7523542997650649169","itemurl":"https://tenor.com/view/cat-cat-dance-kitten-kitten-dance-vibe-gif-7523542997650649169","media":[{"gif":{"url":"https://media.tenor.com/aGj-frNYMFEAAAAC/cat-cat-dance.gif","dims":[220,211]},"tinywebm":{"url":"https://media.tenor.com/aGj-frNYMFEAAAP3/cat-cat-dance.webm","dims":[320,306]},"webp":{"url":"https://media.tenor.com/aGj-frNYMFEAAAP3/cat-cat-dance.webp","dims":[498,476]},"tinygif":{"url":"https://media.tenor.com/aGj-frNYMFEAAAAC/cat-cat-dance-tiny.gif"}}]},
 {"id":"3910325972591826807","itemurl":"https://tenor.com/view/handshake-cat-meme-black-cat-ai-black-cat-memecat-gif-3910325972591826807","media":[{"gif":{"url":"https://media.tenor.com/NkREwRhR13cAAAAC/handshake-cat-meme.gif","dims":[178,320]},"tinywebm":{"url":"https://media.tenor.com/NkREwRhR13cAAAP3/handshake-cat-meme.webm","dims":[178,320]},"tinygif":{"url":"https://media.tenor.com/NkREwRhR13cAAAAC/handshake-cat-meme-tiny.gif"}}]},
 {"id":"0","itemurl":"https://tenor.com/view/no-media-0"}
]}"#;

const GIPHY_SEARCH: &str = r#"{"data":[
 {"id":"774uK11mxE3W0cjE8L","url":"https://giphy.com/gifs/ai-cat-meme-774uK11mxE3W0cjE8L","images":{"original":{"url":"https://media4.giphy.com/media/x/giphy.gif"},"fixed_height":{"mp4":"https://media4.giphy.com/media/x/200.mp4","webp":"https://media4.giphy.com/media/x/200.webp","width":"200","height":"200"}}},
 {"id":"AhskBO7JKGNY93IzVt","url":"https://giphy.com/gifs/Furrend-akshully-cat-furrend-actually-AhskBO7JKGNY93IzVt","images":{"original":{"url":"https://media1.giphy.com/media/y/giphy.gif"},"fixed_height":{"mp4":"https://media1.giphy.com/media/y/200.mp4","webp":"https://media1.giphy.com/media/y/200.webp","width":"200","height":"200"}}},
 {"id":"missing","url":"https://giphy.com/gifs/no-media"}
]}"#;

#[test]
fn clear_urls_bundled_counts_and_every_case() {
    let engine = links::clear_urls();
    assert_eq!(engine.provider_count(), 206);
    assert_eq!(engine.rule_count(), 733);
    for (name, input, expected) in CLEAR_URLS_CASES {
        assert_eq!(engine.clean_url(input), *expected, "ClearURLs case {name}");
    }
    // untracked() reports whether the URL changed at all.
    assert!(links::untracked(CLEAR_URLS_CASES[0].1).is_some());
    assert_eq!(
        links::untracked(CLEAR_URLS_CASES[2].1),
        None,
        "a path with no query is not tracked"
    );
}

#[test]
fn clear_urls_message_and_malformed_urls() {
    let engine = links::clear_urls();
    assert_eq!(
        engine.clean_message("see https://example.com/p?utm_source=x&id=42 done"),
        "see https://example.com/p?id=42 done"
    );
    assert_eq!(
        engine.clean_message("https://example.com/p?utm_source=x."),
        "https://example.com/p."
    );
    // Trailing sentence punctuation is not part of the URL.
    assert_eq!(
        engine.clean_message("(https://example.com/p?utm_source=x)"),
        "(https://example.com/p)"
    );
    // The matched URL regex is not Markdown-aware: a code span is cleaned,
    // and the trailing backtick is part of the URL (upstream quirk), so it
    // is percent-encoded inside the result.
    let in_code = engine.clean_message("`https://example.com/p?utm_source=x&id=1`");
    assert!(in_code.contains("id=1"), "{in_code}");
    assert!(!in_code.contains("utm_source"), "{in_code}");
    assert!(in_code.starts_with('`'), "{in_code}");
    assert!(in_code.ends_with("%60"), "{in_code}");
    // Malformed / non-http URLs and query-less URLs are left alone.
    for malformed in [
        "not a url",
        "javascript:alert(1)",
        "https://example.com/path",
        "http://",
    ] {
        assert_eq!(engine.clean_url(malformed), malformed, "{malformed}");
    }
    // A custom rules document with one good provider, one broken pattern.
    let custom = r#"{"providers":{
        "example":{"urlPattern":"example\\.com","rules":["utm_source","fbclid"],"rawRules":["\\?pc$"],"exceptions":["blocked\\.example"]},
        "broken":{"urlPattern":"[","rules":["x"]}
    }}"#;
    let parsed = links::ClearUrls::from_json(custom).expect("custom rules parse");
    assert_eq!(parsed.provider_count(), 1);
    assert_eq!(parsed.rule_count(), 2);
    assert_eq!(
        parsed.clean_url("https://example.com/p?utm_source=x&fbclid=1&id=2"),
        "https://example.com/p?id=2"
    );
    assert_eq!(
        parsed.clean_url("https://example.com/game.html?pc"),
        "https://example.com/game.html"
    );
    assert_eq!(
        parsed.clean_url("https://blocked.example/p?utm_source=x"),
        "https://blocked.example/p?utm_source=x"
    );
    assert!(links::ClearUrls::from_json("not json").is_err());
}

#[test]
fn translator_languages_aliases_prefixes_and_exceptions() {
    use translator::*;
    assert_eq!(LANGUAGES.len(), 109);
    assert_eq!(normalize_language("jp"), Some("ja"));
    assert_eq!(normalize_language("ZH"), Some("zh-CN"));
    assert_eq!(normalize_language("fil"), Some("tl"));
    assert_eq!(normalize_language("xx"), None);
    assert_eq!(language_name("jp"), Some("Japanese"));
    assert_eq!(
        resolve_target("$discord"),
        resolve_target(&discord_locale())
    );
    assert_eq!(resolve_target("auto"), "en");
    assert_eq!(resolve_target("nope"), "en");
    assert_eq!(resolve_source("jp"), "ja");
    assert_eq!(resolve_source("nope"), "auto");
    assert!(is_supported_source("auto"));
    assert!(is_supported_target("$discord"));

    let settings = Settings::default();
    assert_eq!(settings.prefixes.len(), 4);
    assert_eq!(settings.prefixes[3].prefix, "$jp");
    assert_eq!(settings.prefixes[3].language, "ja");
    assert_eq!(settings.exceptions, vec!["!".to_string()]);

    assert_eq!(
        send_prefix(&settings, "$fr Bonjour"),
        Some(("fr".to_string(), "Bonjour".to_string()))
    );
    assert_eq!(
        send_prefix(&settings, "$jp こんにちは "),
        Some(("ja".to_string(), "こんにちは".to_string()))
    );
    assert_eq!(send_prefix(&settings, "$it Ciao"), None);
    assert_eq!(send_prefix(&settings, "$fr   "), None);
    assert_eq!(send_prefix(&settings, "hello"), None);
    assert_eq!(
        parse_prefix("$pt-BR  ola"),
        Some(("pt-br".to_string(), "ola"))
    );
    assert_eq!(parse_prefix("$f x"), None);
    assert_eq!(parse_prefix("$fr"), None);
    assert_eq!(parse_prefix("$1x x"), None);
    assert_eq!(parse_prefix("$toolongcode x"), None);
    assert!(is_exception(&settings, "  ! also not"));
    assert!(!is_exception(&settings, "hello!"));
}

#[test]
fn translator_keyless_google_url_and_fixture_parsing() {
    use translator::*;
    let settings = Settings::default();
    let url = google_url(&settings, "Hello world & more");
    assert_eq!(
        url,
        "https://translate.googleapis.com/translate_a/single?client=gtx&dt=t&dj=1&source=input&sl=auto&tl=en&q=Hello%20world%20%26%20more"
    );
    assert!(!url.contains("key="));
    assert_eq!(
        endpoint_url(&settings, "Hello").unwrap(),
        google_url(&settings, "Hello")
    );

    assert_eq!(
        parse_google_response(200, GOOGLE_HELLO_ES).unwrap(),
        "Hola Mundo"
    );
    assert_eq!(
        google_detected_source(GOOGLE_HELLO_ES).as_deref(),
        Some("en")
    );
    assert_eq!(
        parse_google_response(200, GOOGLE_MULTILINE_ES).unwrap(),
        "Hola Mundo. ¡Esta es una segunda frase!\nY una tercera línea."
    );
    assert_eq!(
        parse_google_response(200, GOOGLE_UNICODE_FR).unwrap(),
        "Café ☕ — 100% & \"citations\" / slash ?"
    );
    assert_eq!(
        parse_google_response(
            200,
            r#"{"sentences":[{"trans":"Hola "},{"trans":null},{"trans":"mundo"}]}"#
        )
        .unwrap(),
        "Hola mundo"
    );
    assert!(
        parse_google_response(429, "")
            .unwrap_err()
            .contains("hourly limit")
    );
    assert!(parse_google_response(400, r#"{"src":"auto","spell":{}}"#).is_err());
    assert!(parse_google_response(200, r#"{"other":1}"#).is_err());

    // Microsoft/DeepL/LibreTranslate shapes and LibreTranslate errors.
    assert_eq!(
        parse_engine_response(
            Engine::Microsoft,
            200,
            r#"[{"translations":[{"text":"Hola"}]}]"#
        )
        .unwrap(),
        "Hola"
    );
    assert_eq!(
        parse_engine_response(Engine::DeepL, 200, r#"{"translations":[{"text":"Hola"}]}"#).unwrap(),
        "Hola"
    );
    assert_eq!(
        parse_engine_response(Engine::LibreTranslate, 200, r#"{"translatedText":"Hola"}"#).unwrap(),
        "Hola"
    );
    assert_eq!(
        parse_engine_response(
            Engine::LibreTranslate,
            403,
            r#"{"error":"Invalid API key"}"#
        )
        .unwrap_err(),
        "translation service answered 403: Invalid API key"
    );

    // Message composition and per-channel overrides.
    let mut composed = settings.clone();
    composed.send_original = true;
    assert_eq!(
        compose_outgoing("Hola", "Hello", &composed),
        "Hola\n\n> *Hello*"
    );
    composed.use_spoiler_in_original = true;
    assert_eq!(
        compose_outgoing("Hola", "Hello", &composed),
        "Hola\n\n||Hello||"
    );
    assert_eq!(compose_outgoing("", "Hello", &settings), "");

    let mut channel_settings = settings.clone();
    channel_settings.channel_languages.insert(
        "c1".to_string(),
        crate::translator::ChannelLanguage {
            source: "en".to_string(),
            target: "fr".to_string(),
            auto: true,
        },
    );
    let scoped = settings_for_channel(&channel_settings, "c1");
    assert_eq!(scoped.target_language, "fr");
    assert_eq!(
        settings_for_channel(&settings, "c1").target_language,
        DISCORD_LANGUAGE
    );

    // Per-server overrides fall back to channels without an override.
    let mut guild_settings = settings;
    guild_settings.guild_languages.insert(
        "10".to_string(),
        crate::translator::ChannelLanguage {
            source: "auto".to_string(),
            target: "de".to_string(),
            auto: true,
        },
    );
    assert_eq!(
        settings_for_channel(&guild_settings, "discord:10:11").target_language,
        "de"
    );
    assert_eq!(
        channel_language(&guild_settings, "discord:10:11").map(|c| c.auto),
        Some(true)
    );
}

#[test]
fn gif_provider_urls_keys_and_queries() {
    use gif_provider::*;
    let settings = Settings::default();
    assert_eq!(settings.provider, Provider::Tenor);
    assert_eq!(TENOR_API_KEY, "3Z0688EVWYKH");
    assert_eq!(GIPHY_API_KEY, "Gc7131jiJuvI7IdN0HZ1D7nh0ow5BU6g");
    assert_eq!(Provider::Discord.id(), "discord");
    assert_eq!(Provider::from_id("klipy"), Some(Provider::Discord));
    assert_eq!(Provider::from_id("Giphy"), Some(Provider::Giphy));
    assert_eq!(Provider::from_id("nope"), None);
    assert!(validate(&settings).is_ok(), "no user key is required");

    let tenor = page_url(&settings, Some("cat & dog"), 50, None).unwrap();
    assert!(tenor.starts_with("https://api.tenor.com/v1/search?"));
    assert!(tenor.contains("key=3Z0688EVWYKH"));
    assert!(tenor.contains("locale=en_us"));
    assert!(tenor.contains("q=cat%20%26%20dog"));
    assert!(tenor.contains("limit=50"));
    assert!(!tenor.contains("pos="));

    let giphy_settings = Settings {
        provider: Provider::Giphy,
        ..Settings::default()
    };
    let giphy = page_url(&giphy_settings, Some("cat"), 50, Some("2")).unwrap();
    assert!(giphy.starts_with("https://api.giphy.com/v1/"));
    assert!(giphy.contains("/gifs/search?"));
    assert!(giphy.contains("lang=en"));
    assert!(giphy.contains("q=cat"));
    assert!(giphy.contains("offset=2"));

    let trending = page_url(&settings, None, 50, None).unwrap();
    assert!(trending.contains("/v1/trending?"));
    assert!(!trending.contains("q="));

    let giphy_trending = page_url(&giphy_settings, None, 50, None).unwrap();
    assert!(giphy_trending.contains("/gifs/trending?"));
    assert!(giphy_trending.contains("offset=0"));

    let discord = Settings {
        provider: Provider::Discord,
        ..Settings::default()
    };
    assert!(
        request_url(&discord, Some("x"))
            .unwrap_err()
            .contains("set to Discord")
    );
    assert!(page_url(&discord, None, 10, None).is_err());

    assert!(
        suggestions_url(&settings, "cat")
            .unwrap()
            .contains("/search_suggestions?")
    );
    assert!(
        suggestions_url(&settings, "cat")
            .unwrap()
            .contains("limit=5")
    );
    assert!(categories_url(&settings).unwrap().contains("/categories?"));
    assert!(categories_url(&settings).unwrap().contains("type=featured"));
    assert!(
        register_share_url(&settings, "123", "cat")
            .unwrap()
            .is_some()
    );
    assert_eq!(
        register_share_url(&giphy_settings, "123", "cat").unwrap(),
        None
    );
    assert!(register_share_url(&discord, "123", "cat").is_err());

    assert_eq!(check_query("x").unwrap(), ());
    assert!(check_query(&"x".repeat(MAX_QUERY_CHARS + 1)).is_err());
    assert_eq!(request_timeout(&settings).as_secs(), 15);
    assert_eq!(
        request_timeout(&Settings {
            timeout_secs: 0,
            api_key: settings.api_key.clone(),
            ..settings.clone()
        })
        .as_secs(),
        1
    );
    assert_eq!(
        request_timeout(&Settings {
            timeout_secs: 999,
            api_key: settings.api_key.clone(),
            ..settings
        })
        .as_secs(),
        60
    );

    set_locale("zh-TW");
    assert!(giphy_url("/gifs/search", &[]).contains("lang=zh-TW"));
    assert!(tenor_url("/trending", &[]).contains("locale=zh_tw"));
    set_locale("en-US");
    set_format("tinywebp");
    assert!(tenor_url("/trending", &[]).contains("locale=en_us"));
    set_format("tinywebm");
}

#[test]
fn gif_provider_result_mapping_from_fixtures() {
    use gif_provider::*;
    let tenor: serde_json::Value = serde_json::from_str(TENOR_SEARCH).unwrap();
    let parsed = parse_tenor(&tenor);
    assert_eq!(parsed.len(), 2, "entries without media are dropped");
    assert_eq!(parsed[0].id.as_deref(), Some("7523542997650649169"));
    assert_eq!(
        parsed[0].url,
        "https://tenor.com/view/cat-cat-dance-kitten-kitten-dance-vibe-gif-7523542997650649169"
    );
    assert_eq!(
        parsed[0].gif_src,
        "https://media.tenor.com/aGj-frNYMFEAAAAC/cat-cat-dance.gif"
    );
    assert_eq!(
        parsed[0].src,
        "https://media.tenor.com/aGj-frNYMFEAAAP3/cat-cat-dance.webm"
    );
    assert_eq!((parsed[0].width, parsed[0].height), (320, 306));
    assert_eq!(parsed[1].id.as_deref(), Some("3910325972591826807"));
    assert_eq!((parsed[1].width, parsed[1].height), (178, 320));
    // The trailing item has no media and must not become a zero-sized GIF.
    assert!(!parsed.iter().any(|gif| gif.id.as_deref() == Some("0")));

    set_format("tinywebp");
    let parsed_webp = parse_tenor(&tenor);
    assert!(parsed_webp[0].src.ends_with("/cat-cat-dance.webp"));
    assert_eq!((parsed_webp[0].width, parsed_webp[0].height), (498, 476));
    set_format("tinywebm");

    let giphy: serde_json::Value = serde_json::from_str(GIPHY_SEARCH).unwrap();
    let parsed_giphy = parse_giphy(&giphy);
    assert_eq!(parsed_giphy.len(), 2);
    assert_eq!(parsed_giphy[0].id.as_deref(), Some("774uK11mxE3W0cjE8L"));
    assert_eq!(
        parsed_giphy[0].gif_src,
        "https://media4.giphy.com/media/x/giphy.gif"
    );
    assert_eq!(
        parsed_giphy[0].src,
        "https://media4.giphy.com/media/x/200.mp4"
    );
    assert_eq!((parsed_giphy[0].width, parsed_giphy[0].height), (200, 200));
    assert!(
        !parsed_giphy
            .iter()
            .any(|gif| gif.id.as_deref() == Some("missing"))
    );

    set_format("tinywebp");
    let giphy_webp = parse_giphy(&giphy);
    assert!(giphy_webp[0].src.ends_with("/200.webp"));
    set_format("tinywebm");

    // Suggestions and categories from captured responses.
    let suggestions: serde_json::Value = serde_json::from_str(
        r#"{"locale":"en","results":["hugs","cat love","angry cat","good morning","cats"]}"#,
    )
    .unwrap();
    assert_eq!(
        parse_tenor_suggestions(&suggestions),
        vec!["hugs", "cat love", "angry cat", "good morning", "cats"]
    );
    let giphy_tags: serde_json::Value =
        serde_json::from_str(r#"{"data":[{"name":"cats"},{"name":"cat dance"},{"name":"cat kiss"},{"name":"cat love"},{"name":"cat cute"}]}"#).unwrap();
    assert_eq!(
        parse_giphy_suggestions(&giphy_tags),
        vec!["cats", "cat dance", "cat kiss", "cat love", "cat cute"]
    );

    let tenor_categories: serde_json::Value = serde_json::from_str(
        r##"{"locale":"en","tags":[{"searchterm":"why","name":"#why","image":"https://media.tenor.com/HewFmNRxtT4AAAAM/why-persian-room-cat-guardian.gif"}]}"##,
    )
    .unwrap();
    let categories = parse_tenor_categories(&tenor_categories);
    assert_eq!(categories.categories.len(), 1);
    assert_eq!(categories.categories[0].name, "why");
    assert_eq!(
        categories.categories[0].src,
        "https://media.tenor.com/HewFmNRxtT4AAAAM/why-persian-room-cat-guardian.gif"
    );
    assert_eq!(
        categories.preview.as_ref().map(|gif| gif.src.as_str()),
        Some("https://media.tenor.com/HewFmNRxtT4AAAAM/why-persian-room-cat-guardian.gif")
    );

    let giphy_categories: serde_json::Value = serde_json::from_str(
        r##"{"data":[{"name":"Actions","gif":{"images":{"fixed_height":{"url":"https://media.giphy.com/media/x/200.gif"}}}}]}"##,
    )
    .unwrap();
    let categories = parse_giphy_categories(&giphy_categories);
    assert_eq!(categories.categories.len(), 1);
    assert_eq!(categories.categories[0].name, "Actions");
    assert_eq!(
        categories.categories[0].src,
        "https://media.giphy.com/media/x/200.gif"
    );

    // Error responses and malformed shapes.
    assert!(
        parse_response(
            Provider::Tenor,
            401,
            r#"{"code":16,"error":"API key invalid."}"#
        )
        .unwrap_err()
        .contains("API key invalid")
    );
    let giphy_error = parse_response(
        Provider::Giphy,
        401,
        r#"{"data":[],"meta":{"status":401,"msg":"Unauthorized"}}"#,
    )
    .unwrap_err();
    assert!(
        giphy_error.contains("401") && giphy_error.contains("Giphy"),
        "{giphy_error}"
    );
    assert!(parse_response(Provider::Tenor, 200, r#"{"unexpected":true}"#).is_err());
    assert!(parse_response(Provider::Giphy, 200, r#"{"data":{}}"#).is_err());
    assert!(parse_response(Provider::Discord, 200, r#"{"data":[]}"#).is_err());
}

#[test]
fn fake_nitro_defaults_hyperlink_modes_and_code_spans() {
    use crate::plugins::fake_nitro;
    let _guard = fake_nitro::FAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    fake_nitro::set_fake_nitro(true);
    fake_nitro::set_fake_profile_themes(false);

    let settings = fake_nitro::Settings::default();
    assert!(settings.enable_emoji_bypass);
    assert_eq!(settings.emoji_size, 48);
    assert!(settings.transform_emojis);
    assert!(settings.enable_sticker_bypass);
    assert_eq!(settings.sticker_size, 160);
    assert!(settings.transform_stickers);
    assert!(!settings.transform_compound_sentence);
    assert!(settings.enable_stream_quality_bypass);
    assert!(settings.use_hyper_links);
    assert_eq!(settings.hyper_link_text, "{{NAME}}");
    assert!(!settings.disable_embed_permission_check);
    assert_eq!(fake_nitro::MEDIA_SIZES.len(), 11);
    assert_eq!(fake_nitro::DEFAULT_EMOJI_SIZE, 48);
    assert_eq!(fake_nitro::DEFAULT_STICKER_SIZE, 160);
    assert_eq!(fake_nitro::MAX_UPLOADS, 10);
    assert_eq!(fake_nitro::DEFAULT_HYPERLINK_TEXT, "{{NAME}}");
    assert_eq!(fake_nitro::DEFAULT_EMOJI_NAME, "FakeNitroEmoji");
    assert_eq!(fake_nitro::DEFAULT_STICKER_NAME, "FakeNitroSticker");
    assert!(fake_nitro::emoji_bypass());
    assert!(fake_nitro::sticker_bypass());
    assert!(fake_nitro::transform_emojis());
    assert!(fake_nitro::stream_quality_allowed(false));

    // Hyperlink mode: bare URL or markdown link with the custom text.
    fake_nitro::set(fake_nitro::Settings {
        use_hyper_links: true,
        hyper_link_text: "emote {{NAME}}".to_string(),
        ..fake_nitro::Settings::default()
    });
    assert_eq!(
        fake_nitro::rewrite_emoji("hi <:pog:2> bye", &[]),
        "hi [emote pog](https://media.discordapp.net/emojis/2.png?size=48&name=pog&lossless=true) bye"
    );
    fake_nitro::set(fake_nitro::Settings {
        use_hyper_links: false,
        hyper_link_text: "emote {{NAME}}".to_string(),
        ..fake_nitro::Settings::default()
    });
    assert_eq!(
        fake_nitro::rewrite_emoji("hi <:pog:2>", &[]),
        "hi https://media.discordapp.net/emojis/2.png?size=48&name=pog&lossless=true"
    );
    fake_nitro::set(fake_nitro::Settings::default());
    assert_eq!(
        fake_nitro::rewrite_emoji("`<:pog:2>` and \\<:pog:2>", &[]),
        "`<:pog:2>` and \\<:pog:2>"
    );
    fake_nitro::set(fake_nitro::Settings {
        use_hyper_links: false,
        ..fake_nitro::Settings::default()
    });
    assert_eq!(
        fake_nitro::rewrite_emoji("<:known:9> <:pog:2>", &["9".to_string()]),
        "<:known:9> https://media.discordapp.net/emojis/2.png?size=48&name=pog&lossless=true"
    );

    // received_emoji: one link, compound gating, default name and <> exemption.
    let (content, emoji) = fake_nitro::received_emoji(
        "https://media.discordapp.net/emojis/2.png?size=48&name=pog&lossless=true",
    );
    assert_eq!(content, ":pog:");
    assert_eq!(emoji.len(), 1);
    assert_eq!(emoji[0].id, "2");
    assert_eq!(emoji[0].name, "pog");
    assert!(!emoji[0].animated);

    let (content, emoji) = fake_nitro::received_emoji(
        "https://media.discordapp.net/emojis/3.gif?size=48&name=wave&animated=true",
    );
    assert_eq!(content, ":wave:");
    assert!(emoji[0].animated);

    let (content, emoji) =
        fake_nitro::received_emoji("<https://media.discordapp.net/emojis/2.png?name=pog>");
    assert_eq!(
        content,
        "<https://media.discordapp.net/emojis/2.png?name=pog>"
    );
    assert!(emoji.is_empty());

    fake_nitro::set(fake_nitro::Settings {
        transform_compound_sentence: true,
        ..fake_nitro::Settings::default()
    });
    let (content, emoji) = fake_nitro::received_emoji(
        "hello https://media.discordapp.net/emojis/2.png?name=pog world",
    );
    assert_eq!(content, "hello :pog: world");
    assert_eq!(emoji.len(), 1);

    // received_stickers: id/name/url extraction and the <> exemption.
    let (_content, stickers) = fake_nitro::received_stickers(
        "https://media.discordapp.net/stickers/12345.png?size=160&name=fake",
    );
    assert_eq!(stickers.len(), 1);
    assert_eq!(stickers[0].id, "12345");
    assert_eq!(stickers[0].name, "fake");
    assert!(stickers[0].url.contains("/stickers/12345.png"));

    let (_content, stickers) =
        fake_nitro::received_stickers("https://media.discordapp.net/stickers/777.gif?size=160");
    assert_eq!(stickers[0].name, fake_nitro::DEFAULT_STICKER_NAME);

    let (content, stickers) =
        fake_nitro::received_stickers("<https://media.discordapp.net/stickers/777.gif?size=160>");
    assert_eq!(
        content,
        "<https://media.discordapp.net/stickers/777.gif?size=160>"
    );
    assert!(stickers.is_empty());

    fake_nitro::set(fake_nitro::Settings::default());
}

#[test]
fn fake_nitro_plan_sticker_apng_vs_link_and_enabled_isolation() {
    use crate::plugins::fake_nitro;
    let _guard = fake_nitro::FAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    fake_nitro::set_fake_nitro(true);
    fake_nitro::set_fake_profile_themes(false);
    fake_nitro::set(fake_nitro::Settings {
        use_hyper_links: false,
        sticker_size: 160,
        ..fake_nitro::Settings::default()
    });

    // Sendable (same guild, real Nitro) stays a real sticker.
    assert_eq!(
        fake_nitro::plan_sticker(
            "1",
            "sticker",
            1,
            true,
            Some("g1"),
            Some("g1"),
            2,
            true,
            true,
            0
        ),
        fake_nitro::StickerPlan::SendSticker
    );
    // Not sendable and not a Nitro account: a link for GIF/PNG, APNG uploads.
    assert_eq!(
        fake_nitro::plan_sticker("1", "sticker", 1, false, None, None, 0, false, false, 0),
        fake_nitro::StickerPlan::Link(
            "https://media.discordapp.net/stickers/1.png?size=160&name=sticker&lossless=true"
                .to_string()
        )
    );
    // Lottie is also a link (not an animated upload).
    assert!(matches!(
        fake_nitro::plan_sticker("1", "sticker", 3, false, None, None, 0, false, false, 0),
        fake_nitro::StickerPlan::Link(_)
    ));
    // APNG without Attach Files cancels; with Attach Files and under the limit
    // it becomes an animated upload carrying the lossless URL.
    assert_eq!(
        fake_nitro::plan_sticker("1", "sticker", 2, false, None, None, 0, false, false, 0),
        fake_nitro::StickerPlan::CancelNeedsAttach
    );
    match fake_nitro::plan_sticker("1", "sticker", 2, false, None, None, 0, false, true, 9) {
        fake_nitro::StickerPlan::AnimatedUpload {
            sticker_id,
            name,
            url,
        } => {
            assert_eq!(sticker_id, "1");
            assert_eq!(name, "sticker");
            assert!(url.starts_with("https://media.discordapp.net/stickers/1.png?size=160"));
            assert!(url.ends_with("&name=sticker&lossless=true"));
        }
        other => panic!("expected AnimatedUpload, got {other:?}"),
    }
    assert_eq!(
        fake_nitro::plan_sticker("1", "sticker", 2, false, None, None, 0, false, true, 10),
        fake_nitro::StickerPlan::CancelUploadLimit
    );

    // Fake Profile Themes must not grant FakeNitro bypasses.
    fake_nitro::set_fake_nitro(false);
    fake_nitro::set_fake_profile_themes(true);
    assert!(!fake_nitro::enabled());
    assert!(fake_nitro::profile_themes_enabled());
    assert!(!fake_nitro::emoji_bypass());
    assert!(!fake_nitro::sticker_bypass());
    assert!(!fake_nitro::stream_quality_bypass());
    assert_eq!(
        fake_nitro::plan_sticker("1", "s", 1, false, None, None, 0, false, false, 0),
        fake_nitro::StickerPlan::SendSticker
    );
    fake_nitro::set_fake_nitro(true);
    fake_nitro::set_fake_profile_themes(false);
    assert!(fake_nitro::enabled());
    assert!(!fake_nitro::profile_themes_enabled());
    fake_nitro::set_fake_nitro(false);
}

#[test]
fn fake_profile_themes_encode_decode_roundtrip() {
    use crate::plugins::fake_profile_themes;
    let _guard = crate::plugins::fake_nitro::FAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let vectors: [[u32; 2]; 4] = [
        [0xaa0000, 0x00bb00],
        [0x010203, 0x00bb00],
        [0x000000, 0xffffff],
        [0x123456, 0x654321],
    ];
    for colors in vectors {
        let encoded = fake_profile_themes::encode(colors);
        assert!(!encoded.is_empty());
        assert_eq!(fake_profile_themes::decode(&encoded), Some(colors));
    }
    assert_eq!(fake_profile_themes::decode("no colours here"), None);
    assert!(fake_profile_themes::Settings::default().nitro_first);
    fake_profile_themes::set(fake_profile_themes::Settings { nitro_first: false });
    assert!(!fake_profile_themes::settings().nitro_first);
    fake_profile_themes::set(fake_profile_themes::Settings::default());
}

#[test]
fn send_stickers_as_links_plan_and_urls() {
    use crate::chat::Sticker;
    use crate::send_stickers_as_links::*;

    fn sticker(id: &str, format: u64) -> Sticker {
        Sticker {
            id: id.into(),
            name: format!("sticker {id}"),
            format,
            picture: String::new(),
            usable: true,
            tags: String::new(),
        }
    }

    let settings = Settings::default();
    assert!(!settings.send_directly);
    assert!(!settings.ignore_embed_permissions);
    assert!(!settings.should_send_animated_stickers);
    assert!(settings.should_highlight_animated);
    assert_eq!(settings.sticker_size, 160);
    assert_eq!(SIZE_MARKERS, [80, 100, 128, 160]);
    assert_eq!(DEFAULT_STICKER_SIZE, 160);
    assert_eq!(snap_sticker_size(1), 80);
    assert_eq!(snap_sticker_size(80), 80);
    assert_eq!(snap_sticker_size(81), 100);
    assert_eq!(snap_sticker_size(100), 100);
    assert_eq!(snap_sticker_size(160), 160);
    assert_eq!(snap_sticker_size(1000), 160);

    let png = sticker("777", 1);
    assert!(!is_animated(&png));
    assert!(has_known_format(&png));
    let apng = sticker("778", 2);
    assert!(is_animated(&apng));
    assert!(is_highlight_candidate(&apng));
    let gif = sticker("779", 4);
    assert!(is_highlight_candidate(&gif));
    let lottie = sticker("780", 3);
    assert!(is_lottie(&lottie));
    assert!(!is_highlight_candidate(&lottie));
    let unknown = sticker("781", 0);
    assert!(!has_known_format(&unknown));
    assert_eq!(sticker_asset_url(&unknown, 160), None);
    assert!(
        sticker_link_url(&unknown, 160).contains("/stickers/781.webp?size=160&quality=lossless")
    );
    assert_eq!(
        sticker_link_url(&gif, 90),
        "https://media.discordapp.net/stickers/779.gif?size=100"
    );

    // Sendable or plugin off -> normal sticker.
    assert!(matches!(
        plan_send(&png, &settings, true, false, true),
        SendPlan::SendSticker
    ));
    assert!(matches!(
        plan_send(&png, &settings, false, false, false),
        SendPlan::SendSticker
    ));
    // Animated blocked when disabled; embed perm blocked when not ignored.
    assert_eq!(
        plan_send(&apng, &settings, false, false, true),
        SendPlan::SkipAnimated
    );
    assert_eq!(
        plan_send(&png, &settings, false, false, true),
        SendPlan::SkipEmbedPerms
    );
    // Embed bypass lets the link through, unsnapped size from settings.
    let mut ignore = settings.clone();
    ignore.ignore_embed_permissions = true;
    match plan_send(&png, &ignore, false, false, true) {
        SendPlan::SendLink { url, direct } => {
            assert!(!direct);
            assert!(url.contains("/stickers/777.png?size=160"));
        }
        other => panic!("expected SendLink, got {other:?}"),
    }
    // A DM has Embed Links, so the same sticker converts there even without
    // the ignore-permissions bypass.
    match plan_send(&png, &settings, false, true, true) {
        SendPlan::SendLink { url, direct } => {
            assert!(!direct);
            assert!(
                url.contains("/stickers/777.png?size=160")
                    || url.contains("/stickers/777.webp?size=160")
            );
        }
        other => panic!("expected SendLink in DM, got {other:?}"),
    }
    // Animated with the setting on links to its first picture (APNG -> png).
    let mut animated_on = settings.clone();
    animated_on.should_send_animated_stickers = true;
    match plan_send(&apng, &animated_on, false, true, true) {
        SendPlan::SendLink { url, .. } => assert!(url.contains("/stickers/778.png?size=160")),
        other => panic!("expected SendLink, got {other:?}"),
    }
    // Direct send when configured, and the picker's clickable rule.
    let mut direct = settings.clone();
    direct.send_directly = true;
    assert!(matches!(
        plan_send(&png, &direct, false, true, true),
        SendPlan::SendLink { direct: true, .. }
    ));
    assert!(clickable(true, false));
    assert!(clickable(false, true));
    assert!(!clickable(false, false));
    assert!(should_convert(false, true));
    assert!(!should_convert(true, true));
    assert!(permission_granted(false, USE_EXTERNAL_EMOJIS, true));
    assert!(!permission_granted(false, USE_EXTERNAL_EMOJIS, false));
    assert!(permission_granted(true, 0, false));
    // Composer attachment strip and link insertion.
    let mut ids = vec!["777".to_string(), "778".to_string()];
    assert_eq!(strip_sticker_id(&mut ids), Some("777".to_string()));
    assert!(ids.is_empty());
    assert_eq!(strip_sticker_id(&mut ids), None);
    assert_eq!(
        composer_sticker_link(&png, &settings, false, true),
        Some(ComposerStickerLink {
            url: sticker_link_url(&png, 160),
            direct: false
        })
    );
    assert_eq!(composer_sticker_link(&png, &settings, true, true), None);
    assert_eq!(insert_link("", "https://x"), "https://x");
    assert_eq!(insert_link("hi", "https://x"), "hi https://x");
    assert_eq!(
        SKIP_ANIMATED_MESSAGE,
        "You have disabled animated stickers in settings."
    );
    assert_eq!(SKIP_EMBED_MESSAGE, "Missing Embed Permissions");
    assert_eq!(DIRECT_FAILED_MESSAGE, "Could not send directly.");
}

#[test]
fn staff_tag_priority_types_custom_titles_and_colors() {
    use staff_tag::*;
    let settings = Settings::default();
    assert!(settings.general.use_crown);
    assert!(settings.general.use_role_color);
    assert!(!settings.general.use_black_font);
    assert!(settings.tag_types.owners && settings.tag_types.management_m);
    assert!(settings.tag_places.chat && settings.tag_places.user_profile);
    assert_eq!(BLURPLE, 0x5865f2);
    assert_eq!(ADMIN_COLOR, 0xaaa9ad);
    assert_eq!(MANAGEMENT_COLOR, 0x88540b);

    fn ctx<'a>(user: &'a str, perms: u64) -> TagContext<'a> {
        TagContext {
            user_id: user,
            is_bot: false,
            me_id: None,
            channel_id: Some("c1"),
            guild_owner_id: None,
            group_dm: false,
            channel_owner_id: None,
            is_thread: false,
            is_forum_post: false,
            permissions: perms,
            role_color: None,
        }
    }
    const ADMINISTRATOR: u64 = 1 << 3;
    const MANAGE_CHANNELS: u64 = 1 << 4;
    const MANAGE_GUILD: u64 = 1 << 5;
    const KICK_MEMBERS: u64 = 1 << 1;
    const BAN_MEMBERS: u64 = 1 << 2;
    const MANAGE_MESSAGES: u64 = 1 << 13;
    const MUTE_MEMBERS: u64 = 1 << 22;
    const DEAFEN_MEMBERS: u64 = 1 << 23;
    const MOVE_MEMBERS: u64 = 1 << 24;
    const MANAGE_ROLES: u64 = 1 << 28;
    const MANAGE_EVENTS: u64 = 1 << 33;
    const MANAGE_THREADS: u64 = 1 << 34;

    // Priority: owner > group owner > forum > thread > admin > management.
    let owner_ctx = TagContext {
        guild_owner_id: Some("u"),
        ..ctx("u", 0)
    };
    let owner = resolve(&owner_ctx, &settings).unwrap();
    assert_eq!(owner.tag_type, TagType::Owner);
    assert_eq!(owner.label, "Server Owner");
    assert_eq!(owner.tooltip, "Server Owner");
    assert_eq!(owner.label_extra, None);

    let mut group = ctx("u", 0);
    group.group_dm = true;
    group.channel_owner_id = Some("u");
    assert_eq!(
        resolve(&group, &settings).unwrap().tag_type,
        TagType::GroupOwner
    );
    assert_eq!(resolve(&group, &settings).unwrap().label, "Group Owner");

    let mut forum = ctx("u", 0);
    forum.is_forum_post = true;
    forum.channel_owner_id = Some("u");
    let forum_tag = resolve(&forum, &settings).unwrap();
    assert_eq!(forum_tag.tag_type, TagType::ForumCreator);
    assert_eq!(forum_tag.label, "OP");
    assert_eq!(forum_tag.label_extra.as_deref(), Some("OP"));
    assert_eq!(forum_tag.tooltip, "OP (OP)");

    let mut thread = ctx("u", 0);
    thread.is_thread = true;
    thread.channel_owner_id = Some("u");
    let thread_tag = resolve(&thread, &settings).unwrap();
    assert_eq!(thread_tag.tag_type, TagType::ThreadCreator);
    assert_eq!(thread_tag.label, "Thread Creator");
    assert_eq!(thread_tag.label_extra, None);

    let admin = resolve(&ctx("u", ADMINISTRATOR), &settings).unwrap();
    assert_eq!(admin.tag_type, TagType::Admin);
    assert_eq!(admin.label, "Administrator");
    assert_eq!(admin.label_extra, None);

    let managed = resolve(&ctx("u", MANAGE_GUILD), &settings).unwrap();
    assert_eq!(managed.tag_type, TagType::Management);
    assert_eq!(managed.label, "Management");
    assert_eq!(managed.label_extra.as_deref(), Some("Server"));
    assert_eq!(managed.tooltip, "Management (Server)");

    assert_eq!(resolve(&ctx("u", 0), &settings), None);
    let mut ignored_bot = ctx("u", ADMINISTRATOR);
    ignored_bot.is_bot = true;
    let mut ignore_settings = settings.clone();
    ignore_settings.general.ignore_bots = true;
    assert_eq!(resolve(&ignored_bot, &ignore_settings), None);
    let mut ignored_me = ctx("u", ADMINISTRATOR);
    ignored_me.me_id = Some("u");
    ignore_settings.general.ignore_bots = false;
    ignore_settings.general.ignore_myself = true;
    assert_eq!(resolve(&ignored_me, &ignore_settings), None);
    // No channel means no tag.
    let no_channel = TagContext {
        channel_id: None,
        ..ctx("u", ADMINISTRATOR)
    };
    assert_eq!(resolve(&no_channel, &settings), None);

    // Management areas in upstream order.
    let all_perms = ADMINISTRATOR
        | MANAGE_GUILD
        | MANAGE_CHANNELS
        | MANAGE_THREADS
        | MANAGE_EVENTS
        | MANAGE_ROLES
        | (BAN_MEMBERS | KICK_MEMBERS)
        | (MUTE_MEMBERS | DEAFEN_MEMBERS | MOVE_MEMBERS)
        | MANAGE_MESSAGES;
    assert_eq!(
        management_label(all_perms, &settings.tag_types).as_deref(),
        Some("Server, Channels, Threads, Events, Roles, Members, Voice and Video, Messages")
    );
    assert_eq!(
        management_label(MANAGE_GUILD, &settings.tag_types).as_deref(),
        Some("Server")
    );
    assert_eq!(
        management_label(MANAGE_CHANNELS, &settings.tag_types).as_deref(),
        Some("Channels")
    );
    let mut no_guild_type = settings.tag_types.clone();
    no_guild_type.management_g = false;
    assert_eq!(management_label(MANAGE_GUILD, &no_guild_type), None);
    assert_eq!(
        resolve(&ctx("u", MANAGE_GUILD), &settings)
            .unwrap()
            .tag_type,
        TagType::Management
    );
    let mut no_guild_settings = settings.clone();
    no_guild_settings.tag_types = no_guild_type;
    no_guild_settings.general.ignore_myself = true;
    assert_eq!(resolve(&ctx("u", MANAGE_GUILD), &no_guild_settings), None);

    // Custom titles, with and without the crown.
    let mut custom = settings.clone();
    custom.custom_titles.owner = "Boss".to_string();
    assert_eq!(tag_label(TagType::Owner, &custom, "en"), "Boss");
    custom.custom_titles.owner = "owner".to_string(); // equals placeholder, case-insensitive
    assert_eq!(tag_label(TagType::Owner, &custom, "en"), "Server Owner");
    custom.general.use_crown = false;
    assert_eq!(tag_label(TagType::Owner, &custom, "en"), "owner");
    assert_eq!(tag_label(TagType::None, &custom, "en"), "");
    assert_eq!(CustomTitles::default().get(TagType::None), "");

    // Role colors, brightness and darkening.
    let mut colored = ctx("u", ADMINISTRATOR);
    colored.role_color = Some(0xffffff);
    colored.channel_id = Some("c1");
    let tag = resolve(&colored, &settings).unwrap();
    assert_eq!(tag.role_color, Some(0xffffff));
    assert!(is_bright(0xffffff));
    assert!(!is_bright(0x000000));
    assert_eq!(darken(0xffffff, 0.3), 0xb3b3b3);
    assert_eq!(tag.style().fill, 0xb3b3b3);
    assert_eq!(tag.style().ink, 0xffffff);
    let mut black_font = settings.clone();
    black_font.general.use_black_font = true;
    let tag = resolve(&colored, &black_font).unwrap();
    assert_eq!(tag.style().fill, 0xffffff);
    assert_eq!(tag.style().ink, 0x000000);
    let mut dark = ctx("u", ADMINISTRATOR);
    dark.role_color = Some(0x123456);
    assert_eq!(resolve(&dark, &settings).unwrap().style().fill, 0x123456);

    // Localized labels and the thread template.
    assert_eq!(fallback_label(TagType::Management, "de"), "Verwaltung");
    assert_eq!(
        fallback_label(TagType::ThreadCreator, "fr"),
        "Threadcréateur"
    );
    assert_eq!(
        fallback_label(TagType::ThreadCreator, "en"),
        "Thread Creator"
    );
    assert_eq!(labels("zh-CN").management, "管理");
}

#[test]
fn better_chat_names_upstream_vector_and_options() {
    use crate::chat_names::*;
    let settings = ChatNamesSettings::default();
    let cases: &[(&str, &str)] = &[
        ("general-chat", "General Chat"),
        ("cats-and-dogs", "Cats and Dogs"),
        ("the-best-of-the-best", "The Best of the Best"),
        ("github-actions", "GitHub Actions"),
        ("faq-vc-guide", "FAQ VC Guide"),
        ("(test)", "(Test)"),
        ("/commands", "/Commands"),
        ("hello—world", "Hello—World"),
        ("2fast", "2Fast"),
        ("foo.bar-baz", "Foo.Bar Baz"),
        ("-x--y_", " X  Y "),
        ("don't-stop", "Don't Stop"),
        ("rock'n'roll", "Rock'n'roll"),
        ("россия-новости", "Россия Новости"),
        ("a--b", "A  B"),
        ("-x", " X"),
        ("x-", "X "),
    ];
    for (input, expected) in cases {
        assert_eq!(format_with(input, &settings), *expected, "{input}");
    }
    // Emoji stripping when enabled: the pictograph and its adjacent dash go.
    let with_emojis = ChatNamesSettings {
        remove_emojis: true,
        ..ChatNamesSettings::default()
    };
    assert_eq!(format_with("🔥-general", &with_emojis), "General");
    assert_eq!(
        format_with("a🔥b", &with_emojis),
        "Ab",
        "removing the emoji exposes a new word start for capitalisation"
    );
    // Dashes/underscores are replaced 1:1 with no collapsing when off.
    let no_dashes = ChatNamesSettings {
        remove_dashes: false,
        ..ChatNamesSettings::default()
    };
    assert_eq!(format_with("general-chat", &no_dashes), "General-Chat");
    // Custom overrides apply, and the first word keeps sentence case for a
    // lowercase override.
    let mut overrides = ChatNamesSettings {
        capital_overrides: "iPhone, mac".to_string(),
        ..ChatNamesSettings::default()
    };
    assert_eq!(
        format_with("iphone-venue-macbook", &overrides),
        "iPhone Venue Macbook"
    );
    overrides.capital_overrides = "and".to_string();
    assert_eq!(format_with("the-best", &overrides), "The Best");
    assert_eq!(format_with("cats-and-dogs", &overrides), "Cats and Dogs");
    // Unrestricted channel gating, through the enabled display path.
    let _guard = crate::chat_names::test_guard();
    set_enabled(true);
    set(ChatNamesSettings::default());
    assert_eq!(
        display_channel("general-chat", true).as_ref(),
        "General Chat"
    );
    let restricted_off = ChatNamesSettings {
        patch_unrestricted: false,
        ..ChatNamesSettings::default()
    };
    set(restricted_off);
    assert_eq!(
        display_channel("general-chat", true).as_ref(),
        "general-chat"
    );
    assert_eq!(
        display_channel("general-chat", false).as_ref(),
        "General Chat"
    );
    set_enabled(false);
}

#[test]
fn read_all_notifications_targets_blacklist_and_schedule() {
    use read_all_notifications::*;

    fn guild(id: &str, muted: bool, channels: &[(&str, bool, bool, bool)]) -> GuildState {
        GuildState {
            id: id.into(),
            muted,
            channels: channels
                .iter()
                .map(|&(id, unread, mentions, muted)| {
                    ChannelState::from_parts(id, unread, mentions, muted)
                })
                .collect(),
        }
    }

    let guilds = [
        guild(
            "g1",
            false,
            &[("c1", true, false, false), ("c2", false, false, false)],
        ),
        guild(
            "g2",
            true,
            &[("c3", false, true, false), ("c4", false, false, false)],
        ),
        guild("black", false, &[("c5", true, true, false)]),
    ];
    let dms = [
        ChannelState::from_parts("dm1", true, true, false),
        ChannelState::from_parts("dm2", true, false, false),
    ];
    let mut settings = Settings::default();
    settings.blacklist.push("black".into());

    assert_eq!(
        Target::MENU,
        [
            (Target::Unread, "Unread servers"),
            (Target::Pinged, "Pinged servers"),
            (Target::Muted, "Muted servers"),
            (Target::AllServers, "All servers"),
            (Target::Dms, "DMs")
        ]
    );
    assert_eq!(Target::Unread.label(), "Unread servers");
    assert_eq!(
        select(&guilds, &dms, Target::Unread, &settings),
        vec!["c1", "c3"]
    );
    assert_eq!(select(&guilds, &dms, Target::Pinged, &settings), vec!["c3"]);
    assert_eq!(
        select(&guilds, &dms, Target::Muted, &settings),
        vec!["c3", "c4"]
    );
    assert_eq!(
        select(&guilds, &dms, Target::AllServers, &settings),
        vec!["c1", "c2", "c3", "c4"]
    );
    assert_eq!(
        select(&guilds, &dms, Target::Dms, &settings),
        vec!["dm1", "dm2"]
    );
    assert!(!is_blacklisted("g1", &settings));
    assert!(is_blacklisted("black", &settings));
    assert!(!guild("g2", false, &[("c9", true, false, false)]).is_muted());

    // Left click: unread servers + unread DMs, deduplicated; muted batch
    // switches servers to all non-blacklisted.
    assert_eq!(
        left_click(&guilds, &dms, &settings),
        vec!["c1", "c3", "dm1", "dm2"]
    );
    let mut muted_batch = settings.clone();
    muted_batch.batch_muted = true;
    muted_batch.batch_dms = true;
    assert_eq!(
        left_click(&guilds, &dms, &muted_batch),
        vec!["c1", "c2", "c3", "c4", "dm1", "dm2"]
    );
    assert!(!needs_confirm(&settings));
    let mut confirm = settings.clone();
    confirm.confirm_clear = true;
    assert!(needs_confirm(&confirm));

    assert_eq!(clear_start(false, vec![], false), ClearStart::Empty);
    assert_eq!(
        clear_start(false, vec!["".into(), "a".into()], false),
        ClearStart::Start(vec!["a".into()])
    );
    assert_eq!(
        clear_start(false, vec!["a".into()], true),
        ClearStart::Confirm(vec!["a".into()])
    );
    assert_eq!(
        clear_start(true, vec!["a".into()], false),
        ClearStart::AlreadyClearing
    );

    assert_eq!(
        mention_delete_path("1234567890"),
        "/users/@me/mentions/1234567890"
    );
    assert_eq!(
        mention_message_id("d:1234567890"),
        Some("1234567890".to_string())
    );
    assert_eq!(
        mention_message_id("1234567890"),
        Some("1234567890".to_string())
    );
    assert_eq!(mention_message_id("e:event"), None);
    assert_eq!(mention_message_id(""), None);

    let mut schedule = ClearSchedule::new(vec!["a".into(), "b".into(), "c".into()]);
    assert_eq!(schedule.total(), 3);
    assert_eq!(schedule.remaining(), 3);
    assert!(!schedule.is_done());
    assert_eq!(schedule.due(0), Some(("a".to_string(), 0)));
    assert_eq!(schedule.due(500), None);
    assert_eq!(schedule.due(1000), Some(("b".to_string(), 1000)));
    assert_eq!(schedule.due(1999), None);
    assert_eq!(schedule.due(2499), Some(("c".to_string(), 2000)));
    assert!(schedule.is_done());
    assert_eq!(schedule.remaining(), 0);
    assert_eq!(schedule.due(999_999), None);
}

#[test]
fn better_animations_surfaces_presets_defaults_and_aliases() {
    use better_animations::*;
    assert_eq!(PLUGIN_ID, "better-animations");
    assert_eq!(Surface::ALL.len(), 14);
    assert_eq!(PREINSTALLED.len(), 15);
    let mut keys: Vec<&str> = PREINSTALLED.iter().map(|animation| animation.key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), 15);
    assert_eq!(animation_info("slide").unwrap().duration, 600);
    assert_eq!(animation_info("wave").unwrap().duration, 1000);
    assert_eq!(animation_info("drawer").unwrap().duration, 300);
    assert_eq!(animation_info("outOfBounds").unwrap().name, "Out-of-bounds");

    let settings = Settings::default();
    assert_eq!(settings.modules.len(), 14);
    for surface in Surface::ALL {
        assert!(settings.module(surface).enabled, "{surface:?} defaults on");
    }
    let enter = |surface| {
        settings
            .module(surface)
            .enter
            .as_ref()
            .unwrap()
            .animation_key
            .clone()
    };
    assert_eq!(enter(Surface::Servers), "slide");
    assert_eq!(enter(Surface::Channels), "slip");
    assert_eq!(enter(Surface::Messages), "slip");
    assert_eq!(enter(Surface::Layers), "scale");
    assert_eq!(enter(Surface::ContextMenu), "scale");
    assert_eq!(enter(Surface::Backdrop), "backdropSolid");
    assert_eq!(enter(Surface::Switch), "fade");
    assert!(settings.module(Surface::Servers).enhance_layout);
    assert_eq!(
        settings
            .module(Surface::Messages)
            .accordion
            .unwrap()
            .duration,
        200
    );
    assert_eq!(
        settings
            .module(Surface::MembersSidebar)
            .accordion
            .unwrap()
            .duration,
        400
    );
    assert!(settings.module(Surface::MembersSidebar).enter.is_none());

    assert_eq!(
        Surface::alias("switch"),
        &[
            Surface::Servers,
            Surface::Channels,
            Surface::Settings,
            Surface::Layers,
            Surface::Switch
        ]
    );
    assert_eq!(
        Surface::alias("reveal"),
        &[
            Surface::Popouts,
            Surface::Tooltips,
            Surface::ContextMenu,
            Surface::Messages,
            Surface::ChannelList,
            Surface::Modals
        ]
    );
    assert_eq!(
        Surface::alias("sidebars"),
        &[Surface::MembersSidebar, Surface::ThreadSidebar]
    );
    assert!(Surface::ContextMenu.in_alias("reveal"));
    assert!(Surface::Switch.in_alias("switch"));
    assert!(!Surface::ThreadSidebar.in_alias("switch"));
    assert!(!Surface::Servers.in_alias("reveal"));
    assert_eq!(Surface::from_key("modalsBackdrop"), Some(Surface::Backdrop));
    assert_eq!(Surface::from_key("nope"), None);

    let resolved = |surface, phase| resolve(&settings, surface, phase).unwrap();
    assert_eq!(
        resolved(Surface::Servers, Phase::Enter).config.duration,
        600
    );
    assert_eq!(
        resolved(Surface::Channels, Phase::Enter).config.duration,
        200
    );
    assert_eq!(
        resolved(Surface::Messages, Phase::Enter).config.duration,
        200
    );
    assert_eq!(
        resolved(Surface::ChannelList, Phase::Exit).config.duration,
        200
    );
    assert_eq!(resolved(Surface::Switch, Phase::Enter).config.duration, 400);
    assert_eq!(resolved(Surface::Modals, Phase::Enter).config.duration, 200);
    assert_eq!(
        resolved(Surface::ContextMenu, Phase::Enter).config.duration,
        200
    );
    assert_eq!(
        resolved(Surface::Backdrop, Phase::Enter).animation_key,
        "backdropSolid"
    );
    assert_eq!(
        resolved(Surface::Backdrop, Phase::Enter).config.duration,
        200
    );
    assert_eq!(
        resolve(&settings, Surface::MembersSidebar, Phase::Enter),
        None
    );
    assert_eq!(
        accordion(&settings, Surface::MembersSidebar)
            .unwrap()
            .duration,
        400
    );

    // Per-animation override clamping and preserved fields.
    let mut overridden = settings.clone();
    overridden.set_config(
        Surface::Servers,
        Phase::Enter,
        AnimationConfig {
            duration: 65_535,
            easing: Easing::Back { overshoot: 99.0 },
            variant: "bounce".into(),
            position: Position::Top,
            overflow: true,
            ..AnimationConfig::default()
        },
    );
    let resolved = resolve(&overridden, Surface::Servers, Phase::Enter).unwrap();
    assert_eq!(resolved.config.duration, MAX_ANIMATION_DURATION);
    assert_eq!(resolved.config.easing, Easing::Back { overshoot: 10.0 });
    assert_eq!(resolved.config.variant, "bounce");
    assert_eq!(resolved.config.position, Position::Top);
    assert!(resolved.config.overflow);

    // A disabled module resolves to nothing; its accordion is gone too.
    let mut disabled = settings.clone();
    disabled.modules.get_mut(&Surface::Servers).unwrap().enabled = false;
    assert_eq!(resolve(&disabled, Surface::Servers, Phase::Enter), None);
    assert_eq!(
        accordion(&disabled, Surface::Messages).unwrap().duration,
        200
    );

    // Base configs encode upstream's per-surface overrides.
    assert_eq!(
        base_config(Surface::Switch, Phase::Enter, "fade").duration,
        400
    );
    assert_eq!(
        base_config(Surface::Messages, Phase::Enter, "slide").duration,
        400
    );
    assert!(base_config(Surface::Messages, Phase::Enter, "slide").overflow);
    assert_eq!(
        base_config(Surface::Messages, Phase::Enter, "slide").direction,
        Direction::Rightwards
    );
    assert_eq!(
        base_config(Surface::Switch, Phase::Enter, "scale").easing,
        Easing::Bezier {
            mode: BezierMode::InOut,
            style: EasingStyle::Cubic
        }
    );
    assert_eq!(
        base_config(Surface::Channels, Phase::Enter, "drawer").duration,
        500
    );
    assert_eq!(
        base_config(Surface::Channels, Phase::Enter, "wave").duration,
        1000
    );
}

#[test]
fn embed_more_images_extensions_queries_and_badge_gating() {
    use extra_images::*;
    assert_eq!(EXTENSIONS.len(), 13);
    assert_eq!(
        EXTENSIONS,
        [
            "webp", "apng", "png", "jpe", "jfif", "jif", "jfi", "avif", "bmp", "dib", "rle", "ico",
            "cur"
        ]
    );
    for extension in EXTENSIONS {
        assert_eq!(
            preview_extension(&format!("file.{extension}")),
            Some(extension)
        );
        assert_eq!(
            preview_extension(&format!("FILE.{}", extension.to_ascii_uppercase())),
            Some(extension)
        );
    }
    assert_eq!(preview_extension("photo.JP2"), None);
    assert_eq!(preview_extension("photo.jpeg"), None);
    assert_eq!(preview_extension("no-extension"), None);
    assert_eq!(preview_extension("dir.bmp/file"), None);
    assert_eq!(preview_extension("file.bmp/"), None);
    // Query/fragment are stripped before matching, path extension wins.
    assert_eq!(
        preview_extension("https://cdn.test/a.png?format=bmp"),
        Some("png")
    );
    assert_eq!(preview_extension("scan.JFIF?download=1#page"), Some("jfif"));
    assert_eq!(preview_extension("icon.ico#top"), Some("ico"));
    assert!(is_extra_image("photo.avif"));
    assert!(!is_extra_image("photo.jpg"));
    assert_eq!(decodable_extension("AVIF"), cfg!(feature = "discord"));
    assert!(decodable_extension("png"));

    // Badge gating: off, or format indicator disabled.
    let _guard = extra_images::test_guard();
    set_enabled(false);
    assert_eq!(format_badge("photo.avif"), None);
    set_enabled(true);
    assert!(enable_format_extension());
    assert_eq!(format_badge("photo.avif").as_deref(), Some("AVIF"));
    assert_eq!(format_badge("icon.cur").as_deref(), Some("CUR"));
    assert_eq!(format_badge("photo.jpg"), None);
    set_enable_format_extension(false);
    assert_eq!(format_badge("photo.avif"), None);
    set_enable_format_extension(true);
    set_enabled(false);
}

#[test]
fn direct_file_download_gate_names_and_destinations() {
    use crate::direct_file_download::*;

    // Exact host allowlist, HTTPS only, hostname normalized/lowercased.
    assert!(is_allowed_link(
        "https://cdn.discordapp.com/attachments/1/2/file.png"
    ));
    assert!(is_allowed_link(
        "https://media.discordapp.net/files/a/b.mp4"
    ));
    assert!(is_allowed_link(
        "https://MEDIA.discordapp.net/files/a/b.png?ex=1"
    ));
    assert!(is_allowed_link("https://media.discordapp.net:443/a.png"));
    assert!(!is_allowed_link("http://media.discordapp.net/files/a.png"));
    assert!(!is_allowed_link(
        "https://cdn.discordapp.com.evil.example/x.png"
    ));
    assert!(!is_allowed_link("https://sub.cdn.discordapp.com/x.png"));
    assert!(!is_allowed_link("https://user@media.discordapp.net/x.png"));
    assert!(!is_allowed_link("https://media.discordapp.net:99999/x.png"));
    assert!(!is_allowed_link("not a url"));
    assert!(!is_allowed_link("javascript:alert(1)"));
    assert!(!is_allowed_link("ftp://media.discordapp.net/x.png"));

    assert!(is_allowed_host("CDN.DISCORDAPP.COM"));
    assert!(!is_allowed_host("cdn.discordapp.com.evil"));
    assert!(!is_allowed_host(""));
    assert_eq!(
        normalized_host("HTTPS://MEDIA.DISCORDAPP.NET/x.png").as_deref(),
        Some("media.discordapp.net")
    );
    assert_eq!(normalized_host("ftp://media.discordapp.net/x"), None);
    assert_eq!(normalized_host("https://user@media.discordapp.net/x"), None);

    assert!(should_download("https://media.discordapp.net/x.png", true));
    assert!(!should_download(
        "https://media.discordapp.net/x.png",
        false
    ));
    assert!(!should_download("http://media.discordapp.net/x.png", true));

    // Fallback: openable web URLs go to the browser; junk does not.
    assert_eq!(
        fallback_url("https://example.com/a.png"),
        Some("https://example.com/a.png")
    );
    assert_eq!(
        fallback_url("https://media.discordapp.net/a.png"),
        Some("https://media.discordapp.net/a.png")
    );
    assert_eq!(fallback_url("javascript:alert(1)"), None);
    assert_eq!(fallback_url("not a url"), None);

    // Filenames: last path segment, percent-decoded, no traversal.
    assert_eq!(
        file_name("https://media.discordapp.net/files/1/2/clip.mp4"),
        "clip.mp4"
    );
    assert_eq!(
        file_name("https://media.discordapp.net/files/a/b.png?ex=1#frag"),
        "b.png"
    );
    assert_eq!(
        file_name("https://media.discordapp.net/files/caf%C3%A9.png"),
        "café.png"
    );
    assert_eq!(file_name("https://media.discordapp.net/files/"), "file");
    assert_eq!(file_name("not a url"), "file");
    assert_eq!(
        file_name("https://media.discordapp.net/files/%2F..%2Fsecret.png"),
        "secret.png"
    );
    assert_eq!(safe_file_name("../../etc/passwd"), "passwd");
    assert_eq!(safe_file_name("..\\..\\win.ini"), "win.ini");
    assert_eq!(safe_file_name(" .hidden "), "hidden");
    assert_eq!(safe_file_name("a/b c.png"), "b c.png");
    assert_eq!(safe_file_name("name\u{200B}.png"), "name.png");
    assert_eq!(safe_file_name(""), "file");

    // Content-Disposition: RFC 5987 wins, plain fallback works, junk is None.
    assert_eq!(
        disposition_name("attachment; filename=\"a b.png\"").as_deref(),
        Some("a b.png")
    );
    assert_eq!(
        disposition_name("attachment; filename*=UTF-8''caf%C3%A9.png").as_deref(),
        Some("café.png")
    );
    assert_eq!(
        disposition_name("attachment; filename=old.png; filename*=UTF-8''new.png").as_deref(),
        Some("new.png")
    );
    assert_eq!(disposition_name("inline"), None);

    // Collision-free destinations split the extension, not the whole name.
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        numbered_destination(dir.path(), "photo.png", 0),
        dir.path().join("photo.png")
    );
    assert_eq!(
        numbered_destination(dir.path(), "photo.png", 1),
        dir.path().join("photo (1).png")
    );
    assert_eq!(
        numbered_destination(dir.path(), "archive.tar.gz", 2),
        dir.path().join("archive.tar (2).gz")
    );
    assert_eq!(
        numbered_destination(dir.path(), "noext", 3),
        dir.path().join("noext (3)")
    );
    assert_eq!(
        numbered_destination(dir.path(), ".hidden", 1),
        dir.path().join(".hidden (1)")
    );

    std::fs::write(dir.path().join("photo.png"), b"old").unwrap();
    assert_eq!(
        destination_path(dir.path(), "photo.png"),
        dir.path().join("photo (1).png")
    );
    std::fs::write(dir.path().join("photo (1).png"), b"").unwrap();
    assert_eq!(
        destination_path(dir.path(), "photo.png"),
        dir.path().join("photo (2).png")
    );
}
