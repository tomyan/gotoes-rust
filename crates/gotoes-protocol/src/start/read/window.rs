//! The window of a `latest_n` start, read and checked (slice Q2).

use std::num::NonZeroU32;

use gotoes::{Seq, StartWindow, WindowEnd};
use serde_json::value::RawValue;

use super::{StartDecodeError, field, integer, object, problem, sequence, time};
use crate::MAX_SEQUENCE;

/// The window `raw` holds, of at most `at_most` events: an object with
/// `count` from 0 to 2^32 − 1; no `first` or `last` when `count` is 0, and
/// otherwise both, each with `seq` from 1 to 2^53 − 1 and `created` an
/// RFC 3339 time; `first.seq` at most `last.seq`, room between them for
/// `count` events, and `first` equal to `last` when `count` is 1.
pub(super) fn read_window(
    raw: &RawValue,
    at_most: NonZeroU32,
) -> Result<StartWindow, StartDecodeError> {
    let fields = object(raw).ok_or_else(|| problem("a window that is not a JSON object"))?;
    let count = field(&fields, "count")
        .and_then(integer)
        .and_then(|count| u32::try_from(count).ok())
        .ok_or_else(|| problem("a window whose count is not an integer from 0 to 2^32 - 1"))?;
    if count > at_most.get() {
        return Err(problem(format!(
            "a window of {count} events, above the {at_most} the query asks for"
        )));
    }
    let first = field(&fields, "first");
    let last = field(&fields, "last");
    let Some(count) = NonZeroU32::new(count) else {
        if first.is_some() || last.is_some() {
            return Err(problem("a window of 0 events with a first or a last"));
        }
        return Ok(StartWindow::Empty);
    };
    let (Some(first), Some(last)) = (first, last) else {
        return Err(problem("a window of events without a first and a last"));
    };
    let (first, last) = (end(first, "first")?, end(last, "last")?);
    check_ends(count, first, last)?;
    Ok(StartWindow::Events { count, first, last })
}

/// Checks that `count` events fit from `first` to `last`, and that one
/// event is both.
fn check_ends(
    count: NonZeroU32,
    first: WindowEnd,
    last: WindowEnd,
) -> Result<(), StartDecodeError> {
    if first.seq > last.seq {
        return Err(problem(format!(
            "a window whose first sequence {} is above its last, {}",
            first.seq, last.seq
        )));
    }
    let room = last.seq.get() - first.seq.get() + 1;
    if room < i64::from(count.get()) {
        return Err(problem(format!(
            "a window of {count} events from sequence {} to {}",
            first.seq, last.seq
        )));
    }
    if count.get() == 1 && first != last {
        return Err(problem("a window of 1 event whose first is not its last"));
    }
    Ok(())
}

/// The end `raw` holds, the window's `name`.
fn end(raw: &RawValue, name: &str) -> Result<WindowEnd, StartDecodeError> {
    let fields =
        object(raw).ok_or_else(|| problem(format!("a window whose {name} is not an object")))?;
    let seq = field(&fields, "seq")
        .and_then(sequence)
        .and_then(|seq| Seq::try_from(seq).ok())
        .ok_or_else(|| {
            problem(format!(
                "a window whose {name}.seq is not an integer from 1 to {MAX_SEQUENCE}"
            ))
        })?;
    let created = field(&fields, "created").and_then(time).ok_or_else(|| {
        problem(format!(
            "a window whose {name}.created is not an RFC 3339 time"
        ))
    })?;
    Ok(WindowEnd { seq, created })
}
