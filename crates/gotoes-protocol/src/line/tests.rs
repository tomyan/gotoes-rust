//! The lines of the historical response: their JSON forms, and what is
//! refused.

use serde_json::{Map, Value, json};

use super::{LineErrorBody, QueryLine};

const GOLDEN: &str = include_str!("../../../../golden/protocol_query_examples.json");

/// An event object in the form of `PROTOCOL.md`, section 8, with `payload`
/// as its data, written as given.
fn event_text(payload: &str) -> String {
    format!(
        r#"{{"metadata":{{"seq":7,"id":"quote-event-1","owner":"team:demo","created":"2026-11-29T10:15:30.5Z","schema_type":"quote_received_v1","aggregate_type":"quote","aggregate_id":"quote-1","namespace":"delivery","origin":{{"actor":"user:42"}}}},"data":{payload}}}"#
    )
}

fn decode(text: &str) -> Result<QueryLine, serde_json::Error> {
    serde_json::from_str(text)
}

fn error_body(fields: Value) -> LineErrorBody {
    let Value::Object(fields) = fields else {
        panic!("the test's fields are an object");
    };
    LineErrorBody {
        kind: "store_closed".to_owned(),
        message: "the store is closed".to_owned(),
        fields,
    }
}

#[test]
fn given_a_done_line_then_its_text_is_the_documents_and_it_decodes() {
    assert_eq!(
        QueryLine::Done.to_line().expect("encodes"),
        r#"{"done":true}"#
    );
    assert!(matches!(decode(r#"{"done":true}"#), Ok(QueryLine::Done)));
    assert!(matches!(
        decode(" { \"done\" : true } "),
        Ok(QueryLine::Done)
    ));
}

#[test]
fn given_an_event_line_then_the_event_is_under_event_and_its_payload_is_kept_as_written() {
    let event = event_text(r#"{"price":2.50,"carrier":"dhl"}"#);
    let text = format!(r#"{{"event":{event}}}"#);
    let Ok(QueryLine::Event(decoded)) = decode(&text) else {
        panic!("an event line decodes to an event");
    };
    assert_eq!(decoded.metadata.seq, 7);
    assert_eq!(decoded.metadata.schema_type, "quote_received_v1");
    assert_eq!(decoded.data.get(), r#"{"price":2.50,"carrier":"dhl"}"#);
    assert_eq!(QueryLine::Event(decoded).to_line().expect("encodes"), text);
}

#[test]
fn given_an_error_line_then_kind_and_message_are_named_and_the_rest_is_in_fields() {
    let text = r#"{"error":{"kind":"replica_behind","message":"replica is behind","endpoint":"db-2","wanted":12,"reached":9,"detail":{"tries":[1,2]}}}"#;
    let Ok(QueryLine::Error(body)) = decode(text) else {
        panic!("an error line decodes to an error body");
    };
    assert_eq!(body.kind, "replica_behind");
    assert_eq!(body.message, "replica is behind");
    let fields =
        json!({"endpoint": "db-2", "wanted": 12, "reached": 9, "detail": {"tries": [1, 2]}});
    assert_eq!(Value::Object(body.fields.clone()), fields);
    let encoded = QueryLine::Error(body).to_line().expect("encodes");
    assert_eq!(
        serde_json::from_str::<Value>(&encoded).expect("JSON"),
        serde_json::from_str::<Value>(text).expect("JSON")
    );
    assert!(
        encoded.starts_with(r#"{"error":{"kind":"replica_behind","message":"replica is behind","#)
    );
}

#[test]
fn given_an_error_body_with_no_other_field_then_it_is_kind_and_message_only() {
    let line = QueryLine::Error(error_body(json!({})));
    let text = r#"{"error":{"kind":"store_closed","message":"the store is closed"}}"#;
    assert_eq!(line.to_line().expect("encodes"), text);
    let Ok(QueryLine::Error(body)) = decode(text) else {
        panic!("decodes to an error body");
    };
    assert_eq!(body, error_body(json!({})));
    assert_eq!(body.fields, Map::new());
}

#[test]
fn given_an_error_field_that_is_null_then_it_is_kept_when_read_and_written() {
    let text = r#"{"error":{"kind":"store_closed","message":"the store is closed","detail":null,"sequence":12}}"#;
    let Ok(QueryLine::Error(body)) = decode(text) else {
        panic!("decodes to an error body");
    };
    assert_eq!(body, error_body(json!({"detail": null, "sequence": 12})));
    assert_eq!(body.fields.get("detail"), Some(&Value::Null));
    assert_eq!(body.fields.len(), 2);
    assert_eq!(QueryLine::Error(body).to_line().expect("encodes"), text);
}

#[test]
fn given_two_error_bodies_then_they_are_equal_only_when_every_part_is() {
    let body = error_body(json!({"sequence": 12}));
    assert_eq!(body, body.clone());
    assert_ne!(body, error_body(json!({"sequence": 13})));
    assert_ne!(body, error_body(json!({})));
    assert_ne!(
        body,
        LineErrorBody {
            kind: "internal".to_owned(),
            ..body.clone()
        }
    );
    assert_ne!(
        body,
        LineErrorBody {
            message: String::new(),
            ..body.clone()
        }
    );
}

#[test]
fn given_an_error_body_alone_then_it_encodes_and_decodes_without_the_error_wrapper() {
    let body = error_body(json!({"sequence": 12}));
    let text = serde_json::to_string(&body).expect("encodes");
    assert_eq!(
        text,
        r#"{"kind":"store_closed","message":"the store is closed","sequence":12}"#
    );
    assert_eq!(
        serde_json::from_str::<LineErrorBody>(&text).expect("decodes"),
        body
    );
    assert!(serde_json::from_str::<LineErrorBody>(r#"["store_closed","closed"]"#).is_err());
}

#[test]
fn given_a_payload_holding_a_line_break_when_the_line_is_written_then_it_is_refused() {
    for payload in [
        "{\"price\":\n2.5}",
        "{\"price\":\r2.5}",
        "[1,\r\n2]",
        "[\n]",
        "[\r]",
        "{\r\"price\":2.5}",
        "{\"price\":2.5\r}",
        "[1\r,2]",
        "[1,2\n]",
    ] {
        let Ok(QueryLine::Event(event)) =
            decode(&format!(r#"{{"event":{}}}"#, event_text(payload)))
        else {
            panic!("the event decodes: a line break between tokens is JSON");
        };
        let error = QueryLine::Event(event).to_line().expect_err("not one line");
        assert!(
            error.to_string().contains("line feed or carriage return"),
            "{error}"
        );
    }
}

#[test]
fn given_a_payload_holding_spaces_or_an_escaped_line_feed_when_written_then_it_is_one_line() {
    for payload in [r#"{ "price" :	2.5 }"#, r#"{"note":"two\nlines\r"}"#] {
        let text = format!(r#"{{"event":{}}}"#, event_text(payload));
        let line = decode(&text).expect("decodes").to_line().expect("one line");
        assert_eq!(line, text);
        assert!(!line.contains('\n') && !line.contains('\r'));
    }
}

#[test]
fn given_fields_holding_kind_or_message_when_the_error_is_written_then_it_is_refused() {
    for name in ["kind", "message"] {
        let body = error_body(json!({name: "other", "sequence": 1}));
        let error = QueryLine::Error(body).to_line().expect_err("a field twice");
        assert!(
            error
                .to_string()
                .contains("must not hold `kind` or `message`"),
            "{error}"
        );
    }
}

/// Text that is not a line, and why. `EVENT` stands for an event object
/// and `ERROR` for an error body.
const NOT_LINES: &[(&str, &str)] = &[
    ("{}", "none of the three"),
    (r#"{"done":false}"#, "done that is false"),
    (r#"{"done":null}"#, "done that is null"),
    (r#"{"done":1}"#, "done that is a number"),
    (r#"{"done":"true"}"#, "done that is a string"),
    (r#"{"done":[true]}"#, "done in an array"),
    (r#"{"done":true,"done":true}"#, "done twice"),
    (r#"{"Done":true}"#, "another spelling"),
    (r#"{"done":true,"extra":1}"#, "another field"),
    (r#"{"done":true,"event":EVENT}"#, "done and an event"),
    (r#"{"done":false,"event":EVENT}"#, "false done and an event"),
    (r#"{"done":true,"error":ERROR}"#, "done and an error"),
    (r#"{"done":false,"error":ERROR}"#, "false done and an error"),
    (r#"{"event":EVENT,"error":ERROR}"#, "an event and an error"),
    (r#"{"event":EVENT,"error":ERROR,"done":true}"#, "all three"),
    (r#"{"event":EVENT,"event":EVENT}"#, "event twice"),
    (r#"{"error":ERROR,"error":ERROR}"#, "error twice"),
    (r#"{"event":EVENT,"extra":1}"#, "an event and another field"),
    (r#"{"error":ERROR,"extra":1}"#, "an error and another field"),
    (r#"{"event":null}"#, "an event that is null"),
    (r#"{"done":true,"event":null}"#, "done and a null event"),
    (r#"{"done":true,"error":null}"#, "done and a null error"),
    (
        r#"{"done":true,"event":null,"error":null}"#,
        "done and two nulls",
    ),
    (r#"{"event":EVENT,"done":null}"#, "an event and a null done"),
    (
        r#"{"event":EVENT,"error":null}"#,
        "an event and a null error",
    ),
    (
        r#"{"error":ERROR,"event":null}"#,
        "an error and a null event",
    ),
    (r#"{"error":ERROR,"done":null}"#, "an error and a null done"),
    (
        r#"{"error":{"kind":"a","message":"m","sequence":1,"sequence":2}}"#,
        "another field of an error twice",
    ),
    (
        r#"{"error":{"kind":"a","message":"m","sequence":1,"sequence":1}}"#,
        "the same field and value twice",
    ),
    (
        r#"{"error":{"kind":"a","message":"m","detail":{"x":1,"x":2}}}"#,
        "a field twice inside a field",
    ),
    (
        r#"{"error":{"kind":"a","message":"m","tries":[{"x":1,"x":2}]}}"#,
        "a field twice inside an array",
    ),
    (
        r#"{"error":{"kind":"a","message":"m","kind":"a"}}"#,
        "kind twice around message",
    ),
    (r#"{"event":{}}"#, "an event with no fields"),
    (r#"{"event":7}"#, "an event that is a number"),
    (r#"{"event":[EVENT]}"#, "an event in an array"),
    (r#"{"error":null}"#, "an error that is null"),
    (r#"{"error":{}}"#, "an error with no fields"),
    (r#"{"error":{"kind":"internal"}}"#, "no message"),
    (r#"{"error":{"message":"m"}}"#, "no kind"),
    (
        r#"{"error":{"kind":7,"message":"m"}}"#,
        "a kind that is a number",
    ),
    (
        r#"{"error":{"kind":null,"message":"m"}}"#,
        "a kind that is null",
    ),
    (
        r#"{"error":{"kind":"internal","message":null}}"#,
        "a null message",
    ),
    (
        r#"{"error":{"kind":"internal","message":["m"]}}"#,
        "a message in an array",
    ),
    (
        r#"{"error":{"kind":"a","kind":"b","message":"m"}}"#,
        "kind twice",
    ),
    (
        r#"{"error":{"kind":"a","message":"m","message":"n"}}"#,
        "message twice",
    ),
    (r#"{"error":["internal","m"]}"#, "an error that is an array"),
    (r#"{"error":"internal"}"#, "an error that is a string"),
    ("[true]", "an array"),
    ("[EVENT,null,null]", "the three fields in an array"),
    ("null", "null"),
    ("true", "true"),
    ("", "nothing"),
    (r#"{"done":true}{"done":true}"#, "two values"),
    (r#"{"done":true"#, "an object that does not end"),
];

#[test]
fn given_text_that_is_not_a_line_when_decoded_then_it_is_refused() {
    let event = event_text("1");
    let error = r#"{"kind":"internal","message":"m"}"#;
    for &(pattern, why) in NOT_LINES {
        let text = pattern.replace("EVENT", &event).replace("ERROR", error);
        assert!(decode(&text).is_err(), "{why}: {text}");
    }
    for pattern in [r#"{"event":EVENT}"#, r#"{"error":ERROR}"#] {
        let text = pattern.replace("EVENT", &event).replace("ERROR", error);
        assert!(
            decode(&text).is_ok(),
            "the table's event and error decode: {text}"
        );
    }
}

/// What a line that does not hold exactly one field is refused with.
const ONE_FIELD: &str = "a line holds exactly one field: `event`, `done` or `error`";

/// Refused lines and how the message of each begins. `ERROR` stands for an
/// error body.
const REFUSALS: &[(&str, &str)] = &[
    (r#"{"done":true,"extra":1}"#, "unknown field `extra`"),
    (r#"{"extra":1,"done":true}"#, "unknown field `extra`"),
    ("{}", ONE_FIELD),
    (r#"{"done":true,"done":true}"#, ONE_FIELD),
    (r#"{"done":true,"error":ERROR}"#, ONE_FIELD),
    (r#"{"error":ERROR,"error":ERROR}"#, ONE_FIELD),
    (r#"{"done":false}"#, "`done` must be true"),
    (r#"{"error":{"kind":"a"}}"#, "missing field `message`"),
    (r#"{"error":{"message":"m"}}"#, "missing field `kind`"),
    (
        r#"{"error":{"kind":"a","message":"m","x":1,"x":2}}"#,
        "duplicate field `x`",
    ),
    (
        r#"{"error":{"kind":"a","kind":"b","message":"m"}}"#,
        "duplicate field `kind`",
    ),
    (
        r#"{"error":{"kind":"a","message":"m","message":"n"}}"#,
        "duplicate field `message`",
    ),
    (
        r#"{"error":{"kind":"a","message":"m","d":{"y":1,"y":2}}}"#,
        "duplicate field `y`",
    ),
    (
        "[true]",
        "invalid type: sequence, expected a response line object",
    ),
    (
        r#"{"error":["a","m"]}"#,
        "invalid type: sequence, expected an error object",
    ),
];

#[test]
fn given_a_refused_line_then_the_message_says_why() {
    for &(pattern, why) in REFUSALS {
        let text = pattern.replace("ERROR", r#"{"kind":"internal","message":"m"}"#);
        let message = decode(&text).expect_err("refused").to_string();
        assert!(message.starts_with(why), "{text}: {message}");
    }
}

/// Checks that `line` is the variant `kind` names, with the content the
/// example of `PROTOCOL.md` has.
fn assert_is_the_example(line: &QueryLine, kind: &str) {
    match (line, kind) {
        (QueryLine::Event(event), "event") => {
            assert_eq!(event.metadata.seq, 12346);
            assert_eq!(event.data.get(), r#"{"total":5}"#);
        }
        (QueryLine::Done, "done") => {}
        (QueryLine::Error(body), "error") => {
            assert_eq!(body.kind, "idempotency_conflict");
            assert_eq!(body.message, "...");
            let fields = json!({"sequence": 12, "reason": "payload differs"});
            assert_eq!(Value::Object(body.fields.clone()), fields);
        }
        _ => panic!("{kind} example decoded to {line:?}"),
    }
}

/// The lines of `golden/protocol_query_examples.json`: each decodes to the
/// variant its `kind` names and encodes back to the same JSON value.
#[test]
fn given_the_documents_example_lines_then_each_decodes_and_encodes_to_the_same_json() {
    let golden: Value = serde_json::from_str(GOLDEN).expect("the examples decode");
    let lines = golden["lines"].as_array().expect("lines");
    let mut kinds = Vec::new();
    for example in lines {
        assert_eq!(example["section"], "6", "{example}");
        let kind = example["kind"].as_str().expect("kind");
        let line: QueryLine = serde_json::from_value(example["json"].clone()).expect("decodes");
        assert_is_the_example(&line, kind);
        let encoded: Value = serde_json::from_str(&line.to_line().expect("encodes")).expect("JSON");
        assert_eq!(encoded, example["json"], "{kind}");
        kinds.push(kind);
    }
    assert_eq!(
        kinds,
        ["event", "done", "error"],
        "every example line was checked"
    );
}
