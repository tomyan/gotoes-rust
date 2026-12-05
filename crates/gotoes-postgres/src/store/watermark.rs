//! The store's persisted watermark: the load through its cache, the
//! reload, and recording a checkpoint when one is due. Go's
//! `persisted_watermark.go` and `watermark_checkpoint.go` at commit
//! d9c89c7, on the store's one endpoint (`crate::persisted_watermark`).
//!
//! Each method takes `now`, which reads both clocks: the cadence is
//! measured on the monotonic reading, and the checkpoint's payload and row
//! take the wall-clock reading. The store's readers pass its clock's.

use gotoes::Seq;
use time::{OffsetDateTime, UtcOffset};
use tokio_postgres::Client;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::{ToSql, Type};

use super::PostgresStore;
use crate::append::AppendCatalogue;
use crate::append::{JsonbText, MAX_SEQUENCE_ATTEMPTS, sequence_taken};
use crate::checkpoint::{
    checkpoint_data, checkpoint_id, insert_statement, load_query, watermark_of_checkpoint,
};
use crate::persisted_watermark::{
    CHECKPOINT_INTERVAL, CheckpointError, ClassifyFailure, WatermarkLoadError,
};
use crate::pq_text::{PqText, pq_timestamp};
use crate::reader_problem::Timestamp;
use crate::system::GapFilledCheckpoint;
use crate::{ConnectionSource, TableName};

/// What the methods read the time from.
pub(crate) type Now<'a> = &'a (dyn Fn() -> Timestamp + Sync);

impl<S: ConnectionSource, C> PostgresStore<S, C> {
    /// The persisted watermark through the cache: loaded at most once a
    /// `WATERMARK_REFRESH`, by one caller at a time. Go:
    /// `persistedWatermarkValue`.
    pub(crate) async fn persisted_watermark_value(
        &self,
        now: Now<'_>,
    ) -> Result<Option<Seq>, WatermarkLoadError> {
        self.parts
            .shared
            .watermark
            .value(&|| now().monotonic, || self.load_persisted_watermark())
            .await
    }

    /// Loads the persisted watermark without the cache, raises the cached
    /// value to it, and returns the higher of the two. Go:
    /// `reloadPersistedWatermark`.
    pub(crate) async fn reload_persisted_watermark(
        &self,
        now: Now<'_>,
    ) -> Result<Option<Seq>, WatermarkLoadError> {
        let loaded = self.load_persisted_watermark().await?;
        let watermark = &self.parts.shared.watermark;
        watermark.raise(loaded, now().monotonic);
        Ok(watermark.cached())
    }

