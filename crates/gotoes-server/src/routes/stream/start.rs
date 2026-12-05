//! The sequence a live stream starts after, which the start frame holds
//! (`PROTOCOL.md` section 7), found before the live query is made.
//!
//! Slice A8's `EventStore` does not report where a live stream starts, so
//! the route reads it from the store with historical queries
//! (`TIDY.md`, "2026-12-05, slice B3", item 1). They are made before the
//! live query, so the start found is never after the store's.

use std::future::poll_fn;
use std::num::NonZeroU32;
use std::pin::pin;

use futures_core::Stream;
use gotoes::{Delivery, EventStore, Filter, HistoricalRead, QueryOptions, Seq, Start};

/// The sequence the stream of `filters` and `options` starts after, or
/// `None` for a stream from the first event (the start frame's `id: 0`).
///
/// A start from the first event, or after a sequence, is that start. For
/// a start from now, it is the newest event `filters` match. For the other
/// starts, it is one below the first event a historical query of
/// `filters` and `options` selects, or that newest event when the query
/// selects none.
///
/// # Errors
///
/// The error of either historical query.
pub(super) async fn start_after<S: EventStore>(
    store: &S,
    filters: &[Filter],
    options: &QueryOptions,
) -> Result<Option<Seq>, S::Error> {
    match &options.start {
        Start::Beginning => Ok(None),
        Start::AfterSeq(seq) => Ok(Some(*seq)),
        Start::Now => newest(store, filters).await,
        _ => {
            let newest = newest(store, filters).await?;
            let historical = options
                .clone()
                .with_delivery(Delivery::Historical(HistoricalRead::default()));
            let first = first_seq(store, filters, historical).await?;
            Ok(first.map_or(newest, |first| Seq::try_from(first.get() - 1).ok()))
        }
    }
}

/// The sequence of the newest event `filters` match, or `None` when none
/// does.
async fn newest<S: EventStore>(store: &S, filters: &[Filter]) -> Result<Option<Seq>, S::Error> {
    let options = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::MIN));
    first_seq(store, filters, options).await
}

/// The sequence of the first event of a historical query, or `None` when
/// it yields none.
async fn first_seq<S: EventStore>(
    store: &S,
    filters: &[Filter],
    options: QueryOptions,
) -> Result<Option<Seq>, S::Error> {
    let mut events = pin!(store.query_events(filters.to_vec(), options).await);
    match poll_fn(|context| events.as_mut().poll_next(context)).await {
        Some(Ok(item)) => Ok(Some(item.event.metadata.seq)),
        Some(Err(error)) => Err(error),
        None => Ok(None),
    }
}
