//! The size of an event's row and the refusal of one above the limit
//! (founder decision 100), and the seed's limit. Not in Go, which has no
//! Durable Object store.

use gotoes::{Event, EventKey, EventMetadata, Origin};
use gotoes_testkit::seq;
use serde_json::value::RawValue;
use time::macros::datetime;

use super::{EVENT_SIZE_LIMIT, SEQ_LIMIT, check_seed, event_size, refuse};
use crate::{Error, OpenError};

/// The bytes counted for the integer columns of every row.
const INTEGERS: usize = 64;

/// An event at `at` with a one-letter key, schema type and actor, no agent,
/// and a payload of `data`.
fn event(at: i64, data: &str) -> Event {
    let key = EventKey {
        owner: "o".to_owned(),
        namespace: "n".to_owned(),
        aggregate_type: "t".to_owned(),
        aggregate_id: "a".to_owned(),
        id: "i".to_owned(),
    };
    let mut metadata = EventMetadata::new(seq(at), key, datetime!(2027-03-03 12:00 UTC), "s");
    metadata.origin = Origin {
        actor: "c".to_owned(),
        agent: None,
    };
    Event {
        metadata,
        data: RawValue::from_string(data.to_owned()).expect("JSON"),
    }
}

/// A JSON string payload whose text is `bytes` long.
fn payload(bytes: usize) -> String {
    format!("\"{}\"", "q".repeat(bytes - 2))
}

/// An event at `at` whose row is exactly `size` bytes.
fn sized(at: i64, size: usize) -> Event {
    event(at, &payload(size - INTEGERS - 7))
}

#[test]
fn given_an_event_then_its_size_is_its_texts_and_eight_bytes_for_each_integer() {
    let mut quote = event(1, "{}");
    assert_eq!(event_size(&quote), INTEGERS + 7 + 2);

    quote.metadata.origin.agent = Some("ab".to_owned());
    quote.metadata.aggregate_id = "delivery-1".to_owned();
    assert_eq!(event_size(&quote), INTEGERS + 7 + 2 + 2 + 9);
}

// Each text of a different length, a power of two, so that the size tells
// which were counted: a column counted twice or left out gives another sum.
#[test]
fn given_texts_of_different_lengths_then_each_is_counted_once() {
    let key = EventKey {
        owner: "o".to_owned(),
        namespace: "n".repeat(2),
        aggregate_type: "t".repeat(4),
        aggregate_id: "a".repeat(8),
        id: "i".repeat(16),
    };
    let mut metadata =
        EventMetadata::new(seq(1), key, datetime!(2027-03-03 12:00 UTC), "s".repeat(32));
    metadata.origin = Origin {
        actor: "c".repeat(64),
        agent: Some("g".repeat(128)),
    };
    let quote = Event {
        metadata,
        data: RawValue::from_string(payload(256)).expect("JSON"),
    };

    assert_eq!(event_size(&quote), INTEGERS + 511);
}

#[test]
fn given_text_of_several_bytes_a_character_then_its_bytes_are_counted() {
    let mut quote = event(1, "\"é\"");
    quote.metadata.namespace = "ü".to_owned();

    assert_eq!(event_size(&quote), INTEGERS + 7 + 1 + 4);
}

#[test]
fn given_an_event_of_exactly_the_limit_then_it_is_taken() {
    let batch = [sized(1, EVENT_SIZE_LIMIT)];

    assert_eq!(event_size(&batch[0]), EVENT_SIZE_LIMIT);
    assert_eq!(refuse(&batch), Ok(()));
}

#[test]
fn given_events_above_the_limit_then_the_first_is_refused_with_its_position_and_size() {
    let batch = [
        sized(1, 100),
        sized(2, EVENT_SIZE_LIMIT + 1),
        sized(3, EVENT_SIZE_LIMIT + 5),
    ];

    assert_eq!(
        refuse(&batch),
        Err(Error::EventTooLarge {
            position: 1,
            size: EVENT_SIZE_LIMIT + 1,
            limit: EVENT_SIZE_LIMIT,
        })
    );
}

#[test]
fn given_a_batch_of_events_under_the_limit_then_it_is_taken_whatever_its_total() {
    let batch = [sized(1, EVENT_SIZE_LIMIT), sized(2, EVENT_SIZE_LIMIT)];

    assert_eq!(refuse(&batch), Ok(()));
    assert_eq!(refuse(&[]), Ok(()));
}

#[test]
fn given_seeds_then_those_above_the_sequence_limit_are_refused() {
    assert_eq!(check_seed(None), Ok(()));
    assert_eq!(check_seed(Some(seq(1))), Ok(()));
    assert_eq!(check_seed(Some(seq(SEQ_LIMIT))), Ok(()));
    assert_eq!(
        check_seed(Some(seq(SEQ_LIMIT + 1))),
        Err(OpenError::SeedOutOfRange {
            seed: seq(SEQ_LIMIT + 1)
        })
    );
    assert_eq!(
        check_seed(Some(seq(i64::MAX))),
        Err(OpenError::SeedOutOfRange {
            seed: seq(i64::MAX)
        })
    );
}
