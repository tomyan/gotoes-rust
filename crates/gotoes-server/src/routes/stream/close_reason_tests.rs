//! The reason each stream connection closed, as the observer is told it,
//! and the observer kept by the server's other settings. Go:
//! `sse/handler.go`'s close reasons (`contextCloseReason`,
//! `contextOrStreamCloseReason`) at `d9c89c7`.

use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gotoes::{EventStore, HealthReporter, StoreErrorKind};
use gotoes_protocol::{MAX_SEQUENCE, StartAt, StartData};
use gotoes_testkit::next_within;
use http::StatusCode;

use super::super::authorised_support_tests::{Bearer, FeedOrigin, OwnEvents, OwnScope};
use super::super::scripted_tests::{refused, store, stream_event};
use super::support_tests::{Spy, Spying, stream, stream_as};
use crate::frame::StartFrame;
use crate::{CloseReason, NonZeroDuration, Observation, RequestLimits, Server, StreamSettings};

/// The observations of a server, in order.
type Observed = Arc<Mutex<Vec<Observation>>>;

/// `server` with an observer, and what it saw.
fn observing<S: EventStore + 'static>(server: Server<S>) -> (Server<S>, Observed) {
    let observed: Observed = Arc::default();
    let seen = Arc::clone(&observed);
    let server = server.with_observer(move |_, observation| {
        seen.lock().expect("not poisoned").push(observation);
    });
    (server, observed)
}

fn reasons(observed: &Observed) -> Vec<CloseReason> {
    let observed = observed.lock().expect("not poisoned");
    observed
        .iter()
        .filter_map(|seen| seen.close_reason)
        .collect()
}

/// Reads a stream from a server over `store` to its end, and the reasons
/// its observer was told.
async fn read_to_end<S: EventStore + HealthReporter + 'static>(store: Arc<S>) -> Vec<CloseReason> {
    let (server, observed) = observing(Server::new(store));
    let router = server.into_router();
    let mut opened = stream(&router, "{}", None).await;
    assert_eq!(opened.status, StatusCode::OK);
    while opened.frame().await.is_some() {}
    reasons(&observed)
}

#[tokio::test]
async fn given_the_stores_stream_ends_then_the_connection_closes_as_stream_ended() {
    let ended = read_to_end(store(vec![Ok(stream_event(1))], Vec::new())).await;
    assert_eq!(ended, [CloseReason::StreamEnded]);
}

#[tokio::test]
async fn given_the_stores_stream_errs_then_the_connection_closes_as_stream_error() {
    let erred = read_to_end(store(
        vec![Ok(stream_event(1)), refused(StoreErrorKind::StoreClosed)],
        Vec::new(),
    ))
    .await;
    assert_eq!(erred, [CloseReason::StreamError]);
}

// Go: TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError
// (sse/handler_unstarted_store_test.go). Since slice B6 the store's
// refusal comes from its stream's start, sent in place of the start frame.
#[tokio::test]
async fn given_an_unstarted_store_then_the_connection_closes_as_stream_error() {
    let observed = read_to_end(Arc::new(gotoes_memorystore::MemoryStore::new())).await;
    assert_eq!(observed, [CloseReason::StreamError]);
}

#[tokio::test]
async fn given_an_event_that_cannot_be_written_then_the_connection_closes_as_marshal_error() {
    let too_high = read_to_end(store(vec![Ok(stream_event(MAX_SEQUENCE + 1))], Vec::new())).await;
    assert_eq!(too_high, [CloseReason::MarshalError]);
    let mut broken = stream_event(1);
    broken.event.metadata.schema_type = "quote\nreceived".to_owned();
    let line_break = read_to_end(store(vec![Ok(broken)], Vec::new())).await;
    assert_eq!(line_break, [CloseReason::MarshalError]);
}

