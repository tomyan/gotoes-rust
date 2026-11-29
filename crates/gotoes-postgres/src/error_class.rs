//! The classes of an error from the database: which failures of the shared
//! reader cannot be retried, which are the server refusing a write, and
//! which mean an endpoint could not be reached. Go:
//! `postgresstore/reader_error_class.go` and the predicates of
//! `postgresstore/endpoint_reachability.go`.

#[cfg(test)]
mod tests;

/// A property of an error, other than its SQLSTATE, that the classification
/// tests. One error can have several.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErrorKind {
    /// A watermark checkpoint row that does not decode, or whose id and
    /// payload disagree. Go: `malformedCheckpointError`.
    MalformedCheckpoint,
    /// A replica's identity check that cannot run because the endpoint it
    /// is compared with is down. Go: `errReferenceDown`.
    ReferenceDown,
    /// A check that did not return within its deadline. Go: `errNoReply`.
    NoReply,
    /// A connection the driver gave up on. Go: `driver.ErrBadConn`.
    BadConnection,
    /// A deadline that passed. Go: `context.DeadlineExceeded`.
    DeadlineExceeded,
    /// A connection closed between replies. Go: `io.EOF`.
    EndOfFile,
    /// A connection closed in the middle of a reply. Go:
    /// `io.ErrUnexpectedEOF`.
    UnexpectedEndOfFile,
    /// The server's host refused the connection. Go: `syscall.ECONNREFUSED`.
    ConnectionRefused,
    /// The connection was reset. Go: `syscall.ECONNRESET`.
    ConnectionReset,
    /// A network or DNS error. Go: any `net.Error`.
    Network,
}

/// What the classification inspects of one error: Go finds each with
/// `errors.As` or `errors.Is` over the error's chain.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ErrorFacts<'a> {
    /// The SQLSTATE of the first PostgreSQL error in the chain, when the
    /// server sent one.
    pub(crate) sqlstate: Option<&'a str>,
    /// Every other property the error has.
    pub(crate) kinds: &'a [ErrorKind],
}

/// How the shared reader treats an error from an advance. Go:
/// `readerFailure`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReaderFailure {
    /// Reported and retried; the reader keeps its watermark. Go:
    /// `recoverableReaderFailure`.
    Recoverable,
    /// Retrying cannot fix it; the reader stops. Go:
    /// `unrecoverableReaderFailure`.
    Unrecoverable,
}

impl ErrorFacts<'_> {
    /// Reports whether the error has any of `kinds`.
    fn is_any(&self, kinds: &[ErrorKind]) -> bool {
        self.kinds.iter().any(|kind| kinds.contains(kind))
    }

    /// Reports whether the error's SQLSTATE is, in whole, one of `codes`.
    fn has_code(&self, codes: &[&str]) -> bool {
        self.sqlstate
            .is_some_and(|sqlstate| codes.contains(&sqlstate))
    }
}

/// The SQLSTATEs retrying cannot fix: `undefined_table`. Go:
/// `unrecoverableReaderCodes`.
const UNRECOVERABLE_READER_CODES: [&str; 1] = ["42P01"];

/// The SQLSTATEs with which the server refuses a write:
/// `read_only_sql_transaction` and `insufficient_privilege`. Go:
/// `writeRefusalCodes`.
const WRITE_REFUSAL_CODES: [&str; 2] = ["25006", "42501"];

/// The kinds that mean an endpoint could not be reached, whatever else the
/// error holds.
const UNREACHABLE_KINDS: [ErrorKind; 7] = [
    ErrorKind::ReferenceDown,
    ErrorKind::NoReply,
    ErrorKind::BadConnection,
    ErrorKind::EndOfFile,
    ErrorKind::UnexpectedEndOfFile,
    ErrorKind::ConnectionRefused,
    ErrorKind::ConnectionReset,
];

/// Sorts an error from the shared reader's advance: a malformed checkpoint
/// and a missing table are unrecoverable, every other error is recoverable.
/// Go: `classifyReaderError`.
pub(crate) fn classify_reader_error(error: &ErrorFacts<'_>) -> ReaderFailure {
    if error.is_any(&[ErrorKind::MalformedCheckpoint])
        || error.has_code(&UNRECOVERABLE_READER_CODES)
    {
        ReaderFailure::Unrecoverable
    } else {
        ReaderFailure::Recoverable
    }
}

/// Reports whether the server refused a write the store makes for itself:
/// the connection is read-only, or the role lacks the privilege. Go:
/// `isWriteRefusal`.
pub(crate) fn is_write_refusal(error: &ErrorFacts<'_>) -> bool {
    error.has_code(&WRITE_REFUSAL_CODES)
}

/// Reports whether an error from an endpoint's check means the endpoint
/// could not be reached, and not that it answered and failed the check.
/// `check_ended` says whether the check's own deadline or cancellation has
/// come, `caller_ended` whether the caller's has: a passed deadline counts
/// only when it is the check's and not the caller's. When none of those
/// kinds holds, a SQLSTATE decides if there is one
/// ([`server_not_accepting_connections`]), and a network error if not. Go:
/// `isUnreachable`.
pub(crate) fn is_unreachable(
    error: &ErrorFacts<'_>,
    check_ended: bool,
    caller_ended: bool,
) -> bool {
    let check_deadline =
        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
        return true;
    }
    match error.sqlstate {
        Some(code) => server_not_accepting_connections(code),
        None => error.is_any(&[ErrorKind::Network]),
    }
}

/// Reports whether `code` is a SQLSTATE a server sends when it does not
/// take connections yet or now: class 08 (connection exceptions) other than
/// 08P01 `protocol_violation`, 53300 `too_many_connections`, 57P01
/// `admin_shutdown`, 57P02 `crash_shutdown` and 57P03 `cannot_connect_now`.
/// Go: `serverNotAcceptingConnections`.
pub(crate) fn server_not_accepting_connections(code: &str) -> bool {
    match code {
        "53300" | "57P01" | "57P02" | "57P03" => true,
        "08P01" => false,
        _ => code.starts_with("08"),
    }
}
