//! The behind-consumer contract. Go: `RunBehindConsumerContract`
//! (`internal/testutil/behind_consumer_contract.go`).

use std::time::Duration;

use gotoes::{EventBatch, EventParams, EventStore, Seq, Start};

use super::start_position::live;
use super::support::{DEADLINE, Events, Tail, named, next_seqs, open, ordering, same};
use crate::{Buffer, ManualClock, StoreFactory};

/// The bound of its buffer of recent events that a store with a buffer is
/// built with for [`assert_behind_consumer`]: about 64 of the suite's
/// 1 KiB payloads fit in it, so after 300 appends a stream that has not
/// read is below the buffer's oldest entry. Go:
/// `testutil.BehindConsumerBoundBytes`.
pub const BEHIND_CONSUMER_BOUND_BYTES: usize = 64 * 1024;

/// Go's `behindPayloadBytes`, `behindAppends`, `behindBufferedEvents` and
/// `behindBatchSize`.
const PAYLOAD_BYTES: usize = 1024;
const APPENDS: usize = 300;
const BUFFERED_EVENTS: usize = BEHIND_CONSUMER_BOUND_BYTES / PAYLOAD_BYTES;
const BATCH_SIZE: usize = 50;

/// How many events the catching-up case reads while it appends, and in
/// all: six rounds of a quarter of the buffer (16), and Go's 300 appends
/// and six rounds of a whole buffer (64).
const READ_WHILE_APPENDING: usize = 96;
const CAUGHT_UP_EVENTS: usize = 684;

/// How often the suite asks a store with a buffer what it holds while it
/// waits for it: Go's 10 ms.
const BUFFER_POLL: Duration = Duration::from_millis(10);

/// Runs every case of Go's behind-consumer contract on stores from
/// `factory`: a live stream whose position is below what the store's
/// buffer holds delivers every event once, in sequence order. Go:
/// `testutil.RunBehindConsumerContract`. A store with a buffer
/// (one whose [`StoreFactory::buffer`] does not say
/// [`Buffer::Unbuffered`]) is to be built with a bound of
/// [`BEHIND_CONSUMER_BOUND_BYTES`]; on a store without one the same cases
/// pin the same delivery.
///
/// # Panics
///
/// When a store breaks a case; the case's name is written to standard
/// error.
pub async fn assert_behind_consumer<F: StoreFactory>(factory: &F) {
    stopped_reading(factory).await;
    catching_up_while_evicted(factory).await;
    since_below_the_buffer(factory).await;
    since_at_the_boundary(factory).await;
}

/// Go's `appendBehind`: `count` events of about 1 KiB named `prefix-0`,
/// `prefix-1`, ..., in batches of 50.
async fn append_behind<S: EventStore>(store: &S, prefix: &str, count: usize) -> Vec<Seq> {
    let ids: Vec<String> = (0..count)
        .map(|index| format!("{prefix}-{index}"))
        .collect();
    let mut seqs = Vec::with_capacity(count);
    for chunk in ids.chunks(BATCH_SIZE) {
        let batch: EventBatch = chunk.iter().map(|id| behind(id)).collect();
        let appended = store
            .add_event_batch(batch)
            .await
            .unwrap_or_else(|error| panic!("appending {prefix}: {error}"));
        seqs.extend(appended);
    }
    seqs
}

/// Go's `behindParams`.
fn behind(id: &str) -> EventParams<Tail> {
    let mut params = ordering(id, "a");
    params.payload = Tail {
        value: "x".repeat(PAYLOAD_BYTES),
    };
    params
}

/// What `factory` says `store`'s buffer holds, within [`DEADLINE`].
async fn buffer<F: StoreFactory>(factory: &F, store: &F::Store) -> Buffer {
    tokio::time::timeout(DEADLINE, factory.buffer(store))
        .await
        .unwrap_or_else(|_| {
            panic!("the factory did not say what the buffer holds within {DEADLINE:?}")
        })
}

/// Go's `requireBufferedTo`: waits until the buffer holds `last`, and
/// gives what it then holds, which the checks of its eviction read.
async fn buffered_to<F: StoreFactory>(factory: &F, store: &F::Store, last: Seq) -> Buffer {
    let waited = tokio::time::timeout(DEADLINE, async {
        loop {
            match buffer(factory, store).await {
                Buffer::Holding(held) if *held.end() >= last => return Buffer::Holding(held),
                Buffer::Empty | Buffer::Holding(_) => tokio::time::sleep(BUFFER_POLL).await,
                Buffer::Unbuffered => return Buffer::Unbuffered,
            }
        }
    });
    waited
        .await
        .unwrap_or_else(|_| panic!("the buffer never reached sequence {last}"))
}

/// Go's `requireFallenBehind`: the oldest entry of the buffer `held` is
/// above `seq`.
fn fallen_behind(held: &Buffer, seq: Seq) {
    match held {
        Buffer::Unbuffered => {}
        Buffer::Holding(held) if *held.start() > seq => {}
        held => panic!("the buffer still holds {seq}: {held:?}"),
    }
}

