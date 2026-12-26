//! Appends of one event: what is stored, the defaults applied, and the
//! sequences assigned.

use gotoes::{
    ErasureConfig, EventParams, Filter, Origin, PrepareCause, QueryOptions, StoreError,
    StoreErrorKind,
};
use time::{Duration, OffsetDateTime};

use crate::fixture_tests::{Blocking, scope};
use crate::fixture_tests::{all_events, quote, quote_received, seq, stored_ids};
use crate::{Error, SqliteStore};

// Go: TestSqliteStore_BasicOperations (memorystore/store_test.go)
#[test]
fn given_an_event_when_appended_then_it_takes_sequence_1_and_reads_back() {
    let store = SqliteStore::open_in_memory().expect("a store opens");

    let first = store
        .add_event_now(
            EventParams::new("delivery", "delivery-1", quote_received("acme", "12.50"))
                .with_namespace("quotes"),
        )
        .expect("appended");

    assert_eq!(first, seq(1));
    let quotes = Filter::default().with_namespace("quotes");
    let events = store
        .read_events(&[quotes], &QueryOptions::default())
        .expect("read");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].metadata.seq, seq(1));
    assert_eq!(events[0].metadata.schema_type, "quote_received_v1");
    assert_eq!(
        events[0].data.get(),
        r#"{"carrier":"acme","price":"12.50"}"#
    );
}

// Go: TestSqliteStore_Idempotency (memorystore/store_test.go)
#[test]
fn given_an_event_with_an_id_when_appended_twice_then_the_second_reports_the_first_sequence() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));

    let retry = store.add_event_now(quote("quote-1", "acme"));

    assert_eq!(
        retry,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            Some(seq(1))
        )))
    );
}

#[test]
fn given_events_appended_one_by_one_then_each_takes_the_next_sequence() {
    let store = SqliteStore::open_in_memory().expect("a store opens");

    let seqs: Vec<_> = ["a", "b", "c"]
        .into_iter()
        .map(|id| store.add_event_now(quote(id, "acme")).expect("appended"))
        .collect();

    assert_eq!(seqs, [seq(1), seq(2), seq(3)]);
    assert_eq!(stored_ids(&store), ["a", "b", "c"]);
}

#[test]
fn given_parameters_without_owner_namespace_or_id_when_appended_then_the_defaults_are_stored() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let before = OffsetDateTime::now_utc();

    store
        .add_event_now(EventParams::new(
            "delivery",
            "delivery-1",
            quote_received("acme", "12.50"),
        ))
        .expect("appended");

    let after = OffsetDateTime::now_utc();
    let metadata = &all_events(&store)[0].metadata;
    let key = (
        metadata.owner.as_str(),
        metadata.namespace.as_str(),
        metadata.aggregate_type.as_str(),
        metadata.aggregate_id.as_str(),
    );
    assert_eq!(key, ("default", "default", "delivery", "delivery-1"));
    assert_eq!(metadata.id.len(), 26, "a ULID: {}", metadata.id);
    assert!((before..=after).contains(&metadata.created));
    assert_eq!(metadata.created.offset(), time::UtcOffset::UTC);
    assert_eq!(
        (&metadata.erasure, &metadata.origin),
        (&None, &Origin::default())
    );
}

#[test]
fn given_parameters_with_every_field_when_appended_then_each_is_stored() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let expires_at = OffsetDateTime::now_utc() + Duration::hours(1);
    let origin = Origin::new("carrier:acme").with_agent("gateway:edi");

    store
        .add_event_now(
            quote("quote-1", "acme")
                .with_owner("team:demo")
                .with_erasure(ErasureConfig::at(expires_at))
                .with_origin(origin.clone()),
        )
        .expect("appended");

    let metadata = &all_events(&store)[0].metadata;
    assert_eq!(metadata.owner, "team:demo");
    assert_eq!(metadata.namespace, "quotes");
    assert_eq!(metadata.id, "quote-1");
    assert_eq!(metadata.erasure, Some(ErasureConfig::at(expires_at)));
    assert_eq!(metadata.origin, origin);
}

