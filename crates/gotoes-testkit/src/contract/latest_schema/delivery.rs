//! The cases where the filters do not accept the boundary event's schema
//! type: the boundary marks where the stream starts and is delivered only
//! if the filters accept it (founder decision 106). Go:
//! `runLatestSchemaDeliveryContract`
//! (`internal/testutil/from_latest_schema_type_delivery_contract.go`) at
//! `8fb72a1`.

use gotoes::{EventParams, Filter, Payload, Start};
use serde::Serialize;

use super::super::start_position::{from, live};
use super::super::support::{
    START_DEADLINE, append, caught_up, contract_event, named, next_ids, nothing_more, open,
    owned_by, read_ids, same_ids,
};
use crate::{ManualClock, StoreFactory};

pub(in crate::contract) async fn each_case<F: StoreFactory>(factory: &F) {
    requested_quote_not_delivered(factory).await;
    live_requested_quote_not_delivered(factory).await;
}

/// A carrier asked for a quote. Go: `QuoteRequestedEvent`.
#[derive(Debug, Clone, Default, Serialize)]
pub(in crate::contract) struct QuoteRequested {
    pub(in crate::contract) carrier: String,
}

impl Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

/// A carrier's quote was accepted. Go: `QuoteAcceptedEvent`.
#[derive(Debug, Clone, Default, Serialize)]
pub(in crate::contract) struct QuoteAccepted {
    pub(in crate::contract) carrier: String,
}

impl Payload for QuoteAccepted {
    const SCHEMA_TYPE: &'static str = "quote_accepted_v1";
}

/// An event of `scope-a` in `quotes`, aggregate `q`. Go's
/// `appendContractEvent(t, store, id, "scope-a", "quotes", "q", payload)`.
fn quote<P: Payload>(id: &str, payload: P) -> EventParams<P> {
    contract_event(id, "scope-a", "quotes", "q", payload)
}

fn accepted(id: &str, carrier: &str) -> EventParams<QuoteAccepted> {
    let carrier = carrier.to_owned();
    quote(id, QuoteAccepted { carrier })
}

/// A new store holding Go's `appendQuoteHistory`: an accepted quote, the
/// requested quote that is the boundary, and two later accepted quotes.
async fn quote_history<F: StoreFactory>(factory: &F) -> F::Store {
    let store = factory.store(ManualClock::default()).await;
    append(&store, accepted("accepted-before", "a")).await;
    let carrier = "a".to_owned();
    append(&store, quote("requested", QuoteRequested { carrier })).await;
    append(&store, accepted("accepted-1", "a")).await;
    append(&store, accepted("accepted-2", "b")).await;
    store
}

/// Go's `acceptedQuoteFilter`.
fn accepted_quotes() -> Vec<Filter> {
    vec![owned_by("scope-a").with_schema_types([QuoteAccepted::SCHEMA_TYPE])]
}

/// From the latest requested quote.
pub(super) fn from_the_latest_request() -> Start {
    Start::LatestOfSchemaType(QuoteRequested::SCHEMA_TYPE.to_owned())
}

// Go: "Given a filter for accepted quotes when queried from the latest
// requested quote then the requested quote is not delivered and the later
// accepted quotes are" (from_latest_schema_type_delivery_contract.go)
pub(in crate::contract) async fn requested_quote_not_delivered<F: StoreFactory>(factory: &F) {
    let name = "Given a filter for accepted quotes when queried from the latest requested quote then the requested quote is not delivered and the later accepted quotes are";
    named(name, async {
        let store = quote_history(factory).await;

        let options = from(from_the_latest_request());
        let read = read_ids(&store, accepted_quotes(), options).await;

        same_ids(&read, &["accepted-1", "accepted-2"], "the events read");
    })
    .await;
}

// Go: "Given a filter for accepted quotes when a live stream is opened from
// the latest requested quote then the requested quote is not delivered and
// the later and appended accepted quotes are"
// (from_latest_schema_type_delivery_contract.go)
pub(in crate::contract) async fn live_requested_quote_not_delivered<F: StoreFactory>(factory: &F) {
    let name = "Given a filter for accepted quotes when a live stream is opened from the latest requested quote then the requested quote is not delivered and the later and appended accepted quotes are";
    named(name, async {
        let store = quote_history(factory).await;
        caught_up(factory, &store).await;

        let options = live(from_the_latest_request());
        let mut events = open(&store, accepted_quotes(), options).await;
        append(&store, accepted("accepted-live", "a")).await;

        same_ids(
            &next_ids::<F::Store>(&mut events, 3, START_DEADLINE).await,
            &["accepted-1", "accepted-2", "accepted-live"],
            "the events delivered",
        );
        nothing_more::<F::Store>(&mut events, "only the three were delivered").await;
    })
    .await;
}
