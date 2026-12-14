//! The cases of the signal suite (`main.rs`).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long a read from the binary or its socket, or its exit, may take:
/// it starts, answers from memory and shuts down in milliseconds, and this
/// stays below the 5 s at which nextest reports a test as slow.
const DEADLINE: Duration = Duration::from_secs(2);

/// Kills the binary when the test ends, whatever its outcome.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The lines the binary writes to standard error, read on a thread of
/// their own.
fn lines(stderr: ChildStderr) -> mpsc::Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines() {
            let Ok(line) = line else { return };
            if sender.send(line).is_err() {
                return;
            }
        }
    });
    receiver
}

/// The binary's exit status, waiting at most `deadline` for it.
fn exit_within(child: &mut Child, deadline: Duration) -> Option<ExitStatus> {
    let until = Instant::now() + deadline;
    while Instant::now() < until {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

/// Runs the binary, and returns it, the lines it writes to standard
/// error after the first, and the address it listens on.
fn started() -> (Running, mpsc::Receiver<String>, String) {
    let child = Command::new(env!("CARGO_BIN_EXE_gotoes-dev-server"))
        .arg("127.0.0.1:0")
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary runs");
    let mut running = Running(child);
    let messages = lines(running.0.stderr.take().expect("standard error"));
    let line = messages
        .recv_timeout(DEADLINE)
        .expect("a line within its deadline");
    let address = line
        .strip_prefix("gotoes-dev-server: listening on http://")
        .expect("the address it listens on")
        .to_owned();
    (running, messages, address)
}

/// Sends `signal` to the binary.
fn send(running: &Running, signal: &str) {
    let killed = Command::new("kill")
        .args([&format!("-{signal}"), &running.0.id().to_string()])
        .status()
        .expect("kill runs");
    assert!(killed.success());
}

/// Runs the binary, opens a live stream, sends `signal` and checks the
/// shutdown.
fn shuts_down_on(signal: &str) {
    let (mut running, messages, address) = started();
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

    send(&running, signal);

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
    let (mut running, messages, address) = started();
    let mut socket = TcpStream::connect(&address).expect("a connection");
    write!(
        socket,
        "POST /v1/events HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{\"aggregate"
    )
    .expect("part of the request is sent");
    std::thread::sleep(Duration::from_millis(100));
    send(&running, "TERM");
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        running.0.try_wait().expect("the binary's state").is_none(),
        "the binary did not wait for the request"
    );

    send(&running, "TERM");

    let status = exit_within(&mut running.0, DEADLINE).expect("the binary exits at once");
    assert_eq!(status.code(), Some(1), "{status}");
    // The reader thread ends at the pipe's end, once the binary has exited.
    let said: Vec<String> = messages.iter().collect();
    assert_eq!(
        said,
        ["gotoes-dev-server: a second signal: exiting at once"]
    );
}
