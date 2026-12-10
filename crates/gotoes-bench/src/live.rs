//! Live-delivery latency: the time from an append's return to the
//! appended event's arrival on each live stream that was open, from now,
//! before the append was made.
//!
//! Each stream is read by a task of its own, which takes the time as soon
//! as its stream yields an event. No event is appended until every
//! stream's query has returned, so has fixed where it starts (through the
//! client, once the server's start frame is read). The streams are then
//! known to be live once each has delivered an event appended after that
//! (a primer); only then are the measured events appended, one at a time,
//! each once every stream has delivered the one before.

use std::future::poll_fn;
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_core::Stream;
use gotoes::{Delivery, EventStore, Filter, QueryOptions, Seq, Start};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::timeout_at;

use crate::error::BenchError;
use crate::quote::{NAMESPACE, primer, quote};
use crate::stats::signed_nanos;

#[cfg(test)]
mod tests;

/// How long the streams have to open and then to deliver a primer. A local
/// store opens a stream in milliseconds; ten seconds means one will not.
const OPEN_DEADLINE: Duration = Duration::from_secs(10);

/// How long each primer is waited for before another is appended; 100 ms
/// is far above a local delivery. The streams are open before the first,
/// so each delivers it; the next primers are there in case one does not.
const PRIMER_WAIT: Duration = Duration::from_millis(100);

/// How long every stream has to deliver a measured event. Deliveries here
/// take microseconds to milliseconds; five seconds means one was lost.
const DELIVERY_DEADLINE: Duration = Duration::from_secs(5);

/// The samples of a live case, in nanoseconds from an append's return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Deliveries {
    /// One sample for each stream's delivery of each measured event.
    pub(crate) each: Vec<i64>,
    /// One sample for each measured event: its last delivery.
    pub(crate) last: Vec<i64>,
}

/// What a stream's reader reports, and when: that its query returned, an
/// event the stream yielded, or the error or end it yielded instead.
struct Arrival {
    stream: usize,
    what: Result<Yielded, String>,
    at: Instant,
}

/// What a stream yielded.
enum Yielded {
    /// The query returned: the stream's start is fixed.
    Opened,
    /// An event, by its sequence.
    Event(Seq),
}

/// Opens `streams` live streams from now on `store`, then appends
/// `warmup` and then `count` quotes, waiting `pause` before each append,
/// and measures each event's delivery on every stream; the warm-up
/// events are not counted. Fails at the first stream error, end of
/// stream, delivery out of order or twice, or delivery not made in time.
pub(crate) async fn measure_live<S: EventStore + 'static>(
    store: Arc<S>,
    streams: usize,
    warmup: usize,
    count: usize,
    pause: Duration,
) -> Result<Deliveries, BenchError> {
    let (sender, mut arrivals) = unbounded_channel();
    let readers: Vec<_> = (0..streams)
        .map(|stream| tokio::spawn(read(Arc::clone(&store), stream, sender.clone())))
        .collect();
    drop(sender);
    let measured = async {
        let opened = open(&*store, &mut arrivals, streams).await?;
        let mut deliveries = Deliveries {
            each: Vec::new(),
            last: Vec::new(),
        };
        for n in 0..warmup + count {
            tokio::time::sleep(pause).await;
            let samples = deliver(&*store, &mut arrivals, streams, opened, n).await?;
            if n >= warmup {
                deliveries
                    .last
                    .push(samples.iter().copied().max().unwrap_or(i64::MIN));
                deliveries.each.extend(samples);
            }
        }
        Ok(deliveries)
    }
    .await;
    for reader in readers {
        reader.abort();
    }
    measured
}

/// Reads stream `stream`, live from now on `store`, and sends each item
/// it yields, and its end, to `sender` with the time it was yielded.
async fn read<S: EventStore>(store: Arc<S>, stream: usize, sender: UnboundedSender<Arrival>) {
    let options = QueryOptions::default()
        .with_start(Start::Now)
        .with_delivery(Delivery::Live);
    let filter = Filter::default().with_namespace(NAMESPACE);
    let mut events = pin!(store.query_events(vec![filter], options).await);
    let opened = Arrival {
        stream,
        what: Ok(Yielded::Opened),
        at: Instant::now(),
    };
    if sender.send(opened).is_err() {
        return;
    }
    loop {
        let item = poll_fn(|context| events.as_mut().poll_next(context)).await;
        let at = Instant::now();
        let what = match item {
            Some(Ok(event)) => Ok(Yielded::Event(event.event.metadata.seq)),
            Some(Err(error)) => Err(format!("stream {stream} failed: {error}")),
            None => Err(format!("stream {stream} ended")),
        };
        let ended = what.is_err();
        if sender.send(Arrival { stream, what, at }).is_err() || ended {
            return;
        }
    }
}

