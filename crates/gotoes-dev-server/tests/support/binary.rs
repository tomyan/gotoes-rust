//! The built binary run as a child process, killed when the test ends:
//! `serving.rs` and the signal suite include this file with `#[path]`
//! (twelfth factoring review, finding 149).

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStderr, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Kills the binary when the test ends, whatever its outcome.
pub(crate) struct Running(pub(crate) Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Running {
    /// Runs the binary on a loopback port, and returns it, the lines it
    /// writes to standard error after the first, and the address it
    /// listens on, which the first line must give within `deadline`.
    pub(crate) fn start(deadline: Duration) -> (Self, mpsc::Receiver<String>, String) {
        let child = Command::new(env!("CARGO_BIN_EXE_gotoes-dev-server"))
            .arg("127.0.0.1:0")
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary runs");
        let mut running = Self(child);
        let messages = lines(running.0.stderr.take().expect("standard error"));
        let line = messages
            .recv_timeout(deadline)
            .expect("a line within its deadline");
        let address = line
            .strip_prefix("gotoes-dev-server: listening on http://")
            .expect("the address it listens on")
            .to_owned();
        (running, messages, address)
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
