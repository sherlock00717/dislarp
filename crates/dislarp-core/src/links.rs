//! Web addresses in message text become links the reader can click.
use std::borrow::Cow;
use std::fmt::Write as _;
use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

/// What a masked link leads to instead of its address: a click asks before
/// opening the address that follows.
pub const LEAVE: &str = "dislarp:leave/";

/// Turns bare web addresses in Markdown into links, leaving code, existing
/// links and HTML alone.
pub fn linkify(markdown: &str) -> String {
    let skipped = code_ranges(markdown);
    let mut linked = String::with_capacity(markdown.len() + 16);
    let mut copied = 0;
    for url in addresses(markdown) {
        if skipped
            .iter()
            .any(|skip| skip.start < url.end && url.start < skip.end)
        {
            continue;
        }
        linked.push_str(&markdown[copied..url.start]);
        linked.push('<');
        linked.push_str(&markdown[url.clone()]);
        linked.push('>');
        copied = url.end;
    }
    linked.push_str(&markdown[copied..]);
    linked
}

/// The ranges of `text` that are code: inline code spans and code blocks,
/// HTML. URLs inside them are left alone by callers that skip code.
fn code_ranges(text: &str) -> Vec<Range<usize>> {
    let mut skipped: Vec<Range<usize>> = Vec::new();
    for (event, range) in Parser::new_ext(text, Options::ENABLE_STRIKETHROUGH).into_offset_iter() {
        match event {
            Event::Start(
                Tag::Link { .. } | Tag::Image { .. } | Tag::CodeBlock(_) | Tag::HtmlBlock,
            )
            | Event::Code(_)
            | Event::Html(_)
            | Event::InlineHtml(_) => skipped.push(range),
            _ => {}
        }
    }
    skipped
}

/// The http(s) URL ranges in `text`, as `(start, end)`, that are not inside
/// code spans or code blocks.
pub fn urls_outside_code(text: &str) -> Vec<(usize, usize)> {
    let skipped = code_ranges(text);
    addresses(text)
        .into_iter()
        .filter(|url| {
            let start = url.start;
            let end = url.end;
            !skipped
                .iter()
                .any(|skip| skip.start < end && start < skip.end)
        })
        .map(|url| (url.start, url.end))
        .collect()
}

/// Markdown with the HTML in it escaped, so it shows as typed rather than
/// styling the text around it.
pub fn escape_html(markdown: &str) -> Cow<'_, str> {
    let mut html = Parser::new_ext(markdown, Options::ENABLE_STRIKETHROUGH)
        .into_offset_iter()
        .filter(|(event, _)| matches!(event, Event::Html(_) | Event::InlineHtml(_)))
        .peekable();
    if html.peek().is_none() {
        return Cow::Borrowed(markdown);
    }
    let mut escaped = String::with_capacity(markdown.len() + 16);
    let mut copied = 0;
    for (_, range) in html {
        for (at, _) in markdown[range.clone()].match_indices('<') {
            let at = range.start + at;
            if at >= copied {
                escaped.push_str(&markdown[copied..at]);
                escaped.push('\\');
                copied = at;
            }
        }
    }
    escaped.push_str(&markdown[copied..]);
    Cow::Owned(escaped)
}

/// Markdown whose links show other text than where they go, such as
/// `[discord.com](https://evil.example)`, leading to [`LEAVE`] and the
/// address instead, so a click asks before going there.
pub fn mark_masked(markdown: &str) -> Cow<'_, str> {
    struct Link {
        start: usize,
        // Where the text between the brackets ends.
        text_end: usize,
        text: String,
        dest: String,
    }
    let mut marked = String::new();
    let mut copied = 0;
    let mut link: Option<Link> = None;
    for (event, range) in
        Parser::new_ext(markdown, Options::ENABLE_STRIKETHROUGH).into_offset_iter()
    {
        match event {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) if !matches!(link_type, LinkType::Autolink | LinkType::Email)
                && openable(&dest_url) =>
            {
                link = Some(Link {
                    start: range.start,
                    text_end: range.start + 1,
                    text: String::new(),
                    dest: dest_url.into_string(),
                });
            }
            Event::End(TagEnd::Link) => {
                let Some(link) = link.take() else { continue };
                if shows(&link.text, &link.dest) || !markdown[link.start..].starts_with('[') {
                    continue;
                }
                marked.push_str(&markdown[copied..link.start]);
                marked.push_str(&markdown[link.start..link.text_end]);
                marked.push_str("](<");
                marked.push_str(LEAVE);
                for character in link.dest.chars() {
                    match character {
                        '<' | '>' | '\\' | ' ' => {
                            let _ = write!(marked, "%{:02X}", character as u32);
                        }
                        character => marked.push(character),
                    }
                }
                marked.push_str(">)");
                copied = range.end;
            }
            event => {
                if let Some(link) = link.as_mut() {
                    if let Event::Text(text) | Event::Code(text) = event {
                        link.text.push_str(&text);
                    }
                    link.text_end = link.text_end.max(range.end);
                }
            }
        }
    }
    if copied == 0 {
        return Cow::Borrowed(markdown);
    }
    marked.push_str(&markdown[copied..]);
    Cow::Owned(marked)
}

/// Whether a link's text is its address, with or without the scheme or a
/// trailing slash.
fn shows(text: &str, dest: &str) -> bool {
    let bare = |link: &str| {
        let link = link.trim().trim_end_matches('/');
        let lower = link.to_ascii_lowercase();
        let scheme = ["https://", "http://"]
            .into_iter()
            .find(|scheme| lower.starts_with(scheme))
            .map_or(0, str::len);
        link[scheme..].to_ascii_lowercase()
    };
    bare(text) == bare(dest)
}

/// The address a masked link from [`mark_masked`] goes to, when it's one
/// Dislarp opens.
pub fn masked(link: &str) -> Option<&str> {
    link.strip_prefix(LEAVE).filter(|link| openable(link))
}

/// A web address's host, as `example.com` in `https://user@example.com:8/a`.
pub fn host(link: &str) -> &str {
    let rest = link.split_once("://").map_or(link, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    // Without its port; an IPv6 address keeps its brackets and colons.
    match host.rsplit_once(':') {
        Some((name, port))
            if port.bytes().all(|byte| byte.is_ascii_digit())
                && (!name.starts_with('[') || name.ends_with(']')) =>
        {
            name
        }
        _ => host,
    }
}

/// Plain text as Markdown with its web addresses as links, or `None`
/// without any.
pub fn plain_with_links(text: &str) -> Option<String> {
    let urls = addresses(text);
    if urls.is_empty() {
        return None;
    }
    let mut linked = String::with_capacity(text.len() + 16);
    let mut copied = 0;
    for url in urls {
        escape(&text[copied..url.start], &mut linked);
        linked.push('<');
        linked.push_str(&text[url.clone()]);
        linked.push('>');
        copied = url.end;
    }
    escape(&text[copied..], &mut linked);
    Some(linked)
}

/// Whether Dislarp opens a clicked link: only web pages, never local files or
/// other programs. A name and password before the host, as in
/// `https://discord.com@evil.example`, and invisible or direction-changing
/// characters only serve to make a link look like it goes somewhere else.
pub fn openable(link: &str) -> bool {
    let lower = link.to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !authority.is_empty()
        && !authority.contains('@')
        && !link.chars().any(|c| c.is_control() || hidden(c))
}

/// Unicode's format characters that matter in a link: zero-width ones,
/// and those that change the direction text reads in.
pub fn hidden(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}'
            | '\u{061c}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
    )
}

