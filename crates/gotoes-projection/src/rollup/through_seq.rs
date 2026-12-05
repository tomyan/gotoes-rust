//! `through_sequence` as Go writes it: an integer, 0 when the rollup
//! covers no event.

use gotoes::Seq;
use serde::de::{self, Deserialize, Deserializer};
use serde::ser::Serializer;

/// `seq`'s integer, or 0 for `None`.
#[expect(
    clippy::ref_option,
    reason = "serde's `with` passes a reference to the field, an `Option`"
)]
pub(super) fn serialize<S: Serializer>(
    seq: &Option<Seq>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_i64(seq.map_or(0, Seq::get))
}

/// 0 as `None`, a sequence as itself; an integer below 0 is refused, as
/// Go's `FastLoad` refuses a negative `ThroughSequence`.
pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Seq>, D::Error> {
    let value = i64::deserialize(deserializer)?;
    if value == 0 {
        return Ok(None);
    }
    Seq::try_from(value).map(Some).map_err(de::Error::custom)
}
