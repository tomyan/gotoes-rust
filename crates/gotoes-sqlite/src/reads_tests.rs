//! The store's reads in SQL (slice SQ2): what each condition selects at
//! its edges, that the rows of several filters are merged with each event
//! once, and that metadata the store kept
//! in columns reads back through the store as appended. Not in Go, whose
//! memory store filters in memory; the rules are `gotoes::query_rules`'s,
//! and `MAPPING.md` Area Q states the reads.

use std::num::NonZeroU32;

use gotoes::{Delivery, ErasureConfig, EventParams, Filter, Origin, Owners, QueryOptions, Start};
use gotoes_testkit::ManualClock;
use time::macros::datetime;
use time::{Duration, OffsetDateTime, PrimitiveDateTime, UtcOffset};

use crate::fixture_tests::{Blocking, QuoteReceived, ids, next, quote, quote_received, seq};
use crate::{Error, SqliteStore};

const START: OffsetDateTime = datetime!(2027-03-03 12:00 UTC);

fn quote_for(id: &str, delivery: &str) -> EventParams<QuoteReceived> {
    EventParams::new("delivery", delivery, quote_received("acme", "12.50"))
        .with_namespace("quotes")
        .with_id(id)
}

fn delivery(id: &str) -> Filter {
    Filter::default().with_aggregate_ids([id])
}

fn latest(n: u32) -> QueryOptions {
    let n = NonZeroU32::new(n).expect("not 0");
    QueryOptions::default().with_start(Start::LatestN(n))
}

#[test]
fn given_overlapping_filters_when_the_latest_are_read_then_each_event_counts_once() {
    let store = SqliteStore::open_in_memory().expect("a store");
    for (id, on) in [
        ("q1", "delivery-1"),
        ("q2", "delivery-2"),
        ("q3", "delivery-1"),
    ] {
        store.add_event_now(quote_for(id, on)).expect("appended");
    }
    let filters = [delivery("delivery-1"), Filter::default()];

    let read = store.read_events(&filters, &latest(2)).expect("a read");

    assert_eq!(ids(&read), ["q2", "q3"]);
}

#[test]
fn given_overlapping_filters_when_read_from_the_beginning_then_each_event_once_in_order() {
    let store = SqliteStore::open_in_memory().expect("a store");
    for (id, on) in [
        ("q1", "delivery-1"),
        ("q2", "delivery-2"),
        ("q3", "delivery-1"),
    ] {
        store.add_event_now(quote_for(id, on)).expect("appended");
    }
    let filters = [
        delivery("delivery-2"),
        delivery("delivery-1"),
        Filter::default(),
    ];
    let limited = QueryOptions::default().with_limit(NonZeroU32::new(2).expect("not 0"));

    let all = store
        .read_events(&filters, &QueryOptions::default())
        .expect("a read");
    let first_two = store.read_events(&filters, &limited).expect("a read");

    assert_eq!(ids(&all), ["q1", "q2", "q3"]);
    assert_eq!(ids(&first_two), ["q1", "q2"]);
}

#[tokio::test]
async fn given_overlapping_filters_when_read_live_then_each_event_once_in_order() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store.start().expect("started");
    let filters = vec![delivery("delivery-1"), Filter::default()];
    let live = QueryOptions::default().with_delivery(Delivery::Live);
    let mut stream = gotoes::EventStore::query_events(&store, filters, live).await;
    for (id, on) in [
        ("q1", "delivery-1"),
        ("q2", "delivery-2"),
        ("q3", "delivery-1"),
    ] {
        store.add_event_now(quote_for(id, on)).expect("appended");
    }

    let mut read = Vec::new();
    for _ in 0..3 {
        read.push(next(&mut stream).await.expect("an event").event.metadata.id);
    }

    assert_eq!(read, ["q1", "q2", "q3"]);
}

