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
use std::task::{Context, Poll};

use bytes::Bytes;
use futures_core::Stream;
use gotoes::{Event, Seq, StoreError, StreamEvent};
use gotoes_protocol::{ErrorBody, ErrorKind};
use tokio::time::{Instant, Interval, MissedTickBehavior, Sleep};

use super::super::error_body::{Request, may_issue, sequence_too_large, store_error_body};
use super::super::one_line::one_line;
use super::{LONGEST_WAIT, after};
use crate::{HEARTBEAT_FRAME, NonZeroDuration, event_frame};

/// The control frame sent when the store's stream ends.
const STREAM_END_FRAME: &[u8] = b"event: gotoes.stream_end\ndata: {}\n\n";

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
}

impl<St> Frames<St> {
    /// The frames of a stream that starts after `start` (`None`: before
    /// the first event) and ends at `to_seq`, reading `events`, with a
    /// heartbeat each `heartbeat` from now, until `closes_at`. A heartbeat
    /// missed while the body was not read is sent once, and the next ones
    /// keep their times, as Go's `time.Ticker` drops missed ticks.
    pub(super) fn new(
        start: Option<Seq>,
        to_seq: Option<Seq>,
        events: St,
        heartbeat: NonZeroDuration,
        closes_at: Instant,
    ) -> Self {
        let interval = heartbeat.get().min(LONGEST_WAIT);
        let mut heartbeat = tokio::time::interval_at(after(interval), interval);
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
        Self {
            start: Some(start_frame(start)),
            events: Box::pin(events),
            heartbeat,
            closes_at,
            closing: Box::pin(tokio::time::sleep_until(closes_at)),
            to_seq,
            reached: reaches(start, to_seq),
            ended: false,
        }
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
            return Poll::Ready(Some(Ok(start)));
        }
        if Instant::now() >= this.closes_at || this.closing.as_mut().poll(context).is_ready() {
            this.ended = true;
            return Poll::Ready(None);
        }
        if this.reached {
            this.ended = true;
            return Poll::Ready(Some(Ok(Bytes::from_static(STREAM_END_FRAME))));
        }
        if let Poll::Ready(item) = this.events.as_mut().poll_next(context) {
            return Poll::Ready(Some(Ok(this.frame_for(item))));
        }
        if this.heartbeat.poll_tick(context).is_ready() {
            return Poll::Ready(Some(Ok(Bytes::from_static(HEARTBEAT_FRAME))));
        }
        Poll::Pending
    }
}

impl<St> Frames<St> {
    /// The frame for one item of the store's stream. Every frame but an
    /// event frame is the last; an event at `to_seq` is the last event.
    fn frame_for<E: StoreError>(&mut self, item: Option<Result<StreamEvent, E>>) -> Bytes {
        match frame_for(item) {
            Ok((frame, seq)) => {
                self.reached = reaches(Some(seq), self.to_seq);
                frame
            }
            Err(last) => {
                self.ended = true;
                last
            }
        }
    }
}

/// Whether a stream at `seq` has reached `to_seq`.
fn reaches(seq: Option<Seq>, to_seq: Option<Seq>) -> bool {
    matches!((seq, to_seq), (Some(seq), Some(to_seq)) if seq >= to_seq)
}

/// `id: N` alone, the sequence the stream starts after; 0 before the
/// first event.
fn start_frame(start: Option<Seq>) -> Bytes {
    let id = start.map_or(0, Seq::get);
    Bytes::from(format!("id: {id}\n\n"))
}

/// The event frame and the sequence of an event; or, as `Err`, the last
/// frame: for an event that cannot be written, an error, or the end of the
/// store's stream.
fn frame_for<E: StoreError>(item: Option<Result<StreamEvent, E>>) -> Result<(Bytes, Seq), Bytes> {
    match item {
        Some(Ok(StreamEvent { event, .. })) => match written(&event) {
            Ok(frame) => Ok((frame, event.metadata.seq)),
            Err(body) => Err(error_frame(&body)),
        },
        Some(Err(error)) => Err(error_frame(&store_error_body(&error, Request::Single))),
        None => Err(Bytes::from_static(STREAM_END_FRAME)),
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

/// `event: gotoes.error` with `body` on one line.
fn error_frame(body: &ErrorBody) -> Bytes {
    let json = serde_json::to_vec(body).unwrap_or_default();
    let mut frame = b"event: gotoes.error\ndata: ".to_vec();
    frame.extend_from_slice(&one_line(json));
    frame.extend_from_slice(b"\n\n");
    Bytes::from(frame)
}
