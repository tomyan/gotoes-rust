//! The cases of the signal suite (`main.rs`).

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// How long a read from the binary or its socket, or its exit, may take:
/// it starts, answers from memory and shuts down in milliseconds, and this
/// stays below the 5 s at which nextest reports a test as slow.
const DEADLINE: Duration = Duration::from_secs(2);

#[path = "../support/binary.rs"]
mod binary;
#[path = "../support/signal.rs"]
mod signal;

use binary::Running;
use signal::{exit_within, send};

/// Runs the binary, opens a live stream, sends `signal` and checks the
/// shutdown.
fn shuts_down_on(signal: &str) {
    let (mut running, messages, address) = Running::start(DEADLINE, None);
    let mut socket = TcpStream::connect(&address).expect("a connection");
    socket.set_read_timeout(Some(DEADLINE)).expect("a deadline");
    write!(
        socket,
        "GET /v1/events/stream?query=%7B%7D HTTP/1.1\r\nHost: {address}\r\n\r\n"
    )
    .expect("the request is sent");
    let mut head = vec![0; 4096];
    let read = socket.read(&mut head).expect("the head");
    let head = String::from_utf8_lossy(&head[..read]).into_owned();
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");

    send(running.0.id(), signal);

    let mut rest = Vec::new();
    socket
        .read_to_end(&mut rest)
        .expect("the connection closes");
    let rest = String::from_utf8_lossy(&rest);
    assert!(!rest.contains("gotoes.error"), "{rest}");
    let status = exit_within(&mut running.0, DEADLINE).expect("the binary exits");
    assert_eq!(status.code(), Some(0), "{status}");
    // The reader thread ends at the pipe's end, once the binary has exited.
    let said: Vec<String> = messages.iter().collect();
    assert_eq!(said, ["gotoes-dev-server: shut down"]);
}

// New (module comment).
#[test]
fn given_a_live_stream_when_the_binary_receives_sigterm_then_the_stream_closes_with_no_error_and_it_exits_0()
 {
    shuts_down_on("TERM");
}

// New (module comment).
#[test]
fn given_a_live_stream_when_the_binary_receives_sigint_then_the_stream_closes_with_no_error_and_it_exits_0()
 {
    shuts_down_on("INT");
}

// New (cold review of 6de70d9, F2): a second signal while a request is in
// progress exits at once with status 1. The request is an append whose
// body has not all arrived, which the shutdown waits for up to 15 s.
#[test]
fn given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once() {
    let (mut running, messages, address) = Running::start(DEADLINE, None);
    let mut socket = TcpStream::connect(&address).expect("a connection");
    write!(
        socket,
        "POST /v1/events HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{\"aggregate"
    )
    .expect("part of the request is sent");
    std::thread::sleep(Duration::from_millis(100));
    send(running.0.id(), "TERM");
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        running.0.try_wait().expect("the binary's state").is_none(),
        "the binary did not wait for the request"
    );

    send(running.0.id(), "TERM");

    let status = exit_within(&mut running.0, DEADLINE).expect("the binary exits at once");
    assert_eq!(status.code(), Some(1), "{status}");
    // The reader thread ends at the pipe's end, once the binary has exited.
    let said: Vec<String> = messages.iter().collect();
    assert_eq!(
        said,
        ["gotoes-dev-server: a second signal: exiting at once"]
    );
}
