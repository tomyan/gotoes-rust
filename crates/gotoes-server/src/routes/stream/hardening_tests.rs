//! The stream route's hardening: a grant revoked during a connection,
//! the filter/map's excluded suffix read again on reconnect, a client that
//! goes away while the store's stream is waiting, and the observations
//! with their close reasons. Ported from Go's
//! `sse/handler_hardening_test.go` at `d9c89c7`; the write timeout over a
//! socket is `crate::write_timeout`'s tests.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gotoes::EventMetadata;
use gotoes_authorise::{Error, EventFilterMap, NoFilterMap, ReadScope, ReadScopeResolver};
use http::StatusCode;
use serde_json::value::RawValue;

use super::super::authorised_support_tests::{
    Bearer, Denied, FeedOrigin, OwnEvents, OwnMapped, OwnScope, own,
};
use super::support_tests::{FRAME_DEADLINE, Spy, stream_as};
use crate::{CloseReason, NonZeroDuration, Observation, ObservationKind, Server, StreamSettings};

/// The observations of a server, in order.
type Observed = Arc<Mutex<Vec<Observation>>>;

fn duration(millis: u64) -> NonZeroDuration {
    NonZeroDuration::new(Duration::from_millis(millis)).expect("not zero")
}

/// The router over `store` authorised with `read_scope`, with `settings`,
/// and what its observer saw.
fn observed<R>(
    store: &Arc<Spy>,
    read_scope: R,
    settings: StreamSettings,
) -> (axum::Router, Observed)
where
    R: ReadScopeResolver<String> + 'static,
    R::FilterMap: 'static,
{
    let observed: Observed = Arc::default();
    let seen = Arc::clone(&observed);
    let router = Server::new(Arc::clone(store))
        .with_stream_settings(settings)
        .with_authorisation(Bearer, read_scope, OwnScope, FeedOrigin)
        .with_observer(move |head, observation| {
            assert_eq!(head.uri.path(), "/v1/events/stream");
            seen.lock().expect("not poisoned").push(observation);
        })
        .into_router();
    (router, observed)
}

fn closed(reason: CloseReason) -> Observation {
    Observation {
        kind: ObservationKind::ConnectionClosed,
        sequence: None,
        close_reason: Some(reason),
    }
}

fn kind(kind: ObservationKind, sequence: Option<gotoes::Seq>) -> Observation {
    Observation {
        kind,
        sequence,
        close_reason: None,
    }
}

/// The carrier's own events at the first resolution, and a refusal after;
/// its clones share the count.
#[derive(Clone, Default)]
struct Revoked {
    resolutions: Arc<AtomicUsize>,
}

impl ReadScopeResolver<String> for Revoked {
    type FilterMap = NoFilterMap;
    type Error = Error;

    async fn resolve_read_scope(&self, carrier: &String) -> Result<ReadScope, Error> {
        if self.resolutions.fetch_add(1, Ordering::SeqCst) == 0 {
            return Ok(ReadScope::new(own(carrier)?));
        }
        Err(Error::from(own("").expect_err("an empty owner is refused")))
    }
}

// Go: TestHandler_GivenBoundedLifetime_WhenMembershipIsRevoked_ThenReconnectResolvesScopeAndIsDenied.
#[tokio::test(start_paused = true)]
async fn given_a_bounded_lifetime_when_the_grant_is_revoked_then_the_reconnect_resolves_it_again_and_is_refused()
 {
    let store = Spy::started();
    let seq = store.quote("north", "before-revocation").await;
    let revoked = Revoked::default();
    let settings = StreamSettings::default()
        .with_heartbeat(duration(3_600_000))
        .with_max_connection_duration(duration(30));
    let (router, observed) = observed(&store, revoked.clone(), settings);
    let mut opened = stream_as(&router, "{}", None, Some("north")).await;
    opened.frame().await;
    let frame = opened.frame().await.expect("a frame");
    assert!(frame.starts_with(&format!("id: {seq}\n")), "{frame}");
    assert_eq!(
        opened.frame().await,
        None,
        "the connection ends at its maximum duration"
    );
    assert_eq!(
        observed.lock().expect("not poisoned").last(),
        Some(&closed(CloseReason::MaxDuration))
    );

    let again = stream_as(&router, "{}", Some(&seq.to_string()), Some("north")).await;
    assert_eq!(again.status, StatusCode::FORBIDDEN);
    assert_eq!(revoked.resolutions.load(Ordering::SeqCst), 2);
    assert_eq!(
        store.queries().len(),
        1,
        "only the first connection queried the store"
    );
}

