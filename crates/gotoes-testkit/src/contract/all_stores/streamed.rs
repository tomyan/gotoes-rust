//! Go's `TestStreaming` (`internal/testutil/eventstore_test.go`): a live
//! reader with a writer beside it.

use std::future::{Future as _, poll_fn};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use futures_core::Stream;

use gotoes::{Delivery, EventStore, Filter, QueryOptions, Seq, Start};
use serde_json::json;
use tokio::task::{JoinError, JoinHandle};

use super::ITEM_DEADLINE;
use super::payloads::test_event;
use crate::contract::support::{Events, named, open};
use crate::{ManualClock, StoreFactory};

/// How long Go's `TestStreaming` writer sleeps before its first append,
/// and between appends.
const STREAM_WRITER_START: Duration = Duration::from_millis(50);
const STREAM_WRITER_GAP: Duration = Duration::from_millis(10);

// Go: TestStreaming (internal/testutil/eventstore_test.go). A writer beside
// the reader appends 50 ms after the open and then 10 ms apart, as Go's
// goroutine does, so that a reader already waiting is woken by an append.
// The reading ends, without failing, at three events, at an error or the
// stream's end, when the writer fails, or 2 s after it began, as Go's loop
// ends on any error of Next under its one context; the writer is then
// joined, within 2 s, and a refused append fails the case with its cause,
// before the stream's error. Go wants at least one of the three; the port
// wants all three, in order.
pub(in crate::contract) async fn streamed<F: StoreFactory>(factory: &F) {
    named("TestStreaming", async {
        let store = Arc::new(factory.store(ManualClock::default()).await);
        let filters = vec![Filter::default().with_namespace("streaming-test")];
        let options = QueryOptions::default()
            .with_start(Start::Beginning)
            .with_delivery(Delivery::Live);
        let mut events = open(&*store, filters, options).await;
        let mut writer = Writer::Running(tokio::spawn(write_streamed(Arc::clone(&store))));
        let reading_ends = tokio::time::Instant::now() + ITEM_DEADLINE;
        let (read, failed) =
            read_streamed::<F::Store>(&mut events, &mut writer, reading_ends).await;
        let appended = writer.join().await.expect("the writer does not panic");
        let appended = appended.unwrap_or_else(|refused| panic!("{refused}"));
        if let Some(error) = failed {
            panic!("the stream failed after {read:?}: {error}");
        }
        assert_eq!(read, appended, "the sequences delivered");
    })
    .await;
}

/// What [`write_streamed`] returns, as its task gives it.
type Written = Result<Result<Vec<Seq>, String>, JoinError>;

/// The writer of [`streamed`]: its task while it runs, then what it
/// returned.
enum Writer {
    Running(JoinHandle<Result<Vec<Seq>, String>>),
    Ended(Written),
}

impl Writer {
    /// Ready when the writer has ended other than with its three appends:
    /// refused or panicked. Pending while it runs, and for ever once it has
    /// ended with its appends.
    fn poll_failed(&mut self, context: &mut Context<'_>) -> Poll<()> {
        let Self::Running(task) = self else {
            return Poll::Pending;
        };
        let written = std::task::ready!(Pin::new(task).poll(context));
        let failed = !matches!(written, Ok(Ok(_)));
        *self = Self::Ended(written);
        if failed {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }

    /// What the writer returned, waiting at most [`ITEM_DEADLINE`] for it
    /// to end.
    async fn join(self) -> Written {
        match self {
            Self::Ended(written) => written,
            Self::Running(task) => tokio::time::timeout(ITEM_DEADLINE, task)
                .await
                .unwrap_or_else(|_| panic!("the writer still runs after {ITEM_DEADLINE:?}")),
        }
    }
}

/// The sequences [`streamed`] reads from `events` until it has three, the
/// stream yields an error or ends, `writer` fails, or `reading_ends`
/// passes; and the error's text when one ended it.
async fn read_streamed<S: EventStore>(
    events: &mut Events<S>,
    writer: &mut Writer,
    reading_ends: tokio::time::Instant,
) -> (Vec<Seq>, Option<String>) {
    let mut read = Vec::new();
    while read.len() < 3 {
        let next = poll_fn(|context| events.as_mut().poll_next(context));
        let mut next = pin!(tokio::time::timeout_at(reading_ends, next));
        let step = poll_fn(|context| match writer.poll_failed(context) {
            Poll::Ready(()) => Poll::Ready(None),
            Poll::Pending => next.as_mut().poll(context).map(Some),
        });
        match step.await {
            Some(Ok(Some(Ok(item)))) => read.push(item.event.metadata.seq),
            Some(Ok(Some(Err(error)))) => return (read, Some(error.to_string())),
            None | Some(Ok(None) | Err(_)) => break,
        }
    }
    (read, None)
}

/// The writer of [`streamed`]: Go's goroutine, which sleeps 50 ms and then
/// appends three events 10 ms apart. The sequences appended, or the first
/// refusal.
async fn write_streamed<S: EventStore>(store: Arc<S>) -> Result<Vec<Seq>, String> {
    tokio::time::sleep(STREAM_WRITER_START).await;
    let mut appended = Vec::new();
    for index in 0..3 {
        let id = format!("stream-event-{index}");
        let aggregate = format!("test-{index}");
        let params = test_event(&id, "streaming-test", &aggregate, json!({}));
        let seq = store.add_event(params).await;
        appended.push(seq.map_err(|error| format!("append {id}: {error}"))?);
        tokio::time::sleep(STREAM_WRITER_GAP).await;
    }
    Ok(appended)
}
