//! The public items of slice E5, used as an application uses them, naming
//! every field and variant: the constructors and the builder, the buffer's
//! bound, `start`, `close` and `buffer_stats`, `StartError` and
//! `StartStep`, and the listener's warning.

use std::error::Error as _;
use std::num::NonZeroUsize;
use std::time::Duration;

use gotoes::{StoreError, StoreErrorKind};
use gotoes_postgres::{
    DEFAULT_BUFFER_BYTES, Error, ListenFailure, ListenStage, PostgresStore, PostgresStoreBuilder,
    StartError, StartStep, TableName, Warning,
};
use tokio_postgres::NoTls;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn config() -> Result<tokio_postgres::Config, tokio_postgres::Error> {
    "host=localhost user=quotes dbname=quotes".parse()
}

#[test]
fn given_the_settings_and_a_tls_choice_then_a_store_is_made_by_new_or_by_the_builder() -> TestResult
{
    let table = TableName::try_from("carrier_quotes")?;
    let made: PostgresStore = PostgresStore::new(config()?, NoTls, table.clone());
    let builder: PostgresStoreBuilder<NoTls> = PostgresStore::builder(config()?, NoTls, table)
        .max_connections(NonZeroUsize::new(8).ok_or("eight")?)
        .connection_wait(Duration::from_secs(2));
    assert!(format!("{builder:?}").starts_with("PostgresStoreBuilder"));
    let built = builder
        .build()
        .with_buffer_bytes(NonZeroUsize::new(1 << 20).ok_or("a bound")?);
    assert!(made.buffer_stats().is_none(), "not started");
    assert!(built.buffer_stats().is_none(), "not started");
    assert_eq!(DEFAULT_BUFFER_BYTES.get(), 64 << 20);
    Ok(())
}

#[test]
fn given_a_pool_of_the_applications_then_a_store_is_made_from_it() -> TestResult {
    let pool = deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(config()?, NoTls))
        .runtime(deadpool_postgres::Runtime::Tokio1)
        .build()?;
    let store = PostgresStore::from_source(pool, config()?, NoTls, TableName::try_from("quotes")?);
    assert!(store.buffer_stats().is_none());
    Ok(())
}

/// What an application does with each refused start.
fn advice(error: &StartError) -> String {
    match error {
        StartError::AlreadyStarted => "already".to_owned(),
        StartError::Closed => "closed".to_owned(),
        StartError::NoRuntime => "no runtime".to_owned(),
        StartError::TableMissing { table_name } => format!("create {table_name}"),
        StartError::TableDiffers {
            table_name,
            differences,
        } => {
            format!("migrate {table_name}: {}", differences.len())
        }
        StartError::Check { table_name, source } => format!("check {table_name}: {source}"),
        StartError::Reader {
            table_name,
            step,
            source,
        } => {
            format!("reader {table_name} {step}: {source}")
        }
        _ => "other".to_owned(),
    }
}

#[test]
fn given_each_refused_start_then_a_caller_reads_what_it_names() -> TestResult {
    let table = TableName::try_from("carrier_quotes")?;
    let refusals = [
        StartError::AlreadyStarted,
        StartError::Closed,
        StartError::NoRuntime,
        StartError::TableMissing {
            table_name: table.clone(),
        },
        StartError::TableDiffers {
            table_name: table,
            differences: vec!["one".to_owned()],
        },
    ];
    assert_eq!(
        refusals.each_ref().map(advice),
        [
            "already",
            "closed",
            "no runtime",
            "create carrier_quotes",
            "migrate carrier_quotes: 1"
        ]
    );
    for refusal in &refusals {
        assert_held_by_the_crate_error(refusal);
    }
    Ok(())
}

/// A refusal with no source, of kind `Other`, held by `Error::Start` with
/// its text.
fn assert_held_by_the_crate_error(refusal: &StartError) {
    assert!(refusal.source().is_none());
    assert_eq!(refusal.kind(), StoreErrorKind::Other);
    let error = Error::from(refusal.clone());
    assert!(matches!(&error, Error::Start(_)));
    assert_eq!(error.to_string(), refusal.to_string());
}

#[test]
fn given_the_steps_of_the_readers_start_then_each_has_gos_text() {
    let steps = [
        StartStep::LoadWatermark,
        StartStep::Prove,
        StartStep::Prefill,
    ];
    assert_eq!(
        steps.map(|step| step.to_string()),
        [
            "load the persisted watermark",
            "prove contiguity",
            "prefill the buffer"
        ]
    );
}

/// What an application does with a listener's warning: the record is
/// made by the store alone (`#[non_exhaustive]`), so this names its fields.
fn on_warning(warning: &Warning) -> String {
    match warning {
        Warning::ListenFailed(ListenFailure {
            table,
            stage,
            error,
            ..
        }) => {
            format!("{table} {stage:?} {error}")
        }
        other => other.to_string(),
    }
}

#[test]
fn given_the_listener_stages_then_each_is_its_own() {
    let stages = [
        ListenStage::AtStart,
        ListenStage::Lost,
        ListenStage::Reconnecting,
    ];
    assert_eq!(
        stages.map(|stage| stage == ListenStage::Lost),
        [false, true, false]
    );
    assert_eq!(format!("{:?}", ListenStage::Reconnecting), "Reconnecting");
    let _ = on_warning;
}

#[tokio::test]
async fn given_a_store_that_is_closed_before_it_starts_then_start_is_refused() -> TestResult {
    let store = PostgresStore::new(config()?, NoTls, TableName::try_from("carrier_quotes")?);
    store.close().await;
    assert!(matches!(store.start().await, Err(StartError::Closed)));
    Ok(())
}

#[test]
fn given_a_store_started_outside_a_runtime_then_start_is_refused() -> TestResult {
    let store = PostgresStore::new(config()?, NoTls, TableName::try_from("carrier_quotes")?);
    let refused = futures_executor_block_on(store.start());
    assert!(matches!(refused, Err(StartError::NoRuntime)), "{refused:?}");
    Ok(())
}

/// Runs `future` to its end on this thread, outside any Tokio runtime.
fn futures_executor_block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let waker = std::task::Waker::noop();
    let mut context = std::task::Context::from_waker(waker);
    loop {
        if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}
