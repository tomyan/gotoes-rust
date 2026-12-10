//! Tests of the listener's settings. The tests of its connection are in
//! `database_tests/listener_tests.rs`.

use std::time::Duration;

use std::sync::Arc;

use tokio::sync::Notify;
use tokio_postgres::NoTls;

use super::keep::next_wait;
use super::{Ended, NoReply, Target, listener_config};
use crate::connector::Connector;

// Go: TestListenerDialer_GivenATCPConnection_SetsTheUserTimeoutAndKeepalive
#[test]
fn the_listeners_connection_has_the_user_timeout_keepalive_and_connect_deadline() {
    let store_config: tokio_postgres::Config = "host=localhost user=quotes connect_timeout=60"
        .parse()
        .expect("a configuration");
    let config = listener_config(&Connector::new(store_config, NoTls));
    assert_eq!(
        config.get_tcp_user_timeout(),
        Some(&Duration::from_secs(10))
    );
    assert_eq!(config.get_connect_timeout(), Some(&Duration::from_secs(10)));
    assert!(config.get_keepalives());
    assert_eq!(config.get_keepalives_idle(), Duration::from_secs(30));
    assert_eq!(
        config.get_keepalives_interval(),
        Some(Duration::from_secs(10))
    );
    assert_eq!(config.get_keepalives_retries(), Some(3));
    assert_eq!(config.get_user(), Some("quotes"));
}

// No Go test: lib/pq's wait between failed attempts, 10 s doubling to a
// minute (`listenerMain`).
#[test]
fn the_wait_after_a_failed_attempt_doubles_up_to_a_minute() {
    let waits: Vec<u64> =
        std::iter::successors(Some(Duration::from_secs(10)), |wait| Some(next_wait(*wait)))
            .take(5)
            .map(|wait| wait.as_secs())
            .collect();
    assert_eq!(waits, [10, 20, 40, 60, 60]);
}

// No Go test: the texts of the listener's own failures, which a warning
// writes. Go's is `no reply within 10s` (`deadlineConn.Read`); the whole
// attempt's deadline here is 20 s (MAPPING.md, the listener row; TIDY.md,
// "2026-12-06, slice E5", item 3).
#[test]
fn the_listeners_own_failures_say_what_happened() {
    assert_eq!(NoReply.to_string(), "no reply within 20s");
    assert_eq!(Ended.to_string(), "the server ended the connection");
}

// No Go test: the settings are written with the password hidden, and the
// target names its table.
#[test]
fn the_connector_and_the_target_are_written_without_the_password() {
    let config: tokio_postgres::Config = "host=localhost user=quotes password=secret"
        .parse()
        .expect("a configuration");
    let connector = Connector::new(config, NoTls);
    let written = format!("{connector:?}");
    assert!(
        written.starts_with("Connector { config: Config {"),
        "{written}"
    );
    assert!(!written.contains("secret"), "{written}");
    let target = Target {
        connector,
        table_name: crate::TableName::try_from("carrier_quotes").expect("a table name"),
        wake: Arc::new(Notify::new()),
        report: Arc::new(|_, _| {}),
        clock: gotoes::SystemClock,
    };
    let written = format!("{target:?}");
    assert!(
        written.starts_with("Target { table_name: TableName(\"carrier_quotes\")"),
        "{written}"
    );
}
