//! The built binary serves a `SQLite` store on the file that
//! `GOTOES_DEV_SERVER_SQLITE_FILE` names, whose events outlive the process;
//! refuses an empty value with exit status 2, after the address and the
//! trust variable and before the runtime; and ends with exit status 1 on a
//! file the store cannot open, before anything listens (`MAPPING.md` Area
//! S, slice SQ4). No Go test: Go has no server binary at `8fb72a1`.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

/// How long a read from the binary or its socket, or its exit, may take:
/// it opens its file, starts, answers and shuts down in milliseconds, and
/// this stays below the 5 s at which nextest reports a test as slow.
const DEADLINE: Duration = Duration::from_secs(2);

/// The variable's text when it is empty.
const EMPTY: &str = "gotoes-dev-server: GOTOES_DEV_SERVER_SQLITE_FILE is empty: set it to the path of a SQLite database file, or unset it to serve a memory store\n";

#[cfg(test)]
#[path = "support/binary.rs"]
mod binary;
#[cfg(test)]
#[path = "support/signal.rs"]
mod signal;
#[cfg(test)]
#[path = "../../gotoes-sqlite/tests/support/temp_path.rs"]
mod temp_path;

use binary::Running;
use signal::{exit_within, send};
use temp_path::TempPath;

/// The binary run to its exit on `address`, with the trust variable set to
/// `trust` when it is given, and the file variable to `file`.
#[cfg(test)]
fn run(address: &str, trust: Option<&str>, file: &std::ffi::OsStr) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gotoes-dev-server"));
    command
        .arg(address)
        .env("GOTOES_DEV_SERVER_SQLITE_FILE", file);
    match trust {
        Some(value) => command.env("GOTOES_DEV_SERVER_TRUST", value),
        None => command.env_remove("GOTOES_DEV_SERVER_TRUST"),
    };
    command.output().expect("the binary runs")
}

/// The sequence the binary at `address` gives a new event, from the
/// answer's body `{"seq":N}`.
#[cfg(test)]
fn append(address: &str) -> String {
    let body = r#"{"aggregate_type": "delivery", "aggregate_id": "delivery-1", "schema_type": "quote_received_v1", "data": {"carrier": "acme"}}"#;
    let mut socket = TcpStream::connect(address).expect("a connection");
    socket.set_read_timeout(Some(DEADLINE)).expect("a deadline");
    write!(
        socket,
        "POST /v1/events HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is sent");
    let mut answer = String::new();
    socket.read_to_string(&mut answer).expect("the answer");
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    answer.rsplit("\r\n").next().unwrap_or_default().to_owned()
}

/// Runs the binary on `file`, appends one event, and shuts it down with
/// SIGTERM: the sequence the event was given.
#[cfg(test)]
fn append_then_shut_down(file: &Path) -> String {
    let (mut running, messages, address) = Running::start(DEADLINE, Some(file));
    let seq = append(&address);
    send(running.0.id(), "TERM");
    let status = exit_within(&mut running.0, DEADLINE).expect("the binary exits");
    assert_eq!(status.code(), Some(0), "{status}");
    let said: Vec<String> = messages.iter().collect();
    assert_eq!(said, ["gotoes-dev-server: shut down"]);
    seq
}

#[test]
fn given_a_file_then_its_events_outlive_the_binary_and_the_next_one_serves_them() {
    let file = TempPath::new("dev-server-restart");
    assert_eq!(append_then_shut_down(&file.0), r#"{"seq":1}"#);
    assert!(file.0.exists(), "the file was made");
    assert_eq!(append_then_shut_down(&file.0), r#"{"seq":2}"#);
}

#[test]
fn given_an_empty_value_then_the_binary_exits_with_status_2_before_it_listens() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let address = taken.local_addr().expect("an address").to_string();
    let output = run(&address, None, "".as_ref());
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&output.stderr), EMPTY);
    assert!(output.stdout.is_empty());
}

#[test]
fn given_an_empty_value_and_a_refused_address_or_trust_then_those_are_refused_first() {
    let address = run("0.0.0.0:8080", None, "".as_ref());
    assert_eq!(address.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&address.stderr);
    assert!(stderr.contains("is not a loopback address"), "{stderr}");
    let trust = run("127.0.0.1:0", Some("nobody"), "".as_ref());
    assert_eq!(trust.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&trust.stderr);
    assert!(
        stderr.starts_with("gotoes-dev-server: GOTOES_DEV_SERVER_TRUST is \"nobody\""),
        "{stderr}"
    );
}

#[test]
fn given_a_file_the_store_cannot_open_then_the_binary_exits_with_status_1_before_it_listens() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let address = taken.local_addr().expect("an address").to_string();
    let not_a_database = TempPath::new("dev-server-not-a-database");
    std::fs::write(&not_a_database.0, [b'x'; 4096]).expect("a file that is not a database");
    let missing = std::env::temp_dir().join("gotoes-dev-server-no-such-directory/quotes.db");
    for (file, error) in [
        (&not_a_database.0, "sqlite: open: file is not a database"),
        (&missing, "sqlite: open: "),
    ] {
        let output = run(&address, None, file.as_os_str());
        assert_eq!(output.status.code(), Some(1), "{}", file.display());
        let stderr = String::from_utf8_lossy(&output.stderr);
        let prefix = format!("gotoes-dev-server: {}: {error}", file.display());
        assert!(stderr.starts_with(&prefix), "{stderr}");
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
    }
}
