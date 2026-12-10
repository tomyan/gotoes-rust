//! The refusal of a call that needs the primary while it is down. Go: the
//! errors that wrap `gotoes.ErrPrimaryUnavailable` (`primaryDownError`,
//! `noEndpointUpError` and `refuseWriteIfReadOnly`, `endpoint.go` and
//! `read_only.go`) at commit d9c89c7.

use std::fmt;
use std::sync::Arc;

use gotoes::{Seq, StoreError, StoreErrorKind};

use crate::reader_problem::Timestamp;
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

/// The name of the store's one endpoint, as Go names a store's primary.
pub(crate) const PRIMARY: &str = "primary";

/// Why the endpoint is down, after its latest attempt. Go: the fields of
/// `reachability` that `recordDown` sets.
#[derive(Debug, Clone)]
pub(crate) struct Down {
    /// When the endpoint went down; later attempts keep it.
    pub(crate) since: Timestamp,
    /// The latest attempt's failure.
    pub(crate) cause: StartError,
    /// The latest attempt reached the endpoint and a check failed, rather
    /// than not reaching it. Go: `checkFailed`.
    pub(crate) check_failed: bool,
}

/// Go's text of `gotoes.ErrPrimaryUnavailable`, which every refusal
/// ends with.
const PRIMARY_UNAVAILABLE: &str =
    "the read must be served by the primary, and the store has none it can use";

/// What was refused, and the endpoint's state then.
#[derive(Debug)]
struct Refused {
    purpose: Purpose,
    table_name: TableName,
    down: Down,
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
    /// The refusal of `purpose` on `table_name`, whose primary is `down`.
    pub(crate) fn new(purpose: Purpose, table_name: TableName, down: Down) -> Self {
        Self(Arc::new(Refused {
            purpose,
            table_name,
            down,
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
        let case = if refused.down.check_failed {
            "answered and failed a check"
        } else {
            "cannot be reached"
        };
        write!(
            formatter,
            "postgresstore: on the store on {}, endpoint {} {case} (down since {}: {}): {}",
            refused.table_name,
            PRIMARY,
            crate::health::details::rfc3339(refused.down.since.wall),
            refused.down.cause,
            PRIMARY_UNAVAILABLE,
        )
    }
}

impl std::error::Error for PrimaryUnavailable {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0.down.cause)
    }
}

impl StoreError for PrimaryUnavailable {
    /// [`StoreErrorKind::PrimaryUnavailable`].
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::PrimaryUnavailable
    }
}
