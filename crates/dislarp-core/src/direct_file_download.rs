//! Direct File Download: Discord CDN links that download directly instead of
//! opening in a browser.
//!
//! Faithful to Vencord's `directFileDownload.desktop`: only HTTPS links on the
//! exact hosts `cdn.discordapp.com` and `media.discordapp.net` (WHATWG-style
//! lowercased hostnames) are downloaded. Everything else, and any failure
//! while downloading an allowed link, falls back to opening the URL with the
//! system's browser/handler. Unlike Vencord, which hands the URL to Electron's
//! `downloadURL`, Dislarp streams the response straight into the desktop's
//! Downloads folder with a collision-free filename, with no Save dialog, no
//! full-file memory buffer and no 100 MiB cap.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use crate::links;

/// The hosts whose files the Direct File Download plugin saves instead of
/// opening in the browser. Matched exactly against the URL's normalised
/// hostname (no subdomains).
pub const ALLOWED_HOSTS: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];

/// A minimal WHATWG-style parse of the scheme and host: the hostname is
/// lowercased, the scheme is case-insensitive, and malformed authorities,
/// userinfo, backslashes and whitespace are rejected (the same safety posture
/// as [`links::openable`]).
struct ParsedLink {
    secure: bool,
    host: String,
}

fn parse_link(link: &str) -> Option<ParsedLink> {
    let trimmed = link.trim_matches(|c: char| c.is_ascii_control() || c == ' ');
    if trimmed.is_empty() {
        return None;
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || links::hidden(c))
    {
        return None;
    }
    let (scheme, rest) = trimmed.split_once("://")?;
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    let secure = if scheme.eq_ignore_ascii_case("https") {
        true
    } else if scheme.eq_ignore_ascii_case("http") {
        false
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return None;
    }
    let host = if let Some((host, port)) = authority.rsplit_once(':') {
        if host.is_empty() || host.contains(':') || port.is_empty() {
            return None;
        }
        if port.parse::<u16>().is_err() {
            return None;
        }
        host
    } else {
        if authority.contains(':') {
            return None;
        }
        authority
    };
    if host.is_empty() {
        return None;
    }
    Some(ParsedLink {
        secure,
        host: host.to_lowercase(),
    })
}

/// Whether `host` is one of the allowed hosts, compared case-insensitively
/// against the exact names (no subdomains, no trailing dot).
pub fn is_allowed_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    ALLOWED_HOSTS.contains(&host.as_str())
}

/// The normalised lowercase hostname of an http(s) URL, as WHATWG `URL`
/// would expose it in `hostname`; `None` for a malformed or non-web URL.
pub fn normalized_host(link: &str) -> Option<String> {
    parse_link(link).map(|parsed| parsed.host)
}

/// Whether `link` is an HTTPS link on one of the exact allowed hosts.
pub fn is_allowed_link(link: &str) -> bool {
    parse_link(link).is_some_and(|parsed| parsed.secure && is_allowed_host(&parsed.host))
}

/// Whether clicking `link` downloads it instead of opening it in the
/// browser, with the Direct File Download plugin enabled.
pub fn should_download(link: &str, plugin_enabled: bool) -> bool {
    plugin_enabled && is_allowed_link(link)
}

/// The URL to hand to the system browser/handler when direct download is not
/// possible or fails (matching Vencord's `saveAttachment(...).catch(openExternal)`
/// fallback). Only web addresses Dislarp opens are returned.
pub fn fallback_url(link: &str) -> Option<&str> {
    if links::openable(link) {
        Some(link)
    } else {
        None
    }
}

