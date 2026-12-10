//! Whether a check's failure means the endpoint could not be reached,
//! rather than that it answered and failed. Go: `isUnreachable` on the
//! error of `checkEndpoint` (`endpoint_reachability.go`) at commit d9c89c7.

use std::error::Error;

use crate::StartError;
use crate::error_class::{ErrorFacts, ErrorKind, is_unreachable};

/// The facts `is_unreachable` inspects, found along `error`'s chain: the
/// first SQLSTATE the server sent, and each other property Go tests.
/// Go's `net.Error` is any I/O error here, which the driver gives for a
/// connection that could not be made, was refused, reset or timed out;
/// Go's `io.EOF` a connection the driver found closed; and the check's
/// deadline passing while it waited for the pool, the pool's time-out.
fn facts_of(error: &(dyn Error + 'static)) -> (Option<String>, Vec<ErrorKind>) {
    let mut sqlstate = None;
    let mut kinds = Vec::new();
    let mut cause = Some(error);
    while let Some(next) = cause {
        if let Some(driver) = next.downcast_ref::<tokio_postgres::Error>() {
            if driver.is_closed() {
                kinds.push(ErrorKind::EndOfFile);
            }
            if sqlstate.is_none() {
                sqlstate = driver.code().map(|code| code.code().to_owned());
            }
        }
        if let Some(io) = next.downcast_ref::<std::io::Error>() {
            kinds.push(ErrorKind::Network);
            kinds.extend(io_kind(io.kind()));
        }
        if let Some(deadpool_postgres::PoolError::Timeout(_)) =
            next.downcast_ref::<deadpool_postgres::PoolError>()
        {
            kinds.push(ErrorKind::DeadlineExceeded);
        }
        if next
            .downcast_ref::<crate::ReadError>()
            .is_some_and(crate::ReadError::is_no_reply)
        {
            kinds.push(ErrorKind::NoReply);
        }
        cause = next.source();
    }
    (sqlstate, kinds)
}

/// The kind Go's `errors.Is` finds for an I/O error of `kind`.
const fn io_kind(kind: std::io::ErrorKind) -> Option<ErrorKind> {
    match kind {
        std::io::ErrorKind::ConnectionRefused => Some(ErrorKind::ConnectionRefused),
        std::io::ErrorKind::ConnectionReset => Some(ErrorKind::ConnectionReset),
        std::io::ErrorKind::UnexpectedEof => Some(ErrorKind::UnexpectedEndOfFile),
        _ => None,
    }
}

/// Whether the checks at `start` or at a reconnect failed with `error`
/// because the endpoint could not be reached: then it is marked down and
/// `start` goes on. A refusal of the table (missing or different) is a
/// failed check. A SQLSTATE shorter than two bytes, where Go panics, is
/// taken as a failed check. Go: `isUnreachable`, whose caller's context
/// cannot have ended here: a caller that stops waiting drops the future.
pub(crate) fn is_unreachable_start(error: &StartError) -> bool {
    match error {
        StartError::Check { .. } | StartError::ServerRole { .. } => {
            let (sqlstate, kinds) = facts_of(error);
            let facts = ErrorFacts {
                sqlstate: sqlstate.as_deref(),
                kinds: &kinds,
            };
            is_unreachable(&facts, true, false).unwrap_or(false)
        }
        _ => false,
    }
}
