//! The steps of `start` before the reader runs: the schema check and the
//! server's role, the
//! reader's start, and the `LISTEN` connection. Go: `checkEndpointsAtStart`
//! and `runChecks` (`endpoint_checks.go`, the schema check and the role),
//! `readServerRole` and `mismatch` (`server_role.go`),
//! `sharedReader.startup` (`shared_reader.go`) and `listen` at commit
//! d9c89c7.

use std::sync::Arc;
use std::time::Duration;

use gotoes::Clock;

use super::Store;
use super::failure::FailedAdvance;
use crate::error::primary::PRIMARY;
use crate::error::read::ReadFailure;
use crate::error_class::is_unrecoverable_read;
use crate::schema_check::SchemaCheckError;
use crate::schema_check::database::{CheckTableError, check_table};
use crate::shared_reader::SharedReader;
use crate::{ConnectionSource, ReadError, StartError, StartStep};

/// The deadline of the checks at start. Go: `startCheckDeadline`, which is
/// `listenerRequestDeadline`, 10 s, chosen, not measured.
pub(super) const START_CHECK_DEADLINE: Duration = crate::listener::REQUEST_DEADLINE;

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// The schema check and the server's role, on one connection from the
    /// source: the refusal of the store's writes the role shows, if any.
    /// Go: `runChecks`, `checkSchema` and `readServerRole`, and `mismatch`
    /// for a store declared writable on the endpoint `primary`.
    pub(super) async fn checks(&self) -> Result<Option<String>, StartError> {
        let table_name = &self.parts.table_name;
        let connection =
            self.parts
                .source
                .connection()
                .await
                .map_err(|error| StartError::Check {
                    table_name: table_name.clone(),
                    source: ReadError::connection(
                        format!("checking whether table {table_name} exists"),
                        error,
                    ),
                })?;
        let client = S::client(&connection);
        check_outcome(table_name, check_table(client, table_name).await)?;
        let role = read_server_role(client)
            .await
            .map_err(|source| StartError::ServerRole {
                table_name: table_name.clone(),
                source,
            })?;
        Ok(role.refusal())
    }

    /// The reader's start at `start`: [`start_steps`](Self::start_steps),
    /// whose failure fails the start.
    pub(super) async fn start_reader(
        &self,
        reader: &SharedReader,
    ) -> Result<Option<FailedAdvance>, StartError> {
        self.start_steps(reader)
            .await
            .map_err(|(step, source)| StartError::Reader {
                table_name: self.parts.table_name.clone(),
                step,
                source,
            })
    }

    /// The reader's start: the persisted watermark, the proof from it and
    /// the prefill. `Ok(Some(..))` with a recoverable failure of the proof
    /// as a failed advance that made no progress, which the running reader
    /// handles first; an
    /// unrecoverable one is a failed step. Go: `startup` before its
    /// `LISTEN` connection, which keeps `startFailure` and `startFailedAt`.
    pub(super) async fn start_steps(
        &self,
        reader: &SharedReader,
    ) -> Result<Option<FailedAdvance>, (StartStep, ReadError)> {
        let persisted = self
            .persisted_watermark_value(&|| self.timestamp())
            .await
            .map_err(|error| {
                (
                    StartStep::LoadWatermark,
                    ReadError::new(ReadFailure::WatermarkLoad(error)),
                )
            })?;
        reader.cover(persisted);
        let start_failure = match self.prove_to_tip(reader).await {
            Ok(()) => None,
            Err(failure) => {
                let at = self.timestamp();
                let failure = failure.into_read_error();
                if is_unrecoverable_read(&failure) {
                    return Err((StartStep::Prove, failure));
                }
                Some(FailedAdvance {
                    failure,
                    at,
                    progressed: false,
                })
            }
        };
        self.prefill(reader)
            .await
            .map_err(|failure| (StartStep::Prefill, failure))?;
        Ok(start_failure)
    }
}

