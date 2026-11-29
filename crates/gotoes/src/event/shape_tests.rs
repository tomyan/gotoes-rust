//! Decoding refuses JSON of the wrong shape at every field: a value of a
//! JSON type the field does not take, and a field written twice.

use serde_json::{Value, json};

use super::Event;
use super::tests::{decode, full_event};

/// The reference event with an erasure that has an expiry, so that every
/// field of every type is present.
fn complete_event() -> Value {
    let mut event = full_event();
    event["metadata"]["erasure"] = json!({"expires_at": "2027-02-27T00:00:00Z"});
    event
}

/// One value of each JSON type other than `null`.
fn one_of_each_type() -> [(&'static str, Value); 6] {
    [
        ("string", json!("text")),
        ("integer", json!(7)),
        ("fraction", json!(7.0)),
        ("boolean", json!(true)),
        ("array", json!([])),
        ("object", json!({})),
    ]
}

/// Every field, by JSON pointer, with the JSON types it takes. An erasure
/// takes an empty object; an event's raw payload takes any type and is not
/// listed.
const FIELDS: [(&str, &[&str]); 15] = [
    ("/metadata", &[]),
    ("/metadata/seq", &["integer"]),
    ("/metadata/id", &["string"]),
    ("/metadata/owner", &["string"]),
    ("/metadata/created", &[]),
    ("/metadata/schema_type", &["string"]),
    ("/metadata/aggregate_type", &["string"]),
    ("/metadata/aggregate_id", &["string"]),
    ("/metadata/namespace", &["string"]),
    ("/metadata/erasure", &["object"]),
    ("/metadata/erasure/expires_at", &[]),
    ("/metadata/origin", &[]),
    ("/metadata/origin/actor", &["string"]),
    ("/metadata/origin/agent", &["string"]),
    ("", &[]),
];

#[test]
fn given_a_value_of_a_json_type_a_field_does_not_take_when_decoded_then_it_is_refused() {
    assert!(
        decode(&complete_event()).is_ok(),
        "the complete event decodes"
    );
    for (pointer, taken) in FIELDS {
        for (kind, value) in one_of_each_type() {
            let mut event = complete_event();
            *event.pointer_mut(pointer).expect("the field exists") = value;
            let accepted = decode(&event).is_ok();
            assert_eq!(accepted, taken.contains(&kind), "a {kind} for {pointer:?}");
        }
    }
}

/// The complete event as text with `field` written a second time, directly
/// after its first value.
fn with_repeated(field: &str, first: &str, second: &str) -> String {
    let once = complete_event().to_string();
    let written = format!("\"{field}\":{first}");
    let twice = once.replacen(&written, &format!("{written},\"{field}\":{second}"), 1);
    assert_ne!(once, twice, "{written} must be in the event as written");
    twice
}

#[test]
fn given_a_field_written_twice_at_any_level_when_decoded_then_it_is_refused_by_name() {
    let cases = [
        ("data", r#"{"carrier":"north","price":12.5}"#, "1"),
        ("seq", "12346", "7"),
        ("id", r#""01JDX3ZK5T9Q8R7S6V5W4X3Y2Z""#, r#""other""#),
        ("actor", r#""user:42""#, r#""user:43""#),
        ("agent", r#""cli/1.2""#, r#""cli/1.3""#),
        (
            "expires_at",
            r#""2027-02-27T00:00:00Z""#,
            r#""2028-02-27T00:00:00Z""#,
        ),
        ("erasure", r#"{"expires_at":"2027-02-27T00:00:00Z"}"#, "{}"),
        (
            "origin",
            r#"{"actor":"user:42","agent":"cli/1.2"}"#,
            r#"{"actor":"u"}"#,
        ),
    ];
    for (field, first, second) in cases {
        let text = with_repeated(field, first, second);
        let error = serde_json::from_str::<Event>(&text).expect_err("a repeated field is refused");
        let wanted = format!("duplicate field `{field}`");
        assert!(error.to_string().contains(&wanted), "{field}: got {error}");
    }
}
