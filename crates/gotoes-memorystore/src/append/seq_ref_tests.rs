//! Sequence references in a batch, as written and as stored. Go: the cases
//! of `RunSeqRefEncodingContract` (`internal/testutil/seq_ref_encoding_contract.go`)
//! that `memorystore/seq_ref_encoding_test.go` runs, and of
//! `RunReservedKeyContract` (`internal/testutil/reserved_key_contract.go`)
//! for `AddEvent` and `AddEventBatch`.

use gotoes::{
    EventParams, EventSeqRef, IdempotencyConflictReason, Payload, StoreError, StoreErrorKind,
};
use serde::{Deserialize, Serialize};

use crate::fixture_tests::Blocking;
use crate::fixture_tests::{all_events, quote, seq, step, store_with_marker};
use crate::{Error, MemoryStore};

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

/// Go's `SeqRefEmbedded`: the reference's field beside the others.
#[derive(Debug, Clone, Serialize)]
struct Embedded {
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    reference: Option<EventSeqRef>,
    note: String,
}

impl Payload for Embedded {
    const SCHEMA_TYPE: &'static str = "seq_ref_embedded_v1";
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

/// The reference as read back.
#[derive(Deserialize)]
struct Read {
    #[serde(rename = "ref")]
    reference: EventSeqRef,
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

/// Go's `seqRefBatchWithRepeat`: a first event, a second that refers to
/// it, and a third under the second's key.
fn with_repeat<P: Payload>(first: P, second: P, third: P) -> Vec<EventParams<P>> {
    vec![
        params(first),
        params(second).with_id("repeated"),
        params(third).with_id("repeated"),
    ]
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

// Go: RunSeqRefEncodingContract, "Given a batch whose second event shows its reference to the
// first when appended then it reads back with the first's sequence"
#[test]
fn given_a_shown_reference_when_appended_then_it_reads_back_with_the_first_events_sequence() {
    let store = MemoryStore::new();
    store
        .add_event_now(quote("earlier", "acme"))
        .expect("appended");

    let seqs = store
        .add_batch_now([
            params(noted(None, "first")),
            params(noted(Some(0), "second")),
        ])
        .expect("appended");

    let stored = store.event_by_seq_now(seqs[1]).expect("stored");
    let read: Read = serde_json::from_str(stored.data.get()).expect("a reference");
    assert_eq!(read.reference.seq(), Some(seqs[0]));
    assert_eq!(seqs[0], seq(2));
}

// Go: RunSeqRefEncodingContract, "Given a batch whose second event embeds its reference beside
// other fields when appended then it reads back with the first's sequence"
#[test]
fn given_an_embedded_reference_when_appended_then_it_reads_back_with_the_first_events_sequence() {
    let store = MemoryStore::new();
    store
        .add_event_now(quote("earlier", "acme"))
        .expect("appended");
    let embedded = |reference: Option<usize>, note: &str| Embedded {
        reference: reference.map(EventSeqRef::new),
        note: note.to_owned(),
    };

    let seqs = store
        .add_batch_now([
            params(embedded(None, "first")),
            params(embedded(Some(0), "second")),
        ])
        .expect("appended");

    let stored = store.event_by_seq_now(seqs[1]).expect("stored");
    assert_eq!(stored.data.get(), r#"{"batch_index":2,"note":"second"}"#);
}

// Go: RunSeqRefEncodingContract, "Given a batch with a shown reference appended twice when the
// second append is classified then it is an identical retry, not a conflict"
#[test]
fn given_a_batch_with_a_reference_appended_twice_then_the_retry_already_exists_at_the_first_sequence()
 {
    let store = MemoryStore::new();
    let batch = || {
        [
            params(noted(None, "first")).with_id("first"),
            params(noted(Some(0), "second")).with_id("second"),
        ]
    };
    let seqs = store.add_batch_now(batch()).expect("appended");

    let retry = store.add_batch_now(batch()).expect_err("a retry");

    assert_eq!(
        retry,
        Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(Some(seqs[0])))
    );
    assert_eq!(all_events(&store).len(), 2);
}

#[test]
fn given_a_stored_referencing_event_when_retried_with_another_target_then_it_conflicts_at_its_sequence()
 {
    let store = MemoryStore::new();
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

// Go: RunSeqRefEncodingContract, "Given a batch that repeats a referencing event's key with the
// same payload when appended then it is a duplicate at sequence 0 on both stores, not a conflict"
#[test]
fn given_a_referencing_events_key_repeated_with_the_same_payload_then_it_already_exists_at_no_sequence()
 {
    let store = MemoryStore::new();

    let refused = store.add_batch_now(with_repeat(
        noted(None, "first"),
        noted(Some(0), "same"),
        noted(Some(0), "same"),
    ));

    assert_eq!(
        refused,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            None
        )))
    );
    assert!(all_events(&store).is_empty());
}

// Go: RunSeqRefEncodingContract, "Given a batch that repeats a referencing event's key with a
// different payload when appended then it is a conflict on both stores"
#[test]
fn given_a_referencing_events_key_repeated_with_another_payload_then_it_conflicts_at_no_sequence() {
    let store = MemoryStore::new();

    let refused = store.add_batch_now(with_repeat(
        noted(None, "first"),
        noted(Some(0), "one"),
        noted(Some(0), "two"),
    ));

    assert_eq!(
        refused,
        Err(Error::IdempotencyConflict(
            gotoes::IdempotencyConflict::new(None, IdempotencyConflictReason::PayloadDiffers)
        ))
    );
    assert!(all_events(&store).is_empty());
}

fn any(reference: AnyRef) -> Any {
    Any { reference }
}

// Go: RunSeqRefEncodingContract, "Given a batch that repeats a referencing event's key with a
// literal equal to the reference as written when appended then it is a duplicate at sequence 0
// on both stores"
#[test]
fn given_a_repeat_whose_literal_equals_the_reference_as_written_then_it_already_exists_at_no_sequence()
 {
    let store = MemoryStore::new();

    let refused = store.add_batch_now(with_repeat(
        any(AnyRef::Literal(serde_json::json!("first"))),
        any(AnyRef::Reference(EventSeqRef::new(0))),
        any(AnyRef::Literal(serde_json::json!({"batch_index": 0}))),
    ));

    assert_eq!(
        refused,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            None
        )))
    );
    assert!(all_events(&store).is_empty());
}

