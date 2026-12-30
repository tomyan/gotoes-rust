//! A resume of a stream from the latest event of a schema type over two
//! filters: from the id of any event it delivered, the resumed stream
//! delivers the same later events (founder decisions 103 and 106). Ported
//! from Go's `sse/handler_resume_latest_schema_test.go` (`dba19de`, merged
//! as `8fb72a1`), with a quote requested as the boundary type and a quote
//! accepted in place of Go's test event. Go sets the start in the
//! handler's configuration; here the query names it.

use gotoes::{EventParams, EventStore, Filter, Owners, Seq};
use serde::Serialize;

use super::super::authorised_support_tests::{FeedOrigin, Granting, OwnScope, authorised_router};
use super::support_tests::{Opened, Spy, Spying, stream_as};

/// A quote requested from a carrier: the boundary type.
#[derive(Serialize)]
struct QuoteRequested {
    carrier: &'static str,
}

impl gotoes::Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

/// A quote accepted from a carrier, named by `id`.
#[derive(Serialize)]
struct QuoteAccepted {
    id: &'static str,
}

impl gotoes::Payload for QuoteAccepted {
    const SCHEMA_TYPE: &'static str = "quote_accepted_v1";
}

/// The query of every connection: from the latest quote requested.
const QUERY: &str = r#"{"options": {"from_latest_schema_type": "quote_requested_v1"}}"#;

/// Appends a quote requested of `owner`, and returns its sequence.
async fn requested(store: &Spy, owner: &str, carrier: &'static str) -> Seq {
    let params = EventParams::new("quote", carrier, QuoteRequested { carrier }).with_owner(owner);
    store.store().add_event(params).await.expect("appended")
}

/// Appends a quote accepted of `owner`, and returns its sequence.
async fn accepted(store: &Spy, owner: &str, id: &'static str) -> Seq {
    let params = EventParams::new("quote", id, QuoteAccepted { id }).with_owner(owner);
    store.store().add_event(params).await.expect("appended")
}

/// The events of Go's test: `carrier_a`'s latest quote requested below
/// `carrier_b`'s, an event of `carrier_b`'s between them. Returns the
/// boundary, the first accepted event after it, and the last event.
async fn quotes(store: &Spy) -> (Seq, Seq, Seq) {
    requested(store, "carrier_a", "a").await;
    accepted(store, "carrier_b", "b-before").await;
    accepted(store, "carrier_a", "a-tail").await;
    let boundary = requested(store, "carrier_b", "b").await;
    let first_accepted = accepted(store, "carrier_b", "b-tail").await;
    accepted(store, "carrier_a", "a-later").await;
    let last = accepted(store, "carrier_b", "b-final").await;
    (boundary, first_accepted, last)
}

/// One filter per owner, each limited to `schema_types` when not empty.
/// Go: `twoOwnerGrant`.
fn two_owner_grant(schema_types: &[&str]) -> Vec<Filter> {
    let schema_types: Vec<String> = schema_types.iter().map(|&held| held.to_owned()).collect();
    ["carrier_a", "carrier_b"]
        .map(|owner| {
            Filter::default()
                .with_owners(Owners::Only(vec![owner.to_owned()]))
                .with_schema_types(schema_types.clone())
        })
        .to_vec()
}

/// The id of each event frame up to the one of sequence `last`, in order,
/// after the start frame, which must be `id: <start>`; heartbeats are
/// passed over. Each frame is read within `FRAME_DEADLINE`, which fails
/// the test. Go: `readFrameIDsThrough`.
async fn ids_through(opened: &mut Opened, start: i64, last: Seq) -> Vec<i64> {
    let first = opened.frame_past_heartbeats().await;
    assert_eq!(first, Some(format!("id: {start}\n\n")), "the start frame");
    let mut ids = Vec::new();
    while ids.last() != Some(&last.get()) {
        let frame = opened.frame_past_heartbeats().await;
        let frame = frame.unwrap_or_else(|| panic!("the stream ended; ids read: {ids:?}"));
        let id = frame
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("id: "))
            .and_then(|id| id.parse().ok())
            .unwrap_or_else(|| panic!("frame has no id: {frame:?}; ids read: {ids:?}"));
        ids.push(id);
    }
    ids
}

// Go: TestHandler_GivenAFromLatestSchemaTypeStreamOverTwoFilters_WhenSubscriberResumesAfterADeliveredEvent_ThenTheResumedStreamDeliversTheSameLaterEvents
#[tokio::test]
async fn given_a_from_latest_schema_type_stream_over_two_filters_when_the_subscriber_resumes_after_a_delivered_event_then_the_resumed_stream_delivers_the_same_later_events()
 {
    // The grant accepting the boundary type starts the stream with the
    // boundary; the one without it, with the first accepted event after.
    let grants: [(&str, &[&str], bool); 2] = [
        ("grant accepting the boundary type", &[], true),
        (
            "grant without the boundary type",
            &["quote_accepted_v1"],
            false,
        ),
    ];
    for (name, schema_types, starts_at_boundary) in grants {
        // The index in the original stream of the event each cut follows.
        for cut in [0, 1] {
            resumes_after(name, schema_types, starts_at_boundary, cut).await;
        }
    }
}

/// One case of the test above: the stream under the grant of
/// `schema_types`, read in full, then resumed after its event at index
/// `cut`.
async fn resumes_after(name: &str, schema_types: &[&str], starts_at_boundary: bool, cut: usize) {
    let store = Spy::started();
    let (boundary, first_accepted, last) = quotes(&store).await;
    let router = authorised_router(
        &store,
        Granting(two_owner_grant(schema_types)),
        OwnScope,
        FeedOrigin,
    );
    let want_first = if starts_at_boundary {
        boundary
    } else {
        first_accepted
    };
    let original = read_through(&router, None, boundary.get() - 1, last).await;
    assert_eq!(original[0], want_first.get(), "{name}: {original:?}");

    let after = original[cut];
    let resumed = read_through(&router, Some(after), after, last).await;
    assert_eq!(
        resumed,
        original[cut + 1..],
        "{name}, cut {cut}: {original:?}"
    );
}

/// The ids [`ids_through`] reads from a stream of [`QUERY`] as
/// `carrier_a`, resumed after `last_event_id` when given.
async fn read_through(
    router: &axum::Router,
    last_event_id: Option<i64>,
    start: i64,
    last: Seq,
) -> Vec<i64> {
    let header = last_event_id.map(|id| id.to_string());
    let mut opened = stream_as(router, QUERY, header.as_deref(), Some("carrier_a")).await;
    ids_through(&mut opened, start, last).await
}
