//! Rows the store did not write, read on workerd: the cases of
//! `gotoes-sqlite`'s `common/sql/row_tests.rs`, each a change made to a
//! stored row by the object's own SQL, and the `Storage` detail the read
//! of that row gives. The error for a column of the wrong type names the
//! column from the cursor's `columnNames` (`TIDY.md`, "2026-12-31, slice
//! DO2", item 13), and a real, a blob or a boolean is refused only when
//! the store reaches its column, as on the `SQLite` store (item 14, W1 to
//! W3).

use std::time::Duration;

use gotoes::{Clock, ErasureConfig, EventStore};
use gotoes_durableobject::{DurableObjectStore, Error, WorkersClock};
use worker::State;

use super::Call;
use super::support::{Outcome, quote, sql};

/// How a read's `Storage` detail is compared with the expected text.
#[derive(Debug, Clone, Copy)]
enum Detail {
    /// The detail is exactly the text.
    Is(&'static str),
    /// The detail holds the text.
    Holds(&'static str),
}

/// A change that writes a value of the wrong type into one column, and
/// the detail its read gives: `row_tests`' `WRONG_TYPE`, on this store's
/// table, with a real in an optional column beside them (the third case).
/// Text that is not UTF-8 reaches the store through JavaScript, which has
/// already replaced each bad byte with U+FFFD, so the read of such text as
/// text is not refused here (the last case).
const WRONG_TYPE: [(&str, Option<Detail>); 9] = [
    (
        "SET erasure = 'yes'",
        Some(Detail::Is(
            "Invalid column type Text at index: 10, name: erasure",
        )),
    ),
    (
        "SET erasure = 1.5",
        Some(Detail::Is(
            "Invalid column type Real at index: 10, name: erasure",
        )),
    ),
    (
        "SET expires_seconds = 1.5",
        Some(Detail::Is(
            "Invalid column type Real at index: 11, name: expires_seconds",
        )),
    ),
    (
        "SET expires_seconds = 'soon'",
        Some(Detail::Is(
            "Invalid column type Text at index: 11, name: expires_seconds",
        )),
    ),
    (
        "SET erasure = CAST(X'FF' AS TEXT)",
        Some(Detail::Is(
            "Invalid column type Text at index: 10, name: erasure",
        )),
    ),
    (
        "SET erasure = 'yes', actor = X'00'",
        Some(Detail::Is(
            "Invalid column type Text at index: 10, name: erasure",
        )),
    ),
    (
        "SET actor = X'00'",
        Some(Detail::Is(
            "Invalid column type Blob at index: 14, name: actor",
        )),
    ),
    (
        "SET expires_seconds = CAST(X'FF' AS TEXT)",
        Some(Detail::Is(
            "Invalid column type Text at index: 11, name: expires_seconds",
        )),
    ),
    ("SET owner = CAST(X'FF' AS TEXT)", None),
];

/// A change to a row the store wrote, and a part of the detail its read
/// gives: `row_tests`' `NOT_WRITTEN_BY_THE_STORE`, on this store's table.
/// An integer beyond ±2^53 − 1 reaches the store through JavaScript as a
/// number that is not exact, which workers-rs gives as a float: it is
/// refused as a `Real` here, where the `SQLite` store reads the integer
/// and refuses it as a time out of range (the fifth case).
const NOT_WRITTEN: [(&str, Detail); 14] = [
    ("SET created_offset = 93600", Detail::Holds("out of range")),
    ("SET created_offset = -93600", Detail::Holds("out of range")),
    (
        "SET created_nanos = 1000000000",
        Detail::Holds("out of range"),
    ),
    ("SET created_nanos = -1", Detail::Holds("out of range")),
    (
        "SET created_seconds = 9223372036854775807",
        Detail::Is("Invalid column type Real at index: 7, name: created_seconds"),
    ),
    ("SET expires_offset = 93600", Detail::Holds("out of range")),
    (
        "SET expires_nanos = NULL",
        Detail::Holds("an expiry stored in part"),
    ),
    (
        "SET expires_offset = NULL",
        Detail::Holds("an expiry stored in part"),
    ),
    (
        "SET expires_seconds = NULL",
        Detail::Holds("an expiry stored in part"),
    ),
    (
        "SET erasure = 0",
        Detail::Holds("an expiry stored without an erasure"),
    ),
    (
        "SET erasure = 0, expires_seconds = NULL",
        Detail::Holds("an expiry stored without an erasure"),
    ),
    (
        "SET erasure = 0, expires_seconds = NULL, expires_nanos = NULL",
        Detail::Holds("an expiry stored without an erasure"),
    ),
    ("SET data = 'not json'", Detail::Holds("expected")),
    ("SET erasure = 'yes'", Detail::Holds("Invalid column type")),
];

/// The read of a new event after `change` is made to its row: an event
/// that expires in a day, so that it is not passed over as expired.
async fn read_after(
    state: &State,
    store: &DurableObjectStore,
    case: usize,
    change: &str,
) -> Result<Result<gotoes::Event, Error>, String> {
    let expires = WorkersClock.now() + Duration::from_hours(24);
    let id = format!("case-{case}");
    let seq = store
        .add_event(
            quote("delivery-1", &id, "acme", "12.50").with_erasure(ErasureConfig::at(expires)),
        )
        .await
        .map_err(|error| format!("the append of {id}: {error:?}"))?;
    sql(
        state,
        &format!("UPDATE gotoes_events {change} WHERE seq = {}", seq.get()),
        Vec::new(),
    )?;
    let read = store.event_by_seq(seq).await;
    sql(
        state,
        &format!("DELETE FROM gotoes_events WHERE seq = {}", seq.get()),
        Vec::new(),
    )?;
    Ok(read)
}

/// Whether `read` is the refusal `detail` describes.
fn refused_as(read: &Result<gotoes::Event, Error>, detail: Detail) -> bool {
    match (read, detail) {
        (Err(Error::Storage { detail: got }), Detail::Is(text)) => got == text,
        (Err(Error::Storage { detail: got }), Detail::Holds(text)) => got.contains(text),
        _ => false,
    }
}

/// `row_tests`' `WRONG_TYPE` cases.
pub(crate) async fn wrong_types(call: &Call<'_>) -> Outcome {
    for (case, (change, detail)) in WRONG_TYPE.into_iter().enumerate() {
        let read = read_after(call.state, call.store, case, change).await?;
        let as_expected = match detail {
            Some(detail) => refused_as(&read, detail),
            None => matches!(&read, Ok(event) if event.metadata.owner == "\u{FFFD}"),
        };
        if !as_expected {
            return Err(format!("{change}: {read:?}, expected {detail:?}"));
        }
    }
    Ok(format!(
        "{} columns of the wrong type refused, naming the column",
        WRONG_TYPE.len() - 1
    ))
}

/// `row_tests`' `NOT_WRITTEN_BY_THE_STORE` cases.
pub(crate) async fn not_written(call: &Call<'_>) -> Outcome {
    for (case, (change, detail)) in NOT_WRITTEN.into_iter().enumerate() {
        let read = read_after(call.state, call.store, case, change).await?;
        if !refused_as(&read, detail) {
            return Err(format!("{change}: {read:?}, expected {detail:?}"));
        }
    }
    Ok(format!(
        "{} rows the store did not write refused",
        NOT_WRITTEN.len()
    ))
}