#[test]
fn given_values_with_quotes_backslashes_and_nul_then_a_list_matches_only_them() {
    let store = SqliteStore::open_in_memory().expect("a store");
    let awkward = ["a\"b", "a\\b", "a\0b", "a", "\u{e9}"];
    for (n, owner) in awkward.iter().enumerate() {
        let params = quote(&format!("q{n}"), "acme").with_owner(*owner);
        store.add_event_now(params).expect("appended");
    }
    for (n, owner) in awkward.iter().enumerate() {
        let only = Filter::default().with_owners(Owners::Only(vec![(*owner).to_owned()]));
        let by_id = delivery("delivery-1").with_owners(Owners::Only(vec![(*owner).to_owned()]));

        let read = store
            .read_events(&[only], &QueryOptions::default())
            .expect("a read");
        let read_by_id = store
            .read_events(&[by_id], &QueryOptions::default())
            .expect("a read");

        assert_eq!(ids(&read), [format!("q{n}")], "owner {owner:?}");
        assert_eq!(ids(&read_by_id), [format!("q{n}")], "owner {owner:?}");
    }
}

#[test]
fn given_an_empty_list_of_owners_then_no_event_is_read() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store.add_event_now(quote("q1", "acme")).expect("appended");
    let none = Filter::default().with_owners(Owners::Only(Vec::new()));

    let read = store
        .read_events(&[none], &QueryOptions::default())
        .expect("a read");
    let latest = store.read_events(
        &[Filter::default().with_owners(Owners::Only(Vec::new()))],
        &latest(1),
    );

    assert_eq!(ids(&read), Vec::<String>::new());
    assert_eq!(latest.map(|events| ids(&events)), Ok(Vec::new()));
}

#[test]
fn given_an_expiry_at_the_clocks_time_then_hidden_and_one_nanosecond_later_shown() {
    let clock = ManualClock::new(START);
    let store = SqliteStore::with_clock(clock.clone());
    let expires =
        |id: &str, at: OffsetDateTime| quote(id, "acme").with_erasure(ErasureConfig::at(at));
    store
        .add_event_now(expires("at-now", START))
        .expect("appended");
    let nanosecond_later = (START + Duration::nanoseconds(1)).to_offset(offset(-3));
    store
        .add_event_now(expires("later", nanosecond_later))
        .expect("appended");

    let read = store
        .read_events(&[], &QueryOptions::default())
        .expect("a read");
    let newest = store.read_events(&[], &latest(2)).expect("a read");

    assert_eq!(ids(&read), ["later"]);
    assert_eq!(ids(&newest), ["later"]);
}

fn offset(hours: i8) -> UtcOffset {
    UtcOffset::from_hms(hours, 0, 0).expect("an offset")
}

#[test]
fn given_a_time_start_then_events_created_at_that_instant_in_any_offset_are_read() {
    let clock = ManualClock::new(START);
    let store = SqliteStore::with_clock(clock.clone());
    store
        .add_event_now(quote("before", "acme"))
        .expect("appended");
    clock.advance(std::time::Duration::from_nanos(1));
    store.add_event_now(quote("at", "acme")).expect("appended");
    let from = (START + Duration::nanoseconds(1)).to_offset(offset(5));

    let read = store
        .read_events(&[], &QueryOptions::default().with_start(Start::Time(from)))
        .expect("a read");

    assert_eq!(ids(&read), ["at"]);
}

#[test]
fn given_metadata_with_an_empty_agent_and_far_times_when_appended_then_read_back_as_appended() {
    let created = PrimitiveDateTime::MAX
        .assume_offset(UtcOffset::from_hms(-25, -59, -59).expect("an offset"));
    let store = SqliteStore::with_clock(ManualClock::new(created));
    let origin = Origin {
        actor: "carrier:acme".to_owned(),
        agent: Some(String::new()),
    };
    let year_before_1 = PrimitiveDateTime::MIN.assume_utc();
    let kept = quote("kept", "acme").with_origin(origin.clone());
    let expired = quote("expired", "acme").with_erasure(ErasureConfig::at(year_before_1));

    let added = store.add_batch_now([kept, expired]);

    assert_eq!(added, Ok(vec![seq(1), seq(2)]));
    let read = store.event_by_seq_now(seq(1)).expect("the event");
    assert_eq!(read.metadata.origin, origin);
    assert_eq!(read.metadata.created, created);
    assert_eq!(read.metadata.created.offset(), created.offset());
    assert_eq!(
        store.event_by_seq_now(seq(2)).err(),
        Some(Error::EventNotFound(gotoes::EventNotFound::new(seq(2))))
    );
    let erased = crate::erasure::erase_expired_at(&mut store.database(), created);
    assert_eq!(erased, Ok(1));
}

