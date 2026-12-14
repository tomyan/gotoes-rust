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

// New (adversary review of 269a6e3, D5): serving that ends at the
// deadline after a signal is a success, as in time is; a failure is its
// message.
#[test]
fn given_each_way_serving_ends_then_the_serving_result_is_as_the_row_says() {
    use super::serving_result;
    use crate::shutdown::Ended;
    assert_eq!(serving_result(Ended::InTime), Ok(()));
    assert_eq!(serving_result(Ended::AtDeadline), Ok(()));
    assert_eq!(
        serving_result(Ended::Failed("refused".to_owned())),
        Err("refused".to_owned())
    );
}

// New (adversary review of 269a6e3, D3): the deadlines are the default
// write timeout and 5 s, as their documentation says.
#[test]
fn given_the_binary_then_its_deadlines_are_15_s_and_5_s() {
    assert_eq!(
        super::REQUESTS_DEADLINE,
        StreamSettings::DEFAULT_WRITE_TIMEOUT.get()
    );
    assert_eq!(super::REQUESTS_DEADLINE, std::time::Duration::from_secs(15));
    assert_eq!(super::RUNTIME_DEADLINE, std::time::Duration::from_secs(5));
}

// New (adversary review of 269a6e3, D2): a route still running when
// serving ends is dropped by the runtime's shutdown, so that nothing holds
// the store, which is then closed, and the shutdown succeeds.
#[test]
fn given_a_route_still_holding_the_store_then_close_after_drops_it_and_closes_the_store() {
    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let store = Arc::new(MemoryStore::new());
    let route = Arc::clone(&store);
    runtime.spawn(async move {
        std::future::pending::<()>().await;
        drop(route);
    });

    let result = super::close_after(runtime, &store, Ok(()), std::time::Duration::from_secs(2));

    assert_eq!(result, Ok(()));
    assert_eq!(Arc::strong_count(&store), 1);
    assert!(matches!(
        store.start(),
        Err(gotoes_memorystore::StartError::Closed)
    ));
}
