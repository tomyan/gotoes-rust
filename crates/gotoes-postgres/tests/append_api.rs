//! The store's append items (slice E2c), used as an application uses
//! them: the builder steps, the warning and its record, and every variant
//! of the crate error the append returns. Nothing here connects.

use std::sync::Arc;
use std::time::{Duration, Instant};

use deadpool_postgres::{Manager, Pool};
use gotoes::{
    Clock, EventBatch, EventParams, EventStore, IdempotencyConflictReason, Payload, PrepareError,
    Seq, StoreError, SystemClock,
};
use gotoes_postgres::{
    AppendError, DefaultOwner, EmptyOwner, Error, NotifyFailure, PostgresStore, TableName, Warning,
};
use serde::Serialize;
use time::OffsetDateTime;
use tokio_postgres::NoTls;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[derive(Serialize)]
struct QuoteReceived {
    price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A clock an application might write: the system's, shifted.
#[derive(Debug, Clone, Copy)]
struct LateClock;

impl Clock for LateClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        SystemClock.now() + Duration::from_mins(1)
    }

    fn instant(&self) -> Instant {
        SystemClock.instant()
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        tokio::time::sleep(duration)
    }
}

fn store() -> Result<PostgresStore<Pool, LateClock>, Box<dyn std::error::Error>> {
    let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
    let pool = Pool::builder(Manager::new(config.clone(), NoTls))
        .max_size(1)
        .build()?;
    let table = TableName::try_from("carrier_quotes")?;
    let owner: DefaultOwner = "parcel_co".parse()?;
    Ok(
        PostgresStore::from_source(pool, config, tokio_postgres::NoTls, table)
            .with_default_owner(owner)
            .with_warning_handler(|warning: Warning| match warning {
                Warning::NotifyFailed(NotifyFailure {
                    table,
                    channel,
                    seq,
                    batch_size,
                    error,
                    ..
                }) => {
                    let error: Arc<tokio_postgres::Error> = error;
                    let text = format!("{table} {channel} {seq} {batch_size}: {error}");
                    drop(text);
                }
                other => drop(other.to_string()),
            })
            .with_clock(LateClock),
    )
}

#[test]
fn given_the_builder_steps_when_a_store_is_made_then_its_appends_take_params_and_batches()
-> TestResult {
    // Given
    let store = store()?;
    let quote = || QuoteReceived {
        price: "12.50".to_owned(),
    };

    // When: the futures are made and dropped unpolled, so nothing is sent
    let one = store.add_event(EventParams::new("delivery", "delivery-1", quote()));
    let batch = store.add_event_batch(EventBatch::from_iter([
        EventParams::new("delivery", "delivery-2", quote()),
        EventParams::new("delivery", "delivery-3", quote()),
    ]));

    // Then
    drop((one, batch));
    assert!(format!("{store:?}").contains("parcel_co"));
    Ok(())
}

/// What an application does with each error of an append.
fn describe(error: &Error) -> String {
    match error {
        Error::EventAlreadyExists(retried) => format!("retried {:?}", retried.seq),
        Error::IdempotencyConflict(conflict) => {
            format!("conflict {:?} {}", conflict.seq, conflict.reason)
        }
        Error::Prepare(refusal) => format!("refused {}", refusal.position()),
        Error::Append(failure) => format!("failed {failure}"),
        Error::EmptyOwner(refusal) => format!("owner {refusal}"),
        Error::TableName(refusal) => format!("table {refusal}"),
        Error::ApplySchema(failure) => format!("schema {failure}"),
        _ => "other".to_owned(),
    }
}

#[test]
fn given_the_append_errors_then_each_names_what_a_caller_reads() -> TestResult {
    let seq = Seq::try_from(7)?;
    let errors = [
        Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(Some(seq))),
        Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(
            None,
            IdempotencyConflictReason::PayloadDiffers,
        )),
        Error::from(DefaultOwner::try_from("").expect_err("an empty owner is refused")),
    ];

    let described = errors.each_ref().map(describe);
    let stored = errors.each_ref().map(StoreError::existing_seq);

    assert_eq!(described[0], "retried Some(Seq(7))");
    assert!(described[1].starts_with("conflict None"));
    assert_eq!(described[2], "owner postgresstore: owner is empty");
    assert_eq!(stored, [Some(seq), None, None]);
    let _: fn(PrepareError) -> Error = Error::from;
    let _: fn(AppendError) -> Error = Error::from;
    let _: fn(EmptyOwner) -> Error = Error::from;
    Ok(())
}
