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
    /// A check that did not return within its deadline, or that was not
    /// sent because an earlier one has not returned. Go: `errNoReply`.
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
pub(crate) enum FailureClass {
    /// Reported and retried; the reader keeps its watermark. Go:
    /// `recoverableReaderFailure`.
    Recoverable,
    /// Retrying cannot fix it; the reader stops. Go:
    /// `unrecoverableReaderFailure`.
    Unrecoverable,
}

/// A SQLSTATE shorter than two bytes where its class is needed. Go panics
/// there (`pq.ErrorCode.Class` slices the first two bytes); the server's
/// protocol sends five characters, so the store has no answer for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SqlStateTooShort;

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
pub(crate) fn classify_reader_error(error: &ErrorFacts<'_>) -> FailureClass {
    if error.is_any(&[ErrorKind::MalformedCheckpoint])
        || error.has_code(&UNRECOVERABLE_READER_CODES)
    {
        FailureClass::Unrecoverable
    } else {
        FailureClass::Recoverable
    }
}

/// Reports whether the driver's `error` is the server refusing a write
/// the store makes for itself ([`is_write_refusal`] of its SQLSTATE alone).
pub(crate) fn is_driver_write_refusal(error: &tokio_postgres::Error) -> bool {
    let facts = ErrorFacts {
        sqlstate: error.code().map(tokio_postgres::error::SqlState::code),
        kinds: &[],
    };
    is_write_refusal(&facts)
}

/// Reports whether the server refused a write the store makes for itself:
/// the connection is read-only, or the role lacks the privilege. Go:
/// `isWriteRefusal`.
pub(crate) fn is_write_refusal(error: &ErrorFacts<'_>) -> bool {
    error.has_code(&WRITE_REFUSAL_CODES)
}

/// Reports whether an error from an endpoint's check means the endpoint
/// could not be reached, and not that it answered and failed the check.
/// The rules, in order: any of the kinds `ReferenceDown`, `NoReply`,
/// `BadConnection`, `EndOfFile`, `UnexpectedEndOfFile`, `ConnectionRefused`
/// and `ConnectionReset` means unreachable, whatever the SQLSTATE; so does
/// `DeadlineExceeded` when the check's own deadline or cancellation has
/// come (`check_ended`) and the caller's has not (`caller_ended`); then a
/// SQLSTATE decides if there is one ([`server_not_accepting_connections`]);
/// then a network error means unreachable. Go: `isUnreachable`.
///
/// # Errors
///
/// [`SqlStateTooShort`] when the SQLSTATE decides and is shorter than two
/// bytes, where Go panics.
pub(crate) fn is_unreachable(
    error: &ErrorFacts<'_>,
    check_ended: bool,
    caller_ended: bool,
) -> Result<bool, SqlStateTooShort> {
    let check_deadline =
        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
        return Ok(true);
    }
    match error.sqlstate {
        Some(code) => server_not_accepting_connections(code),
        None => Ok(error.is_any(&[ErrorKind::Network])),
    }
}

/// Reports whether `code` is a SQLSTATE a server sends when it does not
/// take connections yet or now: 53300 `too_many_connections`, 57P01
/// `admin_shutdown`, 57P02 `crash_shutdown`, 57P03 `cannot_connect_now`,
/// and every code whose first two bytes are `08` (connection exceptions)
/// other than 08P01 `protocol_violation`. Go:
/// `serverNotAcceptingConnections`.
///
/// # Errors
///
/// [`SqlStateTooShort`] for a code shorter than two bytes that is not one
/// of the named codes, where Go panics.
pub(crate) fn server_not_accepting_connections(code: &str) -> Result<bool, SqlStateTooShort> {
    match code {
        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
        "08P01" => Ok(false),
        _ => code
            .as_bytes()
            .get(..2)
            .map(|class| class == b"08")
            .ok_or(SqlStateTooShort),
    }
}

/// Whether the shared reader must stop on `error`: a stored checkpoint
/// that does not read, or the first SQLSTATE in the error's chain one Go
/// calls unrecoverable. Go: `classifyReaderError` of the error itself.
pub(crate) fn is_unrecoverable_read(error: &crate::ReadError) -> bool {
    let mut sqlstate = None;
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(next) = cause {
        if let Some(code) = next
            .downcast_ref::<tokio_postgres::Error>()
            .and_then(tokio_postgres::Error::code)
        {
            sqlstate = Some(code.code());
            break;
        }
        cause = next.source();
    }
    let kinds: &[ErrorKind] = if error.is_malformed_checkpoint() {
        &[ErrorKind::MalformedCheckpoint]
    } else {
        &[]
    };
    classify_reader_error(&ErrorFacts { sqlstate, kinds }) == FailureClass::Unrecoverable
}