// Go: TestQueryBuilder_SingleFilter (`postgresstore/query_builder_test.go`):
// a filter of one aggregate ID reads that aggregate's event and no other.
#[test]
fn given_a_filter_of_one_aggregate_id_then_only_its_event_is_read() {
    let store = SqliteStore::open_in_memory().expect("a store");
    for (id, on) in [("q1", "a"), ("q2", "b"), ("q3", "c")] {
        store.add_event_now(quote_for(id, on)).expect("appended");
    }

    let read = store
        .read_events(&[delivery("a")], &QueryOptions::default())
        .expect("a read");

    assert_eq!(ids(&read), ["q1"]);
}

// Go: TestQueryBuilder_MultipleAggregateIDs (`postgresstore/query_builder_test.go`):
// a filter of two aggregate IDs reads the events of both and no other.
#[test]
fn given_a_filter_of_two_aggregate_ids_then_the_events_of_both_are_read() {
    let store = SqliteStore::open_in_memory().expect("a store");
    for (id, on) in [("q1", "id1"), ("q2", "id2"), ("q3", "id3"), ("q4", "id4")] {
        store.add_event_now(quote_for(id, on)).expect("appended");
    }
    let both = Filter::default().with_aggregate_ids(["id1", "id3"]);

    let read = store
        .read_events(&[both], &QueryOptions::default())
        .expect("a read");

    assert_eq!(ids(&read), ["q1", "q3"]);
}

fn picked_up(id: &str, owner: &str) -> EventParams<crate::fixture_tests::DeliveryStep> {
    EventParams::new(
        "delivery",
        "delivery-1",
        crate::fixture_tests::step("picked up"),
    )
    .with_namespace("quotes")
    .with_owner(owner)
    .with_id(id)
}

fn from_the_latest_quote() -> QueryOptions {
    QueryOptions::default().with_start(Start::LatestOfSchemaType("quote_received_v1".to_owned()))
}

#[test]
fn given_to_seq_below_the_newest_quote_then_the_boundary_is_the_newest_quote_within_it() {
    let store = SqliteStore::open_in_memory().expect("a store");
    store
        .add_event_now(picked_up("before", "carrier:acme"))
        .expect("appended");
    store
        .add_event_now(quote("boundary", "acme"))
        .expect("appended");
    let upper = store
        .add_event_now(picked_up("tail", "carrier:acme"))
        .expect("appended");
    store
        .add_event_now(quote("above", "acme"))
        .expect("appended");

    let read = store
        .read_events(&[], &from_the_latest_quote().with_to_seq(upper))
        .expect("a read");

    assert_eq!(ids(&read), ["boundary", "tail"]);
}

#[test]
fn given_a_newer_quote_of_another_owner_then_the_boundary_is_the_filtered_owners_quote() {
    let store = SqliteStore::open_in_memory().expect("a store");
    let quote_of = |id: &str, owner: &str| quote(id, "acme").with_owner(owner);
    store
        .add_event_now(picked_up("before", "carrier:acme"))
        .expect("appended");
    store
        .add_event_now(quote_of("boundary", "carrier:acme"))
        .expect("appended");
    store
        .add_event_now(picked_up("tail", "carrier:acme"))
        .expect("appended");
    store
        .add_event_now(quote_of("other", "carrier:swift"))
        .expect("appended");
    let acme = Filter::default().with_owners(Owners::Only(vec!["carrier:acme".to_owned()]));

    let read = store
        .read_events(&[acme], &from_the_latest_quote())
        .expect("a read");

    assert_eq!(ids(&read), ["boundary", "tail"]);
}

