//! `erase_aggregate_events`: what it deletes, its count, the idempotency
//! keys it removes, the store's buffer, a dropped call, and a bounded
//! pool. Go: `erase_aggregate_test.go` and `snapshot_pool_test.go`.

use std::sync::Arc;
use std::time::Duration;

use gotoes::{EraseScope, EventParams, Payload, Start};
use serde::Serialize;

use super::super::{DELIVERY, LiveTable, next, quote};
use super::{aggregate_filter, count_matching, is_stored, scope_of};
use crate::database_tests::{cluster_config, core_store, pool};

/// A rollup of a delivery's quotes: an event of a second schema type.
#[derive(Serialize)]
struct Rollup {
    quotes: u32,
}

impl Payload for Rollup {
    const SCHEMA_TYPE: &'static str = "quote_rollup_v1";
}

/// A quote of the given owner, namespace, aggregate type and id.
fn scoped(
    owner: &str,
    namespace: &str,
    aggregate_type: &str,
    aggregate_id: &str,
    id: &str,
) -> EventParams<super::Quote> {
    let carrier = "parcel_co".to_owned();
    EventParams::new(aggregate_type, aggregate_id, super::Quote { carrier })
        .with_owner(owner)
        .with_namespace(namespace)
        .with_id(id)
}

// Go: TestPostgresEraseAggregateEventsDeletesAllSchemasForExactlyOneAggregate
#[tokio::test]
async fn given_one_aggregate_of_two_schema_types_and_its_neighbours_when_erased_then_only_its_events_go()
 {
    let table = LiveTable::new().await;
    let store = &table.store;
    let target = ["family-a", "dino", "child_log", "child-1"];
    for id in ["op-1", "op-2"] {
        let [owner, namespace, aggregate_type, aggregate_id] = target;
        let params = scoped(owner, namespace, aggregate_type, aggregate_id, id);
        store.add_event(params).await.expect("append");
    }
    let rollup = EventParams::new("child_log", "child-1", Rollup { quotes: 2 })
        .with_owner("family-a")
        .with_namespace("dino")
        .with_id("op-3");
    store.add_event(rollup).await.expect("append the rollup");
    let neighbours = [
        ["family-a", "dino", "child_log", "child-2"],
        ["family-b", "dino", "child_log", "child-1"],
        ["family-a", "other", "child_log", "child-1"],
        ["family-a", "dino", "profile", "child-1"],
    ];
    for (n, [owner, namespace, aggregate_type, aggregate_id]) in neighbours.into_iter().enumerate()
    {
        let id = format!("op-{}", n + 4);
        let params = scoped(owner, namespace, aggregate_type, aggregate_id, &id);
        store.add_event(params).await.expect("append a neighbour");
    }

    let scope = EraseScope::new("family-a", "dino", "child_log", "child-1").expect("a scope");
    let erased = store.erase_aggregate_events(&scope).await;

    assert_eq!(erased.expect("the erasure"), 3);
    let [owner, namespace, aggregate_type, aggregate_id] = target;
    let filter = aggregate_filter(owner, namespace, aggregate_type, aggregate_id);
    assert_eq!(count_matching(store, vec![filter]).await, 0);
    for [owner, namespace, aggregate_type, aggregate_id] in neighbours {
        let filter = aggregate_filter(owner, namespace, aggregate_type, aggregate_id);
        assert_eq!(
            count_matching(store, vec![filter]).await,
            1,
            "{owner} {namespace} {aggregate_type} {aggregate_id}"
        );
    }
}

// Go: TestPostgresEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused
#[tokio::test]
async fn given_an_erased_event_when_its_id_is_appended_again_with_other_content_then_it_is_stored()
{
    let table = LiveTable::new().await;
    let erased = table
        .store
        .add_event(super::quote_of("child-1", "op-1"))
        .await
        .expect("append");
    table
        .store
        .erase_aggregate_events(&scope_of("child-1"))
        .await
        .expect("the erasure");

    let changed = EventParams::new("delivery", "child-1", Rollup { quotes: 1 })
        .with_namespace("quotes")
        .with_id("op-1");
    let again = table.store.add_event(changed).await;

    assert!(again.expect("no idempotency ghost") > erased);
}

// Go: TestPostgresEraseAggregateEventsReturnsZeroWhenNothingMatches
#[tokio::test]
async fn given_no_event_of_the_aggregate_when_erased_then_none_is_deleted_and_the_count_is_zero() {
    let table = LiveTable::new().await;
    table
        .store
        .add_event(super::quote_of("child-2", "op-1"))
        .await
        .expect("append");

    let erased = table
        .store
        .erase_aggregate_events(&scope_of("child-1"))
        .await;

    assert_eq!(erased.expect("the erasure"), 0);
    assert!(is_stored(&table, "op-1").await);
}