/// The sequence of the event `arrival` reports, or why it reports none.
fn event_seq(arrival: Arrival) -> Result<Seq, BenchError> {
    match arrival.what.map_err(BenchError::new)? {
        Yielded::Event(seq) => Ok(seq),
        Yielded::Opened => Err(BenchError::new(format!(
            "stream {} opened twice",
            arrival.stream
        ))),
    }
}

/// Waits until the query of every one of `streams` has returned. Fails
/// when a stream yields anything first, since nothing has been appended.
async fn queried(
    arrivals: &mut UnboundedReceiver<Arrival>,
    streams: usize,
    deadline: Instant,
) -> Result<(), BenchError> {
    let mut opened = vec![false; streams];
    while !opened.iter().all(|&open| open) {
        let Some(arrival) = next_arrival(arrivals, deadline).await? else {
            return Err(BenchError::new(format!(
                "the live streams did not open within {OPEN_DEADLINE:?}"
            )));
        };
        let stream = arrival.stream;
        match arrival.what.map_err(BenchError::new)? {
            Yielded::Opened if !opened[stream] => opened[stream] = true,
            _ => {
                return Err(BenchError::new(format!(
                    "stream {stream} yielded before any append"
                )));
            }
        }
    }
    Ok(())
}

/// Waits until every one of `streams` is open, then appends primers until
/// each has delivered one, and returns the sequence of the last primer
/// appended.
async fn open<S: EventStore>(
    store: &S,
    arrivals: &mut UnboundedReceiver<Arrival>,
    streams: usize,
) -> Result<Seq, BenchError> {
    let deadline = Instant::now() + OPEN_DEADLINE;
    queried(arrivals, streams, deadline).await?;
    let mut opened = vec![false; streams];
    for n in 0.. {
        let last = store
            .add_event(primer(n))
            .await
            .map_err(|error| BenchError::new(format!("a primer's append failed: {error}")))?;
        let wait = Instant::now() + PRIMER_WAIT;
        while !opened.iter().all(|&open| open) {
            let Some(arrival) = next_arrival(arrivals, wait).await? else {
                break;
            };
            let stream = arrival.stream;
            event_seq(arrival)?;
            opened[stream] = true;
        }
        if opened.iter().all(|&open| open) {
            return Ok(last);
        }
        if Instant::now() >= deadline {
            return Err(BenchError::new(format!(
                "the live streams did not open within {OPEN_DEADLINE:?}"
            )));
        }
    }
    Err(BenchError::new("the primers ran out of numbers"))
}

/// Appends quote `n` and returns, for each of `streams`, the time from
/// the append's return to the event's arrival. Primers, which are at or
/// below `opened`, are passed over.
async fn deliver<S: EventStore>(
    store: &S,
    arrivals: &mut UnboundedReceiver<Arrival>,
    streams: usize,
    opened: Seq,
    n: usize,
) -> Result<Vec<i64>, BenchError> {
    let appended = store.add_event(quote(n)).await;
    let returned = Instant::now();
    let seq = appended.map_err(|error| BenchError::new(format!("an append failed: {error}")))?;
    let deadline = returned + DELIVERY_DEADLINE;
    let mut delivered = vec![false; streams];
    let mut samples = Vec::with_capacity(streams);
    while samples.len() < streams {
        let Some(arrival) = next_arrival(arrivals, deadline).await? else {
            return Err(BenchError::new(format!(
                "sequence {seq} was not delivered to every stream within {DELIVERY_DEADLINE:?}"
            )));
        };
        let (stream, at) = (arrival.stream, arrival.at);
        let got = event_seq(arrival)?;
        if got <= opened {
            continue;
        }
        if got != seq || delivered[stream] {
            return Err(BenchError::new(format!(
                "stream {stream} delivered sequence {got} while sequence {seq} was awaited"
            )));
        }
        delivered[stream] = true;
        samples.push(signed_nanos(returned, at));
    }
    Ok(samples)
}

/// The next arrival before `deadline`, or `None` when there is none by
/// then. Fails when every reader has stopped.
async fn next_arrival(
    arrivals: &mut UnboundedReceiver<Arrival>,
    deadline: Instant,
) -> Result<Option<Arrival>, BenchError> {
    match timeout_at(deadline.into(), arrivals.recv()).await {
        Ok(Some(arrival)) => Ok(Some(arrival)),
        Ok(None) => Err(BenchError::new("every live stream's reader stopped")),
        Err(_) => Ok(None),
    }
}