#[test]
fn given_a_limit_and_a_filter_that_leaves_out_the_first_events_then_the_limit_counts_its_events() {
    let store = SqliteStore::open_in_memory().expect("a store");
    for (id, on) in [
        ("q1", "delivery-2"),
        ("q2", "delivery-1"),
        ("q3", "delivery-1"),
    ] {
        store.add_event_now(quote_for(id, on)).expect("appended");
    }
    let options = QueryOptions::default().with_limit(NonZeroU32::new(2).expect("not 0"));

    let read = store
        .read_events(&[delivery("delivery-1")], &options)
        .expect("a read");

    assert_eq!(ids(&read), ["q2", "q3"]);
}

#[test]
fn given_a_time_start_and_a_limit_then_the_limit_counts_from_the_time() {
    let clock = ManualClock::new(START);
    let store = SqliteStore::with_clock(clock.clone());
    store
        .add_event_now(quote("before", "acme"))
        .expect("appended");
    clock.advance(std::time::Duration::from_secs(1));
    store.add_event_now(quote("at", "acme")).expect("appended");
    let options = QueryOptions::default()
        .with_start(Start::Time(START + Duration::seconds(1)))
        .with_limit(NonZeroU32::MIN);

    let read = store.read_events(&[], &options).expect("a read");

    assert_eq!(ids(&read), ["at"]);
}

#[test]
fn given_a_clock_west_of_utc_then_a_time_start_compares_instants() {
    let clock = ManualClock::new(START.to_offset(offset(-5)));
    let store = SqliteStore::with_clock(clock.clone());
    store
        .add_event_now(quote("before", "acme"))
        .expect("appended");
    clock.advance(std::time::Duration::from_nanos(1));
    store.add_event_now(quote("at", "acme")).expect("appended");

    let from = Start::Time(START + Duration::nanoseconds(1));
    let read = store
        .read_events(&[], &QueryOptions::default().with_start(from))
        .expect("a read");

    assert_eq!(ids(&read), ["at"]);
}

/// Appends the first event of a case, which the case's filter leaves out.
type LeftOut = fn(&SqliteStore);

/// For each filter field, its name, a filter of it, and the event it leaves
/// out.
fn filter_field_cases() -> [(&'static str, Filter, LeftOut); 4] {
    let acme = Owners::Only(vec!["carrier:acme".to_owned()]);
    [
        ("owners", Filter::default().with_owners(acme), |store| {
            let other = quote("q0", "swift").with_owner("carrier:swift");
            store.add_event_now(other).expect("appended");
        }),
        (
            "namespace",
            Filter::default().with_namespace("quotes"),
            |store| {
                let other = quote("q0", "acme").with_namespace("tracking");
                store.add_event_now(other).expect("appended");
            },
        ),
        (
            "aggregate type",
            Filter::default().with_aggregate_type("delivery"),
            |store| {
                let other = EventParams::new("depot", "depot-1", quote_received("acme", "1"));
                store
                    .add_event_now(other.with_namespace("quotes"))
                    .expect("appended");
            },
        ),
        (
            "schema types",
            Filter::default().with_schema_types(["quote_received_v1"]),
            |store| {
                let other = picked_up("q0", "carrier:acme");
                store.add_event_now(other).expect("appended");
            },
        ),
    ]
}

#[test]
fn given_a_limit_and_each_filter_field_leaving_out_the_first_event_then_the_limit_counts_its_events()
 {
    let options = QueryOptions::default().with_limit(NonZeroU32::new(2).expect("not 0"));
    for (field, filter, left_out) in filter_field_cases() {
        let store = SqliteStore::open_in_memory().expect("a store");
        left_out(&store);
        for id in ["q1", "q2"] {
            let quote = quote(id, "acme").with_owner("carrier:acme");
            store.add_event_now(quote).expect("appended");
        }

        let read = store.read_events(&[filter], &options).expect("a read");

        assert_eq!(ids(&read), ["q1", "q2"], "{field}");
    }
}