// Go: TestHandler_GivenObserver_WhenEventHeartbeatAndLifetimeCloseOccur_ThenObservationsAreReported.
#[tokio::test(start_paused = true)]
async fn given_an_observer_when_an_event_a_heartbeat_and_the_lifetime_pass_then_each_is_observed_in_order()
 {
    let store = Spy::started();
    let seq = store.quote("north", "observed").await;
    let resolved = Arc::new(AtomicUsize::new(0));
    let read = OwnMapped {
        filter_map: Kept,
        resolved,
    };
    let settings = StreamSettings::default()
        .with_heartbeat(duration(5))
        .with_max_connection_duration(duration(40));
    let (router, observed) = observed(&store, read, settings);
    let mut opened = stream_as(&router, "{}", None, Some("north")).await;
    opened.frame().await;
    opened.frame().await.expect("the event");
    assert_eq!(opened.frame().await.as_deref(), Some(": heartbeat\n\n"));
    while opened.frame().await.is_some() {}
    let observed = observed.lock().expect("not poisoned").clone();
    assert_eq!(
        observed[..3],
        [
            kind(ObservationKind::ConnectionOpened, None),
            kind(ObservationKind::EventSent, Some(seq)),
            kind(ObservationKind::HeartbeatSent, None),
        ]
    );
    assert_eq!(observed.last(), Some(&closed(CloseReason::MaxDuration)));
    let closes = observed
        .iter()
        .filter(|seen| seen.kind == ObservationKind::ConnectionClosed);
    assert_eq!(closes.count(), 1);
}

/// A filter/map that keeps every event.
#[derive(Clone, Copy)]
struct Kept;

impl EventFilterMap<String> for Kept {
    type Error = Denied;

    async fn filter_map(
        &self,
        _: &String,
        _: &EventMetadata,
        data: Box<RawValue>,
    ) -> Result<Option<Box<RawValue>>, Denied> {
        Ok(Some(data))
    }
}

/// A filter/map that leaves out the event at its sequence and counts the
/// times it was asked about it.
#[derive(Clone)]
struct Rejecting {
    rejected: i64,
    asked: Arc<AtomicUsize>,
}

impl EventFilterMap<String> for Rejecting {
    type Error = Denied;

    async fn filter_map(
        &self,
        _: &String,
        metadata: &EventMetadata,
        data: Box<RawValue>,
    ) -> Result<Option<Box<RawValue>>, Denied> {
        if metadata.seq.get() == self.rejected {
            self.asked.fetch_add(1, Ordering::SeqCst);
            return Ok(None);
        }
        Ok(Some(data))
    }
}

