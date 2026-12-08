//! The shared reader's steps that query the table: the proof of
//! contiguity at start, the advance that reads each newly proven range
//! into the buffer, and the prefill. Go: `proveToTip`, `advanceToTip`,
//! `takeRows`, `prefill` and `readNewest` (`shared_reader_buffer.go`) at
//! commit d9c89c7.

use gotoes::{Clock, Seq};
use tokio_postgres::Row;
use tokio_postgres::types::Type;

use super::Store;
use super::contiguity::AdvanceFailure;
use crate::buffer::event_buffer::BufferEntry;
use crate::event_row::event_of_row;
use crate::filter_sql::QueryArgs;
use crate::read_sql::{newest_rows_query, proven_rows_query};
use crate::shared_reader::{PREFILL_BYTES, PREFILL_EVENTS, SharedReader};
use crate::{ConnectionSource, ReadError};

/// A watermark as the advance takes it: 0 for none.
fn position(watermark: Option<Seq>) -> i64 {
    watermark.map_or(0, Seq::get)
}

/// `values` as Go's `int64` arguments, each `int8`.
fn int8_args(values: &[i64]) -> QueryArgs {
    let mut args = QueryArgs::default();
    for value in values {
        args.add_typed(value.to_string(), Type::INT8);
    }
    args
}

/// A row as the buffer holds it: its metadata and its stored payload.
/// Go: `scanStored`.
fn entry_of_row(row: &Row) -> Result<BufferEntry, Box<dyn std::error::Error + Send + Sync>> {
    let event = event_of_row(row)?;
    Ok(BufferEntry {
        data: event.data.get().as_bytes().to_vec(),
        metadata: event.metadata,
    })
}

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// The shared reader's hole recorder: the sequence directly above its
    /// watermark, found missing with rows above it, goes to the store's
    /// health. A hole the proof at start meets is not recorded, since the
    /// health is not started then. Go: `reportHole`.
    fn hole_recorder(&self) -> impl Fn(Seq) + Sync + '_ {
        |seq| self.health().hole_found(seq, self.timestamp())
    }

    /// Advances the reader's watermark page by page until nothing above it
    /// is visible, reading no rows, and publishes each new watermark. A
    /// failure leaves the watermark where the proof stopped. Go:
    /// `proveToTip`.
    pub(crate) async fn prove_to_tip(&self, reader: &SharedReader) -> Result<(), AdvanceFailure> {
        loop {
            let from = position(reader.current());
            let advanced = self
                .advance_watermark(from, Some(&self.hole_recorder()))
                .await;
            let reached = advanced.advance.watermark;
            if reached > from {
                reader.publish(Seq::try_from(reached).ok());
            }
            self.health()
                .reader_reached(reader.current(), self.timestamp());
            if let Some(failure) = advanced.failure {
                return Err(failure);
            }
            if reached == from {
                return Ok(());
            }
        }
    }

    /// [`prove_to_tip`](Self::prove_to_tip) that also reads the rows of
    /// each newly proven range into the buffer before the watermark moves
    /// past them. A failure leaves the watermark at the last row taken.
    /// Go: `advanceToTip`.
    pub(crate) async fn advance_to_tip(&self, reader: &SharedReader) -> Result<(), AdvanceFailure> {
        loop {
            let from = position(reader.current());
            let advanced = self
                .advance_watermark(from, Some(&self.hole_recorder()))
                .await;
            let reached = advanced.advance.watermark;
            if reached > from {
                self.take_rows(reader, from, reached).await?;
            }
            self.health()
                .reader_reached(reader.current(), self.timestamp());
            if let Some(failure) = advanced.failure {
                return Err(failure);
            }
            if reached == from {
                return Ok(());
            }
        }
    }

    /// Reads every row in `(from, to]` but internal rows into the buffer,
    /// in sequence order, raising the watermark to each, and to `to` at the
    /// end; then wakes the waiting streams, whether or not the read
    /// failed. Go: `takeRows`.
    async fn take_rows(&self, reader: &SharedReader, from: i64, to: i64) -> Result<(), ReadError> {
        reader.begin_read();
        let taken = self.take_rows_read(reader, from, to).await;
        reader.end_read();
        reader.wake_streams();
        taken
    }

    /// The query and the takes of [`take_rows`](Self::take_rows).
    async fn take_rows_read(
        &self,
        reader: &SharedReader,
        from: i64,
        to: i64,
    ) -> Result<(), ReadError> {
        let rows = self
            .rows_in(
                format!("read rows in ({from}, {to}]"),
                &proven_rows_query(&self.parts.table_name),
                &int8_args(&[from, to]),
            )
            .await?;
        for row in &rows {
            let entry = entry_of_row(row).map_err(|source| {
                ReadError::scan(format!("scan a row in ({from}, {to}]"), source)
            })?;
            reader.take(entry);
        }
        reader.cover(Seq::try_from(to).ok());
        Ok(())
    }

    /// Fills the buffer at start with the newest rows at or below the
    /// reader's watermark, at most [`PREFILL_EVENTS`] rows or until
    /// [`PREFILL_BYTES`] of payload; when it stopped there, the buffer's
    /// floor is just below the oldest row read. Go: `prefill`.
    pub(crate) async fn prefill(&self, reader: &SharedReader) -> Result<(), ReadError> {
        reader.begin_read();
        let read = self.read_newest(position(reader.current())).await;
        let filled = read.map(|(newest_first, stopped_early)| {
            reader.prefill(newest_first, stopped_early);
        });
        reader.end_read();
        filled
    }

    /// The prefill's rows at or below `watermark`, newest first, and
    /// whether it stopped at a limit. Go: `readNewest`.
    async fn read_newest(&self, watermark: i64) -> Result<(Vec<BufferEntry>, bool), ReadError> {
        let rows = self
            .rows_in(
                format!("read the newest rows at or below {watermark}"),
                &newest_rows_query(&self.parts.table_name),
                &int8_args(&[watermark]),
            )
            .await?;
        let mut newest_first = Vec::with_capacity(rows.len());
        let mut bytes = 0;
        for row in &rows {
            let entry = entry_of_row(row).map_err(|source| {
                ReadError::scan(format!("scan a row at or below {watermark}"), source)
            })?;
            bytes += entry.data.len();
            newest_first.push(entry);
            if bytes >= PREFILL_BYTES {
                return Ok((newest_first, true));
            }
        }
        let stopped_early = newest_first.len() == PREFILL_EVENTS;
        Ok((newest_first, stopped_early))
    }
}
