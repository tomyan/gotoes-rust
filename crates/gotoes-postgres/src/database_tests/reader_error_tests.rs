//! A reader error's cause holding a PostgreSQL error the server sent: its
//! SQLSTATE is found as Go's `errors.As` into `*pq.Error` finds it, and the
//! default log writes only its text. Go reads the code in `isWriteRefusal`
//! and `classifyReaderError` (`reader_error_class.go`).

use std::error::Error;
use std::fmt;

use tokio_postgres::error::SqlState;

use super::{closed_client, connect};
use crate::reader_failure::golden_tests::golden;
use crate::reader_failure_log::tests::record::default_log_record;
use crate::{ReaderFailure, ReaderFailureCause};

/// The error the server sends for a read of a table that does not exist:
/// SQLSTATE 42P01.
async fn missing_table_error() -> tokio_postgres::Error {
    connect()
        .await
        .batch_execute("SELECT seq FROM quote_events_that_do_not_exist")
        .await
        .expect_err("the table does not exist")
}

/// The error the server sends for a write in a read-only transaction:
/// SQLSTATE 25006.
async fn read_only_error() -> tokio_postgres::Error {
    connect()
        .await
        .batch_execute("BEGIN READ ONLY; CREATE TABLE quote_events_read_only (seq bigint)")
        .await
        .expect_err("the session is read-only")
}

/// An error of the store's own that wraps another, as Go wraps one with
/// `%w`: its text is its own, and its source is the error it wraps.
#[derive(Debug)]
struct Wrapped(Box<dyn Error + Send + Sync>);

impl fmt::Display for Wrapped {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("read quotes above sequence 7")
    }
}

impl Error for Wrapped {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&*self.0)
    }
}

#[tokio::test]
async fn given_a_cause_made_from_a_server_error_then_its_sqlstate_is_the_servers_and_its_source_the_error()
 {
    let cause = ReaderFailureCause::new("read: missing".to_owned(), missing_table_error().await);

    let source = cause.source().expect("the error value");

    assert_eq!(cause.sqlstate(), Some(&SqlState::UNDEFINED_TABLE));
    let driver = source
        .downcast_ref::<tokio_postgres::Error>()
        .expect("the driver's error");
    assert_eq!(driver.code(), Some(&SqlState::UNDEFINED_TABLE));
}

#[tokio::test]
async fn given_a_cause_whose_chain_holds_a_server_error_then_its_sqlstate_is_found_in_the_chain() {
    let driver = missing_table_error().await;
    let server = driver.as_db_error().expect("a server error").clone();

    let wrapped = ReaderFailureCause::new("read".to_owned(), Wrapped(Box::new(driver)));
    let wrapped_twice = ReaderFailureCause::new(
        "read".to_owned(),
        Wrapped(Box::new(Wrapped(Box::new(read_only_error().await)))),
    );
    let server_error = ReaderFailureCause::new("read".to_owned(), server);

    assert_eq!(wrapped.sqlstate(), Some(&SqlState::UNDEFINED_TABLE));
    assert_eq!(
        wrapped_twice.sqlstate(),
        Some(&SqlState::READ_ONLY_SQL_TRANSACTION)
    );
    assert_eq!(server_error.sqlstate(), Some(&SqlState::UNDEFINED_TABLE));
}

// Go: a closed connection is not a *pq.Error, so errors.As finds none.
#[tokio::test]
async fn given_a_cause_whose_chain_holds_no_server_error_then_it_has_no_sqlstate() {
    let closed = closed_client()
        .await
        .batch_execute("SELECT 1")
        .await
        .expect_err("the connection is closed");

    let cause = ReaderFailureCause::new("read".to_owned(), Wrapped(Box::new(closed)));

    assert_eq!(cause.sqlstate(), None);
}

// Go: errors.As searches a joined error's errors in order, each with its
// chain, so the run's code comes before the measurement's, and the
// measurement's is found when the run's error has none.
#[tokio::test]
async fn given_a_joined_cause_then_its_sqlstate_is_the_first_found_in_gos_order() {
    let run_without_code = std::io::Error::other("connection reset");
    let both = ReaderFailureCause::joined(
        "erase",
        missing_table_error().await,
        "measure",
        read_only_error().await,
    );
    let measurement_only = ReaderFailureCause::joined(
        "erase",
        run_without_code,
        "measure",
        Wrapped(Box::new(read_only_error().await)),
    );

    assert_eq!(both.sqlstate(), Some(&SqlState::UNDEFINED_TABLE));
    assert_eq!(
        measurement_only.sqlstate(),
        Some(&SqlState::READ_ONLY_SQL_TRANSACTION)
    );
    assert_eq!(measurement_only.errors().count(), 2);
}

/// `input` with a cause of the same text that holds a server error, as
/// every failure the server reports does.
async fn with_sqlstate(input: &ReaderFailure) -> ReaderFailure {
    ReaderFailure {
        cause: ReaderFailureCause::new(input.cause.to_string(), missing_table_error().await),
        ..input.clone()
    }
}

// Go: logReaderError logs the error's text, so a cause that also holds a
// SQLSTATE gives the record of the same cause without one.
#[tokio::test]
async fn given_every_whole_record_then_a_sqlstate_in_the_cause_changes_nothing() {
    // A watermark below 0 has no Rust form (decision 25, slice I5b).
    let records = golden().records;
    let with_rust_form = records.iter().filter(|record| record.input.watermark >= 0);
    for record in with_rust_form {
        let input = record.input.to_rust();
        let coded = with_sqlstate(&input).await;

        assert!(coded.cause.sqlstate().is_some());
        assert_eq!(
            default_log_record(&coded),
            default_log_record(&input),
            "{}",
            record.name
        );
    }
}
