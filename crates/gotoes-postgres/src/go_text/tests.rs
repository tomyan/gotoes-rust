//! Tests for Go's JSON strings against what Go writes, held in
//! `golden/postgres_records.json`, and for `go_quote::quote`, which writes
//! the id in a checkpoint error, against the same table.

use super::{json_string, unquote};
use crate::go_quote::quote;
use crate::golden_tests::golden;

#[test]
fn every_golden_string_is_quoted_as_the_q_verb_quotes_it() {
    for case in golden().go_quote {
        assert_eq!(quote(&case.input), case.output, "{:?}", case.input);
    }
}

#[test]
fn every_golden_string_is_encoded_as_go_encodes_a_json_string() {
    for case in golden().json_string {
        assert_eq!(json_string(&case.input), case.output, "{:?}", case.input);
    }
}

#[test]
fn every_golden_json_string_decodes_to_the_string_it_was_made_from() {
    for case in golden().json_string {
        assert_eq!(unquote(&case.output), case.input, "{:?}", case.output);
    }
}

#[test]
fn quote_writes_each_class_of_character_in_its_own_form() {
    assert_eq!(quote("a\"b\\c"), r#""a\"b\\c""#);
    assert_eq!(quote("\u{7}\u{8}\u{c}\n\r\t\u{b}"), r#""\a\b\f\n\r\t\v""#);
    assert_eq!(quote("\u{0}\u{1f}\u{7f}"), r#""\x00\x1f\x7f""#);
    assert_eq!(quote("\u{80}\u{a0}\u{ffff}"), r#""\u0080\u00a0\uffff""#);
    assert_eq!(quote("\u{e0001}\u{10ffff}"), r#""\U000e0001\U0010ffff""#);
    assert_eq!(
        quote(" ~'e\u{301}\u{e9}\u{10000}"),
        "\" ~'e\u{301}\u{e9}\u{10000}\""
    );
}

#[test]
fn json_string_writes_each_class_of_character_in_its_own_form() {
    assert_eq!(json_string("a\"b\\c/"), r#""a\"b\\c/""#);
    assert_eq!(json_string("\u{8}\u{c}\n\r\t"), r#""\b\f\n\r\t""#);
    assert_eq!(
        json_string("\u{0}\u{7}\u{b}\u{1f}"),
        r#""\u0000\u0007\u000b\u001f""#
    );
    assert_eq!(json_string("<>&"), r#""\u003c\u003e\u0026""#);
    assert_eq!(json_string("\u{2028}\u{2029}"), r#""\u2028\u2029""#);
    assert_eq!(
        json_string(" \u{7f}\u{2027}\u{202a}\u{e9}"),
        "\" \u{7f}\u{2027}\u{202a}\u{e9}\""
    );
}

#[test]
fn unquote_reads_each_escape() {
    assert_eq!(unquote(r#""a\"b\\c\/d""#), "a\"b\\c/d");
    assert_eq!(unquote(r#""\b\f\n\r\t""#), "\u{8}\u{c}\n\r\t");
    assert_eq!(unquote(r#""\u0041\u00e9\u20AC""#), "A\u{e9}\u{20ac}");
    assert_eq!(unquote(r#""a\u0041b\u0042""#), "aAbB");
    assert_eq!(unquote("\"plain \u{e9}\""), "plain \u{e9}");
    assert_eq!(unquote(r#""""#), "");
}

#[test]
fn unquote_joins_a_surrogate_pair_and_replaces_a_lone_surrogate() {
    for (literal, decoded) in [
        (r#""\ud83d\ude9a""#, "\u{1f69a}"),
        (r#""\ud800""#, "\u{fffd}"),
        (r#""\udc00""#, "\u{fffd}"),
        (r#""\udfff""#, "\u{fffd}"),
        (r#""\ud800x""#, "\u{fffd}x"),
        (r#""\ud800\u0041""#, "\u{fffd}A"),
        (r#""\ud800\ud83d\ude9a""#, "\u{fffd}\u{1f69a}"),
        (r#""\ude9a\ud83d""#, "\u{fffd}\u{fffd}"),
        (r#""\udc00\udc00""#, "\u{fffd}\u{fffd}"),
        (r#""\ud7ff\ue000""#, "\u{d7ff}\u{e000}"),
        (r#""\udbff\udfff""#, "\u{10ffff}"),
        (r#""\ud800\udc00""#, "\u{10000}"),
        (r#""\ud800\udbff""#, "\u{fffd}\u{fffd}"),
        (r#""\udbff\ue000""#, "\u{fffd}\u{e000}"),
        (r#""\ud800\n""#, "\u{fffd}\n"),
    ] {
        assert_eq!(unquote(literal), decoded, "{literal}");
    }
}
