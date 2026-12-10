//! The refusal of a call that needs the primary while it is down. Go: the
//! errors that wrap `gotoes.ErrPrimaryUnavailable` (`primaryDownError`,
//! `noEndpointUpError` and `refuseWriteIfReadOnly`, `endpoint.go` and
//! `read_only.go`) at commit d9c89c7.

use std::fmt;
use std::sync::Arc;

use gotoes::{Seq, StoreError, StoreErrorKind};
use time::OffsetDateTime;

use crate::{StartError, TableName};

/// A call refused because the store's primary has been down since
/// [`start`](crate::PostgresStore::start): it could not be reached then,
/// and has not since connected and passed its checks. The store refuses
/// it before any query. `Display` gives Go's text, which names the table,
/// the endpoint, whether it cannot be reached or answered and failed a
/// check, since when, and why; `source()` is the latest attempt's failure.
/// Its kind is [`StoreErrorKind::PrimaryUnavailable`].
///
/// # Examples
///
/// ```
/// use gotoes::{StoreError, StoreErrorKind};
/// use gotoes_postgres::Error;
///
/// fn try_later(error: &Error) -> bool {
///     error.kind() == StoreErrorKind::PrimaryUnavailable
/// }
/// # let _ = try_later;
/// ```
#[derive(Debug, Clone)]
pub struct PrimaryUnavailable(Arc<Refused>);

/// Go's text of `gotoes.ErrPrimaryUnavailable`, which every refusal
/// ends with.
const PRIMARY_UNAVAILABLE: &str =
    "the read must be served by the primary, and the store has none it can use";

/// What was refused, and the endpoint's state then.
#[derive(Debug)]
struct Refused {
    purpose: Purpose,
    table_name: TableName,
    since: OffsetDateTime,
    cause: StartError,
    check_failed: bool,
}

/// The call the primary was needed for, as Go's text names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// A write, by Go's method name. Go: `refuseWriteIfReadOnly`.
    Write(&'static str),
    /// A historical query. Go: `noEndpointUpError("to serve the query")`.
    Query,
    /// A wait for a sequence. Go: `noEndpointUpError` from
    /// `WaitForSequence`.
    Wait(Seq),
    /// A read only the primary serves. Go: `primaryReadEndpoint`.
    PrimaryRead,
}

impl PrimaryUnavailable {
    /// The refusal of `purpose` on `table_name`, whose primary has been
    /// down since `since` because of `cause`.
    pub(crate) fn new(
        purpose: Purpose,
        table_name: TableName,
        since: OffsetDateTime,
        cause: StartError,
        check_failed: bool,
    ) -> Self {
        Self(Arc::new(Refused {
            purpose,
            table_name,
            since,
            cause,
            check_failed,
        }))
    }
}

impl fmt::Display for PrimaryUnavailable {
    /// Go's texts.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let refused = &*self.0;
        match refused.purpose {
            Purpose::Write(operation) => write!(formatter, "postgresstore: {operation}: ")?,
            Purpose::Query => {
                formatter.write_str("postgresstore: no endpoint is up to serve the query: ")?;
            }
            Purpose::Wait(seq) => write!(
                formatter,
                "postgresstore: no endpoint is up to wait for sequence {seq} on: "
            )?,
            Purpose::PrimaryRead => {}
        }
        let case = if refused.check_failed {
            "answered and failed a check"
        } else {
            "cannot be reached"
        };
        write!(
            formatter,
            "postgresstore: on the store on {}, endpoint {} {case} (down since {}: {}): {}",
            refused.table_name,
            crate::endpoint::PRIMARY,
            crate::health::details::rfc3339(refused.since),
            refused.cause,
            PRIMARY_UNAVAILABLE,
        )
    }
}

impl std::error::Error for PrimaryUnavailable {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0.cause)
    }
}

impl StoreError for PrimaryUnavailable {
    /// [`StoreErrorKind::PrimaryUnavailable`].
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::PrimaryUnavailable
    }
}
