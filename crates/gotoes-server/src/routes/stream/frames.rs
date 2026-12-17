//! The body of a stream response (`PROTOCOL.md` section 7): the start
//! frame once the store's stream has reported where it starts, then a
//! frame for each item of the store's stream, and a heartbeat each time
//! the interval passes, before the start frame too, until the start cannot
//! be reported, the store's stream ends or errs, `to_sequence` is reached,
//! the server's shutdown ends it (the body then fails),
//! or the connection has been open for its maximum duration.
//!
//! Go's stores do not end a live stream at `ToSequence`: they leave out
//! the events above it and wait. So the stream also ends, with
//! `gotoes.stream_end`, once it has sent the event at `to_sequence`, or
//! when it starts at or after it (`TIDY.md`, "2026-12-05, slice B3",
//! item 9).

mod event;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::Bytes;
use futures_core::Stream;
use gotoes::{Seq, StoreError, StreamEvent};
use gotoes_protocol::ErrorBody;
use http::request::Parts;
use tokio::time::{Instant, Interval, MissedTickBehavior, Sleep};

use event::frame_for;

use crate::frame::{STREAM_END_FRAME, StartFrame, error_frame};
use crate::longest_wait::{LONGEST_WAIT, after};
use crate::routes::Observer;
use crate::shutdown::{EndedByShutdown, ShutdownSignal};
use crate::write_timeout::take_timed_out;
use crate::{CloseReason, HEARTBEAT_FRAME, NonZeroDuration, Observation, ObservationKind};

/// Where a stream starts, and its events; or the error body sent in place
/// of the start frame.
pub(super) type Opening<St> =
    Pin<Box<dyn Future<Output = Result<(StartFrame, St), ErrorBody>> + Send>>;

/// What the frames read: the opening, until it has reported the start,
/// then the store's stream.
enum Source<St> {
    Opening(Opening<St>),
    Reading(Pin<Box<St>>),
}

/// The frames of one connection.
pub(super) struct Frames<St> {
    source: Source<St>,
    heartbeat: Interval,
    /// When the connection has been open for its maximum duration: the
    /// instant, read on each poll, and a timer that wakes an idle body
    /// then. The instant is needed as well because a store's stream that
    /// is always ready keeps the body from yielding, and a timer is only
    /// fired when its task yields.
    closes_at: Instant,
    closing: Pin<Box<Sleep>>,
    /// The query's `to_sequence`.
    to_seq: Option<Seq>,
    /// Whether the stream has reached `to_seq`, so that its next frame is
    /// `gotoes.stream_end`.
    reached: bool,
    ended: bool,
    /// The observer of the connection, until it is told the connection
    /// closed.
    observing: Option<Observing>,
    /// Completes when the server's shutdown ends the stream.
    shutdown: ShutdownSignal,
}

/// The connection's limits, as the stream settings give them.
pub(super) struct Timing {
    pub(super) heartbeat: NonZeroDuration,
    /// When the connection has been open for its maximum duration.
    pub(super) closes_at: Instant,
}

/// An observer, with the head of the request it is told about.
pub(super) struct Observing {
    pub(super) observer: Arc<Observer>,
    pub(super) head: Parts,
}

impl Observing {
    fn observe(
        &self,
        kind: ObservationKind,
        sequence: Option<Seq>,
        close_reason: Option<CloseReason>,
    ) {
        (self.observer)(
            &self.head,
            Observation {
                kind,
                sequence,
                close_reason,
            },
        );
    }
}

impl<St> Frames<St> {
    /// The frames of a stream that ends at `to_seq`, reading the stream
    /// `opening` gives once it has reported where it starts, with a
    /// heartbeat each `timing.heartbeat` from now, until
    /// `timing.closes_at`. A heartbeat missed while the body was not read
    /// is sent once, and the next ones keep their times, as Go's
    /// `time.Ticker` drops missed ticks. The observer, if any, is told the
    /// connection opened. Once `shutdown` completes, the frames end with
    /// [`EndedByShutdown`].
    pub(super) fn new(
        opening: Opening<St>,
        to_seq: Option<Seq>,
        timing: &Timing,
        observing: Option<Observing>,
        shutdown: ShutdownSignal,
    ) -> Self {
        let interval = timing.heartbeat.get().min(LONGEST_WAIT);
        let mut heartbeat = tokio::time::interval_at(after(interval), interval);
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
        if let Some(observing) = &observing {
            observing.observe(ObservationKind::ConnectionOpened, None, None);
        }
        Self {
            source: Source::Opening(opening),
            heartbeat,
            closes_at: timing.closes_at,
            closing: Box::pin(tokio::time::sleep_until(timing.closes_at)),
            to_seq,
            reached: false,
            ended: false,
            observing,
            shutdown,
        }
    }

