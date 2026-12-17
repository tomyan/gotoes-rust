//! Times as Go writes and reads them: in the rows the store writes for
//! itself, written in UTC in the `time.RFC3339Nano` layout and read as
//! `time.Time`'s JSON decoder reads an RFC 3339 string; and in the text of
//! an error or a health detail, written in the `time.RFC3339` layout.

use std::fmt;

use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

#[cfg(test)]
mod tests;

/// The length of `2006-01-02T15:04:05`.
const DATE_TIME_LENGTH: usize = 19;
/// The fraction digits a time holds: nanoseconds.
const FRACTION_DIGITS: usize = 9;

/// A time Go's JSON encoder refuses: its year in UTC is outside 0 to 9999.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct YearOutOfRange;

impl fmt::Display for YearOutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "json: error calling MarshalJSON for type time.Time: \
             Time.MarshalJSON: year outside of range [0,9999]",
        )
    }
}

/// `time` in UTC, when Go's JSON encoder accepts its year there. A time
/// whose UTC form is past the years an [`OffsetDateTime`] holds is past
/// year 9999.
pub(crate) fn in_utc(time: OffsetDateTime) -> Result<OffsetDateTime, YearOutOfRange> {
    time.checked_to_offset(UtcOffset::UTC)
        .filter(|utc| utc.year() >= 0)
        .ok_or(YearOutOfRange)
}

/// Writes `time` in UTC as Go's `time.RFC3339Nano` layout does: the
/// fraction has no trailing zeros, and no point when it is zero.
pub(crate) fn format_utc(time: OffsetDateTime) -> Result<String, YearOutOfRange> {
    let utc = in_utc(time)?;
    let nanoseconds = format!("{:09}", utc.nanosecond());
    let fraction = nanoseconds.trim_end_matches('0');
    let point = if fraction.is_empty() { "" } else { "." };
    Ok(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{point}{fraction}Z",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second(),
    ))
}

/// `time` as Go's `time.RFC3339` layout writes it: to the second, with
/// `Z` for UTC and the offset otherwise.
pub(crate) fn format_rfc3339(time: OffsetDateTime) -> String {
    let offset = time.offset();
    let zone = if offset.is_utc() {
        "Z".to_owned()
    } else {
        let sign = if offset.is_negative() { '-' } else { '+' };
        format!(
            "{sign}{:02}:{:02}",
            offset.whole_hours().unsigned_abs(),
            offset.minutes_past_hour().unsigned_abs()
        )
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{zone}",
        time.year(),
        u8::from(time.month()),
        time.day(),
        time.hour(),
        time.minute(),
        time.second(),
    )
}

/// Parses an RFC 3339 time as Go's `time.Time` decodes one from JSON.
/// `None` when `text` is not one. Four kinds of string that Go accepts
/// outside RFC 3339 are refused, as the `gotoes` crate refuses them
/// (`MAPPING.md`, "times in JSON: decoding").
pub(crate) fn parse_rfc3339(text: &str) -> Option<OffsetDateTime> {
    let (date_time, rest) = text.split_at_checked(DATE_TIME_LENGTH)?;
    let date = Date::from_calendar_date(
        i32::try_from(number(date_time, 0, 4)?).ok()?,
        Month::try_from(two_digits(date_time, 5)?).ok()?,
        two_digits(date_time, 8)?,
    )
    .ok()?;
    let (nanosecond, zone) = split_fraction(rest);
    let time = Time::from_hms_nano(
        two_digits(date_time, 11)?,
        two_digits(date_time, 14)?,
        two_digits(date_time, 17)?,
        nanosecond,
    )
    .ok()?;
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    let separated = separators
        .iter()
        .all(|&(at, separator)| date_time.as_bytes()[at] == separator);
    separated.then_some(PrimitiveDateTime::new(date, time).assume_offset(offset(zone)?))
}

/// The number written by the `length` digits of `text` from `start`.
/// `None` when one of them is not a digit.
fn number(text: &str, start: usize, length: usize) -> Option<u32> {
    let digits = text.get(start..start + length)?;
    let all_digits = digits.bytes().all(|byte| byte.is_ascii_digit());
    all_digits.then(|| digits.parse().ok())?
}

/// The number written by the two digits of `text` from `start`.
fn two_digits(text: &str, start: usize) -> Option<u8> {
    u8::try_from(number(text, start, 2)?).ok()
}

/// Splits what follows the seconds into the nanoseconds of a fraction and
/// the zone. A fraction is a point and at least one digit; digits past the
/// ninth are dropped, as Go drops them. Without one, all of `rest` is the
/// zone.
fn split_fraction(rest: &str) -> (u32, &str) {
    let Some(after_point) = rest.strip_prefix('.') else {
        return (0, rest);
    };
    let digits = after_point.bytes().take_while(u8::is_ascii_digit).count();
    let kept = &after_point[..digits.min(FRACTION_DIGITS)];
    match format!("{kept:0<FRACTION_DIGITS$}").parse() {
        Ok(nanosecond) if digits > 0 => (nanosecond, &after_point[digits..]),
        _ => (0, rest),
    }
}

/// The offset a zone names: `Z`, or a sign, two digits of hours up to 23,
/// a colon and two digits of minutes up to 59.
fn offset(zone: &str) -> Option<UtcOffset> {
    if zone == "Z" {
        return Some(UtcOffset::UTC);
    }
    let sign = match zone.as_bytes() {
        [b'+', _, _, b':', _, _] => 1,
        [b'-', _, _, b':', _, _] => -1,
        _ => return None,
    };
    let hours = i8::try_from(two_digits(zone, 1)?).ok()?;
    let minutes = i8::try_from(two_digits(zone, 4)?).ok()?;
    // `UtcOffset` refuses 60 minutes and accepts 24 and 25 hours.
    (hours < 24).then(|| UtcOffset::from_hms(sign * hours, sign * minutes, 0).ok())?
}
