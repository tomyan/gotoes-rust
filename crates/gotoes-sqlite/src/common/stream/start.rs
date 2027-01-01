//! What a stream reports of where it started: [`QueryStart`] on the shared
//! stream, as the memory store's stream reports it, after making an
//! unresolved query again. The rules are documented once per store, on its
//! public `QueryStream`; this type is crate-private.

use gotoes::{Clock, QueryStart, Seq, StartWindow};
use time::OffsetDateTime;

use super::SharedStream;
use crate::Error;
use crate::common::database::Database;

impl<D: Database + Send, C: Clock> QueryStart for SharedStream<D, C> {
    type Error = Error;

    /// As each store's `QueryStream` documents it, once an unresolved
    /// query is made again.
    ///
    /// # Errors
    ///
    /// The refusal of a refused query; [`Error::StreamClosed`] once the
    /// store has closed a live stream; [`Error::NotSupported`] for a
    /// snapshot's stream.
    async fn start_after(&mut self) -> Result<Option<Seq>, Error> {
        let opened = self.retried()?;
        opened.start_after().await.map_err(Error::from_local)
    }

    /// As each store's `QueryStream` documents it.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn window(&mut self) -> Result<Option<StartWindow>, Error> {
        let opened = self.retried()?;
        opened.window().await.map_err(Error::from_local)
    }

    /// As each store's `QueryStream` documents it.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    async fn start_time(&mut self) -> Result<Option<OffsetDateTime>, Error> {
        let opened = self.retried()?;
        opened.start_time().await.map_err(Error::from_local)
    }
}
