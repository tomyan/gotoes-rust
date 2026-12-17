//! Sending a process a signal and waiting for its exit: the signal suite
//! includes this file with `#[path]` (twelfth factoring review, finding
//! 149).

use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

/// Sends `signal` (`TERM`, `INT`) to the process `id`.
pub(crate) fn send(id: u32, signal: &str) {
    let killed = Command::new("kill")
        .args([&format!("-{signal}"), &id.to_string()])
        .status()
        .expect("kill runs");
    assert!(killed.success());
}

/// The exit status of `child`, waiting at most `deadline` for it, polled
/// every 10 ms.
pub(crate) fn exit_within(child: &mut Child, deadline: Duration) -> Option<ExitStatus> {
    let until = Instant::now() + deadline;
    while Instant::now() < until {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}
