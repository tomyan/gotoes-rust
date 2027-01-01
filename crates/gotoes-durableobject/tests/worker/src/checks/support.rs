//! What the checks share: the payloads, the comparisons, the reads of a
//! query with a deadline on each poll, and the object's own SQL.

use std::fmt::Debug;
use std::future::Future;
use std::pin::pin;
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::future::{Either, select};
use gotoes::{
    Clock, Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq,
};
use gotoes_durableobject::{DurableObjectStore, WorkersClock};
use worker::{SqlStorageValue, State};

/// What a check answers: what it saw, or the first thing that was not as
/// expected.
pub(crate) type Outcome = Result<String, String>;

/// How long one poll of a store's stream may take. The store's reads are
/// synchronous SQL in this isolate, and each of its futures and stream
/// polls completes the first time it is polled when there is something to
/// give (`gotoes-durableobject/src/traits.rs`, the module's documentation),
/// so a poll that has not answered in a second will not answer; a live
/// stream waiting for an append that is not coming is the one poll meant
/// to reach this.
pub(crate) const POLL_DEADLINE: Duration = Duration::from_secs(1);

/// A carrier's quote for a delivery.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct QuoteReceived {
    pub(crate) carrier: String,
    pub(crate) price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A request for quotes for a delivery.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct QuoteRequested {
    pub(crate) weight_grams: u32,
}

impl Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

/// `carrier`'s quote of `price` for the delivery `delivery`, with the
/// event ID `id`.
pub(crate) fn quote(
    delivery: &str,
    id: &str,
    carrier: &str,
    price: &str,
) -> EventParams<QuoteReceived> {
    let quote = QuoteReceived {
        carrier: carrier.to_owned(),
        price: price.to_owned(),
    };
    EventParams::new("delivery", delivery, quote).with_id(id)
}

/// A request for quotes for the delivery `delivery`, with the event ID
/// `id`.
pub(crate) fn request(delivery: &str, id: &str) -> EventParams<QuoteRequested> {
    EventParams::new("delivery", delivery, QuoteRequested { weight_grams: 1200 }).with_id(id)
}

/// `Ok` when `got` is `want`, else the failure naming `what`.
pub(crate) fn same<T: PartialEq + Debug>(got: T, want: T, what: &str) -> Result<(), String> {
    match (got, want) {
        (got, want) if got == want => Ok(()),
        (got, want) => Err(format!("{what}: got {got:?}, expected {want:?}")),
    }
}

/// `Ok` when `holds`, else the failure `what`.
pub(crate) fn ensure(holds: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(what()) }
}

/// The sequence `value`.
pub(crate) fn seq(value: i64) -> Result<Seq, String> {
    Seq::try_from(value).map_err(|error| format!("{value} is not a sequence: {error}"))
}

/// Appends `params`, and returns its sequence as an integer.
pub(crate) async fn add<P: Payload + Send + 'static>(
    store: &DurableObjectStore,
    params: EventParams<P>,
) -> Result<i64, String> {
    let id = params.id.clone().unwrap_or_default();
    store
        .add_event(params)
        .await
        .map(Seq::get)
        .map_err(|error| format!("the append of {id}: {error:?}"))
}

/// Appends `batch`, and returns its sequences as integers.
pub(crate) async fn add_batch(
    store: &DurableObjectStore,
    batch: EventBatch,
) -> Result<Vec<i64>, String> {
    store
        .add_event_batch(batch)
        .await
        .map(|seqs| numbers(&seqs))
        .map_err(|error| format!("the batch: {error:?}"))
}

/// The event stored at `value`.
pub(crate) async fn get(store: &DurableObjectStore, value: i64) -> Result<Event, String> {
    store
        .event_by_seq(seq(value)?)
        .await
        .map_err(|error| format!("event_by_seq({value}): {error:?}"))
}

/// The sequences of `seqs`, as integers.
pub(crate) fn numbers(seqs: &[Seq]) -> Vec<i64> {
    seqs.iter().copied().map(Seq::get).collect()
}

/// `future`'s output, or the failure `what` when it has not completed
/// within [`POLL_DEADLINE`].
pub(crate) async fn within<F: Future>(future: F, what: &str) -> Result<F::Output, String> {
    let deadline = WorkersClock.sleep(POLL_DEADLINE);
    match select(pin!(future), pin!(deadline)).await {
        Either::Left((output, _)) => Ok(output),
        Either::Right(((), _)) => Err(format!("{what}: no answer within {POLL_DEADLINE:?}")),
    }
}

/// The sequences of the events a historical query of `filters` and
/// `options` gives, in order, after which its stream must end.
pub(crate) async fn read(
    store: &DurableObjectStore,
    filters: Vec<Filter>,
    options: QueryOptions,
) -> Result<Vec<i64>, String> {
    let mut stream = store.query_events(filters, options).await;
    let mut seqs = Vec::new();
    while let Some(item) = within(stream.next(), "a historical read").await? {
        let item = item.map_err(|error| format!("a historical read failed: {error:?}"))?;
        seqs.push(item.event.metadata.seq.get());
    }
    Ok(seqs)
}

/// The rows of `sql` with `bindings`, run on the object's own SQL storage,
/// as the application's own statements run beside the store's.
pub(crate) fn sql(
    state: &State,
    sql: &str,
    bindings: Vec<SqlStorageValue>,
) -> Result<Vec<Vec<SqlStorageValue>>, String> {
    let cursor = state
        .storage()
        .sql()
        .exec(sql, bindings)
        .map_err(|error| format!("{sql}: {error}"))?;
    cursor
        .raw()
        .map(|row| row.map_err(|error| format!("{sql}: {error}")))
        .collect()
}

/// The alarm of the object's storage, in milliseconds since 1970.
pub(crate) async fn alarm(state: &State) -> Result<Option<i64>, String> {
    state
        .storage()
        .get_alarm()
        .await
        .map_err(|error| format!("getAlarm: {error}"))
}
