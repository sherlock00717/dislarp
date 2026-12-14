//! FakeProfileThemes: profile theme colours carried in a bio by a "3y3"
//! encoding, so profiles without Nitro show theme colours.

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

/// Parses `[#rrggbb,#rrggbb]`, each colour as 1 to 6 hex digits.
fn parse_theme_colors(ascii: &str) -> Option<[u32; 2]> {
    let chars: Vec<char> = ascii.chars().collect();
    let mut i = 0;
    if chars.get(i) != Some(&'[') {
        return None;
    }
    i += 1;
    if chars.get(i) != Some(&'#') {
        return None;
    }
    i += 1;
    let mut colors = [0u32; 2];
    for (slot, color) in colors.iter_mut().enumerate() {
        let mut hex = String::new();
        while i < chars.len() && chars[i].is_ascii_hexdigit() {
            hex.push(chars[i]);
            i += 1;
        }
        if hex.is_empty() || hex.len() > 6 {
            return None;
        }
        *color = u32::from_str_radix(&hex, 16).ok()?;
        if slot == 0 {
            if chars.get(i) != Some(&',') {
                return None;
            }
            i += 1;
            if chars.get(i) != Some(&'#') {
                return None;
            }
            i += 1;
        }
    }
    if chars.get(i) != Some(&']') {
        return None;
    }
    Some(colors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_round_trips() {
        let colors = [0x112233u32, 0x445566];
        let encoded = encode_theme_colors(colors);
        assert!(encoded.starts_with(' '));
        assert_eq!(decode_theme_colors(&encoded), Some(colors));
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
}