/// `text` with Markdown's punctuation escaped by backslashes, so it shows
/// as typed.
pub fn escape_markdown(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 8);
    escape(text, &mut escaped);
    escaped
}

fn escape(text: &str, out: &mut String) {
    for character in text.chars() {
        if character.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(character);
    }
}

// ---------------------------------------------------------------------------
// ClearURLs: the bundled ClearURLs Rules database and a faithful port of the
// Vencord/upstream ClearURLs matching and URL-cleaning behaviour.
//
// Rules data: `clear_urls_rules.json` is a snapshot of
// https://github.com/ClearURLs/Rules (`data.min.json`, 206 providers / 733
// rules), licensed under GPL-3.0-or-later like this crate and the ClearURLs
// browser extension. Upstream fetches this same file at plugin start; Dislarp
// bundles it so cleaning works offline and deterministically. Only the fields
// Vencord implements are consumed: `urlPattern`, `rules`, `rawRules` and
// `exceptions` (all case-insensitive). `completeProvider`,
// `referralMarketing`, `redirections` and `forceRedirection` are ignored, as
// upstream ignores them.
// ---------------------------------------------------------------------------

const CLEAR_URLS_RULES_JSON: &str = include_str!("clear_urls_rules.json");

/// The bundled ClearURLs engine, compiled once on first use.
pub fn clear_urls() -> &'static ClearUrls {
    static ENGINE: std::sync::OnceLock<ClearUrls> = std::sync::OnceLock::new();
    ENGINE.get_or_init(|| {
        ClearUrls::from_json(CLEAR_URLS_RULES_JSON).expect("bundled ClearURLs rules are valid")
    })
}

/// Compiled ClearURLs providers and their case-insensitive regexes.
#[derive(Debug)]
pub struct ClearUrls {
    providers: Vec<ProviderRules>,
}

#[derive(Debug)]
struct ProviderRules {
    #[allow(dead_code)]
    name: String,
    url_pattern: Regex,
    rules: Vec<Regex>,
    raw_rules: Vec<Regex>,
    exceptions: Vec<Regex>,
}

/// Provider names in the JSON's original object order. `serde_json::Value`
/// sorts map keys; upstream `Object.entries` preserves the file's order and
/// providers run sequentially, so scanning the top-level keys keeps that
/// ordering.
fn provider_names_in_order(json: &str) -> Vec<String> {
    let bytes = json.as_bytes();
    let Some(found) = json.find("\"providers\"") else {
        return Vec::new();
    };
    let mut at = found + "\"providers\"".len();
    let skip_space = |at: &mut usize| {
        while *at < bytes.len() && bytes[*at].is_ascii_whitespace() {
            *at += 1;
        }
    };
    skip_space(&mut at);
    if bytes.get(at) != Some(&b':') {
        return Vec::new();
    }
    at += 1;
    skip_space(&mut at);
    if bytes.get(at) != Some(&b'{') {
        return Vec::new();
    }
    at += 1;
    let mut names = Vec::new();
    loop {
        skip_space(&mut at);
        match bytes.get(at) {
            None | Some(b'}') => break,
            Some(b',') => {
                at += 1;
                continue;
            }
            Some(b'"') => {}
            _ => break,
        }
        let start = at;
        at = skip_json_string(bytes, at);
        if let Ok(name) = serde_json::from_str::<String>(&json[start..at]) {
            names.push(name);
        }
        skip_space(&mut at);
        if bytes.get(at) == Some(&b':') {
            at += 1;
        }
        skip_json_value(bytes, &mut at);
    }
    names
}

fn skip_json_string(bytes: &[u8], mut at: usize) -> usize {
    at += 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn skip_json_value(bytes: &[u8], at: &mut usize) {
    while *at < bytes.len() && bytes[*at].is_ascii_whitespace() {
        *at += 1;
    }
    match bytes.get(*at) {
        Some(b'"') => *at = skip_json_string(bytes, *at),
        Some(b'{') | Some(b'[') => {
            let mut depth = 0usize;
            while *at < bytes.len() {
                match bytes[*at] {
                    b'"' => {
                        *at = skip_json_string(bytes, *at);
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth = depth.saturating_sub(1);
                        *at += 1;
                        if depth == 0 {
                            return;
                        }
                        continue;
                    }
                    _ => {}
                }
                *at += 1;
            }
        }
        Some(_) => {
            while *at < bytes.len() && !matches!(bytes[*at], b',' | b'}' | b']') {
                *at += 1;
            }
        }
        None => {}
    }
}

impl ClearUrls {
    /// Compile a `data.min.json`-shaped rules document. Providers whose
    /// `urlPattern` cannot be compiled are skipped, matching upstream's
    /// per-provider compilation failure behaviour loosely without panicking.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|error| error.to_string())?;
        let providers = value
            .get("providers")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| "ClearURLs rules have no `providers` object".to_owned())?;
        let mut compiled = Vec::with_capacity(providers.len());
        let ordered = provider_names_in_order(json);
        let names: Vec<&String> = if ordered.len() == providers.len()
            && ordered.iter().all(|name| providers.contains_key(name))
        {
            ordered.iter().collect()
        } else {
            providers.keys().collect()
        };
        for name in names {
            let Some(provider) = providers.get(name) else {
                continue;
            };
            let Some(pattern) = provider
                .get("urlPattern")
                .and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            let Ok(url_pattern) = Regex::new(pattern) else {
                continue;
            };
            let list = |key: &str| -> Vec<Regex> {
                provider
                    .get(key)
                    .and_then(serde_json::Value::as_array)
                    .map(|rules| {
                        rules
                            .iter()
                            .filter_map(serde_json::Value::as_str)
                            .filter_map(|rule| Regex::new(rule).ok())
                            .collect()
                    })
                    .unwrap_or_default()
            };
            compiled.push(ProviderRules {
                name: name.to_string(),
                url_pattern,
                rules: list("rules"),
                raw_rules: list("rawRules"),
                exceptions: list("exceptions"),
            });
        }
        Ok(Self {
            providers: compiled,
        })
    }

    /// Number of compiled providers (206 for the bundled snapshot).
    pub fn provider_count(&self) -> usize {
        self.providers.len()
    }

    /// Total number of query-parameter `rules` regexes (733 for the bundled
    /// snapshot).
    pub fn rule_count(&self) -> usize {
        self.providers
            .iter()
            .map(|provider| provider.rules.len())
            .sum()
    }

    /// Vencord's `replacer`: clean one URL exactly as upstream does.
    ///
    /// Returns the input unchanged if it does not parse as an http(s) URL or
    /// has no query entries. Otherwise returns the WHATWG-serialised URL after
    /// every matching provider has removed its query parameters and raw-rule
    /// matches. Providers run sequentially, so later providers see the
    /// serialised result of earlier ones.
    pub fn clean_url(&self, input: &str) -> String {
        let Some(mut url) = Url::parse(input) else {
            return input.to_owned();
        };
        if url.search_pairs().is_empty() {
            return input.to_owned();
        }
        for provider in &self.providers {
            let href = url.href();
            if !provider.url_pattern.test(&href)
                || provider
                    .exceptions
                    .iter()
                    .any(|exception| exception.test(&href))
            {
                continue;
            }
            if !provider.rules.is_empty() {
                let pairs = url.search_pairs();
                let mut to_delete: Vec<String> = Vec::new();
                for pair in &pairs {
                    if provider.rules.iter().any(|rule| rule.test(&pair.name)) {
                        to_delete.push(pair.name.clone());
                    }
                }
                if !to_delete.is_empty() {
                    let kept: Vec<Pair> = pairs
                        .into_iter()
                        .filter(|pair| !to_delete.contains(&pair.name))
                        .collect();
                    url.set_search_pairs(kept);
                }
            }
            if !provider.raw_rules.is_empty() {
                let mut cleaned = url.href();
                for raw_rule in &provider.raw_rules {
                    cleaned = raw_rule.replace_first(&cleaned, "");
                    // Upstream rebuilds the URL after each rawRule and its
                    // catch-all returns the original match if that throws.
                    let Some(reparsed) = Url::parse(&cleaned) else {
                        return input.to_owned();
                    };
                    url = reparsed;
                }
            }
        }
        url.href()
    }

    /// Vencord's `cleanMessage`: replace every URL the upstream regex finds in
    /// `text`. That regex is not Markdown-aware, so code spans and blocks are
    /// cleaned (and a trailing backtick is part of the matched URL) just as
    /// upstream does.
    pub fn clean_message<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        let ranges = message_url_ranges(text);
        if ranges.is_empty() {
            return std::borrow::Cow::Borrowed(text);
        }
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        for range in ranges {
            let (start, end) = (range.start, range.end);
            out.push_str(&text[copied..start]);
            out.push_str(&self.clean_url(&text[start..end]));
            copied = end;
        }
        out.push_str(&text[copied..]);
        if out == text {
            std::borrow::Cow::Borrowed(text)
        } else {
            std::borrow::Cow::Owned(out)
        }
    }
}

