//! Classifying a failed append statement, and reporting a batch that names
//! one key twice. Go: `statementFailure` and `inBatchDuplicateError`
//! (`append_statement.go`), `existingEventContent` (`append.go`) and
//! `sequenceTaken` (`sequence_taken.go`).

use gotoes::EventKey;
use tokio_postgres::Client;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::Type;

use super::Appender;
use super::catalogue::AppendCatalogue;
use super::error::{AppendError, DriverStep, PrimaryKeyReadError};
use super::prepared::{PreparedBatchEvent, RepeatedKey};
use super::result::{JsonbText, StoredContent, duplicate_error};
use crate::TableName;

/// Go's query for the event stored under a key, with the table name put in
/// as Go's `fmt.Sprintf` puts it, byte for byte.
pub(super) fn existing_event_query(table_name: &TableName) -> String {
    format!(
        "\n\t\tSELECT seq, schema_type, data FROM {table_name}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tAND id = $5"
    )
}

/// The marker of a taken sequence in a unique violation's detail, `Key
/// (seq)=(42) already exists.`: the first `(seq)=(` followed by digits and
/// `)`. Go: the regular expression `\(seq\)=\((\d+)\)`; `\d` is an ASCII
/// digit.
pub(super) fn taken_sequence_in(detail: &str) -> Option<&str> {
    const KEY: &str = "(seq)=(";
    let mut from = 0;
    while let Some(found) = detail.get(from..).and_then(|rest| rest.find(KEY)) {
        let start = from + found + KEY.len();
        let rest = detail.get(start..).unwrap_or_default();
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && rest.as_bytes().get(digits) == Some(&b')') {
            return rest.get(..digits);
        }
        from = start;
    }
    None
}

/// The detail of a unique violation of `table_name`'s primary key, read
/// through `catalogue` on `client`, or `None` for a violation of another
/// constraint: a violation on the event key is a duplicate event and is
/// not retried. The caller has checked SQLSTATE 23505. Go: `sequenceTaken`,
/// after its check for SQLSTATE 23505; the append and the checkpoint's
/// insert both use it.
pub(crate) async fn sequence_taken(
    catalogue: &AppendCatalogue,
    client: &Client,
    table_name: &TableName,
    statement: &tokio_postgres::Error,
) -> Result<Option<String>, PrimaryKeyReadError> {
    let primary_key = catalogue.primary_key_name(client, table_name).await?;
    let server = statement.as_db_error();
    let constraint = server.and_then(|error| error.constraint()).unwrap_or("");
    if constraint != primary_key {
        return Ok(None);
    }
    let detail = server.and_then(|error| error.detail()).unwrap_or("");
    Ok(Some(match taken_sequence_in(detail) {
        Some(digits) => format!("sequence {digits}"),
        None => format!("sequence not named by PostgreSQL: {detail}"),
    }))
}

impl<R> Appender<'_, R> {
    /// The event stored under `key`, if there is one. Go:
    /// `existingEventContent`, which reads the first row.
    async fn existing_event_content(
        &self,
        key: &EventKey,
    ) -> Result<Option<StoredContent>, tokio_postgres::Error> {
        let rows = self
            .client
            .query_typed(
                &existing_event_query(self.table_name),
                &[
                    (&key.owner, Type::TEXT),
                    (&key.namespace, Type::TEXT),
                    (&key.aggregate_type, Type::TEXT),
                    (&key.aggregate_id, Type::TEXT),
                    (&key.id, Type::TEXT),
                ],
            )
            .await?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        Ok(Some(StoredContent {
            seq: row.try_get(0)?,
            schema_type: row.try_get(1)?,
            data: row.try_get::<_, JsonbText>(2)?.0,
        }))
    }

    /// The error for a batch that names one key twice. The statement has
    /// not run, so the table is read for the earlier positions in batch
    /// order: a stored row under one of their keys is reported against that
    /// position. Otherwise the repeat is reported against its earlier copy,
    /// comparing the two as written, with sequence 0. Go:
    /// `inBatchDuplicateError`.
    pub(crate) async fn in_batch_duplicate_error(&self, repeated: &RepeatedKey<'_>) -> AppendError {
        for (position, earlier) in repeated.earlier.iter().enumerate() {
            match self.existing_event_content(&earlier.event.key).await {
                Err(source) => {
                    return AppendError::Driver {
                        step: DriverStep::InBatchDuplicateCheck { position },
                        source,
                    };
                }
                Ok(Some(stored)) => {
                    let event = earlier.event;
                    return duplicate_error(&event.schema_type, event.data.as_bytes(), &stored);
                }
                Ok(None) => {}
            }
        }
        let written = &repeated.repeated;
        duplicate_error(
            &written.event.schema_type,
            &written.as_written,
            &repeated.own_copy,
        )
    }

    /// Classifies a failed statement: a gap marker took one of its
    /// sequences ([`AppendError::SequenceTaken`], which the caller retries),
    /// a concurrent append stored one of its keys first (the duplicate,
    /// after reading the stored row), or something else. Go:
    /// `statementFailure`.
    pub(crate) async fn statement_failure(
        &self,
        batch: &[PreparedBatchEvent<'_>],
        statement: tokio_postgres::Error,
    ) -> AppendError {
        let unique_violation = statement.code() == Some(&SqlState::UNIQUE_VIOLATION);
        if !unique_violation {
            return AppendError::Driver {
                step: DriverStep::Statement,
                source: statement,
            };
        }
        match sequence_taken(self.catalogue, self.client, self.table_name, &statement).await {
            Err(cause) => {
                return AppendError::Classify {
                    statement,
                    table_name: self.table_name.clone(),
                    cause,
                };
            }
            Ok(Some(detail)) => return AppendError::SequenceTaken { detail },
            Ok(None) => {}
        }
        self.duplicate_after_conflict(batch, statement).await
    }

    /// The duplicate for the first batch position whose key is stored,
    /// after a unique violation that is not the primary key's. Go: the end
    /// of `statementFailure`.
    async fn duplicate_after_conflict(
        &self,
        batch: &[PreparedBatchEvent<'_>],
        statement: tokio_postgres::Error,
    ) -> AppendError {
        for (position, batch_event) in batch.iter().enumerate() {
            let event = batch_event.event;
            match self.existing_event_content(&event.key).await {
                Err(source) => {
                    return AppendError::Driver {
                        step: DriverStep::ReadAfterDuplicate { position },
                        source,
                    };
                }
                Ok(Some(stored)) => {
                    return duplicate_error(&event.schema_type, event.data.as_bytes(), &stored);
                }
                Ok(None) => {}
            }
        }
        AppendError::Driver {
            step: DriverStep::KeyConflictUnread,
            source: statement,
        }
    }
}
