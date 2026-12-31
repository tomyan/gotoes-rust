//! What a stream reports of where it started: [`QueryStart`] on
//! [`QueryStream`], answered from the start fixed when the query was made.

use gotoes::{QueryStart, Seq, StartWindow};
use time::OffsetDateTime;

use crate::{Error, LiveSource, QueryStream};

impl<R, E> QueryStart for QueryStream<R, E>
where
    R: LiveSource<Error = E> + Send,
    E: Clone + Send,
{
    type Error = Error<E>;

    /// The sequence the stream starts after, fixed when the query was made.
    /// The future completes when first polled.
    ///
    /// # Errors
    ///
    /// The refusal of a refused query; [`Error::StreamClosed`] once the
    /// store has closed a live stream; [`Error::NotSupported`] for a
    /// snapshot's stream.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error<E>> {
        self.started().map(|started| started.after)
    }

    /// The window of a `LatestN` read, fixed when the query was made;
    /// `None` for any other start. The future completes when first polled.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn window(&mut self) -> Result<Option<StartWindow>, Error<E>> {
        self.started().map(|started| started.window)
    }

    /// The time a `Time` or `Interval` read starts from, fixed when the
    /// query was made; `None` for any other start. The future completes
    /// when first polled.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn start_time(&mut self) -> Result<Option<OffsetDateTime>, Error<E>> {
        self.started().map(|started| started.time)
    }
}
