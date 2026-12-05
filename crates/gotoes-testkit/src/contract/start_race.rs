//! One iteration of the start-selector contract's race of appends with the
//! opening of a live stream from now. Go: the case "Given concurrent
//! appends around query setup ..." of `RunStartPositionContract`
//! (`internal/testutil/start_position_contract.go`).

use std::collections::BTreeMap;
use std::sync::Arc;

use gotoes::{EventParams, EventStore, Start};
use tokio::task::{JoinError, JoinHandle};

use super::start_position::live;
use super::support::{
    Events, START_DEADLINE, Tail, append, contract_event, next_event, open, same,
};
use crate::{NowStart, StoreFactory};

/// An event of `scope-a` in `domain` whose ID is its aggregate.
fn own(id: &str) -> EventParams<Tail> {
    contract_event(id, "scope-a", "domain", id, Tail::default())
}

/// Starts the append of `racing` on a task of its own and returns once the
/// task has begun: Go's `writerStarted`. The task gives the append's
/// refusal as text.
async fn racing_writer<S: EventStore + 'static>(
    store: &Arc<S>,
    racing: EventParams<Tail>,
) -> JoinHandle<Result<(), String>> {
    let writer = Arc::clone(store);
    let (started, writer_started) = tokio::sync::oneshot::channel();
    let writing = tokio::spawn(async move {
        let _ = started.send(());
        writer
            .add_event(racing)
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    });
    assert!(
        writer_started.await.is_ok(),
        "the racing writer did not start"
    );
    writing
}

/// Fails, saying why, unless the racing writer's append was accepted.
fn finished(writing: Result<Result<(), String>, JoinError>) {
    match writing {
        Ok(Ok(())) => {}
        Ok(Err(error)) => panic!("the racing append failed: {error}"),
        Err(error) => panic!("the racing writer failed: {error}"),
    }
}

/// One iteration of the race: an event before, one appended by a task
/// while the stream opens, and one after.
pub(crate) async fn race_once<F: StoreFactory>(store: &Arc<F::Store>, iteration: usize) {
    let ids = [
        format!("before-{iteration}"),
        format!("racing-{iteration}"),
        format!("after-{iteration}"),
    ];
    append(store.as_ref(), own(&ids[0])).await;
    let writing = racing_writer(store, own(&ids[1])).await;

    let mut events = open(store.as_ref(), Vec::new(), live(Start::Now)).await;
    finished(writing.await);
    append(store.as_ref(), own(&ids[2])).await;

    let seen = seen_until::<F>(&mut events, &ids[2]).await;
    check_seen::<F>(&seen, &ids);
}

/// Checks what a stream from now delivered in one iteration of the race:
/// the event before at most once (never on a store that starts after its
/// newest event), the racing one at most once, the one after once, and
/// nothing of an earlier iteration.
pub(super) fn check_seen<F: StoreFactory>(seen: &BTreeMap<String, usize>, ids: &[String; 3]) {
    let count = |id: &str| seen.get(id).copied().unwrap_or(0);
    if F::NOW_START == NowStart::AfterNewest {
        same(
            &count(&ids[0]),
            &0,
            "deliveries of the event before the open",
        );
    }
    assert!(
        count(&ids[0]) <= 1 && count(&ids[1]) <= 1 && count(&ids[2]) == 1,
        "{seen:?}"
    );
    assert!(
        seen.keys().all(|id| ids.contains(id)),
        "an earlier iteration's event: {seen:?}"
    );
}

/// How often each event was delivered, up to and with `last`.
pub(super) async fn seen_until<F: StoreFactory>(
    events: &mut Events<F::Store>,
    last: &str,
) -> BTreeMap<String, usize> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    while !seen.contains_key(last) {
        let id = next_event::<F::Store>(events, START_DEADLINE)
            .await
            .metadata
            .id;
        *seen.entry(id).or_default() += 1;
    }
    seen
}
