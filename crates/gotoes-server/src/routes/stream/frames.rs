//! The body of a stream response (`PROTOCOL.md` section 7): the start
//! frame, then a frame for each item of the store's stream and a heartbeat
//! each time the interval passes, until the store's stream ends or errs,
//! `to_sequence` is reached, or the connection has been open for its
//! maximum duration.
//!
//! Go's stores do not end a live stream at `ToSequence`: they leave out
//! the events above it and wait. So the stream also ends, with
//! `gotoes.stream_end`, once it has sent the event at `to_sequence`, or
//! when it starts at or after it (`TIDY.md`, "2026-12-05, slice B3",
//! item 9).

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::Bytes;
use futures_core::Stream;
use gotoes::{Event, Seq, StoreError, StreamEvent};
use gotoes_protocol::{ErrorBody, ErrorKind};
use http::request::Parts;
use tokio::time::{Instant, Interval, MissedTickBehavior, Sleep};

use super::super::error_body::{Request, may_issue, sequence_too_large, store_error_body};
use super::{LONGEST_WAIT, after};
use crate::frame::{STREAM_END_FRAME, error_frame, start_frame};
use crate::one_line::one_line;
use crate::routes::Observer;
use crate::write_timeout::take_timed_out;
use crate::{
    CloseReason, HEARTBEAT_FRAME, NonZeroDuration, Observation, ObservationKind, event_frame,
};

/// The frames of one connection.
pub(super) struct Frames<St> {
    /// The start frame, until it is sent.
    start: Option<Bytes>,
    events: Pin<Box<St>>,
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
    /// The frames of a stream that starts after `start` (`None`: before
    /// the first event) and ends at `to_seq`, reading `events`, with a
    /// heartbeat each `timing.heartbeat` from now, until
    /// `timing.closes_at`. A heartbeat missed while the body was not read
    /// is sent once, and the next ones keep their times, as Go's
    /// `time.Ticker` drops missed ticks. The observer, if any, is told the
    /// connection opened.
    pub(super) fn new(
        start: Option<Seq>,
        to_seq: Option<Seq>,
        events: St,
        timing: &Timing,
        observing: Option<Observing>,
    ) -> Self {
        let interval = timing.heartbeat.get().min(LONGEST_WAIT);
        let mut heartbeat = tokio::time::interval_at(after(interval), interval);
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
        if let Some(observing) = &observing {
            observing.observe(ObservationKind::ConnectionOpened, None, None);
        }
        Self {
            start: Some(start_frame(start)),
            events: Box::pin(events),
            heartbeat,
            closes_at: timing.closes_at,
            closing: Box::pin(tokio::time::sleep_until(timing.closes_at)),
            to_seq,
            reached: reaches(start, to_seq),
            ended: false,
            observing,
        }
    }

    /// Tells the observer, once, that the connection closed for `reason`.
    fn close(&mut self, reason: CloseReason) {
        self.ended = true;
        if let Some(observing) = self.observing.take() {
            observing.observe(ObservationKind::ConnectionClosed, None, Some(reason));
        }
    }

    /// Hands `frame` to the HTTP server, telling the observer it was sent
    /// when it is an event (`Some(seq)`) or a heartbeat (`kind`).
    fn hand(
        &mut self,
        frame: Bytes,
        sent: Option<(ObservationKind, Option<Seq>)>,
    ) -> Poll<Option<Result<Bytes, Infallible>>> {
        if let (Some(observing), Some((kind, seq))) = (&self.observing, sent) {
            observing.observe(kind, seq, None);
        }
        Poll::Ready(Some(Ok(frame)))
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
    type Item = Result<Bytes, Infallible>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        // `Frames` is `Unpin` whatever `St` is: the store's stream and the
        // deadline are boxed.
        let this = Pin::into_inner(self);
        if this.ended {
            return Poll::Ready(None);
        }
        if let Some(start) = this.start.take() {
            return this.hand(start, None);
        }
        if Instant::now() >= this.closes_at || this.closing.as_mut().poll(context).is_ready() {
            this.close(CloseReason::MaxDuration);
            return Poll::Ready(None);
        }
        if this.reached {
            this.close(CloseReason::StreamEnded);
            return this.hand(Bytes::from_static(STREAM_END_FRAME), None);
        }
        if let Poll::Ready(item) = this.events.as_mut().poll_next(context) {
            return this.frame_for(item);
        }
        if this.heartbeat.poll_tick(context).is_ready() {
            let sent = Some((ObservationKind::HeartbeatSent, None));
            return this.hand(Bytes::from_static(HEARTBEAT_FRAME), sent);
        }
        Poll::Pending
    }
}

impl<St> Frames<St> {
    /// Hands over the frame for one item of the store's stream. Every
    /// frame but an event frame is the last, and closes the connection for
    /// its reason; an event at `to_seq` is the last event.
    fn frame_for<E: StoreError>(
        &mut self,
        item: Option<Result<StreamEvent, E>>,
    ) -> Poll<Option<Result<Bytes, Infallible>>> {
        match frame_for(item) {
            Ok((frame, seq)) => {
                self.reached = reaches(Some(seq), self.to_seq);
                self.hand(frame, Some((ObservationKind::EventSent, Some(seq))))
            }
            Err((last, reason)) => {
                self.close(reason);
                self.hand(last, None)
            }
        }
    }
}

/// Whether a stream at `seq` has reached `to_seq`.
fn reaches(seq: Option<Seq>, to_seq: Option<Seq>) -> bool {
    matches!((seq, to_seq), (Some(seq), Some(to_seq)) if seq >= to_seq)
}

/// The event frame and the sequence of an event; or, as `Err`, the last
/// frame and why the connection closes: an event that cannot be written
/// (Go's marshal error), an error of the read, or the end of the store's
/// stream.
fn frame_for<E: StoreError>(
    item: Option<Result<StreamEvent, E>>,
) -> Result<(Bytes, Seq), (Bytes, CloseReason)> {
    match item {
        Some(Ok(StreamEvent { event, .. })) => match written(&event) {
            Ok(frame) => Ok((frame, event.metadata.seq)),
            Err(body) => Err((error_frame(&body), CloseReason::MarshalError)),
        },
        Some(Err(error)) => Err((
            error_frame(&store_error_body(&error, Request::Single)),
            CloseReason::StreamError,
        )),
        None => Err((
            Bytes::from_static(STREAM_END_FRAME),
            CloseReason::StreamEnded,
        )),
    }
}

/// The event frame of `event`, whose data is its event object (section
/// 8) on one line; or the `internal` body sent in its place when the event
/// cannot be written in a frame.
fn written(event: &Event) -> Result<Bytes, ErrorBody> {
    let seq = event.metadata.seq;
    if !may_issue(seq) {
        return Err(sequence_too_large(seq));
    }
    let schema_type = &event.metadata.schema_type;
    if schema_type.contains(['\n', '\r']) {
        return Err(ErrorBody::new(
            ErrorKind::Internal,
            format!("the schema type of the event with sequence {seq} holds a line break"),
        ));
    }
    let data = serde_json::to_vec(event).map_err(|error| {
        ErrorBody::new(
            ErrorKind::Internal,
            format!("the event with sequence {seq} could not be written: {error}"),
        )
    })?;
    Ok(event_frame(seq, schema_type, &one_line(data)))
}
