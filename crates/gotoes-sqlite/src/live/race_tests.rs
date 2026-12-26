//! The orders in which a live stream's poll, an append's wake and the
//! store's close can meet: none loses a wake. Go: the rule of
//! `memorystore/subscription.go` and `live_stream.go` that a signal sent
//! between the scan and the wait is held, and that `Close` wakes a
//! waiting reader; and `notifySubscribers`, called for each appended event.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

use futures_core::Stream;
use gotoes::{Clock, EventBatch, EventStore, Filter, Start, SystemClock};
use time::OffsetDateTime;

use crate::fixture_tests::{DEADLINE, live_from, next, next_seqs, ordering, started};
use crate::{Error, QueryStream, SqliteStore};

/// A waker that counts its wakes.
struct Counting(AtomicUsize);

impl Wake for Counting {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// Polls `stream` once with a waker that counts, which it returns with
/// the result.
fn poll_counting<C: Clock>(
    stream: &mut QueryStream<C>,
) -> (
    Poll<Option<Result<gotoes::StreamEvent, Error>>>,
    Arc<Counting>,
) {
    let counting = Arc::new(Counting(AtomicUsize::new(0)));
    let waker = Waker::from(Arc::clone(&counting));
    let polled = std::pin::Pin::new(stream).poll_next(&mut Context::from_waker(&waker));
    (polled, counting)
}

fn of_aggregate(aggregate_id: &str) -> Vec<Filter> {
    vec![Filter::default().with_aggregate_ids([aggregate_id])]
}

// Go: notifySubscribers is called for each event of a batch (memorystore/append.go): a reader is
// woken by a batch whose only event it selects is in the middle
#[tokio::test]
async fn given_a_waiting_reader_when_a_batch_holds_its_event_between_two_others_then_it_is_woken() {
    let store = started();
    let mut stream = live_from(&store, of_aggregate("mine"), Start::Beginning);
    let (polled, woken) = poll_counting(&mut stream);
    assert!(polled.is_pending());

    let batch: EventBatch = [
        ordering("other-1", "other"),
        ordering("mine-1", "mine"),
        ordering("other-2", "other"),
    ]
    .into_iter()
    .collect();
    store.add_event_batch(batch).await.expect("appended");

    assert_eq!(woken.0.load(Ordering::SeqCst), 1);
    assert_eq!(next_seqs(&mut stream, 1).await, [2]);
}

// Go: a signal sent between the scan and the wait is held (memorystore/live_stream.go, wait):
// in many rounds of a reader waiting while a writer on another thread appends, every append is
// delivered. A reader that kept its waker only after the scan would miss some wakes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_reader_waiting_when_a_writer_appends_on_another_thread_then_every_round_delivers()
{
    const ROUNDS: usize = 1000;
    let store = started();
    for round in 0..ROUNDS {
        let mut stream = live_from(&store, of_aggregate("a"), Start::Now);
        let writer = store.clone();
        let id = format!("round-{round}");
        let writing = tokio::spawn(async move {
            tokio::task::yield_now().await;
            writer.add_event(ordering(&id, "a")).await
        });
        next(&mut stream).await.expect("the round's event");
        writing
            .await
            .expect("the writer finished")
            .expect("appended");
    }
}

/// A clock whose `now` waits, once it is armed, until the test lets it
/// go, so that a test can act while a poll is between two of its steps.
#[derive(Clone)]
struct GateClock {
    armed: Arc<AtomicBool>,
    entered: Arc<Mutex<Sender<()>>>,
    release: Arc<Mutex<Receiver<()>>>,
}

/// What the test holds of a [`GateClock`]: the signal that a call has
/// reached the gate, and the release.
struct Gate {
    armed: Arc<AtomicBool>,
    entered: Receiver<()>,
    release: Sender<()>,
}

fn gate_clock() -> (GateClock, Gate) {
    let (entered_sender, entered) = channel();
    let (release, release_receiver) = channel();
    let armed = Arc::new(AtomicBool::new(false));
    let clock = GateClock {
        armed: Arc::clone(&armed),
        entered: Arc::new(Mutex::new(entered_sender)),
        release: Arc::new(Mutex::new(release_receiver)),
    };
    (
        clock,
        Gate {
            armed,
            entered,
            release,
        },
    )
}

impl Clock for GateClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        if self.armed.swap(false, Ordering::SeqCst) {
            self.entered.lock().unwrap().send(()).unwrap();
            self.release.lock().unwrap().recv_timeout(DEADLINE).unwrap();
        }
        SystemClock.now()
    }

    fn instant(&self) -> Instant {
        SystemClock.instant()
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        SystemClock.sleep(duration)
    }
}

// Go: Close wakes a reader in its wait (memorystore/live_stream.go, wait selects on done): a close
// that comes while a poll is past its check of the stream's state is not lost
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_poll_past_its_closed_check_when_the_store_is_closed_then_the_reader_is_woken_or_told()
 {
    let (clock, gate) = gate_clock();
    let store = SqliteStore::with_clock(clock).expect("a store opens");
    store.start().expect("started");
    let mut stream = live_from(&store, Vec::new(), Start::Beginning);
    gate.armed.store(true, Ordering::SeqCst);

    let poller = std::thread::spawn(move || {
        let (polled, woken) = poll_counting(&mut stream);
        (
            polled.map(|item| item.map(|item| item.map(|_| ()))),
            woken,
            stream,
        )
    });
    gate.entered
        .recv_timeout(DEADLINE)
        .expect("the poll reached the clock");
    store.close();
    gate.release.send(()).expect("the poll waits");
    let (first_poll, woken, mut stream) = poller.join().expect("the poll finished");

    let told = matches!(first_poll, Poll::Ready(Some(Err(Error::StreamClosed))));
    assert!(
        told || woken.0.load(Ordering::SeqCst) == 1,
        "the close was lost"
    );
    assert!(matches!(
        poll_counting(&mut stream).0,
        Poll::Ready(Some(Err(Error::StreamClosed)))
    ));
}

// Go: a live stream is made under the store's locks (createLiveStream) and Close ends every stream
// it tracks: a close while a live query is being made ends that stream too. The query is held at
// the state lock while the close is called; a store that let the close pass before the stream is
// registered leaves the stream open for ever.
#[test]
fn given_a_live_query_being_made_when_the_store_is_closed_then_its_stream_reads_stream_closed() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a runtime");
    let store = SqliteStore::open_in_memory().expect("a store opens");
    runtime.block_on(async { store.start().expect("started") });
    let state = store.database();

    let querying = store.clone();
    let query = std::thread::spawn(move || live_from(&querying, Vec::new(), Start::Beginning));
    // Time for the query to reach the state lock, which this test holds; were it not there yet,
    // the close would come first and the query be refused, which the assertion accepts too.
    std::thread::sleep(Duration::from_millis(50));
    let closing = store.clone();
    let close = std::thread::spawn(move || closing.close());
    std::thread::sleep(Duration::from_millis(50));
    drop(state);
    close.join().expect("closed");
    let mut stream = query.join().expect("the query was made");

    let read = runtime.block_on(async { next(&mut stream).await.map(|_| ()) });
    assert!(
        matches!(read, Err(Error::StreamClosed | Error::StoreClosed)),
        "{read:?}"
    );
}
