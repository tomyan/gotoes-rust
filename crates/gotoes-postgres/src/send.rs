//! Sending a statement with its parameters as lib/pq sends Go's values:
//! each as text, declared with its type, as the unnamed statement.

use tokio_postgres::types::ToSql;
use tokio_postgres::{Client, Row};

use crate::filter_sql::QueryArgs;
use crate::pq_text::PqText;

/// Runs `sql` with `args` and returns its rows. `tokio-postgres` sends it
/// as the unnamed statement, as lib/pq sends a statement Go does not
/// prepare.
pub(crate) async fn query_typed(
    client: &Client,
    sql: &str,
    args: &QueryArgs,
) -> Result<Vec<Row>, tokio_postgres::Error> {
    let values: Vec<PqText<'_>> = args.values().iter().map(|value| PqText(value)).collect();
    let typed: Vec<(&(dyn ToSql + Sync), _)> = values
        .iter()
        .zip(args.types())
        .map(|(value, ty)| (value as &(dyn ToSql + Sync), ty.clone()))
        .collect();
    client.query_typed(sql, &typed).await
}