// Go: TestPostgresEraseAggregateEvents_GivenALiveStreamBehindTheErasure_ThenTheErasedEventsAreNotDeliveredFromTheBuffer
#[tokio::test]
async fn given_a_live_stream_behind_the_erasure_then_the_erased_events_are_not_delivered_from_the_buffer()
 {
    let table = LiveTable::started().await;
    let mut stream = table.stream(Vec::new(), Start::Now).await;
    let store = &table.store;
    store
        .add_event(super::quote_of("erased", "op-1"))
        .await
        .expect("append");
    let kept = store
        .add_event(super::quote_of("kept", "op-2"))
        .await
        .expect("append");
    let last = store
        .add_event(super::quote_of("erased", "op-3"))
        .await
        .expect("append");
    let buffered = super::super::polled(|| {
        store
            .buffer_stats()
            .filter(|stats| stats.held.as_ref().map(|held| *held.end()) == Some(last))
    });
    assert_eq!(buffered.await.expect("buffered").entries, 3);

    let erased = store.erase_aggregate_events(&scope_of("erased")).await;

    assert_eq!(erased.expect("the erasure"), 2);
    assert_eq!(store.buffer_stats().expect("started").entries, 1);
    let after = store
        .add_event(super::quote_of("kept", "op-4"))
        .await
        .expect("append");
    for want in [kept, after] {
        let event = next(&mut stream).await.expect("an event").event;
        assert_eq!(event.metadata.seq, want, "delivered {}", event.metadata.id);
    }
}

// No Go test: Go's call cannot be dropped. Dropping the call while its
// `DELETE` waits on a lock sends a cancel request, as dropping an append
// does (founder decision 7), so the statement stops on the server, the
// transaction rolls back, and nothing is deleted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_an_erasure_waiting_on_a_lock_when_its_future_is_dropped_then_the_statement_is_cancelled_and_nothing_is_deleted()
 {
    let table = LiveTable::new().await;
    table.append("held").await;
    let holder = super::super::lock_table(&table).await;
    let scope = EraseScope::new("default", "quotes", "delivery", "delivery-1").expect("a scope");
    let mut erasing = Box::pin(table.store.erase_aggregate_events(&scope));

    let waited = tokio::select! {
        _ = &mut erasing => false,
        () = deletes_waiting(&table, |waiting| waiting > 0) => true,
    };
    assert!(waited, "the erasure waits on the lock");
    drop(erasing);

    let cancelled = tokio::time::timeout(DELIVERY, deletes_waiting(&table, |waiting| waiting == 0));
    assert!(
        cancelled.await.is_ok(),
        "the cancel request stopped the DELETE"
    );
    holder
        .batch_execute("ROLLBACK")
        .await
        .expect("release the lock");
    tokio::time::sleep(super::super::WINDOW).await;
    assert!(is_stored(&table, "held").await, "nothing was deleted");
}

/// Returns once the count of `DELETE`s on `table` waiting on a lock is
/// one that `wanted` accepts.
pub(super) async fn deletes_waiting(table: &LiveTable, wanted: impl Fn(i64) -> bool) {
    let sql = "SELECT count(*) FROM pg_stat_activity WHERE backend_type = 'client backend' AND wait_event_type = 'Lock' AND position($1 in query) > 0";
    let needle = format!("DELETE FROM {}", table.table);
    loop {
        let waiting: i64 = table
            .client
            .query_one(sql, &[&needle])
            .await
            .expect("count the waiting statements")
            .get(0);
        if wanted(waiting) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

// Go: TestSnapshotAppend_GivenABoundedPool_WhenSnapshotAppendsAndErasuresRunTogether_ThenEveryOneCompletes
// (snapshot_pool_test.go). A snapshot append holds no connection while it
// reads its snapshot and builds, so snapshot appends and an erasure each
// complete on a bounded pool. Go's unbounded pool is a pool of 16 here:
// a pool always has a bound.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_bounded_pool_when_snapshot_appends_and_an_erasure_run_together_then_every_one_completes()
 {
    for (size, snapshots, erase) in [
        (2, 2, false),
        (1, 2, true),
        (10, 10, false),
        (16, 10, false),
    ] {
        let table = LiveTable::new().await;
        let store = Arc::new(core_store(
            pool(cluster_config(), size),
            cluster_config(),
            table.table.clone(),
        ));
        store.add_event(quote("seed")).await.expect("seed");
        let mut calls = tokio::task::JoinSet::new();
        for n in 0..snapshots {
            calls.spawn(snapshot_append(Arc::clone(&store), n));
        }
        if erase {
            calls.spawn(erase_later(Arc::clone(&store)));
        }
        let all = tokio::time::timeout(Duration::from_secs(5), calls.join_all()).await;
        for call in all.expect("every call completes in time") {
            assert_eq!(call, Ok(()), "pool of {size}");
        }
    }
}

/// An erasure of an aggregate with no events, 20 ms from now.
async fn erase_later(store: Arc<crate::Store>) -> Result<(), String> {
    tokio::time::sleep(Duration::from_millis(20)).await;
    let scope = EraseScope::new("default", "n", "a", "zzz").expect("a scope");
    let erased = store.erase_aggregate_events(&scope).await;
    erased.map(|_| ()).map_err(|error| error.to_string())
}

/// A snapshot append whose builder reads the snapshot to its end and then
/// takes 50 ms. Go: `slowBuild`.
async fn snapshot_append(store: Arc<crate::Store>, n: usize) -> Result<(), String> {
    use gotoes::ConsistentSnapshotStore as _;
    let appended = store
        .append_event_from_snapshot(Vec::new(), |mut events| async move {
            while let Some(item) = crate::database_tests::poll_next(&mut events).await {
                item.map_err(|error| error.to_string())?;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
            Ok::<_, String>(quote(&format!("r{n}")))
        })
        .await;
    appended.map(|_| ()).map_err(|error| format!("{error:?}"))
}
