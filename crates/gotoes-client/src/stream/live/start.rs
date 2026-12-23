//! Where a live stream starts (`gotoes::QueryStart`, founder decision 77):
//! the start frame's `id`, which is empty for a stream that does not start
//! at a sequence (founder decision 78), and the window its `data:` line
//! carries for a `latest_n` query (`MAPPING.md`, slice Q2).

use std::ops::ControlFlow;

use gotoes::{Seq, StartWindow};
use serde_json::value::RawValue;

use super::super::Started;
use super::super::window::{field, object, read_window};
use super::{Live, Reader, StartAfter, Step};
use crate::reconnect_waits::FIRST_WAIT;

/// The first start frame a live stream received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FirstStart {
    /// None yet.
    Unread,
    /// Its `id`, `None` when empty, and the window it carried.
    Read(Option<i64>, Option<StartWindow>),
}

impl Live {
    /// The reader of the opened stream, and where it starts.
    pub(super) fn opened(self) -> (Reader, StartAfter) {
        let start = self.start();
        (Reader::Live(Box::new(self)), start)
    }

    /// Where the stream starts, as it stood when it opened: the start
    /// frame's `id` (`None` for 0 or an empty `id`); or, when the first
    /// frame was not a start frame, the error read in its place. Every
    /// item read before a start frame is an error, an event frame among
    /// them (founder decision 83), so the last arm is reached by no
    /// response; it keeps the start an error whenever no start frame was
    /// read.
    fn start(&self) -> StartAfter {
        match (self.start, &self.pending) {
            (FirstStart::Read(id, window), _) => Ok(Started {
                after: id.and_then(|id| Seq::try_from(id).ok()),
                window,
            }),
            (FirstStart::Unread, Some(Err(error))) => Err(error.clone()),
            (FirstStart::Unread, _) => {
                Err(self.malformed("a live stream whose first frame is not a start frame", ""))
            }
        }
    }

    /// What a start frame whose `id` is `id` and whose data is `data`
    /// gives the reader. A connection sends one start frame (section 7),
    /// so a second is a malformed response. Its `id` must be the last `id`
    /// received, which is the `Last-Event-ID` the connection's request
    /// sent, if any (section 7: the resumed stream starts after it). An
    /// empty `id` leaves the last `id` unset, so a reconnect before any
    /// event repeats the request as it was (founder decision 78). Its data
    /// is read as [`Self::window`] reads it.
    pub(super) fn start_frame(&mut self, id: Option<i64>, data: Option<&str>) -> Step {
        if self.started {
            let problem = "a second start frame on one connection";
            return ControlFlow::Break(Some(Err(self.malformed(problem, ""))));
        }
        // The last id is set only when this connection's request sent it
        // as Last-Event-ID: no event frame is read before the start frame.
        if let Some(last) = self.last_id
            && id != Some(last)
        {
            let problem = match id {
                Some(id) => {
                    format!("a start frame whose id {id} is not the Last-Event-ID sent, {last}")
                }
                None => {
                    format!("a start frame with an empty id is not the Last-Event-ID sent, {last}")
                }
            };
            return ControlFlow::Break(Some(Err(self.malformed(problem, ""))));
        }
        let window = match self.window(data) {
            Ok(window) => window,
            Err(problem) => {
                return ControlFlow::Break(Some(Err(self.malformed(problem, data.unwrap_or("")))));
            }
        };
        self.started = true;
        // Here the last id is unset, or is `id`: an empty id leaves it unset.
        self.last_id = id;
        if self.start == FirstStart::Unread {
            self.start = FirstStart::Read(id, window);
        }
        self.delay = FIRST_WAIT;
        ControlFlow::Continue(())
    }

    /// The window a start frame whose data is `data` carries, or what is
    /// wrong with its data. The data, when there is any, must be a JSON
    /// object. The window is read only from the first start frame of a
    /// stream whose request has `latest_n`, which must carry one; any
    /// other start frame's window (a reconnect's, whose request sends
    /// `Last-Event-ID` and so has no `latest_n`) is not read or checked.
    fn window(&self, data: Option<&str>) -> Result<Option<StartWindow>, String> {
        let fields = match data {
            Some(data) => Some(
                serde_json::from_str::<Box<RawValue>>(data)
                    .ok()
                    .as_deref()
                    .and_then(object)
                    .ok_or("a start frame whose data is not a JSON object")?,
            ),
            None => None,
        };
        let asked = self.resend.asked();
        let Some(latest_n) = asked.latest_n.filter(|_| self.start == FirstStart::Unread) else {
            return Ok(None);
        };
        let window = fields
            .as_ref()
            .and_then(|fields| field(fields, "window"))
            .ok_or("the first start frame of a latest_n stream without a window")?;
        read_window(window, latest_n, asked.limit).map(Some)
    }

    /// An event frame read before the connection's start frame: a
    /// malformed response, after which the client does not reconnect
    /// (founder decision 83; `PROTOCOL.md` section 7).
    pub(super) fn event_before_start(&self, data: &str) -> Step {
        let problem = "an event frame before the connection's start frame";
        ControlFlow::Break(Some(Err(self.malformed(problem, data))))
    }
}
