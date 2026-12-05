//! The ULID made for an event appended without an ID (founder decision 6):
//! the `ulid` crate's layout, the time from the caller, the random part
//! from the operating system. Go: `ulid.Make()` in `store.PrepareEvent`
//! (`github.com/oklog/ulid/v2` v2.1.0, `MonotonicEntropy`), whose ids made
//! in one process in the same millisecond increase: the last id's random
//! part is kept, and the next adds a random step from 1 to 2^32 - 1.

use std::sync::{Arc, Mutex, PoisonError};

use time::OffsetDateTime;
use ulid::Ulid;

use super::PrepareCause;

#[cfg(test)]
mod tests;

/// The last ULID made in this process, as Go's `ulid.Make` keeps its
/// monotonic entropy for the process.
static LAST: Mutex<Option<Ulid>> = Mutex::new(None);

/// How many steps there are between two ids of one millisecond: Go's
/// `math.MaxUint32` increment bound, exclusive, so steps 1 to 2^32 - 1.
const STEPS: u64 = u32::MAX as u64;

/// The largest random part, 80 bits.
const MAX_RANDOM: u128 = (1 << 80) - 1;

/// A new ULID for an event created at `now`, as its 26 characters. A
/// ULID's time part is 48 bits of milliseconds since 1970, up to the year
/// 10889; the latest time an `OffsetDateTime` holds, in the year 9999, is
/// within it, so only a time before 1970 has no ULID.
pub(super) fn new_ulid(now: OffsetDateTime) -> Result<String, PrepareCause> {
    let millis = u64::try_from(now.unix_timestamp_nanos().div_euclid(1_000_000))
        .map_err(|_| PrepareCause::IdTimeOutOfRange(now))?;
    // A lock held by a thread that panicked still holds a valid ULID.
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let next = next_ulid(*last, millis, &mut fill_random)?;
    *last = Some(next);
    Ok(next.to_string())
}

/// The ULID that follows `last` at `millis`, with random bytes from
/// `fill`: `last` plus a random step when it has the same millisecond, a
/// new random part otherwise. Go's `Make` panics when the step carries
/// past 80 bits; a new random part is drawn instead.
fn next_ulid(
    last: Option<Ulid>,
    millis: u64,
    fill: &mut impl FnMut(&mut [u8]) -> Result<(), PrepareCause>,
) -> Result<Ulid, PrepareCause> {
    if let Some(last) = last.filter(|last| last.timestamp_ms() == millis) {
        let random = last.random() + u128::from(step(fill)?);
        if random <= MAX_RANDOM {
            return Ok(Ulid::from_parts(millis, random));
        }
    }
    let mut bytes = [0_u8; 16];
    fill(&mut bytes[6..])?;
    Ok(Ulid::from_parts(millis, u128::from_be_bytes(bytes)))
}

/// A step from 1 to 2^32 - 1: 64 random bits reduced modulo 2^32 - 1,
/// plus 1. Go draws the same range uniformly (`MonotonicEntropy.random`,
/// `1 + Int63n(math.MaxUint32)`); the reduction favours the lowest
/// values by at most one part in 2^32, and needs no loop.
fn step(fill: &mut impl FnMut(&mut [u8]) -> Result<(), PrepareCause>) -> Result<u64, PrepareCause> {
    let mut bytes = [0_u8; 8];
    fill(&mut bytes)?;
    Ok(u64::from_be_bytes(bytes) % STEPS + 1)
}

/// Fills `bytes` from the operating system's random source.
fn fill_random(bytes: &mut [u8]) -> Result<(), PrepareCause> {
    getrandom::fill(bytes).map_err(|error| PrepareCause::IdRandom(Arc::new(error)))
}
