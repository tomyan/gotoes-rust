//! The snapshot append. Go: `snapshot_append.go` and its tests at d9c89c7.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gotoes::{ConsistentSnapshotStore, Filter, QueryOptions, SnapshotError, StoreError};

use super::{ReadTable, drain, in_time, quote};
use crate::Error;

/// The next identity value, read without taking it. Go's contract:
/// `NextIdentityValue`.
async fn next_identity_value(table: &ReadTable) -> i64 {
    let name: String = table
        .client
        .query_one(
            "SELECT pg_get_serial_sequence($1, 'seq')",
            &[&table.table.as_str()],
        )
        .await
        .expect("the sequence's name")
        .get(0);
    let sql =
        format!("SELECT CASE WHEN is_called THEN last_value + 1 ELSE last_value END FROM {name}");
    table
        .client
        .query_one(&sql, &[])
        .await
        .expect("the sequence")
        .get(0)
}

/// On the first build, a gap filler takes the sequence the built event is
/// about to be given; `taken` records it.
async fn take_the_next_sequence_once(build: usize, table: &ReadTable, taken: &Mutex<i64>) {
    if build == 1 {
        let next = next_identity_value(table).await;
        table.insert_gap_marker(next).await;
        *taken.lock().expect("lock") = next;
    }
}

// Go: TestSnapshotAppend_GivenAGapFillerTookTheBuiltEventsSequence_WhenAppended_ThenItRebuildsAndSucceeds
#[tokio::test]
async fn given_a_gap_filler_took_the_built_events_sequence_then_it_rebuilds_and_succeeds() {
    let table = ReadTable::new().await;
    table.append("first").await;
    let builds = AtomicUsize::new(0);
    let taken = Mutex::new(0);
    let (on, counted, lost) = (&table, &builds, &taken);
    let stored = in_time(
        table
            .store
            .append_event_from_snapshot(Vec::new(), move |_| {
                let build = counted.fetch_add(1, Ordering::SeqCst) + 1;
                let (table, taken) = (on, lost);
                async move {
                    take_the_next_sequence_once(build, table, taken).await;
                    Ok::<_, std::convert::Infallible>(quote("built", "delivery-2"))
                }
            }),
    )
    .await
    .expect("appended");
    assert_eq!(
        builds.load(Ordering::SeqCst),
        2,
        "the snapshot was not rebuilt"
    );
    assert!(stored.get() > *taken.lock().expect("lock"));
}

// Go: appendEventFromSnapshot's error after maxSequenceAttempts; no Go test.
#[tokio::test]
async fn given_a_gap_filler_takes_the_sequence_on_every_attempt_then_the_append_fails_naming_each()
{
    let table = ReadTable::new().await;
    let builds = AtomicUsize::new(0);
    let (on, counted) = (&table, &builds);
    let failed = in_time(
        table
            .store
            .append_event_from_snapshot(Vec::new(), move |_| {
                counted.fetch_add(1, Ordering::SeqCst);
                let table = on;
                async move {
                    table
                        .insert_gap_marker(next_identity_value(table).await)
                        .await;
                    Ok::<_, std::convert::Infallible>(quote("built", "delivery-2"))
                }
            }),
    )
    .await
    .expect_err("every sequence taken");
    assert_eq!(builds.load(Ordering::SeqCst), 5);
    let SnapshotError::Store(Error::Append(error)) = failed else {
        panic!("{failed:?}");
    };
    let text = error.to_string();
    assert!(text.starts_with("snapshot append failed: a gap marker took its sequence on all 5 attempts (sequence 1; sequence 2;"), "{text}");
    assert_eq!(table.count("schema_type = 'quote_received_v1'").await, 0);
}

// Go: buildFromSnapshot's builder error, returned as it is; no Go test.
#[tokio::test]
async fn given_a_builder_that_fails_then_its_error_is_returned_and_nothing_is_stored() {
    let table = ReadTable::new().await;
    let failed = in_time(
        table
            .store
            .append_event_from_snapshot(Vec::new(), |_| async {
                Err::<gotoes::EventParams<super::Quote>, _>("no rate card")
            }),
    )
    .await
    .expect_err("the builder failed");
    assert!(matches!(failed, SnapshotError::Build("no rate card")));
    assert_eq!(table.count("TRUE").await, 0);
}

