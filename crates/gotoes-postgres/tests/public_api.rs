//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use std::collections::HashSet;
use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::Seq;
use gotoes_postgres::{
    ApplySchemaError, ErasureOverdue, ErasureReport, Error, Next, ReaderFailure,
    ReaderFailureCause, ReaderStep, TableName, TableNameError,
};
use time::OffsetDateTime;
use tokio_postgres::error::SqlState;

// Only the store makes a `ReaderFailure`, a `ReaderFailureCause` or an
// `ErasureReport`, so no value of them can be made here. The functions
// below name every field with its type and every method's return type;
// they are compiled, which is what fails when one stops being public or
// changes shape.

/// Every field of a reader error, named with its type.
fn every_field(failure: Option<&ReaderFailure>) -> Option<String> {
    let ReaderFailure {
        table,
        cause,
        watermark,
        since,
        at,
        attempt,
        step,
        next,
        ..
    } = failure?;
    let age: Duration = failure?.age();
    let typed: (
        &TableName,
        &ReaderFailureCause,
        &Option<Seq>,
        &OffsetDateTime,
        &OffsetDateTime,
        &NonZeroU32,
        &ReaderStep,
        &Next,
        Duration,
    ) = (table, cause, watermark, since, at, attempt, step, next, age);
    Some(format!("{typed:?}"))
}

/// What a cause gives: its text, its SQLSTATE, its error values and its
/// source.
fn cause_parts(cause: Option<&ReaderFailureCause>) -> Option<(String, Option<&SqlState>, usize)> {
    let cause = cause?;
    let sqlstate: Option<&SqlState> = cause.sqlstate();
    let errors: Vec<&(dyn std::error::Error + Send + Sync + 'static)> = cause.errors().collect();
    let as_standard: &dyn std::error::Error = cause;
    let source: Option<&dyn std::error::Error> = as_standard.source();
    let counted = errors.len() + usize::from(source.is_some());
    Some((cause.to_string(), sqlstate, counted))
}

/// The erase step's report, every field named with its type.
fn report_parts(report: ErasureReport) -> (ErasureOverdue, Option<ErasureOverdue>) {
    let ErasureReport {
        overdue, previous, ..
    } = report;
    let typed: (ErasureOverdue, Option<ErasureOverdue>) = (overdue, previous);
    typed
}

#[test]
fn given_only_public_items_then_every_field_and_method_of_the_reader_types_is_named() {
    assert_eq!(every_field(None), None);
    assert_eq!(cause_parts(None), None);
}

/// What happens next, reached by naming every variant with no wildcard: the
/// type is exhaustive.
fn after(next: Next) -> Option<Duration> {
    match next {
        Next::RetryIn(delay) => Some(delay),
        Next::Stopped => None,
    }
}

/// A measurement, reached by naming every variant with no wildcard: the
/// type is exhaustive.
fn age(overdue: ErasureOverdue) -> Option<Duration> {
    match overdue {
        ErasureOverdue::NotDue => Some(Duration::ZERO),
        ErasureOverdue::By(age) => Some(age),
        ErasureOverdue::Unknown => None,
    }
}

#[test]
fn given_only_public_items_then_next_and_a_measurement_are_made_matched_and_compared() {
    let nexts = [Next::RetryIn(Duration::from_mins(1)), Next::Stopped];
    let ages = [
        ErasureOverdue::NotDue,
        ErasureOverdue::By(Duration::from_mins(90)),
        ErasureOverdue::Unknown,
    ];

    assert_eq!(nexts.map(after), [Some(Duration::from_mins(1)), None]);
    assert_eq!(
        ages.map(age),
        [Some(Duration::ZERO), Some(Duration::from_mins(90)), None]
    );
    assert_eq!(nexts.iter().collect::<HashSet<_>>().len(), 2);
    assert_eq!(ages.iter().collect::<HashSet<_>>().len(), 3);
}

/// The name of each step, reached by naming every variant.
fn name(step: ReaderStep) -> &'static str {
    match step {
        ReaderStep::Read => "read",
        ReaderStep::Fill => "fill",
        ReaderStep::Checkpoint => "checkpoint",
        ReaderStep::Erase(report) => {
            let _ = report_parts(report);
            "erase"
        }
        _ => "another step",
    }
}

#[test]
fn given_only_public_items_then_each_step_can_be_matched_named_and_displayed() {
    const NAMED_AT_COMPILE_TIME: &str = ReaderStep::Checkpoint.as_str();
    let steps = [ReaderStep::Read, ReaderStep::Fill, ReaderStep::Checkpoint];
    for step in steps {
        let named: &'static str = step.as_str();
        assert_eq!(named, name(step));
        assert_eq!(step.to_string(), name(step));
        assert_eq!(format!("{step:?}").to_lowercase(), name(step));
    }
    assert_eq!(NAMED_AT_COMPILE_TIME, "checkpoint");
    let copied = steps[0];
    assert_eq!(copied, steps[0]);
    let distinct: HashSet<ReaderStep> = steps.into_iter().collect();
    assert_eq!(distinct.len(), 3);
}