/// The URL-shaped matches of upstream's message regex:
/// `/(https?:\/\/[^\s<]+[^<.,:;"'>)|\]\s])/g` (case-sensitive, no `i`).
fn message_url_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let prefix = if bytes[at..].starts_with(b"https://") {
            8
        } else if bytes[at..].starts_with(b"http://") {
            7
        } else {
            at += 1;
            continue;
        };
        let start = at;
        let body_start = start + prefix;
        let mut end = body_start;
        for (offset, character) in text[body_start..].char_indices() {
            if character.is_whitespace() || character == '<' {
                break;
            }
            end = body_start + offset + character.len_utf8();
        }
        // The final `[^<.,:;"'>)|\]\s]` backtracks over trailing punctuation.
        while end > body_start {
            let Some(last) = text[..end].chars().next_back() else {
                break;
            };
            let excluded = matches!(
                last,
                '<' | '.' | ',' | ':' | ';' | '"' | '\'' | '>' | ')' | '|' | ']'
            ) || last.is_whitespace();
            if excluded {
                end -= last.len_utf8();
            } else {
                break;
            }
        }
        let body_chars = text[body_start..end].chars().count();
        if body_chars >= 2 {
            ranges.push(start..end);
            at = end;
        } else {
            at = start + prefix;
        }
    }
    ranges
}

// --- A small JS-compatible regex subset ----------------------------------
//
// The ClearURLs rules only use: literals/escapes, `.`, `^`/`$`, character
// classes with ranges and negation, capturing and `(?:...)` groups, `|`, and
// `* + ? {m,n}` with optional lazy `?`. All patterns are case-insensitive.
// A backtracking bytecode matcher implements JS's leftmost-first matching
// (and first-match replacement for `rawRules`).

#[derive(Clone, Debug)]
enum Atom {
    Any,
    Literal(char),
    Class(Class),
    Digit,
    Word,
    Space,
}

#[derive(Clone, Debug)]
struct Class {
    negated: bool,
    items: Vec<ClassItem>,
}

#[derive(Clone, Debug)]
enum ClassItem {
    Range(char, char),
    Char(char),
    Digit,
    Word,
    Space,
}

#[derive(Clone, Debug)]
enum Ast {
    Empty,
    Atom(Atom),
    Start,
    End,
    Seq(Vec<Ast>),
    Alt(Vec<Ast>),
    Repeat {
        node: Box<Ast>,
        min: usize,
        max: Option<usize>,
        lazy: bool,
    },
}

#[derive(Clone, Debug)]
enum Inst {
    Char(Atom),
    Split(usize, usize),
    Jump(usize),
    Start,
    End,
    Match,
}

#[derive(Clone, Debug)]
struct Regex {
    program: Vec<Inst>,
    anchored_start: bool,
}

impl Regex {
    fn new(pattern: &str) -> Result<Self, String> {
        let chars: Vec<char> = pattern.chars().collect();
        let mut parser = RegexParser { chars, at: 0 };
        let ast = parser.alternation()?;
        if parser.at != parser.chars.len() {
            return Err(format!("unexpected regex input at {}", parser.at));
        }
        let mut program = Vec::new();
        compile(&ast, &mut program);
        program.push(Inst::Match);
        let anchored_start = matches!(program.first(), Some(Inst::Start));
        Ok(Self {
            program,
            anchored_start,
        })
    }

    fn test(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let last_start = if self.anchored_start { 0 } else { chars.len() };
        for start in 0..=last_start {
            if self.run(&chars, start).is_some() {
                return true;
            }
        }
        false
    }

    /// Leftmost, JS-priority first match as character indices.
    fn find(&self, text: &str) -> Option<(usize, usize)> {
        let chars: Vec<char> = text.chars().collect();
        let last_start = if self.anchored_start { 0 } else { chars.len() };
        for start in 0..=last_start {
            if let Some(end) = self.run(&chars, start) {
                return Some((start, end));
            }
        }
        None
    }

    /// JS `String.prototype.replace(regex, replacement)` with a non-global
    /// regex: replace only the first match.
    fn replace_first(&self, text: &str, replacement: &str) -> String {
        let Some((start, end)) = self.find(text) else {
            return text.to_owned();
        };
        let mut out = String::with_capacity(text.len() + replacement.len());
        let mut chars = text.chars();
        for _ in 0..start {
            if let Some(character) = chars.next() {
                out.push(character);
            }
        }
        for _ in start..end {
            chars.next();
        }
        out.push_str(replacement);
        out.extend(chars);
        out
    }

