//! GoToES latency measurements (`PLAN.md` phase H): append latency, one
//! event at a time and in batches of 10 and 100, and live-delivery
//! latency to one and to ten streams, on the memory store and on
//! PostgreSQL, each embedded and through the server and its client.
//!
//! ```text
//! cargo run --release -p gotoes-bench -- [--postgres-host DIR] [...]
//! ```
//!
//! Each case's summary is written to standard output as a line of JSON,
//! in nanoseconds. Without `--postgres-host` only the memory store is
//! measured. The Go harness in `bench/go/` measures the same cases on the
//! Go store; `docs/measurements/` holds the reports and how to make them.
//! A failure ends the run with exit status 1 and a sentence on standard
//! error; bad options end it with exit status 2.

mod append;
#[cfg(test)]
mod database_tests;
mod deadline;
mod error;
mod live;
mod options;
mod quote;
#[cfg(test)]
mod round_tests;
mod run;
mod stats;
mod targets;
#[cfg(test)]
mod test_store_tests;

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let options = match options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(refusal) => {
            report(&format!("gotoes-bench: {refusal}"));
            return ExitCode::from(2);
        }
    };
    // The cases run in a task on one of the runtime's workers, as the
    // readers they wake do, and as the Go harness's cases run in a
    // goroutine; not on the main thread, which is outside the workers.
    let options::Options { plan, postgres } = options;
    let measuring =
        tokio::spawn(
            async move { run::run_all(plan, postgres.as_ref(), &mut std::io::stdout()).await },
        );
    let failure = match measuring.await {
        Ok(Ok(())) => return ExitCode::SUCCESS,
        Ok(Err(error)) => error.to_string(),
        Err(error) => format!("the measuring task failed: {error}"),
    };
    report(&format!("gotoes-bench: {failure}"));
    ExitCode::FAILURE
}

/// Writes a line to standard error, where a program's messages to the
/// person running it go.
#[expect(
    clippy::print_stderr,
    reason = "a binary's messages to the person running it are its standard error"
)]
fn report(line: &str) {
    eprintln!("{line}");
}
