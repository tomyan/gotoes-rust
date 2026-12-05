//! Three small contracts about appends: expiry, the reserved keys and the
//! snapshot append. Go: `RunTimeErasureContract`
//! (`internal/testutil/time_erasure_contract.go`), `RunReservedKeyContract`
//! (`reserved_key_contract.go`) and `RunSnapshotAppendContract`
//! (`snapshot_append_contract.go`).

use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gotoes::{
    Clock, ConsistentSnapshotStore, ErasureConfig, EventBatch, EventParams, EventStore, Filter,
    QueryOptions, Seq, StoreError, StoreErrorKind,
};
use time::UtcOffset;

use super::support::{Tail, append, named, ordering, read_ids, same, same_ids, tail};
use crate::{ManualClock, StoreFactory};

/// How long the snapshot case waits for an append made while the builder
/// runs. Go's `snapshotWaitBound`: chosen, not measured; an append takes
/// milliseconds, and one that waits for the builder never returns before
/// it.
const SNAPSHOT_WAIT_BOUND: Duration = Duration::from_secs(2);

/// Runs Go's time erasure contract on a store from `factory`: expiry is
/// an instant, whatever offset it is written at. Go:
/// `testutil.RunTimeErasureContract`.
///
/// # Panics
///
/// When the store breaks the case; the case's name is written to standard
/// error.
pub async fn assert_time_erasure<F: StoreFactory>(factory: &F) {
    let name = "Given an expired event expressed in a non-UTC location when read then it is hidden by sequence and query";
    named(name, async {
        let clock = ManualClock::default();
        let store = factory.store(clock.clone()).await;
        let in_tokyo = UtcOffset::from_hms(9, 0, 0).expect("an offset");
        let expires_at = (clock.now() - Duration::from_mins(1)).to_offset(in_tokyo);
        let seq = append(
            &store,
            tail("expired-non-UTC").with_erasure(ErasureConfig::at(expires_at)),
        )
        .await;

        let read = store.event_by_seq(seq).await;

        match read {
            Err(error) => {
                same(
                    &error.kind(),
                    &StoreErrorKind::EventNotFound,
                    "the read's refusal",
                );
                assert!(names_seq(&error.to_string(), seq), "{error} names no {seq}");
            }
            Ok(event) => panic!("the expired event was read: {:?}", event.metadata),
        }
        let all = read_ids(&store, Vec::new(), QueryOptions::default()).await;
        same_ids(&all, &[], "the events a query reads");
    })
    .await;
}

/// Whether `text` holds `seq` as a whole number, not as a part of
/// another: Go compares the sequence the error carries.
fn names_seq(text: &str, seq: Seq) -> bool {
    let wanted = seq.to_string();
    text.split(|character: char| !character.is_ascii_digit())
        .any(|number| number == wanted)
}

/// The three public append paths of Go's `reservedKeyAppends`.
#[derive(Debug, Clone, Copy)]
enum AppendPath {
    Event,
    Batch,
    Snapshot,
}

impl AppendPath {
    /// The name Go's case gives the path.
    const fn go_name(self) -> &'static str {
        match self {
            Self::Event => "AddEvent",
            Self::Batch => "AddEventBatch",
            Self::Snapshot => "AppendEventFromSnapshot",
        }
    }
}

/// Runs Go's reserved-key contract on stores from `factory`: every public
/// append path refuses an event under namespace `system` and aggregate
/// type `system` or `watermark`, naming the key and writing nothing. Go:
/// `testutil.RunReservedKeyContract`.
///
/// # Panics
///
/// When a store breaks a case; the case's name is written to standard
/// error.
pub async fn assert_reserved_keys<F>(factory: &F)
where
    F: StoreFactory,
    F::Store: ConsistentSnapshotStore,
{
    for path in [AppendPath::Event, AppendPath::Batch, AppendPath::Snapshot] {
        for aggregate_type in ["watermark", "system"] {
            reserved(factory, path, aggregate_type).await;
        }
    }
}

