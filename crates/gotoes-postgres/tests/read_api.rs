//! The store's read items (slice E3), used as an application uses them:
//! the store traits, the query stream, the read errors and the two refusal
//! warnings, naming every field and every new error variant. Nothing here
//! connects to a server.

use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use deadpool_postgres::{Manager, Pool};
use futures_core::{FusedStream, Stream};
use gotoes::{
    ConsistentSnapshotStore, Delivery, EventStore, QueryOptions, Seq, StoreError, StoreErrorKind,
};
use gotoes_postgres::{
    CheckpointRefusal, Error, FillRefusal, PostgresStore, QueryStream, ReadError, TableName,
    Warning,
};
use tokio_postgres::NoTls;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn store() -> Result<PostgresStore, Box<dyn std::error::Error>> {
    let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
    let pool = Pool::builder(Manager::new(config.clone(), NoTls)).build()?;
    Ok(PostgresStore::from_source(
        pool,
        config,
        tokio_postgres::NoTls,
        TableName::try_from("carrier_quotes")?,
    ))
}

/// A store that implements both read traits, as generic code takes it.
fn reads<S: EventStore<Error = Error, EventStream = QueryStream> + ConsistentSnapshotStore>(
    store: &S,
) -> &S {
    store
}

/// What an application does with each read error.
fn describe(error: &Error) -> String {
    match error {
        Error::EventNotFound(missing) => format!("no quote at {}", missing.seq),
        Error::SequenceNotCommitted(refused) => {
            format!("{} above {:?}", refused.wanted, refused.highest)
        }
        Error::StoreNotStarted => "not started".to_owned(),
        Error::StoreClosed => "closed".to_owned(),
        Error::StreamClosed => "stream closed".to_owned(),
        Error::NotSupported(refused) => format!("{} unsupported", refused.operation),
        Error::Start(failure) => format!("start failed: {failure}"),
        Error::Read(failure) => format!("read failed: {failure}"),
        _ => "other".to_owned(),
    }
}

/// What an application does with each refusal warning.
fn report(warning: &Warning) -> String {
    match warning {
        Warning::FillRefused(FillRefusal {
            table, seq, error, ..
        }) => {
            format!("{table} {seq} {error}")
        }
        Warning::CheckpointRefused(CheckpointRefusal {
            table,
            watermark,
            error,
            ..
        }) => {
            format!("{table} {watermark} {error}")
        }
        _ => "other".to_owned(),
    }
}

#[tokio::test]
async fn given_a_store_not_started_when_a_live_query_is_made_then_its_stream_refuses_each_poll()
-> TestResult {
    let store = store()?;
    let live = QueryOptions::default().with_delivery(Delivery::Live);
    let mut stream: QueryStream = reads(&store).query_events(Vec::new(), live).await;
    let mut context = Context::from_waker(Waker::noop());
    for _ in 0..2 {
        let Poll::Ready(Some(Err(error))) = Pin::new(&mut stream).poll_next(&mut context) else {
            return Err("a refusal".into());
        };
        assert_eq!(describe(&error), "not started");
        assert_eq!(error.kind(), StoreErrorKind::StoreNotStarted);
    }
    assert!(!stream.is_terminated());
    assert!(format!("{stream:?}").contains("refused"));
    Ok(())
}

#[test]
fn given_the_read_errors_then_each_names_what_a_caller_reads() -> TestResult {
    let seq = Seq::try_from(7)?;
    let errors = [
        Error::EventNotFound(gotoes::EventNotFound::new(seq)),
        Error::SequenceNotCommitted(gotoes::SequenceNotCommitted::new(seq, None)),
        Error::StoreNotStarted,
        Error::NotSupported(gotoes::NotSupported::new("this start")),
    ];
    let texts = errors.each_ref().map(ToString::to_string);
    assert_eq!(
        texts,
        [
            "event with sequence 7 not found",
            "the read asked for at least sequence 7, and the highest sequence the store has assigned is 0",
            "store not started",
            "this start is not supported",
        ]
    );
    let kinds = errors.each_ref().map(StoreError::kind);
    assert_eq!(
        kinds,
        [
            StoreErrorKind::EventNotFound,
            StoreErrorKind::SequenceNotCommitted,
            StoreErrorKind::StoreNotStarted,
            StoreErrorKind::NotSupported,
        ]
    );
    assert_eq!(describe(&errors[0]), "no quote at 7");
    let _: fn(ReadError) -> Error = Error::from;
    let _: fn(&ReadError) -> ReadError = ReadError::clone;
    let _: fn(&Warning) -> String = report;
    Ok(())
}
