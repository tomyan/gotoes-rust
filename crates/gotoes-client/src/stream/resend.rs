//! What a query sends again after an interruption (founder decisions 87
//! and 90): a historical query resumed after the last event it yielded, to
//! its window's last sequence, or, with `RetryStrategy::top_up_to_n` and
//! for a query without `latest_n`, with what its `latest_n` or `limit`
//! leaves; and a live stream's reconnect with what its `limit` leaves.

use std::num::NonZeroU32;

use bytes::Bytes;
use gotoes::{Filter, QueryOptions, Seq, Start, StartWindow};

use super::Started;
use super::window::smaller_of;
use crate::query::{Route, route};
use crate::{Error, RetryStrategy, UnsupportedQuery, UnsupportedReason};

/// What a request asked for that the response's start line is checked
/// against (`MAPPING.md`, slices Q2 and R1): its `latest_n`, its `limit`,
/// and whether it starts at a time, whose start carries `from_time`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) latest_n: Option<NonZeroU32>,
    pub(super) limit: Option<NonZeroU32>,
    pub(super) at_time: bool,
}

impl Asked {
    /// What a request with `options` asks for.
    fn of(options: &QueryOptions) -> Self {
        Self {
            latest_n: match options.start {
                Start::LatestN(latest) => Some(latest),
                _ => None,
            },
            limit: options.limit,
            at_time: matches!(options.start, Start::Time(_) | Start::Interval(_)),
        }
    }
}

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
    /// How the query is resumed.
    retry: RetryStrategy,
    /// The window of the first response's start line or start frame.
    window: Option<StartWindow>,
}

impl Resend {
    /// The query of `filters` with `options`, resumed as `retry` says,
    /// before any event.
    pub(super) fn new(filters: &[Filter], options: &QueryOptions, retry: RetryStrategy) -> Self {
        Self {
            filters: filters.to_vec(),
            options: options.clone(),
            received: 0,
            last: None,
            retry,
            window: None,
        }
    }

    /// What the query's first request asks for.
    pub(super) fn asked(&self) -> Asked {
        Asked::of(&self.options)
    }

    /// Records where the first response started: its window, and the
    /// start every request sent after takes (founder decision 92): for a
    /// query from a time or an interval, its `from_time`; for a query from
    /// the latest event of a schema type that the server started at a
    /// sequence, after that sequence (from the first event for 0).
    pub(super) fn set_started(&mut self, started: &Started) {
        self.window = started.window;
        match (&self.options.start, started.time) {
            (Start::Time(_) | Start::Interval(_), Some(time)) => {
                self.options.start = Start::Time(time);
            }
            (Start::LatestOfSchemaType(_), _) if started.at_sequence => {
                self.options.start = start_after(started.after);
            }
            _ => {}
        }
    }

    /// The window a cut-off historical query is resumed within: the first
    /// response's, for a `latest_n` query without `top_up_to_n`.
    fn resumed_within(&self) -> Option<StartWindow> {
        self.window.filter(|_| !self.retry.top_up_to_n)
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

    /// How many more events a historical query yields: its window's count
    /// less the events yielded (`resumed_within`); otherwise the smaller of
    /// its `latest_n` and its `limit`, less the events yielded; `None` for
    /// a query with neither.
    pub(super) fn historical_remaining(&self) -> Option<u32> {
        if let Some(window) = self.resumed_within() {
            return Some(window.count().saturating_sub(self.received));
        }
        let latest = match self.options.start {
            Start::LatestN(latest) => Some(latest),
            _ => None,
        };
        let most = latest
            .map(|latest| smaller_of(latest, self.options.limit))
            .or(self.options.limit);
        most.map(|most| most.get().saturating_sub(self.received))
    }

    /// How many more events a live stream yields: its `limit` less the
    /// events yielded; `None` for a stream with no limit.
    pub(super) fn live_remaining(&self) -> Option<u32> {
        self.options
            .limit
            .map(|limit| limit.get().saturating_sub(self.received))
    }

    /// The body of the request that resumes a historical query, and what
    /// it asks for. Within a window (`resumed_within`): the same filters
    /// and historical read, after the last event yielded (before any, one
    /// below the window's first sequence), to the window's last sequence,
    /// with no `limit`. Otherwise: the same filters, `to_seq` and
    /// historical read, starting after the last event yielded (before any,
    /// one below the first response's window's first sequence), with
    /// `limit` set to what remains; with neither an event yielded nor a
    /// window, the request as it was (`PROTOCOL.md` section 6 at
    /// gotoes-meta `2181ce7`). `None` when nothing remains or the window
    /// is empty.
    pub(super) fn historical(&self) -> Result<Option<(Bytes, Asked)>, Error> {
        if self.historical_remaining() == Some(0) {
            return Ok(None);
        }
        if let Some(StartWindow::Events { first, last, .. }) = self.resumed_within() {
            let after = self.last.or_else(|| below(first.seq));
            let mut options = self.options.clone().with_start(start_after(after));
            options.limit = None;
            options.to_seq = Some(last.seq);
            return historical_body(&self.filters, &options).map(Some);
        }
        let start = match (self.last, self.window) {
            (Some(last), _) => Start::AfterSeq(last),
            (None, Some(StartWindow::Events { first, .. })) => start_after(below(first.seq)),
            // An empty window has yielded all its events.
            (None, Some(_)) => return Ok(None),
            (None, None) => return historical_body(&self.filters, &self.options).map(Some),
        };
        let mut options = self.options.clone().with_start(start);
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

/// The body of the historical query of `filters` with `options`, and what
/// it asks for.
fn historical_body(filters: &[Filter], options: &QueryOptions) -> Result<(Bytes, Asked), Error> {
    match route(filters, options)? {
        Route::Historical(body) => Ok((body, Asked::of(options))),
        Route::Live(_) => Err(unknown_delivery()),
    }
}

/// The start of a request resumed after `after`: from the first event when
/// it is `None`.
fn start_after(after: Option<Seq>) -> Start {
    after.map_or(Start::Beginning, Start::AfterSeq)
}

/// The sequence one below `seq`, the start before it; `None` below 1.
fn below(seq: Seq) -> Option<Seq> {
    Seq::try_from(seq.get() - 1).ok()
}

/// The refusal of a request whose delivery has changed, which a resend
/// does not do: the options' delivery is kept.
fn unknown_delivery() -> Error {
    UnsupportedQuery::new(UnsupportedReason::UnknownDelivery).into()
}
