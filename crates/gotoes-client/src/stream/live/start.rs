//! Where a live stream starts, as it stood when it opened
//! (`gotoes::LiveStart`, founder decision 77): the start frame's `id`.

use gotoes::Seq;

use super::{Live, Reader, Start};

impl Live {
    /// The reader of the opened stream, and where it starts.
    pub(super) fn opened(self) -> (Reader, Start) {
        let start = self.start();
        (Reader::Live(Box::new(self)), start)
    }

    /// Where the stream starts, as it stood when it opened: the start
    /// frame's `id` (`None` for 0); or, when the first frame was not a
    /// start frame, the error read in its place, or a malformed response.
    fn start(&self) -> Start {
        match (self.start, &self.pending) {
            (Some(id), _) => Ok(Seq::try_from(id).ok()),
            (None, Some(Err(error))) => Err(error.clone()),
            (None, _) => {
                Err(self.malformed("a live stream whose first frame is not a start frame", ""))
            }
        }
    }
}
