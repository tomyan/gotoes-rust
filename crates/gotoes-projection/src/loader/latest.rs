//! The latest rollup of a scope. Go: `latestRollup` and `assertRollup`.

use std::future::poll_fn;
use std::num::NonZeroU32;
use std::pin::pin;
use std::sync::Arc;

use futures_core::Stream;
use gotoes::{EventStore, Payload, QueryOptions, Seq, Start};
use serde::{Deserialize, Deserializer};

use super::FastLoadError;
use crate::object_only::ObjectOnly;
use crate::rollup::present;
use crate::{ProjectionScope, Rollup, RollupState};

/// The rollup a loader starts from: its state, and the last sequence it
/// covers.
#[derive(Debug)]
pub(super) struct Boundary<T> {
    pub(super) state: T,
    pub(super) through_seq: Option<Seq>,
}

/// A stored rollup as Go's `FastLoad` reads it: the version and
/// `through_sequence` any `i64`, and the projection's name, which it does
/// not use.
#[derive(Deserialize)]
#[serde(remote = "Self", bound(deserialize = "T: Deserialize<'de>"))]
struct Stored<T> {
    #[serde(rename = "projection")]
    _projection: String,
    #[serde(rename = "version")]
    _version: i64,
    through_sequence: i64,
    #[serde(deserialize_with = "present")]
    state: T,
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Stored<T> {
    /// Decodes from a JSON object only, as Go's decoder does.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize(ObjectOnly(deserializer))
    }
}

/// The scope's rollup with the highest sequence, or `None` when it has
/// none.
pub(super) async fn latest_rollup<S, T>(
    store: &S,
    scope: &ProjectionScope,
) -> Result<Option<Boundary<T>>, FastLoadError<S::Error>>
where
    S: EventStore,
    T: RollupState,
{
    let rollups = scope
        .filter()
        .clone()
        .with_schema_types([<Rollup<T> as Payload>::SCHEMA_TYPE]);
    let latest = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::MIN));
    let mut events = pin!(store.query_events(vec![rollups], latest).await);
    let Some(item) = poll_fn(|context| events.as_mut().poll_next(context)).await else {
        return Ok(None);
    };
    let event = item.map_err(FastLoadError::ReadRollup)?.event;
    let stored: Stored<T> = serde_json::from_str(event.data.get())
        .map_err(|error| FastLoadError::DecodeRollup(Arc::new(error)))?;
    let seq = event.metadata.seq;
    if stored.through_sequence < 0 || stored.through_sequence >= seq.get() {
        return Err(FastLoadError::RollupThroughSeq {
            through_seq: stored.through_sequence,
            seq,
        });
    }
    Ok(Some(Boundary {
        state: stored.state,
        through_seq: Seq::try_from(stored.through_sequence).ok(),
    }))
}
