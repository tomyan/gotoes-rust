//! Reading a start line and a start frame's data, as the client reads a
//! response (section 2: an unknown field is ignored, a field written twice
//! is its last value, `null` is absent), with the client's texts of slices
//! Q2 and R1 for each problem.

use std::collections::HashMap;
use std::fmt;

use gotoes::{Seq, StoreError, StoreErrorKind};
use serde_json::value::RawValue;

use super::{StartAt, StartData, StartExpected, StartLine};
use crate::{MAX_SEQUENCE, time_text};

#[cfg(test)]
mod tests;
mod window;

use window::read_window;

/// Why a start line or a start frame's data is not one the answer to the
/// request may carry.
///
/// Its text is the problem alone, such as `a start line without after`;
/// it has no source. Its [`StoreError`] kind is `Other`: a malformed start
/// stands for none of Go's error values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartDecodeError {
    problem: String,
}

impl fmt::Display for StartDecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.problem)
    }
}

impl std::error::Error for StartDecodeError {}

impl StoreError for StartDecodeError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// The refusal with `problem`.
fn problem(problem: impl Into<String>) -> StartDecodeError {
    StartDecodeError {
        problem: problem.into(),
    }
}

impl StartLine {
    /// Reads the start line `line` of the answer to a request that asked
    /// `expected`: a JSON object holding `start`, an object whose `after`
    /// is `null` or an integer from 0 to 2^53 − 1; its `window` when
    /// `expected` asks for one, and its `from_time` when `expected` asks
    /// for it, each then required. A field not asked for is neither read
    /// nor checked.
    ///
    /// # Errors
    ///
    /// A [`StartDecodeError`] naming the first problem found.
    pub fn decode(line: &[u8], expected: StartExpected) -> Result<Self, StartDecodeError> {
        let start = serde_json::from_slice::<Box<RawValue>>(line)
            .ok()
            .as_deref()
            .and_then(object)
            .and_then(|fields| fields.get("start").cloned())
            .ok_or_else(|| problem("a first line that is not the start line"))?;
        let fields =
            object(&start).ok_or_else(|| problem("a start line whose start is not an object"))?;
        let after = read_after(&fields)?;
        let window = match expected.window {
            Some(at_most) => {
                let window = field(&fields, "window").ok_or_else(|| {
                    problem("the start line of a latest_n query without a window")
                })?;
                Some(read_window(window, at_most)?)
            }
            None => None,
        };
        let from_time = read_from_time(Some(&fields), expected)?;
        Ok(Self::new(after, StartData { window, from_time }))
    }
}

impl StartData {
    /// Reads a start frame's `data:` line, `None` when the frame has none,
    /// of the answer to a request that asked `expected`: data that is
    /// present must be a JSON object; then its `from_time` when `expected`
    /// asks for it, and its `window` when `expected` asks for one, each
    /// then required. A field not asked for is neither read nor checked.
    ///
    /// # Errors
    ///
    /// A [`StartDecodeError`] naming the first problem found.
    pub fn decode_frame(
        data: Option<&str>,
        expected: StartExpected,
    ) -> Result<Self, StartDecodeError> {
        let fields = match data {
            Some(data) => Some(
                serde_json::from_str::<Box<RawValue>>(data)
                    .ok()
                    .as_deref()
                    .and_then(object)
                    .ok_or_else(|| problem("a start frame whose data is not a JSON object"))?,
            ),
            None => None,
        };
        let from_time = read_from_time(fields.as_ref(), expected)?;
        let Some(at_most) = expected.window else {
            return Ok(Self {
                window: None,
                from_time,
            });
        };
        let window = fields
            .as_ref()
            .and_then(|fields| field(fields, "window"))
            .ok_or_else(|| {
                problem("the first start frame of a latest_n stream without a window")
            })?;
        Ok(Self {
            window: Some(read_window(window, at_most)?),
            from_time,
        })
    }
}

/// The fields of a JSON object, read as section 2 reads a response: a
/// field written twice is its last value.
type Fields = HashMap<String, Box<RawValue>>;

/// The fields of `raw`, when it is a JSON object.
fn object(raw: &RawValue) -> Option<Fields> {
    serde_json::from_str(raw.get()).ok()
}

/// The field `name` of `fields`, `None` when it is absent or null.
fn field<'a>(fields: &'a Fields, name: &str) -> Option<&'a RawValue> {
    fields
        .get(name)
        .map(AsRef::as_ref)
        .filter(|value| value.get() != "null")
}

/// `raw` as an integer of section 2: decimal digits only, with no
/// fraction, exponent or sign.
fn integer(raw: &RawValue) -> Option<u64> {
    let text = raw.get();
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `raw` as an integer of section 2 from 0 to [`MAX_SEQUENCE`].
fn sequence(raw: &RawValue) -> Option<i64> {
    integer(raw)
        .and_then(|value| i64::try_from(value).ok())
        .filter(|value| *value <= MAX_SEQUENCE)
}

/// `raw` as a JSON string holding an RFC 3339 time, read through
/// [`time_text`].
fn time(raw: &RawValue) -> Option<time::OffsetDateTime> {
    if !raw.get().starts_with('"') {
        return None;
    }
    let text: String = serde_json::from_str(raw.get()).ok()?;
    time_text::parse(&text)
}

/// The `after` of a start line's `fields`.
fn read_after(fields: &Fields) -> Result<StartAt, StartDecodeError> {
    match fields.get("after").map(|after| (after.get(), after)) {
        Some(("null", _)) => Ok(StartAt::NoSequence),
        Some((_, after)) => match sequence(after) {
            Some(0) => Ok(StartAt::Beginning),
            Some(seq) => Seq::try_from(seq)
                .map(StartAt::After)
                .map_err(|_| not_after()),
            None => Err(not_after()),
        },
        None => Err(problem("a start line without after")),
    }
}

/// The refusal of an `after` that is not a start.
fn not_after() -> StartDecodeError {
    problem(format!(
        "a start line whose after is not null or an integer from 0 to {MAX_SEQUENCE}"
    ))
}

/// The `from_time` of `fields`, read only when `expected` asks for it, when
/// it must be present and an RFC 3339 time.
fn read_from_time(
    fields: Option<&Fields>,
    expected: StartExpected,
) -> Result<Option<time::OffsetDateTime>, StartDecodeError> {
    if !expected.from_time {
        return Ok(None);
    }
    fields
        .and_then(|fields| field(fields, "from_time"))
        .and_then(time)
        .map(Some)
        .ok_or_else(|| {
            problem("the first start of a query from a time without a from_time that is a time")
        })
}
