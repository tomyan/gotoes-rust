//! The start frame awaited in the response's body: heartbeats while the
//! store's stream has not reported where it starts, and the frame sent in
//! place of a start the protocol cannot carry (founder decision 77). Not
//! in Go, whose handler writes no start frame; Go's handler does flush its
//! 200 and send heartbeats before the first `Next` (`sse/handler.go`).

use std::sync::Arc;
use std::time::Duration;

use gotoes::{Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq};
use gotoes_memorystore::Error;
use gotoes_protocol::MAX_SEQUENCE;
use http::StatusCode;

use super::support_tests::{router, stream};
use crate::{NonZeroDuration, StreamSettings};

/// A store whose live stream reports `start`, or, for `None`, never
/// reports where it starts; the stream yields no event.
struct Starting {
    start: Option<Seq>,
}

/// The stream of a [`Starting`] store.
struct StartingStream {
    start: Option<Seq>,
}

impl futures_core::Stream for StartingStream {
    type Item = Result<gotoes::StreamEvent, Error>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        std::task::Poll::Pending
    }
}

impl gotoes::QueryStart for StartingStream {
    type Error = Error;

    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        match self.start {
            Some(start) => Ok(Some(start)),
            None => std::future::pending().await,
        }
    }

    async fn window(&mut self) -> Result<Option<gotoes::StartWindow>, Error> {
        Ok(None)
    }

    async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, Error> {
        Ok(None)
    }
}

impl EventStore for Starting {
    type Error = Error;
    type EventStream = StartingStream;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        _: EventParams<P>,
    ) -> Result<Seq, Error> {
        std::future::pending().await
    }

    async fn add_event_batch(&self, _: EventBatch) -> Result<Vec<Seq>, Error> {
        std::future::pending().await
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> StartingStream {
        StartingStream { start: self.start }
    }

    async fn event_by_seq(&self, _: Seq) -> Result<Event, Error> {
        std::future::pending().await
    }

    async fn wait_for_sequence(&self, _: Seq) -> Result<(), Error> {
        std::future::pending().await
    }
}

impl gotoes::HealthReporter for Starting {
    /// `ok` with no reasons: this store has no health of its own.
    fn health(&self) -> gotoes::Health {
        gotoes::Health::new(
            gotoes::HealthState::Ok,
            Vec::new(),
            time::OffsetDateTime::UNIX_EPOCH,
        )
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_start_not_yet_reported_then_the_200_is_sent_and_heartbeats_come_before_any_start_frame()
 {
    let store = Arc::new(Starting { start: None });
    let heartbeat = NonZeroDuration::new(Duration::from_millis(10)).expect("not zero");
    let settings = StreamSettings::default().with_heartbeat(heartbeat);
    let mut opened = stream(&router(&store, settings), "{}", None).await;
    assert_eq!(opened.status, StatusCode::OK);
    for _ in 0..3 {
        assert_eq!(opened.frame().await.as_deref(), Some(": heartbeat\n\n"));
    }
}

#[tokio::test]
async fn given_a_start_above_the_protocol_highest_sequence_then_gotoes_error_internal_is_sent_in_its_place()
 {
    let cases = [(MAX_SEQUENCE, true), (MAX_SEQUENCE + 1, false)];
    for (start, sent) in cases {
        let start = Seq::try_from(start).expect("a sequence");
        let store = Arc::new(Starting { start: Some(start) });
        let mut opened = stream(&router(&store, StreamSettings::default()), "{}", None).await;
        assert_eq!(opened.status, StatusCode::OK);
        let frame = opened.frame().await.expect("a frame");
        if sent {
            assert_eq!(frame, format!("id: {start}\n\n"));
            continue;
        }
        assert!(frame.starts_with("event: gotoes.error\n"), "{frame}");
        assert!(frame.contains(r#""kind":"internal""#), "{frame}");
        assert_eq!(opened.frame().await, None);
    }
}

// New (founder decision 78; `reviews/B7/adversary.md` V22 and V23): for a
// stream from a time or an interval, the start frame has an empty id
// whatever sequence the store reports, and a start above the protocol's
// highest sequence is still refused. A stream from the newest event of a
// schema type starts at a sequence for every filter list (founder
// decision 103): `given_from_latest_schema_type_with_any_filters_then_the_frame_has_the_sequence_the_store_reports`.
#[tokio::test]
async fn given_a_start_at_no_sequence_then_the_frame_has_an_empty_id_whatever_the_store_reports_and_a_start_too_high_is_refused()
 {
    let queries = [
        r#"{"options": {"from_time": "2020-01-01T00:00:00Z"}}"#,
        r#"{"options": {"from_interval_ms": 3600000}}"#,
    ];
    for query in queries {
        for reported in [2, MAX_SEQUENCE] {
            let start = Seq::try_from(reported).expect("a sequence");
            let store = Arc::new(Starting { start: Some(start) });
            let mut opened = stream(&router(&store, StreamSettings::default()), query, None).await;
            assert_eq!(opened.status, StatusCode::OK, "{query}");
            let frame = opened.frame().await;
            assert_eq!(frame.as_deref(), Some("id:\n\n"), "{query} {reported}");
        }
        let start = Seq::try_from(MAX_SEQUENCE + 1).expect("a sequence");
        let store = Arc::new(Starting { start: Some(start) });
        let mut opened = stream(&router(&store, StreamSettings::default()), query, None).await;
        let frame = opened.frame().await.expect("a frame");
        assert!(
            frame.starts_with("event: gotoes.error\n"),
            "{query}: {frame}"
        );
        assert!(frame.contains(r#""kind":"internal""#), "{query}: {frame}");
        assert_eq!(opened.frame().await, None, "{query}");
    }
}

// Changed (founder decision 103, slice LB1; was an empty id under
// decision 92): a stream from the newest event of a schema type has the
// sequence the store reports in its start frame, whatever its filters.
#[tokio::test]
async fn given_from_latest_schema_type_with_any_filters_then_the_frame_has_the_sequence_the_store_reports()
 {
    let queries = [
        r#"{"options": {"from_latest_schema_type": "quote_received_v1"}, "filters": [{}, {}]}"#,
        r#"{"options": {"from_latest_schema_type": "quote_received_v1"},
            "filters": [{"schema_types": ["quote_withdrawn_v1"]}]}"#,
    ];
    for query in queries {
        let start = Seq::try_from(2).expect("a sequence");
        let store = Arc::new(Starting { start: Some(start) });
        let mut opened = stream(&router(&store, StreamSettings::default()), query, None).await;
        assert_eq!(opened.status, StatusCode::OK, "{query}");
        assert_eq!(
            opened.frame().await.as_deref(),
            Some("id: 2\n\n"),
            "{query}"
        );
    }
}