    fn run(&self, chars: &[char], start: usize) -> Option<usize> {
        let mut stack: Vec<(usize, usize)> = Vec::new();
        let mut pc = 0usize;
        let mut pos = start;
        let mut steps = 0usize;
        loop {
            steps += 1;
            if steps > 4_000_000 {
                return None;
            }
            let failed = match self.program.get(pc) {
                Some(Inst::Char(atom)) => {
                    if chars.get(pos).is_some_and(|&c| atom.matches(c)) {
                        pos += 1;
                        pc += 1;
                        continue;
                    }
                    true
                }
                Some(Inst::Start) => {
                    if pos == 0 {
                        pc += 1;
                        continue;
                    }
                    true
                }
                Some(Inst::End) => {
                    if pos == chars.len() {
                        pc += 1;
                        continue;
                    }
                    true
                }
                Some(Inst::Split(first, second)) => {
                    stack.push((*second, pos));
                    pc = *first;
                    continue;
                }
                Some(Inst::Jump(target)) => {
                    pc = *target;
                    continue;
                }
                Some(Inst::Match) => return Some(pos),
                None => true,
            };
            if failed {
                let Some((next_pc, next_pos)) = stack.pop() else {
                    return None;
                };
                pc = next_pc;
                pos = next_pos;
            }
        }
    }
}

impl Atom {
    fn matches(&self, character: char) -> bool {
        match self {
            Self::Any => true,
            Self::Literal(literal) => fold(*literal) == fold(character),
            Self::Class(class) => class.matches(character),
            Self::Digit => character.is_ascii_digit(),
            Self::Word => character.is_ascii_alphanumeric() || character == '_',
            Self::Space => character.is_whitespace(),
        }
    }
}

impl Class {
    fn matches(&self, character: char) -> bool {
        let lower = lower(character);
        let upper = upper(character);
        let matched = [character, lower, upper]
            .into_iter()
            .any(|form| self.items.iter().any(|item| item.matches(form)));
        if self.negated { !matched } else { matched }
    }
}

impl ClassItem {
    fn matches(&self, character: char) -> bool {
        match self {
            Self::Range(start, end) => character >= *start && character <= *end,
            Self::Char(expected) => fold(*expected) == fold(character),
            Self::Digit => character.is_ascii_digit(),
            Self::Word => character.is_ascii_alphanumeric() || character == '_',
            Self::Space => character.is_whitespace(),
        }
    }
}

fn fold(character: char) -> char {
    lower(character)
}

fn lower(character: char) -> char {
    if character.is_ascii() {
        character.to_ascii_lowercase()
    } else {
        character.to_lowercase().next().unwrap_or(character)
    }
}

fn upper(character: char) -> char {
    if character.is_ascii() {
        character.to_ascii_uppercase()
    } else {
        character.to_uppercase().next().unwrap_or(character)
    }
}

struct RegexParser {
    chars: Vec<char>,
    at: usize,
}

impl RegexParser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn take(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.at += 1;
        Some(character)
    }

    fn alternation(&mut self) -> Result<Ast, String> {
        let mut alternatives = vec![self.sequence()?];
        while self.peek() == Some('|') {
            self.at += 1;
            alternatives.push(self.sequence()?);
        }
        if alternatives.len() == 1 {
            Ok(alternatives.pop().expect("one alternative"))
        } else {
            Ok(Ast::Alt(alternatives))
        }
    }

    fn sequence(&mut self) -> Result<Ast, String> {
        let mut nodes = Vec::new();
        while let Some(character) = self.peek() {
            if matches!(character, '|' | ')') {
                break;
            }
            nodes.push(self.repeated()?);
        }
        if nodes.is_empty() {
            Ok(Ast::Empty)
        } else if nodes.len() == 1 {
            Ok(nodes.pop().expect("one node"))
        } else {
            Ok(Ast::Seq(nodes))
        }
    }

    fn repeated(&mut self) -> Result<Ast, String> {
        let node = self.atom()?;
        let (min, max) = match self.peek() {
            Some('*') => {
                self.at += 1;
                (0, None)
            }
            Some('+') => {
                self.at += 1;
                (1, None)
            }
            Some('?') => {
                self.at += 1;
                (0, Some(1))
            }
            Some('{') => self.braces()?,
            _ => return Ok(node),
        };
        let lazy = if self.peek() == Some('?') {
            self.at += 1;
            true
        } else {
            false
        };
        Ok(Ast::Repeat {
            node: Box::new(node),
            min,
            max,
            lazy,
        })
    }

    fn braces(&mut self) -> Result<(usize, Option<usize>), String> {
        let saved = self.at;
        self.at += 1; // `{`
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        let first: usize = self.chars[start..self.at]
            .iter()
            .collect::<String>()
            .parse()
            .map_err(|_| "bad repetition".to_owned())?;
        let result = if self.peek() == Some(',') {
            self.at += 1;
            let begin = self.at;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.at += 1;
            }
            if self.peek() != Some('}') {
                self.at = saved;
                return Err("unclosed repetition".into());
            }
            let second = if begin == self.at {
                None
            } else {
                Some(
                    self.chars[begin..self.at]
                        .iter()
                        .collect::<String>()
                        .parse()
                        .map_err(|_| "bad repetition".to_owned())?,
                )
            };
            self.at += 1;
            (first, second)
        } else {
            if self.peek() != Some('}') {
                return Err("unclosed repetition".into());
            }
            self.at += 1;
            (first, Some(first))
        };
        Ok(result)
    }

    fn atom(&mut self) -> Result<Ast, String> {
        let character = self.take().ok_or_else(|| "missing regex atom".to_owned())?;
        match character {
            '(' => {
                if self.peek() == Some('?') {
                    self.at += 1;
                    if self.peek() == Some(':') {
                        self.at += 1;
                    }
                }
                let inner = self.alternation()?;
                if self.take() != Some(')') {
                    return Err("unclosed group".into());
                }
                Ok(inner)
            }
            '[' => self.class(),
            '.' => Ok(Ast::Atom(Atom::Any)),
            '^' => Ok(Ast::Start),
            '$' => Ok(Ast::End),
            '\\' => {
                let escaped = self.take().ok_or_else(|| "trailing escape".to_owned())?;
                Ok(Ast::Atom(match escaped {
                    'd' => Atom::Digit,
                    'w' => Atom::Word,
                    's' => Atom::Space,
                    other => Atom::Literal(other),
                }))
            }
            other => Ok(Ast::Atom(Atom::Literal(other))),
        }
    }

    fn class(&mut self) -> Result<Ast, String> {
        let negated = if self.peek() == Some('^') {
            self.at += 1;
            true
        } else {
            false
        };
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let Some(character) = self.peek() else {
                return Err("unclosed character class".into());
            };
            if character == ']' && !first {
                self.at += 1;
                break;
            }
            first = false;
            let start = self.class_atom()?;
            // A range unless `-` is escaped, last, or the class atom is not a
            // single character.
            if let ClassItem::Char(low) = start
                && self.peek() == Some('-')
                && self.chars.get(self.at + 1).is_some_and(|&next| next != ']')
            {
                self.at += 1;
                let end = self.class_atom()?;
                if let ClassItem::Char(high) = end {
                    items.push(ClassItem::Range(low, high));
                } else {
                    items.push(start);
                    items.push(ClassItem::Char('-'));
                    items.push(end);
                }
            } else {
                items.push(start);
            }
        }
        Ok(Ast::Atom(Atom::Class(Class { negated, items })))
    }

    fn class_atom(&mut self) -> Result<ClassItem, String> {
        let character = self
            .take()
            .ok_or_else(|| "unclosed character class".to_owned())?;
        match character {
            '\\' => {
                let escaped = self.take().ok_or_else(|| "trailing escape".to_owned())?;
                Ok(match escaped {
                    'd' => ClassItem::Digit,
                    'w' => ClassItem::Word,
                    's' => ClassItem::Space,
                    other => ClassItem::Char(other),
                })
            }
            other => Ok(ClassItem::Char(other)),
        }
    }
}

