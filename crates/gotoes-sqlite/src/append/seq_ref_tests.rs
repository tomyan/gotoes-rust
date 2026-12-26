//! Sequence references in a batch, as written and as stored. Go: the case
//! of `RunSeqRefEncodingContract` (`internal/testutil/seq_ref_encoding_contract.go`)
//! that needs a marker the test chooses, which only this crate's private
//! constructor gives, and the cases Go's contract does not have. The cases of Go's contract suites run from `tests/contracts.rs`,
//! through `gotoes-testkit`.

use gotoes::{
    EventParams, EventSeqRef, IdempotencyConflictReason, Payload, StoreError, StoreErrorKind,
};
use serde::Serialize;

use crate::fixture_tests::Blocking;
use crate::fixture_tests::{all_events, quote, seq, store_with_marker};
use crate::{Error, SqliteStore};

/// Go's `fixedSeqRefMarker`.
const FIXED_MARKER: i64 = 1_234_567_890_123_456;

/// Go's `SeqRefNoted`, with no reference for the first event of a batch.
#[derive(Debug, Clone, Serialize)]
struct Noted {
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    reference: Option<EventSeqRef>,
    note: String,
}

impl Payload for Noted {
    const SCHEMA_TYPE: &'static str = "seq_ref_noted_v1";
}

/// Go's `SeqRefAny`: a reference, or any JSON value in its place.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum AnyRef {
    Reference(EventSeqRef),
    Literal(serde_json::Value),
}

#[derive(Debug, Clone, Serialize)]
struct Any {
    #[serde(rename = "ref")]
    reference: AnyRef,
}

impl Payload for Any {
    const SCHEMA_TYPE: &'static str = "seq_ref_any_v1";
}

fn params<P: Payload>(payload: P) -> EventParams<P> {
    EventParams::new("item", "one", payload)
        .with_owner("seqref")
        .with_namespace("seqref")
}

fn noted(reference: Option<usize>, note: &str) -> Noted {
    Noted {
        reference: reference.map(EventSeqRef::new),
        note: note.to_owned(),
    }
}

// Go: RunSeqRefEncodingContract, "Given a batch whose second event carries its marker's digits in
// another field when appended then it is refused as repeated and nothing is stored"
#[test]
fn given_a_marker_whose_digits_are_in_another_field_when_appended_then_it_is_refused_and_nothing_is_stored()
 {
    let store = store_with_marker(FIXED_MARKER);

    let refused = store
        .add_batch_now([
            params(noted(None, "first")),
            params(noted(Some(0), "order 1234567890123456")),
        ])
        .expect_err("refused");

    assert_eq!(
        refused.to_string(),
        "prepare event 1: reference to batch position 0: its marker 1234567890123456 occurs 2 times in the encoded data"
    );
    assert_eq!(refused.kind(), StoreErrorKind::InvalidSeqRef);
    assert!(all_events(&store).is_empty());
}

#[test]
fn given_a_stored_referencing_event_when_retried_with_another_target_then_it_conflicts_at_its_sequence()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let seqs = store
        .add_batch_now([
            params(noted(None, "first")).with_id("first"),
            params(noted(Some(0), "second")).with_id("second"),
        ])
        .expect("appended");
    store
        .add_event_now(quote("between", "acme"))
        .expect("appended");

    // The retry's reference is patched with the sequence its first event
    // takes in the retried batch, which is the stored one only if that
    // event is new: here it is the quote's, so the stored payload differs.
    let retry = store.add_batch_now([
        params(noted(None, "other")).with_id("other"),
        params(noted(Some(0), "second")).with_id("second"),
    ]);

    assert_eq!(
        retry,
        Err(Error::IdempotencyConflict(
            gotoes::IdempotencyConflict::new(
                Some(seqs[1]),
                IdempotencyConflictReason::PayloadDiffers
            )
        ))
    );
}

fn any(reference: AnyRef) -> Any {
    Any { reference }
}

#[test]
fn given_a_repeat_of_a_stored_referencing_event_whose_literal_equals_its_stored_sequence_then_it_already_exists()
 {
    // A repeat of a stored key is compared with the stored, patched data,
    // in which the reference is the sequence it was given.
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let seqs = store
        .add_batch_now([
            params(any(AnyRef::Literal(serde_json::json!("first")))),
            params(any(AnyRef::Reference(EventSeqRef::new(0)))).with_id("repeated"),
        ])
        .expect("appended");

    let retry = store.add_event_now(
        params(any(AnyRef::Literal(
            serde_json::json!({"batch_index": seqs[0].get()}),
        )))
        .with_id("repeated"),
    );

    assert_eq!(
        retry,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            Some(seqs[1])
        )))
    );
}

#[test]
fn given_a_stored_referencing_event_retried_where_its_position_equals_its_stored_reference_then_it_conflicts()
 {
    // A repeat of a stored key is compared on the patched data: the
    // retry's reference names position 1, as the stored one holds
    // sequence 1, but it is patched to the sequence position 1 takes now.
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let seqs = store
        .add_batch_now([
            params(any(AnyRef::Literal(serde_json::json!("first")))),
            params(any(AnyRef::Reference(EventSeqRef::new(0)))).with_id("repeated"),
        ])
        .expect("appended");
    assert_eq!(seqs, [seq(1), seq(2)]);

    let retry = store.add_batch_now([
        params(any(AnyRef::Literal(serde_json::json!("c")))).with_id("c"),
        params(any(AnyRef::Literal(serde_json::json!("d")))).with_id("d"),
        params(any(AnyRef::Reference(EventSeqRef::new(1)))).with_id("repeated"),
    ]);

    assert_eq!(
        retry,
        Err(Error::IdempotencyConflict(
            gotoes::IdempotencyConflict::new(
                Some(seq(2)),
                IdempotencyConflictReason::PayloadDiffers
            )
        ))
    );
    assert_eq!(all_events(&store).len(), 2);
}

#[test]
fn given_a_marker_source_that_repeats_when_two_events_of_a_batch_each_carry_a_reference_then_the_second_is_refused()
 {
    // The markers of one batch are drawn from one context, so no marker is
    // handed out twice in it: a source that gives one value is refused at
    // the second reference, in whichever event it is.
    let store = store_with_marker(FIXED_MARKER);

    let refused = store
        .add_batch_now([
            params(noted(None, "first")),
            params(noted(Some(0), "second")).with_id("second"),
            params(noted(Some(0), "third")).with_id("third"),
        ])
        .expect_err("refused");

    let Error::Prepare(prepare) = &refused else {
        panic!("not a preparation error: {refused:?}");
    };
    assert_eq!(prepare.position(), 2);
    assert!(
        matches!(prepare.cause(), gotoes::PrepareCause::MarkerSource(_)),
        "{refused}"
    );
    assert!(all_events(&store).is_empty());
}
