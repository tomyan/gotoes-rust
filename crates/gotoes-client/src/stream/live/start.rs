//! Where a live stream starts (`gotoes::LiveStart`, founder decision 77):
//! the start frame's `id`, which is empty for a stream that does not start
//! at a sequence (founder decision 78).

use std::ops::ControlFlow;

use gotoes::Seq;

use super::{Live, Reader, Start, Step};
use crate::reconnect_waits::FIRST_WAIT;

/// The first start frame a live stream received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FirstStart {
    /// None yet.
    Unread,
    /// Its `id`, `None` when empty.
    Read(Option<i64>),
}

impl Live {
    /// The reader of the opened stream, and where it starts.
    pub(super) fn opened(self) -> (Reader, Start) {
        let start = self.start();
        (Reader::Live(Box::new(self)), start)
    }

    /// Where the stream starts, as it stood when it opened: the start
    /// frame's `id` (`None` for 0 or an empty `id`); or, when the first
    /// frame was not a start frame, the error read in its place, or a
    /// malformed response.
    fn start(&self) -> Start {
        match (self.start, &self.pending) {
            (FirstStart::Read(id), _) => Ok(id.and_then(|id| Seq::try_from(id).ok())),
            (FirstStart::Unread, Some(Err(error))) => Err(error.clone()),
            (FirstStart::Unread, _) => {
                Err(self.malformed("a live stream whose first frame is not a start frame", ""))
            }
        }
    }

    /// What a start frame whose `id` is `id` gives the reader. A
    /// connection sends one start frame (section 7), so a second is a
    /// malformed response. Its `id` must be the last `id` received, which
    /// after a reconnect that sent `Last-Event-ID` is that sequence
    /// (section 7: the resumed stream starts after it). An empty `id`
    /// leaves the last `id` unset, so a reconnect before any event repeats
    /// the request as it was (founder decision 78).
    pub(super) fn start_frame(&mut self, id: Option<i64>) -> Step {
        if self.started {
            let problem = "a second start frame on one connection";
            return ControlFlow::Break(Some(Err(self.malformed(problem, ""))));
        }
        if let Some(last) = self.last_id
            && id != Some(last)
        {
            let expected = if self.sent == Some(last) {
                format!("the Last-Event-ID sent, {last}")
            } else {
                format!("the last id received, {last}")
            };
            let problem = match id {
                Some(id) => format!("a start frame whose id {id} is not {expected}"),
                None => format!("a start frame with an empty id is not {expected}"),
            };
            return ControlFlow::Break(Some(Err(self.malformed(problem, ""))));
        }
        self.started = true;
        // Here the last id is unset, or is `id`: an empty id leaves it unset.
        self.last_id = id;
        if self.start == FirstStart::Unread {
            self.start = FirstStart::Read(id);
        }
        self.delay = FIRST_WAIT;
        ControlFlow::Continue(())
    }
}
