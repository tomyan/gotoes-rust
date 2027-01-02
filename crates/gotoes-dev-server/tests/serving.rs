//! The built binary serves the routes on the loopback address it is given.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// How long a read from the binary or its socket may wait: it starts and
/// answers from memory in milliseconds, and this stays below the 5 s at
/// which nextest reports a test as slow.
const READ_DEADLINE: Duration = Duration::from_secs(2);

#[cfg(test)]
#[path = "support/binary.rs"]
mod binary;

use binary::Running;

#[test]
fn given_a_loopback_address_then_the_binary_answers_an_append() {
    let (_running, _messages, address) = Running::start(READ_DEADLINE, None);
    assert!(address.starts_with("127.0.0.1:"), "{address}");

    let body = r#"{"aggregate_type": "delivery", "aggregate_id": "delivery-1", "schema_type": "quote_received_v1", "data": {"carrier": "acme"}}"#;
    let mut socket = TcpStream::connect(&address).expect("a connection");
    socket
        .set_read_timeout(Some(READ_DEADLINE))
        .expect("a deadline");
    write!(
        socket,
        "POST /v1/events HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is sent");
    let mut answer = String::new();
    socket.read_to_string(&mut answer).expect("the answer");
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    assert!(answer.ends_with(r#"{"seq":1}"#), "{answer}");
}
