//! Idempotency tests: Go's own cases, and one test for each rule of
//! `equal_json` that a reader of the Go code has to work out. The tables
//! in `table_tests.rs` hold Go's answers for many more texts.

use super::{EventContent, IdempotencyConflictReason, equal_json, idempotency_conflict_reason};

/// Asserts the answer for a pair in both argument orders.
fn assert_equal_json(left: &str, right: &str, equal: bool) {
    assert_eq!(
        equal_json(left.as_bytes(), right.as_bytes()),
        equal,
        "{left} and {right}"
    );
    assert_eq!(
        equal_json(right.as_bytes(), left.as_bytes()),
        equal,
        "{right} and {left}"
    );
}

fn reason(
    prepared_schema_type: &str,
    prepared_data: &str,
    stored_schema_type: &str,
    stored_data: &str,
) -> Option<IdempotencyConflictReason> {
    let prepared = EventContent {
        schema_type: prepared_schema_type,
        data: prepared_data.as_bytes(),
    };
    let stored = EventContent {
        schema_type: stored_schema_type,
        data: stored_data.as_bytes(),
    };
    idempotency_conflict_reason(prepared, stored)
}

// Go: TestIdempotencyConflictReason_GivenStoredAndPreparedContent_WhenCompared_ThenClassifiesTheDuplicate,
// case "identical JSON with different object order and numeric notation".
#[test]
fn given_identical_json_with_different_object_order_and_numeric_notation_then_no_reason() {
    assert_eq!(
        reason(
            "event_v1",
            r#"{"count":1e0,"message":"same"}"#,
            "event_v1",
            r#"{"message": "same", "count": 1.0}"#
        ),
        None
    );
}

// Go: the same test, case "different large integer payload".
#[test]
fn given_a_different_large_integer_payload_then_the_payload_differs() {
    let found = reason(
        "event_v1",
        r#"{"count":9007199254740992}"#,
        "event_v1",
        r#"{"count":9007199254740993}"#,
    );
    assert_eq!(found, Some(IdempotencyConflictReason::PayloadDiffers));
    assert_eq!(
        found.map(|found| found.to_string()).as_deref(),
        Some("payload differs")
    );
}

// Go: the same test, case "different schema type with identical payload".
#[test]
fn given_a_different_schema_type_with_identical_payload_then_the_schema_type_differs() {
    let found = reason(
        "event_v2",
        r#"{"message":"same"}"#,
        "event_v1",
        r#"{"message":"same"}"#,
    );
    assert_eq!(found, Some(IdempotencyConflictReason::SchemaTypeDiffers));
    assert_eq!(
        found.map(|found| found.to_string()).as_deref(),
        Some("schema type differs")
    );
}

#[test]
fn given_a_schema_type_and_a_payload_that_both_differ_then_the_schema_type_is_the_reason() {
    let found = reason(
        "quote_received_v2",
        r#"{"carrier":"north"}"#,
        "quote_received_v1",
        r#"{"carrier":"south"}"#,
    );
    assert_eq!(found, Some(IdempotencyConflictReason::SchemaTypeDiffers));
}

#[test]
fn given_the_same_bytes_that_are_not_json_then_the_payload_differs() {
    let found = reason("quote_received_v1", "{", "quote_received_v1", "{");
    assert_eq!(found, Some(IdempotencyConflictReason::PayloadDiffers));
    let empty = reason("quote_received_v1", "", "quote_received_v1", "");
    assert_eq!(empty, Some(IdempotencyConflictReason::PayloadDiffers));
}