// Go: RunSeqRefEncodingContract, "Given a batch that repeats a referencing event's key with a
// literal equal to the sequence it would take when appended then it is a conflict on both stores"
#[test]
fn given_a_repeat_whose_literal_equals_the_sequence_it_would_take_then_it_conflicts_at_no_sequence()
{
    let store = MemoryStore::new();

    let refused = store.add_batch_now(with_repeat(
        any(AnyRef::Literal(serde_json::json!("first"))),
        any(AnyRef::Reference(EventSeqRef::new(0))),
        any(AnyRef::Literal(serde_json::json!({"batch_index": 1}))),
    ));

    assert_eq!(
        refused,
        Err(Error::IdempotencyConflict(
            gotoes::IdempotencyConflict::new(None, IdempotencyConflictReason::PayloadDiffers)
        ))
    );
    assert!(all_events(&store).is_empty());
}

#[test]
fn given_a_repeat_of_a_stored_referencing_event_whose_literal_equals_its_stored_sequence_then_it_already_exists()
 {
    // A repeat of a stored key is compared with the stored, patched data,
    // in which the reference is the sequence it was given.
    let store = MemoryStore::new();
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
    let store = MemoryStore::new();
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

// Go: RunReservedKeyContract, the AddEvent and AddEventBatch cases
#[test]
fn given_an_event_under_a_reserved_key_when_appended_alone_or_in_a_batch_then_it_is_refused_naming_the_key()
 {
    for aggregate_type in ["watermark", "system"] {
        let reserved = || {
            EventParams::new(aggregate_type, "contiguous", step("reserved"))
                .with_owner("system")
                .with_namespace("system")
        };
        let store = MemoryStore::new();

        let alone = store.add_event_now(reserved()).expect_err("refused");
        let in_batch = store
            .add_batch_now([
                EventParams::new("ordering", "a", step("ordinary")),
                reserved(),
            ])
            .expect_err("refused");

        for refused in [alone, in_batch] {
            let text = refused.to_string();
            assert!(text.contains("reserved"), "{text}");
            assert!(
                text.contains(&format!(
                    r#"namespace "system", aggregate type "{aggregate_type}""#
                )),
                "{text}"
            );
            assert_eq!(refused.kind(), StoreErrorKind::ReservedKey);
        }
        assert!(all_events(&store).is_empty());
    }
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
