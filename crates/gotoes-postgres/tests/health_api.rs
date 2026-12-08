//! The public items of slice E6, used as an application uses them: the
//! reader failure handler and the health change handler, the store's
//! `Health`, and the level Go's default handler logs a failure at.

use gotoes::{Health, HealthCondition, HealthReporter, HealthState};
use gotoes_postgres::{LogLevel, PostgresStore, ReaderFailure, TableName};
use tokio_postgres::NoTls;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// What an application's reader failure handler writes for `failure`.
fn logged(failure: &ReaderFailure) -> String {
    let level = match failure.log_level() {
        LogLevel::Warn => "warn",
        LogLevel::Error => "error",
        _ => "other",
    };
    format!("{level} {}: {}", failure.log_message(), failure.cause)
}

#[test]
fn given_the_two_handlers_then_a_store_is_built_with_them_and_reports_its_health() -> TestResult {
    let table = TableName::try_from("carrier_quotes")?;
    let config = "host=localhost user=quotes dbname=quotes".parse()?;
    let mut written = Vec::new();
    let store = PostgresStore::new(config, NoTls, table)
        .with_reader_failure_handler(move |failure| written.push(logged(&failure)))
        .with_health_change_handler(|health: Health| drop(health));
    let reporter: &dyn HealthReporter = &store;
    let health = reporter.health();
    assert_eq!(health.state, HealthState::Failed);
    assert_eq!(health.reasons[0].condition, HealthCondition::NotStarted);
    Ok(())
}

#[test]
fn given_the_log_levels_then_warn_is_below_error_and_each_has_slogs_name() {
    assert!(LogLevel::Warn < LogLevel::Error);
    assert_eq!(
        [LogLevel::Warn, LogLevel::Error].map(|level| level.to_string()),
        ["WARN", "ERROR"]
    );
}
