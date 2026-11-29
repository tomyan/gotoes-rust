//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use std::time::Duration;

use gotoes::{
    ErasureConfig, Event, EventMetadata, Filter, IdempotencyConflictReason, OWNER_WILDCARD, Origin,
    QueryOptions, QueryOptionsError, equal_json, idempotency_conflict_reason, matches_filters,
};
use time::OffsetDateTime;

fn metadata() -> EventMetadata {
    EventMetadata {
        seq: 7,
        id: "quote-event-1".to_owned(),
        owner: "team:demo".to_owned(),
        created: OffsetDateTime::UNIX_EPOCH,
        schema_type: "quote_received_v1".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-1".to_owned(),
        namespace: "delivery".to_owned(),
        erasure: Some(ErasureConfig {
            expires_at: Some(OffsetDateTime::UNIX_EPOCH),
        }),
        origin: Origin {
            actor: "user:42".to_owned(),
            agent: "cli/1.2".to_owned(),
        },
    }
}

#[test]
fn given_only_public_items_then_an_event_is_built_encoded_and_decoded() {
    let event = Event {
        metadata: metadata(),
        data: 12.5_f64,
    };
    let encoded = serde_json::to_string(&event).expect("an event encodes");
    let decoded: Event<f64> = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded.metadata, metadata());
    assert!((decoded.data - 12.5).abs() < f64::EPSILON);
    let raw: Event = serde_json::from_str(&encoded).expect("it decodes with a raw payload");
    assert_eq!(raw.data.get(), "12.5");
}

#[test]
fn given_only_public_items_then_a_filter_is_built_and_matched() {
    let filter = Filter {
        owners: vec![OWNER_WILDCARD.to_owned()],
        namespace: "delivery".to_owned(),
        schema_types: vec!["quote_received_v1".to_owned()],
        aggregate_type: Some("quote".to_owned()),
        aggregate_ids: vec!["quote-1".to_owned()],
    };
    assert_eq!(OWNER_WILDCARD, "*");
    assert!(filter.matches(&metadata()));
    assert!(matches_filters(&metadata(), std::slice::from_ref(&filter)));
    let other = Filter {
        namespace: "billing".to_owned(),
        ..filter
    };
    assert!(!matches_filters(&metadata(), &[other]));
}

#[test]
fn given_only_public_items_then_query_options_are_built_validated_and_resolved() {
    let options = QueryOptions {
        since_sequence: None,
        from_interval: Some(Duration::from_mins(1)),
        from_time: None,
        from_now: false,
        from_latest_schema_type: None,
        stream: false,
        latest_n: None,
        to_sequence: Some(9),
        from_primary: false,
        at_least_sequence: Some(12),
    };
    assert_eq!(options.validate(), Ok(()));
    assert_eq!(options.at_least_target(), Some(9));
    let resolved = options.resolve_time_start(OffsetDateTime::UNIX_EPOCH);
    assert_eq!(
        resolved.from_time,
        Some(OffsetDateTime::UNIX_EPOCH - Duration::from_mins(1))
    );
}

/// The text of each refusal, reached by naming every variant.
fn describe(error: &QueryOptionsError) -> &'static str {
    match error {
        QueryOptionsError::StartSelectorConflict => "conflict",
        QueryOptionsError::FromPrimaryOnLiveQuery => "from primary",
        QueryOptionsError::AtLeastSequenceOnLiveQuery => "at least, live",
        QueryOptionsError::NegativeAtLeastSequence(_) => "at least, negative",
    }
}

#[test]
fn given_a_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched() {
    let options = QueryOptions {
        at_least_sequence: Some(-3),
        ..QueryOptions::default()
    };
    let error = options.validate().expect_err("a negative value is refused");
    assert_eq!(describe(&error), "at least, negative");
    let as_standard: &dyn std::error::Error = &error;
    assert_eq!(
        as_standard.to_string(),
        "QueryOptions.AtLeastSequence must not be negative; it is -3"
    );
    assert!(as_standard.source().is_none());
}

/// The Go constant for each reason, reached by naming every variant.
fn go_constant(reason: &IdempotencyConflictReason) -> &'static str {
    match reason {
        IdempotencyConflictReason::SchemaTypeDiffers => "IdempotencySchemaTypeReason",
        IdempotencyConflictReason::PayloadDiffers => "IdempotencyPayloadReason",
    }
}

const STORED_QUOTE: &[u8] = br#"{"carrier":"north","price":12.5}"#;
const REORDERED_QUOTE: &[u8] = br#"{"price":1.25e1,"carrier":"north"}"#;
const DEARER_QUOTE: &[u8] = br#"{"carrier":"north","price":12.6}"#;

#[test]
fn given_only_public_items_then_json_values_are_compared_and_a_retry_is_recognised() {
    let same: bool = equal_json(STORED_QUOTE, REORDERED_QUOTE);
    assert!(same);
    assert!(!equal_json(STORED_QUOTE, DEARER_QUOTE));
    let retry: Option<IdempotencyConflictReason> = idempotency_conflict_reason(
        "quote_received_v1",
        REORDERED_QUOTE,
        "quote_received_v1",
        STORED_QUOTE,
    );
    assert_eq!(retry, None);
}

