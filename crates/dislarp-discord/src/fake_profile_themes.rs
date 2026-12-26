//! FakeProfileThemes: profile theme colours carried in a bio by a "3y3"
//! encoding, so profiles without Nitro show theme colours.
//!
//! Ported from Vencord's FakeProfileThemes plugin by Alyxia and Remty
//! (GPL-3.0-or-later), itself a port of Alyxia's Vendetta plugin.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether FakeProfileThemes is on: a bio's 3y3 colours are decoded only
/// while this is true, as upstream's patch only applies while enabled.
static ENABLED: AtomicBool = AtomicBool::new(false);
/// `nitroFirst`: real Nitro theme colours win when both are present.
static NITRO_FIRST: AtomicBool = AtomicBool::new(true);

/// Tests that change these process-wide flags take this lock so they don't
/// race the profile-reading tests beside them.
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_nitro_first(nitro_first: bool) {
    NITRO_FIRST.store(nitro_first, Ordering::Relaxed);
}

pub fn nitro_first() -> bool {
    NITRO_FIRST.load(Ordering::Relaxed)
}

/// Encodes two colours as the "3y3" text a bio holds: every character of
/// `[#rrggbb,#rrggbb]` shifted into the private use area, preceded by a
/// space. Decoding recovers the colours from a bio.
pub fn encode_theme_colors(colors: [u32; 2]) -> String {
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

/// Decodes the "3y3" a bio holds, if it has one: the colours the text
/// `[#rrggbb,#rrggbb]` encodes, once the private use area is read back to
/// plain characters.
pub fn decode_theme_colors(bio: &str) -> Option<[u32; 2]> {
    let mut ascii = String::new();
    for ch in bio.chars() {
        let cp = ch as u32;
        if (0xe0000..=0xe007f).contains(&cp) {
            ascii.push(char::from_u32(cp - 0xe0000).unwrap());
        }
    }
    parse_theme_colors(&ascii)
}

/// Parses the first `[#rrggbb,#rrggbb]` anywhere in `ascii`, each colour as
/// 1 to 6 hex digits (case-insensitive). Surrounding and trailing text is
/// allowed, matching upstream's `DecodeRegex`.
fn parse_theme_colors(ascii: &str) -> Option<[u32; 2]> {
    let bytes = ascii.as_bytes();
    let mut start = 0;
    while let Some(offset) = ascii[start..].find("[#") {
        let at = start + offset;
        if let Some(colors) = parse_at(bytes, at + 2) {
            return Some(colors);
        }
        start = at + 1;
    }
    None
}

/// Parses `rrggbb,#rrggbb]` starting just after `[#`.
fn parse_at(bytes: &[u8], mut i: usize) -> Option<[u32; 2]> {
    let mut colors = [0u32; 2];
    for (slot, color) in colors.iter_mut().enumerate() {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
            i += 1;
        }
        let digits = i - start;
        if digits == 0 || digits > 6 {
            return None;
        }
        let hex = std::str::from_utf8(&bytes[start..i]).ok()?;
        *color = u32::from_str_radix(hex, 16).ok()?;
        if slot == 0 {
            if bytes.get(i) != Some(&b',') || bytes.get(i + 1) != Some(&b'#') {
                return None;
            }
            i += 2;
        }
    }
    (bytes.get(i) == Some(&b']')).then_some(colors)
}

