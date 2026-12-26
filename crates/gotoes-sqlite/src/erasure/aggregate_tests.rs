//! Erasure of one aggregate. Go: `memorystore/erase_aggregate_test.go`.

use gotoes::{
    EraseScope, EraseScopeError, EraserStore, EventParams, Filter, Owners, Payload, QueryOptions,
    Seq,
};
use serde::Serialize;

use crate::fixture_tests::{Blocking, Now, stored_ids, stored_keys};
use crate::{Error, SqliteStore};

/// Go's `EraseFactEvent`.
#[derive(Serialize)]
struct Fact {
    message: String,
}

impl Payload for Fact {
    const SCHEMA_TYPE: &'static str = "erase_fact_v1";
}

/// Go's `EraseRollupEvent`.
#[derive(Serialize)]
struct Rollup {
    total: u32,
}

impl Payload for Rollup {
    const SCHEMA_TYPE: &'static str = "erase_rollup_v1";
}

/// The four parts of an aggregate, as Go's tests pass them.
#[derive(Debug, Clone, Copy)]
struct Parts<'a> {
    owner: &'a str,
    namespace: &'a str,
    aggregate_type: &'a str,
    aggregate_id: &'a str,
}

impl Parts<'_> {
    /// The scope that names it, or the refusal of an empty part.
    fn scope(self) -> Result<EraseScope, EraseScopeError> {
        EraseScope::new(
            self.owner,
            self.namespace,
            self.aggregate_type,
            self.aggregate_id,
        )
    }
}

fn scope<'a>(
    owner: &'a str,
    namespace: &'a str,
    aggregate_type: &'a str,
    aggregate_id: &'a str,
) -> Parts<'a> {
    Parts {
        owner,
        namespace,
        aggregate_type,
        aggregate_id,
    }
}

/// Erases the aggregate `at` names.
fn erase(store: &SqliteStore, at: Parts<'_>) -> Result<u64, Error> {
    store
        .erase_aggregate_events(&at.scope().expect("a scope"))
        .now()
}

/// Go's `appendEraseEvent`.
fn append<P: Payload + Send + 'static>(
    store: &SqliteStore,
    at: Parts<'_>,
    id: &str,
    payload: P,
) -> Seq {
    store
        .add_event_now(
            EventParams::new(at.aggregate_type, at.aggregate_id, payload)
                .with_owner(at.owner)
                .with_namespace(at.namespace)
                .with_id(id),
        )
        .expect("appended")
}

fn fact(message: &str) -> Fact {
    Fact {
        message: message.to_owned(),
    }
}

/// Go's `countAggregateEvents`.
fn count(store: &SqliteStore, at: Parts<'_>) -> usize {
    let filter = Filter::default()
        .with_owners(Owners::Only(vec![at.owner.to_owned()]))
        .with_namespace(at.namespace)
        .with_aggregate_type(at.aggregate_type)
        .with_aggregate_ids([at.aggregate_id]);
    store
        .read_events(&[filter], &QueryOptions::default())
        .expect("read")
        .len()
}

// Go: TestEraseAggregateEventsDeletesFactsAndRollupsForExactlyOneAggregate
#[test]
fn given_an_aggregate_and_neighbours_differing_by_one_part_when_erased_then_only_its_events_go() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let target = scope("family-a", "dino", "child_log", "child-1");
    let neighbours = [
        scope("family-a", "dino", "child_log", "child-2"),
        scope("family-b", "dino", "child_log", "child-1"),
        scope("family-a", "other", "child_log", "child-1"),
        scope("family-a", "dino", "profile", "child-1"),
    ];
    append(&store, target, "op-1", fact("fact one"));
    append(&store, target, "op-2", fact("fact two"));
    append(&store, target, "op-3", Rollup { total: 2 });
    for (index, neighbour) in neighbours.iter().enumerate() {
        append(
            &store,
            *neighbour,
            &format!("op-{}", index + 4),
            fact("neighbour"),
        );
    }

    let erased = erase(&store, target);

    assert_eq!(erased, Ok(3));
    assert_eq!(count(&store, target), 0);
    for neighbour in neighbours {
        assert_eq!(count(&store, neighbour), 1, "{neighbour:?}");
    }
    assert_eq!(stored_ids(&store), ["op-4", "op-5", "op-6", "op-7"]);
    assert_eq!(stored_keys(&store), 4);
}