async fn reserved<F>(factory: &F, path: AppendPath, aggregate_type: &str)
where
    F: StoreFactory,
    F::Store: ConsistentSnapshotStore,
{
    named(format!(
        "Given an application event under namespace system and aggregate type {aggregate_type}, when appended with {}, then it is refused naming the key and nothing is written",
        path.go_name(),
    ), async {
    let store = factory.store(ManualClock::default()).await;
    let reserved = move || {
        let mut params = ordering("reserved", "contiguous")
            .with_owner("system")
            .with_namespace("system");
        aggregate_type.clone_into(&mut params.aggregate_type);
        params
    };

    let refusal = append_with(&store, path, reserved).await;

    let what = format!("{path:?} of {aggregate_type}");
    same(&refusal.0, &StoreErrorKind::ReservedKey, &what);
    let key = format!(r#"namespace "system", aggregate type "{aggregate_type}""#);
    assert!(
        refusal.1.contains("reserved") && refusal.1.contains(&key),
        "{what}: {}",
        refusal.1
    );
    let all = read_ids(&store, Vec::new(), QueryOptions::default()).await;
    same_ids(&all, &[], "the events the refused append wrote");
    })
    .await;
}

/// Appends what `params` makes by `path`, which must be refused; returns
/// the refusal's kind and text.
async fn append_with<S, P>(store: &S, path: AppendPath, params: P) -> (StoreErrorKind, String)
where
    S: ConsistentSnapshotStore,
    P: Fn() -> EventParams<Tail> + Send + Copy,
{
    let refusal = match path {
        AppendPath::Event => store
            .add_event(params())
            .await
            .map(|_| ())
            .map_err(|e| (e.kind(), e.to_string())),
        AppendPath::Batch => {
            let batch: EventBatch = [ordering("ordinary", "a"), params()].into_iter().collect();
            store
                .add_event_batch(batch)
                .await
                .map(|_| ())
                .map_err(|e| (e.kind(), e.to_string()))
        }
        AppendPath::Snapshot => store
            .append_event_from_snapshot(Vec::new(), move |_| async move {
                Ok::<_, Infallible>(params())
            })
            .await
            .map(|_| ())
            .map_err(|e| (e.kind(), e.to_string())),
    };
    refusal
        .err()
        .unwrap_or_else(|| panic!("{path:?}: the reserved key was appended"))
}

/// Appends the event `during` on a task of its own; the task gives `Ok`
/// when the append was accepted and the refusal's text when it was not.
fn append_on_its_own_task<S: EventStore + 'static>(
    store: Arc<S>,
) -> tokio::task::JoinHandle<Result<(), String>> {
    tokio::spawn(async move {
        let appended = store.add_event(ordering("during", "a")).await;
        appended.map(|_| ()).map_err(|error| error.to_string())
    })
}

/// What became of the append made while the builder ran, within the
/// bound: `Ok`, or why not, as Go's `callWithin` reports it.
async fn within_the_bound(
    during: tokio::task::JoinHandle<Result<(), String>>,
) -> Result<(), String> {
    match tokio::time::timeout(SNAPSHOT_WAIT_BOUND, during).await {
        Ok(Ok(appended)) => appended,
        Ok(Err(failed)) => Err(format!("the appending task failed: {failed}")),
        Err(_) => Err(format!("did not return within {SNAPSHOT_WAIT_BOUND:?}")),
    }
}

/// Runs Go's snapshot-append contract on a store from `factory`: the
/// snapshot append takes no lock that ordinary appends wait for. Go:
/// `testutil.RunSnapshotAppendContract`.
///
/// # Panics
///
/// When the store breaks the case; the case's name is written to standard
/// error.
pub async fn assert_snapshot_append<F>(factory: &F)
where
    F: StoreFactory,
    F::Store: ConsistentSnapshotStore,
{
    let name = "Given a snapshot append whose builder is running, when another writer appends to the snapshot's scope, then that append completes before the builder returns";
    named(name, async {
        let store = Arc::new(factory.store(ManualClock::default()).await);
        append(store.as_ref(), ordering("before", "a")).await;
        let appended: Mutex<Option<Result<(), String>>> = Mutex::new(None);
        let scope = vec![Filter::default().with_aggregate_ids(["a"])];

        let built = store
            .append_event_from_snapshot(scope, |_| {
                let (writer, appended) = (Arc::clone(&store), &appended);
                async move {
                    // On a task of its own, as Go's callWithin runs it on a goroutine, so
                    // that the bound holds even when the append blocks its thread.
                    let finished = within_the_bound(append_on_its_own_task(writer)).await;
                    *appended
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(finished);
                    Ok::<_, Infallible>(ordering("built", "rollup"))
                }
            })
            .await;

        assert!(
            built.is_ok(),
            "the snapshot append failed: {:?}",
            built.err().map(|e| e.to_string())
        );
        let appended = appended
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match appended {
            Some(Ok(())) => {}
            Some(Err(why)) => panic!("an ordinary append made while the builder ran: {why}"),
            None => panic!("the builder was not called"),
        }
    })
    .await;
}
