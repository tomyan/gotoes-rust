//! The store's append: `AddEvent` and `AddEventBatch` (Go's `append.go`)
//! over the one-statement append of slices E2a and E2b. Shaped as the
//! methods of `gotoes::EventStore` (slice A8), whose implementation, with
//! the store's reads (slices E3 and E5), calls them.

use std::sync::Arc;

use gotoes::{
    BatchContext, Clock, EventBatch, EventParams, Payload, PrepareError, PreparedEvent, Seq,
    random_seq_ref_marker,
};
use time::OffsetDateTime;

use super::Store;
use super::cancel::CancelOnDrop;
use crate::append::{
    AppendError as Failure, Appended, Appender, Cached, Duplicate, NotifyFailure as Notified,
    PrepareRefusal, prepare_batch,
};
use crate::error::primary::Purpose;
use crate::{AppendError, ConnectionSource, Error, NotifyFailure, Warning};

/// How many times an append's statement runs while a gap marker takes one
/// of its sequences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Attempts {
    /// Up to `MAX_SEQUENCE_ATTEMPTS` times. Go: `appendBatch`.
    UntilKept,
    /// Once; a taken sequence is `SequenceTaken`. Go:
    /// `appendBatchStatement`, which the snapshot append retries itself.
    Once,
}

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// Appends one event and returns its sequence: a batch of one, as in
    /// Go. Go: `AddEvent`.
    ///
    /// Dropping the future cancels the append: while a statement may be
    /// running, the store sends the server a cancel request, as Go's
    /// lib/pq does when a call's context ends (founder decision 7). The
    /// server cancels only a statement still running when the request
    /// arrives, so normally a dropped append stores nothing. A caller that
    /// wants a deadline wraps the future in `tokio::time::timeout`.
    ///
    /// # Errors
    ///
    /// As [`add_event_batch`](Self::add_event_batch). An identical retry
    /// of a stored event is [`Error::EventAlreadyExists`], which carries
    /// the stored event's sequence.
    pub(crate) async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, Error>
    where
        P: Payload + Send + 'static,
    {
        self.refuse_while_down(Purpose::Write("AddEvent"))?;
        let seqs = self
            .append_events(EventBatch::from(params), Attempts::UntilKept)
            .await?;
        // A stored batch of one has one sequence: the append refuses a
        // result with fewer rows than events.
        seqs.into_iter().next().ok_or_else(|| {
            Error::Append(AppendError::new(Failure::InsertedCount {
                inserted: 0,
                batch_len: 1,
            }))
        })
    }

    /// Appends the events of `batch` in one statement, all or none, and
    /// returns their sequences in batch order. Go: `AddEventBatch`. A
    /// failed statement uses up identity values, so the sequences
    /// increase but may skip values.
    ///
    /// Each event is prepared with the store's default owner for one
    /// without an owner, a time read once from the store's clock, and
    /// random markers for its sequence references, before a connection is
    /// taken; each attempt then reads the clock again for `created`. An
    /// empty batch returns no sequences and takes no connection. Dropping
    /// the future cancels the append, as for
    /// [`add_event`](Self::add_event). A failed notification after the
    /// append committed does not fail it; it goes to the warning handler.
    ///
    /// # Errors
    ///
    /// [`Error::Prepare`] for an event that cannot be prepared;
    /// [`Error::EventAlreadyExists`] or [`Error::IdempotencyConflict`] for
    /// the first event, by position, whose key is stored or repeated
    /// earlier in the batch; [`Error::Append`] for any other failure.
    pub(crate) async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        self.refuse_while_down(Purpose::Write("AddEventBatch"))?;
        self.append_events(batch, Attempts::UntilKept).await
    }

    /// [`add_event_batch`](Self::add_event_batch), with `attempts` saying
    /// whether a statement whose sequence a gap marker took runs again.
    pub(crate) async fn append_events(
        &self,
        batch: EventBatch,
        attempts: Attempts,
    ) -> Result<Vec<Seq>, Error> {
        let parts = &self.parts;
        let mut context = BatchContext::new(
            parts.default_owner.as_str(),
            parts.clock.now(),
            random_seq_ref_marker,
        );
        let mut prepared = Vec::with_capacity(batch.len());
        for event in batch.prepare(&mut context) {
            match event {
                Ok(event) => prepared.push(event),
                Err(refusal) => return Err(self.refusal(&prepared, refusal).await),
            }
        }
        let appended = self
            .append_batch_with(&prepared, &|| parts.clock.now(), attempts)
            .await
            .map_err(into_error)?;
        self.committed(appended)
    }

    /// The error for a batch whose event at a position was refused: the
    /// first error Go's loop meets, which prepares each event and checks
    /// its key against the batch's earlier ones before it prepares the
    /// next. So a key repeated before the refused event, or an earlier
    /// event whose data does not hold its marker, is reported in its
    /// place.
    async fn refusal(&self, earlier: &[PreparedEvent], refusal: PrepareError) -> Error {
        match prepare_batch(earlier) {
            Ok(_) => Error::Prepare(refusal),
            Err(PrepareRefusal::Error(failure)) => into_error(failure),
            Err(PrepareRefusal::Repeated(_)) => self
                .append_batch(earlier, &|| self.parts.clock.now())
                .await
                .err()
                .map_or(Error::Prepare(refusal), into_error),
        }
    }

    /// The sequences of a committed append, its notification's failure
    /// handed to the warning handler.
    fn committed(&self, appended: Appended) -> Result<Vec<Seq>, Error> {
        let Appended {
            seqs,
            notify_failure,
        } = appended;
        let seqs = seqs
            .into_iter()
            .map(stored_seq)
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(failure) = notify_failure {
            let seq = stored_seq(failure.sequence)?;
            self.parts
                .warnings
                .warn(Warning::NotifyFailed(public(failure, seq)));
        }
        Ok(seqs)
    }

    /// Appends `batch` on one connection from the source, the append
    /// statement prepared through the store's cache. An empty batch takes
    /// no connection. `now` gives the creation time, read once for each
    /// attempt. While the append runs, its connection is held by a
    /// [`CancelOnDrop`], so that dropping the future sends a cancel request
    /// and closes the connection. Go: `appendBatch` on the store's
    /// write endpoint.
    pub(crate) async fn append_batch(
        &self,
        batch: &[PreparedEvent],
        now: &(dyn Fn() -> OffsetDateTime + Sync),
    ) -> Result<Appended, Failure> {
        self.append_batch_with(batch, now, Attempts::UntilKept)
            .await
    }

    /// [`Self::append_batch`], with `attempts` saying whether a statement
    /// whose sequence a gap marker took runs again.
    async fn append_batch_with(
        &self,
        batch: &[PreparedEvent],
        now: &(dyn Fn() -> OffsetDateTime + Sync),
        attempts: Attempts,
    ) -> Result<Appended, Failure> {
        if batch.is_empty() {
            return Ok(Appended {
                seqs: Vec::new(),
                notify_failure: None,
            });
        }
        let parts = &self.parts;
        let connection =
            Arc::new(
                parts
                    .source
                    .connection()
                    .await
                    .map_err(|error| Failure::Connection {
                        source: Box::new(error),
                    })?,
            );
        let mut guard = CancelOnDrop::of::<S>(Arc::clone(&connection), &parts.connector);
        // Bound again after the guard, so that this `Arc` drops before the
        // guard's, whether the future is dropped or returns: the guard then
        // holds the connection alone, and either cancels and discards it
        // or, disarmed, lets it go back to the source ([`CancelOnDrop`]).
        let connection = connection;
        let appender = Appender {
            client: S::client(&connection),
            catalogue: &parts.shared.catalogue,
            table_name: &parts.table_name,
            statements: Cached {
                source: &parts.source,
                connection: &*connection,
                cache: &parts.shared.statements,
            },
        };
        let outcome = match attempts {
            Attempts::UntilKept => appender.append_batch(batch, now).await,
            Attempts::Once => appender.append_batch_statement(batch, now).await,
        };
        guard.disarm();
        outcome
    }
}

