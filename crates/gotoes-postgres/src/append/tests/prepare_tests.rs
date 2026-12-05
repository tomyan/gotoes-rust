//! Preparing a batch: the as-written form of each event, and the first
//! key the batch repeats.

use gotoes::{PreparedEvent, SeqRefError, SeqRefMarker};

use super::quote_event;
use crate::append::error::AppendError;
use crate::append::prepared::{PrepareRefusal, prepare_batch};
use crate::append::result::StoredContent;

/// The repeat `prepare_batch` stops at.
fn repeated(events: &[PreparedEvent]) -> crate::append::prepared::RepeatedKey<'_> {
    match prepare_batch(events) {
        Err(PrepareRefusal::Repeated(repeated)) => repeated,
        other => panic!("want a repeated key, got {other:?}"),
    }
}

// Go: TestPrepareBatchEvent_GivenReferencesToTwoPositions_WhenPrepared_ThenAsWrittenIsThePayloadAsTheCallerEncodedIt
// (append_statement_as_written_test.go). The event at position 3 refers to
// positions 2, 0 and 2: the statement gets its markers, the duplicate
// check its data with each marker replaced by the position it names.
#[test]
fn given_references_to_two_positions_when_prepared_then_as_written_is_the_payload_as_the_caller_encoded_it()
 {
    // Given
    let events = [
        quote_event("quote-0", "{}", &[]),
        quote_event("quote-1", "{}", &[]),
        quote_event("quote-2", "{}", &[]),
        quote_event(
            "quote-3",
            r#"{"first":1000000000000001,"others":[1000000000000002,1000000000000003],"note":"n"}"#,
            &[
                (1_000_000_000_000_001, 2),
                (1_000_000_000_000_002, 0),
                (1_000_000_000_000_003, 2),
            ],
        ),
    ];

    // When
    let prepared = prepare_batch(&events).expect("prepare");

    // Then
    assert_eq!(prepared[3].event.markers.len(), 3);
    assert_eq!(
        String::from_utf8(prepared[3].as_written.clone()).expect("UTF-8"),
        r#"{"first":2,"others":[0,2],"note":"n"}"#
    );
    assert_eq!(prepared[0].as_written, b"{}");
    assert_eq!(prepared.len(), 4);
}

// No Go test. A marker naming a position at or after its own event has no
// earlier position to stand for: the refusal names the event's position,
// and Go's text wraps the marker error.
#[test]
fn given_a_marker_naming_its_own_position_when_prepared_then_it_is_refused_naming_the_event() {
    // Given
    let mut own = quote_event("quote-1", r#"{"of":1000000000000001}"#, &[]);
    own.markers = vec![SeqRefMarker {
        marker: 1_000_000_000_000_001,
        batch_index: 1,
        start: 6,
        end: 22,
    }];
    let events = [quote_event("quote-0", "{}", &[]), own];

    // When
    let refusal = prepare_batch(&events);

    // Then
    let Err(PrepareRefusal::Error(error)) = refusal else {
        panic!("want a refusal, got {refusal:?}");
    };
    let source = SeqRefError::NoSequence {
        batch_index: 1,
        assigned: 1,
    };
    assert_eq!(error.to_string(), format!("prepare event 1: {source}"));
    assert!(
        matches!(error, AppendError::Prepare { position: 1, source: refused } if refused == source)
    );
}

// No Go test. A key repeated twice is reported at its first repeat,
// against the first copy, with the events before the repeat: the copy is
// the data as written, so two copies with different markers for one
// position are the same.
#[test]
fn given_a_key_repeated_twice_when_prepared_then_the_first_repeat_is_reported_against_the_first_copy()
 {
    // Given
    let first_copy = quote_event(
        "repeated",
        r#"{"of":1000000000000001}"#,
        &[(1_000_000_000_000_001, 0)],
    );
    let mut second_copy = quote_event(
        "repeated",
        r#"{"of":1000000000000002}"#,
        &[(1_000_000_000_000_002, 0)],
    );
    second_copy.schema_type = "quote_resent_v1".to_owned();
    let mut third_copy = quote_event("repeated", r#"{"third":true}"#, &[]);
    third_copy.schema_type = "quote_third_v1".to_owned();
    let events = [
        quote_event("quote-0", "{}", &[]),
        first_copy,
        quote_event("quote-2", "{}", &[]),
        second_copy,
        third_copy,
    ];

    // When
    let repeated = repeated(&events);

    // Then
    let earlier: Vec<&str> = repeated
        .earlier
        .iter()
        .map(|event| event.event.key.id.as_str())
        .collect();
    assert_eq!(earlier, ["quote-0", "repeated", "quote-2"]);
    assert_eq!(repeated.repeated.event.schema_type, "quote_resent_v1");
    assert_eq!(repeated.repeated.as_written, br#"{"of":0}"#);
    assert_eq!(
        repeated.own_copy,
        StoredContent {
            seq: 0,
            schema_type: "quote_requested_v1".to_owned(),
            data: br#"{"of":0}"#.to_vec(),
        }
    );
}

// No Go test. Keys that differ in any one part are different keys.
#[test]
fn given_keys_that_differ_in_one_part_when_prepared_then_none_is_a_repeat() {
    let base = quote_event("quote", "{}", &[]);
    let mut events = vec![base.clone()];
    for part in 0..5 {
        let mut event = base.clone();
        let key = &mut event.key;
        let field = [
            &mut key.owner,
            &mut key.namespace,
            &mut key.aggregate_type,
            &mut key.aggregate_id,
            &mut key.id,
        ];
        field.into_iter().nth(part).expect("five parts").push('x');
        events.push(event);
    }
    assert_eq!(prepare_batch(&events).expect("no repeat").len(), 6);
}
