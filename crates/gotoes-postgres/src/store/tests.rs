//! Tests of the store's construction, which needs no database.

use std::future::Future;

use deadpool_postgres::{Manager, Pool};
use gotoes::{EventBatch, EventParams, Payload, StoreError, StoreErrorKind, SystemClock};
use serde::Serialize;
use tokio_postgres::NoTls;

use crate::{DefaultOwner, Error, PostgresStore, TableName};

/// A pool that has not connected: building a store connects nothing. Go:
/// `unconnectedDB` (`validate_test.go`).
fn unconnected_pool() -> (Pool, tokio_postgres::Config) {
    let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes"
        .parse()
        .expect("a configuration");
    let pool = Pool::builder(Manager::new(config.clone(), NoTls))
        .max_size(1)
        .build()
        .expect("a pool");
    (pool, config)
}

fn store_on(table: &str) -> PostgresStore {
    let (pool, config) = unconnected_pool();
    let table = TableName::try_from(table).expect("an accepted table name");
    PostgresStore::from_source(pool, config, tokio_postgres::NoTls, table)
}

// Go: the constructor half of TestTableName_GivenAnUnquotedIdentifierThatFits_IsAccepted
// (table_name_test.go). The refused names cannot reach `new`, which takes
// a `TableName`; their refusals are `TableName`'s tests.
#[test]
fn given_each_accepted_table_name_when_a_store_is_made_then_it_is_on_that_table() {
    let names = ["events", "_events", "events_2026_v1", &"t".repeat(32)];

    let stores = names.map(store_on);

    for (store, name) in stores.iter().zip(names) {
        assert_eq!(store.parts.table_name.as_str(), name);
    }
}

// Go: TestConstructors_ValidateInputOnce (validate_test.go), the cases
// "NewWithOwner accepts an owner" and "New accepts a db and a registry".
// Its refusal of an empty owner is `DefaultOwner`'s test.
#[test]
fn given_no_owner_or_an_owner_when_a_store_is_made_then_it_appends_under_default_or_that_owner() {
    let store = store_on("events");
    assert_eq!(store.parts.default_owner.as_str(), "default");

    let owner = DefaultOwner::try_from("tenant-1").expect("accepted");
    let store = store.with_default_owner(owner);

    assert_eq!(store.parts.default_owner.as_str(), "tenant-1");
}

// No Go test: Go's options are fields of one `Config`; here each is a
// step, and no step loses what an earlier one set.
#[test]
fn given_each_step_when_applied_in_turn_then_each_keeps_what_the_others_set() {
    let store = store_on("carrier_quotes")
        .with_default_owner(DefaultOwner::try_from("parcel_co").expect("accepted"))
        .with_warning_handler(|_| {})
        .with_clock(SystemClock);

    let shown = format!("{store:?}");

    assert_eq!(store.parts.table_name.as_str(), "carrier_quotes");
    assert_eq!(store.parts.default_owner.as_str(), "parcel_co");
    assert!(shown.contains("warnings: set"), "{shown}");
    let bare = format!("{:?}", store_on("carrier_quotes"));
    assert!(bare.contains("warnings: none"), "{bare}");
}

#[derive(Serialize)]
struct QuoteReceived {
    price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn assert_send<T: Send>(_: &T) {}

// No Go test: the futures of the trait's methods must be `Send` (slice
// A8), so the store's appends, which its implementation calls, must be.
#[test]
fn given_the_two_appends_then_their_futures_can_be_sent_to_another_task() {
    let store = store_on("carrier_quotes");
    let quote = QuoteReceived {
        price: "12.50".to_owned(),
    };
    let one = store.add_event(EventParams::new("delivery", "delivery-1", quote));
    let batch = store.add_event_batch(EventBatch::new());

    assert_send(&one);
    assert_send(&batch);
    drop_unpolled(one);
    drop_unpolled(batch);
}

/// Drops a future that was never polled: nothing was sent, so nothing is
/// cancelled, and no runtime is needed.
fn drop_unpolled<F: Future>(future: F) {
    drop(future);
}

// Go: an event under a reserved key is refused before anything is sent
// (store.PrepareBatchEvent's CheckReservedKey); errors.Is finds
// ErrReservedKey through the wrapping. Here the crate error keeps the
// refusal's kind, and its source is the reserved key's own error. The
// store needs no connection for it.
#[tokio::test]
async fn given_an_event_under_a_reserved_key_when_appended_then_the_error_keeps_the_refusal_s_kind_and_cause()
 {
    let store = store_on("carrier_quotes");
    let quote = QuoteReceived {
        price: "12.50".to_owned(),
    };
    let reserved = EventParams::new("watermark", "contiguous", quote).with_namespace("system");
    let expected = gotoes::check_reserved_key("system", "watermark").expect_err("reserved");

    let error = store.add_event(reserved).await.expect_err("refused");

    assert!(matches!(&error, Error::Prepare(refusal) if refusal.position() == 0));
    assert_eq!(error.kind(), StoreErrorKind::ReservedKey);
    assert_eq!(error.to_string(), format!("event 0: {expected}"));
    let source = std::error::Error::source(&error).expect("the reserved key's error");
    assert_eq!(source.to_string(), expected.to_string());
}

// Go: TestNewWithConfig_GivenAZeroConfig_ThenItUsesTheDefaultTableOwnerAndBound
// and TestNewWithConfig_GivenEveryFieldSet_ThenTheStoreUsesThem, their
// bound. A Rust store always names its table, and the default owner has
// tests of its own.
#[test]
fn given_no_bound_then_the_store_uses_64_mib_and_with_buffer_bytes_sets_it() {
    let store = store_on("carrier_quotes");
    assert_eq!(store.parts.buffer_bytes, crate::DEFAULT_BUFFER_BYTES);
    assert_eq!(store.parts.buffer_bytes.get(), 64 << 20);
    let bound = std::num::NonZeroUsize::new(16 << 10).expect("not zero");
    assert_eq!(store.with_buffer_bytes(bound).parts.buffer_bytes, bound);
}
