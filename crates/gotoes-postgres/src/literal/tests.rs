//! Tests for SQL literal quoting against what `lib/pq`'s `QuoteLiteral`
//! writes, held in `golden/postgres_records.json`.

use super::quote_literal;
use crate::golden_tests::golden;

#[test]
fn every_golden_string_is_quoted_as_lib_pq_quotes_it() {
    for case in golden().quote_literal {
        assert_eq!(quote_literal(&case.input), case.output, "{:?}", case.input);
    }
}

#[test]
fn a_quote_is_doubled() {
    assert_eq!(quote_literal("north's quote"), "'north''s quote'");
    assert_eq!(quote_literal("''"), "''''''");
}

#[test]
fn a_backslash_is_doubled_and_the_literal_gets_a_space_and_an_e() {
    assert_eq!(quote_literal(r"a\b"), r" E'a\\b'");
    assert_eq!(quote_literal(r"\"), r" E'\\'");
}

#[test]
fn a_literal_without_a_backslash_has_no_prefix() {
    assert_eq!(quote_literal("1ms"), "'1ms'");
    assert_eq!(quote_literal(""), "''");
    assert_eq!(quote_literal("E"), "'E'");
}

#[test]
fn a_quote_and_a_backslash_together_are_both_doubled() {
    assert_eq!(quote_literal(r"\'"), r" E'\\'''");
    assert_eq!(quote_literal(r"it's a\b"), r" E'it''s a\\b'");
}
