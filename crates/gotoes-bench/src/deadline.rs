//! The deadline of each call the harness makes to a store, a server or
//! the cluster.

use std::time::Duration;

use crate::error::BenchError;

/// How long one call may take. The largest sample measured was under one
/// second (a 100-event batch on PostgreSQL, 0.8 s); thirty seconds means
/// the store, the server or the cluster has stopped answering.
pub(crate) const CALL_DEADLINE: Duration = Duration::from_secs(30);

/// What `call` gives, or a failure naming `what` when it has not finished
/// within [`CALL_DEADLINE`].
pub(crate) async fn within<T>(what: &str, call: impl Future<Output = T>) -> Result<T, BenchError> {
    tokio::time::timeout(CALL_DEADLINE, call)
        .await
        .map_err(|_| BenchError::new(format!("{what} did not finish within {CALL_DEADLINE:?}")))
}
