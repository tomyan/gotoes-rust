//! A historical read that asks for at least a sequence. Go:
//! `memorystore/at_least_sequence_test.go`.

use gotoes::{
    Delivery, EventParams, HistoricalRead, QueryOptions, Seq, StoreError, StoreErrorKind,
};

use crate::fixture_tests::{QuoteReceived, ids, quote_received, seq};
use crate::{AggregateScope, Error, MemoryStore};

fn params(aggregate_id: &str) -> EventParams<QuoteReceived> {
    EventParams::new("a", aggregate_id, quote_received("acme", "1")).with_namespace("n")
}

/// Go's `atLeastStore`: one event, at sequence 1.
fn store_of_one() -> MemoryStore {
    let store = MemoryStore::new();
    store.add_event(params("1")).expect("appended");
    store
}

fn at_least(wanted: Seq) -> QueryOptions {
    QueryOptions::default().with_delivery(Delivery::Historical(
        HistoricalRead::default().with_at_least(wanted),
    ))
}

fn seqs(store: &MemoryStore, options: &QueryOptions) -> Result<Vec<Seq>, Error> {
    let events = store.query_events(&[], options)?;
    Ok(events.iter().map(|event| event.metadata.seq).collect())
}

// Go: TestAtLeastSequence_GivenASequenceTheStoreHolds_ThenTheReadReturnsItsEvents
#[test]
fn given_a_sequence_the_store_holds_then_the_read_returns_its_events() {
    let store = store_of_one();

    assert_eq!(seqs(&store, &at_least(seq(1))), Ok(vec![seq(1)]));
}

// Go: TestAtLeastSequence_GivenASequenceAboveEveryCommittedOne_ThenNextReturnsSequenceNotCommittedError
#[test]
fn given_a_sequence_above_every_assigned_one_then_the_read_is_refused_naming_both() {
    let store = store_of_one();

    let refused = seqs(&store, &at_least(seq(6))).expect_err("refused");

    assert_eq!(
        refused,
        Error::SequenceNotCommitted {
            wanted: seq(6),
            highest: Some(seq(1)),
        }
    );
    assert_eq!(refused.kind(), StoreErrorKind::SequenceNotCommitted);
    assert_eq!(
        refused.to_string(),
        "the read asked for at least sequence 6, and the highest sequence the store has assigned is 1"
    );
}

#[test]
fn given_an_empty_store_then_a_read_for_at_least_sequence_1_is_refused_with_no_highest() {
    let store = MemoryStore::new();

    let refused = seqs(&store, &at_least(seq(1))).expect_err("refused");

    assert_eq!(
        refused,
        Error::SequenceNotCommitted {
            wanted: seq(1),
            highest: None,
        }
    );
    assert!(
        refused.to_string().ends_with("has assigned is 0"),
        "{refused}"
    );
}

// Go: TestAtLeastSequence_GivenToSequenceAtTheTipAndAnAtLeastSequenceAboveIt_ThenTheReadReturnsItsEvents
#[test]
fn given_an_upper_bound_at_the_highest_and_at_least_above_it_then_the_read_returns_its_events() {
    let store = store_of_one();

    let options = at_least(seq(6)).with_to_seq(seq(1));

    assert_eq!(seqs(&store, &options), Ok(vec![seq(1)]));
}

// Go: TestAtLeastSequence_GivenTheTipsEventErased_WhenAReadAsksForItsSequence_ThenItReturnsTheEventsBelowIt
#[test]
fn given_the_highest_event_erased_when_a_read_asks_for_its_sequence_then_it_returns_the_events_below()
 {
    let store = store_of_one();
    let erased = store.add_event(params("2")).expect("appended");
    store
        .erase_aggregate_events(AggregateScope {
            owner: "default",
            namespace: "n",
            aggregate_type: "a",
            aggregate_id: "2",
        })
        .expect("erased");

    assert_eq!(seqs(&store, &at_least(erased)), Ok(vec![seq(1)]));
}

#[test]
fn given_a_read_from_now_asking_for_an_unassigned_sequence_then_it_returns_nothing() {
    // Go answers a historical FromNow read before it checks the target.
    let store = store_of_one();

    let options = at_least(seq(6)).with_start(gotoes::Start::Now);

    assert_eq!(seqs(&store, &options), Ok(Vec::new()));
    assert!(ids(&store.query_events(&[], &options).expect("read")).is_empty());
}