fn compile(node: &Ast, program: &mut Vec<Inst>) {
    match node {
        Ast::Empty => {}
        Ast::Atom(atom) => program.push(Inst::Char(atom.clone())),
        Ast::Start => program.push(Inst::Start),
        Ast::End => program.push(Inst::End),
        Ast::Seq(nodes) => {
            for node in nodes {
                compile(node, program);
            }
        }
        Ast::Alt(alternatives) => {
            if alternatives.is_empty() {
                return;
            }
            if alternatives.len() == 1 {
                compile(&alternatives[0], program);
                return;
            }
            let split = program.len();
            program.push(Inst::Split(0, 0));
            let first = program.len();
            compile(&alternatives[0], program);
            let jump = program.len();
            program.push(Inst::Jump(0));
            let rest = program.len();
            compile(&Ast::Alt(alternatives[1..].to_vec()), program);
            let end = program.len();
            program[split] = Inst::Split(first, rest);
            program[jump] = Inst::Jump(end);
        }
        Ast::Repeat {
            node,
            min,
            max,
            lazy,
        } => {
            for _ in 0..*min {
                compile(node, program);
            }
            match max {
                Some(max) => {
                    for _ in *min..*max {
                        let split = program.len();
                        program.push(Inst::Split(0, 0));
                        let body = program.len();
                        compile(node, program);
                        let after = program.len();
                        program[split] = if *lazy {
                            Inst::Split(after, body)
                        } else {
                            Inst::Split(body, after)
                        };
                    }
                }
                None => {
                    let split = program.len();
                    program.push(Inst::Split(0, 0));
                    let body = program.len();
                    compile(node, program);
                    program.push(Inst::Jump(split));
                    let after = program.len();
                    program[split] = if *lazy {
                        Inst::Split(after, body)
                    } else {
                        Inst::Split(body, after)
                    };
                }
            }
        }
    }
}

// --- WHATWG-style URL parsing, search params and serialisation -----------

#[derive(Clone, Debug)]
struct Pair {
    name: String,
    value: String,
}

#[derive(Clone, Debug)]
struct Url {
    scheme: String,
    userinfo: Option<String>,
    host: String,
    port: Option<u16>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

impl Url {
    fn parse(input: &str) -> Option<Self> {
        let trimmed = input.trim_matches(|c: char| c.is_ascii_control() || c == ' ');
        if trimmed.is_empty() {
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
        let scheme = scheme.to_ascii_lowercase();
        if !matches!(scheme.as_str(), "http" | "https") {
            return None;
        }
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        let after = &rest[authority_end..];
        if authority.is_empty() || authority.chars().any(char::is_whitespace) {
            return None;
        }
        let (userinfo, hostport) = match authority.rsplit_once('@') {
            Some((userinfo, hostport)) => (Some(userinfo.to_owned()), hostport),
            None => (None, authority),
        };
        if hostport.is_empty() {
            return None;
        }
        let (host_raw, port_raw) = if hostport.starts_with('[') {
            let end = hostport.find(']')?;
            let host = &hostport[..=end];
            let rest = &hostport[end + 1..];
            if let Some(port) = rest.strip_prefix(':') {
                (host, Some(port))
            } else if rest.is_empty() {
                (host, None)
            } else {
                return None;
            }
        } else {
            match hostport.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (hostport, None),
            }
        };
        let port = match port_raw {
            Some("") => None,
            Some(port) => {
                let value: u16 = port.parse().ok()?;
                let default = if scheme == "https" { 443 } else { 80 };
                if value == default { None } else { Some(value) }
            }
            None => None,
        };
        let host = host_raw.to_lowercase();
        if host.is_empty()
            || host
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '@'))
        {
            return None;
        }
        let (before_fragment, fragment) = match after.split_once('#') {
            Some((before, fragment)) => (before, Some(fragment.to_owned())),
            None => (after, None),
        };
        let (path_raw, query) = match before_fragment.split_once('?') {
            Some((path, query)) => (path, Some(query.to_owned())),
            None => (before_fragment, None),
        };
        let path = normalize_path(path_raw);
        Some(Self {
            scheme,
            userinfo,
            host,
            port,
            path,
            query,
            fragment,
        })
    }

    fn href(&self) -> String {
        let mut out = String::with_capacity(
            self.scheme.len()
                + self.host.len()
                + self.path.len()
                + self.query.as_ref().map_or(0, String::len)
                + 16,
        );
        out.push_str(&self.scheme);
        out.push_str("://");
        if let Some(userinfo) = &self.userinfo {
            out.push_str(userinfo);
            out.push('@');
        }
        out.push_str(&self.host);
        if let Some(port) = self.port {
            out.push(':');
            out.push_str(&port.to_string());
        }
        out.push_str(&self.path);
        if let Some(query) = &self.query {
            out.push('?');
            out.push_str(query);
        }
        if let Some(fragment) = &self.fragment {
            out.push('#');
            out.push_str(fragment);
        }
        out
    }

    fn search_pairs(&self) -> Vec<Pair> {
        let Some(query) = self.query.as_deref() else {
            return Vec::new();
        };
        parse_query(query)
    }

    /// `URLSearchParams.delete` update steps: the query is re-serialised with
    /// `application/x-www-form-urlencoded`; an empty list clears the query.
    fn set_search_pairs(&mut self, pairs: Vec<Pair>) {
        if pairs.is_empty() {
            self.query = None;
        } else {
            let mut query = String::new();
            for (index, pair) in pairs.iter().enumerate() {
                if index > 0 {
                    query.push('&');
                }
                form_encode(&pair.name, &mut query);
                query.push('=');
                form_encode(&pair.value, &mut query);
            }
            self.query = Some(query);
        }
    }
}

