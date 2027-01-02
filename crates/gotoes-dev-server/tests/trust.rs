//! The built binary listens on an address that is not loopback when
//! `GOTOES_DEV_SERVER_TRUST` is `every-caller`, and writes a warning that no
//! caller is checked; on a loopback address it writes none (`MAPPING.md`
//! "Off loopback with an explicit opt-in (slice H5)", decision 89). No Go
//! test: Go has no server binary at `d9c89c7`.

use std::time::Duration;

/// How long a read from the binary or its socket may wait: it starts and
/// answers from memory in milliseconds, and this stays below the 5 s at
/// which nextest reports a test as slow.
const READ_DEADLINE: Duration = Duration::from_secs(2);

#[cfg(test)]
#[path = "support/binary.rs"]
mod binary;

use binary::{Running, listening_address};

/// The requests and reads the tests make, in a test module so that they
/// may `expect` as the tests do.
#[cfg(test)]
mod helpers {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::mpsc::Receiver;

    use super::READ_DEADLINE;

    /// Appends a delivery quote to the routes on `address` and returns the
    /// answer.
    pub(crate) fn append(address: &str) -> String {
        let body = r#"{"aggregate_type": "delivery", "aggregate_id": "delivery-1", "schema_type": "quote_received_v1", "data": {"carrier": "acme"}}"#;
        let mut socket = TcpStream::connect(address).expect("a connection");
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
        answer
    }

    pub(crate) fn next_line(messages: &Receiver<String>) -> String {
        messages
            .recv_timeout(READ_DEADLINE)
            .expect("a line within its deadline")
    }

    /// Checks that the binary on loopback answers an append and writes no
    /// line after its first, the `listening on` line, which `address` came
    /// from: no warning before it, as its parse shows, and none after.
    pub(crate) fn answers_with_no_warning(messages: &Receiver<String>, address: &str) {
        assert!(address.starts_with("127.0.0.1:"), "{address}");
        let answer = append(address);
        assert!(answer.ends_with(r#"{"seq":1}"#), "{answer}");
        assert!(
            messages.try_recv().is_err(),
            "no other line after an append"
        );
    }
}

use helpers::{answers_with_no_warning, append, next_line};

#[test]
fn given_every_caller_and_0_0_0_0_then_the_binary_warns_listens_and_answers() {
    let (_running, messages) = Running::spawn("0.0.0.0:0", Some("every-caller"), None);

    let warning = next_line(&messages);
    let bound = warning
        .strip_prefix("gotoes-dev-server: warning: no caller is checked: ")
        .and_then(|rest| {
            rest.strip_suffix(
                " is not a loopback address, and GOTOES_DEV_SERVER_TRUST=every-caller is set",
            )
        })
        .unwrap_or_else(|| panic!("the warning: {warning}"))
        .to_owned();
    let port = bound
        .strip_prefix("0.0.0.0:")
        .unwrap_or_else(|| panic!("the address bound: {bound}"));
    assert_ne!(port, "0", "the warning names the port bound");
    assert_eq!(listening_address(&next_line(&messages)), bound);

    let answer = append(&format!("127.0.0.1:{port}"));
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    assert!(answer.ends_with(r#"{"seq":1}"#), "{answer}");
}

#[test]
fn given_a_loopback_address_without_the_opt_in_then_the_binary_writes_no_warning() {
    let (_running, messages, address) = Running::start(READ_DEADLINE, None);
    answers_with_no_warning(&messages, &address);
}

#[test]
fn given_a_loopback_address_with_every_caller_then_the_binary_writes_no_warning() {
    let (_running, messages) = Running::spawn("127.0.0.1:0", Some("every-caller"), None);
    let address = listening_address(&next_line(&messages));
    answers_with_no_warning(&messages, &address);
}
