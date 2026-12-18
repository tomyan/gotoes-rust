//! The development server's listener and the shutdown's last steps: the
//! result of serving, the deadlines, and closing the store once serving
//! has ended.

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

// New (adversary review of 269a6e3, D3; slice T20, `reviews/H4/adversary.md`
// D8): the binary's deadlines are the requests' and the runtime's, the
// requests' is the default write timeout, and they are 15 s and 5 s, as
// their documentation says.
#[test]
fn given_the_binary_then_requests_get_the_default_write_timeout_of_15_s_and_the_runtime_5_s() {
    assert_eq!(
        (super::DEADLINES.requests, super::DEADLINES.runtime),
        (super::REQUESTS_DEADLINE, super::RUNTIME_DEADLINE)
    );
    assert_eq!(
        super::REQUESTS_DEADLINE,
        StreamSettings::DEFAULT_WRITE_TIMEOUT.get()
    );
    assert_eq!(super::REQUESTS_DEADLINE, std::time::Duration::from_secs(15));
    assert_eq!(super::RUNTIME_DEADLINE, std::time::Duration::from_secs(5));
}

/// A loopback address with a port no listener holds as this returns.
fn unused_address() -> std::net::SocketAddr {
    std::net::TcpListener::bind("127.0.0.1:0")
        .expect("a loopback port")
        .local_addr()
        .expect("an address")
}

/// Waits until the routes on `address` answer a health check, which they
/// do only once the signals are listened for (`serve`). They start and
/// answer from memory in milliseconds; the 2 s bound stays below the 5 s
/// at which nextest reports a test as slow.
fn answering(address: std::net::SocketAddr) {
    use std::io::{Read, Write};
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < until {
        if let Ok(mut socket) = std::net::TcpStream::connect(address) {
            let request =
                format!("GET /v1/health HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
            let mut answer = String::new();
            if socket.write_all(request.as_bytes()).is_ok()
                && socket.read_to_string(&mut answer).is_ok()
                && answer.starts_with("HTTP/1.1 ")
            {
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the routes on {address} did not answer within 2 s");
}

// New (slice T20; `reviews/H4/adversary.md` D8): an append in progress at
// the signal is waited for up to the requests deadline, and the runtime's
// deadline is not waited out, since the routes start no blocking work.
// The signal is sent to this test's own process, which nextest runs alone.
#[test]
fn given_an_append_in_progress_at_a_signal_then_serve_then_close_waits_the_requests_deadline() {
    use std::io::Write;
    use std::time::{Duration, Instant};
    let address = unused_address();
    let deadlines = super::Deadlines {
        requests: Duration::from_millis(300),
        runtime: Duration::from_secs(3),
    };
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("a runtime");
        let store = Arc::new(MemoryStore::new());
        let _ = done.send(super::serve_then_close(runtime, &store, address, deadlines));
    });
    answering(address);
    let mut append = std::net::TcpStream::connect(address).expect("a connection");
    write!(
        append,
        "POST /v1/events HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{\"aggregate"
    )
    .expect("part of the request is sent");
    // Time for the server to accept the connection and read the request's
    // head, which on loopback takes well under a millisecond, so that the
    // append is in progress at the signal (as in the binary's own signal
    // test, `tests/signals/cases.rs`).
    std::thread::sleep(Duration::from_millis(100));

    let signalled = Instant::now();
    let killed = std::process::Command::new("kill")
        .args(["-TERM", &std::process::id().to_string()])
        .status()
        .expect("kill runs");
    assert!(killed.success());
    // Above the 3 s the runtime deadline would take if it were waited
    // out, and below the 10 s at which nextest kills a test.
    let result = finished
        .recv_timeout(Duration::from_secs(5))
        .expect("serving and the close end");
    let took = signalled.elapsed();

    assert_eq!(result, Ok(()));
    assert!(took >= Duration::from_millis(300), "{took:?}");
    // Below the runtime deadline (3 s), with 1.7 s above the requests
    // deadline for the shutdown's own steps, which take milliseconds.
    assert!(took < Duration::from_secs(2), "{took:?}");
    drop(append);
}
