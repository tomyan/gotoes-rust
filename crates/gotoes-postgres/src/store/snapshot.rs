//! The snapshot append. Go: `appendEventFromSnapshot`,
//! `snapshotAppendAttempt`, `buildFromSnapshot` and `readSnapshot`
//! (`postgresstore/snapshot_append.go`) at commit d9c89c7.

use std::pin::Pin;

use futures_core::Stream;
use gotoes::{
    Clock, Delivery, EventBatch, EventParams, EventStore, Filter, HistoricalRead, Payload,
    QueryOptions, Seq, SnapshotError,
};

use super::PostgresStore;
use super::append::Attempts;
use crate::append::{AppendError as Failure, MAX_SEQUENCE_ATTEMPTS};
use crate::error::read::Failure as ReadFailure;
use crate::{AppendError, ConnectionSource, Error, QueryStream, ReadError};

impl<S, C> PostgresStore<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// Up to [`MAX_SEQUENCE_ATTEMPTS`] attempts, each reading the snapshot,
    /// building the event from it and appending it once; an attempt whose
    /// sequence a gap marker took starts again from the read. Go:
    /// `appendEventFromSnapshot`.
    pub(crate) async fn snapshot_append<B, F, P, E>(
        &self,
        filters: Vec<Filter>,
        mut build: B,
    ) -> Result<Seq, SnapshotError<Error, E>>
    where
        B: FnMut(QueryStream<S, C>) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        let mut lost = Vec::new();
        for _ in 0..MAX_SEQUENCE_ATTEMPTS {
            let snapshot = self
                .read_snapshot(filters.clone())
                .await
                .map_err(SnapshotError::Store)?;
            let params = build(QueryStream::of_events(snapshot))
                .await
                .map_err(SnapshotError::Build)?;
            match self
                .append_events(EventBatch::from(params), Attempts::Once)
                .await
            {
                Ok(seqs) => return first_seq(seqs).map_err(SnapshotError::Store),
                Err(Error::Append(error)) => match error.failure() {
                    Failure::SequenceTaken { detail } => lost.push(detail.clone()),
                    _ => return Err(SnapshotError::Store(Error::Append(error))),
                },
                Err(error) => return Err(SnapshotError::Store(error)),
            }
        }
        let failure = Failure::SnapshotSequenceTakenOnEveryAttempt { lost };
        Err(SnapshotError::Store(Error::Append(AppendError::new(
            failure,
        ))))
    }

    /// Every event `filters` match up to the contiguous watermark, read as
    /// a historical query from the primary. Go: `readSnapshot`.
    async fn read_snapshot(&self, filters: Vec<Filter>) -> Result<Vec<gotoes::Event>, Error> {
        let from_primary = HistoricalRead::default().with_from_primary(true);
        let options = QueryOptions::default().with_delivery(Delivery::Historical(from_primary));
        let mut stream = self.query_events(filters, options).await;
        let mut snapshot = Vec::new();
        while let Some(item) =
            std::future::poll_fn(|context| Pin::new(&mut stream).poll_next(context)).await
        {
            match item {
                Ok(read) => snapshot.push(read.event),
                Err(error) => {
                    return Err(Error::Read(ReadError::new(ReadFailure::Snapshot(
                        Box::new(error),
                    ))));
                }
            }
        }
        Ok(snapshot)
    }
}

/// The sequence of a stored batch of one.
fn first_seq(seqs: Vec<Seq>) -> Result<Seq, Error> {
    // A stored batch of one has one sequence: the append refuses a result
    // with fewer rows than events.
    seqs.into_iter().next().ok_or_else(|| {
        Error::Append(AppendError::new(Failure::InsertedCount {
            inserted: 0,
            batch_len: 1,
        }))
    })
}
