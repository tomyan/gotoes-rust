//! A request that could not be written as JSON.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

use gotoes::{StoreError, StoreErrorKind};

/// A request that could not be written as JSON, so it was not sent: a
/// time in it that RFC 3339 cannot write (a year outside 0 to 9999), as
/// Go's encoder refuses one.
#[derive(Debug, Clone)]
pub struct EncodeError {
    error: Arc<serde_json::Error>,
}

impl EncodeError {
    /// The error of writing a request with `serde_json`.
    pub(crate) fn new(error: serde_json::Error) -> Self {
        Self {
            error: Arc::new(error),
        }
    }
}

impl fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the request could not be written as JSON: {}",
            self.error
        )
    }
}

impl StdError for EncodeError {
    /// The JSON encoder's error.
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&*self.error)
    }
}

impl StoreError for EncodeError {
    /// [`StoreErrorKind::Other`]: a request that cannot be written stands
    /// for none of Go's error values.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
