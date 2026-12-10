//! One round of every case, in a fixed order, each case's summary written
//! as a line of JSON. The Go harness runs the same cases in the same
//! order and writes the same lines.

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use gotoes::{EventStore, HealthReporter};
use serde_json::json;
use tokio_postgres::Config;

use crate::append::measure_appends;
use crate::error::BenchError;
use crate::live::measure_live;
use crate::stats::Summary;
use crate::targets::{memory_store, postgres_store, served, stop};

#[cfg(test)]
mod tests;

/// How many calls each case makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Plan {
    /// Appends counted in each append case.
    pub(crate) appends: usize,
    /// Events whose deliveries are counted in each live case.
    pub(crate) deliveries: usize,
    /// Calls made first in each case and not counted.
    pub(crate) warmup: usize,
}

/// The wait before each append of a live case. It gives each stream's
/// reader time to ask for its next event before the next append, so that
/// a sample measures a delivery to a reader that is waiting; the Go
/// harness waits the same.
pub(crate) const LIVE_PAUSE: Duration = Duration::from_millis(2);

/// The cases, in the order they run: appends of 1, 10 and 100 events,
/// then live delivery to 1 and to 10 streams.
const CASES: [Case; 5] = [
    Case::Append(1),
    Case::Append(10),
    Case::Append(100),
    Case::Live(1),
    Case::Live(10),
];

/// What a case measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    /// Appends of this many events a call.
    Append(usize),
    /// Delivery to this many live streams.
    Live(usize),
}

/// How a store is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transport {
    Embedded,
    Http,
}

/// Runs every case on the memory store and, when `postgres` is given, on a
/// PostgreSQL store there, each embedded and then through the server, and
/// writes each summary to `out` as it is made.
pub(crate) async fn run_all(
    plan: Plan,
    postgres: Option<&Config>,
    out: &mut impl Write,
) -> Result<(), BenchError> {
    for transport in [Transport::Embedded, Transport::Http] {
        for case in CASES {
            let store = Arc::new(memory_store()?);
            let lines = on(store, transport, case, plan).await?;
            write_lines(out, "memory", transport, &lines)?;
        }
    }
    let Some(config) = postgres else {
        return Ok(());
    };
    for transport in [Transport::Embedded, Transport::Http] {
        for case in CASES {
            let store = Arc::new(postgres_store(config).await?);
            let lines = on(Arc::clone(&store), transport, case, plan).await;
            store.close().await;
            write_lines(out, "postgres", transport, &lines?)?;
        }
    }
    Ok(())
}

/// Measures `case` on `store`, reached by `transport`.
async fn on<S: EventStore + HealthReporter + 'static>(
    store: Arc<S>,
    transport: Transport,
    case: Case,
    plan: Plan,
) -> Result<Vec<(String, Summary)>, BenchError> {
    match transport {
        Transport::Embedded => measure(store, case, plan).await,
        Transport::Http => {
            let (client, serving) = served(store).await?;
            let measured = measure(Arc::new(client), case, plan).await;
            stop(serving).await?;
            measured
        }
    }
}

/// The summaries of `case` on `store`, each with the case's name: one for
/// an append case and for one stream, two for ten streams (each delivery,
/// and each event's last delivery).
async fn measure<S: EventStore + 'static>(
    store: Arc<S>,
    case: Case,
    plan: Plan,
) -> Result<Vec<(String, Summary)>, BenchError> {
    match case {
        Case::Append(size) => {
            let samples = measure_appends(&*store, size, plan.warmup, plan.appends).await?;
            Ok(vec![(format!("append-{size}"), summary(&samples)?)])
        }
        Case::Live(streams) => {
            let deliveries =
                measure_live(store, streams, plan.warmup, plan.deliveries, LIVE_PAUSE).await?;
            let each = (format!("live-{streams}"), summary(&deliveries.each)?);
            if streams == 1 {
                return Ok(vec![each]);
            }
            let last = (format!("live-{streams}-last"), summary(&deliveries.last)?);
            Ok(vec![each, last])
        }
    }
}

fn summary(samples: &[i64]) -> Result<Summary, BenchError> {
    Summary::of(samples).ok_or_else(|| BenchError::new("a case made no samples"))
}

/// Writes each of `lines` to `out` as a line of JSON naming the harness,
/// the store, the transport and the case, with the figures in nanoseconds.
fn write_lines(
    out: &mut impl Write,
    store: &str,
    transport: Transport,
    lines: &[(String, Summary)],
) -> Result<(), BenchError> {
    let transport = match transport {
        Transport::Embedded => "embedded",
        Transport::Http => "http",
    };
    for (case, summary) in lines {
        let line = json!({
            "harness": "rust",
            "store": store,
            "transport": transport,
            "case": case,
            "count": summary.count,
            "median_ns": summary.median,
            "p90_ns": summary.p90,
            "p99_ns": summary.p99,
            "max_ns": summary.max,
        });
        writeln!(out, "{line}")
            .and_then(|()| out.flush())
            .map_err(|error| BenchError::new(format!("cannot write the results: {error}")))?;
    }
    Ok(())
}
