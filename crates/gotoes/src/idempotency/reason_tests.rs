//! The text of a conflict reason: `as_str`, `Display` and `FromStr`. Go's
//! reasons are two string constants (`internal/store/idempotency.go`), so
//! Go has no test of their parsing; `golden/idempotency.json` checks the
//! texts in `table_tests.rs`.

use super::{IdempotencyConflictReason, ParseConflictReasonError};
use crate::error::{StoreError, StoreErrorKind};

const REASONS: [(IdempotencyConflictReason, &str); 2] = [
    (
        IdempotencyConflictReason::SchemaTypeDiffers,
        "schema type differs",
    ),
    (IdempotencyConflictReason::PayloadDiffers, "payload differs"),
];

#[test]
fn given_each_reason_then_its_text_is_gos_and_reads_back() {
    for (reason, text) in REASONS {
        assert_eq!(reason.as_str(), text);
        assert_eq!(reason.to_string(), text);
        assert_eq!(text.parse::<IdempotencyConflictReason>(), Ok(reason));
    }
}

#[test]
fn given_a_width_then_the_reason_is_padded_as_a_string_is() {
    let reason = IdempotencyConflictReason::PayloadDiffers;
    assert_eq!(format!("[{reason:>17}]"), "[  payload differs]");
    assert_eq!(format!("[{reason:<17}]"), "[payload differs  ]");
    assert_eq!(format!("[{reason:*^19}]"), "[**payload differs**]");
    assert_eq!(format!("[{reason:.7}]"), "[payload]");
    assert_eq!(
        format!("[{:>20}]", IdempotencyConflictReason::SchemaTypeDiffers),
        "[ schema type differs]"
    );
}

#[test]
fn given_text_that_is_not_a_reason_then_it_is_refused_naming_the_text() {
    for text in [
        "",
        "Payload differs",
        "payload differs ",
        " payload differs",
        "payload_differs",
        "schema type",
        "price differs",
    ] {
        let refused = text
            .parse::<IdempotencyConflictReason>()
            .expect_err("not a reason");
        assert_eq!(
            refused,
            ParseConflictReasonError(text.to_owned()),
            "{text:?}"
        );
        assert_eq!(
            refused.to_string(),
            format!("unknown idempotency conflict reason {text:?}")
        );
        assert_eq!(refused.kind(), StoreErrorKind::Other);
        assert!(std::error::Error::source(&refused).is_none());
    }
}
