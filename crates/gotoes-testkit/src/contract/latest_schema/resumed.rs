//! A query of two filters with different namespaces and schema types from
//! the latest event of a schema type: one boundary for the filter list
//! (founder decision 103), the boundary event delivered only if a filter
//! accepts it (founder decision 106), and a query of the same filters
//! after the start the stream reports delivering what the stream
//! delivered, historical and live; with no event of the type, the stream
//! starts at the first event and reports no start. Not in Go: Go's stores
//! report no start. The examples are `TIDY.md` "2026-12-23, slice R1"
//! item 1, "Still open".

use gotoes::{EventParams, EventStore, Filter, Payload, QueryOptions, QueryStart, Seq, Start};

use super::super::start_position::{from, live};
use super::super::support::{
    DEADLINE, Events, append, caught_up, contract_event, named, next_ids, nothing_more, open,
    read_ids, same, same_ids,
};
use super::delivery::{QuoteAccepted, QuoteRequested};
use crate::{ManualClock, StoreFactory};

pub(super) async fn each_case<F: StoreFactory>(factory: &F) {
    boundary_refused_by_every_filter(factory).await;
    boundary_accepted_by_a_filter(factory).await;
    no_boundary(factory).await;
}

/// A quote of `carrier`, whose namespace it is.
fn quote<P: Payload>(id: &str, carrier: &str, payload: P) -> EventParams<P> {
    contract_event(id, "quotes", carrier, "q", payload)
}

fn requested(id: &str, carrier: &str) -> EventParams<QuoteRequested> {
    let payload = QuoteRequested {
        carrier: carrier.to_owned(),
    };
    quote(id, carrier, payload)
}

fn accepted(id: &str, carrier: &str) -> EventParams<QuoteAccepted> {
    let payload = QuoteAccepted {
        carrier: carrier.to_owned(),
    };
    quote(id, carrier, payload)
}

/// `carrier_a`'s accepted quotes and `carrier_b`'s requested quotes.
fn two_carriers() -> Vec<Filter> {
    vec![
        Filter::default()
            .with_namespace("carrier_a")
            .with_schema_types([QuoteAccepted::SCHEMA_TYPE]),
        Filter::default()
            .with_namespace("carrier_b")
            .with_schema_types([QuoteRequested::SCHEMA_TYPE]),
    ]
}

fn from_the_latest_request() -> Start {
    Start::LatestOfSchemaType(QuoteRequested::SCHEMA_TYPE.to_owned())
}

/// The start a query of the two carriers' filters with `options` reports,
/// within [`DEADLINE`].
async fn start_of<S: EventStore>(store: &S, options: QueryOptions) -> Option<Seq> {
    let mut stream = store.query_events(two_carriers(), options).await;
    match tokio::time::timeout(DEADLINE, stream.start_after()).await {
        Ok(Ok(after)) => after,
        Ok(Err(error)) => panic!("the start refused: {error}"),
        Err(elapsed) => panic!("no start reported within {DEADLINE:?}: {elapsed}"),
    }
}

/// The start a client resumes from: after the start reported, or from the
/// first event when none is.
fn resumed(after: Option<Seq>) -> Start {
    after.map_or(Start::Beginning, Start::AfterSeq)
}

/// Checks the historical and then the live query of the two carriers'
/// filters from the latest requested quote ([`historical`], [`live_too`]).
async fn reproduced<F: StoreFactory>(
    factory: &F,
    store: &F::Store,
    expected: &[&str],
    start: Option<Seq>,
) {
    historical(store, expected, start).await;
    caught_up(factory, store).await;
    live_too::<F::Store>(store, expected, start).await;
}

/// Checks that a historical query of the two carriers' filters from the
/// latest requested quote reads `expected` and reports `start`, and that
/// a query after that start reads `expected` too.
async fn historical<S: EventStore>(store: &S, expected: &[&str], start: Option<Seq>) {
    let historical = from(from_the_latest_request());
    let read = read_ids(store, two_carriers(), historical.clone()).await;
    same_ids(&read, expected, "the events read");
    let after = start_of(store, historical).await;
    same(&after, &start, "the start reported");
    let again = read_ids(store, two_carriers(), from(resumed(after))).await;
    same_ids(&again, expected, "the events read after the start");
}

