//! A strict JSON value: the same value `serde_json` reads, except that a
//! field written twice is refused.

use serde_json::Value;

use super::Strict;

fn strict(text: &str) -> Result<Value, String> {
    serde_json::from_str::<Strict>(text)
        .map(|Strict(value)| value)
        .map_err(|error| error.to_string())
}

#[test]
fn given_json_with_no_field_twice_then_the_value_is_the_one_serde_json_reads() {
    let texts = [
        "null",
        "[null]",
        r#"{"a":null}"#,
        "true",
        "false",
        "0",
        "-7",
        "18446744073709551615",
        "-9223372036854775808",
        "2.5",
        "-0.0",
        "1e3",
        r#""quote""#,
        r#""two\nlines é 引用""#,
        "[]",
        "{}",
        r#"[1,"a",null,[true,[2.5]],{"a":{"b":[{"c":1}]}}]"#,
        r#"{"sequence":12,"reason":"payload differs","detail":{"tries":[1,2],"a":{"a":1}}}"#,
        r#"{"a":1,"A":2,"a ":3,"":4}"#,
    ];
    for text in texts {
        let expected: Value = serde_json::from_str(text).expect("JSON");
        assert_eq!(strict(text), Ok(expected), "{text}");
    }
}

#[test]
fn given_a_field_written_twice_at_any_depth_then_it_is_refused_and_named() {
    let texts = [
        (r#"{"a":1,"a":2}"#, "a"),
        (r#"{"a":1,"a":1}"#, "a"),
        (r#"{"a":1,"b":2,"a":null}"#, "a"),
        (r#"{"outer":{"inner":1,"inner":2}}"#, "inner"),
        (r#"[{"x":1},{"y":[{"z":1,"z":2}]}]"#, "z"),
        (r#"{"a":{"a":1},"a":2}"#, "a"),
        (r#"{"":1,"":2}"#, ""),
    ];
    for (text, name) in texts {
        let message = strict(text).expect_err("a field twice");
        assert!(
            message.starts_with(&format!("duplicate field `{name}`")),
            "{text}: {message}"
        );
    }
}

#[test]
fn given_text_that_is_not_json_then_it_is_refused() {
    for text in ["", "{", "[1,]", r#"{"a"}"#, "nul", "1 2"] {
        assert!(strict(text).is_err(), "{text}");
    }
}

#[test]
fn given_input_that_json_does_not_have_then_the_refusal_says_a_json_value_was_expected() {
    use serde::Deserialize;
    use serde::de::value::{BytesDeserializer, Error};

    let bytes = BytesDeserializer::<Error>::new(b"quote");
    let Err(error) = Strict::deserialize(bytes) else {
        panic!("a byte array is not a JSON value");
    };
    assert_eq!(
        error.to_string(),
        "invalid type: byte array, expected a JSON value"
    );
}
