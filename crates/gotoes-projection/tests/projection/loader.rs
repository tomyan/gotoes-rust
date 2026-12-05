//! The fast-load tests of Go's `rollup_test.go` (`projection/` at
//! d9c89c7), and that the loader's stream is live, which the first
//! adversary review of slice D1 asked for.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use gotoes::EventStore;

use crate::counter::{CounterReducer, ROLLUP_SCHEMA};
use crate::support::{
    BlockingReducer, CountingReducer, DEADLINE, append_counter_delta, collect_projection_events,
    counter_params, full_counter_fold, load_counter_updates, new_counter_loader,
    new_counter_writer, new_rollup_store, next_step, scope_filter, seq,
};

// Go: TestFastLoad_GivenNoRollup_WhenLoaded_ThenMatchesAFullFoldFromTheBeginning
#[tokio::test]
async fn with_no_rollup_a_fast_load_matches_a_full_fold() {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 4).await;
    append_counter_delta(&store, "scope-a", "counter-a", "source-2", -1).await;
    let want = full_counter_fold(&store, "scope-a", "counter-a").await;

    let mut loader = new_counter_loader(&store, CounterReducer, "scope-a", "counter-a").await;
    let got = load_counter_updates(&mut loader, 2).await;

    assert_eq!(got, want);
    store.close();
}

// Go: TestFastLoad_GivenOlderAndNewerRollups_WhenLoaded_ThenStartsAtTheNewerRollupAndRetainsBoth
#[tokio::test]
async fn a_fast_load_starts_at_the_newer_rollup_and_both_are_kept() {
    let store = new_rollup_store();
    let writer = new_counter_writer(&store, "scope-a", "counter-a", CounterReducer);
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 1).await;
    let older = writer.write().await.expect("older write");
    append_counter_delta(&store, "scope-a", "counter-a", "source-2", 2).await;
    let newer = writer.write().await.expect("newer write");
    append_counter_delta(&store, "scope-a", "counter-a", "tail", 4).await;
    let counting = CountingReducer::default();

    let mut loader = new_counter_loader(&store, &counting, "scope-a", "counter-a").await;
    let (state, position) = load_counter_updates(&mut loader, 2).await;

    assert_eq!((state.total, position), (7, Some(seq(5))));
    assert_eq!(counting.calls.load(Ordering::SeqCst), 1);
    assert!(newer.rollup.through_seq > older.rollup.through_seq);
    let events =
        collect_projection_events(&store, vec![scope_filter("scope-a", "counter-a")]).await;
    let rollups = events
        .iter()
        .filter(|event| event.metadata.schema_type == ROLLUP_SCHEMA)
        .count();
    assert_eq!(rollups, 2);
    store.close();
}

// Go: TestFastLoad_GivenRollupsInMultipleScopes_WhenEachScopeLoads_ThenUsesOnlyItsOwnBoundary
#[tokio::test]
async fn each_scope_loads_from_its_own_boundary() {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "a-source", 2).await;
    append_counter_delta(&store, "scope-b", "counter-b", "b-source", 10).await;
    let writer = new_counter_writer(&store, "scope-a", "counter-a", CounterReducer);
    writer.write().await.expect("written");
    append_counter_delta(&store, "scope-a", "counter-a", "a-tail", 3).await;
    append_counter_delta(&store, "scope-b", "counter-b", "b-tail", -4).await;

    let cases = [
        ("scope with rollup", "scope-a", "counter-a", 5, 2),
        ("scope without rollup", "scope-b", "counter-b", 6, 2),
    ];
    for (name, owner, aggregate_id, total, applied) in cases {
        let mut loader = new_counter_loader(&store, CounterReducer, owner, aggregate_id).await;
        let (state, _) = load_counter_updates(&mut loader, 2).await;
        assert_eq!((state.total, state.applied), (total, applied), "{name}");
    }
    store.close();
}

// Go: TestFastLoad_GivenAnAppendBetweenTheSnapshotAndTheRollup_WhenLoaded_ThenPositionsNeverGoBackwards
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn positions_never_go_backwards_after_an_append_between_snapshot_and_rollup() {
    // Given: a rollup through 2 at sequence 4, and a scope event at 3
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    append_counter_delta(&store, "scope-a", "counter-a", "source-2", 3).await;
    let (reducer, started, release) = BlockingReducer::new();
    let writer = Arc::new(new_counter_writer(&store, "scope-a", "counter-a", reducer));
    let writing = tokio::spawn({
        let writer = Arc::clone(&writer);
        async move { writer.write().await }
    });
    tokio::time::timeout(DEADLINE, started)
        .await
        .expect("the fold started within the deadline")
        .expect("the fold started");
    tokio::time::timeout(
        DEADLINE,
        store.add_event(counter_params("scope-a", "counter-a", "between", 7)),
    )
    .await
    .expect("the append did not wait for the rollup writer")
    .expect("appended");
    release.send(()).expect("released");
    tokio::time::timeout(DEADLINE, writing)
        .await
        .expect("the write ended within the deadline")
        .expect("the write's task")
        .expect("written");
    let mut loader = new_counter_loader(&store, CounterReducer, "scope-a", "counter-a").await;

    // When
    let first = next_step(&mut loader).await;
    let second = next_step(&mut loader).await;

    // Then
    assert_eq!(first.position.seq, Some(seq(2)));
    assert_eq!(second.position.seq, Some(seq(3)));
    assert!(second.position.seq > first.position.seq);
    store.close();
}

/// Asked for by the first adversary review of slice D1
/// (`reviews/D1/adversary.md`, round 1).
///
/// Go's `FastLoad` opens a live stream (`Stream: true`): an event appended
/// after the stored ones have been read is delivered.
#[tokio::test]
async fn the_loader_delivers_an_event_appended_after_it_opened() {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    let mut loader = new_counter_loader(&store, CounterReducer, "scope-a", "counter-a").await;
    next_step(&mut loader).await;

    store
        .add_event(counter_params("scope-a", "counter-a", "later", 5))
        .await
        .expect("appended");
    let state = next_step(&mut loader).await;

    assert!(state.online);
    assert_eq!((loader.state().total, loader.position()), (7, Some(seq(2))));
    store.close();
}
