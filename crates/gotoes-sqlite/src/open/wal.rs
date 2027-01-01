//! A file put in WAL mode, with `SQLite`'s answer checked.

use rusqlite::Connection;

use super::{OpenError, open_storage};

/// Puts the file on `connection` in WAL mode, which `SQLite` writes into
/// the file at once and no rollback undoes: so the open does it only once
/// the database is accepted.
pub(super) fn into_wal(connection: &Connection) -> Result<(), OpenError> {
    let mode: String = connection
        .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
        .map_err(open_storage)?;
    journal_mode_taken(&mode)
}

/// `Ok` when `PRAGMA journal_mode = WAL` answered `wal`. `SQLite` answers
/// with the mode the database is in and raises no error when it cannot
/// change it, so any other answer is refused.
pub(super) fn journal_mode_taken(mode: &str) -> Result<(), OpenError> {
    if mode.eq_ignore_ascii_case("wal") {
        Ok(())
    } else {
        Err(OpenError::Storage {
            detail: format!("the journal mode is {mode}, not wal"),
        })
    }
}
