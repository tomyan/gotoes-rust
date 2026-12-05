//! The ULID made for an event appended without an ID (founder decision 6):
//! the `ulid` crate's layout, the time from the caller, the random part
//! from the operating system. Go: `ulid.Make()` in `store.PrepareEvent`,
//! whose ids made in one process in the same millisecond increase: the
//! last id's random part is kept and incremented.

use std::sync::{Arc, Mutex, PoisonError};

use time::OffsetDateTime;
use ulid::Ulid;

use super::PrepareCause;

/// The last ULID made in this process, as Go's `ulid.Make` keeps its
/// monotonic entropy for the process.
static LAST: Mutex<Option<Ulid>> = Mutex::new(None);

/// A new ULID for an event created at `now`, as its 26 characters. A
/// ULID's time part is 48 bits of milliseconds since 1970, up to the year
/// 10889; the latest time an `OffsetDateTime` holds, in the year 9999, is
/// within it, so only a time before 1970 has no ULID.
pub(super) fn new_ulid(now: OffsetDateTime) -> Result<String, PrepareCause> {
    let millis = u64::try_from(now.unix_timestamp_nanos().div_euclid(1_000_000))
        .map_err(|_| PrepareCause::IdTimeOutOfRange(now))?;
    // A lock held by a thread that panicked still holds a valid ULID.
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let next = match last.and_then(|last| following(last, millis)) {
        Some(next) => next,
        None => Ulid::from_parts(millis, random_part()?),
    };
    *last = Some(next);
    Ok(next.to_string())
}

/// The ULID after `last` when it has the same millisecond, `None` when it
/// has another or its random part is spent. Go's `Make` panics when it is
/// spent; a new random part is drawn instead.
fn following(last: Ulid, millis: u64) -> Option<Ulid> {
    if last.timestamp_ms() == millis {
        last.increment().ok()
    } else {
        None
    }
}

/// 80 random bits from the operating system, the low bits of a `u128`.
fn random_part() -> Result<u128, PrepareCause> {
    let mut random = [0_u8; 16];
    getrandom::fill(&mut random[6..]).map_err(|error| PrepareCause::IdRandom(Arc::new(error)))?;
    Ok(u128::from_be_bytes(random))
}
