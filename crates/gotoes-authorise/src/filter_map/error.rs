//! The failure of a filter/map callback.

use std::fmt;

/// A filter/map callback's failure, which fails the read. `Display` gives
/// Go's text, `event filter/map failed: ` and the callback's error
/// (`authorise/filter_map.go:89`); the source is the callback's error, as
/// Go wraps it with `%w`. Made only by
/// [`filter_map_event`](crate::filter_map_event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterMapError<E>(pub(crate) E);

impl<E> FilterMapError<E> {
    /// The callback's error.
    #[must_use]
    pub fn into_inner(self) -> E {
        self.0
    }
}

impl<E: fmt::Display> fmt::Display for FilterMapError<E> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "event filter/map failed: {}", self.0)
    }
}

impl<E: std::error::Error + 'static> std::error::Error for FilterMapError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}
