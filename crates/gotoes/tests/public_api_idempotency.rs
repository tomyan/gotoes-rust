//! Uses the crate as an application does: only through its public items,
//! here idempotency classification and JSON equality. Every other test is
//! inside the crate and would still pass if an item here stopped being
//! public.

use gotoes::{
    EventContent, IdempotencyConflictReason, ParseConflictReasonError, equal_json,
    idempotency_conflict_reason,
};

#[path = "support/assert_copy_type.rs"]
mod assert_copy_type;
#[path = "support/assert_value_type.rs"]
mod assert_value_type;

use assert_copy_type::assert_copy_type;
use assert_value_type::assert_value_type;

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

/// A quote received from a carrier, as the classification reads it.
const fn quote(schema_type: &'static str, data: &'static [u8]) -> EventContent<'static> {
    EventContent { schema_type, data }
}

#[test]
fn given_only_public_items_then_json_values_are_compared_and_a_retry_is_recognised() {
    let same: bool = equal_json(STORED_QUOTE, REORDERED_QUOTE);
    assert!(same);
    assert!(!equal_json(STORED_QUOTE, DEARER_QUOTE));
    let retry: Option<IdempotencyConflictReason> = idempotency_conflict_reason(
        quote("quote_received_v1", REORDERED_QUOTE),
        quote("quote_received_v1", STORED_QUOTE),
    );
    assert_eq!(retry, None);
}

#[test]
fn given_only_public_items_then_a_different_payload_is_classified() {
    let schema_type = "quote_received_v1";
    let reason = idempotency_conflict_reason(
        quote(schema_type, DEARER_QUOTE),
        quote(schema_type, STORED_QUOTE),
    );
    let reason = reason.expect("a different price is a conflict");
    assert_eq!(reason, IdempotencyConflictReason::PayloadDiffers);
    assert_eq!(go_constant(reason), "IdempotencyPayloadReason");
    assert_eq!(reason.to_string(), "payload differs");
}

#[test]
fn given_only_public_items_then_a_different_schema_type_is_classified() {
    let reason = idempotency_conflict_reason(
        quote("quote_received_v2", STORED_QUOTE),
        quote("quote_received_v1", STORED_QUOTE),
    );
    let reason = reason.expect("a different schema type is a conflict");
    assert_eq!(reason, IdempotencyConflictReason::SchemaTypeDiffers);
    assert_eq!(go_constant(reason), "IdempotencySchemaTypeReason");
    assert_eq!(reason.to_string(), "schema type differs");
    assert_eq!(reason.clone(), reason);
    assert_eq!(format!("{reason:?}"), "SchemaTypeDiffers");
}

#[test]
fn given_only_public_items_then_a_reason_is_read_from_its_text() {
    let content: EventContent<'_> = quote("quote_received_v1", STORED_QUOTE);
    let EventContent { schema_type, data } = content;
    assert_eq!((schema_type, data), ("quote_received_v1", STORED_QUOTE));
    assert_eq!(content, content.clone());
    let reason: IdempotencyConflictReason = "payload differs".parse().expect("a reason");
    let text: &'static str = reason.as_str();
    assert_eq!(text, "payload differs");
    assert_eq!(format!("{reason:>16}"), " payload differs");
    let refused: ParseConflictReasonError = "price differs"
        .parse::<IdempotencyConflictReason>()
        .expect_err("not a reason");
    let as_standard: &dyn std::error::Error = &refused;
    assert_eq!(
        as_standard.to_string(),
        r#"unknown idempotency conflict reason "price differs""#
    );
    assert_eq!(refused.clone(), refused);
}

#[test]
fn given_each_idempotency_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<IdempotencyConflictReason>();
    assert_value_type::<ParseConflictReasonError>();
    assert_copy_type::<IdempotencyConflictReason>();
}
