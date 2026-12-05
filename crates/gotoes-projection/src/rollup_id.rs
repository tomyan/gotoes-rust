//! The deterministic ID of a rollup event. Go: `RollupID` of `writer.go`.

#[cfg(test)]
mod tests;

use std::fmt::Write;
use std::num::NonZeroU32;

use gotoes::Seq;
use serde::Serialize;

use sha2::{Digest, Sha256};

use crate::go_json::go_escaped;

/// What the ID is a digest of, with Go's field names and order.
#[derive(Serialize)]
struct Identity<'a> {
    projection: &'a str,
    version: NonZeroU32,
    owner: &'a str,
    through_sequence: i64,
}

/// The event ID of the rollup of `projection` at `version`, for `owner`,
/// covering the events up to `through_seq`: `rollup-` and the lower-case
/// hexadecimal SHA-256 of the JSON
/// `{"projection":...,"version":...,"owner":...,"through_sequence":...}` as
/// Go's `json.Marshal` writes it, with `through_sequence` 0 for `None`. Two
/// writes that cover the same events have the same ID, so the store takes
/// the second as a retry of the first. Go: `RollupID`.
///
/// # Examples
///
/// ```
/// use std::num::NonZeroU32;
///
/// use gotoes::Seq;
/// use gotoes_projection::rollup_id;
///
/// let id = rollup_id("quote_count", NonZeroU32::MIN, "team:demo", Some(Seq::try_from(12)?));
/// assert!(id.starts_with("rollup-"));
/// assert_eq!(id.len(), "rollup-".len() + 64);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn rollup_id(
    projection: &str,
    version: NonZeroU32,
    owner: &str,
    through_seq: Option<Seq>,
) -> String {
    let digest = Sha256::digest(identity(projection, version, owner, through_seq));
    let mut id = String::with_capacity(7 + 64);
    id.push_str("rollup-");
    for byte in digest {
        // Writing to a String cannot fail.
        let _ = write!(id, "{byte:02x}");
    }
    id
}

/// The bytes the rollup ID is a digest of: the JSON
/// `{"projection":...,"version":...,"owner":...,"through_sequence":...}` as
/// Go's `json.Marshal` writes it, with `through_sequence` 0 for `None`.
fn identity(
    projection: &str,
    version: NonZeroU32,
    owner: &str,
    through_seq: Option<Seq>,
) -> String {
    let identity = Identity {
        projection,
        version,
        owner,
        through_sequence: through_seq.map_or(0, Seq::get),
    };
    // Encoding a struct of strings and integers to a string cannot fail:
    // serde_json fails only for a map key that is not a string, or a
    // Serialize implementation that reports an error.
    let json = serde_json::to_string(&identity).unwrap_or_default();
    go_escaped(&json)
}
