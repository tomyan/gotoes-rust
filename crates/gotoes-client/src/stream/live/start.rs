//! Where a live stream starts (`gotoes::QueryStart`, founder decision 77):
//! the start frame's `id`, which is empty for a stream that does not start
//! at a sequence (founder decision 78), and the window its `data:` line
//! carries for a `latest_n` query (`MAPPING.md`, slice Q2).

use std::ops::ControlFlow;

use gotoes::{Seq, StartWindow};
use serde_json::value::RawValue;
use time::OffsetDateTime;

use super::{Live, Reader, Step};
use crate::Error;
use crate::reconnect_waits::FIRST_WAIT;
use crate::stream::Started;
use crate::stream::fields::{field, object};
use crate::stream::window::{read_from_time, read_window};

/// What the first start frame's data gives: its window and its
/// `from_time`.
type Read = (Option<StartWindow>, Option<OffsetDateTime>);

/// The first start frame a live stream received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FirstStart {
    /// None yet.
    Unread,
    /// Its `id`, `None` when empty, the window it carried, and its
    /// `from_time`.
    Read(Option<i64>, Option<StartWindow>, Option<OffsetDateTime>),
}

impl Live {
    /// The reader of the opened stream, and where it starts.
    pub(super) fn opened(self) -> (Reader, Result<Started, Error>) {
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
    fn start(&self) -> Result<Started, Error> {
        match (self.start, &self.pending) {
            (FirstStart::Read(id, window, time), _) => Ok(Started {
                after: id.and_then(|id| Seq::try_from(id).ok()),
                window,
                time,
                at_sequence: id.is_some(),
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
    /// is read as [`Self::start_data`] reads it. The first start frame's
    /// window and `from_time` are recorded for the requests sent after.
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
        let (window, time) = match self.start_data(data) {
            Ok(read) => read,
            Err(problem) => {
                return ControlFlow::Break(Some(Err(self.malformed(problem, data.unwrap_or("")))));
            }
        };
        self.started = true;
        // Here the last id is unset, or is `id`: an empty id leaves it unset.
        self.last_id = id;
        if self.start == FirstStart::Unread {
            self.start = FirstStart::Read(id, window, time);
            if let Ok(started) = self.start() {
                self.resend.set_started(&started);
            }
        }
        self.delay = FIRST_WAIT;
        ControlFlow::Continue(())
    }

    /// The window and the `from_time` a start frame whose data is `data`
    /// carries, or what is wrong with its data. The data, when there is
    /// any, must be a JSON object. The window is read only from the first
    /// start frame of a stream whose request has `latest_n`, and
    /// `from_time` only from the first start frame of a stream whose
    /// request starts at a time; each must then be present. Any other
    /// start frame's (a reconnect's) are not read or checked.
    fn start_data(&self, data: Option<&str>) -> Result<Read, String> {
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
        if self.start != FirstStart::Unread {
            return Ok((None, None));
        }
        let asked = self.resend.asked();
        let time = read_from_time(fields.as_ref(), asked)?;
        let Some(latest_n) = asked.latest_n else {
            return Ok((None, time));
        };
        let window = fields
            .as_ref()
            .and_then(|fields| field(fields, "window"))
            .ok_or("the first start frame of a latest_n stream without a window")?;
        Ok((Some(read_window(window, latest_n, asked.limit)?), time))
    }

    /// An event frame read before the connection's start frame: a
    /// malformed response, after which the client does not reconnect
    /// (founder decision 83; `PROTOCOL.md` section 7).
    pub(super) fn event_before_start(&self, data: &str) -> Step {
        let problem = "an event frame before the connection's start frame";
        ControlFlow::Break(Some(Err(self.malformed(problem, data))))
    }
}
