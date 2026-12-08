use gotoes::EraseScope;

use crate::TableName;
use crate::bound_statement::{BoundStatement, Parameter};

/// The statement that deletes every event of `table_name` with exactly the
/// owner, namespace, aggregate type and aggregate ID of `scope`, and
/// returns the sequences it deleted. Parameters: `$1` owner, `$2`
/// namespace, `$3` aggregate type, `$4` aggregate ID. The statement of
/// Go's `eraseAggregateEvents`, which checks the scope before it does
/// anything else; here the scope was checked when it was made
/// ([`EraseScope::new`]).
pub(crate) fn erase_aggregate_statement(
    table_name: &TableName,
    scope: &EraseScope,
) -> BoundStatement {
    BoundStatement {
        sql: format!(
            "\n\t\tDELETE FROM {table_name}\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tRETURNING seq"
        ),
        parameters: [
            scope.owner(),
            scope.namespace(),
            scope.aggregate_type(),
            scope.aggregate_id(),
        ]
        .map(|value| Parameter::Text(value.to_owned()))
        .into(),
    }
}