    /// The cached persisted watermark, with no query: `None` when the store
    /// has never loaded or recorded one. Go: `cachedPersistedWatermark`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "slices E5 and E6 read it; until then its tests")
    )]
    pub(crate) fn cached_persisted_watermark(&self) -> Option<Seq> {
        self.parts.shared.watermark.cached()
    }

    /// Reads the checkpoint with the highest id, on one connection from the
    /// source. No checkpoint is no watermark. A checkpoint that does not
    /// decode, whose id and payload disagree, or that claims a sequence
    /// below 0 fails the load naming the row. Go: `loadPersistedWatermark`.
    pub(crate) async fn load_persisted_watermark(&self) -> Result<Option<Seq>, WatermarkLoadError> {
        let parts = &self.parts;
        let connection =
            parts
                .source
                .connection()
                .await
                .map_err(|error| WatermarkLoadError::Connection {
                    source: Box::new(error),
                })?;
        let row = S::client(&connection)
            .query_typed_opt(
                &load_query(&parts.table_name),
                &[(&GapFilledCheckpoint::SCHEMA_TYPE, Type::TEXT)],
            )
            .await
            .map_err(WatermarkLoadError::Query)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let seq: i64 = row.try_get(0).map_err(WatermarkLoadError::Query)?;
        let id: String = row.try_get(1).map_err(WatermarkLoadError::Query)?;
        let data: JsonbText = row.try_get(2).map_err(WatermarkLoadError::Query)?;
        let data = String::from_utf8_lossy(&data.0);
        watermark_of_checkpoint(&id, seq, &parts.table_name, &data)
            .map_err(WatermarkLoadError::Malformed)
    }

    /// Records `proven` as the persisted watermark when a checkpoint is due
    /// (`PersistedWatermark::checkpoint_due`). `proven` must come from a
    /// contiguity check that started at or below the persisted watermark. A
    /// write the server refuses (a read-only connection, or a role without
    /// INSERT) is returned like any other failure, and the next call tries
    /// again. Go: `recordWatermarkIfDue`, but for its report to the health
    /// tracker, which is slice E6's.
    pub(crate) async fn record_watermark_if_due(
        &self,
        proven: Seq,
        now: Now<'_>,
    ) -> Result<(), CheckpointError> {
        let watermark = &self.parts.shared.watermark;
        let current = self
            .persisted_watermark_value(now)
            .await
            .map_err(CheckpointError::Load)?;
        if !watermark.checkpoint_due(proven, current, now().monotonic) {
            return Ok(());
        }
        let level = |value: Option<Seq>| value.map_or(0, Seq::get);
        if proven.get() < level(current).wrapping_add(CHECKPOINT_INTERVAL) {
            // Due by time: another store may have recorded one within the
            // cache's second, after which `proven` is only its checkpoint
            // row past it. Load afresh and check again, so that stores on
            // one table do not each record one a minute. A rise means
            // another store recorded one just now, and this store's minute
            // starts again from it.
            let reloaded = self
                .reload_persisted_watermark(now)
                .await
                .map_err(CheckpointError::Load)?;
            if reloaded > current || proven.get() <= level(reloaded).wrapping_add(1) {
                return Ok(());
            }
        }
        self.record_watermark(proven, now).await?;
        watermark.raise(Some(proven), now().monotonic);
        Ok(())
    }

    /// A declared replica's check after each advance: while `proven` is
    /// more than one past the cached persisted watermark, it reads the
    /// persisted watermark through the cache, so that checkpoints recorded
    /// on the primary are seen; none once `proven` is at most one past it,
    /// since the checkpoint row takes the sequence above the value it
    /// records. Go: `observePersistedWatermark`; it has no caller until
    /// replicas (phase G).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "a declared replica calls it, phase G")
    )]
    pub(crate) async fn observe_persisted_watermark(
        &self,
        proven: Seq,
        now: Now<'_>,
    ) -> Result<(), WatermarkLoadError> {
        let cached = self.cached_persisted_watermark().map_or(0, Seq::get);
        if proven.get() <= cached.wrapping_add(1) {
            return Ok(());
        }
        self.persisted_watermark_value(now).await.map(|_| ())
    }

    /// Inserts the checkpoint of `watermark`, on one connection from the
    /// source. A checkpoint with the same id is the same claim, so a
    /// conflict on the event key does nothing. A conflict on the sequence,
    /// a gap filler having taken the identity value first, is tried again,
    /// as an append is, up to `MAX_SEQUENCE_ATTEMPTS` attempts in all. Go:
    /// `recordWatermark`.
    pub(crate) async fn record_watermark(
        &self,
        watermark: Seq,
        now: Now<'_>,
    ) -> Result<(), CheckpointError> {
        let parts = &self.parts;
        let data = checkpoint_data(watermark, now().wall).map_err(CheckpointError::Encode)?;
        let connection =
            parts
                .source
                .connection()
                .await
                .map_err(|error| CheckpointError::Connection {
                    watermark,
                    source: Box::new(error),
                })?;
        let insert = CheckpointInsert {
            client: S::client(&connection),
            catalogue: &parts.shared.catalogue,
            table_name: &parts.table_name,
            watermark,
            id: checkpoint_id(watermark),
            statement: insert_statement(&parts.table_name),
            data,
        };
        let mut lost = Vec::with_capacity(MAX_SEQUENCE_ATTEMPTS);
        for _ in 0..MAX_SEQUENCE_ATTEMPTS {
            match insert.attempt(now().wall).await? {
                Attempt::Stored => return Ok(()),
                Attempt::SequenceTaken(detail) => lost.push(detail),
            }
        }
        Err(CheckpointError::SequenceTakenOnEveryAttempt { watermark, lost })
    }
}

/// One checkpoint's insert, as each attempt sends it.
struct CheckpointInsert<'a> {
    /// The connection the attempts run on.
    client: &'a Client,
    /// Where the primary key's name is kept.
    catalogue: &'a AppendCatalogue,
    /// The table.
    table_name: &'a TableName,
    /// The watermark the checkpoint records.
    watermark: Seq,
    /// The checkpoint's id.
    id: String,
    /// The insert's text.
    statement: String,
    /// The payload, encoded once.
    data: String,
}

/// How one attempt of the insert ended, short of an error.
enum Attempt {
    /// The checkpoint is stored, by this attempt or by an earlier claim of
    /// the same id.
    Stored,
    /// A gap marker took the attempt's sequence; the detail names it.
    SequenceTaken(String),
}

impl CheckpointInsert<'_> {
    /// Sends the insert once, created at `wall`. Each parameter is
    /// declared with its column's type and sent as the text lib/pq sends.
    async fn attempt(&self, wall: OffsetDateTime) -> Result<Attempt, CheckpointError> {
        // Go passes `time.Now().UTC()`. A time at the very end of the range
        // `OffsetDateTime` holds may have no UTC form; it is then sent as
        // the same instant written with its own offset.
        let created = pq_timestamp(wall.checked_to_offset(UtcOffset::UTC).unwrap_or(wall));
        let values = [
            PqText(&self.id),
            PqText(&created),
            PqText(GapFilledCheckpoint::SCHEMA_TYPE),
            PqText(&self.data),
        ];
        let typed: [(&(dyn ToSql + Sync), Type); 4] = [
            (&values[0], Type::TEXT),
            (&values[1], Type::TIMESTAMPTZ),
            (&values[2], Type::TEXT),
            (&values[3], Type::JSONB),
        ];
        let Err(error) = self.client.execute_typed(&self.statement, &typed).await else {
            return Ok(Attempt::Stored);
        };
        let taken = if error.code() == Some(&SqlState::UNIQUE_VIOLATION) {
            sequence_taken(self.catalogue, self.client, self.table_name, &error).await
        } else {
            Ok(None)
        };
        let classify = match taken {
            Ok(Some(detail)) => return Ok(Attempt::SequenceTaken(detail)),
            Ok(None) => None,
            Err(cause) => Some(ClassifyFailure {
                table_name: self.table_name.clone(),
                cause,
            }),
        };
        Err(CheckpointError::Insert {
            watermark: self.watermark,
            source: error,
            classify,
        })
    }
}