// Go: readSnapshot's error, "read snapshot events: %w"; no Go test.
#[tokio::test]
async fn given_the_snapshot_cannot_be_read_then_the_error_names_the_read() {
    let table = ReadTable::new().await;
    table.execute("DROP TABLE {table}").await;
    let failed = in_time(
        table
            .store
            .append_event_from_snapshot(Vec::new(), |_| async {
                Ok::<_, std::convert::Infallible>(quote("built", "d"))
            }),
    )
    .await
    .expect_err("no table");
    let SnapshotError::Store(error @ Error::Read(_)) = failed else {
        panic!("{failed:?}");
    };
    assert!(
        error.to_string().starts_with("read snapshot events: "),
        "{error}"
    );
    assert!(error.to_string().contains("does not exist"), "{error}");
    assert_eq!(error.kind(), gotoes::StoreErrorKind::Other);
}

// Go: TestPostgresSnapshotAppend_GivenAScopeAppendBetweenTheSnapshotAndTheRollup_WhenFastLoaded_ThenMatchesAFullReplay,
// without Go's projection package, which is not ported: an append made
// while the builder runs does not wait for it, and takes a sequence below
// the built event's, which the built event's through-sequence must state.
#[tokio::test]
async fn given_an_append_while_the_builder_runs_then_it_does_not_wait_and_falls_below_the_built_event()
 {
    let table = ReadTable::new().await;
    table.append("source-1").await;
    table.append("source-2").await;
    let scope = vec![Filter::default().with_aggregate_ids(vec!["delivery-1".to_owned()])];
    let between = Arc::new(Mutex::new(None));
    let through = Arc::new(Mutex::new(Vec::new()));
    let built = in_time(
        table
            .store
            .append_event_from_snapshot(scope.clone(), |events| {
                let (store, between, through) = (
                    table.store.handle(),
                    Arc::clone(&between),
                    Arc::clone(&through),
                );
                async move {
                    let read = drain(events)
                        .await
                        .into_iter()
                        .map(|event| event.metadata.seq.get());
                    through.lock().expect("lock").extend(read);
                    let appended = tokio::time::timeout(
                        Duration::from_secs(2),
                        store.add_event(quote("between", "delivery-1")),
                    )
                    .await;
                    *between.lock().expect("lock") =
                        Some(appended.expect("did not wait").expect("appended"));
                    Ok::<_, std::convert::Infallible>(quote("rollup", "delivery-rollups"))
                }
            }),
    )
    .await
    .expect("appended");
    let between = between.lock().expect("lock").expect("the append ran");
    assert_eq!(*through.lock().expect("lock"), [1, 2]);
    assert!(between < built);
    let ids = table.ids(scope, QueryOptions::default()).await;
    assert_eq!(ids, ["source-1", "source-2", "between"]);
}

// Go: readSnapshot's QueryEvents with the append's filters: the builder
// is given only the events they match.
#[tokio::test]
async fn given_filters_then_the_snapshot_holds_only_the_events_they_match() {
    let table = ReadTable::new().await;
    table
        .store
        .add_event(quote("out-of-scope", "delivery-9"))
        .await
        .expect("append");
    table.append("in-scope").await;
    let scope = vec![Filter::default().with_aggregate_ids(["delivery-1"])];
    let snapshot = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&snapshot);
    in_time(
        table
            .store
            .append_event_from_snapshot(scope, move |events| {
                let seen = Arc::clone(&seen);
                async move {
                    let ids = drain(events)
                        .await
                        .into_iter()
                        .map(|event| event.metadata.id);
                    seen.lock().expect("lock").extend(ids);
                    Ok::<_, std::convert::Infallible>(quote("rollup", "delivery-rollups"))
                }
            }),
    )
    .await
    .expect("appended");
    assert_eq!(*snapshot.lock().expect("lock"), ["in-scope"]);
}
