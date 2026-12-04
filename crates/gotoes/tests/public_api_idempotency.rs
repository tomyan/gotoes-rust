//! Uses the crate as an application does: only through its public items,
//! here idempotency classification and JSON equality. Every other test is
//! inside the crate and would still pass if an item here stopped being
//! public.

use gotoes::{IdempotencyConflictReason, equal_json, idempotency_conflict_reason};

/// The Go constant for each reason, reached by naming every variant.
fn go_constant(reason: IdempotencyConflictReason) -> &'static str {
    match reason {
        IdempotencyConflictReason::SchemaTypeDiffers => "IdempotencySchemaTypeReason",
        IdempotencyConflictReason::PayloadDiffers => "IdempotencyPayloadReason",
        _ => "a reason this test does not name",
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
    assert_eq!(go_constant(reason), "IdempotencyPayloadReason");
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
    assert_eq!(go_constant(reason), "IdempotencySchemaTypeReason");
    assert_eq!(reason.to_string(), "schema type differs");
    assert_eq!(reason.clone(), reason);
    assert_eq!(format!("{reason:?}"), "SchemaTypeDiffers");
}