/// The name `link`'s path ends in, percent-decoded and stripped to a safe
/// single filename; `"file"` when it has none.
pub fn file_name(link: &str) -> String {
    let Some((_, rest)) = link.split_once("://") else {
        return "file".to_owned();
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let after = &rest[authority_end..];
    let path = after.split(['?', '#']).next().unwrap_or_default();
    let raw = path.rsplit('/').next().unwrap_or_default();
    if raw.is_empty() || !path.starts_with('/') {
        "file".to_owned()
    } else {
        safe_file_name(&percent_decode_path(raw))
    }
}

/// Percent-decode a URL path segment as UTF-8; `+` stays a literal plus (form
/// encoding does not apply to paths).
fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' && at + 2 < bytes.len() {
            let hex = |byte: u8| -> Option<u8> {
                match byte {
                    b'0'..=b'9' => Some(byte - b'0'),
                    b'a'..=b'f' => Some(byte - b'a' + 10),
                    b'A'..=b'F' => Some(byte - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(high), Some(low)) = (hex(bytes[at + 1]), hex(bytes[at + 2])) {
                decoded.push((high << 4) | low);
                at += 3;
                continue;
            }
        }
        decoded.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// Strip a filename to one safe path component: no folders, control or
/// hidden-direction characters, and no leading dots or spaces.
pub fn safe_file_name(name: &str) -> String {
    let last = name.replace(['/', '\\'], "/");
    let last = last.rsplit('/').next().unwrap_or_default();
    let cleaned: String = last
        .chars()
        .filter(|&c| !c.is_control() && !links::hidden(c) && !matches!(c, '/' | '\\'))
        .collect();
    let cleaned = cleaned.trim_start_matches(['.', ' ']).trim_end();
    if cleaned.is_empty() {
        "file".to_owned()
    } else {
        cleaned.to_owned()
    }
}

/// A filename from a `Content-Disposition` header, preferring RFC 5987
/// `filename*=UTF-8''...` and falling back to quoted/unquoted `filename=`.
/// The result is passed through [`safe_file_name`].
pub fn disposition_name(header: &str) -> Option<String> {
    // Parameters are `;`-separated, but a `;` inside a quoted filename is
    // part of the name; split only outside quotes.
    let mut parameters = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;
    let mut after_type = false;
    for character in header.chars() {
        if !after_type {
            if character == ';' {
                after_type = true;
            }
            continue;
        }
        match character {
            '\\' if quoted && !escaped => {
                escaped = true;
                current.push(character);
            }
            '"' if !escaped => {
                quoted = !quoted;
                current.push(character);
            }
            ';' if !quoted => {
                parameters.push(std::mem::take(&mut current));
            }
            _ => {
                escaped = false;
                current.push(character);
            }
        }
    }
    if !current.trim().is_empty() {
        parameters.push(current);
    }
    let mut plain = None;
    for part in parameters {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        let value = value.trim();
        if key.trim().eq_ignore_ascii_case("filename*") {
            let decoded = value
                .split_once('\'')
                .map(|x| x.1)
                .and_then(|rest| rest.split_once('\'').map(|(_, encoded)| encoded))
                .unwrap_or(value);
            let decoded = percent_decode_path(decoded.trim_matches('"'));
            if !decoded.is_empty() {
                return Some(safe_file_name(&decoded));
            }
        } else if key.trim().eq_ignore_ascii_case("filename") && plain.is_none() {
            let unquoted = if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
                value[1..value.len() - 1]
                    .replace("\\\"", "\"")
                    .replace("\\\\", "\\")
            } else {
                value.to_owned()
            };
            if !unquoted.is_empty() {
                plain = Some(safe_file_name(&unquoted));
            }
        }
    }
    plain
}

/// The desktop's Downloads directory, the counterpart of Electron's
/// `app.getPath("downloads")`.
pub fn downloads_directory() -> Option<PathBuf> {
    if let Some(dir) =
        directories::UserDirs::new().and_then(|dirs| dirs.download_dir().map(PathBuf::from))
    {
        return Some(dir);
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Downloads"))
}

/// The `attempt`-th collision-avoiding destination (`name`, `name (1)`, ...)
/// in `dir`. Splits the extension so `photo.png` becomes `photo (1).png`.
pub fn numbered_destination(dir: &Path, name: &str, attempt: usize) -> PathBuf {
    if attempt == 0 {
        return dir.join(name);
    }
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && !extension.is_empty() => {
            dir.join(format!("{stem} ({attempt}).{extension}"))
        }
        _ => dir.join(format!("{name} ({attempt})")),
    }
}

/// The first free destination in `dir` for `name`.
pub fn destination_path(dir: &Path, name: &str) -> PathBuf {
    let name = safe_file_name(name);
    let mut attempt = 0;
    loop {
        let candidate = numbered_destination(dir, &name, attempt);
        if !candidate.exists() {
            return candidate;
        }
        attempt += 1;
    }
}

fn client() -> Result<reqwest::Client, String> {
    static CLIENT: std::sync::OnceLock<Result<reqwest::Client, String>> =
        std::sync::OnceLock::new();
    CLIENT
        .get_or_init(|| {
            rustls::crypto::aws_lc_rs::default_provider()
                .install_default()
                .ok();
            reqwest::Client::builder()
                .user_agent(concat!("Dislarp/", env!("CARGO_PKG_VERSION")))
                .https_only(true)
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    if attempt.previous().len() >= 5 {
                        return attempt.stop();
                    }
                    let url = attempt.url();
                    let allowed = parse_link(url.as_str())
                        .is_some_and(|parsed| parsed.secure && is_allowed_host(&parsed.host));
                    if allowed {
                        attempt.follow()
                    } else {
                        attempt.stop()
                    }
                }))
                .connect_timeout(Duration::from_secs(20))
                .read_timeout(Duration::from_secs(60))
                .build()
                .map_err(|error| format!("could not prepare the download: {error}"))
        })
        .clone()
}

