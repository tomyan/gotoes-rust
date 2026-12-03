//! The notification an append sends, and the statement that listens for
//! it. Nothing here runs a statement.
//!
//! Ported from Go's `postgresstore/notification_channel.go`. Go's store
//! writes no `LISTEN` text: its driver, lib/pq, does
//! (`postgresstore/notification_listener.go` calls `Listen(channel)`), and
//! [`listen_statement`] is the text lib/pq v1.10.9 sends.
//!
//! A reader treats a notification as a wake-up only and does not read its
//! payload, so there is no function here that reads one: Go has none.

use crate::TableName;
use crate::bound_statement::{BoundStatement, Parameter};

/// The `LISTEN`/`NOTIFY` channel for appends to the table: the table name,
/// so a listener wakes only for its own table. Go's
/// `Store.notificationChannel` (`notification_channel.go`).
pub(crate) fn notification_channel(table_name: &TableName) -> &str {
    table_name.as_str()
}

/// The statement that sends a notification. Parameters: `$1` the channel,
/// `$2` the payload, both text. From Go's `notifyCommitted`.
pub(crate) const NOTIFY_SQL: &str = "SELECT pg_notify($1, $2)";

/// The one notification a committed append of the sequences `seqs` sends on
/// `table_name`'s channel ([`notification_channel`]): [`NOTIFY_SQL`] with the channel and, as the payload,
/// the highest of `seqs` in decimal. A batch of ten events sends one
/// notification, not ten. `None` when `seqs` is empty: nothing is sent.
/// The statement of Go's `notifyCommitted`.
pub(crate) fn notify_statement(table_name: &TableName, seqs: &[i64]) -> Option<BoundStatement> {
    let highest = notified_sequence(seqs)?;
    Some(BoundStatement {
        sql: NOTIFY_SQL.to_owned(),
        parameters: vec![
            Parameter::Text(notification_channel(table_name).to_owned()),
            Parameter::Text(highest.to_string()),
        ],
    })
}

/// The sequence the notification of a committed append of `seqs` carries:
/// the highest of them. `None` when `seqs` is empty.
pub(crate) fn notified_sequence(seqs: &[i64]) -> Option<i64> {
    seqs.iter().copied().max()
}

/// The statement that listens on `channel`: `LISTEN` and the channel as a
/// quoted identifier. What lib/pq v1.10.9 sends for `Listen(channel)`
/// (`notify.go`, `ListenerConn.Listen`).
pub(crate) fn listen_statement(channel: &str) -> String {
    format!("LISTEN {}", quote_identifier(channel))
}

/// `name` as a quoted SQL identifier: cut at its first NUL, each `"`
/// doubled, between `"`. lib/pq v1.10.9's `QuoteIdentifier` (`conn.go`).
fn quote_identifier(name: &str) -> String {
    let name = name.split('\0').next().unwrap_or(name);
    format!("\"{}\"", name.replace('"', "\"\""))
}

#[cfg(test)]
mod tests;
