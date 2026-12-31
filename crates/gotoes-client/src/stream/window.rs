//! The window of a `latest_n` query, as a historical response's start line
//! (`PROTOCOL.md` section 6) and a live stream's start frame (section 7)
//! carry it, read and checked (`MAPPING.md`, slice Q2).

use std::collections::HashMap;
use std::num::NonZeroU32;

use gotoes::{ErasureConfig, Seq, StartWindow, WindowEnd};
use gotoes_protocol::MAX_SEQUENCE;
use serde_json::value::RawValue;

use super::resend::Asked;

#[cfg(test)]
mod tests;

/// The fields of a JSON object, read as section 2 reads a response: a
/// field written twice is its last value.
pub(super) type Fields = HashMap<String, Box<RawValue>>;

/// The fields of `raw`, when it is a JSON object.
pub(super) fn object(raw: &RawValue) -> Option<Fields> {
    serde_json::from_str(raw.get()).ok()
}

/// The field `name` of `fields`, `None` when it is absent or null.
pub(super) fn field<'a>(fields: &'a Fields, name: &str) -> Option<&'a RawValue> {
    fields
        .get(name)
        .map(AsRef::as_ref)
        .filter(|value| value.get() != "null")
}

/// `raw` as an integer of section 2: digits only, with no fraction,
/// exponent or sign.
pub(super) fn integer(raw: &RawValue) -> Option<u64> {
    let text = raw.get();
    // An empty text has only digits and does not parse.
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The window `raw` holds, of a request whose `latest_n` is `latest_n` and
/// whose `limit` is `limit`; or what is wrong with it, in the words of a
/// malformed response. It must be an object with `count` an integer from
/// 0 to 2^32 − 1; with no `first` or `last` when `count` is 0, and
/// otherwise both, each with `seq` (an integer from 1 to 2^53 − 1) and
/// `created` (an RFC 3339 time), `first.seq` at most `last.seq`, room
/// between them for `count` events, and `first` equal to `last` when
/// `count` is 1. `count` must be at most `latest_n` and at most `limit`.
pub(super) fn read_window(
    raw: &RawValue,
    latest_n: NonZeroU32,
    limit: Option<NonZeroU32>,
) -> Result<StartWindow, String> {
    let fields = object(raw).ok_or("a window that is not a JSON object")?;
    let count = field(&fields, "count")
        .and_then(integer)
        .and_then(|count| u32::try_from(count).ok())
        .ok_or("a window whose count is not an integer from 0 to 2^32 - 1")?;
    let most = smaller_of(latest_n, limit);
    if count > most.get() {
        return Err(format!(
            "a window of {count} events, above the {most} the query asks for"
        ));
    }
    let first = field(&fields, "first");
    let last = field(&fields, "last");
    let Some(count) = NonZeroU32::new(count) else {
        if first.is_some() || last.is_some() {
            return Err("a window of 0 events with a first or a last".to_owned());
        }
        return Ok(StartWindow::Empty);
    };
    let (Some(first), Some(last)) = (first, last) else {
        return Err("a window of events without a first and a last".to_owned());
    };
    let (first, last) = (end(first, "first")?, end(last, "last")?);
    check_ends(count, first, last)?;
    Ok(StartWindow::Events { count, first, last })
}

/// Checks that `count` events fit from `first` to `last`, and that one
/// event is both.
fn check_ends(count: NonZeroU32, first: WindowEnd, last: WindowEnd) -> Result<(), String> {
    if first.seq > last.seq {
        return Err(format!(
            "a window whose first sequence {} is above its last, {}",
            first.seq, last.seq
        ));
    }
    let room = last.seq.get() - first.seq.get() + 1;
    if room < i64::from(count.get()) {
        return Err(format!(
            "a window of {count} events from sequence {} to {}",
            first.seq, last.seq
        ));
    }
    if count.get() == 1 && first != last {
        return Err("a window of 1 event whose first is not its last".to_owned());
    }
    Ok(())
}

/// The end `raw` holds, the window's `name`.
fn end(raw: &RawValue, name: &str) -> Result<WindowEnd, String> {
    let fields = object(raw).ok_or_else(|| format!("a window whose {name} is not an object"))?;
    let seq = field(&fields, "seq")
        .and_then(integer)
        .and_then(|seq| i64::try_from(seq).ok())
        .filter(|seq| *seq <= MAX_SEQUENCE)
        .and_then(|seq| Seq::try_from(seq).ok())
        .ok_or_else(|| {
            format!("a window whose {name}.seq is not an integer from 1 to {MAX_SEQUENCE}")
        })?;
    let created = field(&fields, "created")
        .and_then(time)
        .ok_or_else(|| format!("a window whose {name}.created is not an RFC 3339 time"))?;
    Ok(WindowEnd { seq, created })
}

/// `raw` as a time, read by the rules of the `gotoes` crate (`MAPPING.md`,
/// "times in JSON"), which are private to it: through [`ErasureConfig`],
/// its one public type that reads a single time.
fn time(raw: &RawValue) -> Option<time::OffsetDateTime> {
    if !raw.get().starts_with('"') {
        return None;
    }
    let object = format!(r#"{{"expires_at":{}}}"#, raw.get());
    serde_json::from_str::<ErasureConfig>(&object)
        .ok()?
        .expires_at
}

/// The `from_time` of a start line's or start frame's `fields`, of a
/// request that asked `asked`: read only when the request starts at a time
/// (`MAPPING.md`, slice R1), when it must be present and an RFC 3339 time;
/// or what is wrong, in the words of a malformed response.
pub(super) fn read_from_time(
    fields: Option<&Fields>,
    asked: Asked,
) -> Result<Option<time::OffsetDateTime>, &'static str> {
    if !asked.at_time {
        return Ok(None);
    }
    fields
        .and_then(|fields| field(fields, "from_time"))
        .and_then(time)
        .map(Some)
        .ok_or("the first start of a query from a time without a from_time that is a time")
}

/// The most events a query of the latest `latest_n` with `limit` gives:
/// the smaller of the two.
pub(super) fn smaller_of(latest_n: NonZeroU32, limit: Option<NonZeroU32>) -> NonZeroU32 {
    limit.map_or(latest_n, |limit| limit.min(latest_n))
}
