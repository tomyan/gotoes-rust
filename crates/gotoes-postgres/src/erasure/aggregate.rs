//! The statement that erases one aggregate. Go's
//! `postgresstore/erase_aggregate.go`.

use super::scope::{EraseScopeError, validate_erase_scope};
use crate::TableName;
use crate::bound_statement::{BoundStatement, Parameter};

/// The statement that deletes every event of `table_name` with exactly this
/// owner, namespace, aggregate type and aggregate ID, and returns the
/// sequences it deleted. Parameters: `$1` owner, `$2` namespace, `$3`
/// aggregate type, `$4` aggregate ID. An empty parameter is refused
/// ([`validate_erase_scope`]) and there is no statement. The statement of
/// Go's `eraseAggregateEvents`, which checks the scope before it does
/// anything else.
///
/// [`validate_erase_scope`]: super::scope::validate_erase_scope
pub(crate) fn erase_aggregate_statement(
    table_name: &TableName,
    owner: &str,
    namespace: &str,
    aggregate_type: &str,
    aggregate_id: &str,
) -> Result<BoundStatement, EraseScopeError> {
    validate_erase_scope(owner, namespace, aggregate_type, aggregate_id)?;
    Ok(BoundStatement {
        sql: format!(
            "\n\t\tDELETE FROM {table_name}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
        ),
        parameters: [owner, namespace, aggregate_type, aggregate_id]
            .map(|value| Parameter::Text(value.to_owned()))
            .into(),
    })
}
