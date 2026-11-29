//! Times on the wire (`PROTOCOL.md`, section 2): RFC 3339 strings in UTC
//! with at most nine fraction digits, written as Go's `time.Time` encodes
//! a UTC time: `2026-11-29T10:15:30.123456789Z`.

use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

#[cfg(test)]
mod tests;

/// The date and time of day: a digit where the pattern has `d`.
const DATE_TIME_SHAPE: &str = "dddd-dd-ddTdd:dd:dd";
/// The fraction digits a time holds: nanoseconds.
const FRACTION_DIGITS: usize = 9;

/// The wire text of `time`, which is the same instant in UTC. `None` when
/// that instant in UTC is outside the years 0 to 9999, which the text
/// cannot hold.
pub(crate) fn format(time: OffsetDateTime) -> Option<String> {
    time.checked_to_offset(UtcOffset::UTC)?
        .format(&Rfc3339)
        .ok()
}

/// Parses a wire time. `None` when `text` is not one: another offset than
/// `Z`, lower-case `t` or `z`, more than nine fraction digits, a 60th
/// second, or a date or time of day that does not exist.
pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
    let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
    if !has_date_time_shape(date_time) || date_time.ends_with("60") {
        return None;
    }
    if !is_fraction(rest.strip_suffix('Z')?) {
        return None;
    }
    OffsetDateTime::parse(text, &Rfc3339).ok()
}

/// True when `text` is [`DATE_TIME_SHAPE`] with a digit wherever it has `d`.
fn has_date_time_shape(text: &str) -> bool {
    text.bytes()
        .zip(DATE_TIME_SHAPE.bytes())
        .all(|(byte, wanted)| match wanted {
            b'd' => byte.is_ascii_digit(),
            _ => byte == wanted,
        })
}

/// True for no fraction, and for `.` followed by one to nine digits.
fn is_fraction(text: &str) -> bool {
    match text.strip_prefix('.') {
        None => text.is_empty(),
        Some(digits) => {
            (1..=FRACTION_DIGITS).contains(&digits.len())
                && digits.bytes().all(|byte| byte.is_ascii_digit())
        }
    }
}
