//! The development server's listener.

use std::sync::Arc;

use gotoes_memorystore::MemoryStore;
use gotoes_server::{Server, StreamSettings};
use tokio::net::TcpListener;

use super::listen;

#[tokio::test]
async fn given_the_server_then_its_listener_times_out_writes_after_the_default_write_timeout() {
    let server = Server::new(Arc::new(MemoryStore::new()));
    let bound = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let listener = listen(&server, bound);
    let timeout = format!("{:?}", StreamSettings::DEFAULT_WRITE_TIMEOUT);
    assert!(
        format!("{listener:?}").contains(&format!("timeout: {timeout}")),
        "{listener:?}"
    );
}

// New (slice H4): the store is held by a route while anything but the
// binary holds it.
#[test]
fn given_a_store_held_once_or_twice_then_only_twice_is_held_by_a_route() {
    let store = Arc::new(MemoryStore::new());
    assert!(!super::held_by_a_route(&store));
    let route = Arc::clone(&store);
    assert!(super::held_by_a_route(&store));
    drop(route);
}

// New (slice H4): the shutdown fails when serving failed, or when a route
// still held the store; otherwise it succeeds.
#[test]
fn given_each_ending_and_hold_then_the_shutdown_result_is_as_the_row_says() {
    use super::shutdown_result;
    assert_eq!(shutdown_result(Ok(()), false), Ok(()));
    assert_eq!(
        shutdown_result(Ok(()), true),
        Err("a route still held the store when it was closed".to_owned())
    );
    assert_eq!(
        shutdown_result(Err("refused".to_owned()), false),
        Err("refused".to_owned())
    );
    assert_eq!(
        shutdown_result(Err("refused".to_owned()), true),
        Err("refused".to_owned())
    );
}
