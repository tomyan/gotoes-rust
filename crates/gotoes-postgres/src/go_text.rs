//! A string in JSON as Go's `encoding/json` encodes and decodes it, which
//! the payloads of the store's own rows hold.

#[cfg(test)]
mod tests;

/// Encodes `text` as a JSON string as Go's `encoding/json` does: besides
/// what JSON requires, `<`, `>`, `&`, U+2028 and U+2029 are written as
/// `\u` escapes.
pub(crate) fn json_string(text: &str) -> String {
    let mut encoded = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => encoded.push_str("\\\""),
            '\\' => encoded.push_str("\\\\"),
            '\u{8}' => encoded.push_str("\\b"),
            '\u{c}' => encoded.push_str("\\f"),
            '\n' => encoded.push_str("\\n"),
            '\r' => encoded.push_str("\\r"),
            '\t' => encoded.push_str("\\t"),
            '\0'..='\u{1f}' | '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => {
                encoded.push_str(&four_digit_escape(character));
            }
            _ => encoded.push(character),
        }
    }
    encoded.push('"');
    encoded
}

/// The `\\u` escape with four hexadecimal digits for a character below
/// U+10000.
fn four_digit_escape(character: char) -> String {
    format!("\\u{:04x}", u32::from(character))
}

/// Decodes a JSON string literal, quotes included, as Go's decoder does: a
/// `\u` escape that is half of a surrogate pair without its other half
/// becomes U+FFFD. `literal` must be a valid JSON string; what follows an
/// escape that is not one is dropped.
pub(crate) fn unquote(literal: &str) -> String {
    let inner = literal
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(literal);
    let mut decoded = String::new();
    let mut rest = inner;
    while let Some(at) = rest.find('\\') {
        decoded.push_str(&rest[..at]);
        let Some((character, after)) = escaped(&rest[at + 1..]) else {
            return decoded;
        };
        decoded.push(character);
        rest = after;
    }
    decoded.push_str(rest);
    decoded
}

/// The character an escape names and the text after the escape. `text`
/// begins after the backslash.
fn escaped(text: &str) -> Option<(char, &str)> {
    let mut characters = text.chars();
    let character = match characters.next()? {
        'b' => '\u{8}',
        'f' => '\u{c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'u' => return unicode_escape(characters.as_str()),
        other => other,
    };
    Some((character, characters.as_str()))
}

/// The character a `\u` escape names and the text after it. `text` begins
/// at the four hexadecimal digits. A high surrogate followed by the escape
/// of a low surrogate is one character with it.
fn unicode_escape(text: &str) -> Option<(char, &str)> {
    let (unit, after) = code_unit(text)?;
    if let Some(character) = char::from_u32(unit) {
        return Some((character, after));
    }
    let pair = after
        .strip_prefix("\\u")
        .and_then(code_unit)
        .filter(|(low, _)| unit < 0xdc00 && (0xdc00..0xe000).contains(low));
    Some(match pair {
        Some((low, after_pair)) => {
            let code = 0x1_0000 + ((unit - 0xd800) << 10) + (low - 0xdc00);
            (char::from_u32(code)?, after_pair)
        }
        None => (char::REPLACEMENT_CHARACTER, after),
    })
}

/// The UTF-16 code unit four hexadecimal digits name and the text after
/// them.
fn code_unit(text: &str) -> Option<(u32, &str)> {
    let (digits, after) = text.split_at_checked(4)?;
    Some((u32::from_str_radix(digits, 16).ok()?, after))
}