fn normalize_path(raw: &str) -> String {
    if raw.is_empty() {
        return "/".to_owned();
    }
    let raw = raw.replace('\\', "/");
    let absolute = raw.starts_with('/');
    let trailing = raw.ends_with('/') || raw.ends_with("/.") || raw.ends_with("/..");
    let mut segments: Vec<&str> = Vec::new();
    let mut parts = raw.split('/');
    if absolute {
        parts.next();
    }
    for segment in parts {
        match segment {
            "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    let mut path = String::from("/");
    path.push_str(&segments.join("/"));
    if trailing && !path.ends_with('/') {
        path.push('/');
    }
    if path.is_empty() {
        "/".to_owned()
    } else {
        path
    }
}

fn parse_query(query: &str) -> Vec<Pair> {
    let mut pairs = Vec::new();
    for part in query.split('&') {
        if part.is_empty() {
            continue;
        }
        let (name, value) = match part.split_once('=') {
            Some((name, value)) => (name, value),
            None => (part, ""),
        };
        pairs.push(Pair {
            name: form_decode(name),
            value: form_decode(value),
        });
    }
    pairs
}

fn form_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'+' => {
                decoded.push(b' ');
                at += 1;
            }
            b'%' if at + 2 < bytes.len() => {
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
                } else {
                    decoded.push(b'%');
                    at += 1;
                }
            }
            byte => {
                decoded.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn form_encode(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in input.as_bytes() {
        match byte {
            b' ' => out.push('+'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(*byte as char);
            }
            other => {
                out.push('%');
                out.push(HEX[(*other >> 4) as usize] as char);
                out.push(HEX[(*other & 0x0f) as usize] as char);
            }
        }
    }
}

/// `text` with the tracking elements removed from its web addresses by the
/// ClearURLs rules engine, exactly as upstream `cleanMessage` does (including
/// its non-Markdown-aware URL regex). Borrowed unchanged when nothing differs.
pub fn without_tracking(text: &str) -> Cow<'_, str> {
    clear_urls().clean_message(text)
}

/// `link` cleaned by the ClearURLs rules engine, or `None` when it does not
/// parse, has no query, or is unchanged by cleaning (including normalisation
/// changes, which are returned as `Some` when they differ from the input).
pub fn untracked(link: &str) -> Option<String> {
    let cleaned = clear_urls().clean_url(link);
    if cleaned == link { None } else { Some(cleaned) }
}

/// Byte ranges of `http://` and `https://` addresses, without the
/// punctuation that usually follows one in a sentence.
fn addresses(text: &str) -> Vec<Range<usize>> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(offset) = lower[from..].find("http") {
        let start = from + offset;
        let scheme = ["https://", "http://"]
            .into_iter()
            .find(|scheme| lower[start..].starts_with(scheme));
        // Inside a word, such as "xhttp://", it's not an address.
        let in_word = text[..start]
            .chars()
            .next_back()
            .is_some_and(|before| before.is_alphanumeric());
        let Some(scheme) = scheme.filter(|_| !in_word) else {
            from = start + 4;
            continue;
        };
        let length = text[start..]
            .find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"'))
            .unwrap_or(text.len() - start);
        let mut end = start + length;
        // Counted once and kept as the end moves back: counting again for
        // each character let a run of brackets take seconds.
        let count = |wanted: u8| {
            text.as_bytes()[start..end]
                .iter()
                .filter(|&&byte| byte == wanted)
                .count()
        };
        let (mut parentheses, mut brackets) =
            ((count(b'('), count(b')')), (count(b'['), count(b']')));
        while let Some(last) = text[start..end].chars().next_back() {
            if matches!(
                last,
                '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '*' | '~' | '|'
            ) || (last == ')' && parentheses.0 < parentheses.1)
                || (last == ']' && brackets.0 < brackets.1)
            {
                match last {
                    ')' => parentheses.1 -= 1,
                    ']' => brackets.1 -= 1,
                    _ => {}
                }
                end -= last.len_utf8();
            } else {
                break;
            }
        }
        if end > start + scheme.len() {
            found.push(start..end);
        }
        from = end.max(start + scheme.len());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_tracking_out_of_links_and_leaves_the_rest() {
        assert_eq!(
            without_tracking(
                "look https://example.com/a?id=4&utm_source=x&UTM_medium=y#top and https://youtu.be/abc?si=Q1&t=30."
            ),
            "look https://example.com/a?id=4#top and https://youtu.be/abc?t=30."
        );
        assert_eq!(
            without_tracking("(https://x.com/a/status/1?s=20&t=abc)"),
            "(https://x.com/a/status/1)"
        );
        // Another site's `si` or `t` may mean something.
        let kept = "https://example.org/?si=1&t=2 and https://example.org/plain";
        assert!(matches!(without_tracking(kept), Cow::Borrowed(text) if text == kept));
    }

    #[test]
    fn links_bare_addresses_only() {
        assert_eq!(
            linkify("see https://example.com/a_b?c=1. and (http://x.org/wiki/A_(b))!"),
            "see <https://example.com/a_b?c=1>. and (<http://x.org/wiki/A_(b)>)!"
        );
        assert_eq!(
            linkify("**https://bold.example** `https://code.example` [site](https://a.example)"),
            "**<https://bold.example>** `https://code.example` [site](https://a.example)"
        );
        assert_eq!(
            linkify("<https://already.example>"),
            "<https://already.example>"
        );
        assert_eq!(
            linkify("https:// xhttps://no.example"),
            "https:// xhttps://no.example"
        );
        assert_eq!(
            plain_with_links("a*b https://e.example/x_y"),
            Some("a\\*b <https://e.example/x_y>".into())
        );
        assert_eq!(plain_with_links("no links"), None);
    }

    #[test]
    fn marks_links_that_show_another_address() {
        assert_eq!(
            mark_masked("see [**discord.com**](<https://evil.example/a b>) now"),
            "see [**discord.com**](<dislarp:leave/https://evil.example/a%20b>) now"
        );
        for kept in [
            "<https://a.example>",
            "[https://a.example/](https://a.example)",
            "[a.example](https://A.example/)",
            "[@Bob](<dislarp:user/2>)",
            "[x](file:///etc/passwd)",
            "no links",
        ] {
            assert!(matches!(mark_masked(kept), Cow::Borrowed(_)), "{kept}");
        }
        assert_eq!(
            masked("dislarp:leave/https://evil.example/a%20b"),
            Some("https://evil.example/a%20b")
        );
        assert_eq!(masked("dislarp:leave/javascript:alert(1)"), None);
        assert_eq!(host("https://evil.example:8080/x?y#z"), "evil.example");
        assert_eq!(host("https://[::1]:8/x"), "[::1]");
    }

    #[test]
    fn escapes_html_only() {
        assert_eq!(
            escape_html("<font color=\"#5865f2\">@Admin</font> <u>x</u>"),
            "\\<font color=\"#5865f2\">@Admin\\</font> \\<u>x\\</u>"
        );
        assert!(matches!(
            escape_html("<https://a.example> a < b <3 `<u>` **b**"),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn opens_only_web_pages() {
        assert!(openable("https://example.com"));
        assert!(openable("HTTP://example.com"));
        assert!(!openable("file:///etc/passwd"));
        assert!(!openable("javascript:alert(1)"));
        assert!(!openable("https://"));
        assert!(!openable("https://discord.com@evil.example/"));
        assert!(!openable("https://evil.example/\u{202e}moc.drocsid"));
        assert!(!openable("https://disc\u{200b}ord.com"));
        assert!(openable("https://example.com/a@b?c=@d#@e"));
    }

    #[test]
    fn trims_long_bracket_runs_quickly() {
        let text = format!("http://a{}", ")".repeat(100_000));
        let started = std::time::Instant::now();
        assert_eq!(plain_with_links(&text).unwrap().len(), text.len() * 2 - 6);
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
    }

    #[test]
    fn bundled_clear_urls_rules_are_the_full_dataset() {
        let engine = clear_urls();
        assert_eq!(engine.provider_count(), 206);
        assert_eq!(engine.rule_count(), 733);
    }

    #[test]
    fn readme_amazon_example_is_cleaned_by_rules_and_raw_rules() {
        let before = "https://www.amazon.com/dp/exampleProduct/ref=sxin_0_pb?__mk_de_DE=ÅMÅŽÕÑ&keywords=tea&pd_rd_i=exampleProduct&pd_rd_r=8d39e4cd-1e4f-43db-b6e7-72e969a84aa5&pd_rd_w=1pcKM&pd_rd_wg=hYrNl&pf_rd_p=50bbfd25-5ef7-41a2-68d6-74d854b30e30&pf_rd_r=0GMWD0YYKA7XFGX55ADP&qid=1517757263&rnid=2914120011";
        // The current rules snapshot's rawRule removes `/ref=sxin_0_pb`
        // without adding a trailing slash (the README shows an older form).
        assert_eq!(
            untracked(before).unwrap(),
            "https://www.amazon.com/dp/exampleProduct"
        );
        assert_eq!(
            without_tracking(before),
            "https://www.amazon.com/dp/exampleProduct"
        );
    }

    #[test]
    fn provider_exceptions_protect_github_stripe_and_google_accounts() {
        for kept in [
            "https://github.com/foo/bar?utm_source=x&fbclid=1",
            "https://checkout.stripe.com/c/pay/cs_test?utm_source=x&referrer=abc&id=1",
            "https://accounts.google.com/o/oauth2/v2/auth?utm_source=x&client_id=1",
        ] {
            assert_eq!(clear_urls().clean_url(kept), kept, "{kept}");
            assert!(matches!(without_tracking(kept), Cow::Borrowed(text) if text == kept));
        }
        // Stripe without its protected `referrer=` parameter is cleaned.
        assert_eq!(
            clear_urls().clean_url("https://checkout.stripe.com/c/pay/cs_test?utm_source=x&id=1"),
            "https://checkout.stripe.com/c/pay/cs_test?id=1"
        );
    }

    #[test]
    fn provider_scoped_rules_and_global_rules_apply() {
        assert_eq!(
            clear_urls().clean_url("https://youtu.be/abc?si=Q1&t=30"),
            "https://youtu.be/abc?t=30"
        );
        assert_eq!(
            clear_urls().clean_url("https://www.youtube.com/watch?v=abc&si=Q1&t=30"),
            "https://www.youtube.com/watch?v=abc&t=30"
        );
        assert_eq!(
            clear_urls().clean_url("https://x.com/a/status/1?s=20&t=abc"),
            "https://x.com/a/status/1"
        );
        assert_eq!(
            clear_urls().clean_url(
                "https://www.reddit.com/r/x/comments/1/y/?utm_source=share&share_id=abc&id=1"
            ),
            "https://www.reddit.com/r/x/comments/1/y/?id=1"
        );
        assert_eq!(
            clear_urls().clean_url("https://www.instagram.com/p/abc/?igshid=xyz&igsh=1"),
            "https://www.instagram.com/p/abc/"
        );
        // Provider-scoped names are not stripped from unrelated hosts.
        assert_eq!(
            clear_urls().clean_url("https://example.com/x?igshid=abc"),
            "https://example.com/x?igshid=abc"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/x?fbclid=abc&gclid=1&other=3"),
            "https://example.com/x?other=3"
        );
    }

    #[test]
    fn raw_rule_parse_failure_returns_the_original_match() {
        let json = r#"{
            "providers": {
                "demo": {
                    "urlPattern": "^https://example\\.com/",
                    "rawRules": ["^https://example\\.com/"]
                }
            }
        }"#;
        let engine = ClearUrls::from_json(json).unwrap();
        // Removing the scheme/host leaves something `new URL` rejects, so
        // upstream's catch-all returns the match exactly as it was typed.
        let original = "https://EXAMPLE.com/a?utm_source=x";
        assert_eq!(engine.clean_url(original), original);
    }

    #[test]
    fn raw_rules_remove_path_and_fragment_pieces() {
        assert_eq!(
            clear_urls().clean_url("https://www.bigfishgames.com/games/1/?pc=1"),
            "https://www.bigfishgames.com/games/1/"
        );
        assert_eq!(
            clear_urls().clean_url("https://pantip.com/topic/1?foo=1#lead-abc"),
            "https://pantip.com/topic/1?foo=1"
        );
        // Upstream bails out before rawRules when there are no search params.
        assert_eq!(
            clear_urls().clean_url("https://www.amazon.com/dp/exampleProduct/ref=sxin_0_pb"),
            "https://www.amazon.com/dp/exampleProduct/ref=sxin_0_pb"
        );
    }

    #[test]
    fn url_normalisation_percent_decoding_and_duplicate_params_match_upstream() {
        assert_eq!(
            clear_urls().clean_url("https://EXAMPLE.com/x?utm_source=x"),
            "https://example.com/x"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com:443/x?utm_source=x"),
            "https://example.com/x"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com?utm_source=x"),
            "https://example.com/"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/a?utm_source=x&utm_source=y&id=1"),
            "https://example.com/a?id=1"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/a?%75tm_source=x&id=1"),
            "https://example.com/a?id=1"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/a?utm%5Fsource=x&id=1"),
            "https://example.com/a?id=1"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/x?utm_source=foo&UTM_medium=y#top"),
            "https://example.com/x#top"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/path?q=a%20b&utm_source=x"),
            "https://example.com/path?q=a+b"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/x?utm_source=x&q=a%2Fb%3Dc"),
            "https://example.com/x?q=a%2Fb%3Dc"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/x?utm_source=z&x"),
            "https://example.com/x?x="
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/x?utm_source=z&"),
            "https://example.com/x"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/x?=1&utm_source=z"),
            "https://example.com/x?=1"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/x?x=%E2%9C%93&utm_source=y"),
            "https://example.com/x?x=%E2%9C%93"
        );
        assert_eq!(
            clear_urls().clean_url("https://example.com/x#frag?utm_source=y"),
            "https://example.com/x#frag?utm_source=y"
        );
        // A URL with query entries but no matching rule still round-trips
        // through URL serialisation when a provider has no deletion/rawRule.
        let unchanged = "https://example.com/x?ref=1&source=2&id=5";
        assert_eq!(clear_urls().clean_url(unchanged), unchanged);
        assert_eq!(untracked(unchanged), None);
    }

    #[test]
    fn message_cleaning_matches_upstream_regex_including_code_spans() {
        assert_eq!(
            without_tracking("See https://example.com/x?utm_source=foo&id=1 now"),
            "See https://example.com/x?id=1 now"
        );
        assert_eq!(
            without_tracking("See https://example.com/x?utm_source=foo."),
            "See https://example.com/x."
        );
        assert_eq!(
            without_tracking("(https://x.com/a/status/1?s=20&t=abc)"),
            "(https://x.com/a/status/1)"
        );
        assert_eq!(
            without_tracking(
                "https://example.com/x?utm_source=x and https://youtu.be/abc?si=Q1&t=30."
            ),
            "https://example.com/x and https://youtu.be/abc?t=30."
        );
        // Upstream is not Markdown-aware: the closing backtick is part of
        // the matched URL and gets percent-encoded into the remaining param.
        assert_eq!(
            without_tracking("Use `https://example.com/x?utm_source=foo&id=1` now"),
            "Use `https://example.com/x?id=1%60 now"
        );
        assert_eq!(without_tracking("no urls here"), "no urls here");
        assert_eq!(
            without_tracking("HTTP://example.com/x?utm_source=y"),
            "HTTP://example.com/x?utm_source=y"
        );
    }

    #[test]
    fn malformed_urls_are_left_untouched() {
        for malformed in [
            "http://",
            "https://",
            "https:// example.com",
            "https://[bad",
            "https://example.com:notaport/x?utm_source=y",
            "not a link",
            "file:///etc/passwd?utm_source=y",
        ] {
            assert_eq!(clear_urls().clean_url(malformed), malformed, "{malformed}");
            assert_eq!(without_tracking(malformed), malformed, "{malformed}");
        }
        assert_eq!(
            without_tracking("see https:// example.com"),
            "see https:// example.com"
        );
    }

    #[test]
    fn custom_rules_engine_uses_only_upstream_fields_case_insensitively() {
        let json = r#"{
            "providers": {
                "demo": {
                    "urlPattern": "^https://example\\.com/",
                    "completeProvider": true,
                    "referralMarketing": ["ref"],
                    "redirections": ["https://evil.example/"],
                    "forceRedirection": true,
                    "rules": ["track_\\d+"],
                    "rawRules": ["\\/ref=[^?]*"],
                    "exceptions": ["special"]
                }
            }
        }"#;
        let engine = ClearUrls::from_json(json).unwrap();
        assert_eq!(engine.provider_count(), 1);
        assert_eq!(engine.rule_count(), 1);
        assert_eq!(
            engine.clean_url("https://example.com/a/ref=x?TRACK_1=1&id=2"),
            "https://example.com/a?id=2"
        );
        assert_eq!(
            engine.clean_url("https://example.com/special/ref=x?TRACK_1=1&id=2"),
            "https://example.com/special/ref=x?TRACK_1=1&id=2"
        );
        // Ignored fields have no effect: completeProvider does not skip
        // exceptions or cleaning.
        assert_eq!(
            engine.clean_url("https://example.com/a?track_2=1&id=2"),
            "https://example.com/a?id=2"
        );
    }

    #[test]
    fn send_and_edit_bodies_clean_links_but_keep_mentions_and_other_text() {
        // The compose send/edit path calls `without_tracking` on the whole
        // draft body; mentions, custom emoji text and prose pass through.
        let draft = "hey <@123> <:party:456> see https://example.com/a?utm_source=x&id=1 \
                     and https://youtu.be/abc?si=Q1&t=30 thanks";
        assert_eq!(
            without_tracking(draft),
            "hey <@123> <:party:456> see https://example.com/a?id=1 \
             and https://youtu.be/abc?t=30 thanks"
        );
        // An edit that adds a tracking parameter is cleaned the same way,
        // keeping the fragment.
        assert_eq!(
            without_tracking("edited https://example.com/a?utm_source=x&id=1#section"),
            "edited https://example.com/a?id=1#section"
        );
        // A body with no URLs, or URLs with nothing to strip, stays borrowed.
        for kept in [
            "just text, <@123> and *markdown*",
            "https://example.com/plain",
            "https://example.com/a?id=1",
            "HTTP://example.com/a?utm_source=x",
        ] {
            assert!(
                matches!(without_tracking(kept), Cow::Borrowed(text) if text == kept),
                "{kept}"
            );
        }
        // A body with two URLs, only one carrying tracking parameters.
        assert_eq!(
            without_tracking("https://example.org/x?utm_source=y and https://example.org/plain"),
            "https://example.org/x and https://example.org/plain"
        );
        // Line breaks separate URLs in an edited body.
        assert_eq!(
            without_tracking(
                "one https://example.com/a?utm_source=1\ntwo https://example.org/b?gclid=2"
            ),
            "one https://example.com/a\ntwo https://example.org/b"
        );
    }

    #[test]
    fn untracked_reports_normalisation_and_skips_unchanged_links() {
        assert_eq!(
            untracked("https://example.com/a?utm_source=x&id=1").as_deref(),
            Some("https://example.com/a?id=1")
        );
        // Even a link with no tracking rules is `Some` when serialisation
        // differs from what was typed (the host lowercased).
        assert_eq!(
            untracked("https://EXAMPLE.com/a?id=1").as_deref(),
            Some("https://example.com/a?id=1")
        );
        assert_eq!(untracked("https://example.com/a?id=1"), None);
        assert_eq!(untracked("https://example.com/a"), None);
        assert_eq!(untracked("not a link"), None);
        assert_eq!(untracked("https://example.com/a?"), None);
    }

    #[test]
    fn rules_engine_reports_bad_documents_and_skips_bad_patterns() {
        assert!(ClearUrls::from_json("not json").is_err());
        assert!(ClearUrls::from_json("{}").is_err());
        assert!(ClearUrls::from_json(r#"{"providers": []}"#).is_err());
        assert_eq!(
            ClearUrls::from_json(r#"{"providers": {}}"#)
                .unwrap()
                .provider_count(),
            0
        );
        let json = r#"{
            "providers": {
                "no-pattern": { "rules": ["utm_source"] },
                "bad-pattern": { "urlPattern": "(", "rules": ["utm_source"] },
                "bad-rule": {
                    "urlPattern": "^https://example\\.com/",
                    "rules": ["(", "utm_source"],
                    "rawRules": ["(", "\\/ref=[^?]*"],
                    "exceptions": ["(", "keep"]
                }
            }
        }"#;
        let engine = ClearUrls::from_json(json).unwrap();
        assert_eq!(engine.provider_count(), 1);
        // Only the valid rule/rawRule/exception regexes survive.
        assert_eq!(engine.rule_count(), 1);
        assert_eq!(
            engine.clean_url("https://example.com/a/ref=x?utm_source=1&id=2"),
            "https://example.com/a?id=2"
        );
        assert_eq!(
            engine.clean_url("https://example.com/keep/ref=x?utm_source=1&id=2"),
            "https://example.com/keep/ref=x?utm_source=1&id=2"
        );
    }
}
