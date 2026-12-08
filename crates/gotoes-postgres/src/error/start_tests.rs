//! Tests of `StartError`'s texts and sources, Go's, for the variants that
//! hold a failure.

use std::error::Error as _;
use std::time::Duration;

use super::read::ReadFailure;
use crate::{ReadError, StartError, StartStep, TableName};

fn table() -> TableName {
    TableName::try_from("carrier_quotes").expect("a table name")
}

/// A failure whose text is `text`.
fn failure(text: &str) -> ReadError {
    ReadError::scan("", Box::new(std::io::Error::other(text.to_owned())))
}

// Go: `endpointError` round `checkSchema`'s query failure and round
// `errNoReply` (schema_check.go, endpoint_reachability.go).
#[test]
fn given_a_check_that_failed_then_its_text_is_gos_on_the_primary() {
    let failed = StartError::Check {
        table_name: table(),
        source: ReadError::scan(
            "checking whether table carrier_quotes exists",
            Box::new(std::io::Error::other("connection refused")),
        ),
    };
    assert_eq!(
        failed.to_string(),
        "postgresstore: on endpoint primary: checking whether table carrier_quotes exists: connection refused"
    );
    assert!(
        failed
            .source()
            .is_some_and(<dyn std::error::Error>::is::<ReadError>)
    );
    let silent = StartError::Check {
        table_name: table(),
        source: ReadError::new(ReadFailure::NoReply {
            deadline: Duration::from_secs(10),
        }),
    };
    assert_eq!(
        silent.to_string(),
        "postgresstore: on endpoint primary: no reply within 10s"
    );
}

// Go: `postgresstore: start the shared reader on <table>: %w` round the
// load's own text, and round `prove contiguity of <table>: %w` and
// `prefill the buffer of <table>: %w` (lifecycle.go, shared_reader.go).
#[test]
fn given_a_reader_step_that_failed_then_its_text_names_the_table_and_the_step() {
    let reader = |step, text| StartError::Reader {
        table_name: table(),
        step,
        source: failure(text),
    };
    let prefix = "postgresstore: start the shared reader on carrier_quotes: ";
    assert_eq!(
        reader(
            StartStep::LoadWatermark,
            "load the persisted watermark: timeout"
        )
        .to_string(),
        format!("{prefix}load the persisted watermark: timeout")
    );
    assert_eq!(
        reader(StartStep::Prove, "read sequences above 0: denied").to_string(),
        format!("{prefix}prove contiguity of carrier_quotes: read sequences above 0: denied")
    );
    assert_eq!(
        reader(StartStep::Prefill, "scan a row at or below 3: bad").to_string(),
        format!("{prefix}prefill the buffer of carrier_quotes: scan a row at or below 3: bad")
    );
    assert!(reader(StartStep::Prove, "x").source().is_some());
}

// Go: `readServerRole`'s error (server_role.go): its text names the table
// and the endpoint, and its source is the query's failure.
#[test]
fn given_a_server_role_query_that_failed_then_its_text_is_gos_and_its_source_the_failure() {
    let failed = StartError::ServerRole {
        table_name: table(),
        source: failure("connection reset"),
    };
    assert_eq!(
        failed.to_string(),
        "postgresstore: ask whether the server of carrier_quotes on endpoint primary is in recovery or read-only: connection reset"
    );
    let source = failed.source().expect("the failure");
    assert_eq!(source.to_string(), "connection reset");
    assert_eq!(
        gotoes::StoreError::kind(&failed),
        gotoes::StoreErrorKind::Other
    );
}
