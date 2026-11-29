//! The text Go's `%q` verb writes. Go's table name errors hold the table
//! name and the refused character in that form, and the Rust errors have
//! Go's text word for word.

/// What Go's `%q` writes for a string: `strconv.Quote`.
pub(crate) fn quote(text: &str) -> String {
    let mut quoted = String::from('"');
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
/// delimiter and the backslash after a backslash, a character Go prints as
/// it is, and any other as an escape.
fn push_escaped(quoted: &mut String, character: char, delimiter: char) {
    if character == delimiter || character == '\\' {
        quoted.push('\\');
        quoted.push(character);
    } else if is_printable(character) {
        quoted.push(character);
    } else {
        quoted.push_str(&escape(character));
    }
}

/// The escape Go writes for a character it does not print: a letter for the
/// seven control characters that have one, two hex digits for any other
/// character below U+0020 and for U+007F, four hex digits below U+10000,
/// and eight from there.
fn escape(character: char) -> String {
    let code = u32::from(character);
    match character {
        '\x07' => "\\a".to_owned(),
        '\x08' => "\\b".to_owned(),
        '\x0c' => "\\f".to_owned(),
        '\n' => "\\n".to_owned(),
        '\r' => "\\r".to_owned(),
        '\t' => "\\t".to_owned(),
        '\x0b' => "\\v".to_owned(),
        '\0'..='\x7f' => format!("\\x{code:02x}"),
        '\u{80}'..='\u{ffff}' => format!("\\u{code:04x}"),
        _ => format!("\\U{code:08x}"),
    }
}

/// Whether Go prints the character as it is: `strconv.IsPrint`, which is
/// true for letters, marks, numbers, punctuation, symbols and the ASCII
/// space. Below U+0080 those are U+0020 to U+007E. From U+0080 the standard
/// library is asked: `str::escape_debug` escapes a character that is not
/// the first of its string only when the character is not printable, by the
/// same definition, so a character it writes as one character is printable.
/// Go and Rust take the definition from the Unicode version each was built
/// with, and differ on a character that only the later version assigns.
fn is_printable(character: char) -> bool {
    if character.is_ascii() {
        return (' '..='~').contains(&character);
    }
    let after_another = String::from_iter(['a', character]);
    after_another.escape_debug().count() == after_another.chars().count()
}