/// A store holding `APPENDS` events, buffered and evicted below the first.
async fn behind_store<F: StoreFactory>(factory: &F) -> (F::Store, Vec<Seq>, Buffer) {
    let store = factory.store(ManualClock::default()).await;
    let seqs = append_behind(&store, "behind", APPENDS).await;
    let held = buffered_to(factory, &store, seqs[seqs.len() - 1]).await;
    (store, seqs, held)
}

/// Appends `APPENDS` events, waits until they are buffered, and checks the
/// first has been evicted.
async fn fall_behind<F: StoreFactory>(factory: &F, store: &F::Store) -> Vec<Seq> {
    let seqs = append_behind(store, "behind", APPENDS).await;
    let held = buffered_to(factory, store, seqs[seqs.len() - 1]).await;
    fallen_behind(&held, seqs[0]);
    seqs
}

/// One round of reading a quarter of the buffer and appending a whole one.
async fn read_and_append<S: EventStore>(
    store: &S,
    events: &mut Events<S>,
    round: usize,
    (delivered, seqs): (&mut Vec<Seq>, &mut Vec<Seq>),
) {
    delivered.extend(next_seqs::<S>(events, BUFFERED_EVENTS / 4).await);
    seqs.extend(append_behind(store, &format!("more-{round}"), BUFFERED_EVENTS).await);
}

/// Appends one event named `prefix-0` and reads it from `events`.
async fn append_and_read<S: EventStore>(store: &S, events: &mut Events<S>, prefix: &str) {
    let seqs = append_behind(store, prefix, 1).await;
    expect_seqs::<S>(events, &seqs).await;
}

async fn expect_seqs<S: EventStore>(events: &mut Events<S>, seqs: &[Seq]) {
    same(
        next_seqs::<S>(events, seqs.len()).await.as_slice(),
        seqs,
        "the sequences delivered",
    );
}

pub(super) async fn stopped_reading<F: StoreFactory>(factory: &F) {
    let name = "Given a live stream that stopped reading while more than the bound was appended, when it reads again, then it delivers every event once in sequence order and the next append after them";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
        append_and_read(&store, &mut events, "first").await;

        let seqs = fall_behind(factory, &store).await;

        expect_seqs::<F::Store>(&mut events, &seqs).await;
        append_and_read(&store, &mut events, "after").await;
    })
    .await;
}

pub(super) async fn catching_up_while_evicted<F: StoreFactory>(factory: &F) {
    let name = "Given a live stream catching up from below the buffer, when more is appended and evicted while it reads, then it delivers every event once in sequence order";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let mut events = open(&store, Vec::new(), live(Start::Beginning)).await;
        let mut seqs = fall_behind(factory, &store).await;

        let mut delivered = Vec::new();
        for round in 0..6 {
            read_and_append::<F::Store>(&store, &mut events, round, (&mut delivered, &mut seqs))
                .await;
        }
        same(
            &delivered.len(),
            &READ_WHILE_APPENDING,
            "the events read while appending",
        );
        delivered.extend(next_seqs::<F::Store>(&mut events, seqs.len() - delivered.len()).await);
        same(
            &delivered.len(),
            &CAUGHT_UP_EVENTS,
            "the events read in all",
        );

        same(&delivered, &seqs, "the sequences delivered");
    })
    .await;
}

pub(super) async fn since_below_the_buffer<F: StoreFactory>(factory: &F) {
    let name = "Given SinceSequence below the buffer's oldest entry, when a live stream opens, then it delivers every later event once in sequence order";
    named(name, async {
        let (store, seqs, held) = behind_store(factory).await;
        fallen_behind(&held, seqs[10]);
        let mut events = open(&store, Vec::new(), live(Start::AfterSeq(seqs[9]))).await;

        expect_seqs::<F::Store>(&mut events, &seqs[10..]).await;
        append_and_read(&store, &mut events, "after").await;
    })
    .await;
}

pub(super) async fn since_at_the_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given SinceSequence at the boundary between the table range and the buffer, when a live stream opens, then it delivers every later event once in sequence order";
    named(name, async {
        let (store, seqs, held) = behind_store(factory).await;
        let oldest = boundary(&held, &seqs);
        let mut streams = Vec::new();
        for offset in [2, 1, 0] {
            let since = Seq::try_from(oldest.get() - offset).expect("a sequence above the third");
            streams.push((
                since,
                open(&store, Vec::new(), live(Start::AfterSeq(since))).await,
            ));
        }
        let after = append_behind(&store, "after", 1).await;

        for (since, events) in &mut streams {
            let mut want: Vec<Seq> = seqs.iter().copied().filter(|seq| seq > since).collect();
            want.extend(&after);
            expect_seqs::<F::Store>(events, &want).await;
        }
    })
    .await;
}

/// Go's `boundarySequence`: the buffer's oldest entry, or the middle of
/// `seqs` for a store with no buffer.
fn boundary(held: &Buffer, seqs: &[Seq]) -> Seq {
    let oldest = match held {
        Buffer::Unbuffered => return seqs[seqs.len() / 2],
        Buffer::Holding(held) => *held.start(),
        Buffer::Empty => panic!("the buffer holds nothing"),
    };
    assert!(
        oldest > seqs[2],
        "the bound did not evict: the buffer starts at {oldest}"
    );
    oldest
}
