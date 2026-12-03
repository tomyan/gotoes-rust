//! The text Go's `%q` verb writes, for a string (`strconv.Quote`) and for one
//! character (`strconv.QuoteRune`). Go's error texts hold a table name, a
//! refused character, a checkpoint id and a column's default in this form,
//! and the Rust errors have Go's text word for word. Which characters are
//! printed and which escaped is decided by [`NOT_PRINTABLE`], a table
//! written from Go, so the text follows Go's Unicode version and not Rust's.

use crate::go_quote_table::NOT_PRINTABLE;

/// What Go's `%q` writes for a string: `strconv.Quote`.
pub(crate) fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        push_escaped(&mut quoted, character, '"');
    }
    quoted.push('"');
    quoted
}

/// What Go's `%q` writes for one character: `strconv.QuoteRune`.
pub(crate) fn quote_char(character: char) -> String {
    let mut quoted = String::from('\'');
    push_escaped(&mut quoted, character, '\'');
    quoted.push('\'');
    quoted
}

/// Appends one character as Go writes it between two `delimiter`s: the
/// delimiter or a backslash after a backslash, a printable character as it
/// is, and any other as the escape Go chooses for it: a letter for the seven
/// control characters that have one, two hex digits for any other character
/// below U+0080, four hex digits below U+10000, and eight from there.
fn push_escaped(quoted: &mut String, character: char, delimiter: char) {
    let code = u32::from(character);
    match character {
        _ if character == delimiter || character == '\\' => quoted.extend(['\\', character]),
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

#[cfg(test)]
mod tests;