fn assert_report_type<T: Clone + Copy + std::fmt::Debug + Eq + std::hash::Hash + Send + Sync>() {}

fn assert_shared_type<T: Clone + std::fmt::Debug + Send + Sync>() {}

#[test]
fn given_each_public_type_then_it_has_the_traits_an_application_relies_on() {
    assert_shared_type::<ReaderFailure>();
    assert_shared_type::<ReaderFailureCause>();
    assert_cause_type::<ReaderFailureCause>();
    assert_report_type::<ReaderStep>();
    assert_report_type::<Next>();
    assert_report_type::<ErasureReport>();
    assert_report_type::<ErasureOverdue>();
}

fn assert_error_type<T: gotoes::StoreError + Send + Sync + 'static>() {}

fn assert_cause_type<T: std::error::Error + Send + Sync + 'static>() {}

/// The shared error trait's kind, through a trait object as an application
/// that handles every crate's errors holds one.
fn store_kind(error: &dyn gotoes::StoreError) -> gotoes::StoreErrorKind {
    error.kind()
}

// Founder decision 4: each error type implements `gotoes::StoreError`.
#[test]
fn given_the_error_types_then_each_is_a_store_error_an_application_can_send_and_box() {
    assert_error_type::<gotoes_postgres::ApplySchemaError>();
    assert_error_type::<gotoes_postgres::TableNameError>();
    assert_error_type::<gotoes_postgres::Error>();
    assert_error_type::<gotoes_postgres::PrimaryUnavailable>();
    assert_shared_type::<gotoes_postgres::PrimaryUnavailable>();
}

/// The refusal a caller matches while the store's primary is down.
fn primary_down(error: &Error) -> Option<&gotoes_postgres::PrimaryUnavailable> {
    match error {
        Error::PrimaryUnavailable(refused) => Some(refused),
        _ => None,
    }
}

#[test]
fn given_only_public_items_then_a_primary_down_refusal_can_be_matched_and_converted() {
    fn converted(refused: gotoes_postgres::PrimaryUnavailable) -> Error {
        Error::from(refused)
    }
    let _ = (primary_down, converted);
}

fn assert_name_type<
    T: Clone
        + std::fmt::Debug
        + std::fmt::Display
        + Eq
        + Ord
        + std::hash::Hash
        + AsRef<str>
        + std::str::FromStr<Err = TableNameError>
        + for<'a> TryFrom<&'a str, Error = TableNameError>
        + TryFrom<String, Error = TableNameError>
        + Send
        + Sync,
>() {
}

#[test]
fn given_only_public_items_then_a_table_name_is_made_read_and_refused() {
    assert_name_type::<TableName>();
    let table: TableName = "carrier_quotes".parse().expect("accepted");
    let as_text: &str = table.as_str();
    assert_eq!(as_text, "carrier_quotes");
    assert_eq!(table.to_string(), "carrier_quotes");
    assert_eq!(
        TableName::try_from("carrier_quotes".to_owned()),
        Ok(table.clone())
    );
}

/// What each refusal holds, reached by naming every variant and field.
fn describe(refusal: &TableNameError) -> String {
    match refusal {
        TableNameError::Empty => "empty".to_owned(),
        TableNameError::InvalidByte {
            table_name,
            byte,
            position,
        } => {
            let (table_name, byte, position): (&String, &u8, &usize) = (table_name, byte, position);
            format!("{table_name} {byte} {position}")
        }
        TableNameError::DerivedNameTooLong {
            table_name,
            longest,
        } => {
            let (table_name, longest): (&String, &String) = (table_name, longest);
            format!("{} {}", table_name.len(), longest.len())
        }
        _ => "another refusal".to_owned(),
    }
}

#[test]
fn given_only_public_items_then_each_table_name_refusal_is_matched_and_converted() {
    let refusals =
        ["", "Quotes", &"q".repeat(33)].map(|text| TableName::try_from(text).expect_err("refused"));

    let described = refusals.each_ref().map(describe);
    let converted = refusals.clone().map(Error::from);

    assert_eq!(described, ["empty", "Quotes 81 1", "33 64"]);
    for (error, refusal) in converted.iter().zip(&refusals) {
        assert!(matches!(error, Error::TableName(held) if held == refusal));
        assert_eq!(error_kind(error), "table name");
        assert_eq!(error.to_string(), refusal.to_string());
    }
}

