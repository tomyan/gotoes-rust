//! A live fold resumed from the latest rollup. Go: `Loader` and
//! `FastLoad` of `loader.go`.

mod error;
mod latest;

use std::fmt;
use std::future::poll_fn;
use std::pin::Pin;

use futures_core::Stream;
use gotoes::{Delivery, EventStore, QueryOptions, Seq, Start, StreamPosition, StreamState};

use crate::{Fold, FoldError, ProjectionScope, Reducer, RollupState};

pub use error::FastLoadError;
use latest::{Boundary, latest_rollup};

/// A live fold of one projection scope, started from the scope's latest
/// rollup when it has one. Go: `Loader`. Dropping it drops the live
/// stream (Go's `Close`).
pub struct Loader<S: EventStore, R: Reducer> {
    fold: Fold<R>,
    events: Pin<Box<S::EventStream>>,
    boundary: Option<Boundary<R::State>>,
    ended: bool,
}

impl<S: EventStore, R: Reducer> Loader<S, R> {
    /// Reads the scope's latest rollup, the one with the highest
    /// sequence, then opens a live query of the scope after the rollup's
    /// `through_seq`, or from the beginning when the scope has no rollup
    /// or its rollup covers nothing. Snapshot appends take no lock, so an
    /// event of the scope can have a sequence between a rollup's
    /// `through_seq` and the rollup's own; starting after `through_seq`
    /// delivers it. Go: `FastLoad`.
    ///
    /// # Errors
    ///
    /// [`FastLoadError::ReadRollup`] when the read of the latest rollup
    /// fails; [`FastLoadError::DecodeRollup`] when its payload does not
    /// decode as a rollup of `R::State`;
    /// [`FastLoadError::RollupThroughSeq`] when its `through_sequence` is
    /// below 0, or at or above its own event's sequence.
    pub async fn fast_load(
        store: &S,
        reducer: R,
        scope: &ProjectionScope,
    ) -> Result<Self, FastLoadError<S::Error>>
    where
        R::State: RollupState,
    {
        let boundary = latest_rollup::<S, R::State>(store, scope).await?;
        let start = boundary
            .as_ref()
            .and_then(|boundary| boundary.through_seq)
            .map_or(Start::Beginning, Start::AfterSeq);
        let options = QueryOptions::default()
            .with_start(start)
            .with_delivery(Delivery::Live);
        let events = store
            .query_events(vec![scope.filter().clone()], options)
            .await;
        Ok(Self {
            fold: Fold::new(reducer),
            events: Box::pin(events),
            boundary,
            ended: false,
        })
    }

    /// The state after the last step; the reducer's initial state before
    /// the first.
    #[must_use]
    pub const fn state(&self) -> &R::State {
        self.fold.state()
    }

    /// The sequence of the last source event the state covers; `None`
    /// before any.
    #[must_use]
    pub const fn position(&self) -> Option<Seq> {
        self.fold.position()
    }

    /// One step. The first after a rollup was found takes the rollup's
    /// state and its `through_seq` as the position, without calling the
    /// reducer, and returns a state whose position is that sequence. Each
    /// later step reads one item of the live stream and applies its event
    /// as [`Fold::apply`] does, returning the event's state. `None` once
    /// the stream has ended, and on every call after. Go: `Loader.Next`.
    ///
    /// # Errors
    ///
    /// [`FoldError::Stream`] with the stream's error, or
    /// [`FoldError::Reduce`] with the reducer's. Either leaves the state
    /// and position as they were.
    pub async fn next(&mut self) -> Option<Result<StreamState, FoldError<S::Error, R::Error>>> {
        if let Some(boundary) = self.boundary.take() {
            self.fold.resume(boundary.state, boundary.through_seq);
            let position = boundary
                .through_seq
                .map_or_else(StreamPosition::default, |seq| {
                    StreamPosition::default().with_seq(seq)
                });
            return Some(Ok(StreamState::default().with_position(position)));
        }
        if self.ended {
            return None;
        }
        let events = &mut self.events;
        let Some(item) = poll_fn(|context| events.as_mut().poll_next(context)).await else {
            self.ended = true;
            return None;
        };
        Some(match item {
            Ok(streamed) => self
                .fold
                .apply(&streamed.event)
                .map(|()| streamed.state)
                .map_err(FoldError::Reduce),
            Err(error) => Err(FoldError::Stream(error)),
        })
    }
}

impl<S, R> fmt::Debug for Loader<S, R>
where
    S: EventStore,
    R: Reducer + fmt::Debug,
    R::State: fmt::Debug,
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Loader")
            .field("fold", &self.fold)
            .field("boundary", &self.boundary)
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}