/// The colours a profile shows under the `nitroFirst` setting: real
/// `theme_colors` win when the setting is on, else the bio's decoded colours
/// win, falling back to the real ones. With the plugin off, only real
/// colours show.
pub fn resolve_theme(real: Option<[u32; 2]>, bio: Option<&str>) -> Option<[u32; 2]> {
    if !enabled() {
        return real;
    }
    let fake = bio.and_then(decode_theme_colors);
    if nitro_first() && real.is_some() {
        real
    } else {
        fake.or(real)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_ascii(s: &str) -> String {
        std::iter::once(' ')
            .chain(
                s.chars()
                    .map(|c| char::from_u32(c as u32 + 0xe0000).unwrap()),
            )
            .collect()
    }

    #[test]
    fn encode_round_trips() {
        let colors = [0x112233u32, 0x445566];
        let encoded = encode_theme_colors(colors);
        assert!(encoded.starts_with(' '));
        assert_eq!(decode_theme_colors(&encoded), Some(colors));
    }

    #[test]
    fn encode_is_exact_3y3() {
        let encoded = encode_theme_colors([0x010203, 0xabcdef]);
        assert_eq!(encoded, encode_ascii("[#010203,#abcdef]"));
    }

    #[test]
    fn decode_reads_a_bio() {
        let colors = [0x112233u32, 0x445566];
        let encoded = encode_theme_colors(colors);
        let bio = format!("hello {encoded} world");
        assert_eq!(decode_theme_colors(&bio), Some(colors));
    }

    #[test]
    fn decode_without_encoding() {
        assert_eq!(decode_theme_colors("no colours here"), None);
        assert_eq!(decode_theme_colors(""), None);
    }

    #[test]
    fn decode_accepts_one_to_six_hex_digits_anywhere() {
        assert_eq!(decode_theme_colors(&encode_ascii("[#1,#2]")), Some([1, 2]));
        // Surrounding ASCII and trailing content after `]` are tolerated.
        assert_eq!(
            decode_theme_colors(&encode_ascii("x [#aBcDeF,#123]trailing")),
            Some([0xabcdef, 0x123])
        );
        // Junk before the first encoding is tolerated, and a malformed first
        // attempt falls through to the next valid one.
        assert_eq!(
            decode_theme_colors(&encode_ascii("junk [#zzz] [#f,#0]")),
            Some([0xf, 0])
        );
    }

    #[test]
    fn decode_takes_the_first_of_several_encodings() {
        let first = encode_theme_colors([0x111111, 0x222222]);
        let second = encode_theme_colors([0x333333, 0x444444]);
        let bio = format!("{first} words {second}");
        assert_eq!(decode_theme_colors(&bio), Some([0x111111, 0x222222]));
    }

    #[test]
    fn encode_covers_the_message_and_its_spacing() {
        let encoded = encode_theme_colors([0, 0xabcdef]);
        let mut chars = encoded.chars();
        assert_eq!(chars.next(), Some(' '), "one plain space precedes the tag");
        let decoded: String = chars
            .inspect(|ch| assert!((0xe0000..=0xe007f).contains(&(*ch as u32))))
            .map(|ch| char::from_u32(ch as u32 - 0xe0000).unwrap())
            .collect();
        assert_eq!(decoded, "[#000000,#abcdef]");
    }

    #[test]
    fn decode_reads_uppercase_and_extremes() {
        assert_eq!(
            decode_theme_colors(&encode_ascii("[#ABCDEF,#FFFFFF]")),
            Some([0xabcdef, 0xffffff])
        );
        assert_eq!(
            decode_theme_colors(&encode_ascii("[#000000,#000000]")),
            Some([0, 0])
        );
    }

    #[test]
    fn decode_ignores_plain_text_and_other_planes() {
        // Only the private-use tag block is read, not ordinary text that
        // happens to spell the encoding.
        assert_eq!(decode_theme_colors("[#112233,#445566]"), None);
        // A character outside the 0xe0000..=0xe007f block is not read back.
        let mut bio = encode_theme_colors([0x010203, 0x040506]);
        bio.push('\u{e0080}');
        assert_eq!(decode_theme_colors(&bio), Some([0x010203, 0x040506]));
    }

    #[test]
    fn decode_rejects_incomplete_and_empty_forms() {
        assert_eq!(decode_theme_colors(&encode_ascii("[#,#]")), None);
        assert_eq!(decode_theme_colors(&encode_ascii("[#12,#34")), None);
        assert_eq!(
            decode_theme_colors(&encode_ascii("[#123456,#123]x")),
            Some([0x123456, 0x123])
        );
    }

    #[test]
    fn encode_of_colours_above_six_digits_does_not_decode() {
        // Like upstream, `padStart(6)` does not truncate and the decode regex
        // takes at most six hex digits each: a crafted 7-digit colour does
        // not round trip.
        let encoded = encode_theme_colors([0x1000000, 1]);
        assert_eq!(decode_theme_colors(&encoded), None);
    }

    #[test]
    fn decode_rejects_invalid() {
        assert_eq!(
            decode_theme_colors(&encode_ascii("[#123456,#1234567]")),
            None
        );
        assert_eq!(decode_theme_colors(&encode_ascii("[#123456,#]")), None);
        assert_eq!(decode_theme_colors(&encode_ascii("[#123456;123]")), None);
    }

    #[test]
    fn nitro_first_picks_real_colours_and_otherwise_fake() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let real = Some([0x111111, 0x222222]);
        let fake_bio = encode_theme_colors([0x333333, 0x444444]);
        set_enabled(true);
        set_nitro_first(true);
        assert_eq!(resolve_theme(real, Some(&fake_bio)), real);
        assert_eq!(resolve_theme(real, None), real);
        set_nitro_first(false);
        assert_eq!(
            resolve_theme(real, Some(&fake_bio)),
            Some([0x333333, 0x444444])
        );
        assert_eq!(resolve_theme(real, Some("plain")), real);
        set_nitro_first(true);
        set_enabled(false);
        assert_eq!(resolve_theme(None, Some(&fake_bio)), None);
        assert_eq!(resolve_theme(None, Some("plain")), None);
    }

    #[test]
    fn resolve_theme_without_real_colours_uses_the_bio() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let real = Some([0x111111, 0x222222]);
        let fake_bio = encode_theme_colors([0x333333, 0x444444]);
        let fake = Some([0x333333, 0x444444]);
        set_enabled(true);
        set_nitro_first(true);
        assert_eq!(resolve_theme(None, Some(&fake_bio)), fake);
        assert_eq!(resolve_theme(None, Some("plain")), None);
        set_nitro_first(false);
        assert_eq!(resolve_theme(None, Some(&fake_bio)), fake);
        // Off, nitroFirst makes no difference: the bio is not read at all.
        set_enabled(false);
        assert_eq!(resolve_theme(None, Some(&fake_bio)), None);
        assert_eq!(resolve_theme(real, Some(&fake_bio)), real);
        set_nitro_first(true);
    }
}