/// Checks that a live stream of the two carriers' filters from the latest
/// requested quote, kept, and one opened after the start a second live
/// stream reported (that stream dropped before its first event), with
/// three quotes appended between, both deliver `expected` and the two
/// appended quotes the filters accept, and nothing more.
async fn live_too<S: EventStore>(store: &S, expected: &[&str], start: Option<Seq>) {
    let mut kept = open(store, two_carriers(), live(from_the_latest_request())).await;
    let after = start_of(store, live(from_the_latest_request())).await;
    same(&after, &start, "the start a live stream reports");
    append_three_quotes(store).await;
    let mut wanted = expected.to_vec();
    wanted.extend(["b-requested-live", "a-accepted-live"]);
    let mut reopened = open(store, two_carriers(), live(resumed(after))).await;
    delivers_only::<S>(&mut kept, &wanted, "the kept stream").await;
    delivers_only::<S>(&mut reopened, &wanted, "the stream opened again").await;
}

/// Appends a quote no filter accepts, then one each filter accepts.
async fn append_three_quotes<S: EventStore>(store: &S) {
    append(store, accepted("b-accepted-live", "carrier_b")).await;
    append(store, requested("b-requested-live", "carrier_b")).await;
    append(store, accepted("a-accepted-live", "carrier_a")).await;
}

/// Checks that `events` delivers `wanted`, each within [`DEADLINE`], and
/// nothing more within the support's window; `what` names the stream.
async fn delivers_only<S: EventStore>(events: &mut Events<S>, wanted: &[&str], what: &str) {
    let delivered = next_ids::<S>(events, wanted.len(), DEADLINE).await;
    same_ids(&delivered, wanted, &format!("the events {what} delivered"));
    nothing_more::<S>(events, &format!("{what} delivered no more")).await;
}

/// One below `boundary`.
fn below(boundary: Seq) -> Option<Seq> {
    Seq::try_from(boundary.get() - 1).ok()
}

// New (founder decisions 103 and 106): the latest requested quote is
// `carrier_a`'s, which the first filter accepts only with its schema types
// left out and the second does not accept at all: it is the boundary and
// is not delivered; `carrier_b`'s older request, which the second filter
// accepts, is below it.
pub(in crate::contract) async fn boundary_refused_by_every_filter<F: StoreFactory>(factory: &F) {
    let name = "Given two carriers' filters and the latest requested quote refused by both when queried from it then it is not delivered and a query after the start reported reads the same";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, requested("b-requested-old", "carrier_b")).await;
        append(&store, accepted("a-accepted-old", "carrier_a")).await;
        let boundary = append(&store, requested("a-requested", "carrier_a")).await;
        append(&store, accepted("b-accepted", "carrier_b")).await;
        append(&store, accepted("a-accepted", "carrier_a")).await;

        reproduced(factory, &store, &["a-accepted"], below(boundary)).await;
    })
    .await;
}

// New (founder decisions 103 and 106): the latest requested quote is
// `carrier_b`'s, which the second filter accepts: it is the boundary and
// is delivered; `carrier_a`'s older request is below it.
pub(in crate::contract) async fn boundary_accepted_by_a_filter<F: StoreFactory>(factory: &F) {
    let name = "Given two carriers' filters and the latest requested quote accepted by one when queried from it then it is delivered and a query after the start reported reads the same";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, accepted("a-accepted-old", "carrier_a")).await;
        append(&store, requested("a-requested-old", "carrier_a")).await;
        let boundary = append(&store, requested("b-requested", "carrier_b")).await;
        append(&store, accepted("a-accepted", "carrier_a")).await;

        let expected = ["b-requested", "a-accepted"];
        reproduced(factory, &store, &expected, below(boundary)).await;
    })
    .await;
}

// New (founder decision 103): no requested quote, so no boundary: the
// stream starts at the first event and reports no start.
pub(in crate::contract) async fn no_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given two carriers' filters and no requested quote when queried from the latest requested quote then the stream starts at the first event and reports no start";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        append(&store, accepted("a-accepted-1", "carrier_a")).await;
        append(&store, accepted("b-accepted", "carrier_b")).await;
        append(&store, accepted("a-accepted-2", "carrier_a")).await;

        let expected = ["a-accepted-1", "a-accepted-2"];
        reproduced(factory, &store, &expected, None).await;
    })
    .await;
}
