//! Historical reads. Go: `memorystore/store.go` (`QueryEvents` with
//! `Stream` false, `GetEventBySeq`, `eventMatchesFilters`,
//! `eventMatchesRange`, `refuseUncommitted`) and the historical answer of
//! `from_now.go`.

use gotoes::{Delivery, Event, Filter, QueryOptions, Seq, Start, matches_filters};
use time::OffsetDateTime;

use crate::latest_schema::LatestSchemaBoundaries;
use crate::store::State;
use crate::{Error, MemoryStore};

#[cfg(test)]
mod at_least_tests;
#[cfg(test)]
mod latest_schema_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;

impl MemoryStore {
    /// The stored events `filters` and `options` select, in sequence order,
    /// each the caller's own copy. Go: `Store.QueryEvents` with `Stream`
    /// false, whose stream this returns whole.
    ///
    /// An event is selected when its expiry, if it has one, is after the
    /// time read at the call, [`matches_filters`] accepts it, it is not
    /// above `options.to_seq`, and it is at or after the start: after the
    /// sequence of [`Start::AfterSeq`]; created at or after the time of
    /// [`Start::Time`], or within the [`Start::Interval`] before the call;
    /// the last `n` selected for [`Start::LatestN`]; from each filter's
    /// last event of the schema type for [`Start::LatestOfSchemaType`];
    /// none for [`Start::Now`].
    ///
    /// # Errors
    ///
    /// [`Error::StoreNotStarted`] for a live query, as Go's store answers
    /// one before it is started; [`Error::SequenceNotCommitted`] when the
    /// read asks for at least a sequence the store has not assigned
    /// ([`QueryOptions::at_least_target`]); [`Error::NotSupported`] for a
    /// start or delivery this store does not know.
    pub fn query_events(
        &self,
        filters: &[Filter],
        options: &QueryOptions,
    ) -> Result<Vec<Event>, Error> {
        if !matches!(options.delivery, Delivery::Historical(_)) {
            return Err(refuse_delivery(&options.delivery));
        }
        let now = OffsetDateTime::now_utc();
        let options = options.clone().resolve_time_start(now);
        if options.start == Start::Now {
            return Ok(Vec::new());
        }
        let state = self.read();
        refuse_uncommitted(&state, &options)?;
        let selected = select(&state, filters, &options, now)?;
        Ok(selected.into_iter().cloned().collect())
    }

    /// The stored event with sequence `seq`, the caller's own copy. Go:
    /// `Store.GetEventBySeq`.
    ///
    /// # Errors
    ///
    /// [`Error::EventNotFound`] when no stored event has the sequence, or
    /// its expiry is not after the time read at the call.
    pub fn event_by_seq(&self, seq: Seq) -> Result<Event, Error> {
        let now = OffsetDateTime::now_utc();
        let state = self.read();
        state
            .event(seq)
            .filter(|event| !expired(event, now))
            .cloned()
            .ok_or(Error::EventNotFound { seq })
    }
}

/// The refusal of a delivery that is not historical.
fn refuse_delivery(delivery: &Delivery) -> Error {
    match delivery {
        Delivery::Live => Error::StoreNotStarted,
        _ => Error::NotSupported {
            operation: "this delivery",
        },
    }
}

/// [`Error::SequenceNotCommitted`] when the read's target is above the
/// highest sequence assigned. Go: `refuseUncommitted`.
fn refuse_uncommitted(state: &State, options: &QueryOptions) -> Result<(), Error> {
    match options.at_least_target() {
        Some(wanted) if state.highest < Some(wanted) => Err(Error::SequenceNotCommitted {
            wanted,
            highest: state.highest,
        }),
        _ => Ok(()),
    }
}

/// The events selected, in sequence order. Go: the loop of `QueryEvents`
/// and its `LatestN` cut.
fn select<'a>(
    state: &'a State,
    filters: &[Filter],
    options: &QueryOptions,
    now: OffsetDateTime,
) -> Result<Vec<&'a Event>, Error> {
    let in_range = state
        .events
        .iter()
        .filter(|event| within(event, options.to_seq, now));
    let selected: Vec<&Event> = match &options.start {
        Start::Beginning => in_range
            .filter(|event| matches_filters(&event.metadata, filters))
            .collect(),
        Start::AfterSeq(after) => in_range
            .filter(|event| {
                event.metadata.seq > *after && matches_filters(&event.metadata, filters)
            })
            .collect(),
        Start::Time(from) => in_range
            .filter(|event| {
                event.metadata.created >= *from && matches_filters(&event.metadata, filters)
            })
            .collect(),
        Start::LatestN(latest) => {
            let matching: Vec<&Event> = in_range
                .filter(|event| matches_filters(&event.metadata, filters))
                .collect();
            let keep = usize::try_from(latest.get()).unwrap_or(usize::MAX);
            let skip = matching.len().saturating_sub(keep);
            matching.into_iter().skip(skip).collect()
        }
        Start::LatestOfSchemaType(schema_type) => {
            let boundaries =
                LatestSchemaBoundaries::resolve(state, filters, schema_type, options.to_seq, now);
            in_range.filter(|event| boundaries.selects(event)).collect()
        }
        _ => {
            return Err(Error::NotSupported {
                operation: "this start",
            });
        }
    };
    Ok(selected)
}

/// Whether `event` is visible at `now` and not above `to_seq`. Go:
/// `eventMatchesRange` with only `ToSequence` set.
pub(crate) fn within(event: &Event, to_seq: Option<Seq>, now: OffsetDateTime) -> bool {
    !expired(event, now) && to_seq.is_none_or(|to_seq| event.metadata.seq <= to_seq)
}

/// Whether `event`'s expiry is not after `now`: an expired event is not
/// returned by any read.
fn expired(event: &Event, now: OffsetDateTime) -> bool {
    event
        .metadata
        .erasure
        .as_ref()
        .and_then(|erasure| erasure.expires_at)
        .is_some_and(|expires_at| expires_at <= now)
}
