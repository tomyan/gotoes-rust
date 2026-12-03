//! The two names the append reads from the catalogue: the identity
//! sequence behind `seq`, which the statement takes its sequences from, and
//! the primary key, by which a failed statement is told to be a taken
//! sequence. Go: `identitySequenceName` and `primaryKeyName`
//! (`sequence_taken.go`), with `primaryKeyCache`.

use std::sync::OnceLock;

use tokio_postgres::Client;
use tokio_postgres::types::Type;

use super::error::{AppendError, DriverStep, PrimaryKeyReadError};
use crate::TableName;

/// Go's query for the identity sequence, byte for byte.
pub(super) const SEQUENCE_NAME_QUERY: &str = "SELECT pg_get_serial_sequence($1, 'seq')";

/// Go's query for the primary key, byte for byte.
pub(super) const PRIMARY_KEY_QUERY: &str =
    "SELECT conname::text FROM pg_constraint WHERE conrelid = to_regclass($1) AND contype = 'p'";

/// The two names, each kept once it has been read; a failed read is not
/// kept, so the next call reads again. Go: `primaryKeyCache`.
///
/// Go holds one mutex while it reads, so two first calls at once read
/// once. Here each name is set once and the read is not under a lock: two
/// first calls at once both read, and the first answer is kept. No Go test
/// observes the difference.
#[derive(Debug, Default)]
pub(crate) struct AppendCatalogue {
    sequence_name: OnceLock<String>,
    primary_key: OnceLock<String>,
}

impl AppendCatalogue {
    /// The name of the identity sequence behind `table`'s `seq` column, as
    /// `pg_get_serial_sequence` gives it. Go: `identitySequenceName`.
    pub(crate) async fn identity_sequence_name(
        &self,
        client: &Client,
        table_name: &TableName,
    ) -> Result<String, AppendError> {
        if let Some(name) = self.sequence_name.get() {
            return Ok(name.clone());
        }
        let row = client
            .query_typed_one(SEQUENCE_NAME_QUERY, &[(&table_name.as_str(), Type::TEXT)])
            .await
            .and_then(|row| row.try_get::<_, Option<String>>(0))
            .map_err(|source| AppendError::Driver {
                step: DriverStep::SequenceNameRead {
                    table_name: table_name.clone(),
                },
                source,
            })?;
        match row {
            Some(name) if !name.is_empty() => Ok(self.sequence_name.get_or_init(|| name).clone()),
            _ => Err(AppendError::NoIdentitySequence {
                table_name: table_name.clone(),
            }),
        }
    }

    /// The name of `table`'s primary key. Go: `primaryKeyName`.
    pub(crate) async fn primary_key_name(
        &self,
        client: &Client,
        table_name: &TableName,
    ) -> Result<String, PrimaryKeyReadError> {
        if let Some(name) = self.primary_key.get() {
            return Ok(name.clone());
        }
        let row = client
            .query_typed_opt(PRIMARY_KEY_QUERY, &[(&table_name.as_str(), Type::TEXT)])
            .await
            .map_err(PrimaryKeyReadError::Query)?
            .ok_or(PrimaryKeyReadError::NoRows)?;
        let name: String = row.try_get(0).map_err(PrimaryKeyReadError::Query)?;
        Ok(self.primary_key.get_or_init(|| name).clone())
    }
}
