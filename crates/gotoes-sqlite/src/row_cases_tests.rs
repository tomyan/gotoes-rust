//! Changes to a stored row that the store did not make, and the `Storage`
//! detail the read of each gives: the cases of the `SQLite` store's
//! `row_tests.rs` and of the test Worker's `columns` checks, which
//! compiles this file with `#[path]` (factoring finding 197). Each change
//! is the `SET` clause of an `UPDATE` of the events table; each store puts
//! its own table's name before it. Where workerd gives another answer, the
//! Worker keeps it beside its checks (`TIDY.md`, "2027-01-01, slice DO3",
//! item 2).

/// A change that writes a value of the wrong type into one column, and
/// the whole detail its read gives: rusqlite's text, with the column's
/// name, for the first column read in order, whatever a later column
/// holds.
pub(crate) const WRONG_TYPE: [(&str, &str); 9] = [
    (
        "SET erasure = 'yes'",
        "Invalid column type Text at index: 10, name: erasure",
    ),
    (
        "SET erasure = 1.5",
        "Invalid column type Real at index: 10, name: erasure",
    ),
    (
        "SET expires_seconds = 1.5",
        "Invalid column type Real at index: 11, name: expires_seconds",
    ),
    (
        "SET expires_seconds = 'soon'",
        "Invalid column type Text at index: 11, name: expires_seconds",
    ),
    (
        "SET erasure = CAST(X'FF' AS TEXT)",
        "Invalid column type Text at index: 10, name: erasure",
    ),
    (
        "SET erasure = 'yes', actor = X'00'",
        "Invalid column type Text at index: 10, name: erasure",
    ),
    (
        "SET actor = X'00'",
        "Invalid column type Blob at index: 14, name: actor",
    ),
    (
        "SET expires_seconds = CAST(X'FF' AS TEXT)",
        "Invalid column type Text at index: 11, name: expires_seconds",
    ),
    (
        "SET owner = CAST(X'FF' AS TEXT)",
        "invalid utf-8 sequence of 1 bytes from index 0 at index 1",
    ),
];

/// A change to a row the store wrote, and a part of the detail its read
/// gives.
pub(crate) const NOT_WRITTEN_BY_THE_STORE: [(&str, &str); 14] = [
    ("SET created_offset = 93600", "out of range"),
    ("SET created_offset = -93600", "out of range"),
    ("SET created_nanos = 1000000000", "out of range"),
    ("SET created_nanos = -1", "out of range"),
    ("SET created_seconds = 9223372036854775807", "out of range"),
    ("SET expires_offset = 93600", "out of range"),
    ("SET expires_nanos = NULL", "an expiry stored in part"),
    ("SET expires_offset = NULL", "an expiry stored in part"),
    ("SET expires_seconds = NULL", "an expiry stored in part"),
    ("SET erasure = 0", "an expiry stored without an erasure"),
    (
        "SET erasure = 0, expires_seconds = NULL",
        "an expiry stored without an erasure",
    ),
    (
        "SET erasure = 0, expires_seconds = NULL, expires_nanos = NULL",
        "an expiry stored without an erasure",
    ),
    ("SET data = 'not json'", "expected"),
    ("SET erasure = 'yes'", "Invalid column type"),
];
