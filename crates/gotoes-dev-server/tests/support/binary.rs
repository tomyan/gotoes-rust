//! The built binary run as a child process, killed when the test ends:
//! `serving.rs`, `sqlite_file.rs` and the signal suite include this file
//! with `#[path]` (twelfth factoring review, finding 149).

use std::io::{BufRead, BufReader};
use std::path::Path;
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
    /// Runs the binary on a loopback port, serving the `SQLite` store on
    /// `file` when it is given (`GOTOES_DEV_SERVER_SQLITE_FILE`) and the
    /// memory store otherwise, and returns it, the lines it writes to
    /// standard error after the first, and the address it listens on,
    /// which the first line must give within `deadline`.
    pub(crate) fn start(
        deadline: Duration,
        file: Option<&Path>,
    ) -> (Self, mpsc::Receiver<String>, String) {
        let (running, messages) = Self::spawn("127.0.0.1:0", None, file);
        let line = messages
            .recv_timeout(deadline)
            .expect("a line within its deadline");
        let address = listening_address(&line);
        (running, messages, address)
    }

    /// Runs the binary on `address`, with `GOTOES_DEV_SERVER_TRUST` set to
    /// `trust` and `GOTOES_DEV_SERVER_SQLITE_FILE` to `file`, each when it
    /// is given and removed otherwise, and returns it and every line it
    /// writes to standard error.
    pub(crate) fn spawn(
        address: &str,
        trust: Option<&str>,
        file: Option<&Path>,
    ) -> (Self, mpsc::Receiver<String>) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_gotoes-dev-server"));
        command.arg(address).stderr(Stdio::piped());
        match trust {
            Some(value) => command.env("GOTOES_DEV_SERVER_TRUST", value),
            None => command.env_remove("GOTOES_DEV_SERVER_TRUST"),
        };
        match file {
            Some(path) => command.env("GOTOES_DEV_SERVER_SQLITE_FILE", path),
            None => command.env_remove("GOTOES_DEV_SERVER_SQLITE_FILE"),
        };
        let mut running = Self(command.spawn().expect("the binary runs"));
        let messages = lines(running.0.stderr.take().expect("standard error"));
        (running, messages)
    }
}

/// The address a `listening on` line gives.
pub(crate) fn listening_address(line: &str) -> String {
    line.strip_prefix("gotoes-dev-server: listening on http://")
        .unwrap_or_else(|| panic!("the address it listens on: {line}"))
        .to_owned()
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
