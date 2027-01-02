//! The store the development server serves: a new memory store, or, when
//! the environment variable [`SQLITE_FILE_VARIABLE`] is set, a `SQLite` store
//! on the file it names, whose events outlive the process (`PLAN.md`
//! decision 105; `MAPPING.md` Area S, slice SQ4). One server process per
//! file: several processes sharing a file are not supported, and nothing
//! detects a second.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use gotoes::{EventStore, HealthReporter};
use gotoes_memorystore::MemoryStore;
use gotoes_sqlite::SqliteStore;

#[cfg(test)]
mod tests;

/// The environment variable whose value is the path of the `SQLite` database
/// file to serve.
pub(crate) const SQLITE_FILE_VARIABLE: &str = "GOTOES_DEV_SERVER_SQLITE_FILE";

/// Which store to serve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Backend {
    /// A new memory store.
    Memory,
    /// A `SQLite` store on the file at the path.
    SqliteFile(PathBuf),
}

/// [`SQLITE_FILE_VARIABLE`] is set to an empty value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EmptyFile;

impl fmt::Display for EmptyFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{SQLITE_FILE_VARIABLE} is empty: set it to the path of a SQLite database file, or unset it to serve a memory store"
        )
    }
}

/// The store that `file`, the value of [`SQLITE_FILE_VARIABLE`], names:
/// the memory store when it is unset, and otherwise the `SQLite` store on the
/// path, as the system gives it. An empty value is refused.
pub(crate) fn backend(file: Option<OsString>) -> Result<Backend, EmptyFile> {
    match file {
        None => Ok(Backend::Memory),
        Some(path) if path.is_empty() => Err(EmptyFile),
        Some(path) => Ok(Backend::SqliteFile(PathBuf::from(path))),
    }
}

/// A store the binary serves: the routes' traits, and the start and close
/// that the binary calls once each.
pub(crate) trait Served: EventStore + HealthReporter + 'static {
    /// Starts the store, so that it erases expired events; the error's
    /// text when it cannot.
    fn start_serving(&self) -> Result<(), String>;

    /// Closes the store.
    fn close_serving(&self);
}

impl Served for MemoryStore {
    fn start_serving(&self) -> Result<(), String> {
        self.start().map_err(|error| error.to_string())
    }

    fn close_serving(&self) {
        self.close();
    }
}

impl Served for SqliteStore {
    fn start_serving(&self) -> Result<(), String> {
        self.start().map_err(|error| error.to_string())
    }

    fn close_serving(&self) {
        self.close();
    }
}
