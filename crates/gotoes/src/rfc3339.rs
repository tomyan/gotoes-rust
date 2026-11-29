//! Times in JSON: RFC 3339 strings, decoded as strictly as Go's
//! `time.Time` decodes them and encoded as Go encodes them.
//!
//! `golden/times.json` records which strings Go accepts. This module
//! accepts the same ones, except three that Go's standard library accepts
//! outside RFC 3339 (`MAPPING.md`, "Times").

use serde::{Deserialize, Deserializer, Serializer, de::Error as _, ser::Error as _};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

#[cfg(test)]
mod tests;

/// The date and time of day: digits where the pattern has `d`.
const DATE_TIME_SHAPE: &str = "dddd-dd-ddTdd:dd:dd";
/// A numeric offset; the sign is checked separately.
const OFFSET_SHAPE: &str = "dd:dd";
/// The fraction digits a time holds: nanoseconds.
const FRACTION_DIGITS: usize = 9;

/// Parses an RFC 3339 time. `None` when `text` is not one.
pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
    let (date_time, rest) = text.split_at_checked(DATE_TIME_SHAPE.len())?;
    if !has_shape(date_time, DATE_TIME_SHAPE) || date_time.ends_with("60") {
        return None;
    }
    let (fraction, zone) = split_fraction(rest)?;
    if !is_zone(zone) {
        return None;
    }
    OffsetDateTime::parse(&format!("{date_time}{fraction}{zone}"), &Rfc3339).ok()
}

/// True when `text` is `shape` with a digit wherever `shape` has `d`.
fn has_shape(text: &str, shape: &str) -> bool {
    text.len() == shape.len()
        && text
            .bytes()
            .zip(shape.bytes())
            .all(|(byte, wanted)| match wanted {
                b'd' => byte.is_ascii_digit(),
                _ => byte == wanted,
            })
}

/// Splits `rest` into the fraction, as `.` and at most nine digits, and
/// what follows it. Digits past the ninth are dropped, as Go drops them.
/// `None` when a `.` is followed by no digit.
fn split_fraction(rest: &str) -> Option<(&str, &str)> {
    let Some(after_point) = rest.strip_prefix('.') else {
        return Some(("", rest));
    };
    let digits = after_point.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let kept = digits.min(FRACTION_DIGITS);
    Some((&rest[..=kept], &after_point[digits..]))
}

/// True for `Z` and for `+hh:mm` or `-hh:mm` with `hh` below 24 and `mm`
/// below 60.
fn is_zone(zone: &str) -> bool {
    if zone == "Z" {
        return true;
    }
    let Some(offset) = zone.strip_prefix(['+', '-']) else {
        return false;
    };
    has_shape(offset, OFFSET_SHAPE) && &offset[..2] < "24" && &offset[3..] < "60"
}

/// Encodes a time as Go does: RFC 3339 with the fraction's trailing zeros
/// removed.
pub(crate) fn serialize<S: Serializer>(
    value: &OffsetDateTime,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let text = value.format(&Rfc3339).map_err(S::Error::custom)?;
    serializer.serialize_str(&text)
}

/// Decodes a time, refusing a string that is not RFC 3339.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<OffsetDateTime, D::Error> {
    let text = String::deserialize(deserializer)?;
    parse(&text).ok_or_else(|| D::Error::custom(format!("{text:?} is not an RFC 3339 time")))
}

/// The same for an optional time. The field must be absent, not `null`,
/// when there is none.
pub(crate) mod option {
    use serde::{Deserializer, Serializer};
    use time::OffsetDateTime;

    /// Encodes the time; the field is skipped when there is none.
    #[expect(
        clippy::ref_option,
        reason = "serde's `with` calls this with a reference to the field, an &Option"
    )]
    pub(crate) fn serialize<S: Serializer>(
        value: &Option<OffsetDateTime>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(time) => super::serialize(time, serializer),
            None => serializer.serialize_none(),
        }
    }

    /// Decodes a time that is present.
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<OffsetDateTime>, D::Error> {
        super::deserialize(deserializer).map(Some)
    }
}
