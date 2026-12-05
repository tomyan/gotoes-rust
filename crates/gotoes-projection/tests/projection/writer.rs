//! The writer tests of Go's `rollup_test.go` (`projection/` at d9c89c7),
//! and that a write carries its configured version, which the first
//! adversary review of slice D1 asked for.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use gotoes::{EventMetadata, EventStore, Origin};
use gotoes_projection::{Writer, WriterConfig, rollup_id};

use crate::counter::{CounterReducer, ROLLUP_SCHEMA};
use crate::support::{
    BlockingReducer, CountingReducer, DEADLINE, append_counter_delta, collect_projection_events,
    counter_params, counter_scope, full_counter_fold, load_counter_updates, new_counter_loader,
    new_counter_writer, new_rollup_store, scope_filter, seq,
};

/// The rollup event of the first write of scope-a's counter-a, through 2:
/// the scope's identity, the writer's origin and the deterministic ID.
fn assert_rollup_identity(metadata: &EventMetadata) {
    assert_eq!(
        (
            metadata.owner.as_str(),
            metadata.namespace.as_str(),
            metadata.aggregate_type.as_str(),
            metadata.aggregate_id.as_str()
        ),
        ("scope-a", "projection-tests", "counter", "counter-a")
    );
    assert_eq!(metadata.origin, Origin::new("server:projection-runner"));
    assert_eq!(metadata.schema_type, ROLLUP_SCHEMA);
    let id = rollup_id(
        "counter_projection",
        NonZeroU32::MIN,
        "scope-a",
        Some(seq(2)),
    );
    assert_eq!(metadata.id, id);
}

// Go: TestRollupWriter_GivenSourceEventsAndATail_WhenFastLoaded_ThenMatchesAFullReplay
#[tokio::test]
async fn a_fast_load_from_a_rollup_and_a_tail_matches_a_full_replay() {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    append_counter_delta(&store, "scope-a", "counter-a", "source-2", -1).await;
    let writer = new_counter_writer(&store, "scope-a", "counter-a", CounterReducer);

    let result = writer.write().await.expect("written");
    let stored = store
        .event_by_seq(result.seq)
        .await
        .expect("the rollup event");
    assert_rollup_identity(&stored.metadata);
    append_counter_delta(&store, "scope-a", "counter-a", "tail-1", 5).await;
    append_counter_delta(&store, "scope-a", "counter-a", "tail-2", -2).await;

    let want = full_counter_fold(&store, "scope-a", "counter-a").await;
    let counting = CountingReducer::default();
    let mut loader = new_counter_loader(&store, &counting, "scope-a", "counter-a").await;
    let got = load_counter_updates(&mut loader, 3).await;

    assert_eq!(got, want);
    assert_eq!(counting.calls.load(Ordering::SeqCst), 2);
    assert_eq!(result.rollup.through_seq, Some(seq(2)));
    let stored_rollup: serde_json::Value = serde_json::from_str(stored.data.get()).expect("JSON");
    assert_eq!(
        stored_rollup,
        serde_json::json!({
            "projection": "counter_projection",
            "version": 1,
            "through_sequence": 2,
            "state": {"total": 1, "applied": 2, "sequences": [1, 2]},
        })
    );
    store.close();
}

// Go: TestRollupWriter_GivenTheSameCoveredSequence_WhenRunAgain_ThenKeepsOneRollupAtTheOriginalSequence
#[tokio::test]
async fn a_second_write_of_the_same_sequence_keeps_one_rollup() {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    let writer = new_counter_writer(&store, "scope-a", "counter-a", CounterReducer);

    let first = writer.write().await.expect("first write");
    let second = writer.write().await.expect("second write");

    assert_eq!(second.seq, first.seq);
    assert_eq!(second.rollup, first.rollup);
    let events =
        collect_projection_events(&store, vec![scope_filter("scope-a", "counter-a")]).await;
    let rollups = events
        .iter()
        .filter(|event| event.metadata.schema_type == ROLLUP_SCHEMA)
        .count();
    assert_eq!(rollups, 1);
    store.close();
}

// Snapshot appends take no lock (founder decision, 2026-10-11), so a scope
// append can take a sequence between the rollup's through-sequence and the
// rollup's own sequence. FastLoad must still match a full replay.
// Go: TestRollupWriter_GivenAScopeAppendBetweenTheSnapshotAndTheRollup_WhenFastLoaded_ThenMatchesAFullReplay
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_append_between_snapshot_and_rollup_still_matches_a_full_replay() {
    // Given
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

    // When: another writer appends to the scope while the fold runs
    let between = tokio::time::timeout(
        DEADLINE,
        store.add_event(counter_params("scope-a", "counter-a", "between", 7)),
    )
    .await;
    release.send(()).expect("released");
    let result = tokio::time::timeout(DEADLINE, writing)
        .await
        .expect("the write ended within the deadline")
        .expect("the write's task")
        .expect("written");

    // Then
    let between = between
        .expect("the scope append did not wait for the rollup writer")
        .expect("appended");
    assert_eq!(result.rollup.through_seq, Some(seq(2)));
    assert!(
        between < result.seq,
        "between {between}, rollup {}",
        result.seq
    );
    let want = full_counter_fold(&store, "scope-a", "counter-a").await;
    let mut loader = new_counter_loader(&store, CounterReducer, "scope-a", "counter-a").await;
    let got = load_counter_updates(&mut loader, 2).await;
    assert_eq!(got, want);
    store.close();
}

/// Asked for by the first adversary review of slice D1
/// (`reviews/D1/adversary.md`, round 1).
///
/// The rollup and its ID carry the configured version (Go: `Writer.Write`
/// and `RollupID`), so a new version is a new event, not a retry.
#[tokio::test]
async fn a_write_carries_the_configured_version() {
    let store = new_rollup_store();
    append_counter_delta(&store, "scope-a", "counter-a", "source-1", 2).await;
    let two = NonZeroU32::new(2).expect("a version");
    let config = WriterConfig::new(
        "counter_projection",
        two,
        counter_scope("scope-a", "counter-a"),
        Origin::new("server:projection-runner"),
    )
    .expect("a configuration");
    let first = new_counter_writer(&store, "scope-a", "counter-a", CounterReducer)
        .write()
        .await
        .expect("version 1 written");

    let written = Writer::new(store.clone(), CounterReducer, config)
        .write()
        .await
        .expect("version 2 written");

    assert_ne!(written.seq, first.seq);
    assert_eq!(written.rollup.version, two);
    let stored = store.event_by_seq(written.seq).await.expect("the rollup");
    assert_eq!(
        stored.metadata.id,
        rollup_id("counter_projection", two, "scope-a", Some(seq(1)))
    );
    let json: serde_json::Value = serde_json::from_str(stored.data.get()).expect("JSON");
    assert_eq!(json["version"], 2);
    store.close();
}