/// Waits until `asked` reaches `count`, failing after [`FRAME_DEADLINE`].
async fn asked_reaches(asked: &AtomicUsize, count: usize) {
    let reached = async {
        while asked.load(Ordering::SeqCst) < count {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    tokio::time::timeout(FRAME_DEADLINE, reached)
        .await
        .expect("the filter/map was asked in time");
}

// Go: TestHandler_GivenFilterMapRejectsSuffix_WhenSubscriberReconnects_ThenExcludedSuffixIsScannedAgain.
#[tokio::test]
async fn given_a_filter_map_that_rejects_a_suffix_when_reconnecting_then_the_suffix_is_read_again()
{
    let store = Spy::started();
    let first = store.quote("north", "included").await;
    let rejected = store.quote("north", "rejected").await;
    let asked = Arc::new(AtomicUsize::new(0));
    let filter_map = Rejecting {
        rejected: rejected.get(),
        asked: Arc::clone(&asked),
    };
    let read = OwnMapped {
        filter_map,
        resolved: Arc::new(AtomicUsize::new(0)),
    };
    // Rust reads the store's stream only when the body is polled, where Go
    // reads ahead in a goroutine; a short heartbeat keeps the body polled.
    let settings = StreamSettings::default().with_heartbeat(duration(10));
    let (router, _) = observed(&store, read, settings);

    let mut connection = stream_as(&router, "{}", None, Some("north")).await;
    connection.frame().await;
    connection
        .frame_past_heartbeats()
        .await
        .expect("the included event");
    assert_eq!(connection.frame().await.as_deref(), Some(": heartbeat\n\n"));
    asked_reaches(&asked, 1).await;
    drop(connection);

    let mut second = stream_as(&router, "{}", Some(&first.to_string()), Some("north")).await;
    assert_eq!(second.frame().await, Some(format!("id: {first}\n\n")));
    assert_eq!(second.frame().await.as_deref(), Some(": heartbeat\n\n"));
    asked_reaches(&asked, 2).await;
    let tail = store.quote("north", "tail").await;
    let frame = second.frame_past_heartbeats().await.expect("the tail");
    assert!(frame.starts_with(&format!("id: {tail}\n")), "{frame}");
    assert!(!frame.contains("rejected"), "{frame}");
}

// Go: TestHandler_GivenBlockedStreamRead_WhenRequestIsCancelled_ThenReaderExitsAndStreamCloses.
#[tokio::test]
async fn given_a_waiting_stream_when_the_client_goes_away_then_the_stores_stream_is_dropped() {
    let store = Spy::started();
    let (router, observed) = observed(&store, OwnEvents::default(), StreamSettings::default());
    let mut opened = stream_as(&router, "{}", None, Some("north")).await;
    opened.frame().await;
    assert_eq!(store.dropped(), 0);
    drop(opened);
    assert_eq!(
        store.dropped(),
        1,
        "the store's stream is dropped with the response"
    );
    assert_eq!(
        observed.lock().expect("not poisoned").last(),
        Some(&closed(CloseReason::RequestCancelled))
    );
}

#[tokio::test]
async fn given_a_connection_ended_by_the_write_timeout_when_its_response_is_dropped_then_the_write_timeout_closed_it()
 {
    let store = Spy::started();
    let (router, observed) = observed(&store, OwnEvents::default(), StreamSettings::default());
    let mut timed_out = stream_as(&router, "{}", None, Some("north")).await;
    timed_out.frame().await;
    let mut cancelled = stream_as(&router, "{}", None, Some("north")).await;
    cancelled.frame().await;
    // `hyper` drops a connection's response in the task whose write timed
    // out; the test does the same, in a task of its own.
    tokio::spawn(async move {
        crate::write_timeout::tests::time_out_in_this_task().await;
        drop(timed_out);
    })
    .await
    .expect("the task ends");
    tokio::spawn(async move { drop(cancelled) })
        .await
        .expect("the task ends");
    let observed = observed.lock().expect("not poisoned").clone();
    let reasons: Vec<_> = observed
        .iter()
        .filter_map(|seen| seen.close_reason)
        .collect();
    assert_eq!(
        reasons,
        [CloseReason::WriteTimeout, CloseReason::RequestCancelled]
    );
}

#[tokio::test]
async fn given_the_end_of_the_stores_stream_or_its_error_then_the_close_reason_says_so() {
    let store = Spy::started();
    store.quote("north", "one").await;
    let (router, observed) = observed(&store, OwnEvents::default(), StreamSettings::default());
    let mut ended = stream_as(
        &router,
        r#"{"options": {"to_sequence": 1}}"#,
        None,
        Some("north"),
    )
    .await;
    while ended.frame().await.is_some() {}
    let reasons: Vec<_> = observed
        .lock()
        .expect("not poisoned")
        .iter()
        .filter_map(|seen| seen.close_reason)
        .collect();
    assert_eq!(reasons, [CloseReason::StreamEnded]);
}
