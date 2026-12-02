//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use std::time::Duration;

use gotoes_postgres::{ReaderError, ReaderErrorCause, ReaderStep};
use time::OffsetDateTime;

/// A failed erasure run on a carrier-quote table, every field named and
/// given a value of its documented type.
fn failed_run() -> ReaderError {
    let table: String = "quote_events".to_owned();
    let text: String = "erase expired quotes: permission denied for table quote_events".to_owned();
    let sqlstate: Option<String> = Some("42501".to_owned());
    let err: ReaderErrorCause = ReaderErrorCause { text, sqlstate };
    let watermark: i64 = i64::MAX;
    let since: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    let at: OffsetDateTime = OffsetDateTime::UNIX_EPOCH + Duration::from_mins(2);
    let attempt: u32 = u32::MAX;
    let retry_in: Duration = Duration::from_mins(1);
    let step: ReaderStep = ReaderStep::Erase;
    let erasure_overdue: Duration = Duration::from_mins(90);
    let erasure_overdue_unknown: bool = false;
    let erasure_overdue_previous: Duration = Duration::MAX;
    let unrecoverable: bool = false;
    ReaderError {
        table,
        err,
        watermark,
        since,
        at,
        attempt,
        retry_in,
        step,
        erasure_overdue,
        erasure_overdue_unknown,
        erasure_overdue_previous,
        unrecoverable,
    }
}

#[test]
fn given_only_public_items_then_a_reader_error_is_built_and_each_field_read() {
    let ReaderError {
        table,
        err,
        watermark,
        since,
        at,
        attempt,
        retry_in,
        step,
        erasure_overdue,
        erasure_overdue_unknown,
        erasure_overdue_previous,
        unrecoverable,
    } = failed_run();
    let text = "erase expired quotes: permission denied for table quote_events";
    let counts = (watermark, attempt);
    let durations = (
        at - since,
        retry_in,
        erasure_overdue,
        erasure_overdue_previous,
    );
    let flags = (erasure_overdue_unknown, unrecoverable);
    assert_eq!(table, "quote_events");
    assert_eq!(
        (err.text.as_str(), err.sqlstate.as_deref()),
        (text, Some("42501"))
    );
    assert_eq!(counts, (i64::MAX, u32::MAX));
    assert_eq!(step, ReaderStep::Erase);
    assert_eq!(
        durations,
        (
            time::Duration::minutes(2),
            Duration::from_mins(1),
            Duration::from_mins(90),
            Duration::MAX
        )
    );
    assert_eq!(flags, (false, false));
}

#[test]
fn given_two_reader_errors_then_they_are_equal_when_every_field_is() {
    let reader_error = failed_run();
    let other = ReaderError {
        unrecoverable: true,
        ..reader_error.clone()
    };
    assert_eq!(reader_error.clone(), reader_error);
    assert_ne!(other, reader_error);
}

#[test]
fn given_only_public_items_then_a_cause_is_a_standard_error_displayed_as_its_text() {
    let cause = ReaderErrorCause {
        text: "read quotes above sequence 7: connection refused".to_owned(),
        sqlstate: None,
    };
    let as_standard: &dyn std::error::Error = &cause;
    assert_eq!(
        as_standard.to_string(),
        "read quotes above sequence 7: connection refused"
    );
    assert!(as_standard.source().is_none());
    assert_eq!(cause.clone(), cause);
}

/// The name of each step, reached by naming every variant.
fn name(step: ReaderStep) -> &'static str {
    match step {
        ReaderStep::Read => "read",
        ReaderStep::Fill => "fill",
        ReaderStep::Checkpoint => "checkpoint",
        ReaderStep::Erase => "erase",
    }
}

#[test]
fn given_only_public_items_then_each_step_can_be_matched_named_and_displayed() {
    let steps = [
        ReaderStep::Read,
        ReaderStep::Fill,
        ReaderStep::Checkpoint,
        ReaderStep::Erase,
    ];
    for step in steps {
        let named: &'static str = step.as_str();
        assert_eq!(named, name(step));
        assert_eq!(step.to_string(), name(step));
        assert_eq!(format!("{step:?}").to_lowercase(), name(step));
    }
    let copied = steps[0];
    assert_eq!(copied, steps[0]);
    let distinct: std::collections::HashSet<ReaderStep> = steps.into_iter().collect();
    assert_eq!(distinct.len(), 4);
}

fn assert_value_type<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync>() {}

fn assert_step_type<T: Copy + std::hash::Hash>() {}

#[test]
fn given_each_public_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<ReaderError>();
    assert_value_type::<ReaderErrorCause>();
    assert_value_type::<ReaderStep>();
    assert_step_type::<ReaderStep>();
    assert!(format!("{:?}", failed_run()).contains("quote_events"));
}

fn assert_error_type<T: std::error::Error + Send + Sync + 'static>() {}

#[test]
fn given_the_apply_schema_error_then_it_is_an_error_an_application_can_send_and_box() {
    assert_error_type::<gotoes_postgres::ApplySchemaError>();
}

/// `apply_schema` through the public API, against the run's cluster
/// (`FACTORY.md`, "Tests that need PostgreSQL").
#[cfg(test)]
mod database_tests {
    use std::error::Error;

    use gotoes_postgres::{ApplySchemaError, apply_schema};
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
    async fn given_only_public_items_then_a_table_is_applied_and_a_refusal_read() {
        // Given
        let mut client = connect().await;
        let suffix = std::process::id();
        let table = format!("quote_events_{suffix}");

        // When
        let applying = apply_schema(&mut client, &table);
        assert_send(&applying);
        let applied: Result<(), ApplySchemaError> = applying.await;
        let refused: Result<(), ApplySchemaError> = apply_schema(&mut client, "QuoteEvents").await;

        // Then
        applied.expect("applied");
        let error = refused.expect_err("refused");
        assert!(error.to_string().contains("'Q' at position 1"), "{error}");
        assert!(error.source().is_none());
        assert!(format!("{error:?}").contains("QuoteEvents"));
        let exists: bool = client
            .query_one("SELECT to_regclass($1) IS NOT NULL", &[&table])
            .await
            .expect("query")
            .get(0);
        assert!(exists);
    }
}
