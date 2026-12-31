//! The limits a Durable Object puts on the store that the other stores do
//! not have: the size of a row (founder decision 100) and the largest
//! integer a JavaScript number holds exactly, which bounds the sequences
//! and the seed (slice DO1's report, point 1).

use gotoes::{Event, Seq};

use crate::{Error, OpenError};

#[cfg(test)]
mod tests;

/// The largest event, in bytes, the store writes as one row: an event
/// above it is refused with [`Error::EventTooLarge`] and nothing of its
/// batch is stored (founder decision 100).
///
/// Cloudflare's limits page for Durable Objects
/// (<https://developers.cloudflare.com/durable-objects/platform/limits/>,
/// "SQL storage limits"; read from its source in `cloudflare/cloudflare-docs`
/// on 2026-12-31) gives "Maximum string, `BLOB` or table row size: 8 MB"
/// without saying whether a MB is 10^6 or 2^20 bytes; the lower is taken.
///
/// An event's size is the bytes of each of its text columns (the key's
/// five texts, the schema type, the actor, the agent and the payload's
/// JSON) and 8 for each of its eight integer columns. `SQLite`'s record
/// header is not counted; whether Cloudflare counts it is checked in a
/// later slice, under Miniflare.
///
/// # Examples
///
/// ```
/// assert_eq!(gotoes_durableobject::EVENT_SIZE_LIMIT, 8_000_000);
/// ```
pub const EVENT_SIZE_LIMIT: usize = 8_000_000;

/// The highest sequence the store gives, and the highest seed it takes:
/// `Number.MAX_SAFE_INTEGER`, 2^53 − 1, the largest integer a JavaScript
/// number holds exactly. Larger integers are rounded on their way through
/// JavaScript (slice DO1's report, point 1). An `i64`, as `gotoes::Seq`
/// has no `const` constructor.
///
/// # Examples
///
/// ```
/// assert_eq!(gotoes_durableobject::SEQ_LIMIT, (1_i64 << 53) - 1);
/// ```
pub const SEQ_LIMIT: i64 = 9_007_199_254_740_991;

/// The bytes of an integer column, as [`EVENT_SIZE_LIMIT`] counts them.
const INTEGER_BYTES: usize = 8;

/// The integer columns of an event's row: its sequence, its creation time
/// (three), whether it has an erasure, and its expiry (three).
const INTEGER_COLUMNS: usize = 8;

/// The size of `event`'s row, as [`EVENT_SIZE_LIMIT`] counts it.
pub(crate) fn event_size(event: &Event) -> usize {
    let metadata = &event.metadata;
    let texts = [
        metadata.owner.as_str(),
        metadata.namespace.as_str(),
        metadata.aggregate_type.as_str(),
        metadata.aggregate_id.as_str(),
        metadata.id.as_str(),
        metadata.schema_type.as_str(),
        metadata.origin.actor.as_str(),
        metadata.origin.agent.as_deref().unwrap_or(""),
        event.data.get(),
    ];
    texts
        .iter()
        .map(|text| text.len())
        .fold(INTEGER_BYTES * INTEGER_COLUMNS, usize::saturating_add)
}

/// [`Error::EventTooLarge`] for the first event of `accepted` whose row is
/// above [`EVENT_SIZE_LIMIT`]. The shared append calls it over the accepted
/// batch before it checks the last sequence against [`SEQ_LIMIT`] and
/// inserts a row, so that nothing of a refused batch is stored.
pub(crate) fn refuse(accepted: &[Event]) -> Result<(), Error> {
    accepted
        .iter()
        .enumerate()
        .map(|(position, event)| (position, event_size(event)))
        .find(|&(_, size)| size > EVENT_SIZE_LIMIT)
        .map_or(Ok(()), |(position, size)| {
            Err(Error::EventTooLarge {
                position,
                size,
                limit: EVENT_SIZE_LIMIT,
            })
        })
}

/// [`OpenError::SeedOutOfRange`] for a seed above [`SEQ_LIMIT`].
pub(crate) fn check_seed(seed: Option<Seq>) -> Result<(), OpenError> {
    match seed {
        Some(seed) if seed.get() > SEQ_LIMIT => Err(OpenError::SeedOutOfRange { seed }),
        _ => Ok(()),
    }
}
