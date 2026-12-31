//! The rules of an append's batch, on keys the test stores. Go:
//! `appendBatchLocked`, `memoryEvent` and `duplicateEventError`
//! (`memorystore/append.go`); the stores' own append tests run the cases of
//! Go's append and idempotency tests on each store.

use std::borrow::Cow;
use std::collections::HashMap;

use gotoes::{
    EncodedPayload, ErasureConfig, Event, EventAlreadyExists, EventBatch, EventKey, EventMetadata,
    EventParams, IdempotencyConflict, IdempotencyConflictReason, Origin, PrepareCause, Seq,
    SeqRefMarker,
};
use serde_json::value::RawValue;
use time::Duration;

use crate::fixture_tests::{appended_at, key, seq};
use crate::{Error, StoredEvent, StoredKeys, accept_batch};

/// The marker an encoded reference writes where the sequence goes.
const MARKER: i64 = 1_000_000_000_000_000;

/// Keys the test stores, or a failure of every lookup.
#[derive(Default)]
struct Keys {
    stored: HashMap<EventKey, StoredEvent<'static>>,
    failing: bool,
}

impl Keys {
    fn holding(id: &str, data: &str, stored_seq: Option<Seq>) -> Self {
        let stored = StoredEvent {
            schema_type: Cow::Borrowed("quote_received_v1"),
            data: Cow::Owned(data.as_bytes().to_vec()),
            seq: stored_seq,
        };
        Self {
            stored: HashMap::from([(key("quotes", id), stored)]),
            failing: false,
        }
    }
}

impl StoredKeys for Keys {
    type Error = String;

    fn stored(&self, key: &EventKey) -> Result<Option<StoredEvent<'_>>, String> {
        if self.failing {
            return Err("disk I/O error".to_owned());
        }
        Ok(self.stored.get(key).cloned())
    }
}

/// The quote `id` in the namespace `quotes`, its JSON `data`, holding the
/// markers of `refs`.
fn quote(id: &str, data: &str, refs: Vec<SeqRefMarker>) -> EventParams<EncodedPayload> {
    let data = RawValue::from_string(data.to_owned()).expect("JSON");
    EventParams::new(
        "delivery",
        "delivery-1",
        EncodedPayload::new("quote_received_v1", data, refs),
    )
    .with_namespace("quotes")
    .with_id(id)
}

/// A reference to the event at `batch_index`.
fn reference(batch_index: usize) -> SeqRefMarker {
    SeqRefMarker {
        marker: MARKER,
        batch_index,
        ..SeqRefMarker::default()
    }
}

const ACME: &str = r#"{"carrier":"acme","price":"12.50"}"#;

fn batch(events: Vec<EventParams<EncodedPayload>>) -> EventBatch {
    let mut batch = EventBatch::new();
    for event in events {
        batch.push_encoded(event);
    }
    batch
}

fn accept(
    events: Vec<EventParams<EncodedPayload>>,
    keys: &Keys,
    highest: Option<i64>,
) -> Result<Vec<Event>, Error<String>> {
    accept_batch(batch(events), keys, highest.map(seq), appended_at(), || {
        Ok(MARKER)
    })
}

fn refusal(
    events: Vec<EventParams<EncodedPayload>>,
    keys: &Keys,
    highest: Option<i64>,
) -> Error<String> {
    match accept(events, keys, highest) {
        Ok(accepted) => panic!("accepted at {:?}", seqs(&accepted)),
        Err(error) => error,
    }
}

fn seqs(events: &[Event]) -> Vec<Seq> {
    events.iter().map(|event| event.metadata.seq).collect()
}

// Go: appendBatchLocked gives each event the next sequence in batch order,
// and memoryEvent stamps the batch's time, its key and its schema type.
#[test]
fn given_a_batch_then_each_event_is_given_the_next_sequence_after_the_highest() {
    let origin = Origin::new("dispatcher").with_agent("quote-service");
    let expires_at = appended_at() + Duration::days(30);
    let events = vec![
        quote("quote-1", ACME, Vec::new())
            .with_origin(origin.clone())
            .with_erasure(ErasureConfig::at(expires_at)),
        quote("quote-2", ACME, Vec::new()),
    ];

    let accepted = accept(events.clone(), &Keys::default(), Some(5)).expect("accepted");
    assert_eq!(seqs(&accepted), [seq(6), seq(7)]);
    let expected = EventMetadata::new(
        seq(6),
        key("quotes", "quote-1"),
        appended_at(),
        "quote_received_v1".to_owned(),
    )
    .with_origin(origin)
    .with_erasure(ErasureConfig::at(expires_at));
    assert_eq!(accepted[0].metadata, expected);
    assert_eq!(accepted[1].metadata.erasure, None);
    assert_eq!(accepted[0].data.get(), ACME);

    let from_empty = accept(events, &Keys::default(), None).expect("accepted");
    assert_eq!(seqs(&from_empty), [seq(1), seq(2)]);
}

// Go: an event that names an owner keeps it.
#[test]
fn given_an_event_with_an_owner_then_it_keeps_it() {
    let event = quote("quote-1", ACME, Vec::new()).with_owner("tenant-7");
    let accepted = accept(vec![event], &Keys::default(), None).expect("accepted");
    assert_eq!(accepted[0].metadata.owner, "tenant-7");
}

