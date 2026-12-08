//! The level Go's default handler logs a reader failure at. Go:
//! `slog.LevelWarn` and `slog.LevelError` as `logReaderError` and
//! `logErasureError` (`postgresstore/reader_error.go`) use them.

use std::fmt;

/// The level Go's default reader failure handler logs a failure at, which
/// [`ReaderFailure::log_level`](crate::ReaderFailure::log_level) gives, for
/// a handler that writes the failure with the application's own logging.
/// `Warn` is below `Error`.
///
/// # Examples
///
/// ```
/// use gotoes_postgres::{LogLevel, ReaderFailure};
///
/// fn report(failure: ReaderFailure) {
///     if failure.log_level() >= LogLevel::Error {
///         eprintln!("{} {} on {}: {}", failure.log_level(), failure.log_message(), failure.table, failure.cause);
///     }
/// }
/// # let _ = report;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum LogLevel {
    /// Go's `slog.LevelWarn`.
    Warn,
    /// Go's `slog.LevelError`.
    Error,
}

impl fmt::Display for LogLevel {
    /// `slog`'s names, `WARN` and `ERROR`, padded as a string is.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(match self {
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        })
    }
}

#[cfg(test)]
mod tests;
