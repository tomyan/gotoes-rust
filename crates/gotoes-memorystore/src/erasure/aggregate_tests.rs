//! Erasure of one aggregate. Go: `memorystore/erase_aggregate_test.go`.

use gotoes::{EventParams, Filter, Owners, Payload, QueryOptions, Seq, StoreError, StoreErrorKind};
use serde::Serialize;

use crate::fixture_tests::{stored_ids, stored_keys};
use crate::{AggregateScope, EraseScopeError, Error, MemoryStore};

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

fn scope<'a>(
    owner: &'a str,
    namespace: &'a str,
    aggregate_type: &'a str,
    aggregate_id: &'a str,
) -> AggregateScope<'a> {
    AggregateScope {
        owner,
        namespace,
        aggregate_type,
        aggregate_id,
    }
}

/// Go's `appendEraseEvent`.
fn append<P: Payload>(store: &MemoryStore, at: AggregateScope<'_>, id: &str, payload: P) -> Seq {
    store
        .add_event(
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
fn count(store: &MemoryStore, at: AggregateScope<'_>) -> usize {
    let filter = Filter::default()
        .with_owners(Owners::Only(vec![at.owner.to_owned()]))
        .with_namespace(at.namespace)
        .with_aggregate_type(at.aggregate_type)
        .with_aggregate_ids([at.aggregate_id]);
    store
        .query_events(&[filter], &QueryOptions::default())
        .expect("read")
        .len()
}

// Go: TestEraseAggregateEventsDeletesFactsAndRollupsForExactlyOneAggregate
#[test]
fn given_an_aggregate_and_neighbours_differing_by_one_part_when_erased_then_only_its_events_go() {
    let store = MemoryStore::new();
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

    let erased = store.erase_aggregate_events(target);

    assert_eq!(erased, Ok(3));
    assert_eq!(count(&store, target), 0);
    for neighbour in neighbours {
        assert_eq!(count(&store, neighbour), 1, "{neighbour:?}");
    }
    assert_eq!(stored_ids(&store), ["op-4", "op-5", "op-6", "op-7"]);
    assert_eq!(stored_keys(&store), 4);
}

// Go: TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting
#[test]
fn given_a_scope_with_an_empty_part_when_erased_then_it_is_refused_naming_it_and_nothing_goes() {
    let cases = [
        (
            scope("", "dino", "child_log", "child-1"),
            EraseScopeError::OwnerRequired,
        ),
        (
            scope("family-a", "", "child_log", "child-1"),
            EraseScopeError::NamespaceRequired,
        ),
        (
            scope("family-a", "dino", "", "child-1"),
            EraseScopeError::AggregateTypeRequired,
        ),
        (
            scope("family-a", "dino", "child_log", ""),
            EraseScopeError::AggregateIdRequired,
        ),
        (scope("", "", "", ""), EraseScopeError::OwnerRequired),
        (
            scope("family-a", "", "", ""),
            EraseScopeError::NamespaceRequired,
        ),
        (
            scope("family-a", "dino", "", ""),
            EraseScopeError::AggregateTypeRequired,
        ),
    ];
    for (empty, refusal) in cases {
        let store = MemoryStore::new();
        let target = scope("family-a", "dino", "child_log", "child-1");
        append(&store, target, "op-1", fact("fact"));

        let refused = store.erase_aggregate_events(empty).expect_err("refused");

        assert_eq!(refused, Error::EraseScope(refusal), "{empty:?}");
        assert_eq!(refused.kind(), StoreErrorKind::Other);
        assert_eq!(count(&store, target), 1);
    }
}

// Go: TestEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused
#[test]
fn given_an_erased_event_when_its_id_is_appended_again_with_other_content_then_it_is_a_new_event() {
    let store = MemoryStore::new();
    let target = scope("family-a", "dino", "child_log", "child-1");
    let erased = append(&store, target, "op-1", fact("before erase"));
    store.erase_aggregate_events(target).expect("erased");

    let again = store.add_event(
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
    let store = MemoryStore::new();
    let sibling = scope("family-a", "dino", "child_log", "child-2");
    append(&store, sibling, "op-1", fact("sibling"));

    let erased = store.erase_aggregate_events(scope("family-a", "dino", "child_log", "child-1"));

    assert_eq!(erased, Ok(0));
    assert_eq!(count(&store, sibling), 1);
}

#[test]
fn given_an_event_between_erased_ones_then_reads_by_sequence_still_find_it() {
    let store = MemoryStore::new();
    let target = scope("family-a", "dino", "child_log", "child-1");
    let other = scope("family-a", "dino", "child_log", "child-2");
    append(&store, target, "op-1", fact("one"));
    let kept = append(&store, other, "op-2", fact("kept"));
    append(&store, target, "op-3", fact("three"));
    let last = append(&store, other, "op-4", fact("last"));

    store.erase_aggregate_events(target).expect("erased");

    assert_eq!(
        store.event_by_seq(kept).map(|event| event.metadata.id),
        Ok("op-2".to_owned())
    );
    assert_eq!(
        store.event_by_seq(last).map(|event| event.metadata.id),
        Ok("op-4".to_owned())
    );
}

#[test]
fn given_neighbours_whose_parts_extend_or_differ_in_case_from_the_targets_when_erased_then_each_is_kept()
 {
    // Each part is matched exactly: not as a prefix, and with its case.
    let store = MemoryStore::new();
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

    assert_eq!(store.erase_aggregate_events(target), Ok(1));
    for neighbour in neighbours {
        assert_eq!(count(&store, neighbour), 1, "{neighbour:?}");
    }
}
