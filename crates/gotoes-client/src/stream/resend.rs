//! What a query sends again after an interruption (founder decision 87):
//! a historical query resumed after the last event it yielded, with what
//! its `latest_n` or `limit` leaves, and a live stream's reconnect with
//! what its `limit` leaves.

use std::num::NonZeroU32;

use bytes::Bytes;
use gotoes::{Filter, QueryOptions, Seq, Start};

use crate::query::{Route, route};
use crate::{Error, UnsupportedQuery, UnsupportedReason};

/// A query's filters and options, and the events its stream has yielded,
/// from which the request sent again is made.
#[derive(Debug)]
pub(super) struct Resend {
    filters: Vec<Filter>,
    options: QueryOptions,
    /// How many events the stream has yielded.
    received: u32,
    /// The sequence of the last event the stream yielded.
    last: Option<Seq>,
}

impl Resend {
    /// The query of `filters` with `options`, before any event.
    pub(super) fn new(filters: &[Filter], options: &QueryOptions) -> Self {
        Self {
            filters: filters.to_vec(),
            options: options.clone(),
            received: 0,
            last: None,
        }
    }

    /// Records that the stream yielded the event at `seq`.
    pub(super) fn yielded(&mut self, seq: Seq) {
        self.received = self.received.saturating_add(1);
        self.last = Some(seq);
    }

    /// The sequence of the last event the stream yielded.
    pub(super) const fn last(&self) -> Option<Seq> {
        self.last
    }

    /// How many more events a historical query yields: the smaller of its
    /// `latest_n` and its `limit`, less the events yielded; `None` for a
    /// query with neither.
    pub(super) fn historical_remaining(&self) -> Option<u32> {
        let latest = match self.options.start {
            Start::LatestN(latest) => Some(latest.get()),
            _ => None,
        };
        let limit = self.options.limit.map(NonZeroU32::get);
        let most = match (latest, limit) {
            (Some(latest), Some(limit)) => Some(latest.min(limit)),
            (latest, limit) => latest.or(limit),
        };
        most.map(|most| most.saturating_sub(self.received))
    }

    /// How many more events a live stream yields: its `limit` less the
    /// events yielded; `None` for a stream with no limit.
    pub(super) fn live_remaining(&self) -> Option<u32> {
        self.options
            .limit
            .map(|limit| limit.get().saturating_sub(self.received))
    }

    /// The body of the request that resumes a historical query: the
    /// request as it was before any event was yielded; after one, the same
    /// filters, `to_seq` and historical read, starting after the last event
    /// yielded, with `limit` set to what remains. `None` when nothing
    /// remains.
    pub(super) fn historical(&self) -> Result<Option<Bytes>, Error> {
        let Some(last) = self.last else {
            return historical_body(&self.filters, &self.options).map(Some);
        };
        let mut options = self.options.clone().with_start(Start::AfterSeq(last));
        options.limit = None;
        if let Some(remaining) = self.historical_remaining() {
            let Some(remaining) = NonZeroU32::new(remaining) else {
                return Ok(None);
            };
            options = options.with_limit(remaining);
        }
        historical_body(&self.filters, &options).map(Some)
    }

    /// The path of a live stream's reconnect: the request as it was, with
    /// `limit` set to what remains when it has one (the server replaces
    /// its start with `Last-Event-ID`). `None` when nothing remains.
    pub(super) fn live(&self) -> Result<Option<String>, Error> {
        let mut options = self.options.clone();
        if let Some(remaining) = self.live_remaining() {
            let Some(remaining) = NonZeroU32::new(remaining) else {
                return Ok(None);
            };
            options = options.with_limit(remaining);
        }
        match route(&self.filters, &options)? {
            Route::Live(path) => Ok(Some(path)),
            Route::Historical(_) => Err(unknown_delivery()),
        }
    }
}

/// The body of the historical query of `filters` with `options`.
fn historical_body(filters: &[Filter], options: &QueryOptions) -> Result<Bytes, Error> {
    match route(filters, options)? {
        Route::Historical(body) => Ok(body),
        Route::Live(_) => Err(unknown_delivery()),
    }
}

/// The refusal of a request whose delivery has changed, which a resend
/// does not do: the options' delivery is kept.
fn unknown_delivery() -> Error {
    UnsupportedQuery::new(UnsupportedReason::UnknownDelivery).into()
}
