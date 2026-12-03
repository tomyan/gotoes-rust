//! Tests for the `%q` forms. Go's `strconv.Quote` and `strconv.QuoteRune`
//! are the reference. The texts for ASCII names and for the bytes 0x00 to
//! 0x7F are also in `golden/postgres_names.json`, which Go wrote; the others
//! (characters outside ASCII, U+0080, U+FFFF and the two longer strings) are
//! what Go 1.24's `strconv.Quote` and `strconv.QuoteRune` return for them,
//! written here by hand so that each form of escape has a named case.

use crate::go_quote::{quote, quote_char};

#[test]
fn a_string_of_printable_characters_is_written_between_double_quotes() {
    assert_eq!(quote("events"), r#""events""#);
    assert_eq!(quote(""), r#""""#);
    assert_eq!(quote("my events ~"), r#""my events ~""#);
    assert_eq!(
        quote("evénements 日本語 😀 €"),
        "\"evénements 日本語 😀 €\""
    );
}

#[test]
fn a_double_quote_and_a_backslash_are_escaped_in_a_string_and_a_single_quote_is_not() {
    assert_eq!(quote(r#"my"events"#), r#""my\"events""#);
    assert_eq!(quote(r"ev\ents"), r#""ev\\ents""#);
    assert_eq!(quote("my'events"), r#""my'events""#);
}

#[test]
fn a_single_quote_and_a_backslash_are_escaped_in_a_character_and_a_double_quote_is_not() {
    assert_eq!(quote_char('\''), r"'\''");
    assert_eq!(quote_char('\\'), r"'\\'");
    assert_eq!(quote_char('"'), r#"'"'"#);
    assert_eq!(quote_char('E'), "'E'");
    assert_eq!(quote_char(' '), "' '");
    assert_eq!(quote_char('~'), "'~'");
}

#[test]
fn the_seven_control_characters_go_names_are_written_by_name() {
    assert_eq!(quote("\x07\x08\x0c\n\r\t\x0b"), r#""\a\b\f\n\r\t\v""#);
    assert_eq!(quote_char('\n'), r"'\n'");
}

#[test]
fn any_other_control_character_below_0x80_is_written_as_two_hex_digits() {
    assert_eq!(quote("\0"), r#""\x00""#);
    assert_eq!(quote("\x1b"), r#""\x1b""#);
    assert_eq!(quote("\x1f"), r#""\x1f""#);
    assert_eq!(quote("\x7f"), r#""\x7f""#);
    assert_eq!(quote_char('\x7f'), r"'\x7f'");
}

#[test]
fn a_character_go_does_not_print_is_written_as_four_hex_digits_below_0x10000() {
    // U+0080 is the first character past the two-digit form.
    let escaped = [
        ('\u{80}', "0080"),
        ('\u{85}', "0085"),
        ('\u{a0}', "00a0"),
        ('\u{ad}', "00ad"),
        ('\u{378}', "0378"),
        ('\u{200b}', "200b"),
        ('\u{2028}', "2028"),
        ('\u{3000}', "3000"),
        ('\u{e000}', "e000"),
        ('\u{feff}', "feff"),
        ('\u{ffff}', "ffff"),
    ];

    for (character, digits) in escaped {
        let text = format!("ev{character}ents");
        assert_eq!(quote(&text), format!(r#""ev\u{digits}ents""#));
        assert_eq!(quote_char(character), format!(r"'\u{digits}'"));
    }
}

#[test]
fn a_character_go_does_not_print_is_written_as_eight_hex_digits_from_0x10000() {
    let escaped = [
        ('\u{e0001}', "000e0001"),
        ('\u{f0000}', "000f0000"),
        ('\u{10ffff}', "0010ffff"),
    ];

    for (character, digits) in escaped {
        let text = format!("ev{character}ents");
        assert_eq!(quote(&text), format!(r#""ev\U{digits}ents""#));
        assert_eq!(quote_char(character), format!(r"'\U{digits}'"));
    }
}

#[test]
fn a_combining_mark_is_printed_wherever_it_stands() {
    // Rust's own escaping writes a combining mark at the start of a string
    // as an escape; Go prints it.
    assert_eq!(quote("\u{301}events"), "\"\u{301}events\"");
    assert_eq!(quote("ev\u{301}ents"), "\"ev\u{301}ents\"");
    assert_eq!(quote_char('\u{301}'), "'\u{301}'");
}

#[test]
fn the_replacement_character_is_printed() {
    assert_eq!(quote("ev\u{fffd}ents"), "\"ev\u{fffd}ents\"");
}

#[test]
fn a_character_assigned_after_go_s_unicode_version_is_written_as_an_escape() {
    // U+1C89 CYRILLIC CAPITAL LETTER TJE was assigned in Unicode 16. Go
    // 1.24 has Unicode 15 and escapes it: strconv.Quote("ev\u1c89ents") is
    // "ev\u1c89ents" and strconv.QuoteRune('\u1c89') is '\u1c89', checked
    // with go1.24.7. Rust 1.97 has Unicode 17 and would print it.
    assert_eq!(quote("ev\u{1c89}ents"), r#""ev\u1c89ents""#);
    assert_eq!(quote_char('\u{1c89}'), r"'\u1c89'");
}
