//! What the store gives an event before it is stored: the default owner,
//! the time from the store's clock; and what it refuses or skips around
//! the statement: a batch refused or empty takes no connection, and a
//! sequence below 1 is refused.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use gotoes::{Clock, EventBatch, EventParams, StoreError, StoreErrorKind};
use time::OffsetDateTime;
use time::macros::datetime;

use super::{AppendTable, batch_params, seq, store_on, test_payload};
use crate::database_tests::{cluster_config, core_store, pool};
use crate::fixture_tests::HeldClock;
use crate::{DefaultOwner, Error};

// Go: the owner `NewWithOwner` and `Config.Owner` set, which
// store.PrepareBatchEvent applies to an event with none (no Go test
// appends through a store made with NewWithOwner); and Go's default,
// `default`.
#[tokio::test]
async fn given_a_default_owner_when_events_are_appended_then_one_without_an_owner_is_stored_under_it()
 {
    // Given
    let table = AppendTable::new("store_owner_").await;
    let (store, _) = store_on(&table);
    let (tenant_store, _) = store_on(&table);
    let tenant = DefaultOwner::try_from("tenant-1").expect("accepted");
    let tenant_store = tenant_store.with_default_owner(tenant);

    // When
    store
        .add_event(batch_params("none-default", "a"))
        .await
        .expect("appended");
    tenant_store
        .add_event(batch_params("none-tenant", "b"))
        .await
        .expect("appended");
    let own = batch_params("own", "c").with_owner("carrier");
    tenant_store.add_event(own).await.expect("appended");

    // Then
    let owners: Vec<(String, String)> = table
        .rows()
        .await
        .into_iter()
        .map(|row| (row.id, row.owner))
        .collect();
    let owners: Vec<(&str, &str)> = owners
        .iter()
        .map(|(id, owner)| (id.as_str(), owner.as_str()))
        .collect();
    assert_eq!(
        owners,
        [
            ("none-default", "default"),
            ("none-tenant", "tenant-1"),
            ("own", "carrier")
        ]
    );
}

// No Go test: decision 6. The creation time and the time of an id the
// store makes are read from the store's clock, where Go calls time.Now()
// and ulid.Make().
#[tokio::test]
async fn given_a_store_clock_when_an_event_without_an_id_is_appended_then_its_time_and_its_id_s_time_are_the_clock_s()
 {
    // Given
    let table = AppendTable::new("store_clock_").await;
    let (store, _) = store_on(&table);
    let now = datetime!(2026-12-05 10:11:12.345 UTC);
    let store = store.with_clock(HeldClock::wall_at(now));
    let params = EventParams::new("order", "order-1", test_payload("timed"));

    // When
    let stored = store.add_event(params).await.expect("appended");

    // Then
    let row = table.row(stored.get()).await;
    assert_eq!(row.created, "2026-12-05 10:11:12.345");
    assert_eq!(row.id.len(), 26, "{}", row.id);
    let id = ulid::Ulid::from_string(&row.id).expect("the id is a ULID");
    assert_eq!(
        i128::from(id.timestamp_ms()),
        now.unix_timestamp_nanos() / 1_000_000
    );
}

// No Go test: Go has no source of connections that can fail apart from
// its statements. A batch refused while it is prepared, and an empty
// batch, take no connection: on a store whose pool cannot connect, the
// first is the refusal and the second succeeds.
#[tokio::test]
async fn given_a_pool_that_cannot_connect_when_a_refused_or_empty_batch_is_appended_then_no_connection_is_taken()
 {
    // Given: a socket directory with no server listening on this port
    let table = AppendTable::new("store_no_connection_").await;
    let mut config = cluster_config();
    config.port(1);
    let store = core_store(pool(config.clone(), 1), config, table.table.clone());
    let invalid = EventParams::new("", "order-1", test_payload("no aggregate type"));

    // When
    let refused = store.add_event(invalid).await;
    let empty = store.add_event_batch(EventBatch::new()).await;
    let valid = store
        .add_event(batch_params("valid", "needs a connection"))
        .await;

    // Then
    assert!(matches!(&refused, Err(Error::Prepare(_))), "{refused:?}");
    assert_eq!(empty.expect("no connection is needed"), []);
    let error = valid.expect_err("no connection");
    assert!(
        error.to_string().starts_with("take a connection: "),
        "{error}"
    );
    assert!(matches!(error, Error::Append(_)));
}

// No Go test: Go returns any sequence the table gives. Here a sequence is
// a `Seq`, so one below 1, which an identity column that starts at 1 never
// gives, is refused, in the result and in a stored duplicate.
#[tokio::test]
async fn given_an_identity_that_gives_a_sequence_below_one_when_appended_then_it_is_refused() {
    // Given
    let table = AppendTable::new("store_below_one_").await;
    let (store, _) = store_on(&table);
    table
        .client
        .batch_execute(&format!(
            "ALTER TABLE {} ALTER COLUMN seq SET MINVALUE -10 RESTART WITH -5",
            table.table
        ))
        .await
        .expect("restart the identity below 1");

    // When
    let first = store.add_event(batch_params("below", "one")).await;
    let retry = store.add_event(batch_params("below", "one")).await;

    // Then
    for result in [first, retry] {
        let error = result.expect_err("refused");
        assert_eq!(
            error.to_string(),
            "append result holds sequence -5, below 1"
        );
        assert_eq!(error.kind(), StoreErrorKind::Other);
        assert!(matches!(error, Error::Append(_)));
    }
    assert_eq!(table.rows().await.len(), 1);
}

/// A clock that reads one second later each time it is read, from `start`.
#[derive(Debug)]
struct SteppingClock {
    start: OffsetDateTime,
    reads: AtomicI64,
}

impl Clock for SteppingClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        self.start + time::Duration::seconds(self.reads.fetch_add(1, Ordering::SeqCst))
    }

    fn instant(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        tokio::time::sleep(duration)
    }
}

// Go: appendBatch reads time.Now() on each attempt of its retry, so an
// event whose first sequence a gap marker took is stored with the time
// of the attempt that stored it. Here the clock is read once for the
// batch's preparation and once for each attempt.
#[tokio::test]
async fn given_a_sequence_taken_by_a_gap_marker_when_appended_then_the_retry_stores_the_clock_s_reading_for_it()
 {
    // Given
    let table = AppendTable::new("store_clock_retry_").await;
    let (store, _) = store_on(&table);
    let start = datetime!(2026-12-05 10:00:00 UTC);
    let store = store.with_clock(SteppingClock {
        start,
        reads: AtomicI64::new(0),
    });
    let next = table.next_identity_value().await;
    table.insert_gap_marker(next).await;

    // When
    let stored = store
        .add_event(batch_params("retried", "after a gap marker"))
        .await
        .expect("appended on the second attempt");

    // Then: read 0 dated the store's building (`with_clock`, slice E6),
    // read 1 prepared the batch, read 2 was the lost attempt
    assert_eq!(stored, seq(next + 1));
    let row = table.row(stored.get()).await;
    assert_eq!(row.created, "2026-12-05 10:00:03");
}
