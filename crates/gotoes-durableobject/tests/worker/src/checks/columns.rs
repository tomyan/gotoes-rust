//! Rows the store did not write, read on workerd: the cases of
//! `gotoes-sqlite`'s `src/row_tests.rs`, from the file both compile
//! (`row_cases_tests.rs`, factoring finding 197), each a change made to a
//! stored row by the object's own SQL, and the `Storage` detail the read
//! of that row gives. The error for a column of the wrong type names the
//! column from the cursor's `columnNames` (`TIDY.md`, "2026-12-31, slice
//! DO2", item 13), and a real, a blob or a boolean is refused only when
//! the store reaches its column, as on the `SQLite` store (item 14, W1 to
//! W3). Where workerd answers otherwise, the answer is in `ON_WORKERD`.

use std::time::Duration;

use gotoes::{Clock, ErasureConfig, EventStore};
use gotoes_durableobject::{DurableObjectStore, Error, WorkersClock};
use worker::State;

use super::Call;
use super::support::{Outcome, quote, sql};

#[path = "../../../../../gotoes-sqlite/src/row_cases_tests.rs"]
mod cases;
use cases::{NOT_WRITTEN_BY_THE_STORE, WRONG_TYPE};

/// How a read's `Storage` detail is compared with the expected text.
#[derive(Debug, Clone, Copy)]
enum Detail {
    /// The detail is exactly the text.
    Is(&'static str),
    /// The detail holds the text.
    Holds(&'static str),
}

/// What a read after a change gives on workerd.
#[derive(Debug, Clone, Copy)]
enum Expected {
    /// A `Storage` error whose detail is as described.
    Refused(Detail),
    /// The event, its owner read as this text.
    OwnerReadAs(&'static str),
}

/// The changes workerd answers otherwise than the `SQLite` store does
/// (`TIDY.md`, "2027-01-01, slice DO3", item 2), by their `SET` clause:
/// - an integer beyond ±2^53 − 1 reaches the store through JavaScript as
///   a number that is not exact, which workers-rs gives as a float: it is
///   refused as a `Real` here, where the `SQLite` store reads the integer
///   and refuses it as a time out of range;
/// - text that is not UTF-8 reaches the store through JavaScript, which
///   has already replaced each bad byte with U+FFFD, so the read of such
///   text as text is not refused here.
const ON_WORKERD: [(&str, Expected); 2] = [
    (
        "SET created_seconds = 9223372036854775807",
        Expected::Refused(Detail::Is(
            "Invalid column type Real at index: 7, name: created_seconds",
        )),
    ),
    (
        "SET owner = CAST(X'FF' AS TEXT)",
        Expected::OwnerReadAs("\u{FFFD}"),
    ),
];

/// What the read after `change` gives on workerd: the answer in
/// `ON_WORKERD` for the change, or else the shared case's refusal.
fn on_workerd(change: &str, shared: Detail) -> Expected {
    ON_WORKERD
        .iter()
        .find(|(clause, _)| *clause == change)
        .map_or(Expected::Refused(shared), |(_, expected)| *expected)
}

/// Whether every change of `ON_WORKERD` is one of the shared cases, so
/// that none of its answers is left unchecked.
fn every_difference_checked() -> Result<(), String> {
    let shared: Vec<&str> = WRONG_TYPE
        .iter()
        .chain(&NOT_WRITTEN_BY_THE_STORE)
        .map(|(change, _)| *change)
        .collect();
    match ON_WORKERD
        .iter()
        .find(|(change, _)| !shared.contains(change))
    {
        Some((change, _)) => Err(format!("{change} of ON_WORKERD is not a shared case")),
        None => Ok(()),
    }
}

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

/// Whether `read` is what `expected` describes.
fn as_expected(read: &Result<gotoes::Event, Error>, expected: Expected) -> bool {
    match (read, expected) {
        (Err(Error::Storage { detail: got }), Expected::Refused(Detail::Is(text))) => got == text,
        (Err(Error::Storage { detail: got }), Expected::Refused(Detail::Holds(text))) => {
            got.contains(text)
        }
        (Ok(event), Expected::OwnerReadAs(owner)) => event.metadata.owner == owner,
        _ => false,
    }
}

/// `row_tests`' `WRONG_TYPE` cases, each refused with the whole detail
/// but where workerd answers otherwise.
pub(crate) async fn wrong_types(call: &Call<'_>) -> Outcome {
    every_difference_checked()?;
    let mut refused = 0;
    for (case, (change, detail)) in WRONG_TYPE.into_iter().enumerate() {
        let expected = on_workerd(change, Detail::Is(detail));
        let read = read_after(call.state, call.store, case, change).await?;
        if !as_expected(&read, expected) {
            return Err(format!("{change}: {read:?}, expected {expected:?}"));
        }
        refused += usize::from(read.is_err());
    }
    Ok(format!(
        "{refused} columns of the wrong type refused, naming the column"
    ))
}

/// `row_tests`' `NOT_WRITTEN_BY_THE_STORE` cases, each refused with a
/// detail that holds the case's text but where workerd answers otherwise.
pub(crate) async fn not_written(call: &Call<'_>) -> Outcome {
    every_difference_checked()?;
    for (case, (change, detail)) in NOT_WRITTEN_BY_THE_STORE.into_iter().enumerate() {
        let expected = on_workerd(change, Detail::Holds(detail));
        let read = read_after(call.state, call.store, case, change).await?;
        if !as_expected(&read, expected) {
            return Err(format!("{change}: {read:?}, expected {expected:?}"));
        }
    }
    Ok(format!(
        "{} rows the store did not write refused",
        NOT_WRITTEN_BY_THE_STORE.len()
    ))
}