#[test]
fn given_an_erasure_without_an_expiry_when_appended_then_no_erasure_is_stored() {
    let store = SqliteStore::open_in_memory().expect("a store opens");

    store
        .add_event_now(quote("quote-1", "acme").with_erasure(ErasureConfig::default()))
        .expect("appended");

    assert_eq!(all_events(&store)[0].metadata.erasure, None);
}

#[test]
fn given_a_refused_event_when_appended_then_the_preparation_error_is_returned_and_nothing_is_stored()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");

    let refused = store
        .add_event_now(EventParams::new(
            "delivery",
            "",
            quote_received("acme", "12.50"),
        ))
        .expect_err("refused");

    let Error::Prepare(prepare) = &refused else {
        panic!("not a preparation error: {refused:?}");
    };
    assert_eq!(prepare.position(), 0);
    assert_eq!(prepare.cause(), &PrepareCause::AggregateIdRequired);
    assert_eq!(
        refused.to_string(),
        "prepare event 0: aggregate ID is required"
    );
    assert!(stored_ids(&store).is_empty());
    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
}

#[test]
fn given_the_highest_sequence_assigned_when_an_event_is_appended_then_it_is_refused_and_nothing_is_stored()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    crate::fixture_tests::set_highest(&store, i64::MAX);

    let refused = store.add_event_now(quote("quote-1", "acme"));

    assert_eq!(refused, Err(Error::SequencesExhausted));
    assert_eq!(refused.expect_err("refused").kind(), StoreErrorKind::Other);
    assert!(stored_ids(&store).is_empty());
}

#[test]
fn given_one_sequence_left_when_a_batch_of_two_is_appended_then_it_is_refused_and_nothing_is_stored()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    crate::fixture_tests::set_highest(&store, i64::MAX - 1);

    let refused = store.add_batch_now([quote("a", "acme"), quote("b", "acme")]);

    assert_eq!(refused, Err(Error::SequencesExhausted));
    assert!(stored_ids(&store).is_empty());
    assert_eq!(store.add_event_now(quote("a", "acme")), Ok(seq(i64::MAX)));
}

#[test]
fn given_events_erased_when_another_is_appended_then_its_sequence_follows_the_highest_assigned() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    store.add_event_now(quote("a", "acme")).expect("appended");
    store.add_event_now(quote("b", "acme")).expect("appended");
    store.erase_now(&scope("default", "quotes", "delivery", "delivery-1"));

    assert_eq!(store.add_event_now(quote("c", "acme")), Ok(seq(3)));
}

#[test]
fn given_a_clone_of_a_store_when_one_appends_then_the_other_reads_the_event() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let other = store.clone();

    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");

    assert_eq!(stored_ids(&other), ["quote-1"]);
    assert_eq!(
        format!("{other:?}"),
        "SqliteStore { .. }",
        "Debug writes the type's name only"
    );
}

#[test]
fn given_a_default_store_then_it_is_empty_and_appends_from_sequence_1() {
    let store: SqliteStore = SqliteStore::open_in_memory().expect("a store opens");

    assert!(all_events(&store).is_empty());
    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
}

/// A payload that cannot be encoded: JSON object keys must be strings.
#[derive(serde::Serialize)]
struct Unencodable {
    prices: std::collections::BTreeMap<(u8, u8), String>,
}

impl gotoes::Payload for Unencodable {
    const SCHEMA_TYPE: &'static str = "unencodable_v1";
}

#[test]
fn given_a_payload_that_cannot_be_encoded_then_the_error_passes_the_preparations_text_source_and_kind_through()
 {
    use std::error::Error as _;
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let payload = Unencodable {
        prices: [((1, 2), "12.50".to_owned())].into_iter().collect(),
    };

    let refused = store
        .add_event_now(EventParams::new("delivery", "delivery-1", payload))
        .expect_err("refused");

    let Error::Prepare(prepare) = &refused else {
        panic!("not a preparation error: {refused:?}");
    };
    assert_eq!(refused.to_string(), prepare.to_string());
    assert!(
        refused
            .to_string()
            .starts_with("prepare event 0: failed to marshal payload: ")
    );
    assert_eq!(refused.kind(), prepare.kind());
    assert_eq!(
        refused.source().map(ToString::to_string),
        prepare.source().map(ToString::to_string)
    );
    assert!(refused.source().is_some());
    assert!(stored_ids(&store).is_empty());
}

