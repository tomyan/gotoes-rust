//! Where a live stream starts and the window of its `LatestN` query
//! (`gotoes::QueryStart`, founder decisions 77 and 90). Go keeps the start
//! to itself (`startLive`) and has no window.

use std::sync::Arc;

use gotoes::{Clock, Seq, Start, StartWindow};

use super::{LiveStream, Resolution, until_closed};
use crate::{ConnectionSource, Error};

/// Where a stream started: the sequence it starts after, and the window
/// of a `LatestN` query.
type Started = (Option<Seq>, Option<StartWindow>);

impl<S: ConnectionSource, C: Clock> LiveStream<S, C> {
    /// The start and the window of a `LatestN` stream: `Now` and `AfterSeq`
    /// at once, any other start resolved first, once the reader is ready.
    pub(crate) async fn start(&mut self) -> Result<Started, Error> {
        if let Some(ended) = self.ended() {
            return Err(ended);
        }
        if let Some(started) = self.started() {
            return Ok(started);
        }
        let after = self.resolve().await?;
        Ok((after, self.window()))
    }

    /// Where the stream started, once that is known: `Now` and `AfterSeq`
    /// at once, any other start once it is resolved. Kept when the stream
    /// ends at its limit.
    pub(crate) fn started(&self) -> Option<Started> {
        let after = match self.table.selection().start {
            Start::Now => self.bound,
            Start::AfterSeq(seq) => Some(seq),
            _ => match self.start {
                Resolution::After(start) => start,
                Resolution::Pending => return None,
            },
        };
        Some((after, self.window()))
    }

    /// The window of a `LatestN` stream whose start is resolved.
    fn window(&self) -> Option<StartWindow> {
        self.table.started().and_then(|(_, window)| window)
    }

    /// Resolves the stream's start once the reader is ready, if it has not
    /// been, and returns it. Go: the start of `next`, up to `startLive`.
    pub(super) async fn resolve(&mut self) -> Result<Option<Seq>, Error> {
        if let Resolution::After(start) = self.start {
            return Ok(start);
        }
        let shared = Arc::clone(&self.shared);
        until_closed(&mut self.closed, async {
            shared.await_ready().await;
            Ok(())
        })
        .await?;
        if let Some(ended) = self.ended() {
            return Err(ended);
        }
        until_closed(&mut self.closed, self.table.start_live(self.bound)).await?;
        let start = self.table.position();
        self.start = Resolution::After(start);
        Ok(start)
    }
}