// Go: TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting. The refusal is
// `gotoes::EraseScope::new`'s, so no erasure with an empty part reaches the store.
#[test]
fn given_a_scope_with_an_empty_part_when_erased_then_it_is_refused_naming_it_and_nothing_goes() {
    let cases = [
        (
            scope("", "dino", "child_log", "child-1"),
            EraseScopeError::Owner,
        ),
        (
            scope("family-a", "", "child_log", "child-1"),
            EraseScopeError::Namespace,
        ),
        (
            scope("family-a", "dino", "", "child-1"),
            EraseScopeError::AggregateType,
        ),
        (
            scope("family-a", "dino", "child_log", ""),
            EraseScopeError::AggregateId,
        ),
        (scope("", "", "", ""), EraseScopeError::Owner),
        (scope("family-a", "", "", ""), EraseScopeError::Namespace),
        (
            scope("family-a", "dino", "", ""),
            EraseScopeError::AggregateType,
        ),
    ];
    for (empty, refusal) in cases {
        let store = SqliteStore::open_in_memory().expect("a store opens");
        let target = scope("family-a", "dino", "child_log", "child-1");
        append(&store, target, "op-1", fact("fact"));

        assert_eq!(empty.scope(), Err(refusal), "{empty:?}");
        assert_eq!(count(&store, target), 1);
    }
}

// Go: TestEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused
#[test]
fn given_an_erased_event_when_its_id_is_appended_again_with_other_content_then_it_is_a_new_event() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let target = scope("family-a", "dino", "child_log", "child-1");
    let erased = append(&store, target, "op-1", fact("before erase"));
    erase(&store, target).expect("erased");

    let again = store.add_event_now(
        EventParams::new("child_log", "child-1", fact("after erase"))
            .with_owner("family-a")
            .with_namespace("dino")
            .with_id("op-1"),
    );

    let again = again.expect("appended");
    assert!(again > erased);
}

// Go: TestEraseAggregateEventsReturnsZeroWhenNothingMatches
#[test]
fn given_no_event_of_the_aggregate_when_erased_then_none_are_removed() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let sibling = scope("family-a", "dino", "child_log", "child-2");
    append(&store, sibling, "op-1", fact("sibling"));

    let erased = erase(&store, scope("family-a", "dino", "child_log", "child-1"));

    assert_eq!(erased, Ok(0));
    assert_eq!(count(&store, sibling), 1);
}

#[test]
fn given_an_event_between_erased_ones_then_reads_by_sequence_still_find_it() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let target = scope("family-a", "dino", "child_log", "child-1");
    let other = scope("family-a", "dino", "child_log", "child-2");
    append(&store, target, "op-1", fact("one"));
    let kept = append(&store, other, "op-2", fact("kept"));
    append(&store, target, "op-3", fact("three"));
    let last = append(&store, other, "op-4", fact("last"));

    erase(&store, target).expect("erased");

    assert_eq!(
        store.event_by_seq_now(kept).map(|event| event.metadata.id),
        Ok("op-2".to_owned())
    );
    assert_eq!(
        store.event_by_seq_now(last).map(|event| event.metadata.id),
        Ok("op-4".to_owned())
    );
}

#[test]
fn given_neighbours_whose_parts_extend_or_differ_in_case_from_the_targets_when_erased_then_each_is_kept()
 {
    // Each part is matched exactly: not as a prefix, and with its case.
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let target = scope("family-a", "dino", "child_log", "child-1");
    let neighbours = [
        scope("family-a", "dino", "child_log", "child-10"),
        scope("family-a", "dino", "child_log", "Child-1"),
        scope("family-a", "dino", "child_log_v2", "child-1"),
        scope("family-a", "dino", "Child_log", "child-1"),
        scope("family-a", "dino2", "child_log", "child-1"),
        scope("family-a", "Dino", "child_log", "child-1"),
        scope("family-a2", "dino", "child_log", "child-1"),
        scope("Family-a", "dino", "child_log", "child-1"),
    ];
    append(&store, target, "target", fact("target"));
    for (index, neighbour) in neighbours.iter().enumerate() {
        append(
            &store,
            *neighbour,
            &format!("neighbour-{index}"),
            fact("neighbour"),
        );
    }

    assert_eq!(erase(&store, target), Ok(1));
    for neighbour in neighbours {
        assert_eq!(count(&store, neighbour), 1, "{neighbour:?}");
    }
}
