//! Tests of the listener's settings. The tests of its connection are in
//! `database_tests/listener_tests.rs`.

use std::time::Duration;

use tokio_postgres::NoTls;

use super::listener_config;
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