// Go's `contextOrStreamCloseReason` reads the connection's deadline before
// the write's failure: a connection past its maximum duration closed as
// `MaxDuration`, whatever ended its writes.
#[tokio::test(start_paused = true)]
async fn given_a_write_timeout_after_the_maximum_duration_then_the_connection_closes_as_maximum_duration()
 {
    let settings = StreamSettings::default().with_max_connection_duration(
        NonZeroDuration::new(Duration::from_millis(10)).expect("not zero"),
    );
    let (server, observed) = observing(Server::new(Spy::started()).with_stream_settings(settings));
    let router = server.into_router();
    let left = tokio::spawn(async move {
        let mut opened = stream(&router, "{}", None).await;
        opened.frame().await;
        crate::write_timeout::tests::time_out_in_this_task().await;
        drop(opened);
        crate::write_timeout::take_timed_out()
    })
    .await
    .expect("the task ends");
    assert!(!left, "the response took the record");
    assert_eq!(reasons(&observed), [CloseReason::MaxDuration]);
}

#[tokio::test]
async fn given_an_observer_when_the_other_settings_are_given_after_it_then_it_is_kept() {
    let spy = Spy::started();
    spy.quote("north", "one").await;
    let (server, observed) = observing(Server::new(Arc::clone(&spy)));
    let router = server
        .with_limits(RequestLimits::default())
        .with_stream_settings(StreamSettings::default())
        .with_authorisation(Bearer, OwnEvents::default(), OwnScope, FeedOrigin)
        .into_router();
    let mut opened = stream_as(
        &router,
        r#"{"options": {"to_sequence": 1}}"#,
        None,
        Some("north"),
    )
    .await;
    while opened.frame().await.is_some() {}
    assert_eq!(reasons(&observed), [CloseReason::StreamEnded]);
    let unauthorised = stream(&router, "{}", None).await;
    assert_eq!(
        unauthorised.status,
        StatusCode::UNAUTHORIZED,
        "the authorisation is kept too"
    );
}

/// The start frame `id: 0`, with no window.
fn start_at_0() -> StartFrame {
    StartFrame {
        at: StartAt::Beginning,
        data: StartData::default(),
    }
}

// Polls the frames themselves, not through an HTTP body: a body that
// yields empty chunks is polled again without yielding to the runtime,
// so only a direct poll refuses frames handed over empty.
#[tokio::test]
async fn given_frames_when_polled_then_each_is_handed_over_whole() {
    // Chosen, not measured: each frame is ready when polled, and a read
    // still waiting after a second has failed.
    let within = Duration::from_secs(1);

    let timing = super::frames::Timing {
        heartbeat: NonZeroDuration::new(Duration::from_mins(1)).expect("not zero"),
        closes_at: tokio::time::Instant::now() + Duration::from_mins(1),
    };
    let events = super::super::visible::Visible::new(
        super::super::scripted_tests::items_starting(
            vec![Ok(stream_event(5))],
            super::super::scripted_tests::Starts::default(),
        ),
        None,
    );
    let opening: super::frames::Opening<_> = Box::pin(async move { Ok((start_at_0(), events)) });
    let never_ended = Box::pin(std::future::pending());
    let mut frames = pin!(super::frames::Frames::new(
        opening,
        None,
        &timing,
        None,
        never_ended
    ));
    let start = next_within(&mut frames, within)
        .await
        .expect("a frame")
        .expect("bytes");
    assert_eq!(start, &b"id: 0\n\n"[..]);
    let event = next_within(&mut frames, within)
        .await
        .expect("a frame")
        .expect("bytes");
    assert!(
        event.starts_with(b"id: 5\nevent: quote_received_v1\n"),
        "{event:?}"
    );
    let end = next_within(&mut frames, within)
        .await
        .expect("a frame")
        .expect("bytes");
    assert_eq!(end, &b"event: gotoes.stream_end\ndata: {}\n\n"[..]);
    assert!(next_within(&mut frames, within).await.is_none());
}