#[test]
fn given_a_quote_with_its_keys_reordered_and_its_price_rewritten_then_it_is_equal() {
    let stored = r#"{"carrier":"north","price":12.5}"#;
    assert_equal_json(stored, r#"{ "price": 1.25e1, "carrier": "north" }"#, true);
    assert_equal_json(stored, r#"{"carrier":"north","price":12.6}"#, false);
    assert_equal_json(stored, r#"{"carrier":"south","price":12.5}"#, false);
    assert_equal_json(stored, r#"{"carrier":"north","price":"12.5"}"#, false);
    assert_equal_json(
        stored,
        r#"{"carrier":"north","price":12.5,"days":2}"#,
        false,
    );
}

#[test]
fn given_arrays_then_order_and_length_matter() {
    assert_equal_json("[1,2,3]", "[ 1.0 , 2e0 , 30e-1 ]", true);
    assert_equal_json("[1,2,3]", "[1,3,2]", false);
    assert_equal_json("[1,2]", "[1,2,3]", false);
    assert_equal_json("[]", "[[]]", false);
}

#[test]
fn given_numbers_beyond_a_float_then_they_are_compared_exactly() {
    assert_equal_json("9007199254740992", "9007199254740993", false);
    assert_equal_json("9007199254740992", "9.007199254740992e15", true);
    assert_equal_json("0.1", "0.1000000000000000055511151231257827", false);
    assert_equal_json("1e400", "10e399", true);
    assert_equal_json("1e400", "1e401", false);
    assert_equal_json("-0", "0", true);
    assert_equal_json("-0.0e7", "0", true);
    assert_equal_json("1", "-1", false);
}

#[test]
fn given_a_key_written_twice_then_the_last_value_is_the_one_compared() {
    assert_equal_json(r#"{"a":1,"a":2}"#, r#"{"a":2}"#, true);
    assert_equal_json(r#"{"a":1,"a":2}"#, r#"{"a":1}"#, false);
    assert_equal_json(r#"{"a":1,"b":2,"a":3}"#, r#"{"b":2,"a":3}"#, true);
    // The value dropped must still be JSON.
    assert_equal_json(r#"{"a":x,"a":2}"#, r#"{"a":2}"#, false);
}

#[test]
fn given_a_text_that_is_not_one_json_value_then_it_is_unequal_to_everything_and_itself() {
    for text in [
        "",
        " ",
        "{",
        "nul",
        "01",
        "1 2",
        "{} {}",
        "[1,]",
        "null x",
        r#"{"a":1,}"#,
    ] {
        assert_equal_json(text, text, false);
        assert_equal_json(text, "null", false);
    }
    assert_equal_json(" null\n", "null", true);
}

#[test]
fn given_an_exponent_gos_big_rat_refuses_then_only_the_same_text_is_equal() {
    // A power of ten beyond a million either way is refused.
    assert_equal_json("1e1000000", "10e999999", true);
    assert_equal_json("1e1000001", "1e1000001", true);
    assert_equal_json("1e1000001", "1E1000001", false);
    assert_equal_json("1e1000001", "10e1000000", false);
    // The digits after the point count against the exponent.
    assert_equal_json("1.0e1000001", "10e1000000", true);
    assert_equal_json("1e-1000000", "0.1e-999999", true);
    assert_equal_json("1e-1000001", "0.1e-1000000", false);
    // Zero has no such limit, until the exponent does not fit 64 bits.
    assert_equal_json("0e1000001", "0", true);
    assert_equal_json("0e9223372036854775807", "0", true);
    assert_equal_json("0e9223372036854775808", "0", false);
    assert_equal_json("0e9223372036854775808", "0e9223372036854775808", true);
    assert_equal_json("0e9223372036854775808", "0E9223372036854775808", false);
}

#[test]
fn given_strings_then_escapes_are_decoded_and_what_is_not_unicode_is_replaced() {
    assert_equal_json(r#""\u00e9""#, r#""é""#, true);
    assert_equal_json(r#""e\u0301""#, r#""é""#, false);
    assert_equal_json(r#""\ud83d\ude00""#, r#""😀""#, true);
    assert_equal_json(
        r#""\/\b\f\n\r\t""#,
        r#""/\u0008\u000c\u000a\u000d\u0009""#,
        true,
    );
    // A surrogate escape without its pair is U+FFFD, as is each byte that
    // is not UTF-8.
    assert_equal_json(r#""\ud83d""#, r#""\ufffd""#, true);
    assert_equal_json(r#""\ude00\ud83d""#, r#""\ufffd\ufffd""#, true);
    assert!(equal_json(b"\"\xe2\x82\"", br#""\ufffd\ufffd""#));
    assert!(!equal_json(b"\"\xe2\x82\"", br#""\ufffd""#));
    assert_equal_json(r#"{"\ud800":1,"\udc00":2}"#, r#"{"\ufffd":2}"#, true);
}

#[test]
fn given_values_nested_to_gos_limit_of_ten_thousand_then_one_level_more_is_refused() {
    let nested =
        |depth: usize, leaf: &str| ["[".repeat(depth), leaf.to_owned(), "]".repeat(depth)].concat();
    assert_equal_json(&nested(10_000, "1"), &nested(10_000, "1.0"), true);
    assert_equal_json(&nested(10_000, "1"), &nested(10_000, "2"), false);
    assert_equal_json(&nested(10_001, "1"), &nested(10_001, "1"), false);
    assert_equal_json(&nested(9_999, "[]"), &nested(10_000, ""), true);
    assert_equal_json(&nested(10_000, "[]"), &nested(10_000, "[]"), false);
}

// From the adversary review of 4742460: the limit is on arrays and objects
// open at once, not on how many a value holds.
#[test]
fn given_more_than_ten_thousand_arrays_or_objects_side_by_side_then_the_value_is_json() {
    let row =
        |item: &str, last: &str| ["[", &format!("{item},").repeat(10_001), last, "]"].concat();
    assert_equal_json(&row("[]", "[]"), &row("[ ]", "[]"), true);
    assert_equal_json(&row("[]", "[]"), &row("[]", "[0]"), false);
    assert_equal_json(&row("{}", "{}"), &row("{ }", "{}"), true);
    assert_equal_json(&row("{}", "{}"), &row("{}", r#"{"a":1}"#), false);
    assert_equal_json(&row("{}", "{}"), &row("[]", "[]"), false);
}

// From the adversary review of 4742460.
#[test]
fn given_a_value_written_over_several_lines_then_it_equals_its_one_line_form() {
    let one_line = r#"{"a":1,"b":[1,2]}"#;
    let crlf = "{\r\n  \"a\": 1,\r\n  \"b\": [\r\n    1,\r\n    2\r\n  ]\r\n}\r\n";
    let tabs = "{\n\t\"a\" : 1 ,\n\t\"b\" : [\n\t\t1 ,\n\t\t2\n\t]\n}\n";
    let returns = "{\r\"b\"\r:\r[\r1\r,\r2\r]\r,\r\"a\"\r:\r1\r}";
    for written in [crlf, tabs, returns] {
        assert_equal_json(written, one_line, true);
        assert_equal_json(written, r#"{"a":1,"b":[1,3]}"#, false);
    }
    for not_space in ["\u{c}", "\u{b}", "\u{a0}", "\u{feff}"] {
        let after = format!("null{not_space}");
        let inside = format!("[1{not_space}]");
        assert_equal_json(&after, &after, false);
        assert_equal_json(&inside, &inside, false);
    }
}

// From the adversary review of 4742460.
#[test]
fn given_a_number_gos_big_rat_refuses_then_what_follows_it_is_not_part_of_it() {
    assert_equal_json("1e1000001 ", "1e1000001", true);
    assert_equal_json("[1e1000001 ]", "[1e1000001]", true);
    assert_equal_json("[ 1e1000001 , 2 ]", "[1e1000001,2]", true);
    assert_equal_json("[1e1000001,2]", "[1e1000001,3]", false);
    assert_equal_json(r#"{"a":1e1000001,"b":1}"#, r#"{"b":1,"a":1e1000001}"#, true);
}

// From the adversary review of 4742460.
#[test]
fn given_schema_types_of_which_one_is_empty_or_has_white_space_then_the_schema_type_differs() {
    let differs = Some(IdempotencyConflictReason::SchemaTypeDiffers);
    assert_eq!(reason("quote_received_v1", "{}", "", "{}"), differs);
    assert_eq!(reason("", "{}", "quote_received_v1", "{}"), differs);
    assert_eq!(
        reason(" quote_received_v1", "{}", "quote_received_v1", "{}"),
        differs
    );
    assert_eq!(
        reason("quote_received_v1", "{}", "quote_received_v1 ", "{}"),
        differs
    );
    assert_eq!(reason("", "{}", "", "{}"), None);
}
