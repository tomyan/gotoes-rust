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
use tokio::sync::Notify;

use super::Store;
use crate::error::read::ReadFailure;
use crate::error_class::is_unrecoverable_read;
use crate::listener::{Failure, Lapse, Listener, Target};
use crate::reader_problem::Timestamp;
use crate::schema_check::SchemaCheckError;
use crate::schema_check::database::{CheckTableError, check_table};
use crate::shared_reader::SharedReader;
use crate::{
    ConnectionSource, ListenFailure, ListenStage, ReadError, StartError, StartStep, Warning,
};

/// The deadline of the checks at start. Go: `startCheckDeadline`, which is
/// `listenerRequestDeadline`, 10 s, chosen, not measured.
pub(super) const START_CHECK_DEADLINE: Duration = crate::listener::REQUEST_DEADLINE;

/// What wakes the reader, and the `LISTEN` connection if it opened.
#[derive(Debug)]
pub(super) struct Waking {
    pub(super) wake: Arc<Notify>,
    pub(super) listener: Option<Listener>,
}

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// The schema check and the server's role, on one connection from the
    /// source, within [`START_CHECK_DEADLINE`]: the refusal of the store's
    /// writes the role shows, if any. Go: `checkSchema` and
    /// `readServerRole` under `checkEndpoint`, and `mismatch` for a store
    /// declared writable on the endpoint `primary`.
    pub(super) async fn check_at_start(&self) -> Result<Option<String>, StartError> {
        let table_name = &self.parts.table_name;
        let checking = async {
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
        };
        tokio::time::timeout(START_CHECK_DEADLINE, checking)
            .await
            .unwrap_or_else(|_| {
                Err(StartError::Check {
                    table_name: table_name.clone(),
                    source: ReadError::new(ReadFailure::NoReply {
                        deadline: START_CHECK_DEADLINE,
                    }),
                })
            })
    }

    /// The reader's start: the persisted watermark, the proof from it and
    /// the prefill. `Ok(Some(..))` with a recoverable failure of the proof
    /// and when it ended, which the running reader handles first; an
    /// unrecoverable one fails the start. Go: `startup` when the endpoint
    /// is up, which keeps `startFailure` and `startFailedAt`.
    pub(super) async fn start_reader(
        &self,
        reader: &SharedReader,
    ) -> Result<Option<(ReadError, Timestamp)>, StartError> {
        let failed = |step, source| StartError::Reader {
            table_name: self.parts.table_name.clone(),
            step,
            source,
        };
        let persisted = self
            .persisted_watermark_value(&|| self.timestamp())
            .await
            .map_err(|error| {
                failed(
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
                    return Err(failed(StartStep::Prove, failure));
                }
                Some((failure, at))
            }
        };
        self.prefill(reader)
            .await
            .map_err(|failure| failed(StartStep::Prefill, failure))?;
        Ok(start_failure)
    }

    /// What the listener needs to wake the reader through `wake` and to
    /// report a lapse as a warning.
    pub(super) fn listen_target(&self, wake: Arc<Notify>) -> Target {
        let warnings = self.parts.warnings.clone();
        let table = self.parts.table_name.clone();
        Target {
            connector: self.parts.connector.clone(),
            table_name: self.parts.table_name.clone(),
            wake,
            report: Arc::new(move |lapse, error| {
                let stage = match lapse {
                    Lapse::Lost => ListenStage::Lost,
                    Lapse::Reconnecting => ListenStage::Reconnecting,
                };
                warnings.warn(listen_warning(&table, stage, error));
            }),
        }
    }

    /// Opens the `LISTEN` connection; one that cannot be opened is handed
    /// to the warning handler, and the reader wakes on its poll alone
    /// until it opens. Go: the listen step of `startup`.
    pub(super) async fn open_listener_at_start(&self) -> Waking {
        let wake = Arc::new(Notify::new());
        let listener = match Listener::open(self.listen_target(Arc::clone(&wake))).await {
            Ok(listener) => Some(listener),
            Err(error) => {
                let warning = listen_warning(&self.parts.table_name, ListenStage::AtStart, error);
                self.parts.warnings.warn(warning);
                None
            }
        };
        Waking { wake, listener }
    }
}

/// The warning of a listener's failure.
pub(super) fn listen_warning(
    table: &crate::TableName,
    stage: ListenStage,
    error: Failure,
) -> Warning {
    Warning::ListenFailed(ListenFailure {
        table: table.clone(),
        stage,
        error,
    })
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
        Some(format!("primary: {reason} at Start"))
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

#[cfg(test)]
mod tests;