/// `check_table`'s outcome as a start's.
fn check_outcome(
    table_name: &crate::TableName,
    checked: Result<(), CheckTableError>,
) -> Result<(), StartError> {
    match checked {
        Ok(()) => Ok(()),
        Err(CheckTableError::Refused(SchemaCheckError::TableMissing { table_name })) => {
            Err(StartError::TableMissing { table_name })
        }
        Err(CheckTableError::Refused(SchemaCheckError::Differs {
            table_name,
            differences,
        })) => Err(StartError::TableDiffers {
            table_name,
            differences,
        }),
        Err(CheckTableError::ExistsQuery { source, .. }) => Err(StartError::Check {
            table_name: table_name.clone(),
            source: ReadError::statement(
                format!("checking whether table {table_name} exists"),
                source,
            ),
        }),
        Err(CheckTableError::CatalogueQuery { source, .. }) => Err(StartError::Check {
            table_name: table_name.clone(),
            source: ReadError::statement(
                format!("reading the catalogue of table {table_name}"),
                source,
            ),
        }),
    }
}

/// What `start` learns of the server: whether it is in recovery, and
/// whether this connection is read-only. Go: `serverRole`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ServerRole {
    pub(super) in_recovery: bool,
    pub(super) read_only: bool,
}

impl ServerRole {
    /// The refusal of a store declared writable that the role shows, as
    /// the detail of `writes_refused`'s start source, on the store's one
    /// endpoint, `primary`. Go: `mismatch` and `writesRefusedAtStart`.
    pub(super) fn refusal(self) -> Option<String> {
        let reason = if self.in_recovery {
            "server is in recovery"
        } else if self.read_only {
            "connection is read-only"
        } else {
            return None;
        };
        Some(format!("{PRIMARY}: {reason} at Start"))
    }
}

/// Asks the server whether it is in recovery and whether the connection
/// is read-only, in one query. Go: `readServerRole`.
async fn read_server_role(client: &tokio_postgres::Client) -> Result<ServerRole, ReadError> {
    let row = client
        .query_one(
            "SELECT pg_is_in_recovery(), current_setting('transaction_read_only')::bool",
            &[],
        )
        .await
        .map_err(|error| ReadError::statement("", error))?;
    let in_recovery = row
        .try_get(0)
        .map_err(|error| ReadError::statement("", error))?;
    let read_only = row
        .try_get(1)
        .map_err(|error| ReadError::statement("", error))?;
    Ok(ServerRole {
        in_recovery,
        read_only,
    })
}

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// As [`PostgresStore::start`](crate::PostgresStore::start). An
    /// endpoint the checks could not reach is marked down, and the reader
    /// is installed not ready, to start once the endpoint is up. Go:
    /// `Start` and `startSharedReader`.
    pub(crate) async fn start(&self) -> Result<(), StartError> {
        let live = &self.parts.shared.live;
        live.startable()?;
        let runtime = tokio::runtime::Handle::try_current().map_err(|_| StartError::NoRuntime)?;
        let refused_at_start = self.check_at_start().await?;
        let reader = Arc::new(SharedReader::new(self.parts.buffer_bytes.get()));
        let tracking = live.track(&reader);
        let begun = if self.endpoint().is_up() {
            let start_failure = self.start_reader(&reader).await?;
            let waking = self.open_listener_at_start().await;
            reader.mark_ready();
            Some((waking, start_failure))
        } else {
            None
        };
        live.install(Arc::clone(&reader), || {
            // The health is started before the reader runs, so that its
            // first report finds it started. Go: `installSharedReader`.
            let down = self.endpoint_down();
            let started = self
                .health()
                .start(refused_at_start, down, self.timestamp());
            let mut tasks = started
                .map(|started| self.spawn_health(&runtime, started))
                .unwrap_or_default();
            tasks.extend(self.spawn_reader(&runtime, reader, begun));
            tasks.push(self.spawn_erasure(&runtime));
            tasks.extend(self.spawn_reconnect(&runtime));
            tasks
        })?;
        tracking.keep();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