#[test]
fn given_only_public_items_then_a_different_payload_is_classified() {
    let schema_type = "quote_received_v1";
    let reason = idempotency_conflict_reason(schema_type, DEARER_QUOTE, schema_type, STORED_QUOTE);
    let reason = reason.expect("a different price is a conflict");
    assert_eq!(reason, IdempotencyConflictReason::PayloadDiffers);
    assert_eq!(go_constant(&reason), "IdempotencyPayloadReason");
    assert_eq!(reason.to_string(), "payload differs");
}

#[test]
fn given_only_public_items_then_a_different_schema_type_is_classified() {
    let reason = idempotency_conflict_reason(
        "quote_received_v2",
        STORED_QUOTE,
        "quote_received_v1",
        STORED_QUOTE,
    );
    let reason = reason.expect("a different schema type is a conflict");
    assert_eq!(reason, IdempotencyConflictReason::SchemaTypeDiffers);
    assert_eq!(go_constant(&reason), "IdempotencySchemaTypeReason");
    assert_eq!(reason.to_string(), "schema type differs");
    assert_eq!(reason.clone(), reason);
    assert_eq!(format!("{reason:?}"), "SchemaTypeDiffers");
}

#[test]
fn given_each_default_then_it_equals_the_value_with_every_field_empty() {
    assert_eq!(
        Origin::default(),
        Origin {
            actor: String::new(),
            agent: String::new()
        }
    );
    assert_eq!(ErasureConfig::default(), ErasureConfig { expires_at: None });
    let filter = Filter {
        owners: Vec::new(),
        namespace: String::new(),
        schema_types: Vec::new(),
        aggregate_type: None,
        aggregate_ids: Vec::new(),
    };
    assert_eq!(Filter::default(), filter);
    let options = QueryOptions {
        since_sequence: None,
        from_interval: None,
        from_time: None,
        from_now: false,
        from_latest_schema_type: None,
        stream: false,
        latest_n: None,
        to_sequence: None,
        from_primary: false,
        at_least_sequence: None,
    };
    assert_eq!(QueryOptions::default(), options);
}

fn assert_value_type<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync>() {}

fn assert_event_type<T: Clone + std::fmt::Debug + Send + Sync>() {}

#[test]
fn given_each_public_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<EventMetadata>();
    assert_value_type::<Origin>();
    assert_value_type::<ErasureConfig>();
    assert_value_type::<Filter>();
    assert_value_type::<QueryOptions>();
    assert_value_type::<QueryOptionsError>();
    assert_value_type::<IdempotencyConflictReason>();
    assert_event_type::<Event>();
    assert_event_type::<Event<String>>();
    let event = Event {
        metadata: metadata(),
        data: "payload".to_owned(),
    };
    let copy = event.clone();
    assert_eq!(copy.metadata, event.metadata);
    assert_eq!(copy.data, event.data);
}

#[test]
fn given_values_of_the_documented_types_then_each_field_takes_them() {
    let sequence: i64 = i64::MAX;
    let latest: u32 = u32::MAX;
    let interval: Duration = Duration::MAX;
    let options = QueryOptions {
        since_sequence: Some(sequence),
        to_sequence: Some(sequence),
        at_least_sequence: Some(sequence),
        latest_n: Some(latest),
        from_interval: Some(interval),
        ..QueryOptions::default()
    };
    assert_eq!(options.since_sequence, Some(i64::MAX));
    assert_eq!(options.latest_n, Some(u32::MAX));
    let target: Option<i64> = options.at_least_target();
    assert_eq!(target, Some(i64::MAX));
    let stored = EventMetadata {
        seq: sequence,
        ..metadata()
    };
    assert_eq!(stored.seq, i64::MAX);
    let refused: QueryOptionsError = QueryOptionsError::NegativeAtLeastSequence(i64::MIN);
    assert_eq!(
        refused,
        QueryOptionsError::NegativeAtLeastSequence(i64::MIN)
    );
}

#[test]
fn given_text_that_outlives_the_event_then_a_payload_can_borrow_from_it() {
    let text = r#"{"metadata":{"seq":1,"id":"e","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"i","namespace":"n","origin":{"actor":""}},"data":"north"}"#;
    let raw: Event<&serde_json::value::RawValue> = serde_json::from_str(text).expect("it decodes");
    assert_eq!(raw.data.get(), r#""north""#);
    let borrowed: Event<&str> = serde_json::from_str(text).expect("it decodes");
    assert_eq!(borrowed.data, "north");
    assert_eq!(borrowed.metadata.seq, 1);
}

/// A payload that can be encoded and not decoded.
#[derive(serde::Serialize)]
struct EncodeOnly {
    carrier: &'static str,
}

#[test]
fn given_a_payload_that_can_only_be_encoded_or_is_borrowed_then_the_event_encodes() {
    let event = Event {
        metadata: metadata(),
        data: EncodeOnly { carrier: "north" },
    };
    let encoded = serde_json::to_string(&event).expect("an encode-only payload encodes");
    assert!(
        encoded.ends_with(r#""data":{"carrier":"north"}}"#),
        "got: {encoded}"
    );
    let borrowed: Event<&serde_json::value::RawValue> =
        serde_json::from_str(&encoded).expect("it decodes with a borrowed payload");
    let again = serde_json::to_string(&borrowed).expect("a borrowed payload encodes");
    assert_eq!(again, encoded);
}