// Founder decision 4: a table name refusal is none of Go's sentinels,
// alone and in the crate's error.
#[test]
fn given_only_public_items_then_each_table_name_refusal_has_the_store_error_kind_other() {
    let refusals =
        ["", "Quotes", &"q".repeat(33)].map(|text| TableName::try_from(text).expect_err("refused"));

    let kinds = refusals.each_ref().map(|refusal| store_kind(refusal));
    let converted = refusals.map(Error::from);
    let converted_kinds = converted.each_ref().map(|error| store_kind(error));

    assert_eq!(kinds, [gotoes::StoreErrorKind::Other; 3]);
    assert_eq!(converted_kinds, [gotoes::StoreErrorKind::Other; 3]);
}

/// The driver's error of each statement, reached by naming every variant
/// and field.
fn statement_source(error: &ApplySchemaError) -> Option<&tokio_postgres::Error> {
    match error {
        ApplySchemaError::CreateTable { table_name, source } => {
            let _: &TableName = table_name;
            Some(source)
        }
        ApplySchemaError::StartRetiredColumnMigration { source }
        | ApplySchemaError::LockForRetiredColumnMigration { source }
        | ApplySchemaError::DropRetiredColumns { source }
        | ApplySchemaError::CommitRetiredColumnMigration { source } => Some(source),
        _ => None,
    }
}

/// Each variant of the crate's error, named.
fn error_kind(error: &Error) -> &'static str {
    match error {
        Error::TableName(_) => "table name",
        Error::ApplySchema(_) => "apply schema",
        _ => "another error",
    }
}

/// `apply_schema` through the public API, against the run's cluster
/// (`FACTORY.md`, "Tests that need PostgreSQL").
#[cfg(test)]
mod database_tests {
    use std::error::Error;

    use gotoes_postgres::{ApplySchemaError, TableName, apply_schema};

    use super::{error_kind, statement_source};
    use tokio_postgres::{Client, Config, NoTls};

    fn env(name: &str) -> String {
        std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; run under cargo nextest"))
    }

    async fn connect() -> Client {
        let mut config = Config::new();
        config
            .host(env("GOTOES_TEST_PGHOST"))
            .port(env("GOTOES_TEST_PGPORT").parse().expect("a port number"))
            .user(env("GOTOES_TEST_PGUSER"))
            .dbname("postgres")
            // As the crate's own database tests: far above the milliseconds
            // a local cluster takes, below nextest's 10 s.
            .connect_timeout(std::time::Duration::from_secs(5));
        let (client, connection) = config.connect(NoTls).await.expect("connect");
        tokio::spawn(connection);
        client
    }

    fn assert_send<T: Send>(_: &T) {}

    #[tokio::test]
    async fn given_only_public_items_then_a_table_is_applied() {
        // Given
        let mut client = connect().await;
        let suffix = std::process::id();
        let table: TableName = format!("quote_events_{suffix}").parse().expect("accepted");

        // When
        let applying = apply_schema(&mut client, &table);
        assert_send(&applying);
        let applied: Result<(), ApplySchemaError> = applying.await;

        // Then
        applied.expect("applied");
        let exists: bool = client
            .query_one("SELECT to_regclass($1) IS NOT NULL", &[&table.as_str()])
            .await
            .expect("query")
            .get(0);
        assert!(exists);
    }

    #[tokio::test]
    async fn given_only_public_items_then_a_failed_statement_is_matched_and_converted() {
        // Given
        let mut client = connect().await;
        client
            .batch_execute("SET default_transaction_read_only = on")
            .await
            .expect("make the session read-only");
        let table: TableName = "quote_events_read_only".parse().expect("accepted");

        // When
        let failed = apply_schema(&mut client, &table)
            .await
            .expect_err("a read-only session cannot create a table");

        // Then
        let driver = statement_source(&failed).expect("the driver's error");
        assert_eq!(
            driver.code(),
            Some(&tokio_postgres::error::SqlState::READ_ONLY_SQL_TRANSACTION)
        );
        assert!(
            matches!(&failed, ApplySchemaError::CreateTable { table_name, .. } if *table_name == table)
        );
        assert!(failed.source().is_some());
        assert_eq!(
            gotoes::StoreError::kind(&failed),
            gotoes::StoreErrorKind::Other
        );
        let text = failed.to_string();
        let error = gotoes_postgres::Error::from(failed);
        assert_eq!(
            gotoes::StoreError::kind(&error),
            gotoes::StoreErrorKind::Other
        );
        assert_eq!(error_kind(&error), "apply schema");
        assert_eq!(error.to_string(), text);
        assert!(
            error
                .source()
                .is_some_and(<dyn std::error::Error>::is::<tokio_postgres::Error>)
        );
    }
}
