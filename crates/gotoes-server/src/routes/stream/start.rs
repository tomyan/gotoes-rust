//! The sequence a live stream starts after, which the start frame holds
//! (`PROTOCOL.md` section 7), found before the live query is made.
//!
//! Slice A8's `EventStore` does not report where a live stream starts, so
//! the route reads it from the store with historical queries
//! (`TIDY.md`, "2026-12-05, slice B3", item 1). They are made before the
//! live query, so the start found is never after the store's. They run
//! with the read's filters and through its filter/map (`TIDY.md`,
//! "2026-12-07, slice C3", item 5): a start from now is the newest event
//! the caller can read, and another start is one below the first event it
//! can read, a number that may be the sequence of an event it cannot.

use std::future::poll_fn;
use std::num::NonZeroU32;
use std::pin::pin;

use futures_core::Stream;
use gotoes::{Delivery, EventStore, HistoricalRead, QueryOptions, Seq, Start};

use super::super::visible::{Served, Visible};
use crate::authorisation::ReadAccess;

/// The sequence the stream of `access` and `options` starts after, or
/// `None` for a stream from the first event (the start frame's `id: 0`).
///
/// A start from the first event, or after a sequence, is that start. For
/// a start from now, it is the newest event `access` delivers. For the
/// other starts, it is one below the first event a historical query of
/// `access` and `options` delivers, or that newest event when the query
/// delivers none.
///
/// # Errors
///
/// The error of a historical query, or of the filter/map.
pub(super) async fn start_after<S: EventStore>(
    store: &S,
    access: &ReadAccess,
    options: &QueryOptions,
) -> Result<Option<Seq>, Served<S::Error>> {
    match &options.start {
        Start::Beginning => Ok(None),
        Start::AfterSeq(seq) => Ok(Some(*seq)),
        Start::Now => newest(store, access).await,
        _ => {
            let newest = newest(store, access).await?;
            let historical = options
                .clone()
                .with_delivery(Delivery::Historical(HistoricalRead::default()));
            let first = first_seq(store, access, historical).await?;
            Ok(first.map_or(newest, |first| Seq::try_from(first.get() - 1).ok()))
        }
    }
}

/// The sequence of the newest event `access` delivers, or `None` when it
/// delivers none. It reads the newest 1, 2, 4, ... events until the read
/// holds one the filter/map keeps, or holds fewer events than it asked
/// for, so every event of the store has been read; with no filter/map the
/// first read decides.
async fn newest<S: EventStore>(
    store: &S,
    access: &ReadAccess,
) -> Result<Option<Seq>, Served<S::Error>> {
    let twice = NonZeroU32::MIN.saturating_add(1);
    let mut count = NonZeroU32::MIN;
    loop {
        let options = QueryOptions::default().with_start(Start::LatestN(count));
        let (read, kept) = last_kept(store, access, options).await?;
        if kept.is_some() {
            return Ok(kept);
        }
        let all_read = u32::try_from(read).is_ok_and(|read| read < count.get());
        if all_read || access.filter_map.is_none() {
            return Ok(None);
        }
        let Some(doubled) = count.checked_mul(twice) else {
            return Ok(None);
        };
        count = doubled;
    }
}

/// How many events a historical query of `access` and `options` read from
/// the store, and the sequence of the last one the filter/map keeps.
async fn last_kept<S: EventStore>(
    store: &S,
    access: &ReadAccess,
    options: QueryOptions,
) -> Result<(usize, Option<Seq>), Served<S::Error>> {
    let read = std::sync::atomic::AtomicUsize::new(0);
    let events = store.query_events(access.filters.clone(), options).await;
    let counted = Counted {
        events: Box::pin(events),
        read: &read,
    };
    let mut events = pin!(Visible::new(counted, access.filter_map.clone()));
    let mut kept = None;
    while let Some(item) = poll_fn(|context| events.as_mut().poll_next(context)).await {
        kept = Some(item?.event.metadata.seq);
    }
    Ok((read.into_inner(), kept))
}

/// The sequence of the first event a historical query delivers, or `None`
/// when it delivers none.
async fn first_seq<S: EventStore>(
    store: &S,
    access: &ReadAccess,
    options: QueryOptions,
) -> Result<Option<Seq>, Served<S::Error>> {
    let events = store.query_events(access.filters.clone(), options).await;
    let mut events = pin!(Visible::new(events, access.filter_map.clone()));
    match poll_fn(|context| events.as_mut().poll_next(context)).await {
        Some(item) => Ok(Some(item?.event.metadata.seq)),
        None => Ok(None),
    }
}

/// A stream that counts the items read from it.
struct Counted<'a, St> {
    events: std::pin::Pin<Box<St>>,
    read: &'a std::sync::atomic::AtomicUsize,
}

impl<St: Stream> Stream for Counted<'_, St> {
    type Item = St::Item;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<St::Item>> {
        let polled = self.events.as_mut().poll_next(context);
        if let std::task::Poll::Ready(Some(_)) = polled {
            self.read.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        polled
    }
}
