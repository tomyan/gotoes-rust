//! Tests of the refusal types: equality, whose `Arc` causes compare by
//! text, and `source()`.

use std::error::Error as StdError;
use std::sync::Arc;

use time::macros::datetime;

use super::{PrepareCause, PrepareError};
use crate::SeqRefError;

fn encode(text: &str) -> PrepareCause {
    let error = serde_json::from_str::<u8>(text).expect_err("not a byte");
    PrepareCause::Encode(Arc::new(error))
}

fn boxed(text: &str) -> Arc<dyn StdError + Send + Sync> {
    Arc::from(Box::<dyn StdError + Send + Sync>::from(text.to_owned()))
}

/// One cause of each variant, no two equal.
fn causes() -> Vec<PrepareCause> {
    vec![
        PrepareCause::ReservedKey(
            crate::check_reserved_key("system", "system").expect_err("reserved"),
        ),
        PrepareCause::AggregateTypeRequired,
        PrepareCause::AggregateIdRequired,
        PrepareCause::IdTimeOutOfRange(datetime!(1969-12-31 00:00:00 UTC)),
        PrepareCause::IdRandom(boxed("no entropy")),
        encode("\"x\""),
        PrepareCause::BatchIndexOutOfBounds {
            batch_index: 2,
            sequences: 2,
        },
        PrepareCause::MarkerSource(boxed("no entropy")),
        PrepareCause::Markers(SeqRefError::MarkerMissing {
            batch_index: 0,
            marker: 1,
        }),
        PrepareCause::ExpiryOutOfRange(datetime!(1969-12-31 00:00:00 UTC)),
    ]
}

/// The refusal of `marker`, missing from the data.
const fn missing(marker: i64) -> SeqRefError {
    SeqRefError::MarkerMissing {
        batch_index: 0,
        marker,
    }
}

// No Go test: Go's errors are compared by text.
#[test]
fn given_one_cause_of_each_variant_then_each_equals_itself_and_no_other() {
    let built = causes();
    for (left_index, left) in built.iter().enumerate() {
        for (right_index, right) in built.iter().enumerate() {
            assert_eq!(
                left == right,
                left_index == right_index,
                "{left:?} and {right:?}"
            );
        }
    }
    let rebuilt = causes();
    for (left, right) in built.iter().zip(&rebuilt) {
        assert_eq!(left, right, "a cause built again is equal");
    }
}

/// Pairs of causes of one variant with different values.
fn different_pairs() -> Vec<(PrepareCause, PrepareCause)> {
    vec![
        (encode("\"x\""), encode("[]")),
        (
            PrepareCause::MarkerSource(boxed("no entropy")),
            PrepareCause::MarkerSource(boxed("refused")),
        ),
        (
            PrepareCause::IdRandom(boxed("no entropy")),
            PrepareCause::IdRandom(boxed("refused")),
        ),
        (
            PrepareCause::BatchIndexOutOfBounds {
                batch_index: 2,
                sequences: 2,
            },
            PrepareCause::BatchIndexOutOfBounds {
                batch_index: 3,
                sequences: 2,
            },
        ),
        (
            PrepareCause::BatchIndexOutOfBounds {
                batch_index: 2,
                sequences: 2,
            },
            PrepareCause::BatchIndexOutOfBounds {
                batch_index: 2,
                sequences: 3,
            },
        ),
        (
            PrepareCause::Markers(missing(1)),
            PrepareCause::Markers(missing(2)),
        ),
    ]
}

#[test]
fn given_causes_of_one_variant_with_different_values_then_they_differ() {
    for (left, right) in different_pairs() {
        assert_ne!(left, right);
        assert_ne!(
            PrepareError::new(0, left.clone()),
            PrepareError::new(0, right)
        );
        assert_ne!(
            PrepareError::new(0, left.clone()),
            PrepareError::new(1, left)
        );
    }
}

// No Go test: Go's %w wraps the marker functions' errors.
#[test]
fn given_a_marker_error_then_it_is_the_source() {
    let error = PrepareError::new(
        1,
        PrepareCause::Markers(SeqRefError::MarkerMissing {
            batch_index: 0,
            marker: 1_234_567_890_123_456,
        }),
    );
    let source = error.source().expect("the marker error");
    assert_eq!(
        source.to_string(),
        "reference to batch position 0: its marker 1234567890123456 is missing from the encoded data"
    );
    assert!(source.is::<SeqRefError>());
    let random = PrepareError::new(0, PrepareCause::IdRandom(boxed("no entropy")));
    assert_eq!(
        random.source().map(ToString::to_string),
        Some("no entropy".to_owned())
    );
    assert_eq!(
        random.to_string(),
        "prepare event 0: draw the random part of a ULID: no entropy"
    );
}