// Go: PatchSeqRefMarkers gives a reference the sequence of the earlier
// event of the batch it names.
#[test]
fn given_a_reference_to_an_earlier_event_then_its_sequence_is_written_in() {
    let events = vec![
        quote("quote-1", ACME, Vec::new()),
        quote("quote-2", ACME, Vec::new()),
        quote(
            "acceptance-1",
            &format!(r#"{{"accepts":{MARKER}}}"#),
            vec![reference(1)],
        ),
    ];

    let accepted = accept(events, &Keys::default(), Some(40)).expect("accepted");

    assert_eq!(accepted[2].data.get(), r#"{"accepts":42}"#);
}

// Go: duplicateEventError against the stored event: the same content is
// an identical retry, other content a conflict, each with the stored
// sequence.
#[test]
fn given_a_stored_key_then_the_event_is_refused_as_a_retry_or_a_conflict_with_its_sequence() {
    let keys = Keys::holding("quote-1", ACME, Some(seq(3)));

    assert_eq!(
        refusal(vec![quote("quote-1", ACME, Vec::new())], &keys, Some(3)),
        Error::EventAlreadyExists(EventAlreadyExists::new(Some(seq(3))))
    );
    let other = r#"{"carrier":"acme","price":"11.00"}"#;
    assert_eq!(
        refusal(vec![quote("quote-1", other, Vec::new())], &keys, Some(3)),
        Error::IdempotencyConflict(IdempotencyConflict::new(
            Some(seq(3)),
            IdempotencyConflictReason::PayloadDiffers
        ))
    );
    let unreadable = Keys::holding("quote-1", ACME, None);
    assert_eq!(
        refusal(
            vec![quote("quote-1", ACME, Vec::new())],
            &unreadable,
            Some(3)
        ),
        Error::EventAlreadyExists(EventAlreadyExists::new(None))
    );
}

// Go: a stored key is found before the batch's own: the second event of a
// batch whose key is stored is refused against the stored event.
#[test]
fn given_a_stored_key_written_twice_in_a_batch_then_the_stored_event_refuses_it() {
    let keys = Keys::holding("quote-2", ACME, Some(seq(1)));
    let events = vec![
        quote("quote-2", ACME, Vec::new()),
        quote("quote-2", ACME, Vec::new()),
    ];

    assert_eq!(
        refusal(events, &keys, Some(1)),
        Error::EventAlreadyExists(EventAlreadyExists::new(Some(seq(1))))
    );
}

// Go: an earlier event of the batch with the key is compared as written,
// and the refusal carries no sequence.
#[test]
fn given_a_key_written_twice_in_a_batch_then_the_second_is_refused_with_no_sequence() {
    let same = vec![
        quote("quote-1", ACME, Vec::new()),
        quote("quote-1", ACME, Vec::new()),
    ];
    assert_eq!(
        refusal(same, &Keys::default(), None),
        Error::EventAlreadyExists(EventAlreadyExists::new(None))
    );

    let other = vec![
        quote("quote-1", ACME, Vec::new()),
        quote("quote-1", r#"{"carrier":"swift"}"#, Vec::new()),
    ];
    assert_eq!(
        refusal(other, &Keys::default(), None),
        Error::IdempotencyConflict(IdempotencyConflict::new(
            None,
            IdempotencyConflictReason::PayloadDiffers
        ))
    );
}

// Go (SeqRefsAsWritten): two events of a batch with one key and the same
// reference, written as the batch position it names, are the same event,
// though their sequences would differ.
#[test]
fn given_a_key_written_twice_with_one_reference_then_the_second_is_an_identical_retry() {
    let acceptance = || {
        quote(
            "acceptance-1",
            &format!(r#"{{"accepts":{MARKER}}}"#),
            vec![reference(0)],
        )
    };
    let events = vec![
        quote("quote-1", ACME, Vec::new()),
        acceptance(),
        acceptance(),
    ];

    assert_eq!(
        refusal(events, &Keys::default(), None),
        Error::EventAlreadyExists(EventAlreadyExists::new(None))
    );
}

// The SQLite store's append (slice SQ1): a failed lookup of a key is the
// store's own failure, returned as it was.
#[test]
fn given_a_failed_lookup_then_the_store_s_failure_is_returned() {
    let keys = Keys {
        failing: true,
        ..Keys::default()
    };

    assert_eq!(
        refusal(vec![quote("quote-1", ACME, Vec::new())], &keys, None),
        Error::Store("disk I/O error".to_owned())
    );
}

// Not in Go, whose sequences wrap: a batch past the last sequence is
// refused, at the first event past it.
#[test]
fn given_the_last_sequence_assigned_then_a_further_event_is_refused() {
    let one = || vec![quote("quote-1", ACME, Vec::new())];
    assert_eq!(
        refusal(one(), &Keys::default(), Some(i64::MAX)),
        Error::SequencesExhausted
    );
    let accepted = accept(one(), &Keys::default(), Some(i64::MAX - 1)).expect("accepted");
    assert_eq!(seqs(&accepted), [seq(i64::MAX)]);

    let two = vec![
        quote("quote-1", ACME, Vec::new()),
        quote("quote-2", ACME, Vec::new()),
    ];
    assert_eq!(
        refusal(two, &Keys::default(), Some(i64::MAX - 1)),
        Error::SequencesExhausted
    );
}

// Go: PrepareBatchEvent's refusal names the event's position.
#[test]
fn given_an_event_that_cannot_be_prepared_then_it_is_refused_at_its_position() {
    let events = vec![
        quote("quote-1", ACME, Vec::new()),
        EventParams::new("", "delivery-1", quote("quote-2", ACME, Vec::new()).payload),
    ];

    let Err(Error::Prepare(refusal)) = accept(events, &Keys::default(), None) else {
        panic!("not refused while prepared");
    };

    assert_eq!(refusal.position(), 1);
    assert!(matches!(
        refusal.cause(),
        PrepareCause::AggregateTypeRequired
    ));
}