    /// Tells the observer, once, that the connection closed for `reason`.
    fn close(&mut self, reason: CloseReason) {
        self.ended = true;
        if let Some(observing) = self.observing.take() {
            observing.observe(ObservationKind::ConnectionClosed, None, Some(reason));
        }
    }

    /// Tells the observer that a frame of `kind` (an event, at `seq`, or
    /// a heartbeat) was handed to the HTTP server.
    fn sent(&self, kind: ObservationKind, seq: Option<Seq>) {
        if let Some(observing) = &self.observing {
            observing.observe(kind, seq, None);
        }
    }
}

/// A response dropped before its end: closed by the maximum duration when
/// it has passed; by the write timeout when `WriteTimeoutIo` ended the
/// connection in this task; otherwise by the client.
impl<St> Drop for Frames<St> {
    fn drop(&mut self) {
        // The record is taken whatever the reason, so that none is left.
        let timed_out = take_timed_out();
        if self.observing.is_none() {
            return;
        }
        let reason = if Instant::now() >= self.closes_at {
            CloseReason::MaxDuration
        } else if timed_out {
            CloseReason::WriteTimeout
        } else {
            CloseReason::RequestCancelled
        };
        self.close(reason);
    }
}

impl<St> Unpin for Frames<St> {}

impl<St, E> Stream for Frames<St>
where
    St: Stream<Item = Result<StreamEvent, E>>,
    E: StoreError,
{
    type Item = Result<Bytes, EndedByShutdown>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        // `Frames` is `Unpin` whatever `St` is: the opening, the store's
        // stream and the deadline are boxed.
        let this = Pin::into_inner(self);
        if this.ended {
            return Poll::Ready(None);
        }
        // The body fails, so that `hyper` closes the connection with no
        // final frame whatever its keep-alive (`TIDY.md` "2026-12-14, slice
        // H4" item 3).
        if this.shutdown.as_mut().poll(context).is_ready() {
            this.close(CloseReason::RequestCancelled);
            return Poll::Ready(Some(Err(EndedByShutdown)));
        }
        if Instant::now() >= this.closes_at || this.closing.as_mut().poll(context).is_ready() {
            this.close(CloseReason::MaxDuration);
            return Poll::Ready(None);
        }
        let polled = match &mut this.source {
            Source::Opening(opening) => match opening.as_mut().poll(context) {
                Poll::Ready(opened) => return this.started(opened),
                Poll::Pending => Poll::Pending,
            },
            Source::Reading(_) if this.reached => {
                this.close(CloseReason::StreamEnded);
                return Poll::Ready(Some(Ok(Bytes::from_static(STREAM_END_FRAME))));
            }
            Source::Reading(events) => events.as_mut().poll_next(context),
        };
        if let Poll::Ready(item) = polled {
            return this.frame_for(item);
        }
        if this.heartbeat.poll_tick(context).is_ready() {
            this.sent(ObservationKind::HeartbeatSent, None);
            return Poll::Ready(Some(Ok(Bytes::from_static(HEARTBEAT_FRAME))));
        }
        Poll::Pending
    }
}

impl<St> Frames<St> {
    /// Hands over the start frame of a stream that has reported where it
    /// starts, and reads its events from then on; or the error frame in its
    /// place, which closes the connection, as Go's handler closes one whose
    /// stream's first `Next` fails.
    fn started(
        &mut self,
        opened: Result<(StartFrame, St), ErrorBody>,
    ) -> Poll<Option<Result<Bytes, EndedByShutdown>>> {
        match opened {
            Ok((start, events)) => {
                self.source = Source::Reading(Box::pin(events));
                self.reached = reaches(start.after(), self.to_seq);
                Poll::Ready(Some(Ok(start.frame())))
            }
            Err(body) => {
                self.close(CloseReason::StreamError);
                Poll::Ready(Some(Ok(error_frame(&body))))
            }
        }
    }

    /// Hands over the frame for one item of the store's stream. Every
    /// frame but an event frame is the last, and closes the connection for
    /// its reason; an event at `to_seq` is the last event.
    fn frame_for<E: StoreError>(
        &mut self,
        item: Option<Result<StreamEvent, E>>,
    ) -> Poll<Option<Result<Bytes, EndedByShutdown>>> {
        match frame_for(item) {
            Ok((frame, seq)) => {
                self.reached = reaches(Some(seq), self.to_seq);
                self.sent(ObservationKind::EventSent, Some(seq));
                Poll::Ready(Some(Ok(frame)))
            }
            Err((last, reason)) => {
                self.close(reason);
                Poll::Ready(Some(Ok(last)))
            }
        }
    }
}

/// Whether a stream at `seq` has reached `to_seq`.
fn reaches(seq: Option<Seq>, to_seq: Option<Seq>) -> bool {
    matches!((seq, to_seq), (Some(seq), Some(to_seq)) if seq >= to_seq)
}
