//! The store's stream through a filter/map, and the error a read serves.

use std::collections::VecDeque;
use std::future::poll_fn;
use std::pin::pin;
use std::sync::Arc;

use futures_core::Stream;
use gotoes::{EventMetadata, IdempotencyConflictReason, StoreError, StoreErrorKind, StreamEvent};
use gotoes_authorise::filter_map_fn;
use serde_json::value::RawValue;

use super::{Served, Visible};
use crate::authorisation::{FilterMap, scoped};
use crate::routes::error_body_tests::Refused;
use crate::routes::scripted_tests::{Items, Starts, items_starting, stream_event};

#[derive(Debug)]
struct Unreadable;

impl std::fmt::Display for Unreadable {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("the quote cannot be read")
    }
}

impl std::error::Error for Unreadable {}

/// A scope's filter/map, as the read routes apply it: leaves out even
/// sequences, fails at `fail`, and keeps the rest.
fn odd(fail: i64) -> Arc<dyn FilterMap> {
    let filter_map = filter_map_fn(
        move |_: &String, metadata: &EventMetadata, data: Box<RawValue>| {
            let seq = metadata.seq.get();
            async move {
                tokio::task::yield_now().await;
                if seq == fail {
                    return Err(Unreadable);
                }
                Ok((seq % 2 == 1).then_some(data))
            }
        },
    );
    scoped(filter_map, Arc::new("carrier:north".to_owned()))
}

fn items(seqs: &[i64], last: Option<Refused>) -> Items {
    let mut items: VecDeque<_> = seqs.iter().map(|seq| Ok(stream_event(*seq))).collect();
    items.extend(last.map(Err));
    items_starting(items, Starts::default())
}

/// The sequences a stream yields until its end or its first error, and
/// that error's text.
async fn read<St: Stream<Item = Result<StreamEvent, Served<Refused>>>>(
    events: St,
) -> (Vec<i64>, Option<String>) {
    let mut events = pin!(events);
    let mut seqs = Vec::new();
    while let Some(item) = poll_fn(|context| events.as_mut().poll_next(context)).await {
        match item {
            Ok(item) => seqs.push(item.event.metadata.seq.get()),
            Err(error) => return (seqs, Some(error.to_string())),
        }
    }
    (seqs, None)
}

#[tokio::test]
async fn given_no_filter_map_then_the_stores_items_pass_through() {
    let refused = Refused {
        kind: Some(StoreErrorKind::StoreClosed),
        ..Refused::default()
    };
    let (seqs, error) = read(Visible::new(items(&[1, 2, 3], Some(refused)), None)).await;
    assert_eq!(seqs, [1, 2, 3]);
    assert_eq!(
        error.as_deref(),
        Some("the quote store refused: Some(StoreClosed)")
    );
}

#[tokio::test]
async fn given_a_filter_map_then_left_out_events_are_skipped_and_its_first_error_ends_the_stream() {
    let filter_map = odd(5);
    let (seqs, error) = read(Visible::new(
        items(&[1, 2, 3, 4, 5, 7], None),
        Some(Arc::clone(&filter_map)),
    ))
    .await;
    assert_eq!(seqs, [1, 3]);
    assert_eq!(
        error.as_deref(),
        Some("event filter/map failed: the quote cannot be read")
    );
    let (seqs, error) = read(Visible::new(items(&[2, 4], None), Some(filter_map))).await;
    assert!(seqs.is_empty());
    assert_eq!(
        error, None,
        "a stream whose events are all left out ends with the store's"
    );
}

#[test]
fn given_a_stores_error_as_a_served_error_then_its_kind_and_details_pass_through() {
    let refused = Refused {
        kind: Some(StoreErrorKind::IdempotencyConflict),
        seq: Some(7),
        reason: Some(IdempotencyConflictReason::PayloadDiffers),
        position: Some(2),
    };
    let served = Served::Store(refused);
    assert_eq!(served.kind(), StoreErrorKind::IdempotencyConflict);
    assert_eq!(served.existing_seq().map(gotoes::Seq::get), Some(7));
    assert_eq!(
        served.conflict_reason(),
        Some(IdempotencyConflictReason::PayloadDiffers)
    );
    assert_eq!(served.batch_position(), Some(2));
}

#[tokio::test]
async fn given_a_filter_maps_failure_as_a_served_error_then_its_kind_is_other_with_no_details() {
    let mut events = pin!(Visible::new(items(&[1], None), Some(odd(1))));
    let item = poll_fn(|context| events.as_mut().poll_next(context)).await;
    let failed: Served<Refused> = item.expect("an item").expect_err("the failure");
    assert_eq!(
        failed.to_string(),
        "event filter/map failed: the quote cannot be read"
    );
    assert_eq!(failed.kind(), StoreErrorKind::Other);
    assert_eq!(failed.existing_seq(), None);
    assert_eq!(failed.conflict_reason(), None);
    assert_eq!(failed.batch_position(), None);
    assert!(failed.detail().is_none() && failed.held_store_error().is_none());
    let source = std::error::Error::source(&failed).expect("the callback's error");
    assert_eq!(source.to_string(), "the quote cannot be read");
}

#[tokio::test]
async fn given_a_stores_error_that_holds_a_go_error_then_the_served_error_passes_it_through() {
    use gotoes::EventStore;
    let store = gotoes_memorystore::MemoryStore::new();
    let missing = store
        .event_by_seq(gotoes_testkit::seq(9))
        .await
        .expect_err("no event");
    assert!(
        missing.held_store_error().is_some(),
        "the memory store's error holds Go's"
    );
    let served = Served::Store(missing);
    let held = served.held_store_error().expect("passed through");
    assert_eq!(held.to_string(), "event with sequence 9 not found");
}
