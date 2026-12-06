//! The store lifecycle contract's cases of a close and of the start and
//! close transitions. Go: `runStoreCloseEndsLiveStreamsCases` and
//! `runStartAndCloseTransitionCases` (`internal/testutil/store_lifecycle_cases.go`).

use futures_core::Stream;
use gotoes::{Start, StoreErrorKind};

use super::lifecycle::{live_refused, refusal, started};
use super::start_position::live;
use super::support::{CLOSE_WAKE_BOUND, DEADLINE, append, named, open, ordering, same};
use crate::{LifecycleFactory, ManualClock};

pub(crate) async fn close_cases<F: LifecycleFactory>(factory: &F) {
    blocked_read_woken(factory).await;
    idle_stream_ended(factory).await;
    every_stream_ended(factory).await;
}

pub(crate) async fn transition_cases<F: LifecycleFactory>(factory: &F) {
    started_twice(factory).await;
    started_after_close(factory).await;
    closed_twice(factory).await;
    closed_unstarted(factory).await;
}

pub(super) async fn blocked_read_woken<F: LifecycleFactory>(factory: &F) {
    let name = "Given a live stream blocked in Next, when the store is closed, then Next returns ErrStreamClosed within the wake bound and so does the next read";
    named(name, async {
        let store = factory.unstarted(ManualClock::default()).await;
        started(factory, &store).await;
        let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
        let reading = tokio::spawn(async move {
            let item = std::future::poll_fn(|context| events.as_mut().poll_next(context)).await;
            (
                item.map(|item| {
                    item.map(|_| ())
                        .map_err(|error| gotoes::StoreError::kind(&error))
                }),
                events,
            )
        });
        tokio::task::yield_now().await;

        factory.close(&store).await;

        let (first, mut events) = tokio::time::timeout(CLOSE_WAKE_BOUND, reading)
            .await
            .unwrap_or_else(|_| {
                panic!("the blocked read was not woken within {CLOSE_WAKE_BOUND:?}")
            })
            .unwrap_or_else(|error| panic!("the reading task failed: {error}"));
        same(
            &first,
            &Some(Err(StoreErrorKind::StreamClosed)),
            "the blocked read",
        );
        same(
            &refusal::<F::Store>(&mut events, DEADLINE).await,
            &StoreErrorKind::StreamClosed,
            "the next read",
        );
    })
    .await;
}

pub(super) async fn idle_stream_ended<F: LifecycleFactory>(factory: &F) {
    let name = "Given an idle live stream with unread events, when the store is closed, then Next returns ErrStreamClosed";
    named(name, async {
        let store = factory.unstarted(ManualClock::default()).await;
        started(factory, &store).await;
        let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
        append(&store, ordering("unread", "a")).await;

        factory.close(&store).await;

        same(
            &refusal::<F::Store>(&mut events, DEADLINE).await,
            &StoreErrorKind::StreamClosed,
            "the read after the close",
        );
    })
    .await;
}

pub(super) async fn every_stream_ended<F: LifecycleFactory>(factory: &F) {
    let name = "Given several live streams and one the reader closed itself, when the store is closed, then every stream's Next returns ErrStreamClosed";
    named(name, async {
        let store = factory.unstarted(ManualClock::default()).await;
        started(factory, &store).await;
        let mut streams = Vec::new();
        for _ in 0..3 {
            streams.push(open(&store, Vec::new(), live(Start::Beginning)).await);
        }
        drop(streams.remove(1));

        factory.close(&store).await;

        for (index, events) in streams.iter_mut().enumerate() {
            let kind = refusal::<F::Store>(events, DEADLINE).await;
            same(
                &kind,
                &StoreErrorKind::StreamClosed,
                &format!("stream {index} of those kept"),
            );
        }
    })
    .await;
}

/// The text of a start of `store` that must be refused.
async fn start_refused<F: LifecycleFactory>(factory: &F, store: &F::Store) -> String {
    match factory.start(store).await {
        Ok(()) => panic!("the start was not refused"),
        Err(error) => error.to_string(),
    }
}

pub(super) async fn started_twice<F: LifecycleFactory>(factory: &F) {
    let name = "Given a started store, when Start is called again, then it returns an error naming the started state";
    named(name, async {
        let store = factory.unstarted(ManualClock::default()).await;
        started(factory, &store).await;

        let refused = start_refused(factory, &store).await;

        assert!(refused.contains("already started"), "{refused}");
        factory.close(&store).await;
    })
    .await;
}

pub(super) async fn started_after_close<F: LifecycleFactory>(factory: &F) {
    let name = "Given a closed store, when Start is called, then it returns an error naming the closed state";
    named(name, async {
        let store = factory.unstarted(ManualClock::default()).await;
        started(factory, &store).await;
        factory.close(&store).await;

        let refused = start_refused(factory, &store).await;

        assert!(refused.contains("closed"), "{refused}");
    })
    .await;
}

pub(super) async fn closed_twice<F: LifecycleFactory>(factory: &F) {
    named(
        "Given a closed store, when Close is called again, then it returns nil",
        async {
            let store = factory.unstarted(ManualClock::default()).await;
            started(factory, &store).await;
            factory.close(&store).await;

            factory.close(&store).await;

            live_refused(&store, Start::Beginning, StoreErrorKind::StoreClosed).await;
        },
    )
    .await;
}

pub(super) async fn closed_unstarted<F: LifecycleFactory>(factory: &F) {
    let name = "Given an unstarted store, when Close is called, then it returns nil and live reads report ErrStoreClosed";
    named(name, async {
        let store = factory.unstarted(ManualClock::default()).await;

        factory.close(&store).await;

        live_refused(&store, Start::Beginning, StoreErrorKind::StoreClosed).await;
    })
    .await;
}
