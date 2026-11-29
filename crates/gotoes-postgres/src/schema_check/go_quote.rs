//! Go's `%q` for a string: the text in double quotes with Go's escapes. Go
//! prints a column's default with it, so the refusal's text depends on it.

use super::go_quote_table::NOT_PRINTABLE;

/// `text` as Go's `fmt.Sprintf("%q", text)` writes it (`strconv.Quote`).
pub(super) fn go_quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        push_escaped(&mut quoted, character);
    }
    quoted.push('"');
    quoted
}

/// Appends one character as `strconv.Quote` writes it: a quote or backslash
/// after a backslash, a printable character as it is, and any other as the
/// escape Go chooses for it.
fn push_escaped(quoted: &mut String, character: char) {
    let code = u32::from(character);
    match character {
        '"' | '\\' => quoted.extend(['\\', character]),
        _ if is_print(code) => quoted.push(character),
        '\u{07}' => quoted.push_str("\\a"),
        '\u{08}' => quoted.push_str("\\b"),
        '\u{0c}' => quoted.push_str("\\f"),
        '\n' => quoted.push_str("\\n"),
        '\r' => quoted.push_str("\\r"),
        '\t' => quoted.push_str("\\t"),
        '\u{0b}' => quoted.push_str("\\v"),
        '\u{00}'..='\u{7f}' => push_escape(quoted, 'x', code, 2),
        '\u{80}'..='\u{ffff}' => push_escape(quoted, 'u', code, 4),
        _ => push_escape(quoted, 'U', code, 8),
    }
}

/// Appends a backslash, `letter`, and `code` as `digits` lower-case
/// hexadecimal digits.
fn push_escape(quoted: &mut String, letter: char, code: u32, digits: u32) {
    quoted.extend(['\\', letter]);
    let nibbles = (0..digits)
        .rev()
        .map(|position| (code >> (position * 4)) & 0xf);
    quoted.extend(nibbles.filter_map(|nibble| char::from_digit(nibble, 16)));
}

/// Go's `strconv.IsPrint`: a letter, mark, number, punctuation, symbol or
/// the ASCII space, by the Unicode tables of the Go release.
fn is_print(code: u32) -> bool {
    match code {
        0x20..=0x7e => true,
        0x00..=0x7f => false,
        _ => !NOT_PRINTABLE
            .chunks_exact(2)
            .any(|range| matches!(range, &[start, end] if start <= code && code <= end)),
    }
}
