//! The payload of a rollup event. Go: `Rollup[S]` of `rollup.go`.

#[cfg(test)]
mod tests;
mod through_seq;

use std::num::NonZeroU32;

use gotoes::{Payload, Seq};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::object_only::ObjectOnly;

/// Projection state derived from source events up to a sequence: the
/// payload of a rollup event. Its JSON is Go's:
/// `{"projection":...,"version":...,"through_sequence":...,"state":...}`,
/// with `through_sequence` 0 when the rollup covers no event.
///
/// A rollup is derived state for erasure purposes, and is not exempt from
/// physical erasure. An application that folds personal data into `state`
/// must rebuild or erase the affected rollups when their source events are
/// physically erased.
///
/// # Examples
///
/// ```
/// use std::num::NonZeroU32;
///
/// use gotoes::Seq;
/// use gotoes_projection::Rollup;
///
/// let rollup = Rollup {
///     projection: "quote_count".to_owned(),
///     version: NonZeroU32::MIN,
///     through_seq: Some(Seq::try_from(12)?),
///     state: 3_u32,
/// };
/// assert_eq!(
///     serde_json::to_string(&rollup)?,
///     r#"{"projection":"quote_count","version":1,"through_sequence":12,"state":3}"#
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rollup<S> {
    /// The projection's name.
    pub projection: String,
    /// The projection's version.
    pub version: NonZeroU32,
    /// The sequence of the last source event folded into `state`; `None`
    /// when none was.
    pub through_seq: Option<Seq>,
    /// The projection's state after that event. It must be present in
    /// the JSON; whether it may be `null` is `S`'s to decide.
    pub state: S,
}

/// The JSON form of [`Rollup`]: the functions serde derives for it are
/// written on this private type, so that `Rollup` has only the trait
/// implementations below, and no inherent `deserialize` that would skip
/// the refusal of an array.
#[derive(Serialize, Deserialize)]
#[serde(
    remote = "Rollup",
    bound(serialize = "S: Serialize", deserialize = "S: Deserialize<'de>")
)]
struct RollupJson<S> {
    projection: String,
    version: NonZeroU32,
    #[serde(rename = "through_sequence", with = "through_seq")]
    through_seq: Option<Seq>,
    #[serde(deserialize_with = "present")]
    state: S,
}

impl<S: Serialize> Serialize for Rollup<S> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        RollupJson::serialize(self, serializer)
    }
}

impl<'de, S: Deserialize<'de>> Deserialize<'de> for Rollup<S> {
    /// Decodes from a JSON object only, as Go's decoder does; a derived
    /// decoder would also read an array of the fields in order.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        RollupJson::deserialize(ObjectOnly(deserializer))
    }
}

/// A projection state that rollups are written for: it names the schema
/// type of its rollup events. Go registers each `Rollup[S]` type under a
/// schema in its registry; here the state type names it, as a payload
/// type names its own schema ([`Payload`]).
///
/// # Examples
///
/// ```
/// use gotoes::Payload;
/// use gotoes_projection::{Rollup, RollupState};
///
/// #[derive(serde::Serialize, serde::Deserialize)]
/// struct QuoteCount(u32);
///
/// impl RollupState for QuoteCount {
///     const ROLLUP_SCHEMA_TYPE: &'static str = "quote_count_rollup_v1";
/// }
///
/// assert_eq!(<Rollup<QuoteCount> as Payload>::SCHEMA_TYPE, "quote_count_rollup_v1");
/// ```
pub trait RollupState: Serialize + DeserializeOwned {
    /// The schema type of every rollup event of this state.
    const ROLLUP_SCHEMA_TYPE: &'static str;
}

impl<S: RollupState> Payload for Rollup<S> {
    /// `S::ROLLUP_SCHEMA_TYPE`. A program that writes or loads the rollups
    /// of a state whose rollup schema type is empty does not build, as Go's
    /// `FastLoad` refuses an empty rollup schema:
    ///
    /// ```compile_fail
    /// use gotoes::Payload;
    /// use gotoes_projection::{Rollup, RollupState};
    ///
    /// #[derive(serde::Serialize, serde::Deserialize)]
    /// struct Nameless(u32);
    ///
    /// impl RollupState for Nameless {
    ///     const ROLLUP_SCHEMA_TYPE: &'static str = "";
    /// }
    ///
    /// let _ = <Rollup<Nameless> as Payload>::SCHEMA_TYPE;
    /// ```
    const SCHEMA_TYPE: &'static str = {
        assert!(
            !S::ROLLUP_SCHEMA_TYPE.is_empty(),
            "a rollup schema type must not be empty"
        );
        S::ROLLUP_SCHEMA_TYPE
    };
}

/// Decodes a field that must be present. Without it, serde lets a field of
/// an `Option` type be absent.
pub(crate) fn present<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer)
}