async fn create_unique(dir: &Path, name: &str) -> Result<(PathBuf, tokio::fs::File), String> {
    for attempt in 0..10_000 {
        let candidate = numbered_destination(dir, name, attempt);
        match tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
            .await
        {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("could not create {}: {error}", candidate.display())),
        }
    }
    Err("could not find a free filename in Downloads".into())
}

/// Streams an allowed Discord CDN URL into the desktop's Downloads directory,
/// returning the file's path. No dialog, no full-file buffer and no size cap.
/// Any error is the caller's signal to fall back to [`fallback_url`].
pub async fn download_to_downloads(url: &str) -> Result<PathBuf, String> {
    use tokio::io::AsyncWriteExt;

    if !is_allowed_link(url) {
        return Err("not an allowed HTTPS Discord CDN link".into());
    }
    let dir = downloads_directory().ok_or_else(|| "no Downloads directory found".to_owned())?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|error| format!("could not open Downloads: {error}"))?;
    let client = client()?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("download failed: {}", error.without_url()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("Discord answered {status}"));
    }
    let name = response
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .and_then(disposition_name)
        .unwrap_or_else(|| file_name(url));
    let name = safe_file_name(&name);
    let (path, mut file) = create_unique(&dir, &name).await?;
    let result: Result<(), String> = async {
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("download stopped: {}", error.without_url()))?
        {
            file.write_all(&chunk)
                .await
                .map_err(|error| format!("could not save the file: {error}"))?;
        }
        file.flush()
            .await
            .map_err(|error| format!("could not save the file: {error}"))
    }
    .await;
    match result {
        Ok(()) => Ok(path),
        Err(error) => {
            drop(file);
            let _ = tokio::fs::remove_file(&path).await;
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_hosts_are_discord_cdns() {
        assert_eq!(
            ALLOWED_HOSTS,
            ["cdn.discordapp.com", "media.discordapp.net"]
        );
        assert!(is_allowed_host("cdn.discordapp.com"));
        assert!(is_allowed_host("media.discordapp.net"));
        assert!(is_allowed_host("CDN.DISCORDAPP.COM"));
        assert!(is_allowed_host("Media.DiscordApp.Net"));
        assert!(!is_allowed_host("example.com"));
        assert!(!is_allowed_host("images-ext-1.discordapp.net"));
        assert!(!is_allowed_host("cdn.discordapp.com.evil.example"));
        assert!(!is_allowed_host("cdn.discordapp.com."));
        assert!(!is_allowed_host(""));
    }

    #[test]
    fn allowed_link_is_https_only_and_normalises_scheme_and_host() {
        for allowed in [
            "https://cdn.discordapp.com/attachments/1/2/file.png",
            "https://media.discordapp.net/files/voice.ogg",
            "https://CDN.DISCORDAPP.COM/attachments/1/2/file.png",
            "HTTPS://Media.DiscordApp.Net/files/voice.ogg",
            "https://cdn.discordapp.com:443/attachments/1/2/file.png",
            "https://cdn.discordapp.com:8443/attachments/1/2/file.png",
            "https://cdn.discordapp.com",
            "https://cdn.discordapp.com/x?ex=1#frag",
        ] {
            assert!(is_allowed_link(allowed), "{allowed}");
        }
        // The original native helper strictly checks `protocol === "https:"`.
        for rejected in [
            "http://media.discordapp.net/files/voice.ogg",
            "http://cdn.discordapp.com/attachments/1/2/file.png",
            "HTTP://MEDIA.DISCORDAPP.NET/files/voice.ogg",
            "ftp://cdn.discordapp.com/file",
            "file:///etc/hosts",
            "https://example.com/a.png",
            "https://images-ext-1.discordapp.net/a.png",
            "https://cdn.discordapp.com.evil.example/a.png",
            "https://cdn.discordapp.com./a.png",
            "https://cdn.discordapp.com@evil.example/a.png",
            "https://user:pass@cdn.discordapp.com/a.png",
            "https://cdn.discordapp.com:notaport/a.png",
            "https://cdn.discordapp.com:/a.png",
            "https:///a.png",
            "https://",
            "not a link",
            "https://cdn.discordapp.com\\@evil.example/a.png",
        ] {
            assert!(!is_allowed_link(rejected), "{rejected}");
        }
    }

    #[test]
    fn normalized_host_is_whatwg_lowercase() {
        assert_eq!(
            normalized_host("https://CDN.DiscordApp.com:8443/x").as_deref(),
            Some("cdn.discordapp.com")
        );
        assert_eq!(
            normalized_host("http://MEDIA.discordapp.net/x").as_deref(),
            Some("media.discordapp.net")
        );
        assert_eq!(normalized_host("not a link"), None);
        assert_eq!(normalized_host("file:///etc/hosts"), None);
        assert_eq!(normalized_host("https://user@cdn.discordapp.com/x"), None);
    }

    #[test]
    fn should_download_needs_the_plugin_enabled() {
        let link = "https://cdn.discordapp.com/attachments/1/2/file.png";
        assert!(should_download(link, true));
        assert!(!should_download(link, false));
        assert!(!should_download("https://example.com/a", true));
        assert!(!should_download(
            "http://cdn.discordapp.com/attachments/1/2/file.png",
            true
        ));
    }

    #[test]
    fn failures_and_disallowed_links_have_a_browser_fallback() {
        let allowed = "https://cdn.discordapp.com/attachments/1/2/file.png";
        assert_eq!(fallback_url(allowed), Some(allowed));
        let http = "http://cdn.discordapp.com/attachments/1/2/file.png";
        assert_eq!(fallback_url(http), Some(http));
        let other = "https://example.com/file";
        assert_eq!(fallback_url(other), Some(other));
        assert_eq!(fallback_url("not a link"), None);
        assert_eq!(fallback_url("file:///etc/hosts"), None);
        assert_eq!(fallback_url("javascript:alert(1)"), None);
        assert_eq!(fallback_url("https://***@evil.example/"), None);
        assert_eq!(
            fallback_url("https://evil.example/\u{202e}moc.drocsid"),
            None
        );
    }

    #[test]
    fn download_rejects_disallowed_links_before_network() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let result = runtime.block_on(download_to_downloads(
            "http://cdn.discordapp.com/a/file.png",
        ));
        assert!(result.is_err());
        let result = runtime.block_on(download_to_downloads("https://example.com/file"));
        assert!(result.is_err());
    }

    #[test]
    fn names_the_file_from_the_links_path_safely() {
        assert_eq!(
            file_name("https://cdn.discordapp.com/attachments/1/2/file.png"),
            "file.png"
        );
        assert_eq!(
            file_name("https://cdn.discordapp.com/attachments/1/2/file.zip?ex=1&is=2#top"),
            "file.zip"
        );
        assert_eq!(
            file_name("https://cdn.discordapp.com/files/voice.ogg#top"),
            "voice.ogg"
        );
        assert_eq!(
            file_name("https://cdn.discordapp.com/files/my%20file%20(1).png"),
            "my file (1).png"
        );
        assert_eq!(
            file_name("https://cdn.discordapp.com/files/..%2F..%2Fetc%2Fpasswd"),
            "passwd"
        );
        assert_eq!(
            file_name("https://cdn.discordapp.com/files/.hidden"),
            "hidden"
        );
        assert_eq!(
            file_name("https://cdn.discordapp.com/files/cat%E2%80%AEgnp.exe"),
            "catgnp.exe"
        );
        assert_eq!(
            file_name("https://cdn.discordapp.com/attachments/1/2/"),
            "file"
        );
        assert_eq!(file_name("https://cdn.discordapp.com"), "file");
        assert_eq!(
            file_name("https://cdn.discordapp.com/files/a+b.txt"),
            "a+b.txt"
        );
    }

    #[test]
    fn content_disposition_names_are_parsed_and_sanitised() {
        assert_eq!(
            disposition_name("attachment; filename=\"report.pdf\"").as_deref(),
            Some("report.pdf")
        );
        assert_eq!(
            disposition_name("attachment; filename=report.pdf").as_deref(),
            Some("report.pdf")
        );
        assert_eq!(
            disposition_name(
                "attachment; filename=\"fallback.txt\"; filename*=UTF-8''%E2%9C%93%20file.txt"
            )
            .as_deref(),
            Some("✓ file.txt")
        );
        assert_eq!(
            disposition_name("attachment; filename=\"../../etc/passwd\"").as_deref(),
            Some("passwd")
        );
        assert_eq!(
            disposition_name("inline; filename=\"cat\u{202e}gnp.exe\""),
            Some("catgnp.exe".to_owned())
        );
        assert_eq!(disposition_name("attachment"), None);
    }

    #[test]
    fn destination_names_avoid_collisions() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        assert_eq!(destination_path(dir, "photo.png"), dir.join("photo.png"));
        std::fs::write(dir.join("photo.png"), b"x").unwrap();
        assert_eq!(
            destination_path(dir, "photo.png"),
            dir.join("photo (1).png")
        );
        std::fs::write(dir.join("photo (1).png"), b"x").unwrap();
        assert_eq!(
            destination_path(dir, "photo.png"),
            dir.join("photo (2).png")
        );
        assert_eq!(destination_path(dir, "notes"), dir.join("notes"));
        std::fs::write(dir.join("notes"), b"x").unwrap();
        assert_eq!(destination_path(dir, "notes"), dir.join("notes (1)"));
        assert_eq!(
            numbered_destination(dir, "archive.tar.gz", 3),
            dir.join("archive.tar (3).gz")
        );
        assert_eq!(
            destination_path(dir, "../../etc/passwd"),
            dir.join("passwd")
        );
        // Names with no extension, empty extensions and dotfiles keep the
        // suffix in brackets.
        assert_eq!(numbered_destination(dir, "photo", 2), dir.join("photo (2)"));
        assert_eq!(
            numbered_destination(dir, ".hidden", 1),
            dir.join(".hidden (1)")
        );
        assert_eq!(numbered_destination(dir, "file.", 1), dir.join("file. (1)"));
        assert_eq!(numbered_destination(dir, "a.b.c", 1), dir.join("a.b (1).c"));
        assert_eq!(destination_path(dir, ""), dir.join("file"));
        assert_eq!(destination_path(dir, "   "), dir.join("file"));
    }

    #[test]
    fn safe_file_names_drop_paths_controls_and_hidden_characters() {
        for (input, expected) in [
            ("photo.png", "photo.png"),
            ("../../etc/passwd", "passwd"),
            ("..\\..\\windows\\system32\\cmd.exe", "cmd.exe"),
            ("a/b/c", "c"),
            ("folder/", "file"),
            ("cat\u{202e}gnp.exe", "catgnp.exe"),
            ("a\u{200b}b.txt", "ab.txt"),
            ("bad\u{0007}name.txt", "badname.txt"),
            (".hidden", "hidden"),
            ("..hidden", "hidden"),
            ("   spaced.txt   ", "spaced.txt"),
            ("...", "file"),
            ("", "file"),
            ("\"quoted\".txt", "\"quoted\".txt"),
        ] {
            assert_eq!(safe_file_name(input), expected, "{input:?}");
        }
    }

    #[test]
    fn link_parsing_trims_and_rejects_unsafe_or_non_web_forms() {
        for allowed in [
            " https://cdn.discordapp.com/x ",
            "\u{0000}https://cdn.discordapp.com/x\u{0001}",
            "https://cdn.discordapp.com:0/x",
        ] {
            assert!(is_allowed_link(allowed), "{allowed:?}");
        }
        for rejected in [
            "https://cdn.discordapp.com /x",
            "https://cdn.discordapp.com\t/x",
            "https://cdn\u{200b}.discordapp.com/x",
            "https://cdn.discordapp.com/a\u{202e}b.png",
            "https://cdn.discordapp.com/a\nb.png",
            "https://cdn.discordapp.com\\@evil.example/x",
            "ht_tp://cdn.discordapp.com/x",
            "https:cdn.discordapp.com/x",
            "https://[::1]:443/x",
            "https://cdn.discordapp.com:65536/x",
            "https:///x",
        ] {
            assert!(!is_allowed_link(rejected), "{rejected:?}");
            assert_eq!(normalized_host(rejected), None, "{rejected:?}");
        }
        assert_eq!(
            normalized_host(" \u{0000}HTTPS://CDN.DiscordApp.COM:443/x ").as_deref(),
            Some("cdn.discordapp.com")
        );
        assert_eq!(
            normalized_host("HTTP://MEDIA.DISCORDAPP.NET:80/x").as_deref(),
            Some("media.discordapp.net")
        );
    }

    #[test]
    fn content_disposition_handles_quoted_semicolons_and_star_precedence() {
        assert_eq!(
            disposition_name("attachment; filename=\"a;b.txt\"").as_deref(),
            Some("a;b.txt")
        );
        assert_eq!(
            disposition_name("attachment; filename=\"say \\\"hi\\\".txt\"").as_deref(),
            Some("say \"hi\".txt")
        );
        assert_eq!(
            disposition_name("ATTACHMENT; FILENAME*=UTF-8''hello%20world.txt").as_deref(),
            Some("hello world.txt")
        );
        assert_eq!(
            disposition_name("attachment; filename*=UTF-8'en'%E2%9C%93.txt").as_deref(),
            Some("✓.txt")
        );
        assert_eq!(
            disposition_name("attachment; filename=\"\"; filename*=UTF-8''real.txt").as_deref(),
            Some("real.txt")
        );
        assert_eq!(
            disposition_name("attachment; filename=\"fallback.txt\"; filename*=UTF-8''").as_deref(),
            Some("fallback.txt")
        );
        assert_eq!(
            disposition_name("attachment; filename=../dir/a+b.txt").as_deref(),
            Some("a+b.txt")
        );
        assert_eq!(disposition_name("attachment; filename=\"\""), None);
        assert_eq!(disposition_name("filename=\"x.txt\""), None);
    }

    #[test]
    fn file_names_cover_odd_paths_and_query_placement() {
        for (link, expected) in [
            ("https://cdn.discordapp.com?next=/a.png", "file"),
            ("https://cdn.discordapp.com/files/a%2Fb.txt", "b.txt"),
            (
                "https://cdn.discordapp.com/files/%2e%2e%2fsecret.txt",
                "secret.txt",
            ),
            (
                "https://cdn.discordapp.com/files/name%ZZ.txt",
                "name%ZZ.txt",
            ),
            ("https://cdn.discordapp.com/files/name%", "name%"),
            ("https://cdn.discordapp.com/files/..", "file"),
            ("https://cdn.discordapp.com/files/...", "file"),
            ("https://cdn.discordapp.com/files/%00.png", "png"),
            ("no-scheme/file.png", "file"),
            ("file:///etc/passwd", "passwd"),
        ] {
            assert_eq!(file_name(link), expected, "{link}");
        }
    }

    #[test]
    fn create_unique_skips_existing_files_without_overwriting() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        std::fs::write(dir.join("file.png"), b"first").unwrap();
        std::fs::write(dir.join("file (1).png"), b"second").unwrap();
        let (path, _file) = runtime.block_on(create_unique(dir, "file.png")).unwrap();
        assert_eq!(path, dir.join("file (2).png"));
        assert_eq!(std::fs::read(dir.join("file.png")).unwrap(), b"first");
        assert_eq!(std::fs::read(dir.join("file (1).png")).unwrap(), b"second");
        // A second call takes the next free slot again.
        let (next, _file) = runtime.block_on(create_unique(dir, "file.png")).unwrap();
        assert_eq!(next, dir.join("file (3).png"));
        assert_eq!(std::fs::read(&path).unwrap(), b"");
    }
}
