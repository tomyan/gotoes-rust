//! Bytes written as Go's `%q` verb writes them, for the error texts in which
//! Go quotes a value: the marker refusal that quotes bytes of the encoded
//! data, and the registry's errors, which quote a schema type.

use std::fmt::{self, Write};

/// Bytes as Go's `%q` writes them: in double quotes, a double quote and a
/// backslash after a backslash, the control characters Go names as `\a`,
/// `\b`, `\f`, `\n`, `\r`, `\t` and `\v`, every other ASCII control
/// character and every byte that is not part of a UTF-8 character as `\x`
/// and two hexadecimal digits.
///
/// A UTF-8 character past ASCII is written as it is. Go does so only when
/// its `unicode.IsPrint` table says the character is printable, and writes
/// the others (U+00A0 and U+2028 are two) as `\u` and four digits or `\U`
/// and eight. That table is not held here, so for those characters the text
/// differs from Go's.
pub(crate) struct GoQuoted<'a>(pub(crate) &'a [u8]);

impl fmt::Display for GoQuoted<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_char('"')?;
        for chunk in self.0.utf8_chunks() {
            for character in chunk.valid().chars() {
                write_character(formatter, character)?;
            }
            for byte in chunk.invalid() {
                write!(formatter, "\\x{byte:02x}")?;
            }
        }
        formatter.write_char('"')
    }
}

fn write_character(formatter: &mut fmt::Formatter<'_>, character: char) -> fmt::Result {
    match character {
        '"' | '\\' => write!(formatter, "\\{character}"),
        '\u{7}' => formatter.write_str("\\a"),
        '\u{8}' => formatter.write_str("\\b"),
        '\u{c}' => formatter.write_str("\\f"),
        '\n' => formatter.write_str("\\n"),
        '\r' => formatter.write_str("\\r"),
        '\t' => formatter.write_str("\\t"),
        '\u{b}' => formatter.write_str("\\v"),
        '\0'..='\u{1f}' | '\u{7f}' => write!(formatter, "\\x{:02x}", u32::from(character)),
        _ => formatter.write_char(character),
    }
}