/// The public error for an append's failure: a duplicate as the crate's
/// two duplicate variants, with Go's 0 as `None`; anything else as an
/// [`AppendError`].
fn into_error(failure: Failure) -> Error {
    let duplicate = match failure {
        Failure::Duplicate(duplicate) => duplicate,
        failure => return Error::Append(AppendError::new(failure)),
    };
    match duplicate {
        Duplicate::EventAlreadyExists { sequence } => match duplicate_seq(sequence) {
            Ok(seq) => Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(seq)),
            Err(error) => error,
        },
        Duplicate::IdempotencyConflict { sequence, reason } => match duplicate_seq(sequence) {
            Ok(seq) => Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(seq, reason)),
            Err(error) => error,
        },
    }
}

/// The stored sequence of a duplicate: 0, Go's sequence of an earlier
/// event of the same batch, is none.
fn duplicate_seq(sequence: i64) -> Result<Option<Seq>, Error> {
    if sequence == 0 {
        return Ok(None);
    }
    stored_seq(sequence).map(Some)
}

/// A sequence the table holds, refused when below 1, which an identity
/// column that starts at 1 never gives.
fn stored_seq(sequence: i64) -> Result<Seq, Error> {
    Seq::try_from(sequence).map_err(|_| {
        Error::Append(AppendError::new(Failure::SequenceBelowOne {
            seq: sequence,
        }))
    })
}

/// The warning's record of a failed notification, with the batch's
/// highest sequence as a [`Seq`].
fn public(failure: Notified, seq: Seq) -> NotifyFailure {
    NotifyFailure {
        table: failure.table_name,
        channel: failure.channel,
        seq,
        batch_size: failure.batch_size,
        error: Arc::new(failure.error),
    }
}
