//! Decoding a checkpoint's payload as Go's `encoding/json` decodes it into
//! `system.GapFilledCheckpoint`, so that the store reads a stored
//! checkpoint as the Go store reads it.
//!
//! Go's rules, which a derived decoder does not follow: a field that is
//! absent or `null` keeps its zero value; a name matches whatever its case;
//! a field written twice takes the last value; fields the type does not
//! have are passed over; `null` for the whole payload decodes; the sequence
//! is an integer an `int64` holds; the time is a string holding an RFC 3339
//! time and no escape; values nest at most 10,000 levels deep.

use std::fmt;

use serde::Deserializer as _;
use serde::de::{Error as _, MapAccess, Visitor};
use serde_json::value::RawValue;
use time::macros::datetime;

use crate::go_json_string::unquote;
use crate::go_time::parse_rfc3339;
use crate::system::GapFilledCheckpoint;

#[cfg(test)]
mod tests;

/// The deepest nesting Go's decoder reads. The payload's own object is the
/// first level, so a field's value may nest one level less.
const MAX_NESTING_DEPTH: usize = 10_000;

impl GapFilledCheckpoint {
    /// Decodes a checkpoint's payload. The error's text is this decoder's,
    /// not Go's.
    pub(crate) fn from_json(data: &str) -> Result<Self, serde_json::Error> {
        let mut deserializer = serde_json::Deserializer::from_str(data);
        let checkpoint = deserializer.deserialize_any(CheckpointVisitor)?;
        deserializer.end()?;
        Ok(checkpoint)
    }

    /// Go's zero value: sequence 0, the first instant of year 1, no node.
    fn zero() -> Self {
        Self {
            checkpoint_seq: 0,
            checkpoint_time: datetime!(0001-01-01 00:00:00 UTC),
            node_id: String::new(),
        }
    }

    /// Stores the value written as `raw` in the field `name` names, if it
    /// names one. `null` stores nothing.
    fn set(&mut self, name: &str, raw: &str) -> Result<(), String> {
        if nesting_depth(raw) >= MAX_NESTING_DEPTH {
            return Err("exceeded max depth".to_owned());
        }
        if raw == "null" {
            return Ok(());
        }
        match folded(name).as_str() {
            "CHECKPOINT_SEQ" => self.checkpoint_seq = sequence(raw)?,
            "CHECKPOINT_TIME" => {
                self.checkpoint_time = string_text(raw)
                    .and_then(parse_rfc3339)
                    .ok_or_else(|| format!("checkpoint_time {raw} is not an RFC 3339 time"))?;
            }
            "NODE_ID" => {
                string_text(raw).ok_or_else(|| format!("node_id {raw} is not a string"))?;
                self.node_id = unquote(raw);
            }
            _ => {}
        }
        Ok(())
    }
}

/// How deep the arrays and objects of the JSON value `raw` nest: 0 for a
/// value that is neither. Brackets inside a string are not counted.
fn nesting_depth(raw: &str) -> usize {
    let (mut depth, mut deepest) = (0_usize, 0);
    let (mut in_string, mut escaped) = (false, false);
    for byte in raw.bytes() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => in_string = !in_string,
            _ if in_string => {}
            b'[' | b'{' => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            b']' | b'}' => depth -= 1,
            _ => {}
        }
    }
    deepest
}

/// The sequence a JSON number names. JSON has no number that begins with
/// `+` and none with a needless leading zero, so what parses as an `i64`
/// here is what Go's `strconv.ParseInt` accepts.
fn sequence(raw: &str) -> Result<i64, String> {
    raw.parse()
        .map_err(|_| format!("checkpoint_seq {raw} is not an integer an int64 holds"))
}

/// The text between the quotes of a JSON string, escapes not decoded.
/// `None` when `raw` is not a string.
fn string_text(raw: &str) -> Option<&str> {
    raw.strip_prefix('"')?.strip_suffix('"')
}

/// `name` as Go folds a field name before comparing it: ASCII letters in
/// capitals, and the two characters outside ASCII whose case folding is an
/// ASCII letter, the long s and the Kelvin sign.
fn folded(name: &str) -> String {
    name.chars()
        .map(|character| match character {
            '\u{17f}' => 'S',
            '\u{212a}' => 'K',
            _ => character.to_ascii_uppercase(),
        })
        .collect()
}

/// Reads a checkpoint from a JSON object or `null`.
struct CheckpointVisitor;

impl<'de> Visitor<'de> for CheckpointVisitor {
    type Value = GapFilledCheckpoint;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a checkpoint object or null")
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(GapFilledCheckpoint::zero())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut checkpoint = GapFilledCheckpoint::zero();
        while let Some(name) = map.next_key::<&RawValue>()? {
            let value: &RawValue = map.next_value()?;
            checkpoint
                .set(&unquote(name.get()), value.get())
                .map_err(A::Error::custom)?;
        }
        Ok(checkpoint)
    }
}
