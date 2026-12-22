//! Direct File Download: which links are files on Discord's CDN hosts.
//!
//! Upstream's DirectFileDownload plugin allows only
//! `cdn.discordapp.com` and `media.discordapp.net`, and treats a clicked
//! link to one of those hosts as a download, not as a link to open in the
//! browser. This module decides which links those are, so the window can
//! act on them when the plugin is enabled.

use crate::links;

/// The hosts whose files the Direct File Download plugin saves instead of
/// opening in the browser.
pub const ALLOWED_HOSTS: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];

/// Whether `host` is one of the allowed hosts.
pub fn is_allowed_host(host: &str) -> bool {
    ALLOWED_HOSTS.contains(&host)
}

/// Whether `link` is a web address on an allowed host: an openable link
/// (only web pages open) whose host is one of [`ALLOWED_HOSTS`].
pub fn is_allowed_link(link: &str) -> bool {
    links::openable(link) && is_allowed_host(links::host(link))
}

/// Whether clicking `link` downloads it instead of opening it in the
/// browser, with the Direct File Download plugin enabled.
pub fn should_download(link: &str, plugin_enabled: bool) -> bool {
    plugin_enabled && is_allowed_link(link)
}

/// The name `link`'s path ends in, for the Save dialog; `"file"` when it
/// has none. A filename with a query or fragment is cut at the `?` or `#`.
pub fn file_name(link: &str) -> &str {
    let rest = link.split_once("://").map_or(link, |(_, rest)| rest);
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let name = path.rsplit('/').next().unwrap_or_default();
    if name.is_empty() || !path.contains('/') {
        "file"
    } else {
        name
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
    }

    #[test]
    fn host_is_allowed_only_for_the_allowed_hosts() {
        assert!(is_allowed_host("cdn.discordapp.com"));
        assert!(is_allowed_host("media.discordapp.net"));
        assert!(!is_allowed_host("example.com"));
        assert!(!is_allowed_host(""));
    }

    #[test]
    fn allowed_link_is_a_cdn_file_link() {
        assert!(is_allowed_link(
            "https://cdn.discordapp.com/attachments/1/2/file.png"
        ));
        assert!(is_allowed_link(
            "http://media.discordapp.net/files/voice.ogg"
        ));
    }

    #[test]
    fn other_links_are_not_allowed() {
        assert!(!is_allowed_link("https://example.com/a.png"));
        assert!(!is_allowed_link("not a link"));
        assert!(!is_allowed_link("file:///etc/hosts"));
    }

    #[test]
    fn should_download_needs_the_plugin_enabled() {
        let link = "https://cdn.discordapp.com/attachments/1/2/file.png";
        assert!(should_download(link, true));
        assert!(!should_download(link, false));
        assert!(!should_download("https://example.com/a", true));
    }

    #[test]
    fn names_the_file_from_the_links_path() {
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
            file_name("https://cdn.discordapp.com/attachments/1/2/"),
            "file"
        );
        assert_eq!(file_name("https://cdn.discordapp.com"), "file");
    }
}
