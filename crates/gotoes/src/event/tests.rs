//! Tests for the event model's JSON form. The reference is the JSON Go's
//! `event.Event` encodes to, held in `golden/events.json`.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use time::macros::datetime;

use super::{ErasureConfig, Event, EventMetadata, Origin};

const GOLDEN: &str = include_str!("../../../../golden/events.json");

#[derive(Deserialize)]
struct GoldenCase {
    name: String,
    json: String,
}

fn golden_cases() -> Vec<GoldenCase> {
    serde_json::from_str(GOLDEN).expect("golden/events.json is a list of cases")
}

fn metadata() -> EventMetadata {
    EventMetadata {
        seq: 1,
        id: "evt-123".to_owned(),
        owner: String::new(),
        created: datetime!(2024-01-01 12:00 UTC),
        schema_type: "quote_received".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-123".to_owned(),
        namespace: "delivery".to_owned(),
        erasure: None,
        origin: Origin::default(),
    }
}

#[test]
fn given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same() {
    let cases = golden_cases();
    assert_eq!(
        cases.len(),
        12,
        "the number of cases golden/gen/main.go writes"
    );
    for case in cases {
        let event: Event = serde_json::from_str(&case.json)
            .unwrap_or_else(|error| panic!("case {:?} does not decode: {error}", case.name));
        let encoded = serde_json::to_string(&event).expect("an event encodes");
        assert_eq!(encoded, case.json, "case {:?}", case.name);
    }
}

#[test]
fn given_go_json_when_decoded_then_each_metadata_field_has_its_value() {
    let cases = golden_cases();
    let case = cases
        .iter()
        .find(|case| case.name == "origin with actor and agent")
        .expect("the case exists");
    let event: Event = serde_json::from_str(&case.json).expect("the case decodes");
    let expected = EventMetadata {
        seq: 12346,
        id: "01JDX3ZK5T9Q8R7S6V5W4X3Y2Z".to_owned(),
        owner: "team:demo".to_owned(),
        created: datetime!(2026-11-29 10:15:30 UTC),
        schema_type: "quote_received_v1".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-1".to_owned(),
        namespace: "delivery".to_owned(),
        erasure: None,
        origin: Origin {
            actor: "user:42".to_owned(),
            agent: "cli/1.2".to_owned(),
        },
    };
    assert_eq!(event.metadata, expected);
    assert_eq!(event.data.get(), r#"{"carrier":"north","price":12.5}"#);
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct QuoteReceived {
    id: String,
    carrier: String,
    price: f64,
}

// Go: internal/event/event_test.go, TestEvent_JSONMarshaling.
#[test]
fn given_a_typed_event_when_encoded_and_decoded_then_metadata_and_payload_are_kept() {
    let event = Event {
        metadata: metadata(),
        data: QuoteReceived {
            id: "quote-123".to_owned(),
            carrier: "north".to_owned(),
            price: 45000.0,
        },
    };
    let encoded = serde_json::to_string(&event).expect("a typed event encodes");
    let decoded: Event<QuoteReceived> = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded.metadata, event.metadata);
    assert_eq!(decoded.data, event.data);
}

// Go: internal/event/erasure_test.go, TestEventMetadata_WithErasureConfig,
// "should serialize erasure config when present".
#[test]
fn given_an_erasure_expiry_when_encoded_and_decoded_then_the_expiry_is_kept() {
    let expires_at = datetime!(2027-02-27 08:30:00.5 UTC);
    let mut with_erasure = metadata();
    with_erasure.erasure = Some(ErasureConfig {
        expires_at: Some(expires_at),
    });
    let encoded = serde_json::to_string(&with_erasure).expect("metadata encodes");
    let decoded: EventMetadata = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(
        decoded.erasure,
        Some(ErasureConfig {
            expires_at: Some(expires_at)
        })
    );
}

// Go: internal/event/erasure_test.go, TestEventMetadata_WithErasureConfig,
// "should omit erasure field when nil".
#[test]
fn given_no_erasure_when_encoded_then_the_erasure_field_is_absent() {
    let encoded = serde_json::to_value(metadata()).expect("metadata encodes");
    let object = encoded.as_object().expect("metadata encodes to an object");
    assert!(
        !object.contains_key("erasure"),
        "erasure must be absent, got {encoded}"
    );
}

#[test]
fn given_an_empty_agent_when_encoded_then_the_agent_field_is_absent() {
    let encoded = serde_json::to_string(&Origin {
        actor: "user:42".to_owned(),
        agent: String::new(),
    })
    .expect("an origin encodes");
    assert_eq!(encoded, r#"{"actor":"user:42"}"#);
}

#[test]
fn given_a_time_that_is_not_rfc_3339_when_decoded_then_it_is_refused() {
    let json = golden_cases()[0]
        .json
        .replace("2026-11-29T10:15:30Z", "29/11/2026 10:15");
    let result: Result<Event, _> = serde_json::from_str(&json);
    assert!(
        result.is_err(),
        "a time that is not RFC 3339 must be refused"
    );
}

#[test]
fn given_json_with_a_missing_metadata_field_when_decoded_then_the_error_names_the_field() {
    let json = golden_cases()[0]
        .json
        .replace(r#""owner":"team:demo","#, "");
    let error = serde_json::from_str::<Event>(&json).expect_err("a missing owner is refused");
    assert!(
        error.to_string().contains("owner"),
        "the error must name the field, got: {error}"
    );
}

#[test]
fn given_raw_data_when_decoded_then_the_stored_bytes_are_kept() {
    let cases = golden_cases();
    let case = cases
        .iter()
        .find(|case| case.name == "data is an array")
        .expect("the case exists");
    let event: Event<Box<RawValue>> = serde_json::from_str(&case.json).expect("the case decodes");
    assert_eq!(event.data.get(), r#"[1,2.50,"three",null,true]"#);
}