#[test]
fn given_the_highest_sequence_assigned_when_a_stored_event_is_retried_alone_or_in_a_batch_then_it_already_exists()
 {
    // Go's AddEvent is a batch of one: preparation and the key's
    // comparison come before a sequence is given.
    let store = SqliteStore::open_in_memory().expect("a store opens");
    crate::fixture_tests::set_highest(&store, i64::MAX - 1);
    let stored = store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    assert_eq!(stored, seq(i64::MAX));

    let alone = store.add_event_now(quote("quote-1", "acme"));
    let in_batch = store.add_batch_now([quote("quote-1", "acme")]);

    assert_eq!(
        alone,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            Some(stored)
        )))
    );
    assert_eq!(
        in_batch,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            Some(stored)
        )))
    );
}

#[test]
fn given_the_highest_sequence_assigned_when_a_refused_event_is_appended_then_the_preparation_error_is_returned()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    crate::fixture_tests::set_highest(&store, i64::MAX);

    let refused = store
        .add_event_now(EventParams::new(
            "delivery",
            "",
            quote_received("acme", "12.50"),
        ))
        .expect_err("refused");

    assert_eq!(
        refused.to_string(),
        "prepare event 0: aggregate ID is required"
    );
}

/// The milliseconds since 1970 a ULID's first ten characters hold, in
/// Crockford's base 32.
fn ulid_millis(id: &str) -> i128 {
    const DIGITS: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    id.chars().take(10).fold(0, |millis, digit| {
        let value = DIGITS.find(digit).expect("a Crockford digit");
        millis * 32 + i128::try_from(value).expect("small")
    })
}

#[test]
fn given_events_without_ids_when_appended_then_each_ids_time_is_the_appends() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let before = OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;

    store
        .add_batch_now([
            EventParams::new("delivery", "delivery-1", quote_received("acme", "12.50")),
            EventParams::new("delivery", "delivery-1", quote_received("swift", "11.75")),
        ])
        .expect("appended");

    let after = OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;
    let events = all_events(&store);
    assert_eq!(events.len(), 2);
    for event in &events {
        let millis = ulid_millis(&event.metadata.id);
        assert!((before..=after).contains(&millis), "{}", event.metadata.id);
        assert_eq!(
            millis,
            event.metadata.created.unix_timestamp_nanos() / 1_000_000
        );
    }
    assert_ne!(events[0].metadata.id, events[1].metadata.id);
}

#[test]
fn given_two_default_stores_then_each_holds_its_own_events_and_resolves_references() {
    let store: SqliteStore = SqliteStore::open_in_memory().expect("a store opens");
    let other: SqliteStore = SqliteStore::open_in_memory().expect("a store opens");

    let seqs = store
        .add_batch_now([
            EventParams::new(
                "delivery",
                "delivery-1",
                crate::fixture_tests::step("first"),
            ),
            EventParams::new(
                "delivery",
                "delivery-1",
                crate::fixture_tests::accepting("second", 0),
            ),
            EventParams::new(
                "delivery",
                "delivery-1",
                crate::fixture_tests::accepting("third", 1),
            ),
        ])
        .expect("appended");

    assert_eq!(seqs, [seq(1), seq(2), seq(3)]);
    for (position, accepted) in [(1, 1), (2, 2)] {
        let stored = store.event_by_seq_now(seqs[position]).expect("stored");
        let expected = format!(r#""accepts":{{"batch_index":{accepted}}}"#);
        assert!(
            stored.data.get().contains(&expected),
            "{}",
            stored.data.get()
        );
    }
    assert!(all_events(&other).is_empty());
    assert_eq!(other.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
    assert_eq!(stored_ids(&store).len(), 3);
}
