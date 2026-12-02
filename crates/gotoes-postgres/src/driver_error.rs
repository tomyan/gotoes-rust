//! The text of a driver error where Go writes the error of `lib/pq`.
//!
//! `tokio-postgres` writes a server error as "db error" and keeps the
//! server's message in the error's source (`PLAN.md`, section 4, "SQLSTATE
//! values"). Go's `lib/pq` writes `pq: ` and the server's message.

use std::error::Error;

#[cfg(test)]
mod tests;

/// The server's message when the server sent an error, as `lib/pq` writes
/// it without its `pq: ` prefix. Otherwise the driver's text followed by
/// each cause in its chain, separated by `: `, as Go's wrapped errors read.
pub(crate) fn cause_text(error: &tokio_postgres::Error) -> String {
    if let Some(server) = error.as_db_error() {
        return server.message().to_owned();
    }
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        text.push_str(": ");
        text.push_str(&next.to_string());
        cause = next.source();
    }
    text
}
